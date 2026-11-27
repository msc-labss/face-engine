# Proposal

## Why

The engine's 1:1 result (AUC 1.000 on 55 genuine / 1,541 impostor pairs) is at the ceiling of a
narrow, detector-filtered portrait set, and the 1:N gallery path reuses the 1:1 threshold without
measurement. In parallel, gallery enrollment accepts low-quality faces: a 45 px portrait of Barack
Obama scores 0.2325 against another Obama photo — below an impostor score (Joe Biden, 0.3007).

Without 1:N metrics and quality gating, improvements cannot be ranked and a watchlist can poison
itself. This change builds the measuring instrument and the cheapest guardrail before any model,
tracking, or throughput work.

## What Changes

- Add TAR@FAR reporting to `eval`, with sample counts and 95% confidence intervals, in addition to
  the existing AUC/EER output.
- Add an `identify` command for 1:N evaluation:
  - closed-set rank-1 / rank-5 via leave-one-out,
  - open-set DIR / FPIR via held-out identities,
  - per-identity and aggregate results.
- Add a quality assessment layer: face size, inter-ocular distance, detection score, blur, and a
  landmark-derived pose offset.
- Gate gallery enrollment on quality; report skipped enrollments with a reason. Expose quality and
  gate status in `scan`.
- Add quality-stratified metrics and a `--gate` switch to `eval` and `identify`, so the gate's
  effect is measurable.
- Add JSON output for `eval` and `identify` for regression tests and dashboards.
- **BREAKING**: `scan` gains columns. Update `tools/build_pairs.py` to read the TSV by header so it
  tolerates the new columns.
- **BREAKING**: `gallery` and `stream` may skip low-quality enrollments; add skip counts to their
  output.
- Correct the SFace module documentation: input is raw 0–255 BGR; the ONNX normalizes internally.
  Correct the README's "no environment variables" statement.
- Add unit and integration tests for TAR@FAR, rank metrics, confidence intervals, quality gates, and
  JSON.

## Capabilities

### New Capabilities

- `face-evaluation`: 1:1 TAR@FAR and 1:N closed/open-set measurement, quality-stratified reporting,
  and machine-readable output.
- `face-quality`: face quality assessment, enrollment gating with reasons, and quality reporting in
  the scan and enrollment paths.

### Modified Capabilities

- None. The project has no existing specs.

## Impact

- `src/eval.rs`: TAR@FAR, confidence intervals, quality bins, JSON.
- New `src/quality.rs`: quality struct, metrics, thresholds, gate reasons.
- New `src/gallery.rs`: in-memory identity gallery and 1:N ranking used by `identify`, `gallery`,
  and `stream`.
- `src/main.rs`: `identify` command, `scan` columns, `--gate`, `--json`.
- `src/sface.rs`: documentation only.
- `tests/pipeline.rs` and new unit tests.
- `tools/build_pairs.py`: header-based TSV parsing.
- `README.md`, `eval-data/README.md`, `FACE_ENGINE_NOTES.md`: new metrics, gate behavior, corrected
  preprocessing note.
- JSON output via `serde_json` (MIT/Apache-2.0); hand-rolled JSON only if the dependency is
  rejected. No model or licence changes.
- Explicitly out of scope: model swap, detector tiling, tracking, streaming throughput/latest-frame
  queue, attributes/liveness, gallery persistence, ANN index, external dataset downloads, and Pi
  measurement.
