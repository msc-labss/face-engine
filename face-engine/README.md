# face-engine — clean-room face detection and recognition in Rust

A self-contained face pipeline that depends on **no vendor SDK**. Detection and recognition
run from two small open-source ONNX models through a pure-Rust inference engine (`tract`),
so the whole thing builds and runs without CUDA, proprietary runtimes, licence servers or
activation.

This replaces the earlier `neurotec-rs` crate, which bound a proprietary SDK.

## Models

| Role | File | Size | Source | Licence |
|---|---|---|---|---|
| Face detection + 5 landmarks | `models/yunet.onnx` | 227 KB | OpenCV Zoo `face_detection_yunet_2023mar` | Apache-2.0 |
| Face recognition (128-D) | `models/sface.onnx` | 37 MB | OpenCV Zoo `face_recognition_sface_2021dec` | Apache-2.0 |

Both are downloaded from the OpenCV Zoo repository and are not vendored in git.

## Build and run

```bash
./tools/fetch_models.sh          # downloads both models and verifies their SHA-256
cargo build --release
cargo test                       # integration test runs when models/ is populated
./target/release/face-engine attrs   samples/obama_a.jpg
./target/release/face-engine match   samples/obama_a.jpg samples/obama_b.jpg
./target/release/face-engine gallery samples samples/obama_a.jpg
./target/release/face-engine bench   samples/obama_a.jpg
./target/release/face-engine eval    samples/pairs.txt
./target/release/face-engine identify eval-data
./target/release/face-engine eval    eval-data/pairs.txt --json
```

The fetch script pins an OpenCV Zoo commit and refuses a file whose hash does not match the
constants in `src/integrity.rs`; see `models/README.md`. Without the models, `cargo test` skips the
model-dependent tests rather than failing.

The `eval-data/` set is local-only; see `eval-data/README.md`. The `identify` and
`--json` examples require it.

No vendor runtime, no shared libraries, no paths relative to a vendor install. The only
environment variables are the documented `FACE_ENGINE_*` options below.

## Commands

- **`attrs <image>`** — face count, detection score, bounding box, five landmarks.
- **`match <A> <B>`** — cosine similarity between the largest face in each image, with a
  match/no-match verdict at the standard SFace threshold 0.363.
- **`gallery <dir> <probe>`** — ranks every JPEG/PNG in a directory against the probe.
  Enrollment is quality-gated by default; `--no-gate` restores the ungated path.
- **`bench <image>`** — detection and embedding timings.
- **`eval <pairs.txt>`** — calibration: runs labeled pairs and reports separation, AUC,
  equal-error threshold, TAR@FAR operating points, quality bins and provenance. Relative
  paths resolve against the pairs file's directory; embeddings are cached per image, so a
  1,500-pair run takes seconds, not minutes. `--gate` compares ungated and gated results;
  `--json` emits the machine-readable report.
- **`identify <probes> [--gallery <dir>]`** — 1:N evaluation over `<identity>/<image>` trees.
  With `--gallery`, gallery and probes are disjoint: probes whose identity is enrolled feed DIR,
  and probes with an unknown identity feed FPIR. Without `--gallery`, the tree is its own gallery
  and FPIR is labelled as a leave-one-identity-out simulation. The report includes a threshold
  sweep, per-probe decisions and failure evidence. `--threshold <v>` or `--fpir <target>` chooses
  the operating point; `--gate` gates gallery enrollment; `--gate-probes` also drops low-quality
  probes; `--json` emits JSON.
- **`scan <dir>`** — walks a directory recursively and prints per-image face count, best
  detection score, largest face size, quality metrics and gate status (TSV). Used to filter
  the evaluation set and to audit enrollment quality.
- **`stream [gallery]`** — reads MJPEG from stdin, decodes each frame and prints detections,
  or matches against every face in `gallery`. Gallery enrollment is quality-gated by
  default; `--no-gate` restores the ungated path.

The default 1:1 threshold is `0.363` (SFace reference). `--threshold <value>` sets it explicitly,
`FACE_ENGINE_THRESHOLD=0.32` sets the environment default, and the report records the source
(`explicit`, `env` or `default_1to1`). For 1:N, pass `--gallery <dir>` and choose the operating
point explicitly. `--fpir <target>` selects the smallest threshold whose measured FPIR on the same
unknown probes is at or below the target; that selection is in-sample, so use it for exploration,
not as an independent FPIR estimate. For an external benchmark, pre-register a fixed `--threshold`
(see `BENCHMARKS.md`). The choice is always shown in the threshold sweep.

The enrollment quality gate defaults to a largest face side of 80 px, detection score
0.80, Laplacian-variance blur 50 and pose offset 0.25. Override them with
`FACE_ENGINE_MIN_FACE_PX`, `FACE_ENGINE_MIN_SCORE`, `FACE_ENGINE_MIN_BLUR` and
`FACE_ENGINE_MAX_POSE`. The blur and pose defaults are provisional and should be
re-calibrated with `scan` and the quality bins for the deployment camera.

## Dataset provenance

Every dataset root may contain a `dataset.json`. `eval` looks for it in the pairs file's
directory; `identify` looks in the target directory. The required fields are `name`,
`version`, `source` and `licence`; `notes` is optional.

```json
{
  "name": "local-portraits",
  "version": "2026-11-26",
  "source": "Wikimedia Commons",
  "licence": "per-image; see manifest.jsonl",
  "notes": "20 public figures; 57 usable images"
}
```

The metadata appears in human output and as a top-level `dataset` object in `--json`. A
missing file is reported as `unlabeled local pairs`, not silently omitted. A malformed file
stops the command with the file path. `samples/dataset.json` and `eval-data/dataset.json` are
the shipped and local examples; external benchmark roots use the same convention.

## Benchmark datasets

The local portrait set is the easy baseline; `BENCHMARKS.md` records the external and
domain-shift checks. No dataset is redistributed:

```bash
# LFW (local copy; official 10-fold pair list)
python3 tools/import_lfw.py "$LFW_ROOT"
face-engine eval "$LFW_ROOT/pairs-face-engine.txt" --gate --json

# LFW open-set 1:N split (local-only; symlinks, no image copies)
python3 tools/build_1n_split.py "$LFW_ROOT" \
  --out "$LFW_ROOT/splits/1n-v1" \
  --gallery 1000 --known 500 --unknown 1000 --seed lfw-1n-v1
face-engine identify "$LFW_ROOT/splits/1n-v1/probes" \
  --gallery "$LFW_ROOT/splits/1n-v1/gallery" --threshold 0.40 --json

# Generic normalized pair list for CFP-FP / AgeDB
python3 tools/import_pairs.py "$DATASET_ROOT" --pairs "$PAIRS" \
  --name "CFP-FP" --version "..." --source "..." --licence "..."

# Candid set (local-only; manual audit before pairs)
python3 tools/fetch_candid.py eval-candid/candid --per-person 4
face-engine scan eval-candid/candid > /tmp/candid-scan.tsv
python3 tools/build_pairs.py /tmp/candid-scan.tsv eval-candid/candid/pairs.txt \
  --root eval-candid/candid --min-px 60 --exclude eval-candid/candid/excluded.txt
python3 tools/build_cross_pairs.py /tmp/scan.tsv /tmp/candid-scan.tsv \
  eval-candid/cross/pairs.txt --portrait-root eval-data --candid-root eval-candid/candid
```

See `BENCHMARKS.md` for the measured LFW and candid results. CFP-FP and AgeDB are supported
through the generic normalized-pair importer; the matrix marks them not run when the local
datasets are unavailable.

### LFW open-set 1:N split

The 1:1 LFW row cannot answer an FPIR question. `tools/build_1n_split.py` builds a deterministic
open-set split from the same local tree: 1,000 gallery identities, 500 known probes (a second image
of a gallery identity) and 1,000 unknown probes (identities absent from the gallery). Identity order
is SHA-256(seed + NUL + identity), images are taken in sorted order, and the same source, seed and
counts reproduce the same split.

The output is a symlink tree, not a copy: `gallery/<identity>/<image>`, `probes/<identity>/<image>`,
`split.json` and a `dataset.json` in each root. The builder refuses a non-empty destination and
fails without writing partial output. LFW is research-use and local-only; never commit the split or
its manifest.

The 0.363 1:1 default is kept as a baseline row. 0.40 is the pre-registered candidate operating
point from the candid sweep (0.38-0.40 gives DIR 14/14 and FPIR 0/22; 0.41 drops DIR to 12/14).
`--fpir 0.01` selects a threshold on the same unknown probes, so it is in-sample evidence, not an
independent FPIR estimate. This is a full-pipeline benchmark (YuNet detection, alignment and SFace),
not a model-card number.

## Pipeline

```
image ──► resize 640×640 ──► YuNet ──► cls·obj scores, bbox, 5 landmarks
                                             │
                                             ▼
                         similarity transform to the ArcFace reference layout
                                             │
                                    112×112 aligned crop
                                             │
                                             ▼
                                      SFace ──► 128-D embedding
                                             │
                                    cosine similarity
```

During gallery enrollment, a quality assessment (largest face side, detection score,
Laplacian-variance blur, landmark-derived pose offset) runs alongside the embedding and can
reject a face before it enters the gallery. The embedding path itself is unchanged.

### Preprocessing notes (these cost the most debugging)

- **YuNet wants raw BGR 0–255 at 640×640.** Channel order matters; the model is fixed at
  640×640 in this export, so any other size fails to unify in tract.
- **SFace wants raw BGR 0–255 too — not normalised input.** The ONNX graph already
  subtracts 127.5 and scales by 1/128; normalising again double-normalises and makes the
  output almost input-independent: different people scored cosine **0.94**, i.e. the
  descriptor collapsed. With raw input the same pair scores **0.036**, and a genuine pair
  **0.717**.
- **Alignment matters more than model choice.** SFace is trained on ArcFace-style crops;
  feeding an unaligned bounding box wastes much of its accuracy. The 5-point similarity
  transform is implemented directly (complex least squares + inverse-mapped bilinear warp).

### Decoding

YuNet emits 12 tensors: per stride 8/16/32 a classification, an objectness, a 4-value box
and a 10-value landmark tensor. Boxes decode as `cx = (col + dx)·stride`,
`w = exp(dw)·stride`; score is `cls · obj`; overlapping boxes are suppressed with IoU 0.3.

## Measured behaviour

On the sample images in `samples/` (CPU, single thread):

| Measurement | Value |
|---|---|
| Detection, 960×1199 input, 640×640 model | 47–53 ms |
| Embedding, 112×112 | 40 ms |
| Full pipeline (detect + embed) | ~87 ms |
| Faces found in a 4-person group photo | 4 |
| Cosine, same person / two different photos | **0.717** |
| Cosine, different people | **0.036** |
| Cosine, same photo | 1.000 |

### Calibration on the local evaluation set (`eval-data/`)

20 public figures, 58 files and 57 usable images, **55 genuine and 1,541 impostor pairs**
(Wikimedia Commons, licences in `eval-data/manifest.jsonl`). The 58th file,
`barack_obama/0.jpg`, is a 45 px face and is excluded by the 80 px pair filter.

| Metric | Value |
|---|---|
| Genuine | n=55, mean **0.813**, min **0.385** |
| Impostor | n=1,541, mean **0.074**, max **0.357** |
| AUC | **1.000** |
| Equal-error threshold | **0.360** |
| TAR@FAR=0.01 | **1.000** at threshold 0.287 (15/1,541 impostors accepted) |
| TAR@FAR=0.001 | **1.000** at threshold 0.357 (1/1,541; underpowered) |

The default 0.363 falls between the worst genuine and the best impostor, with ~0.022 of
margin on each side. The 0.001 operating point is marked underpowered: with 1,541 impostors
it expects only 1.5 false accepts, so the confidence interval is wide. The set is still
official portraits of public figures and is demographically narrow.

### 1:N identification (2026-11-26)

`face-engine identify eval-data` treats each subdirectory as an identity. The set has 58
files across 20 identities: 58 probes, 57 closed-set probes and 1 skipped (Mike Pence has
only one image, so there is no leave-one-out reference for it). At the default threshold:

| Metric | Value |
|---|---|
| Rank-1 | 57/57 (**100%**) |
| Rank-5 | 57/57 (**100%**) |
| DIR | 56/57 (**98.2%**) |
| FPIR | 0/58 (**0%**) |

The one DIR miss is the 45 px Obama portrait: it ranks its own identity first but its best
score is below 0.363. It is also the image the quality gate rejects (`too_small`,
`low_detection_score`). `identify eval-data --gate-probes` removes it from the probe set and
DIR becomes 56/56 (100%); FPIR stays 0/57. This is the concrete case for reporting enrollment
quality and probe quality separately.

FPIR 0/58 has a 95% Wilson upper bound of about 6.3%; it is not a production
false-identification claim. The set is still 20 identities of official portraits.

### LFW open-set 1:N (2026-12-02)

The 20-identity set is a closed-set check. The powered open-set check is the LFW split built by
`tools/build_1n_split.py`: 1,000 gallery identities, 500 known probes and 1,000 unknown probes,
with the seed fixed before the run. At the 0.363 1:1 default, FPIR is **642/1,000 (64.2%)**;
at the pre-registered 0.40 point it is **325/1,000 (32.5%)** and DIR is **364/500 (72.8%)**.
Reaching 1% FPIR needs 0.573 and costs DIR (**220/500, 44.0%**); that threshold was selected on
the same unknown probes, so the 0.9% is in-sample. The 0.363 default is a 1:1 threshold, not a
1:N operating point: a per-pair FAR that looks small in 1:1 is multiplied by 1,000 gallery
identities. Details and provenance are in `BENCHMARKS.md`.

### External and candid checks

The local set is the easy baseline. `BENCHMARKS.md` has the full matrix; the headline results
are:

- **LFW 1:1:** 6,000 pairs, AUC **0.982**, EER **5.2%**, TAR@FAR=0.01 **0.900**,
  TAR@FAR=0.001 **0.778** (underpowered). The local AUC 1.0 did not transfer.
- **LFW 1:N open-set:** 1,000 gallery identities, 500 known / 1,000 unknown probes. At 0.363,
  DIR **369/500 (73.8%, CI 69.8–77.5%)** and FPIR **642/1,000 (64.2%, CI 61.2–67.1%)**; at the
  pre-registered 0.40, DIR **364/500 (72.8%)** and FPIR **325/1,000 (32.5%, CI 29.7–35.5%)**;
  1% FPIR needs 0.573 and DIR **220/500 (44.0%)**, an in-sample point.
- **Portrait-vs-candid 1:1:** 924 pairs, AUC **0.977**, EER **4.8%**, TAR@FAR=0.01
  **0.885**; curated solo speech photos, not crowds.
- **Candid 1:N (domain-shift/threshold sensitivity):** 22 probes (14 closed-set, 8 skipped),
  rank-1 **14/14**, DIR **14/14**, FPIR **4/22 (18.2%, 95% CI 7.3–38.5%)** at 0.363; 0.38-0.40
  gives **0/22** without DIR loss. This 15-identity check motivated the 0.40 candidate; it is
  not a powered FPIR measurement.

The candid set is audited: 22 solo images across 15 of the 20 identities; Hillary Clinton
had only a campaign poster, while Kamala Harris, Condoleezza Rice, Colin Powell and Al Gore
had no usable solo candid image. The 61 rejected images are in
`eval-candid/candid-rejected/` and `eval-candid/candid/excluded.txt`. CFP-FP and AgeDB were not
available locally; the generic importer is tested and the matrix marks them not run.

### Smoke set (`samples/pairs.txt`)

Three identities × two portraits each; 3 genuine and 12 impostor pairs — kept for the
integration test, not for calibration:

| Metric | Value |
|---|---|
| Genuine | n=3, mean **0.573**, min **0.365** (Trump 2017 vs 2025) |
| Impostor | n=12, mean **0.135**, max **0.318** |
| AUC | 1.000 |
| Equal-error threshold | **0.320**, 0% error on this set |

The separation is clean, but the numbers expose a real problem with the default: the
**worst genuine pair scores 0.365 — a 0.002 margin above the 0.363 threshold**. On this
(admittedly tiny) set, the reference threshold sits almost exactly on a legitimate
same-person score. The equal-error point is 0.320, which restores a 0.045 margin to the
worst genuine and 0.047 to the best impostor.

Three pairs prove the pipeline separates identities; they do **not** justify a production
threshold. The 55-genuine-pair set is better but still narrow. Collect genuine pairs across
age, pose, lighting and demographics before choosing a production value.

Two dataset lessons are recorded in `eval-data/README.md`: a surname-only filter admitted
a spouse (`Karen Pence` under `Mike Pence`), which alone moved the AUC from 1.000 to 0.984;
and every new batch needs a visual audit before its numbers are trusted.

## Raspberry Pi 5

The engine is portable to aarch64 by construction: `tract` is pure Rust, the only native
dependency is a small C kernel shim inside `tract-linalg` (built with the host compiler),
and the binary links nothing beyond libc/libm/libgcc. Peak RSS measured on x86_64 is
**123 MB**; the binary is 33 MB plus 38 MB of models.

> **Not measured on a Pi.** No Raspberry Pi 5 was available here. The numbers below are
> extrapolations from the x86_64 baseline (Zen 3 @3.6 GHz with AVX2 vs Cortex-A76 @2.4 GHz
> with NEON, 2.5–4× slower per core on f32 convolutions). Measure before committing.

| Stage | x86_64 (measured) | Pi 5 (estimated) |
|---|---|---|
| Detect 640×640 | 47–82 ms | 150–300 ms |
| Embed 112×112 | 40–53 ms | 120–200 ms |
| Detect + match | 87–134 ms | 300–500 ms |

That is roughly **2–3 recognitions per second per core**. The four A76 cores run
independent streams in parallel, so an aggregate of ~8–10 images/s is plausible with a
thread pool — but a single 30 fps camera cannot be processed frame-by-frame at 640×640.

### Build natively on the Pi (simplest)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
sudo apt install -y build-essential cmake   # gcc is needed by tract-linalg's shim
cd face-engine
cargo build --release                        # expect 10–20 min on a Pi 5
./target/release/face-engine attrs samples/obama_a.jpg
```

Plan for ~2 GB of free space during the build (the `target/` directory dominates) and use
active cooling: sustained inference will otherwise throttle within minutes.

### Cross-compile from x86_64

```bash
sudo apt install gcc-aarch64-linux-gnu
rustup target add aarch64-unknown-linux-gnu
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  cargo build --release --target aarch64-unknown-linux-gnu
scp target/aarch64-unknown-linux-gnu/release/face-engine pi@host:~/
```

The link step needs that cross gcc; `cargo check` alone fails without it because
`tract-linalg` compiles a C shim for the target.

### Camera input

`stream` reads concatenated JPEGs from stdin, so any capture tool that emits MJPEG works
without a V4L2 driver in this crate:

```bash
libcamera-vid -t 0 --codec mjpeg --width 1280 --height 720 -o - \
  | ./face-engine stream /path/to/gallery
```

Each frame prints one line: face count, best cosine and the matching gallery file. The
MJPEG splitter walks JPEG segment lengths rather than searching for `FFD9`, because EXIF
thumbnails contain a complete nested JPEG — a naive scan splits frames in the wrong place.

Verified locally by piping concatenated sample images through stdin (including EXIF-bearing
JPEGs); a real camera was not available, so capture-tool compatibility is untested.
- **No real-time path.** Detect → embed → match takes 0.3–0.5 s per frame here, so a live
  stream is processed at a few frames per second (drop frames upstream, or detect every Nth
  frame and track in between).
- **INT8 does not run on this backend.** The upstream quantised YuNet loads but fails in
  `tract` with `Unimplemented(QLinearAdd)`. Using it would mean switching to ONNX Runtime,
  which brings a native dependency and undermines the portability that makes this crate
  easy to deploy. The alternative is a smaller float detector export.
- **Hailo-8L** (13 TOPS) remains the only realistic 30 fps route, and it replaces the
  detection backend with compiled `.hef` models.

## Limitations

- **No liveness, gender, age, expression, glasses or mask attributes.** The vendor engine
  exposes those; this pipeline does not. Adding them means adding models.
- **No tracking, video, or watchlist database.** `gallery` is a linear scan over a folder.
- **Single-face selection** in `match`/`gallery`/`identify`/`stream`: the largest detection
  per image is used; group images contribute one face.
- **Quality-gate blur and pose thresholds are provisional.** They are calibrated on the
  local portrait set, not on a deployment camera; `scan` and the quality bins are the
  calibration path. Probe gating is opt-in (`identify --gate-probes`).
- **Open-set 1:N is not production-ready.** On the 1,000-identity LFW split, the 0.363 1:1
  default gives FPIR 642/1,000 (64.2%) and the pre-registered 0.40 point gives 325/1,000
  (32.5%); DIR is 73.8% and 72.8%. A 1% FPIR point needs 0.573 and DIR 44.0% (in-sample). The
  candid 4/22 (18.2%) is the domain-shift and threshold-sensitivity warning, not a comparable
  FPIR. Calibrate a deployment gallery and threshold before any watchlist claim.
- **No anti-spoofing.** A printed photo will match.
- Detection is fixed at 640×640; small faces in very large frames will suffer.
- YuNet is a lightweight detector: extreme poses and occlusions that the vendor engine
  handled (yaw 24°, roll −29°) may be missed.

## Why this exists

The proprietary engine this replaced delivered strong accuracy
and rich attributes, but it is licence-gated: the trial would not initialise the
surveillance analytics path, VH/ALPR entitlements are undocumented, and nothing runs without
an activation service. This crate trades attribute richness and some accuracy for a fully
open, dependency-light pipeline that can be built, audited and deployed without a vendor
relationship.

## Testing

```bash
cargo test --release
```

43 tests: cosine bounds, alignment identity and translation recovery, IoU/NMS
behaviour, MJPEG framing (including EXIF-nested thumbnails and resynchronisation), model
checksum pinning and rejection, TAR@FAR and rank metrics, quality gate decisions, gallery
ranking, dataset metadata (labelled, unlabeled, malformed), and end-to-end evaluation
asserting that the worst genuine score exceeds the best impostor score (AUC > 0.99), plus
JSON-schema checks for `eval` and `identify`. The Python importer/pair-builder fixtures are
run with `python3 tools/test_importers.py`. The integration tests skip cleanly when
`models/` is absent.

## Model integrity

`src/integrity.rs` pins SHA-256 for both models and verifies them at load, turning a
corrupted or swapped file into a clear error instead of a subtle accuracy change. Bypass
with `FACE_ENGINE_SKIP_HASH=1` when deliberately testing another export.

Licences and image provenance: `THIRD_PARTY.md` (models are Apache-2.0; sample photos are
public-domain U.S. government works).

## Sample images

`samples/` holds two official portraits each of three public figures plus a group photo,
all public-domain U.S. government works from Wikimedia Commons, with `pairs.txt` describing
the genuine/impostor relationships. They exist so the commands and the calibration harness
run out of the box.
