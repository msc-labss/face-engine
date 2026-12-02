# Tasks

## 1. Split builder and fixture coverage

- [x] 1.1 Add `face-engine/tools/build_1n_split.py` with `lfw_root`, `--out`, `--gallery`, `--known`, `--unknown` and `--seed` arguments, deterministic SHA-256 identity ordering, image selection, eligibility checks and a clear error on insufficient source. Verify: `python3 face-engine/tools/build_1n_split.py --help` lists every argument and the fixture tests below pass.
- [x] 1.2 Implement the symlink output tree, `split.json`, `probes/dataset.json` and `gallery/dataset.json`, atomic writes, disjointness checks and refusal to write into a non-empty destination. Verify: a fixture split contains only symlinks, the manifest counts match the tree, and a re-run into the same destination exits non-zero without changing it.
- [x] 1.3 Add a `LfwSplitTests` class to `face-engine/tools/test_importers.py` covering determinism, requested counts, gallery/probe disjointness, unknown identities absent from the gallery, insufficient source with no partial output, non-empty destination, local-only symlinks and valid metadata. Verify: `python3 face-engine/tools/test_importers.py` passes.
- [x] 1.4 Add the Python fixture suite to `.github/workflows/ci.yml`. Verify from a fresh clone: clone the repository to `/tmp`, run `python3 face-engine/tools/test_importers.py`, and confirm the workflow contains the same command; the Rust job remains unchanged.
- [x] 1.5 Document the split protocol, seed, default counts, output layout and local-only rule in `face-engine/README.md` and `FACE_ENGINE_NOTES.md`, including the exact command. Verify: every documented command runs as written against a fixture or the local LFW copy, and the docs state that images are never committed.

## 2. Generate and run the LFW open-set split

- [x] 2.1 Generate the split from the local LFW copy used for the 6,000-pair row, using the pre-registered seed and the 1,000 / 500 / 1,000 defaults, into a local split root outside the repository. Verify: `split.json` reports 1,000 gallery identities, 500 known probes and 1,000 unknown probes; no gallery path appears in the probe tree; every symlink resolves; no image file was copied.
- [x] 2.2 Run the baseline at the 0.363 default: `face-engine identify "$SPLIT/probes" --gallery "$SPLIT/gallery" --json` with `FACE_ENGINE_THRESHOLD` unset. Verify: exit 0, JSON has `protocol=disjoint_gallery`, `threshold_source=default_1to1`, `unknown_probes=1000`, and DIR/FPIR counts and confidence intervals; save the JSON output.
- [x] 2.3 Run the pre-registered primary point at `--threshold 0.40`. Verify: exit 0, JSON has `threshold_source=explicit`, threshold 0.40, and DIR/FPIR counts and confidence intervals; save the JSON output.
- [x] 2.4 Run the secondary in-sample point at `--fpir 0.01`. Verify: exit 0, JSON has `threshold_source=target_fpir`, achieved FPIR at or below 0.01, and the selected threshold appears in the sweep; record it as in-sample evidence, not an independent estimate.
- [x] 2.5 Confirm the split remains unchanged after the runs. Verify: `split.json` checksum and counts are identical before and after, and no probe/gallery path was modified.

## 3. Benchmark rows, claims and integration checks

- [x] 3.1 Add the LFW open-set 1:N rows to `face-engine/BENCHMARKS.md` from the saved JSON: gallery/known/unknown counts, DIR and FPIR with denominators and 95% Wilson intervals, threshold and source, protocol/seed, dataset provenance and run date. Verify: every number matches the JSON, the `target_fpir` row is labelled in-sample, and any underpowered point is marked.
- [x] 3.2 Update `face-engine/README.md` to use the LFW disjoint split as the open-set evidence and keep the candid 4/22 as the domain-shift/threshold-sensitivity example. Verify: the README numbers match `BENCHMARKS.md`, no claim exceeds the reported interval, and the 0.363 1:1 default is still documented as unchanged.
- [x] 3.3 Update `FACE_ENGINE_NOTES.md` sections 4.5 and 6 with the LFW 1:N protocol, the pre-registered 0.40 point and the remaining caveats. Verify: the notes do not describe the LFW 1:1 row as an open-set measurement and do not present the in-sample `--fpir` result as independent.
- [x] 3.4 Run the unchanged Rust checks: `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test`. Verify: all pass with the models present; no inference or CLI behavior changed.
- [x] 3.5 Run `openspec validate add-lfw-open-set-identification --strict`. Verify: exit 0.
- [x] 3.6 Check the working tree for leaked data: `git status --short` and `git diff --stat` list only the intended tool, tests, workflow, docs and change artifacts; no LFW image, split symlink or local split root is tracked. Verify: `git status --short` shows no untracked LFW or split files.

## Workflow follow-up

- Archive the change after review and after the LFW benchmark rows are recorded.
- Archive `calibrate-identification-operating-point` separately if it is still open; do not mix it into this change.
