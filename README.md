# face-engine

[![CI](https://github.com/msc-labss/face-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/msc-labss/face-engine/actions/workflows/ci.yml)

A clean-room face detection and recognition engine in Rust. Detection and recognition run from two
Apache-2.0 ONNX models through [`tract`](https://github.com/sonos/tract), so the pipeline needs no
vendor SDK, CUDA, licence server, activation or native runtime. It replaces an earlier `neurotec-rs`
binding.

## What is here

| Path | Contents |
|---|---|
| `face-engine/` | Rust crate, CLI, tests, benchmark matrix and dataset tools |
| `FACE_ENGINE_NOTES.md` | Implementation notes: preprocessing trap, alignment, calibration, Pi notes |
| `openspec/` | Behaviour specs and change history |
| `.github/workflows/ci.yml` | Format, clippy, model fetch and test job |
| `LICENSE` | Apache-2.0 |

## Quick start

Requirements: Rust stable, `curl` and `sha256sum`.

```bash
git clone https://github.com/msc-labss/face-engine.git
cd face-engine/face-engine   # repository root, then the Rust crate
./tools/fetch_models.sh
cargo build --release
./target/release/face-engine match samples/obama_a.jpg samples/obama_b.jpg
```

The fetch script pins an OpenCV Zoo commit and verifies both models against the SHA-256 constants in
`src/integrity.rs`. Model binaries are not committed. `cargo test` runs the model-dependent tests when
`models/` is populated and skips them with a message otherwise.

## Commands

| Command | Purpose |
|---|---|
| `attrs <image>` | Face count, detection score, bounding box and five landmarks |
| `match <A> <B>` | Cosine similarity between the largest face in each image |
| `gallery <dir> <probe>` | Rank a directory against a probe; enrollment is quality-gated by default |
| `scan <dir>` | TSV of per-image face count, quality metrics and gate status |
| `eval <pairs.txt>` | 1:1 calibration: AUC, EER, TAR@FAR, quality bins and provenance |
| `identify <probes> [--gallery <dir>]` | 1:N evaluation: ranks, DIR, FPIR, threshold sweep and per-probe evidence |
| `stream [gallery]` | Read MJPEG from stdin and detect or match each frame |

See [`face-engine/README.md`](face-engine/README.md) for flags and examples. For 1:N, prefer a
disjoint gallery and an explicit operating point:

```bash
./target/release/face-engine identify /path/to/probes --gallery /path/to/gallery --fpir 0.01
```

`--fpir` selects the threshold from measured unknown-probe FPIR. Without `--gallery`, FPIR is a
leave-one-identity-out simulation and is labelled as such.

## Measured behaviour

| Dataset / protocol | Key result |
|---|---|
| Local portraits, 1:1 (55 genuine / 1,541 impostor) | AUC 1.000, EER 0.360 — ceiling effect, not a product claim |
| LFW, 1:1 (6,000 pairs) | AUC 0.982, EER 5.2%, TAR@FAR 0.01 0.900 |
| Portrait-vs-candid, 1:1 (924 pairs) | AUC 0.977, EER 4.8%, TAR@FAR 0.01 0.885 |
| Candid-vs-candid, 1:1 (7 genuine / 224 impostor) | EER 0.380; highest impostor 0.3789 |
| Candid 1:N, self-gallery (22 probes) | FPIR 4/22 at the 1:1 default 0.363 — 15-identity simulation |
| Candid 1:N, disjoint (14 known / 8 unknown) | DIR 13/14, FPIR 0/8 at `--fpir 0.01`, underpowered |
| LFW 1:N open-set (1,000 gallery, 500 known / 1,000 unknown) | DIR 364/500, FPIR 325/1,000 (32.5%) at 0.40; 642/1,000 (64.2%) at 0.363 |
| LFW 1:N open-set (`--fpir 0.01`) | DIR 220/500, FPIR 9/1,000 (0.9%) at 0.573 — in-sample, not independent |

The full matrix, provenance and run dates are in [`face-engine/BENCHMARKS.md`](face-engine/BENCHMARKS.md).
The local portrait AUC is a ceiling; use the LFW and candid rows for external evidence.

## Caveats

- **Open-set 1:N is the weak spot.** On a 1,000-identity LFW split, the 0.363 1:1 default accepts
  a false identity for 642/1,000 unknown probes (64.2%); the pre-registered 0.40 point gives
  325/1,000 (32.5%), and 1% FPIR needs 0.573 with DIR 44.0% (in-sample). The candid 4/22 is a
  15-identity domain-shift/threshold-sensitivity check, not a powered FPIR measurement. Calibrate
  a deployment gallery before any watchlist claim.
- **The 0.363 threshold is the 1:1 default.** The same-domain candid 1:1 EER is 0.380, and the
  LFW 1:N result shows the default is far below a usable 1:N operating point. Select a 1:N
  threshold explicitly.
- **No attributes, liveness or tracking.** Gender, age, expression, glasses, masks and anti-spoofing
  are absent; video would need IoU/embedding tracking.
- **Detector limits.** Fixed 640×640 input; faces below roughly 40 px in a large frame are likely
  missed, and extreme poses are weaker than a commercial engine.
- **Single-threaded inference.** Raspberry Pi 5 numbers are estimates, not measurements.
- **A photo of a face matches.** There is no anti-spoofing.

## Data and licence

Evaluation images in `face-engine/eval-data/`, `face-engine/eval-candid/` and any local LFW copy are
**local-only and not redistributed**. Only manifests, pair lists and `dataset.json` files are
tracked. The committed `samples/` images are public-domain U.S. government works. Models and code are
Apache-2.0; see [`LICENSE`](LICENSE) and [`face-engine/THIRD_PARTY.md`](face-engine/THIRD_PARTY.md).

## Documentation

- [`face-engine/README.md`](face-engine/README.md) — build, commands and configuration
- [`FACE_ENGINE_NOTES.md`](FACE_ENGINE_NOTES.md) — implementation and the preprocessing trap
- [`face-engine/BENCHMARKS.md`](face-engine/BENCHMARKS.md) — benchmark matrix and provenance
- [`openspec/specs/`](openspec/specs/) — evaluation and quality-gate behaviour contracts
