# Design

## Context

`identify` currently loads one tree, builds the gallery from it, and evaluates each probe against a
gallery that excludes the probe path (closed-set rank) or the probe identity (the FPIR simulation).
It uses one threshold, supplied by `--threshold`, `FACE_ENGINE_THRESHOLD`, or the 0.363 default.
`metrics.rs` already provides Wilson intervals and the threshold-selection pattern used by
`tar_at_far`. The JSON schema is versioned and `face-evaluation` requires field compatibility.

No model, preprocessing, alignment, or quality-gate change is part of this design. The only
accuracy-moving risk is a reporting bug, so the guard is: `eval` on the fixed pairs and
`identify` in self-gallery mode at 0.363 must reproduce the recorded scores and counts exactly
within floating-point tolerance.

See `proposal.md` for the measured motivation and `specs/face-evaluation/spec.md` for the contract.

## Goals / Non-Goals

**Goals:**

- Standard open-set semantics when a disjoint gallery is supplied: known probes for DIR, unknown
  probes for FPIR, explicit denominators.
- A reproducible operating point chosen from a reported sweep, not inherited from 1:1.
- Per-probe and per-exclusion evidence that makes every decision auditable.
- Backward-compatible self-gallery mode and JSON fields.

**Non-Goals:**

- New models, preprocessing, alignment, or quality-gate thresholds.
- Committing evaluation images or building a general dataset-split tool.
- Changing the 0.363 1:1 default or the `eval` verification semantics.
- Multi-threaded inference or gallery indexing.

## Decisions

### 1. CLI: two trees, explicit mode

`identify <probes> [--gallery <dir>]` loads two independent trees. With `--gallery`, no probe path
or identity is excluded from ranking; without it, the existing self-gallery exclusion is preserved.
`--fpir` requires `--gallery` and at least one unknown probe; `--threshold` and `--fpir` are
mutually exclusive. This is preferred over a split manifest because the identity partition already
exists in the directory layout and no new metadata format is needed.

If the same canonical image path appears in both trees, the run prints a warning (possible leakage)
but continues; a hard error would block legitimate spot checks.

### 2. Effective gallery and identity partition

The gallery is loaded and, when `--gate` is set, filtered by the quality gate before the partition.
A probe is known when its identity survives in the effective gallery, otherwise unknown. This means
gallery gating can turn a formerly known identity into an unknown probe; the report states both the
pre-gate and effective gallery identity counts so the shift is visible. `--gate-probes` filters the
probe set before the partition and the report counts rejected probes.

### 3. Metric semantics

In disjoint mode: DIR = accepted correctly ranked known probes / all known probes; FPIR = accepted
unknown probes / all unknown probes. A known probe that matches the wrong identity reduces DIR and
is never counted in FPIR. A zero denominator yields `null`/undefined with an explanation, not zero.
Ranks are reported over known probes only. In self-gallery mode, closed-set ranks and the
leave-one-identity-out FPIR simulation are reported separately and labelled `simulation`; DIR uses
the rankable closed probes (skipped probes are labelled), and the existing `fpir` field keeps its
value and gains `fpir_simulated: true`.

### 4. Operating point selection

Sources are recorded as `explicit`, `env`, `default_1to1`, or `target_fpir`. With `--fpir`, the
selection uses the sorted unknown-probe top scores: the smallest threshold whose count at or above
it is at most `floor(target * n_unknown)`, with the same tie and epsilon handling as
`metrics::tar_at_far`. The selected point reports achieved FPIR, DIR, both counts, Wilson intervals,
and `underpowered` when `n_unknown * target < 5`. If no threshold in `[-1, 1]` can meet the target
(e.g. a score of 1.0 at target 0), the command errors with the best achievable FPIR. When `--gate`
is combined with `--fpir`, the gated partition selects the threshold; if the ungated gallery has
no unknown probes, its report reuses the gated threshold and leaves FPIR undefined rather than
aborting the run. Changing the global default to 0.38 was rejected: the evidence is 15 identities
and it would silently change every 1:1 user.

### 5. Sweep grid

The report includes a fixed sweep from 0.30 to 0.50 in 0.01 steps, plus the selected operating point
if it falls outside the grid. Each row carries DIR/FPIR counts and rates with Wilson intervals, and
undefined values where a denominator is zero. A fixed grid keeps the output bounded and stable;
`--fpir` performs exact selection from the observed scores, so the grid does not limit precision.
The sweep is computed by counting scores at or above each threshold, which guarantees monotonic
counts without special cases.

### 6. Report schema stays additive

`schema_version` remains 1. Existing `dir`, `fpir`, `rank1`, `rank5`, `probe_records`, and
`per_identity` fields keep their current meaning. New fields are added under each identification
result: `protocol` (`self_gallery` or `disjoint_gallery`), `known_probes`, `unknown_probes`,
`fpir_simulated`, `operating_point`, and `sweep`. Probe records gain `known`, `dir_accepted`,
`open_false`, `open_identity`, `open_score`, `iod_px`, `blur`, and `pose_offset`. The gate block
gains an `excluded` array (path, reasons, metrics) mirroring `eval --gate`. Human output gains the
protocol/counts, operating-point source, a sweep table, and a failure list containing every false
identification and every known probe that missed DIR.

A version bump was rejected because the spec requires earlier fields to remain with the same
meaning, and consumers of the verification path share the schema.

### 7. Benchmark entries

`BENCHMARKS.md` gains the candid-vs-candid 1:1 row already measurable from
`eval-candid/candid/pairs.txt`, labels the existing candid 1:N rows as leave-one-out simulations,
and records one disjoint run. The disjoint split is local-only: gallery portraits for an explicitly
listed set of identities, probes from the candid tree, with the remaining candid identities acting
as unknowns. The identity list is chosen and recorded before the run and not by peeking at scores;
images stay local. The row carries the split, known/unknown counts, threshold source, denominators,
and the underpowered flag.

## Risks / Trade-offs

- **A small unknown set gives wide intervals** → report counts, Wilson intervals, and the
  underpowered flag; never present 0/N as proof of zero FPIR.
- **Gallery gating changes the known/unknown partition** → report pre-gate and effective identity
  counts and the resulting known/unknown probe counts.
- **Splitting identities shrinks the gallery and lowers DIR** → record the split and both
  denominators; compare only runs with the same split.
- **Per-probe JSON grows with large probe sets** → required for audit; human output prints only
  failures, and large runs can still be summarized by `per_identity`.
- **Path overlap leaks a probe into the gallery** → warn with the overlapping path; do not silently
  exclude or error.
- **A fixed sweep grid misses the exact empirical threshold** → `--fpir` selects exactly from
  observed scores and the chosen point is always included in the sweep.

## Migration Plan

- Additive JSON and human output; existing fields and the 0.363 default keep their meaning.
- `--fpir` without a disjoint gallery is a clear error; no silent fallback to the simulation.
- Update `README.md` command docs and `BENCHMARKS.md` notes/rows in the same change.
- Rollback is a code revert; no data or model files are touched.

## Open Questions

- The exact held-out identity list for the first disjoint benchmark can be chosen during apply and
  recorded in `BENCHMARKS.md`; it does not change the schema, semantics, or task breakdown.
