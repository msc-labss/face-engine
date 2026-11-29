use std::path::{Path, PathBuf};
use std::time::Instant;

use face_engine::dataset::DatasetMeta;
use face_engine::eval::{self, gated_report, BinRow, GatedReport, PairResult, Report};
use face_engine::gallery::{self, EnrollmentStats, Gallery, IdentityMode};
use face_engine::identify::{
    self, EvaluateOptions, IdentifyReport, IdentityBin, Protocol, ThresholdPolicy, ThresholdSource,
};
use face_engine::integrity;
use face_engine::metrics::{self, OperatingPoint};
use face_engine::quality::{self, QualityThresholds};
use face_engine::sface::{cosine, Recognizer};
use face_engine::yunet::{Detection, Detector};
use serde_json::{json, Value};

const SFACE_THRESHOLD: f32 = 0.363;
const DEFAULT_FARS: [f32; 2] = [0.01, 0.001];

/// Default is the SFace reference value; override with FACE_ENGINE_THRESHOLD
/// after calibrating with `face-engine eval`.
fn threshold() -> f32 {
    std::env::var("FACE_ENGINE_THRESHOLD")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(SFACE_THRESHOLD)
}

/// Resolve `--threshold`, `--fpir`, or the configured default into a policy.
fn threshold_policy(args: &Args, disjoint: bool) -> Result<ThresholdPolicy, String> {
    let explicit = args.value("threshold");
    let target = args.value("fpir");
    if explicit.is_some() && target.is_some() {
        return Err("--threshold and --fpir are mutually exclusive".into());
    }

    if let Some(value) = target {
        if !disjoint {
            return Err("--fpir requires --gallery with a disjoint probe set".into());
        }
        let parsed = value
            .parse::<f32>()
            .map_err(|_| format!("--fpir: not a number: {value:?}"))?;
        if !parsed.is_finite() || !(0.0..=1.0).contains(&parsed) {
            return Err(format!("--fpir must be in [0, 1], got {parsed}"));
        }
        return Ok(ThresholdPolicy::TargetFpir { target: parsed });
    }

    if let Some(value) = explicit {
        let parsed = value
            .parse::<f32>()
            .map_err(|_| format!("--threshold: not a number: {value:?}"))?;
        if !parsed.is_finite() || !(-1.0..=1.0).contains(&parsed) {
            return Err(format!("--threshold must be in [-1, 1], got {parsed}"));
        }
        return Ok(ThresholdPolicy::Fixed {
            value: parsed,
            source: ThresholdSource::Explicit,
        });
    }

    let (value, source) = match std::env::var("FACE_ENGINE_THRESHOLD")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
    {
        Some(value) => (value, ThresholdSource::Env),
        None => (SFACE_THRESHOLD, ThresholdSource::Default1to1),
    };
    Ok(ThresholdPolicy::Fixed { value, source })
}

fn input_error(message: impl Into<String>) -> Box<dyn std::error::Error> {
    anyhow::anyhow!(message.into()).into()
}

struct Args {
    positionals: Vec<String>,
    flags: std::collections::HashMap<String, Option<String>>,
}

impl Args {
    fn parse(args: Vec<String>) -> Result<Self, String> {
        let mut positionals = Vec::new();
        let mut flags = std::collections::HashMap::new();
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            if let Some(rest) = arg.strip_prefix("--") {
                if rest.is_empty() {
                    return Err("unexpected `--`".into());
                }
                let (key, value) = match rest.split_once('=') {
                    Some((key, value)) => (key.to_string(), Some(value.to_string())),
                    None => (rest.to_string(), None),
                };
                if value.is_none()
                    && matches!(key.as_str(), "far" | "threshold" | "fpir" | "gallery")
                {
                    i += 1;
                    if i >= args.len() {
                        return Err(format!("--{key} requires a value"));
                    }
                    flags.insert(key, Some(args[i].clone()));
                } else if flags.insert(key.clone(), value).is_some() {
                    return Err(format!("duplicate flag --{key}"));
                }
            } else {
                positionals.push(arg.clone());
            }
            i += 1;
        }
        Ok(Self { positionals, flags })
    }

    fn has(&self, name: &str) -> bool {
        self.flags.contains_key(name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.flags.get(name).and_then(|value| value.as_deref())
    }

    fn ensure_only(&self, allowed: &[&str]) -> Result<(), String> {
        for key in self.flags.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(format!("unknown flag --{key}"));
            }
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse(std::env::args().skip(1).collect()).map_err(input_error)?;
    let Some(command) = args.positionals.first().cloned() else {
        usage();
    };
    let rest = &args.positionals[1..];

    let allowed: &[&str] = match command.as_str() {
        "gallery" | "stream" => &["no-gate"],
        "eval" => &["far", "gate", "json"],
        "identify" => &[
            "threshold",
            "fpir",
            "gallery",
            "gate",
            "gate-probes",
            "json",
        ],
        _ => &[],
    };
    args.ensure_only(allowed).map_err(input_error)?;

    match command.as_str() {
        "attrs" if rest.len() == 1 => attrs(&rest[0]),
        "match" if rest.len() == 2 => match_pair(&rest[0], &rest[1]),
        "gallery" if rest.len() == 2 => gallery(&args, &rest[0], &rest[1]),
        "bench" if !rest.is_empty() => bench(&rest[0]),
        "eval" if rest.len() == 1 => eval_pairs(&args, &rest[0]),
        "identify" if rest.len() == 1 => identify_command(&args, &rest[0]),
        "scan" if rest.len() == 1 => scan(&rest[0]),
        "stream" if rest.len() <= 1 => stream(&args, rest.first().map(String::as_str)),
        _ => usage(),
    }
}

fn usage() -> ! {
    eprintln!(
        "face-engine — clean-room face detection and recognition (no vendor SDK)

usage:
  face-engine attrs   <image>            detect faces, print boxes and landmarks
  face-engine match   <imageA> <imageB>  cosine similarity between two faces
  face-engine gallery <dir> <probe>      rank images in a directory against a probe
  face-engine bench   <image>            detection and embedding timings
  face-engine eval    <pairs.txt>        calibrate a threshold on labeled pairs
  face-engine identify <probes> [--gallery <dir>] [--threshold <v> | --fpir <target>]
                                        1:N identification (rank-1/5, DIR, FPIR, sweep)
  face-engine scan    <dir>              per-image face count, quality and gate (TSV)
  face-engine stream  [gallery]          read MJPEG from stdin, match each frame

models: models/yunet.onnx (detector), models/sface.onnx (recogniser), both Apache-2.0."
    );
    std::process::exit(2);
}

fn yunet_path() -> String {
    std::env::var("FACE_ENGINE_YUNET").unwrap_or_else(|_| "models/yunet.onnx".into())
}

fn sface_path() -> String {
    std::env::var("FACE_ENGINE_SFACE").unwrap_or_else(|_| "models/sface.onnx".into())
}

fn quality_thresholds() -> Result<QualityThresholds, Box<dyn std::error::Error>> {
    QualityThresholds::from_env().map_err(input_error)
}

fn load() -> Result<(Detector, Recognizer), Box<dyn std::error::Error>> {
    Ok((
        Detector::load(&yunet_path())?,
        Recognizer::load(&sface_path())?,
    ))
}

fn area(detection: &Detection) -> f32 {
    (detection.rect[2] - detection.rect[0]) * (detection.rect[3] - detection.rect[1])
}

fn largest(dets: &[Detection]) -> Option<&Detection> {
    dets.iter().max_by(|a, b| area(a).total_cmp(&area(b)))
}

fn compact_path(path: &str) -> String {
    let path = Path::new(path);
    let file = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    match path.parent().and_then(|d| d.file_name()) {
        Some(dir) => format!("{}/{}", dir.to_string_lossy(), file),
        None => file,
    }
}

struct ModelInfo {
    path: String,
    pinned: &'static str,
    actual: String,
    matched: bool,
}

impl ModelInfo {
    fn load(path: &str, pinned: &'static str) -> Self {
        let actual =
            integrity::digest(path).unwrap_or_else(|error| format!("unavailable: {error}"));
        let matched = actual == pinned;
        Self {
            path: path.to_string(),
            pinned,
            actual,
            matched,
        }
    }

    fn json(&self) -> Value {
        json!({
            "path": self.path,
            "pinned": self.pinned,
            "actual": self.actual,
            "matched": self.matched,
        })
    }
}

fn attrs(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (detector, _) = load()?;
    let img = image::open(path)?.to_rgb8();
    let t = Instant::now();
    let dets = detector.detect(&img)?;
    println!("{} face(s) in {:?}", dets.len(), t.elapsed());

    for (i, d) in dets.iter().enumerate() {
        let [x1, y1, x2, y2] = d.rect;
        println!(
            "  [{i}] score={:.3} rect=({x1:.0},{y1:.0})-({x2:.0},{y2:.0}) size={:.0}x{:.0}",
            d.score,
            x2 - x1,
            y2 - y1
        );
        for (k, p) in d.landmarks.iter().enumerate() {
            println!("       landmark[{k}] = ({:.1}, {:.1})", p[0], p[1]);
        }
    }
    Ok(())
}

fn embeddings(
    detector: &Detector,
    rec: &Recognizer,
    path: &str,
) -> Result<Option<Vec<f32>>, Box<dyn std::error::Error>> {
    let img = image::open(path)?.to_rgb8();
    let dets = detector.detect(&img)?;
    let Some(d) = largest(&dets) else {
        return Ok(None);
    };
    Ok(Some(rec.embed(&img, &d.landmarks)?))
}

fn match_pair(a: &str, b: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (detector, rec) = load()?;
    let Some(ea) = embeddings(&detector, &rec, a)? else {
        println!("{a}: no face detected");
        return Ok(());
    };
    let Some(eb) = embeddings(&detector, &rec, b)? else {
        println!("{b}: no face detected");
        return Ok(());
    };
    let sim = cosine(&ea, &eb);
    let t = threshold();
    println!(
        "cosine = {sim:.4}  ->  {} (threshold {t:.3})",
        if sim >= t { "MATCH" } else { "no match" }
    );
    Ok(())
}

fn print_enrollment_stats(label: &str, stats: &EnrollmentStats, gate: bool) {
    if gate {
        for rejection in &stats.rejections {
            eprintln!(
                "{label}: skip {} ({}; face_px={:.0}, iod={:.0}, score={:.3}, blur={:.1}, pose={:.3})",
                rejection.path.display(),
                rejection
                    .reasons
                    .iter()
                    .map(|reason| reason.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                rejection.face_px,
                rejection.iod_px,
                rejection.detection_score,
                rejection.blur,
                rejection.pose_offset
            );
        }
    }
    let counts = stats.reason_counts();
    let reasons = if counts.is_empty() {
        String::new()
    } else {
        format!(
            " ({})",
            counts
                .iter()
                .map(|(reason, count)| format!("{}={count}", reason.as_str()))
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    if gate {
        eprintln!(
            "{label}: {} enrolled, {} skipped{reasons}; {} no face, {} errors",
            stats.accepted, stats.skipped, stats.no_face, stats.errors
        );
    } else {
        eprintln!(
            "{label}: gate disabled, {} enrolled ({} would fail){reasons}; {} no face, {} errors",
            stats.accepted + stats.skipped,
            stats.skipped,
            stats.no_face,
            stats.errors
        );
    }
}

fn print_gate_thresholds(label: &str, thresholds: &QualityThresholds) {
    eprintln!(
        "{label}: gate thresholds min_face_px={:.0}, min_score={:.2}, min_blur={:.1}, max_pose={:.3}",
        thresholds.min_face_px,
        thresholds.min_detection_score,
        thresholds.min_blur,
        thresholds.max_pose_offset
    );
}

fn gallery(args: &Args, dir: &str, probe: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (detector, rec) = load()?;
    let thresholds = quality_thresholds()?;
    let gate = !args.has("no-gate");
    if gate {
        print_gate_thresholds("gallery", &thresholds);
    }
    let (entries, stats) = gallery::load_entries(
        Path::new(dir),
        false,
        IdentityMode::Path,
        &detector,
        &rec,
        &thresholds,
        Some(Path::new(probe)),
    )?;
    print_enrollment_stats("gallery", &stats, gate);
    let gallery = Gallery::from_entries(entries, gate);
    if gallery.is_empty() {
        return Err(input_error("gallery: no faces enrolled"));
    }

    let Some(ep) = embeddings(&detector, &rec, probe)? else {
        println!("{probe}: no face detected");
        return Ok(());
    };
    let t = threshold();
    for candidate in gallery.rank_images(&ep) {
        println!(
            "{:.4}  {}  {}",
            candidate.score,
            if candidate.score >= t {
                "MATCH   "
            } else {
                "no match"
            },
            candidate.path.display()
        );
    }
    Ok(())
}

fn collect_images(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(read_dir) = std::fs::read_dir(dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_images(&path, out);
            } else if path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(|extension| {
                    matches!(
                        extension.to_ascii_lowercase().as_str(),
                        "jpg" | "jpeg" | "png"
                    )
                })
                .unwrap_or(false)
            {
                out.push(path);
            }
        }
    }
}

fn scan(dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    let detector = Detector::load(&yunet_path())?;
    let thresholds = quality_thresholds()?;
    let mut entries = Vec::new();
    collect_images(Path::new(dir), &mut entries);
    entries.sort();

    println!("path\tfaces\tbest_score\tlargest_px\tface_px\tiod_px\tblur\tpose\tgate\treasons");
    for path in entries {
        let img = match image::open(&path) {
            Ok(image) => image.to_rgb8(),
            Err(_) => continue,
        };
        let dets = detector.detect(&img)?;
        if dets.is_empty() {
            println!("{}\t0\t0.000\t0\t\t\t\t\tno_face\t", path.display());
            continue;
        }
        let best_score = dets
            .iter()
            .map(|detection| detection.score)
            .fold(0.0f32, f32::max);
        let largest = largest(&dets).expect("non-empty detections");
        let largest_px = area_side(largest);
        let quality = quality::assess(&img, largest, &thresholds);
        println!(
            "{}\t{}\t{best_score:.3}\t{largest_px}\t{:.0}\t{:.1}\t{:.1}\t{:.3}\t{}\t{}",
            path.display(),
            dets.len(),
            quality.face_px,
            quality.iod_px,
            quality.blur,
            quality.pose_offset,
            quality.gate_label(),
            quality.gate.reason_labels()
        );
    }
    Ok(())
}

fn area_side(detection: &Detection) -> i32 {
    (detection.rect[2] - detection.rect[0]).max(detection.rect[3] - detection.rect[1]) as i32
}

fn stream(args: &Args, gallery_dir: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    use face_engine::mjpeg::{resync, split, Frame};
    use std::io::Read;

    let (detector, rec) = load()?;
    let thresholds = quality_thresholds()?;
    let gate = !args.has("no-gate");
    if gate {
        print_gate_thresholds("stream", &thresholds);
    }

    let mut gallery = Gallery::new();
    if let Some(dir) = gallery_dir {
        let (entries, stats) = gallery::load_entries(
            Path::new(dir),
            true,
            IdentityMode::Path,
            &detector,
            &rec,
            &thresholds,
            None,
        )?;
        print_enrollment_stats("stream", &stats, gate);
        gallery = Gallery::from_entries(entries, gate);
        if gallery.is_empty() {
            eprintln!("stream: no reference faces; detection-only mode");
        }
    }

    let t = threshold();
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    let mut stdin = std::io::stdin();
    let mut frame_no = 0usize;

    loop {
        // Emit every complete frame currently buffered.
        loop {
            match split(&buf) {
                Frame::Complete(n) => {
                    let jpeg = buf[..n].to_vec();
                    buf.drain(..n);
                    frame_no += 1;
                    process_frame(&detector, &rec, &jpeg, frame_no, &gallery, t);
                }
                Frame::Incomplete => break,
                Frame::NotJpeg => {
                    let skip = resync(&buf).max(1);
                    buf.drain(..skip);
                }
            }
        }
        let read = stdin.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..read]);
    }
    Ok(())
}

fn process_frame(
    detector: &Detector,
    rec: &Recognizer,
    jpeg: &[u8],
    frame_no: usize,
    gallery: &Gallery,
    threshold: f32,
) {
    let Ok(img) = image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg) else {
        eprintln!("frame {frame_no}: decode failed");
        return;
    };
    let rgb = img.to_rgb8();
    let Ok(dets) = detector.detect(&rgb) else {
        return;
    };

    let Some(best) = largest(&dets) else {
        println!("frame {frame_no}: no face");
        return;
    };

    if gallery.is_empty() {
        println!(
            "frame {frame_no}: {} face(s), best score {:.3}",
            dets.len(),
            best.score
        );
        return;
    }

    match rec.embed(&rgb, &best.landmarks) {
        Ok(emb) => {
            let candidates = gallery.rank_images(&emb);
            if let Some(top) = candidates.first() {
                println!(
                    "frame {frame_no}: {} face(s) best {:.4} {} {}",
                    dets.len(),
                    top.score,
                    if top.score >= threshold {
                        "MATCH"
                    } else {
                        "no-match"
                    },
                    top.path.display()
                );
            }
        }
        Err(_) => println!("frame {frame_no}: embed failed"),
    }
}

fn bench(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (detector, rec) = load()?;
    let img = image::open(path)?.to_rgb8();

    let t = Instant::now();
    let dets = detector.detect(&img)?;
    let t_detect = t.elapsed();

    let Some(d) = largest(&dets) else {
        println!("no face detected");
        return Ok(());
    };

    let t = Instant::now();
    let emb = rec.embed(&img, &d.landmarks)?;
    let t_embed = t.elapsed();

    let t = Instant::now();
    let _dets2 = detector.detect(&img)?;
    let t_detect2 = t.elapsed();

    println!("detect (first)  : {:>8.1} ms", t_detect.as_secs_f64() * 1e3);
    println!(
        "embed           : {:>8.1} ms ({} dims)",
        t_embed.as_secs_f64() * 1e3,
        emb.len()
    );
    println!(
        "detect (warm)   : {:>8.1} ms",
        t_detect2.as_secs_f64() * 1e3
    );
    println!(
        "pipeline        : {:>8.1} ms",
        (t_detect + t_embed).as_secs_f64() * 1e3
    );
    Ok(())
}

fn parse_fars(value: Option<&str>) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let Some(value) = value else {
        return Ok(DEFAULT_FARS.to_vec());
    };
    let mut fars = Vec::new();
    for part in value.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let far = part
            .parse::<f32>()
            .map_err(|_| input_error(format!("--far: not a number: {part:?}")))?;
        if !(0.0..=1.0).contains(&far) {
            return Err(input_error(format!("--far must be in [0, 1], got {far}")));
        }
        fars.push(far);
    }
    if fars.is_empty() {
        return Err(input_error("--far: no values"));
    }
    Ok(fars)
}

fn eval_pairs(args: &Args, pairs: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dataset_root = Path::new(pairs).parent().unwrap_or_else(|| Path::new("."));
    let dataset = DatasetMeta::load(dataset_root).map_err(input_error)?;
    let (detector, rec) = load()?;
    let thresholds = quality_thresholds()?;
    let far_list = parse_fars(args.value("far"))?;
    let threshold = threshold();
    let (results, report, secs) = eval::evaluate_with(&detector, &rec, &thresholds, pairs)?;
    let gated = if args.has("gate") {
        Some(gated_report(&results, &report.missed))
    } else {
        None
    };
    let detector_info = ModelInfo::load(&yunet_path(), integrity::YUNET_SHA256);
    let recognizer_info = ModelInfo::load(&sface_path(), integrity::SFACE_SHA256);

    if args.has("json") {
        let mut value = eval_json(
            args,
            &results,
            &report,
            &gated,
            &far_list,
            secs,
            &detector_info,
            &recognizer_info,
            threshold,
            &thresholds,
        );
        value["dataset"] = dataset.json();
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }

    println!("{:<6} {:<8} {:<34} B", "label", "cosine", "A");
    for result in &results {
        println!(
            "{:<6} {:<8.4} {:<34} {}",
            if result.same { "same" } else { "diff" },
            result.score,
            compact_path(&result.a),
            compact_path(&result.b)
        );
    }

    println!();
    summarize("genuine", &report.genuine);
    summarize("impostor", &report.impostor);
    println!("AUC              : {:.4}", report.auc());
    if let Some((t, err)) = report.eer_threshold() {
        println!("EER threshold    : {t:.3}  (error {:.1}%)", err * 100.0);
    }
    print_operating_points("", &report, &far_list);

    let (size_bins, score_bins) = eval::bins(&results);
    print_bins("face-size bins (worse image per pair)", &size_bins);
    print_bins("detection-score bins (worse image per pair)", &score_bins);

    print_provenance(
        &detector_info,
        &recognizer_info,
        threshold,
        &thresholds,
        args.has("gate"),
        "verification",
    );
    print_dataset(&dataset);

    if let Some(gated) = &gated {
        println!();
        println!(
            "gated            : excluded {} pair(s), {} image(s)",
            gated.excluded_pairs, gated.excluded_images
        );
        if !gated.excluded_details.is_empty() {
            for (path, quality) in &gated.excluded_details {
                println!(
                    "gated excluded   : {path} ({}; face_px={:.0}, score={:.3}, blur={:.1}, pose={:.3})",
                    quality.gate.reason_labels(),
                    quality.face_px,
                    quality.detection_score,
                    quality.blur,
                    quality.pose_offset
                );
            }
        }
        summarize("gated genuine", &gated.report.genuine);
        summarize("gated impostor", &gated.report.impostor);
        println!("gated AUC        : {:.4}", gated.report.auc());
        if let Some((t, err)) = gated.report.eer_threshold() {
            println!("gated EER        : {t:.3}  (error {:.1}%)", err * 100.0);
        }
        print_operating_points("gated ", &gated.report, &far_list);
    }

    if !report.missed.is_empty() {
        println!("missed pairs     : {}", report.missed.len());
        for missed in &report.missed {
            println!("  {missed}");
        }
    }
    println!("elapsed          : {secs:.1} s");
    Ok(())
}

fn summarize(name: &str, values: &[f32]) {
    if values.is_empty() {
        println!("{name:<17}: none");
        return;
    }
    println!(
        "{name:<17}: n={:<3} mean={:.4} std={:.4} min={:.4} max={:.4}",
        values.len(),
        Report::mean(values),
        Report::std(values),
        Report::min(values),
        Report::max(values)
    );
}

fn print_operating_points(prefix: &str, report: &Report, fars: &[f32]) {
    let points = report.operating_points(fars);
    if points.is_empty() {
        println!("{prefix}TAR@FAR        : none");
        return;
    }
    for point in points {
        let underpowered = if point.underpowered {
            "  [underpowered]"
        } else {
            ""
        };
        println!(
            "{prefix}TAR@FAR={:<6.4}: {:.4}  (threshold {:.4}; genuine {}/{} CI {:.4}-{:.4}; impostor {}/{} CI {:.4}-{:.4}){underpowered}",
            point.far_target,
            point.tar,
            point.threshold,
            point.tar_count,
            point.genuine_n,
            point.tar_ci.low,
            point.tar_ci.high,
            point.far_count,
            point.impostor_n,
            point.far_ci.low,
            point.far_ci.high
        );
    }
}

fn mean_text(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.4}")
    } else {
        "n/a".to_string()
    }
}

fn auc_text(value: f32) -> String {
    if value.is_finite() {
        format!("{value:.4}")
    } else {
        "n/a".to_string()
    }
}

fn print_bins(title: &str, rows: &[BinRow]) {
    println!("{title}");
    for row in rows {
        if row.is_empty() {
            println!("  {:<8} : empty", row.label);
            continue;
        }
        println!(
            "  {:<8} : n={:<4} genuine n={:<3} mean={}  impostor n={:<4} mean={}  AUC={}",
            row.label,
            row.n(),
            row.genuine.len(),
            mean_text(row.genuine_mean()),
            row.impostor.len(),
            mean_text(row.impostor_mean()),
            auc_text(row.auc())
        );
    }
}

fn finite(value: f32) -> Option<f32> {
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

fn summary_json(values: &[f32]) -> Value {
    json!({
        "n": values.len(),
        "mean": finite(Report::mean(values)),
        "std": finite(Report::std(values)),
        "min": values.iter().copied().reduce(f32::min).and_then(finite),
        "max": values.iter().copied().reduce(f32::max).and_then(finite),
    })
}

fn operating_point_json(point: &OperatingPoint) -> Value {
    json!({
        "far_target": point.far_target,
        "far_achieved": point.far_achieved,
        "tar": point.tar,
        "threshold": point.threshold,
        "genuine_n": point.genuine_n,
        "impostor_n": point.impostor_n,
        "tar_count": point.tar_count,
        "far_count": point.far_count,
        "tar_ci": [point.tar_ci.low, point.tar_ci.high],
        "far_ci": [point.far_ci.low, point.far_ci.high],
        "underpowered": point.underpowered,
    })
}

fn bins_json(rows: &[BinRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|row| {
                json!({
                    "label": row.label,
                    "empty": row.is_empty(),
                    "n": row.n(),
                    "genuine_n": row.genuine.len(),
                    "impostor_n": row.impostor.len(),
                    "genuine_mean": finite(row.genuine_mean()),
                    "impostor_mean": finite(row.impostor_mean()),
                    "auc": finite(row.auc()),
                })
            })
            .collect(),
    )
}

fn verification_json(report: &Report, results: &[PairResult], fars: &[f32]) -> Value {
    let (size_bins, score_bins) = eval::bins(results);
    json!({
        "auc": finite(report.auc()),
        "eer": report.eer_threshold().map(|(threshold, error)| json!({
            "threshold": threshold,
            "error": error,
        })),
        "genuine": summary_json(&report.genuine),
        "impostor": summary_json(&report.impostor),
        "operating_points": report
            .operating_points(fars)
            .iter()
            .map(operating_point_json)
            .collect::<Vec<_>>(),
        "bins": {
            "face_px": bins_json(&size_bins),
            "detection_score": bins_json(&score_bins),
        },
    })
}

fn excluded_json(gated: &Option<GatedReport>) -> Value {
    Value::Array(
        gated
            .as_ref()
            .map(|gated| {
                gated
                    .excluded_details
                    .iter()
                    .map(|(path, quality)| {
                        json!({
                            "path": path,
                            "reasons": quality.gate.reasons.iter().map(|reason| reason.as_str()).collect::<Vec<_>>(),
                            "face_px": quality.face_px,
                            "detection_score": quality.detection_score,
                            "blur": quality.blur,
                            "pose_offset": quality.pose_offset,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    )
}

#[allow(clippy::too_many_arguments)]
fn eval_json(
    args: &Args,
    results: &[PairResult],
    report: &Report,
    gated: &Option<GatedReport>,
    fars: &[f32],
    secs: f64,
    detector_info: &ModelInfo,
    recognizer_info: &ModelInfo,
    threshold: f32,
    thresholds: &QualityThresholds,
) -> Value {
    let (excluded_pairs, excluded_images) = gated
        .as_ref()
        .map(|g| (g.excluded_pairs, g.excluded_images))
        .unwrap_or((0, 0));
    json!({
        "schema_version": 1,
        "protocol": "verification",
        "models": {
            "detector": detector_info.json(),
            "recognizer": recognizer_info.json(),
        },
        "threshold": threshold,
        "gate": {
            "enabled": args.has("gate"),
            "thresholds": {
                "min_face_px": thresholds.min_face_px,
                "min_detection_score": thresholds.min_detection_score,
                "min_blur": thresholds.min_blur,
                "max_pose_offset": thresholds.max_pose_offset,
            },
            "excluded_pairs": excluded_pairs,
            "excluded_images": excluded_images,
            "excluded": excluded_json(gated),
        },
        "verification": verification_json(report, results, fars),
        "gated": gated
            .as_ref()
            .map(|g| verification_json(&g.report, &g.accepted, fars)),
        "counts": {
            "pairs": results.len(),
            "missed": report.missed.len(),
        },
        "elapsed_s": secs,
    })
}

fn print_dataset(dataset: &DatasetMeta) {
    if dataset.labelled {
        println!("dataset          : {} {}", dataset.name, dataset.version);
    } else {
        println!("dataset          : {}", dataset.name);
    }
    if !dataset.source.is_empty() {
        println!("source           : {}", dataset.source);
    }
    if !dataset.licence.is_empty() {
        println!("licence          : {}", dataset.licence);
    }
    if !dataset.notes.is_empty() {
        println!("notes            : {}", dataset.notes);
    }
}

fn print_provenance(
    detector_info: &ModelInfo,
    recognizer_info: &ModelInfo,
    threshold: f32,
    thresholds: &QualityThresholds,
    gate: bool,
    protocol: &str,
) {
    println!(
        "detector         : {} sha256={} (pinned match: {})",
        detector_info.path, detector_info.actual, detector_info.matched
    );
    println!(
        "recognizer       : {} sha256={} (pinned match: {})",
        recognizer_info.path, recognizer_info.actual, recognizer_info.matched
    );
    println!("match threshold  : {threshold:.3}");
    println!(
        "quality gate     : {} (min_face_px={:.0}, min_score={:.2}, min_blur={:.1}, max_pose={:.3})",
        if gate { "enabled" } else { "disabled" },
        thresholds.min_face_px,
        thresholds.min_detection_score,
        thresholds.min_blur,
        thresholds.max_pose_offset
    );
    println!("protocol         : {protocol}");
}

fn identify_command(args: &Args, dir: &str) -> Result<(), Box<dyn std::error::Error>> {
    let dataset = DatasetMeta::load(Path::new(dir)).map_err(input_error)?;
    let (detector, rec) = load()?;
    let thresholds = quality_thresholds()?;
    let gallery_dir = args.value("gallery");
    let protocol = if gallery_dir.is_some() {
        Protocol::Disjoint
    } else {
        Protocol::SelfGallery
    };
    let policy = threshold_policy(args, gallery_dir.is_some()).map_err(input_error)?;

    let start = Instant::now();
    let gallery_root = gallery_dir.unwrap_or(dir);
    let (gallery_entries, gallery_stats) = gallery::load_entries(
        Path::new(gallery_root),
        true,
        IdentityMode::TopLevel,
        &detector,
        &rec,
        &thresholds,
        None,
    )?;
    let (probe_entries, probe_stats) = if gallery_dir.is_some() {
        let (entries, stats) = gallery::load_entries(
            Path::new(dir),
            true,
            IdentityMode::TopLevel,
            &detector,
            &rec,
            &thresholds,
            None,
        )?;
        (entries, Some(stats))
    } else {
        (gallery_entries.clone(), None)
    };

    let gallery_identities: std::collections::BTreeSet<String> = gallery_entries
        .iter()
        .map(|entry| entry.identity.clone())
        .collect();
    if gallery_identities.len() < 2 {
        return Err(input_error(format!(
            "identify: need at least two gallery identities, found {}",
            gallery_identities.len()
        )));
    }

    if gallery_dir.is_some() {
        print_enrollment_stats("identify gallery", &gallery_stats, args.has("gate"));
        if let Some(stats) = &probe_stats {
            if args.has("gate-probes") {
                print_enrollment_stats("identify probes", stats, true);
            }
        }
    } else {
        print_enrollment_stats("identify", &gallery_stats, args.has("gate"));
    }

    let ungated_gallery = Gallery::from_entries(gallery_entries.clone(), false);
    let gated_gallery = if args.has("gate") {
        Some(Gallery::from_entries(gallery_entries, true))
    } else {
        None
    };
    if let Some(gated) = &gated_gallery {
        if gated.is_empty() {
            return Err(input_error(
                "identify: quality gate excludes every gallery image",
            ));
        }
        let gated_identities: std::collections::BTreeSet<&str> = gated
            .entries
            .iter()
            .map(|entry| entry.identity.as_str())
            .collect();
        if gated_identities.len() < 2 {
            return Err(input_error(
                "identify: quality gate leaves fewer than two identities",
            ));
        }
    }

    let probes: Vec<_> = if args.has("gate-probes") {
        probe_entries
            .iter()
            .filter(|entry| entry.quality.gate.accepted)
            .cloned()
            .collect()
    } else {
        probe_entries.clone()
    };
    if probes.is_empty() {
        return Err(input_error("identify: no probes remain"));
    }
    let rejected_probes = probe_entries.len() - probes.len();

    if gallery_dir.is_some() {
        let overlaps = identify::overlapping_paths(&ungated_gallery, &probes);
        if !overlaps.is_empty() {
            eprintln!(
                "warning: {} probe path(s) also appear in the gallery; first: {}",
                overlaps.len(),
                overlaps[0].display()
            );
        }
    }

    let options = |policy: ThresholdPolicy| EvaluateOptions {
        protocol,
        policy,
        gallery_identities_before_gate: gallery_identities.len(),
    };
    let (ungated, gated) = match (&gated_gallery, policy) {
        (Some(gated_entries), ThresholdPolicy::TargetFpir { .. }) => {
            let ungated_unknown = identify::unknown_probe_count(&probes, &ungated_gallery);
            let gated_unknown = identify::unknown_probe_count(&probes, gated_entries);
            if ungated_unknown == 0 && gated_unknown == 0 {
                return Err(input_error(
                    "--fpir: no unknown probes in either the ungated or gated gallery; \
                     FPIR is undefined",
                ));
            }
            if ungated_unknown == 0 {
                let gated_report = identify::evaluate(&probes, gated_entries, options(policy))
                    .map_err(input_error)?;
                let ungated_report = identify::evaluate(
                    &probes,
                    &ungated_gallery,
                    options(ThresholdPolicy::Fixed {
                        value: gated_report.threshold,
                        source: ThresholdSource::TargetFpir,
                    }),
                )
                .map_err(input_error)?;
                (ungated_report, Some(gated_report))
            } else if gated_unknown == 0 {
                let ungated_report = identify::evaluate(&probes, &ungated_gallery, options(policy))
                    .map_err(input_error)?;
                let gated_report = identify::evaluate(
                    &probes,
                    gated_entries,
                    options(ThresholdPolicy::Fixed {
                        value: ungated_report.threshold,
                        source: ThresholdSource::TargetFpir,
                    }),
                )
                .map_err(input_error)?;
                (ungated_report, Some(gated_report))
            } else {
                let ungated_report = identify::evaluate(&probes, &ungated_gallery, options(policy))
                    .map_err(input_error)?;
                let gated_report = identify::evaluate(&probes, gated_entries, options(policy))
                    .map_err(input_error)?;
                (ungated_report, Some(gated_report))
            }
        }
        (Some(gated_entries), _) => {
            let ungated_report = identify::evaluate(&probes, &ungated_gallery, options(policy))
                .map_err(input_error)?;
            let gated_report =
                identify::evaluate(&probes, gated_entries, options(policy)).map_err(input_error)?;
            (ungated_report, Some(gated_report))
        }
        (None, _) => {
            let ungated_report = identify::evaluate(&probes, &ungated_gallery, options(policy))
                .map_err(input_error)?;
            (ungated_report, None)
        }
    };
    let threshold = ungated.threshold;

    let detector_info = ModelInfo::load(&yunet_path(), integrity::YUNET_SHA256);
    let recognizer_info = ModelInfo::load(&sface_path(), integrity::SFACE_SHA256);
    let elapsed = start.elapsed().as_secs_f64();

    if args.has("json") {
        let mut value = identify_json(
            args,
            &ungated,
            &gated,
            &gallery_stats,
            &thresholds,
            rejected_probes,
            &detector_info,
            &recognizer_info,
            elapsed,
        );
        value["dataset"] = dataset.json();
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }

    if rejected_probes > 0 {
        println!("probes rejected  : {rejected_probes}");
    }
    print_identify_report("", &ungated);
    if let Some(gated) = &gated {
        println!();
        println!(
            "gated            : excluded {} gallery image(s), {} probe(s) rejected",
            gallery_stats.skipped, rejected_probes
        );
        print_identify_report("gated ", gated);
    }
    print_provenance(
        &detector_info,
        &recognizer_info,
        threshold,
        &thresholds,
        args.has("gate"),
        "identification",
    );
    print_dataset(&dataset);
    println!("elapsed          : {elapsed:.1} s");
    Ok(())
}

fn format_fraction(count: usize, denominator: usize, rate: Option<f32>) -> String {
    match rate {
        Some(rate) => format!("{count}/{denominator} ({:.1}%)", rate * 100.0),
        None => format!("{count}/{denominator} (n/a)"),
    }
}

fn format_fraction_with_ci(count: usize, denominator: usize, rate: Option<f32>) -> String {
    match rate {
        Some(rate) => {
            let ci = metrics::wilson(count, denominator);
            format!(
                "{count}/{denominator} ({:.1}%, 95% CI {:.1}-{:.1}%)",
                rate * 100.0,
                ci.low * 100.0,
                ci.high * 100.0
            )
        }
        None => format!("{count}/{denominator} (n/a)"),
    }
}

fn print_identify_report(prefix: &str, report: &IdentifyReport) {
    let simulation = if report.fpir_simulated {
        " (leave-one-identity-out simulation)"
    } else {
        ""
    };
    println!(
        "{prefix}protocol         : {}{simulation}",
        report.protocol.as_str()
    );
    println!(
        "{prefix}gallery          : {} identities ({} before gate)",
        report.gallery_identities, report.gallery_identities_before_gate
    );
    println!(
        "{prefix}probes           : {} ({} known, {} unknown; {} closed-set, {} skipped)",
        report.probes,
        report.known_probes,
        report.unknown_probes,
        report.closed_probes,
        report.skipped
    );
    println!("{prefix}identities       : {}", report.identities);
    println!(
        "{prefix}rank-1           : {}",
        format_fraction(report.rank.rank1, report.closed_probes, report.rank1_rate())
    );
    println!(
        "{prefix}rank-5           : {}",
        format_fraction(report.rank.rank5, report.closed_probes, report.rank5_rate())
    );
    println!(
        "{prefix}DIR@{:.3}        : {}",
        report.threshold,
        format_fraction_with_ci(report.dir, report.dir_denominator(), report.dir_rate())
    );
    println!(
        "{prefix}FPIR{} : {}",
        if report.fpir_simulated {
            " (simulated)"
        } else {
            ""
        },
        format_fraction_with_ci(report.fpir, report.fpir_denominator(), report.fpir_rate())
    );
    println!(
        "{prefix}operating point  : {:.3} ({})",
        report.threshold,
        report.threshold_source.as_str()
    );
    println!("{prefix}sweep:");
    println!(
        "  {:>9}  {:<42}  {:<42}",
        "threshold", "DIR (95% CI)", "FPIR (95% CI)"
    );
    for point in &report.sweep {
        println!(
            "  {:>9.3}  {:<42}  {:<42}",
            point.threshold,
            format_fraction_with_ci(point.dir, point.dir_denominator, point.dir_rate()),
            format_fraction_with_ci(point.fpir, point.fpir_denominator, point.fpir_rate())
        );
    }
    println!("{prefix}per-identity:");
    println!(
        "  {:<24} {:>6} {:>6} {:>5} {:>5} {:>5}",
        "identity", "probes", "rank1", "dir", "fpir", "skip"
    );
    for row in &report.by_identity {
        println!(
            "  {:<24} {:>6} {:>6} {:>5} {:>5} {:>5}",
            row.identity, row.probes, row.rank1, row.dir, row.fpir, row.skipped
        );
    }
    print_identity_bins(prefix, "face-size bins", &report.size_bins);
    print_identity_bins(prefix, "detection-score bins", &report.score_bins);
    print_identify_failures(prefix, report);
}

fn print_identify_failures(prefix: &str, report: &IdentifyReport) {
    let mut printed = false;
    for record in &report.records {
        let dir_miss = record.known && record.rank.is_some() && !record.dir_accepted;
        let fpir_false = if report.fpir_simulated {
            record.open_false
        } else {
            !record.known && record.open_false
        };
        if !dir_miss && !fpir_false {
            continue;
        }
        if !printed {
            println!("{prefix}failures:");
            printed = true;
        }
        let reasons = if record.quality_reasons.is_empty() {
            String::new()
        } else {
            format!(
                " reasons={}",
                record
                    .quality_reasons
                    .iter()
                    .map(|reason| reason.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        println!(
            "  identity={} path={} rank={} top={} {} open={} {} q(face_px={:.0}, iod={:.0}, blur={:.1}, pose={:.3}, score={:.3}){}",
            record.identity,
            record.path.display(),
            record
                .rank
                .map(|rank| rank.to_string())
                .unwrap_or_else(|| "-".into()),
            record.top_identity.as_deref().unwrap_or("-"),
            record
                .top_score
                .map(|score| format!("{score:.3}"))
                .unwrap_or_else(|| "-".into()),
            record.open_identity.as_deref().unwrap_or("-"),
            record
                .open_score
                .map(|score| format!("{score:.3}"))
                .unwrap_or_else(|| "-".into()),
            record.face_px,
            record.iod_px,
            record.blur,
            record.pose_offset,
            record.detection_score,
            reasons
        );
    }
}

fn print_identity_bins(prefix: &str, title: &str, bins: &[IdentityBin]) {
    println!("{prefix}{title}");
    for bin in bins {
        if bin.is_empty() {
            println!("  {:<8} : empty", bin.label);
            continue;
        }
        let rank1 = if bin.closed_probes == 0 {
            "n/a".to_string()
        } else {
            format!("{}/{}", bin.rank1, bin.closed_probes)
        };
        println!(
            "  {:<8} : probes={:<3} closed={:<3} rank1={:<8} dir={:<3} fpir={:<3}",
            bin.label, bin.probes, bin.closed_probes, rank1, bin.dir, bin.fpir
        );
    }
}

fn rate_json(count: usize, total: usize) -> Option<f32> {
    if total == 0 {
        None
    } else {
        finite(count as f32 / total as f32)
    }
}

fn identity_bin_json(bin: &IdentityBin) -> Value {
    json!({
        "label": bin.label,
        "empty": bin.is_empty(),
        "probes": bin.probes,
        "closed_probes": bin.closed_probes,
        "rank1": bin.rank1,
        "dir": bin.dir,
        "fpir": bin.fpir,
        "rank1_rate": rate_json(bin.rank1, bin.closed_probes),
    })
}

fn ci_json(count: usize, total: usize) -> Value {
    if total == 0 {
        Value::Null
    } else {
        let ci = metrics::wilson(count, total);
        json!([ci.low, ci.high])
    }
}

fn identify_report_json(report: &IdentifyReport) -> Value {
    let dir_denominator = report.dir_denominator();
    let fpir_denominator = report.fpir_denominator();
    json!({
        "protocol": report.protocol.as_str(),
        "fpir_simulated": report.fpir_simulated,
        "gallery_identities": report.gallery_identities,
        "gallery_identities_before_gate": report.gallery_identities_before_gate,
        "identities": report.identities,
        "probes": report.probes,
        "known_probes": report.known_probes,
        "unknown_probes": report.unknown_probes,
        "closed_probes": report.closed_probes,
        "skipped": report.skipped,
        "threshold": report.threshold,
        "threshold_source": report.threshold_source.as_str(),
        "operating_point": {
            "threshold": report.threshold,
            "source": report.threshold_source.as_str(),
            "underpowered": report.underpowered,
            "dir": {
                "n": report.dir,
                "denominator": dir_denominator,
                "rate": rate_json(report.dir, dir_denominator),
                "ci": ci_json(report.dir, dir_denominator),
            },
            "fpir": {
                "n": report.fpir,
                "denominator": fpir_denominator,
                "rate": rate_json(report.fpir, fpir_denominator),
                "ci": ci_json(report.fpir, fpir_denominator),
                "defined": report.fpir_defined(),
                "simulated": report.fpir_simulated,
            },
        },
        "rank1": {
            "n": report.rank.rank1,
            "denominator": report.closed_probes,
            "rate": rate_json(report.rank.rank1, report.closed_probes),
            "ci": ci_json(report.rank.rank1, report.closed_probes),
        },
        "rank5": {
            "n": report.rank.rank5,
            "denominator": report.closed_probes,
            "rate": rate_json(report.rank.rank5, report.closed_probes),
            "ci": ci_json(report.rank.rank5, report.closed_probes),
        },
        "dir": {
            "n": report.dir,
            "denominator": dir_denominator,
            "rate": rate_json(report.dir, dir_denominator),
            "ci": ci_json(report.dir, dir_denominator),
        },
        "fpir": {
            "n": report.fpir,
            "denominator": fpir_denominator,
            "rate": rate_json(report.fpir, fpir_denominator),
            "ci": ci_json(report.fpir, fpir_denominator),
            "defined": report.fpir_defined(),
            "simulated": report.fpir_simulated,
        },
        "sweep": report.sweep.iter().map(|point| json!({
            "threshold": point.threshold,
            "dir": {
                "n": point.dir,
                "denominator": point.dir_denominator,
                "rate": point.dir_rate(),
                "ci": ci_json(point.dir, point.dir_denominator),
            },
            "fpir": {
                "n": point.fpir,
                "denominator": point.fpir_denominator,
                "rate": point.fpir_rate(),
                "ci": ci_json(point.fpir, point.fpir_denominator),
            },
        })).collect::<Vec<_>>(),
        "probe_records": report.records.iter().map(|record| json!({
            "identity": record.identity,
            "path": record.path.display().to_string(),
            "known": record.known,
            "rank": record.rank,
            "top_identity": record.top_identity,
            "top_score": record.top_score,
            "dir_accepted": record.dir_accepted,
            "open_false": record.open_false,
            "open_identity": record.open_identity,
            "open_score": record.open_score,
            "face_px": record.face_px,
            "iod_px": record.iod_px,
            "detection_score": record.detection_score,
            "blur": record.blur,
            "pose_offset": record.pose_offset,
            "quality_accepted": record.quality_accepted,
            "quality_reasons": record.quality_reasons.iter().map(|reason| reason.as_str()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "per_identity": report.by_identity.iter().map(|row| json!({
            "identity": row.identity,
            "probes": row.probes,
            "closed_probes": row.closed_probes,
            "rank1": row.rank1,
            "rank5": row.rank5,
            "dir": row.dir,
            "fpir": row.fpir,
            "skipped": row.skipped,
        })).collect::<Vec<_>>(),
        "bins": {
            "face_px": report.size_bins.iter().map(identity_bin_json).collect::<Vec<_>>(),
            "detection_score": report.score_bins.iter().map(identity_bin_json).collect::<Vec<_>>(),
        },
    })
}

#[allow(clippy::too_many_arguments)]
fn identify_json(
    args: &Args,
    ungated: &IdentifyReport,
    gated: &Option<IdentifyReport>,
    stats: &EnrollmentStats,
    thresholds: &QualityThresholds,
    rejected_probes: usize,
    detector_info: &ModelInfo,
    recognizer_info: &ModelInfo,
    elapsed: f64,
) -> Value {
    let gate_enabled = args.has("gate");
    let would_fail_images = stats.skipped;
    // Keep the historical meaning of this field: gate-rejected images, whether or not
    // the gate actually ran. `excluded_by_gate` is the strict count for this run.
    let excluded_images = would_fail_images;
    let excluded_by_gate = if gate_enabled { would_fail_images } else { 0 };
    let excluded: Vec<Value> = if gate_enabled {
        stats
            .rejections
            .iter()
            .map(|rejection| {
                json!({
                    "path": rejection.path.display().to_string(),
                    "reasons": rejection.reasons.iter().map(|reason| reason.as_str()).collect::<Vec<_>>(),
                    "face_px": rejection.face_px,
                    "iod_px": rejection.iod_px,
                    "detection_score": rejection.detection_score,
                    "blur": rejection.blur,
                    "pose_offset": rejection.pose_offset,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    json!({
        "schema_version": 1,
        "protocol": "identification",
        "models": {
            "detector": detector_info.json(),
            "recognizer": recognizer_info.json(),
        },
        "threshold": ungated.threshold,
        "threshold_source": ungated.threshold_source.as_str(),
        "gate": {
            "enabled": gate_enabled,
            "thresholds": {
                "min_face_px": thresholds.min_face_px,
                "min_detection_score": thresholds.min_detection_score,
                "min_blur": thresholds.min_blur,
                "max_pose_offset": thresholds.max_pose_offset,
            },
            "excluded_images": excluded_images,
            "excluded_by_gate": excluded_by_gate,
            "would_fail_images": would_fail_images,
            "rejected_probes": rejected_probes,
            "excluded": excluded,
        },
        "identification": {
            "ungated": identify_report_json(ungated),
            "gated": gated.as_ref().map(identify_report_json),
        },
        "counts": {
            "gallery_identities": ungated.gallery_identities_before_gate,
            "identities": ungated.identities,
            "probes": ungated.probes,
            "known_probes": ungated.known_probes,
            "unknown_probes": ungated.unknown_probes,
            "closed_probes": ungated.closed_probes,
        },
        "elapsed_s": elapsed,
    })
}
