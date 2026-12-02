# Tasks

## 1. Disjoint gallery protocol

- [x] 1.1 Add `--gallery <dir>` and `--fpir <target>` to `identify` parsing, make `--fpir` require `--gallery`, and reject `--fpir` together with `--threshold`; verify each invalid combination exits non-zero with a clear message and `--help`/usage lists both flags.
- [x] 1.2 Load the gallery and probe trees independently when `--gallery` is supplied, keep the single-tree load otherwise, and classify probes as known or unknown from the effective (post-gate) gallery; verify a unit test with a synthetic gallery and probe set reports the expected known/unknown counts.
- [x] 1.3 Implement disjoint evaluation: rank without path or identity exclusion, compute DIR over known probes and FPIR over unknown probes, keep known misidentifications out of FPIR, and return undefined (not zero) when a denominator is empty; verify unit tests for each case.
- [x] 1.4 Keep self-gallery mode behavior and label it as a leave-one-identity-out simulation; verify `identify eval-data` and `identify eval-candid/candid` at 0.363 still report DIR 56/57 / FPIR 0/58 and DIR 14/14 / FPIR 4/22 with the simulation label.
- [x] 1.5 Report pre-gate and effective gallery identity counts, turn identities whose gallery images are all gated out into unknown probes, and warn (without failing) when a probe path also appears in the gallery; verify gated and overlapping synthetic cases in unit tests.

## 2. Operating point and sweep

- [x] 2.1 Record the threshold source (`explicit`, `env`, `default_1to1`, `target_fpir`) and implement `--fpir` selection from sorted unknown-probe scores, including the underpowered flag and a clear error when the target cannot be met; verify unit tests for a reachable target, `--fpir 0`, an impossible target with a perfect score, and less than five expected false accepts.
- [x] 2.2 Add the threshold sweep (0.30–0.50 step 0.01 plus the selected point) with DIR/FPIR counts, rates, Wilson intervals and undefined denominators; verify a unit test shows non-increasing counts as the threshold rises and includes the selected point exactly once.

## 3. Reporting

- [x] 3.1 Extend the identification JSON with `protocol`, `known_probes`, `unknown_probes`, `fpir_simulated`, `operating_point`, `sweep`, the per-probe fields (`known`, `dir_accepted`, `open_false`, `open_identity`, `open_score`, `iod_px`, `blur`, `pose_offset`), and the gate `excluded` array; verify with a local run and `jq` that every field is present and existing fields retain their meaning.
- [x] 3.2 Extend human output with protocol and counts, the operating-point source, the sweep table, the failure list (false identifications and known DIR misses), and gated exclusion details; verify `identify eval-candid/candid --json` and the human form both explain the four default-threshold false matches.
- [x] 3.3 Document the new flags, disjoint protocol, threshold sources, and the simulation caveat in `face-engine/README.md`; verify every documented command runs as written against the local datasets.

## 4. Tests and quality gates

- [x] 4.1 Add an integration test that exercises self-gallery JSON compatibility and the new fields using `samples/pairs.txt`-scale inputs; verify it fails if a legacy field disappears or a new field is missing.
- [x] 4.2 Run `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` in `face-engine/`; verify all pass with no warnings.

## 5. Benchmarks

- [x] 5.1 Add the candid-vs-candid 1:1 row from `eval-candid/candid/pairs.txt` to `BENCHMARKS.md` (7 genuine / 224 impostor, EER 0.380, TAR@FAR at 0.01/0.001, underpowered flag, provenance, date); verify the row matches `face-engine eval eval-candid/candid/pairs.txt`.
- [x] 5.2 Choose five candid identities for the unknown set before scoring and record the list; build local-only gallery (portraits of the other ten) and probe (all 15 candid identities) trees under `/tmp/opencode/identification-split/`, then run `identify probes --gallery gallery --fpir 0.01 --json`; verify the output has known and unknown probes, an operating point, and a sweep, and that no split image enters git.
- [x] 5.3 Add the disjoint 1:N row and label the existing candid 1:N rows as leave-one-identity-out simulations in `BENCHMARKS.md`; verify each number against its saved JSON output and record the split identity list, threshold source, denominators and underpowered flag.

## 6. Integration verification

- [x] 6.1 Re-run `eval` on `samples/pairs.txt`, `eval-data/pairs.txt`, `eval-candid/candid/pairs.txt` and `eval-candid/cross/pairs.txt`; verify AUC, EER and TAR@FAR match the recorded values, proving no model, preprocessing or gate movement.
- [x] 6.2 Re-run `identify eval-data` and `identify eval-candid/candid` without `--gallery`; verify the prior counts are reproduced and the output is labelled as a simulation.
- [x] 6.3 Run the documented disjoint benchmark twice; verify the metrics and threshold are identical within floating-point tolerance.
- [x] 6.4 Commit the change and verify `git status --porcelain` is empty and the commit contains no evaluation images or model binaries.

## 7. Review fixes

- [x] 7.1 Make `--fpir` fall back above the maximum score for any allowed false-accept count; verify the tied-top-score unit test and a duplicate-probe fixture both select a threshold and report FPIR 0.
- [x] 7.2 Evaluate the gated gallery first for `--fpir` when the ungated gallery has no unknown probes, reusing that threshold for the ungated report; verify a gating-induced-unknown fixture reports gated FPIR and an undefined ungated FPIR.
- [x] 7.3 Preserve the legacy `gate.excluded_images` value and add `excluded_by_gate`/`would_fail_images`; verify ungated and gated JSON reports.
- [x] 7.4 Add 95% confidence intervals to the human sweep table; verify the operating-point and sweep lines in `identify` output.
- [x] 7.5 Add threshold source, known/unknown counts and denominators to every 1:N benchmark row; verify the matrix is self-describing.

## Workflow follow-up

- Archive the change after review.
- Run the separate CI-hygiene change (`--all-targets`, Python importer tests, `--locked`) after this one.
