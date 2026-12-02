# Design

## Context

See `proposal.md` for motivation. The relevant current state:

- LFW is already present locally for the 1:1 row in `BENCHMARKS.md`: 5,749 identities, 13,233
  images, and 1,680 identities with at least two images. `tools/import_lfw.py` writes the official
  6,000-pair verification file; there is no 1:N split.
- `identify --gallery` already implements disjoint open-set 1:N: it classifies probes as known or
  unknown by gallery identity, uses unknown probes for FPIR, reports DIR/FPIR with Wilson
  intervals and a threshold sweep, and honours `--threshold` or `--fpir`.
- `DatasetMeta::load` reads `dataset.json` from the probe root. Symlinked image trees are followed
  by `gallery::load_entries`, and `identify::overlapping_paths` canonicalises paths for overlap
  checks.
- `src/yunet.rs`, `src/sface.rs`, `src/quality.rs`, `src/gallery.rs` and the 0.363 1:1 default are
  unchanged by this change.

## Goals / Non-Goals

**Goals:**

- Produce a statistically useful open-set 1:N measurement of the full detection, alignment and
  recognition pipeline on an external dataset.
- Make the split deterministic and reproducible from the local LFW tree and a recorded seed.
- Keep LFW local-only: no image bytes are copied into the repository or committed.
- Separate a pre-registered operating point from an in-sample `--fpir` selection so the benchmark
  does not overstate FPIR precision.
- Add the split tool, fixture tests, benchmark rows and documentation without changing inference.

**Non-Goals:**

- No model, preprocessing, alignment or quality-gate change; no new Rust CLI flag.
- No expansion of the candid set, no CFP-FP/AgeDB acquisition, no cluster bootstrap.
- No multi-image gallery aggregation experiment; that needs a different split.
- No production watchlist claim. LFW is mostly frontal and easier than candid; it is an external
  check, not deployment evidence.

## Decisions

### 1. Default protocol: 1,000 gallery / 500 known / 1,000 unknown

One gallery image for each of 1,000 identities, one different image for each of 500 known probes,
and one image from each of 1,000 identities absent from the gallery. Total 2,500 images.

Power rationale:

- 0 false accepts in 1,000 unknown probes gives a 95% Wilson upper bound near 0.37%, versus 32%
  for the current 0/8 split.
- At a true FPIR of 1%, 1,000 probes expect about 10 false accepts, so the interval is useful
  rather than degenerate.
- 500 known probes give a DIR interval of roughly ±4.4 percentage points at 95%.
- A 1,000-identity gallery is about 67 times the 15-identity candid gallery, so it exercises the
  false-match scaling that the candid set cannot.

LFW has 1,680 identities with at least two images, so 1,000 gallery identities plus 500 known
probes is feasible; the 1,000 unknown identities can come from the singleton identities. The tool
accepts `--gallery`, `--known` and `--unknown` overrides and fails clearly if the source cannot
supply them.

Alternative considered: 500/500/500 is faster but gives only about 0.6% FPIR resolution and a
smaller gallery. 2,000/1,000/2,000 exceeds what the multi-image identities can support. The chosen
defaults are the largest round split that fits LFW's identity distribution.

### 2. One image per gallery identity; defer multi-image aggregation

The current identity score is the maximum over gallery images. With one image per identity the
split measures the matching path without the max-over-images tail bias, which keeps this change
focused. Testing centroid/top-k aggregation is a separate experiment that needs a split with
multiple gallery images; it is listed as an open question.

Known probes use a second image of the same identity, so gallery and probe images are distinct by
construction. Unknown probes use an image from an identity that appears nowhere in the gallery or
known set.

### 3. Deterministic ordering without an RNG

Identity order is `SHA-256(seed + "\0" + identity)`; image order is lexicographic. The first image
is the gallery image, the second is the known probe, and the first is the unknown probe. This is
stable across Python versions, filesystems and locales, unlike `random.Random.shuffle` or
directory order. The split manifest contains no timestamp, so the same inputs produce the same
manifest bytes; the benchmark row carries the run date.

Alternative considered: a version-pinned random shuffle. Rejected because reproducibility would
depend on Python's RNG and shuffle implementation.

### 4. Symlink tree, no copies, no overwrite

Output layout under a local split root (normally below the local LFW root, never inside the
repository):

```
<split-root>/
  gallery/<identity>/<image>.jpg      -> relative symlink to the LFW source
  probes/<identity>/<image>.jpg       -> relative symlink to the LFW source
  gallery/dataset.json
  probes/dataset.json
  split.json
```

Relative symlinks keep the split movable with the LFW root. `gallery::load_entries` follows file
symlinks, and `identify` warns if a probe path canonicalises to a gallery path. The builder refuses
a non-empty destination and has no `--force`; deleting an existing tree is left to the user.

Alternative considered: a manifest-only split plus an `identify --manifest` flag. Rejected because
it changes Rust CLI behavior for no measurement benefit; the symlink tree already works with the
existing command.

### 5. Two metadata files with distinct jobs

`probes/dataset.json` and `gallery/dataset.json` carry the four fields `DatasetMeta` requires
(`name`, `version`, `source`, `licence`) plus notes. `split.json` is the authoritative manifest:
schema version, source root, source description, licence, seed, protocol, requested and actual
counts, identity lists and every selected image path. `DatasetMeta` ignores extra fields, so the
report shows the required provenance while the manifest keeps the full split record.

The split root and manifest are local-only. The benchmark row records the seed, protocol and
counts so the split can be regenerated from the same LFW copy; no identity list needs to be
committed for the benchmark to be reproducible.

### 6. Threshold policy: baseline, pre-registered primary, in-sample secondary

Three runs on the same split:

| Row | Threshold | Source | Purpose |
|---|---|---|---|
| Baseline | 0.363 | `default_1to1` | Shows the cost of reusing the 1:1 default at 1,000 identities |
| Primary | 0.40 | `explicit` | Pre-registered candidate operating point from the candid sweep |
| Secondary | selected by `--fpir 0.01` | `target_fpir` | Exploration only; threshold is in-sample |

The 0.40 value is fixed before the LFW run. It comes from the existing candid sweep: 0.38-0.40
gives DIR 14/14 and FPIR 0/22, while 0.41 drops DIR to 12/14. It is independent of LFW, so the LFW
result is an external check rather than a threshold fitted to the evaluation set.

The `--fpir` run selects the smallest observed threshold whose FPIR on the same unknown probes is
at or below 1%. That is a useful exploration of the FPIR/DIR frontier, but the achieved FPIR is
optimistic because the threshold was chosen on those probes. The benchmark must label it
in-sample and must not present it as an independent estimate.

Alternative considered: split the unknown identities into calibration and evaluation halves, select
on one and report on the other. This is the cleaner design, but it needs either a second probe tree
or a new `--calibration-probes` flag. The fixed 0.40 row already provides an independent check;
the held-out calibration path is deferred to a later change.

### 7. LFW is a pipeline benchmark, not a model-card benchmark

The LFW images are already centred/aligned, and the engine runs YuNet and re-aligns them before
SFace. The row therefore measures detection + alignment + recognition, not SFace in isolation. It
must not be compared directly to the SFace model card's 99.6% LFW accuracy; the same caveat
already applies to the 6,000-pair LFW 1:1 row. The benchmark row is labelled with the protocol so
readers cannot mistake it for a model-only result.

### 8. Python tool and CI coverage

The split builder is a Python 3 standard-library script, consistent with `import_lfw.py`,
`build_pairs.py` and the other dataset tools. It uses atomic writes (`.tmp` then `os.replace`) and
writes nothing on failure. The existing `tools/test_importers.py` fixture suite gains a split test
class; CI gains a `python3 tools/test_importers.py` step so the tool is covered without models or
network access.

## Risks / Trade-offs

- **LFW is easier than candid** -> FPIR may be optimistic for deployment. Mitigation: keep the
  candid rows, label LFW as an external open-set check, and do not replace domain-shift evidence
  with it.
- **Pre-aligned LFW + re-detection** -> the result is a full-pipeline number. Mitigation: label the
  protocol in `BENCHMARKS.md` and avoid model-card comparisons.
- **Known probes may be near-duplicates** -> DIR may be optimistic. Mitigation: report counts and
  protocol; treat FPIR, not DIR, as the headline for this split.
- **1,000-identity gallery raises FPIR** relative to the 15-identity candid set. Mitigation: state
  the gallery size in the row and do not compare the two FPIR values directly.
- **In-sample `--fpir` selection** -> optimistic FPIR. Mitigation: primary row uses fixed 0.40;
  the `--fpir` row is labelled in-sample.
- **Split re-selection after seeing results** -> invalid benchmark. Mitigation: record the seed and
  counts before the run; do not change them for the recorded row. A failed 0.40 result is reported,
  not re-tuned on LFW.
- **Symlinks unsupported or broken** -> the split cannot be loaded. Mitigation: create relative
  symlinks and fail clearly if symlink creation fails; no silent copy fallback. The project targets
  Linux and Raspberry Pi.
- **Runtime** -> 2,500 images single-threaded. Mitigation: run once and record; do not add threads
  for a benchmark. Expect minutes on x86_64 and longer on a Pi.
- **LFW research-use licence** -> no redistribution. Mitigation: source images stay local; only the
  local manifest, benchmark rows and docs are tracked; `dataset.json` records the licence.
- **No model/preprocessing/gate movement**: this change does not alter models, preprocessing,
  alignment or the quality gate, so no measured-accuracy change is expected. The LFW 1:N rows are
  the evaluation that will detect any future movement, alongside the unchanged LFW 1:1 and candid
  rows.

## Migration Plan

No schema or runtime migration. Implementation order:

1. Add the split builder and fixture tests; run the fixture suite.
2. Add the CI fixture step and verify it from a fresh clone.
3. Document the protocol and commands.
4. Generate the split on the local LFW copy with the pre-registered seed and counts.
5. Run the three `identify` points, add the benchmark rows, then update the README and notes.

Rollback is deleting the new tool, tests, documentation rows and the local split directory; no
data or model state changes.

## Open Questions

- Should a later change add a held-out calibration probe tree so `--fpir` selection is evaluated on
  independent probes? This would remove the in-sample caveat.
- Should a later change build a multi-image LFW split to test centroid/top-k gallery aggregation?
  The current one-image-per-identity split deliberately avoids that variable.
