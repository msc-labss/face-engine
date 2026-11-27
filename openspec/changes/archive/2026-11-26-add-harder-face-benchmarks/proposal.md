# Proposal

## Why

The archived measurement change made the engine measurable, but the evidence is still a
20-identity official-portrait set: AUC 1.0, rank-1 57/57, and FPIR 0/58 with a 95% upper bound of
about 6.3%. Those are ceiling effects, not robustness. Before choosing a model, a tracking path, or
a product claim, the engine needs external and candid data that exercise pose, age, lighting,
expression and domain shift. The datasets also need provenance so results are comparable and
auditable.

## What Changes

- Add a dataset metadata sidecar (`dataset.json`) and report its name, version/date, source,
  licence and notes in `eval` and `identify` human and JSON output. A missing sidecar is reported
  as an unlabeled local pair set, not silently omitted.
- Add a reproducible LFW importer that writes the standard `same|diff` pair file plus dataset
  metadata. Source images remain local-only and are not redistributed.
- Add a documented generic importer for normalized `same|diff` lists derived from CFP-FP and
  AgeDB, so harder protocols can be run without engine changes. Dataset-specific adapters are
  added when the source formats are available; all imports record the source and licence.
- Add a candid portrait set for the existing 20 identities: fetch event/speech photos from
  Wikimedia Commons, record licences, require a manual audit, allow a lower face-size floor for
  candid probes, and build cross-set portrait-vs-candid pairs.
- Add `tools/build_cross_pairs.py` and a `--min-px` option to `tools/build_pairs.py`.
- Record a benchmark matrix in `BENCHMARKS.md`: local portrait, LFW, candid cross-set, and any
  CFP-FP/AgeDB run that is available, with TAR@FAR, AUC/EER, 1:N metrics where applicable, dates
  and provenance.
- Update `README.md`, `eval-data/README.md` and `FACE_ENGINE_NOTES.md` with the benchmark commands,
  dataset provenance rules and the measured results.
- No breaking changes: current `eval`, `identify` and `scan` behavior stays intact; the dataset
  section is additive.

**Not in this change:** cluster-bootstrap confidence intervals. The dataset metadata will make
identity clusters available, but the resampling design and the 1:1 cluster definition deserve a
separate change. The current nominal Wilson intervals remain, with their documented caveat.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `face-evaluation`: add dataset provenance, standard benchmark import, candid-set reproducibility,
  and benchmark-report requirements.

## Impact

- `src/eval.rs`, `src/identify.rs`, `src/main.rs`: read the dataset sidecar and report it in human
  and JSON output; no metric changes.
- New `src/dataset.rs` (or an `eval` submodule): metadata parsing and fallback.
- `tools/import_lfw.py`, `tools/import_pairs.py`, `tools/fetch_candid.py`,
  `tools/build_cross_pairs.py`, `tools/build_pairs.py`.
- `BENCHMARKS.md`, `README.md`, `eval-data/README.md`, `FACE_ENGINE_NOTES.md`.
- No new Rust dependencies; `serde_json` is already present.
- Datasets are local-only and not redistributed; each import records source URLs and licences.
- Out of scope: cluster bootstrap, model swap, streaming/tracking, gallery persistence,
  attributes/liveness, Pi measurement.
