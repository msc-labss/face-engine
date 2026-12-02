# Proposal

## Why

The 1:N report uses the 1:1 matching threshold (0.363) as its operating point, and that threshold
is already wrong on the same domain. On `eval-candid/candid/pairs.txt` (7 genuine / 224 impostor),
the equal-error threshold is **0.380** and the highest impostor score is **0.3789**; two confusable
pairs sit above 0.363. Those same pairs produce the headline `FPIR 4/22 (18.2%)`. A threshold sweep
shows the current report is below the false-match ceiling:

| threshold | DIR | FPIR |
|---|---|---|
| 0.363 | 14/14 | 4/22 |
| 0.375 | 14/14 | 2/22 |
| 0.380 | 14/14 | 0/22 |
| 0.405 | 12/14 | 0/22 |

The report also cannot express the result correctly or explain it. `FPIR` is a leave-one-identity-out
confusion rate, not a rate over identities absent from the gallery; `DIR 14/14` uses only the 14
closed-set probes and drops 8 skipped probes; the JSON omits the per-probe DIR/FPIR decision, the
competing identity, and the blur/pose values behind quality rejections. The benchmark matrix omits
the candid-vs-candid 1:1 baseline that makes the 1:N number interpretable. The fix is a protocol and
reporting change, not just more data.

## What Changes

- Add `identify <probes-dir> --gallery <gallery-dir>` so gallery and probes can be disjoint. Known
  probes (identity present in the gallery) feed DIR; probes whose identity is absent feed FPIR.
  Without `--gallery`, keep the current self-gallery behaviour but label it explicitly as a
  leave-one-identity-out simulation.
- Extend the existing `--threshold <value>` with `--fpir <target>`. `--fpir` selects the smallest
  observed threshold whose measured FPIR is at or below the target and reports the achieved FPIR,
  DIR and counts. Record the threshold source (`explicit`, `env`, `default_1to1`, `target_fpir`).
- Add a threshold sweep to the identification report (table in human output, array in JSON) with
  DIR, FPIR, counts and Wilson intervals at each point, so the operating point is chosen from
  evidence rather than inherited from 1:1.
- Define denominators explicitly: DIR over all known probes, FPIR over unknown probes only, skipped
  probes counted and labelled. In self-gallery mode, report closed-set ranks separately from the
  simulated open-set result and never call the simulation standard FPIR.
- Extend per-probe JSON with `dir_accepted`, the open-set competitor identity and score, and the
  quality metrics `iod_px`, `blur` and `pose_offset`; include `identify --gate` exclusion details
  (path, reasons, metrics) like `eval --gate` already does.
- Keep existing JSON fields and the 0.363 1:1 default for compatibility; the new operating-point
  block and sweep are additive. **BREAKING** only for anyone who treated the old `fpir` field as a
  standard open-set FPIR: it is now labelled as the leave-one-out simulation when no `--gallery` is
  supplied.
- Record the candid-vs-candid 1:1 baseline and the selected 1:N operating point in `BENCHMARKS.md`
  with dataset provenance. The provisional 0.38–0.40 window is a measured candidate on 15
  identities, not a production claim; 0/22 has a 95% upper bound near 15%.
- Add tests for a truly unknown probe, a known misidentification, threshold selection at a target
  FPIR, sweep monotonicity, and the new JSON fields.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `face-evaluation`: identification protocol and denominators, threshold selection and sweep,
  per-probe reporting, and benchmark entry requirements.

## Impact

- `face-engine/src/identify.rs` (gallery/probe split, known/unknown classification, sweep),
  `src/main.rs` (CLI flags, human and JSON output), `src/metrics.rs` (sweep helpers), and
  `tests/pipeline.rs` plus unit tests.
- `face-engine/README.md` and `face-engine/BENCHMARKS.md`.
- No new dataset files are committed. `eval-data/` and `eval-candid/` remain local-only under the
  project's data rule; only manifests, pairs, and benchmark rows are tracked. Any split used for a
  published run is described by identity list and provenance, not by copying images.
- Existing JSON fields remain; new fields are additive. The old `fpir` meaning is preserved but
  labelled when it is the leave-one-out simulation.
- Default 1:1 threshold stays 0.363; 1:N runs choose an explicit operating point via `--threshold`
  or `--fpir`.
