# Proposal

## Why

The engine's open-set 1:N claim rests on 22 candid probes across 15 identities and, in the disjoint
case, **8 unknown probes**. A 0/8 result has a 95% upper bound near 32%, so neither the 18.2%
self-gallery FPIR nor the 0.326 threshold selected by `--fpir 0.01` is a supportable operating
point. A threshold sweep shows the 18.2% is mostly the 1:1 default: 0.38-0.40 gives DIR 14/14 and
FPIR 0/22, while 0.41 drops DIR to 12/14. The engine cannot choose that window, or defend it,
without an external set with hundreds of unknown identities.

LFW is already local and large enough: 5,749 identities, 13,233 images, and 1,680 identities with
at least two images. The existing 6,000-pair LFW row is a verification protocol and says nothing
about FPIR. The missing piece is a deterministic open-set 1:N split and a benchmark row measured on
it. No model, preprocessing or threshold change is needed; this is a measurement change that makes
every later accuracy decision testable.

## What Changes

- Add `face-engine/tools/build_1n_split.py`, a deterministic split builder that turns a local LFW
  tree into a disjoint gallery, known-probe and unknown-probe tree, a `split.json` manifest and
  `dataset.json` metadata. Defaults: 1,000 gallery identities, 500 known probes and 1,000 unknown
  probes; seed and counts are CLI options. The builder uses symlinks/references only; no image
  bytes are copied or committed.
- Pre-register the split before measuring: identity order is SHA-256(seed:identity), images are
  selected in sorted order, and the same source, seed and counts reproduce the same split. The
  manifest records source, licence, seed, protocol, counts and every selected path.
- Measure three LFW 1:N points: the 0.363 1:1 default as a baseline, a fixed pre-registered 0.40
  threshold (`explicit`) as the candidate operating point, and `--fpir 0.01` as a secondary
  in-sample threshold-selection check. The 0.40 value comes from the existing candid sweep
  (0.38-0.40 is the no-loss window; 0.41 drops DIR) and is fixed before the LFW run.
- Add LFW open-set 1:N rows to `face-engine/BENCHMARKS.md` with gallery/known/unknown counts,
  DIR/FPIR and 95% Wilson intervals, threshold source, protocol/seed, dataset provenance and run
  date. Label the `--fpir` row as in-sample so its FPIR is not read as an independent estimate.
- Update `README.md` and `FACE_ENGINE_NOTES.md`: the open-set claim moves from the 15-identity
  candid self-gallery simulation to the LFW disjoint split; the candid 4/22 remains the
  domain-shift and threshold-sensitivity example. No existing benchmark rows are removed.
- Add fixture tests for the split builder to `tools/test_importers.py` and run the Python fixture
  suite in CI so the new tool is covered.
- No inference changes: the 0.363 1:1 default, the YuNet/SFace models, preprocessing, alignment and
  quality gate are untouched. This change alters benchmark claims, not the matching path.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `face-evaluation`: add a deterministic LFW open-set 1:N split requirement and extend the
  benchmark-report requirement to include the LFW 1:N rows, their denominators, confidence
  intervals and in-sample threshold labelling.

## Impact

- New `face-engine/tools/build_1n_split.py`; fixture tests in `face-engine/tools/test_importers.py`;
  `.github/workflows/ci.yml` gains the Python fixture step.
- `face-engine/README.md`, `face-engine/BENCHMARKS.md`, `FACE_ENGINE_NOTES.md`.
- No Rust inference or CLI behavior changes. `identify --gallery` already supports the split, and
  `DatasetMeta` already reads `dataset.json`; both are reused as-is.
- Data: LFW remains a local-only research-use dataset; images are never copied into the repository
  or committed. Only the local split manifest, benchmark rows and documentation are tracked. The
  split is reproducible from a local LFW copy with the recorded seed and counts.
- Benchmark claims: the new LFW 1:N rows replace the candid 1:N simulation as the headline
  open-set evidence. The 0.363 1:1 default is unchanged; 0.40 is a measured candidate, not a new
  default.
- Runtime: the default split uses 2,500 images. Enrollment and probing are single-threaded, so
  expect minutes on x86_64 and longer on a Pi; this is a benchmark, not a real-time path.
