# Tasks

## 1. Dataset metadata and reporting

- [x] 1.1 Add `samples/dataset.json` and `eval-data/dataset.json` with `name`, `version`, `source`, `licence` and `notes`; verify both parse as JSON and describe the correct dataset roots.
- [x] 1.2 Implement `src/dataset.rs` with `DatasetMeta`, required-field validation, `load(root)` (unlabeled fallback) and JSON/human rendering helpers; add unit tests for valid, missing, malformed and missing-field files; verify `cargo test --release dataset` passes.
- [x] 1.3 Wire `eval` to load `dataset.json` from the pairs file's directory and print the dataset block in human and JSON output; verify `eval samples/pairs.txt --json` reports `dataset.name == "samples"`, a temporary pairs file without metadata reports `labelled: false`, and a malformed file exits non-zero with a clear error.
- [x] 1.4 Wire `identify` to load `dataset.json` from the target directory and print it in human and JSON output; verify a temporary two-identity directory with metadata reports it and the existing JSON-schema test is extended.
- [x] 1.5 Update `README.md`, `eval-data/README.md` and `FACE_ENGINE_NOTES.md` with the `dataset.json` convention and new output; verify the documented commands run as written.

## 2. Standard benchmark import

- [x] 2.1 Implement `tools/import_lfw.py` to parse the official 10-fold LFW pair list, map `name idx` to `<name>/<name>_<idx:04d>.jpg`, validate the 6,000-pair count and referenced images, and atomically write `pairs-face-engine.txt` plus `dataset.json`; verify a synthetic two-identity / four-image fixture writes four pairs and metadata, and a missing image fails without partial output.
- [x] 2.2 Implement `tools/import_pairs.py` for normalized `same|diff` lists with `--name`, `--version`, `--source`, `--licence` and path validation; verify a fixture writes `dataset.json`, and document the normalized CFP-FP/AgeDB path.
- [x] 2.3 Obtain LFW locally (or use an existing copy), run `import_lfw.py`, and verify `pairs-face-engine.txt` has 6,000 pairs and a valid `dataset.json`; run a 100-pair smoke `eval` to verify the imported paths and provenance.
- [x] 2.4 Run the full LFW 6,000-pair `eval` and record TAR@FAR, AUC and EER in `BENCHMARKS.md` with the dataset version, command, date and runtime; verify the recorded numbers match the command output.
- [x] 2.5 Normalize a local CFP-FP/AgeDB pair list to the generic `same|diff` format and run it if a local copy is available; otherwise record the row as "not run" with the reason; verify the generic importer fixture and the matrix row.
- [x] 2.6 Document the LFW and generic import commands, source URLs and licence rules in `README.md` and `eval-data/README.md`; verify the documented commands run.

## 3. Candid set and cross-set pairs

- [x] 3.1 Implement `tools/fetch_candid.py` for event/speech/rally photos of the 20 identities with given+surname filtering, per-image licence manifest and a `--limit`/`--dry-run` path; verify a limited run writes images and manifest entries.
- [x] 3.2 Add `--min-px` (default 80) and `--exclude` to `tools/build_pairs.py`; verify the default still produces 55 genuine / 1,541 impostor pairs on `eval-data`, and a lower floor or exclusion changes only the intended images.
- [x] 3.3 Implement `tools/build_cross_pairs.py` with scan-TSV inputs, portrait/candid size floors, exclusion support, relative paths and cross-set `dataset.json`; verify a two-identity fixture produces the expected genuine/impostor counts and paths.
- [x] 3.4 Fetch the candid set, run `scan`, audit the images, record rejected paths in `eval-candid/candid/excluded.txt`, and build `eval-candid/candid/pairs.txt`; verify per-identity coverage and that excluded images are absent, then run `identify eval-candid/candid` and record rank-1/DIR/FPIR.
- [x] 3.5 Build `eval-candid/cross/pairs.txt` and `eval-candid/cross/dataset.json`, run `eval` on the cross set, and record the cross-set TAR@FAR/AUC/EER in `BENCHMARKS.md`; verify the numbers match the command output.
- [x] 3.6 Document the candid fetch/audit and cross-set commands in `eval-data/README.md` and `FACE_ENGINE_NOTES.md`; verify the documented commands run.

## 4. Benchmark matrix and integration

- [x] 4.1 Create `face-engine/BENCHMARKS.md` with the dataset/protocol table, commands, provenance and dates for the local portrait set, LFW, the candid cross-set, candid 1:N and any CFP-FP/AgeDB run; verify every row matches actual command output.
- [x] 4.2 Add integration tests for dataset metadata (labelled, unlabeled, malformed) and the importer pair-building fixtures; verify the Rust and Python fixture tests pass.
- [x] 4.3 Run `cargo test --release` and `cargo build --release`; verify all unit, integration and fixture tests pass.
- [x] 4.4 Run every documented benchmark command on the local sets and verify the matrix, README and notes match; confirm no model files, licences or engine metrics changed and the pinned checksums still match.
- [x] 4.5 Run `openspec validate "add-harder-face-benchmarks" --strict` and `openspec validate --specs --strict`; verify both pass.
