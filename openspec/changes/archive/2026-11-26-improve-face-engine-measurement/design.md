# Design

## Context

See `proposal.md` for motivation and the two spec files for required behavior.

Current state that shapes the approach:

- The engine is YuNet + SFace through `tract`, with a 1:1 `eval` harness and `gallery`/`stream`
  paths that both pick the largest face and apply one cosine threshold. There is no quality gate
  and no 1:N metric.
- The local set has 58 image files, but only 57 are usable: `barack_obama/0.jpg` is 45 px and below
  the 80 px filter, so the reported 55 genuine / 1,541 impostor pairs cover 57 images. The README
  currently says 58.
- Measured scores: min genuine 0.3851, max impostor 0.3567, AUC 1.000, EER threshold 0.360. The 57
  usable images have detection scores 0.833–0.916; the rejected 45 px image scores 0.733. The six
  single-face sample images score 0.873–0.899 and are 298–570 px; the group photo has faces at
  0.783–0.840 and 102–117 px.
- Constraints: pure Rust and `tract`, Apache-2.0 models only, no new models, CLI-first, and the
  existing per-image evaluation cache (1,596 pairs in ~5 s).
- The SFace ONNX contains 127.5 and 1/128 initializers and normalizes internally; the module doc
  saying otherwise is wrong. No alignment or embedding math changes in this design.
- Existing behavior to preserve: `eval` human output, `match`/`bench`/`attrs`, per-image ranking in
  `gallery`, and the integration test's genuine/impostor separation.

## Goals / Non-Goals

**Goals:**

- Implement both specs without adding a model or changing the recognition path.
- Share one quality and gallery implementation across `eval`, `identify`, `gallery`, and `stream`.
- Choose defaults that accept every image used by the bundled pairs tests and reject the known-bad
  45 px image, with all thresholds recorded in reports.
- Make new metrics reproducible and machine-readable.

**Non-Goals:**

- No model swap, detector input change, tiling, tracking, streaming throughput, or attributes.
- No gallery persistence, ANN index, or external dataset download.
- No `FaceEngine` facade; `Gallery` plus `quality` removes the duplication this change needs.
- No change to alignment, preprocessing, or embedding math.

## Decisions

### 1. Verification metrics

**TAR@FAR.** Build the empirical ROC from the cached genuine and impostor scores. For each target
FAR, choose the smallest observed score threshold whose empirical FAR (`impostors >= t` divided by
impostor count) is at or below the target, then report TAR (`genuine >= t` divided by genuine
count), the threshold, both counts, and the achieved FAR. If no observed impostor score reaches the
target, use `max_impostor + epsilon`, which yields FAR 0, and report that the target was below the
set's resolution.

Why the smallest qualifying threshold: it preserves the highest TAR that still meets the FAR
budget. Choosing `max_impostor + epsilon` unconditionally would be needlessly conservative.

**Confidence intervals.** Use a Wilson score interval at 95% for TAR and achieved FAR. These are
nominal: pairs share images, so the effective sample size is smaller and the real interval is wider.
A cluster bootstrap over identities is a follow-up, not part of this change.

**Underpowered rule.** Mark an operating point underpowered when `impostor_count * FAR < 5` (fewer
than five expected false accepts). At FAR 0.001 with 1,541 impostors, the expectation is 1.5, so the
report says so instead of presenting a precise-looking number.

**Backward compatibility.** Keep the per-pair table, genuine/impostor summaries, AUC, EER threshold,
missed pairs, and elapsed time. New metrics are appended.

### 2. Identification metrics

**Closed set.** For every probe image, build a gallery from all other images (other images of the
same identity plus all images of other identities), score each identity by the maximum cosine over
its images, rank identities, and count rank-1 and rank-5. Identities with one image cannot generate
a probe; count and report them as skipped.

**Open set.** Hold out one identity at a time. Probe its images against the gallery of the remaining
identities at the configured threshold. Any accepted match is a false identification. FPIR is false
accepts divided by held-out probes. DIR is the fraction of enrolled probes whose correct identity
ranks first and meets the threshold. This uses the same threshold as matching; the report records
it.

**Tie handling.** Sort by descending score, then identity name ascending, so ranks are deterministic.

Why max over templates: it matches current `stream` behavior and is the simplest thing that can be
compared before and after. A quality-weighted centroid is an accuracy change with its own
evaluation; it is deliberately not folded into this measurement change.

### 3. Quality metrics

**Definitions.**

- `face_px`: maximum of the detection box width and height in original image pixels.
- `iod_px`: Euclidean distance between eye landmarks 0 and 1.
- `detection_score`: the detector's score for that face.
- `blur`: variance of the 3x3 Laplacian response over the luma of the aligned 112x112 crop. Reuse
  the existing alignment; the embedding path is unchanged.
- `pose_offset`: `abs(nose_x - eye_mid_x) / iod_px`, using landmark 2. It is a normalized yaw proxy,
  not a calibrated angle; it is named accordingly.

Why the aligned crop for blur: quality should describe the recognition input, and alignment removes
scale and rotation differences. Blur on the raw box would be dominated by face size.

**Gate reasons.** `too_small`, `low_detection_score`, `blurry`, `off_pose`. All failing reasons are
reported with observed values. A degenerate IOD (zero) is treated as `off_pose`.

**Defaults.**

| Threshold | Default | Evidence |
|---|---|---|
| `min_face_px` | 80 | The rejected Obama image is 45 px; the smallest usable eval image is 80 px; the single-face samples are 298–570 px and the group photo faces are 102–117 px. |
| `min_detection_score` | 0.80 | Usable eval scores start at 0.833; the single-face samples start at 0.873; the group photo has one face at 0.783 that is rejected for enrollment; the rejected image is 0.733. |
| `min_blur` | 50 | Provisional; calibrate with the quality-bin report. |
| `max_pose_offset` | 0.25 | Provisional; calibrate with the quality-bin report. |

The first two accept all 57 usable eval images and every single-face sample. The last two are
explicitly provisional; the report records them so a calibration can replace them without changing
the code contract.

**Where the gate applies.**

- `scan`: always reports metrics and gate status; it never excludes images.
- `gallery` / `stream`: gate enrollment by default. A rejected face is not added as a reference;
  accepted entries behave exactly as before. Each rejection is logged to stderr with its path,
  reasons, and observed values, followed by an aggregate skip count. `--no-gate` restores the old
  behavior.
- `eval --gate`: excludes any pair where either image fails the gate and reports the excluded count.
  The bundled `eval-data/pairs.txt` already excludes the 45 px image via its 80 px filter, so it
  demonstrates no exclusion; the behavior is exercised with a fixture that includes a low-quality
  image.
- `identify --gate`: gates gallery enrollment. `--gate-probes` additionally rejects probes; rejected
  probes are counted and excluded from the metrics, not treated as recognition failures.

Probes are not gated by default. A low-quality probe is still evidence, and silently dropping it
would bias DIR upward.

**Configuration.** Defaults are in code. Override with `FACE_ENGINE_MIN_FACE_PX`,
`FACE_ENGINE_MIN_SCORE`, `FACE_ENGINE_MIN_BLUR`, and `FACE_ENGINE_MAX_POSE`, following the existing
`FACE_ENGINE_THRESHOLD` pattern. This avoids four flags on five commands. Invalid values exit with a
clear error. The alternative, a quality config file, is more flexible but adds surface this change
does not need.

### 4. Quality bins

- Face size: `[0,64)`, `[64,128)`, `[128,256)`, `[256,inf)`.
- Detection score: `[0,0.7)`, `[0.7,0.8)`, `[0.8,0.9)`, `[0.9,1.0]`.

For `eval`, bin a pair by the worse image's value; for `identify`, bin by the probe. Every bin
reports its sample count. Empty bins are labelled empty, not zero accuracy.

### 5. Shared code structure

New modules:

- `src/quality.rs`: `Quality`, `QualityThresholds`, `GateReason`, `assess(image, detection)`.
- `src/gallery.rs`: `Gallery`, `GalleryEntry`, `Candidate`, `EnrollmentStats`; `enroll_dir` with a
  recursive flag; `rank_images` for the existing `gallery` output; `rank_identities` for `identify`.
- `src/metrics.rs`: empirical ROC, Wilson interval, rank metrics, quality bins. `eval.rs` keeps pair
  parsing/caching and orchestrates.
- `src/main.rs`: thin CLI, new `identify`, appended `scan` columns, flags.
- `src/integrity.rs`: `digest(path)` so reports record actual checksums; `verify` reuses it.
- `src/sface.rs`: documentation correction; alignment is already public for the blur metric.

Why `Gallery`: it removes the separate largest-face/enrollment implementations in `gallery` and
`stream`, and gives `identify` one ranking path. `gallery` keeps per-image ranking for compatibility;
`identify` groups by identity. `stream` keeps the file path as the label.

`Gallery::enroll` stores only accepted entries and returns `EnrollmentStats { accepted, skipped,
reasons }`. The gallery stays in memory; persistence is a follow-up.

`eval` keeps its embedding cache and adds a quality cache. Gating filters pairs after both images
are assessed.

### 6. CLI and output

```
face-engine eval <pairs.txt> [--far 0.01,0.001] [--gate] [--json]
face-engine identify <dir> [--threshold T] [--gate] [--gate-probes] [--json]
face-engine scan <dir>
face-engine gallery <dir> <probe> [--no-gate]
face-engine stream [gallery] [--no-gate]
```

- `eval` keeps the existing table and summaries, then appends operating points, bins, and
  provenance.
- `identify` prints an aggregate summary and a per-identity table.
- `scan` appends `face_px`, `iod_px`, `blur`, `pose`, `gate`, `reasons` to the existing four
  columns. The header is the contract; `tools/build_pairs.py` will read by column name. Quality
  columns describe the largest face, matching the existing `largest_px` semantics.
- `gallery`/`stream` log each enrollment rejection with its path, reasons, and observed values to
  stderr, followed by aggregate counts; stdout stays parsable. If every enrollment is rejected,
  `gallery` exits with a clear error; `stream` continues in detection-only mode with a warning.
- `--json` uses `serde_json` with `schema_version: 1` and stable field names. Top-level shape:
  `schema_version`, `protocol`, `models`, `threshold`, `gate`, the command's result section
  (`verification` for `eval`, `identification` for `identify`), `bins`, `counts`, `elapsed_s`.
- Argument parsing stays manual: a small positional/flag parser, no `clap`, to keep the dependency
  and binary surface small. Unknown flags are errors.

### 7. Provenance and reproducibility

Reports include the detector and recognizer paths, pinned checksums, actual checksums, whether the
pinned hash matched, the matching threshold, and the quality thresholds. This makes a result
traceable even when `FACE_ENGINE_SKIP_HASH=1` is used for an experimental export.

### 8. Testing

- Unit tests for the empirical ROC and TAR@FAR on synthetic scores, Wilson bounds, the underpowered
  flag, rank metrics with ties, and single-image identity skips.
- Unit tests for quality: flat vs textured crops for blur, frontal vs shifted nose for pose, known
  size/IOD, multiple gate reasons, invalid thresholds, and degenerate IOD.
- Integration tests (skip when models are absent):
  - `identify` on `eval-data`: expected rank-1 and open-set FPIR on the current set, asserting the
    measured values with a documented tolerance.
  - `eval --gate` filtering is unit-tested with synthetic quality decisions, and an optional
    integration check uses a temporary pairs file that includes the 45 px image (the bundled pairs
    file already filters it out).
  - `scan` new columns parse by header; `build_pairs.py` still yields 55 genuine / 1,541 impostor
    pairs from the new TSV.
  - `--json` is valid and contains the required fields.
  - A gate-passing image produces the same cosine with and without the quality path.
- The existing `pipeline.rs` test must pass unchanged; all `samples/pairs.txt` faces pass the
  defaults.

## Risks / Trade-offs

- **TAR@FAR at 1e-3 is weak** (1.5 expected false accepts on 1,541 impostors) → mark it
  underpowered and report counts/CI; external datasets are the eventual fix.
- **Wilson intervals are nominal** because pairs share images → document the caveat; cluster
  bootstrap is a follow-up.
- **Blur and pose defaults are provisional** and could reject valid camera faces → the two
  evidence-based defaults are conservative, `--no-gate` is available, and the bins make calibration
  straightforward.
- **Gating changes enrollment counts** in `gallery`/`stream` → skip summaries, `--no-gate`, and a
  test for the known 45 px rejection.
- **`scan` TSV is a breaking change** → update `build_pairs.py` to header-based parsing in the same
  change and keep the old four columns unchanged.
- **Quality adds a second alignment per face** (~0.1 ms) → negligible next to the 40 ms embedding;
  reuse the crop later if profiling says otherwise.
- **`serde_json` adds a dependency** → MIT/Apache-2.0 and small; hand-roll only if rejected.
- **Pose offset is a proxy** → name it `pose_offset`, calibrate per deployment, and do not present
  it as an angle.
- **`identify` is serial** → fine for 58 images; parallelism belongs to the throughput change.

## Migration Plan

1. Add `quality` and `metrics` modules with unit tests; no CLI behavior changes yet.
2. Add `Gallery` and `identify`; route `gallery`/`stream` enrollment through the shared loader with
   gating on by default and `--no-gate`.
3. Append `scan` columns and update `tools/build_pairs.py` to header-based parsing in the same
   commit; confirm it still produces 55 genuine / 1,541 impostor pairs.
4. Add `eval` TAR@FAR, bins, `--gate`, and `--json`; keep the existing output.
5. Update docs and record the first 1:N and gated numbers.
6. Rollback: revert the change; there is no persistent state and no model change.

## Open Questions

- The final blur and pose thresholds need calibration from the quality-bin report. Provisional
  values are specified above; this does not change the specs or approach.
- Whether `gallery` should become recursive like `stream` is a separate behavior decision; keep the
  current flat behavior for compatibility.
- A cluster bootstrap for confidence intervals and a quality-weighted centroid for multi-image
  identities are follow-ups, not requirements of this measurement layer.
