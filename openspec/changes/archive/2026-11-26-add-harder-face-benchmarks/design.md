# Design

## Context

See `proposal.md` for motivation and the `face-evaluation` delta for requirements.

Current state that shapes the approach:

- The measurement layer is implemented: `eval` reports TAR@FAR, AUC/EER, quality bins and
  provenance; `identify` reports rank-1/5, DIR/FPIR, per-identity rows and quality bins; both emit
  JSON.
- The evidence is still the local portrait set: 20 identities, 58 files and 57 usable images,
  55 genuine / 1,541 impostor pairs, AUC 1.000, rank-1 57/57, DIR 56/57, FPIR 0/58. The 1:N upper
  bound on FPIR is about 6.3%.
- `eval` resolves relative image paths against the pairs file's directory; `identify` treats each
  top-level directory as an identity. Neither reports dataset metadata.
- Tools today: `fetch_eval.py` (Wikimedia portraits), `build_pairs.py` (header-based scan TSV,
  80 px floor), `scan` (quality TSV) and the core commands. There is no LFW/candid import path.
- No new Rust dependencies are needed: `serde_json` is already present for JSON output.
- The current Wilson intervals are nominal because pairs share images; cluster bootstrap is
  explicitly out of scope and is a follow-up change.

## Goals / Non-Goals

**Goals:**

- Make every evaluation report say which dataset it measured, with source, licence and version.
- Make LFW and other 1:1 pair lists importable without engine changes.
- Build a local candid portrait set for the same identities and use it for cross-set 1:1 and
  same-set 1:N evaluation.
- Record a benchmark matrix that compares the local portrait set, LFW and the candid sets with the
  same metric names and operating points.
- Keep current `eval`/`identify` output and scripts backward compatible.

**Non-Goals:**

- Cluster-bootstrap confidence intervals; the dataset metadata is the input for that future change,
  but the resampling design is not in this one.
- A strict portrait-enrollment / candid-probe 1:N protocol; the candid 1:N run is same-set
  leave-one-out. The cross-set mode is 1:1 only.
- Downloading or redistributing LFW, CFP-FP, AgeDB or candid images into the repository.
- Model swaps, streaming/tracking, gallery persistence, attributes/liveness, Pi measurement.
- A detection-recall benchmark; the current pipeline still selects the largest face.

## Decisions

### 1. Dataset root and metadata schema

**Decision:** every dataset root MAY contain a `dataset.json`. For `eval`, the root is the pairs
file's directory; for `identify`, the target directory. The file has four required string fields
(`name`, `version`, `source`, `licence`) and optional `notes`, `pairs`, `identities` and `created`.

Example:

```json
{
  "name": "local-portraits",
  "version": "2026-11-26",
  "source": "Wikimedia Commons",
  "licence": "per-image; see manifest.jsonl",
  "notes": "20 public figures; 57 usable images; official portraits",
  "identities": 20,
  "pairs": 1596
}
```

Why a root-level file: one file works for both `eval` (pairs file's parent) and `identify` (the
directory itself), and it does not require a new CLI flag. A `<pairs>.meta.json` sidecar was
rejected because `identify` has no pairs file.

**Decision:** missing metadata is not an error. The report uses a `DatasetMeta::unlabeled(root)`
value with `labelled: false`, name `unlabeled local pairs`, empty source/licence and a note naming
the root. Malformed JSON or a missing required field is an error with the file path and field; the
command exits before doing the expensive evaluation. This follows the spec's failure behavior.

**Decision:** keep JSON `schema_version: 1` and add a top-level `dataset` object. Adding a field is
backward compatible, and the existing "Field compatibility" requirement says old fields keep their
meaning. A version bump would break consumers for an additive change.

**Decision:** add metadata files to `samples/` (public-domain U.S. government works) and
`eval-data/` (20 portraits, per-image licences) so the existing commands demonstrate provenance.
The sample metadata is shipped; the eval-data metadata is local-only like the images.

### 2. Reporting

- Human output adds a dataset block near the model provenance:
  ```
  dataset          : local-portraits 2026-11-26
  source           : Wikimedia Commons
  licence          : per-image; see manifest.jsonl
  notes            : 20 public figures; 57 usable images; official portraits
  ```
- JSON adds:
  ```json
  "dataset": {
    "labelled": true,
    "name": "local-portraits",
    "version": "2026-11-26",
    "source": "Wikimedia Commons",
    "licence": "per-image; see manifest.jsonl",
    "notes": "...",
    "root": "eval-data"
  }
  ```
- `eval` and `identify` load the metadata before the model work, so a malformed file fails fast.
- `scan` is not required to read `dataset.json`; it remains a quality/TSV tool. The importers and
  docs use the same root convention.

### 3. Standard benchmark import

**LFW.** `tools/import_lfw.py <lfw-root>` reads the official `pairs.txt`, parses the 10-fold
matched/mismatched sections, maps `name idx` to `<name>/<name>_<idx:04d>.jpg`, and writes:

- `<lfw-root>/pairs-face-engine.txt` — a `same|diff` file relative to the LFW root;
- `<lfw-root>/dataset.json` — name `LFW`, version `official-10-fold`, source URL, licence and
  notes.

The official `pairs.txt` is never overwritten. The importer validates the fold count and pair count
and checks that referenced images exist before writing; missing input produces a clear error and no
partial output. It writes through temporary files, then renames. A `--limit` is intentionally not
added: the matrix should use the standard 6,000-pair protocol.

**Generic pair lists.** `tools/import_pairs.py <dataset-root> --pairs <normalized-pairs>
--name ... --version ... --source ... --licence ...` validates a normalized `same|diff` file,
checks paths, and writes `dataset.json`. The generic importer accepts normalized lists derived from
CFP-FP and AgeDB; dataset-specific adapters can be added when the official formats are available.
The importer handles the common validation and metadata contract, so new protocols do not require
engine changes.

**Why not a Rust loader per dataset:** the engine already accepts the standard pairs format; the
dataset-specific work is parsing paths and recording provenance. Keeping it in `tools/` avoids
adding dataset-specific code and dependencies to the engine.

### 4. Candid set and cross-set pairs

**Fetcher.** `tools/fetch_candid.py` mirrors the licence/UA logic of `fetch_eval.py` but queries
event/speech/rally/town-hall/campaign photos for the same 20 people. It requires the given name and
surname, downloads up to four candidates per person, skips group/family/montage/with/handshake
images, and writes `eval-candid/candid/<identity>/<n>.jpg` plus
`eval-candid/candid/manifest.jsonl` with title, URL and licence.

**Root layout.** The candid and cross-set roots live under `eval-candid/`, not inside
`eval-data/`. `identify eval-data` recursively treats every top-level directory as an identity;
nesting `candid/` there would add its images as a fake identity and corrupt the portrait 1:N
benchmark. `eval-candid/candid/` is the candid dataset root and `eval-candid/cross/` is the
cross-set root.

**Audit.** The user runs `face-engine scan eval-candid/candid`, inspects the images, and records
rejected paths in `eval-candid/candid/excluded.txt`. The audit is manual because the failures are
semantic (wrong person, spouse, group, heavy occlusion), not just detector scores. Rejected images
are excluded from pair building and listed in the dataset notes/coverage report.

**Pair building.** `tools/build_pairs.py` gains `--min-px` (default 80, preserving current behavior)
and `--exclude` (a path list). The candid same-set pairs use `--min-px 60` and the exclusion list.
`tools/build_cross_pairs.py` consumes scan TSVs for the portrait and candid sets and writes
`eval-candid/cross/pairs.txt` plus `eval-candid/cross/dataset.json`:

- genuine: every portrait image × every candid image of the same identity;
- impostor: every portrait image of identity A × every candid image of identity B, A != B;
- paths relative to `eval-candid/cross/` (`../../eval-data/<identity>/...` and
  `../candid/<identity>/...`);
- a cap is optional; the current 20-identity set is small enough to use all pairs.

The cross set is 1:1 only. `identify eval-candid/candid` is a same-set leave-one-out 1:N run; a
strict portrait-enrollment / candid-probe protocol is a follow-up. The benchmark report labels the
two protocols separately so they are not confused.

**Why not merge portrait and candid directories for 1:N:** merging would put candid images in the
gallery and hide the domain-shift question. A same-set candid 1:N run still shows how recognition
behaves on candid images; the cross-set 1:1 run shows the enrollment-to-probe shift. The strict
split needs a new `--probes` input and its own open-set definition, which is out of scope.

### 5. Benchmark matrix

`face-engine/BENCHMARKS.md` is the durable report. It contains a table with one row per dataset and
protocol:

| Column | Meaning |
|---|---|
| Dataset / protocol | e.g. `local-portraits` 1:1, `LFW` 1:1, `portrait-vs-candid` 1:1, `candid` 1:N |
| n | pairs, probes or identities |
| TAR@FAR 0.01 / 0.001 | from `eval` |
| AUC / EER | from `eval` |
| rank-1 / rank-5 / DIR / FPIR | from `identify` where applicable |
| Date | run date |
| Provenance | `dataset.json` name/version and the command used |

The table records the **ungated** default result and a gated result when `--gate` changes it. The
commands and dataset roots are listed below the table. If CFP-FP or AgeDB is unavailable, the row
is marked "not run" with the reason; the generic importer is still documented and tested.

### 6. Testing

- Rust integration tests:
  - `eval samples/pairs.txt --json` includes `dataset.name == "samples"` and `labelled: true`
    after `samples/dataset.json` is added.
  - A temporary pairs file with no `dataset.json` reports `labelled: false`.
  - A malformed `dataset.json` exits non-zero with a clear error.
  - `identify` on a temporary two-identity directory with `dataset.json` reports the metadata;
    the existing JSON-schema test is extended.
- Python fixture tests:
  - LFW importer with a synthetic 4-pair LFW layout (two identities, four images) writes four
    `same|diff` lines, the expected paths and `dataset.json`; a missing image fails without output.
  - `build_pairs.py --min-px` default still yields 55/1,541 on the current eval set; a lower floor
    changes only the intended filter.
  - `build_cross_pairs.py` on two identities produces the expected genuine/impostor counts and
    relative paths.
- Manual/network checks:
  - Fetch candid images, audit them, run `scan`, build pairs.
  - Run LFW; record TAR@FAR/AUC/EER. The full 6,000-pair run is expected to take roughly 15–25
    minutes on the current serial engine; that is documented rather than optimized here.
  - Run CFP-FP/AgeDB only if the local datasets are available; the matrix marks unavailable rows.

## Risks / Trade-offs

- **Dataset licences** — LFW, CFP-FP and AgeDB have research-use terms; candid images have
  per-image Wikimedia licences. The importers must not commit images. Mitigation: local-only
  roots, `dataset.json`, manifest, and docs; no image copies.
- **Download availability** — CFP-FP/AgeDB are often distributed through Google Drive and may be
  unavailable. Mitigation: LFW and candid are the required runs; the generic importer and matrix
  mark CFP/AgeDB as conditional.
- **LFW runtime** — 6,000 pairs over ~13k images is ~15–25 minutes serial. Mitigation: document
  the runtime; the eval cache already avoids re-embedding images. A throughput change is separate.
- **Candid audit bias** — the exactly-one-face filter and manual audit select solo, clean images,
  so the candid set is not a crowd/occlusion benchmark. Mitigation: state the limitation; keep
  rejected paths; do not claim detection recall.
- **Candid coverage** — some identities may have no usable event photo. Mitigation: report
  per-identity coverage; the cross-set pairs use the identities present in both sets.
- **Importer path bugs** — LFW indices are 1-based and names can contain underscores. Mitigation:
  parse the official format exactly, use format strings, and test with a synthetic fixture.
- **Malformed metadata** — a broken `dataset.json` now fails a run. Mitigation: required-field
  validation with the file path; tests for the error path; existing datasets get valid metadata.
- **JSON schema drift** — adding `dataset` is additive. Mitigation: keep `schema_version: 1` and
  test that existing fields remain.
- **Benchmark numbers may be worse** — that is the point. The report must show the lower numbers,
  not hide them; the docs should keep the local portrait result as a baseline, not a claim.

## Migration Plan

1. Add `src/dataset.rs` and the metadata block to `eval`/`identify`; add `samples/dataset.json`
   and `eval-data/dataset.json`; verify existing commands still work and reports show provenance.
2. Add `import_lfw.py` and `import_pairs.py`; test the LFW fixture; run LFW and record.
3. Add `fetch_candid.py`, `--min-px`/`--exclude` to `build_pairs.py`, and
   `build_cross_pairs.py`; fetch, audit and build the candid and cross sets; run both and record.
4. Add `BENCHMARKS.md` and update README/eval-data/notes.
5. Run the full test suite; validate the spec.
6. Rollback: remove the metadata files and scripts; no engine state, models or templates change.

## Open Questions

- Are CFP-FP and AgeDB obtainable in this environment? If not, the generic importer and the
  documented adapter path remain, and the matrix marks those rows "not run"; the change does not
  block on them.
- How many of the 20 identities will have usable candid images? The audit determines coverage;
  the report records it rather than dropping identities silently.
- Should a strict portrait-enrollment / candid-probe 1:N protocol be the next change? It needs a
  `--probes` input and an open-set definition; the current change deliberately stops at 1:1
  cross-set and same-set candid 1:N.
- Cluster bootstrap remains a follow-up; the dataset metadata now supplies the identity labels it
  will need.
