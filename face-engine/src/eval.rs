//! Calibration harness: compare labeled pairs and report separation.

use crate::metrics::{self, OperatingPoint};
use crate::quality::{self, Quality, QualityThresholds};
use crate::sface::cosine;
use crate::sface::Recognizer;
use crate::yunet::Detector;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

type CachedEmbedding = Option<(Vec<f32>, Quality)>;
type EmbeddingResult = Result<CachedEmbedding, Box<dyn std::error::Error>>;

#[derive(Clone)]
pub struct PairResult {
    pub same: bool,
    pub score: f32,
    pub a: String,
    pub b: String,
    pub quality_a: Quality,
    pub quality_b: Quality,
}

#[derive(Debug)]
pub struct Report {
    pub genuine: Vec<f32>,
    pub impostor: Vec<f32>,
    pub missed: Vec<String>,
}

impl Report {
    pub fn from_scores(genuine: Vec<f32>, impostor: Vec<f32>, missed: Vec<String>) -> Self {
        Self {
            genuine,
            impostor,
            missed,
        }
    }

    pub fn from_results(results: &[PairResult], missed: Vec<String>) -> Self {
        let mut genuine = Vec::new();
        let mut impostor = Vec::new();
        for result in results {
            if result.same {
                genuine.push(result.score);
            } else {
                impostor.push(result.score);
            }
        }
        Self::from_scores(genuine, impostor, missed)
    }

    pub fn mean(v: &[f32]) -> f32 {
        if v.is_empty() {
            f32::NAN
        } else {
            v.iter().sum::<f32>() / v.len() as f32
        }
    }

    pub fn min(v: &[f32]) -> f32 {
        v.iter().copied().fold(f32::INFINITY, f32::min)
    }

    pub fn max(v: &[f32]) -> f32 {
        v.iter().copied().fold(f32::NEG_INFINITY, f32::max)
    }

    pub fn std(v: &[f32]) -> f32 {
        if v.len() < 2 {
            return 0.0;
        }
        let m = Self::mean(v);
        (v.iter().map(|x| (x - m) * (x - m)).sum::<f32>() / (v.len() as f32 - 1.0)).sqrt()
    }

    /// AUC of the genuine-vs-impostor score distribution (0.5 = chance).
    pub fn auc(&self) -> f32 {
        if self.genuine.is_empty() || self.impostor.is_empty() {
            return f32::NAN;
        }
        let mut wins = 0.0;
        for g in &self.genuine {
            for i in &self.impostor {
                wins += if g > i {
                    1.0
                } else if (g - i).abs() < 1e-6 {
                    0.5
                } else {
                    0.0
                };
            }
        }
        wins / (self.genuine.len() * self.impostor.len()) as f32
    }

    /// Threshold minimising (FAR + FRR) / 2 — the equal-error point.
    pub fn eer_threshold(&self) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        let mut t = 0.0f32;
        while t <= 1.0001 {
            let frr = if self.genuine.is_empty() {
                0.0
            } else {
                self.genuine.iter().filter(|&&s| s < t).count() as f32 / self.genuine.len() as f32
            };
            let far = if self.impostor.is_empty() {
                0.0
            } else {
                self.impostor.iter().filter(|&&s| s >= t).count() as f32
                    / self.impostor.len() as f32
            };
            let err = (frr + far) / 2.0;
            if best.map(|(e, _)| err < e).unwrap_or(true) {
                best = Some((err, t));
            }
            t += 0.005;
        }
        best.map(|(e, t)| (t, e))
    }

    /// TAR at each requested FAR, computed from the cached score distributions.
    pub fn operating_points(&self, fars: &[f32]) -> Vec<OperatingPoint> {
        fars.iter()
            .filter_map(|&far| metrics::tar_at_far(&self.genuine, &self.impostor, far))
            .collect()
    }
}

pub struct GatedReport {
    pub report: Report,
    pub excluded_pairs: usize,
    pub excluded_images: usize,
    pub excluded_paths: Vec<String>,
    pub excluded_details: Vec<(String, Quality)>,
    pub accepted: Vec<PairResult>,
}

/// Drop pairs where either image fails the quality gate.
pub fn gated_report(results: &[PairResult], missed: &[String]) -> GatedReport {
    let mut excluded_pairs = 0;
    let mut excluded: BTreeMap<String, Quality> = BTreeMap::new();
    let mut accepted = Vec::new();

    for result in results {
        let accepted_pair = result.quality_a.gate.accepted && result.quality_b.gate.accepted;
        if !accepted_pair {
            excluded_pairs += 1;
            if !result.quality_a.gate.accepted {
                excluded.insert(result.a.clone(), result.quality_a.clone());
            }
            if !result.quality_b.gate.accepted {
                excluded.insert(result.b.clone(), result.quality_b.clone());
            }
            continue;
        }
        accepted.push(result.clone());
    }

    let report = Report::from_results(&accepted, missed.to_vec());
    let excluded_paths: Vec<String> = excluded.keys().cloned().collect();
    let excluded_details: Vec<(String, Quality)> = excluded.into_iter().collect();
    GatedReport {
        report,
        excluded_pairs,
        excluded_images: excluded_paths.len(),
        excluded_paths,
        excluded_details,
        accepted,
    }
}

pub struct BinRow {
    pub label: &'static str,
    pub genuine: Vec<f32>,
    pub impostor: Vec<f32>,
}

impl BinRow {
    pub fn n(&self) -> usize {
        self.genuine.len() + self.impostor.len()
    }

    pub fn is_empty(&self) -> bool {
        self.n() == 0
    }

    pub fn genuine_mean(&self) -> f32 {
        Report::mean(&self.genuine)
    }

    pub fn impostor_mean(&self) -> f32 {
        Report::mean(&self.impostor)
    }

    pub fn auc(&self) -> f32 {
        Report::from_scores(self.genuine.clone(), self.impostor.clone(), Vec::new()).auc()
    }
}

/// Pair-level quality bins, using the worse image's value for each pair.
pub fn bins(results: &[PairResult]) -> (Vec<BinRow>, Vec<BinRow>) {
    let mut size: Vec<BinRow> = metrics::FACE_PX_BIN_LABELS
        .iter()
        .map(|&label| BinRow {
            label,
            genuine: Vec::new(),
            impostor: Vec::new(),
        })
        .collect();
    let mut score: Vec<BinRow> = metrics::SCORE_BIN_LABELS
        .iter()
        .map(|&label| BinRow {
            label,
            genuine: Vec::new(),
            impostor: Vec::new(),
        })
        .collect();

    for result in results {
        let px = result.quality_a.face_px.min(result.quality_b.face_px);
        let detection = result
            .quality_a
            .detection_score
            .min(result.quality_b.detection_score);

        let row = &mut size[metrics::face_px_bin(px)];
        if result.same {
            row.genuine.push(result.score);
        } else {
            row.impostor.push(result.score);
        }

        let row = &mut score[metrics::score_bin(detection)];
        if result.same {
            row.genuine.push(result.score);
        } else {
            row.impostor.push(result.score);
        }
    }

    (size, score)
}

/// Run every pair with the default quality thresholds.
pub fn evaluate(
    detector: &Detector,
    rec: &Recognizer,
    pairs_path: &str,
) -> Result<(Vec<PairResult>, Report, f64), Box<dyn std::error::Error>> {
    evaluate_with(detector, rec, &QualityThresholds::default(), pairs_path)
}

/// Run every pair in a `same|diff pathA pathB` file and assess each image's quality.
pub fn evaluate_with(
    detector: &Detector,
    rec: &Recognizer,
    thresholds: &QualityThresholds,
    pairs_path: &str,
) -> Result<(Vec<PairResult>, Report, f64), Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(pairs_path)?;
    // Relative image paths are resolved against the pairs file's directory.
    let base = Path::new(pairs_path)
        .parent()
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let resolve = |p: &str| -> PathBuf {
        let path = Path::new(p);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            base.join(path)
        }
    };
    let mut results = Vec::new();
    let mut missed = Vec::new();
    // Each image is detected, embedded, and assessed once, however many pairs mention it.
    let mut cache: HashMap<PathBuf, Option<(Vec<f32>, Quality)>> = HashMap::new();
    let t0 = Instant::now();

    for (line_no, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 3 {
            return Err(format!(
                "{}:{}: expected `same|diff pathA pathB`",
                pairs_path,
                line_no + 1
            )
            .into());
        }
        let same = match parts[0] {
            "same" => true,
            "diff" => false,
            other => {
                return Err(
                    format!("{}:{}: unknown label `{other}`", pairs_path, line_no + 1).into(),
                )
            }
        };
        let (a, b) = (resolve(parts[1]), resolve(parts[2]));

        let mut emb = |p: &Path| -> EmbeddingResult {
            if let Some(hit) = cache.get(p) {
                return Ok(hit.clone());
            }
            let img = image::open(p)?.to_rgb8();
            let dets = detector.detect(&img)?;
            let Some(d) = dets.iter().max_by(|x, y| {
                let ax = (x.rect[2] - x.rect[0]) * (x.rect[3] - x.rect[1]);
                let ay = (y.rect[2] - y.rect[0]) * (y.rect[3] - y.rect[1]);
                ax.total_cmp(&ay)
            }) else {
                return Ok(None);
            };
            let embedding = rec.embed(&img, &d.landmarks)?;
            let quality = quality::assess(&img, d, thresholds);
            let value = Some((embedding, quality));
            cache.insert(p.to_path_buf(), value.clone());
            Ok(value)
        };

        match (emb(&a)?, emb(&b)?) {
            (Some((ea, qa)), Some((eb, qb))) => results.push(PairResult {
                same,
                score: cosine(&ea, &eb),
                a: a.display().to_string(),
                b: b.display().to_string(),
                quality_a: qa,
                quality_b: qb,
            }),
            _ => missed.push(format!("{} / {}", a.display(), b.display())),
        }
    }

    let report = Report::from_results(&results, missed);
    Ok((results, report, t0.elapsed().as_secs_f64()))
}
