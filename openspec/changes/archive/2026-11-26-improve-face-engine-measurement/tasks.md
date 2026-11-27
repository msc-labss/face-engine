# Tasks

## 1. Foundations

- [x] 1.1 Add `serde_json = "1"` to `Cargo.toml` and verify `cargo check --release` succeeds.
- [x] 1.2 Implement `src/metrics.rs` with empirical TAR@FAR, Wilson 95% intervals, the underpowered rule (`impostor_count * FAR < 5`), rank-1/rank-5, and quality bins; add unit tests for a synthetic known ROC, interval bounds, underpowered cases, rank ties, and single-image skips; verify `cargo test --release` passes the new tests.
- [x] 1.3 Implement `src/quality.rs` with `Quality`, `QualityThresholds`, `GateReason`, and `assess`; compute face size, IOD, detection score, Laplacian-variance blur on the aligned crop, and pose offset; add tests for flat vs textured blur, frontal vs shifted nose, size/IOD, multiple reasons, invalid thresholds, and zero IOD; verify the quality tests pass.
- [x] 1.4 Implement `src/gallery.rs` with `Gallery`, `GalleryEntry`, `Candidate`, `EnrollmentStats`, recursive `enroll_dir`, `rank_images`, and `rank_identities`; add tests for enrollment stats, per-image ranking, identity max-score grouping, and an empty gallery; verify the gallery tests pass.
- [x] 1.5 Add `integrity::digest(path)` and make `verify` use it; verify the pinned-hash and mismatch tests still pass and that a report can read the actual checksum.
- [x] 1.6 Correct the `src/sface.rs` module doc to state raw 0–255 BGR input and that the ONNX normalizes internally; verify the doc matches the `embed` implementation and the existing preprocessing comment.

## 2. Scan and enrollment quality

- [x] 2.1 Append `face_px`, `iod_px`, `blur`, `pose`, `gate`, and `reasons` to `scan` while keeping the first four columns unchanged; handle no-face rows with empty quality fields and `no_face`; verify `scan eval-data` prints the new header and the `barack_obama/0.jpg` row shows 45 px, score 0.733, and reasons including `too_small` and `low_detection_score`.
- [x] 2.2 Update `tools/build_pairs.py` to parse the scan TSV by header (for example `csv.DictReader`) so extra columns are ignored; verify a fresh scan regenerates 20 people, 55 genuine pairs, and 1,541 impostor pairs.
- [x] 2.3 Route `gallery` enrollment through `Gallery` with quality gating and `--no-gate`; log each rejection with its path, reasons, and observed values to stderr; verify `gallery eval-data/barack_obama eval-data/barack_obama/2.jpg` enrolls one reference and logs the 45 px / 0.733 rejection, while `--no-gate` enrolls two.
- [x] 2.4 Route `stream` gallery enrollment through the same gated loader with `--no-gate`; verify a probe from `samples/obama_a.jpg` against `eval-data` logs one rejection with its reasons and observed values and matches an Obama reference, `--no-gate` reports no skips, and a gallery containing only the 45 px image produces a clear detection-only warning.
- [x] 2.5 Add `eval --gate` pair filtering and an excluded count; verify a temporary pairs file containing one good genuine pair, one pair with the 45 px image, and one good impostor pair reports one excluded pair and one gated genuine / one gated impostor pair; verify the bundled `eval-data/pairs.txt` reports zero excluded because its 80 px filter already removed the image.
- [x] 2.6 Add face-size and detection-score bins to `eval`, binning each pair by the worse image's value and marking empty bins empty; verify the current set shows populated bins and an empty `<64 px` bin rather than zero accuracy.
- [x] 2.7 Update `README.md` for the new `scan` columns, gating behavior, `--no-gate`, and quality environment variables, and remove the incorrect "No environment variables" claim; update `eval-data/README.md` to say 57 images are used (not 58), that the 45 px image is excluded from pairs, and how gating changes enrollment; verify the documented commands and counts match actual output.

## 3. Identification

- [x] 3.1 Implement `face-engine identify <dir>` with closed-set leave-one-out rank-1/rank-5, identity grouping by top-level directory, and a per-identity table; verify on `eval-data` that it reports the probe count, identity count, and a rank-1 baseline, and that fewer than two identities is an error.
- [x] 3.2 Add the open-set protocol: hold out one identity at a time, count accepted matches as false identifications, and report DIR and FPIR at the configured threshold; verify the current 20-identity set reports the held-out probe count and FPIR, recording the measured value rather than assuming zero.
- [x] 3.3 Add `--gate` and `--gate-probes` to `identify`; verify the 45 px image is excluded from enrollment under `--gate`, a 45 px probe is counted as rejected under `--gate-probes`, and default runs still probe low-quality images.
- [x] 3.4 Add face-size and detection-score bins to `identify`, binning by the probe; verify per-bin probe counts and rank-1 are printed and empty bins are marked empty.
- [x] 3.5 Document `identify` in `README.md` and record the first 1:N rank-1/rank-5, DIR, and FPIR numbers in `eval-data/README.md`; verify the documented commands run as written and the numbers match the output.

## 4. Evaluation reporting

- [x] 4.1 Add TAR@FAR reporting to `eval` with Wilson 95% intervals and the underpowered flag, defaulting to FAR 0.01 and 0.001 and accepting `--far`; verify the current set reports TAR at both points, marks 0.001 underpowered (1.5 expected false accepts), and a custom `--far` changes the reported points.
- [x] 4.2 Add provenance to `eval` and `identify`: model paths, pinned and actual checksums, the matched flag (including `FACE_ENGINE_SKIP_HASH=1`), matching threshold, gate thresholds, and protocol name; verify every field appears in the human output and is available to the JSON output.
- [x] 4.3 Add `--json` to `eval` and `identify` using `serde_json`, with `schema_version: 1` and the documented top-level fields; verify `... --json | python3 -m json.tool` succeeds and a test asserts the required keys and stable field names.
- [x] 4.4 Update `README.md` and `FACE_ENGINE_NOTES.md` with TAR@FAR, confidence-interval caveats, bins, JSON, and provenance; verify the documented commands run and the recorded numbers match actual output.

## 5. Integration and verification

- [x] 5.1 Run `cargo test --release` and verify all existing and new unit/integration tests pass.
- [x] 5.2 Run `cargo build --release` and execute `attrs`, `match`, `bench`, `eval`, `eval --gate`, `identify`, `scan`, `gallery`, and `stream` on the bundled sets; verify the documented behavior, including the 45 px rejection and the `--no-gate` path.
- [x] 5.3 Regenerate `pairs.txt` from a fresh scan and verify it still produces 55 genuine and 1,541 impostor pairs; confirm all 57 usable eval images and the six single-face samples pass the gate, adjust the provisional blur/pose defaults if needed, and record the calibration; compare every documented metric (AUC, EER, TAR@FAR, rank-1/rank-5, DIR, FPIR, gated counts) to actual output and correct any drift.
- [x] 5.4 Confirm no model files, licences, alignment/preprocessing math, or out-of-scope features changed; verify `sha256sum models/yunet.onnx models/sface.onnx` still matches the pinned values in `src/integrity.rs`.

## Workflow follow-up

- Archive the change after the project's review requirements are satisfied.
- Open follow-up changes for throughput and tracking (latest-frame queue, tract multithreading, ROI detection), external datasets (LFW/CFP-FP/AgeDB and candid portraits), and accuracy work (quality-weighted centroid, cluster-bootstrap confidence intervals).
