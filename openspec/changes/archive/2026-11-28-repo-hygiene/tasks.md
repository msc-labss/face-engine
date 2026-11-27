# Tasks

## 1. Rewrite history first

- [x] 1.1 Confirm the rewrite is safe: `git rev-list --count HEAD` prints `1`, `git remote -v` is empty, and the only untracked paths are under `openspec/changes/repo-hygiene/`. Stop and re-plan if a remote or extra commit exists.
- [x] 1.2 Extend `face-engine/.gitignore` with `models/*.onnx` and image patterns under `eval-data/` and `eval-candid/`, leaving `README.md`, `dataset.json`, `pairs.txt`, `manifest.jsonl` and `excluded.txt` tracked; verify `git status --porcelain --ignored face-engine/models face-engine/eval-data face-engine/eval-candid` marks the binaries and images as ignored.
- [x] 1.3 Untrack the model binaries and dataset images with `git rm --cached`, run from the repo root; verify `git ls-files | grep -E '\.onnx$|eval-(data|candid)/.*\.(jpg|jpeg|png)$'` prints nothing and `test -f face-engine/models/sface.onnx && test -f face-engine/eval-data/barack_obama/1.jpg` still succeeds.
- [x] 1.4 Amend the initial commit with `git commit --amend --no-edit`; verify `git rev-list --count HEAD` is `1`, `git ls-tree -r --name-only HEAD -- face-engine/models face-engine/eval-data face-engine/eval-candid | grep -E '\.(onnx|jpe?g|png)$'` prints nothing (sample images stay tracked), and `git status --porcelain` lists only the new `face-engine/.gitignore` and `openspec/changes/repo-hygiene/` files.
- [x] 1.5 Run `git reflog expire --expire=now --all && git gc --prune=now`, then verify `du -sh .git` is under 15 MB and the working-tree model/dataset files are untouched.

## 2. Model fetch path

- [x] 2.1 Add executable `face-engine/tools/fetch_models.sh` that downloads both models from OpenCV Zoo URLs pinned to a commit, verifies each SHA-256 against the constants in `src/integrity.rs`, and skips a file whose hash already matches; verify by moving `models/*.onnx` aside, running the script, and comparing `sha256sum` output with the two constants.
- [x] 2.2 Add `face-engine/models/README.md` with the source URLs, pinned commit, Apache-2.0 licence, expected hashes and the fetch command; verify the documented command runs as written.
- [x] 2.3 Update `face-engine/README.md` so the build and test steps fetch models before compiling or testing; verify the sequence from a fresh clone in task 6.1.
- [x] 2.4 Verify graceful degradation is unchanged: with models absent `cargo test` passes and reports the skip; with models present it runs the model-dependent tests.

## 3. Licence and toolchain metadata

- [x] 3.1 Confirm the licence with the owner (recommendation: Apache-2.0, matching the models and dependencies), add the root `LICENSE`, and set `license` in `face-engine/Cargo.toml`; verify `cargo metadata --no-deps --format-version 1` reports the same identifier.
- [x] 3.2 Add `rust-toolchain.toml` declaring stable with the `rustfmt` and `clippy` components; verify `rustup show active-toolchain` resolves it and `cargo fmt --check` runs.

## 4. CI

- [x] 4.1 Add `.github/workflows/ci.yml` that checks out the repo, installs the declared toolchain with `rustfmt` and `clippy`, caches Cargo, runs `tools/fetch_models.sh`, asserts both model files exist, then runs `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` in `face-engine/`; verify the YAML parses (for example with `actionlint` or a YAML parser).
- [x] 4.2 Verify the CI guard: with models temporarily moved aside, the existence check fails the job rather than letting the integration test skip; restore the files afterwards.

## 5. OpenSpec context

- [x] 5.1 Fill `openspec/config.yaml` `context` with the constraints an agent cannot infer from code: datasets and model binaries stay local-only, no vendor SDK or Neurotechnology code, pure-Rust offline runtime through `tract`, raw 0–255 BGR model input, pinned model SHA-256 checks, single-threaded scope, Raspberry Pi 5 as the deployment target, and external benchmarks in `BENCHMARKS.md` taking precedence over the local AUC.
- [x] 5.2 Fill `openspec/config.yaml` `rules` so proposals touching models, datasets or benchmarks must state provenance and whether files stay local-only, and tasks must name their verification command; verify with `openspec validate --all --strict` and `openspec list --json`.

## 6. Integration verification

- [x] 6.1 Commit the change artifacts and hygiene edits as a normal second commit; verify `git status --porcelain` is empty and `git log --oneline` shows exactly two commits.
- [x] 6.2 Clone the repository into a temporary directory, run `face-engine/tools/fetch_models.sh`, then `cargo build --release` and `cargo test`; verify all 7 model-dependent pipeline tests execute rather than skip and pass.
- [x] 6.3 Verify the policy holds: `git ls-files | grep -E '\.onnx$|eval-(data|candid)/.*\.(jpg|jpeg|png)$'` prints nothing, `du -sh .git` is under 15 MB, and `openspec validate --all --strict` passes.
- [x] 6.4 Verify the README quick start in the clone: the fetch and sample commands run as written, and the README states that the `eval-data` and `identify` examples require the local-only set.

## Workflow follow-up

- Archive the change with `openspec archive repo-hygiene` after review.
- Do not rewrite history again once a remote exists or another clone has been made.
