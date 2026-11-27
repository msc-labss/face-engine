# Proposal

## Why

The repository's first commit contains ~65 MB of artifacts that its own documents say must not be
there: both ONNX models (README: "not vendored in git") and every evaluation image under
`eval-data/` and `eval-candid/` (dataset README: "local only"; `face-evaluation` spec: images
"SHALL NOT be copied into the repository"). It also lacks the basics a shared repository needs:
no licence, no CI, no pinned toolchain, and an empty `openspec/config.yaml` that leaves the
project's non-obvious constraints invisible to agents. There is one commit and no remote, so
fixing the history now costs a single amend instead of a rewrite.

## What Changes

- **Rewrite the initial commit** to remove `face-engine/models/*.onnx` (38 MB) and all images
  under `face-engine/eval-data/` and `face-engine/eval-candid/` from tracking. Manifests
  (`dataset.json`, `pairs.txt`, `manifest.jsonl`, `excluded.txt`, READMEs) stay tracked.
- Extend `.gitignore` so models and dataset images cannot be re-added by accident.
- Add `face-engine/tools/fetch_models.sh`: downloads both OpenCV Zoo models from pinned URLs and
  verifies the SHA-256 values already pinned in `src/integrity.rs`, so a fresh clone can rebuild a
  working engine without vendoring binaries.
- Document the fetch step in `face-engine/README.md` and `face-engine/models/README.md`.
- Add a root `LICENSE` and the matching `license` field in `Cargo.toml`. **Licence choice is the
  owner's decision**; Apache-2.0 is the recommendation because both models and the dependency tree
  are Apache-2.0. Leave `rust-version` unset until an MSRV is measured rather than guessing one.
- Fill `openspec/config.yaml` with project context and per-artifact rules: local-only datasets, no
  vendor SDK, raw 0–255 BGR preprocessing, pinned model hashes, offline/pure-Rust constraint,
  single-threaded scope, and the Raspberry Pi target.
- Add GitHub Actions CI (assumed host; no remote exists yet): `cargo fmt --check`,
  `cargo clippy -- -D warnings`, `cargo test`, with the model fetch step and an existence check so
  a failed download fails CI instead of letting the integration test skip.
- Add `rust-toolchain.toml` declaring stable plus `rustfmt` and `clippy` components.

**BREAKING**: rewriting the initial commit changes its hash. Acceptable only while the repository
has no remote and no clones; do it before publishing.

## Capabilities

No capability changes. This is repository tooling, documentation and configuration; no observable
face-engine behaviour changes, so the change opts out of specs with `skip_specs: true`.

### New Capabilities

- None.

### Modified Capabilities

- None.

## Impact

- Git history: the single initial commit is amended; working tree content for models and datasets
  is preserved locally but untracked.
- `face-engine/.gitignore`, `face-engine/models/`, `face-engine/eval-data/`,
  `face-engine/eval-candid/`, `face-engine/README.md`, `face-engine/Cargo.toml`.
- `openspec/config.yaml` (agent context and rules), new `.github/workflows/ci.yml`,
  `rust-toolchain.toml`, root `LICENSE`.
- Fresh clones and CI must run the model fetch step; `cargo test` continues to skip model-dependent
  tests when models are absent, so a missing fetch degrades silently unless CI fetches first.
- `openspec validate` must pass with the `skip_specs` marker.
