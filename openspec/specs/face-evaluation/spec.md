# face-evaluation Specification

## Purpose

Measures 1:1 verification and 1:N identification accuracy with explicit operating points,
quality-stratified reporting, and reproducible provenance, so threshold and model decisions are
evidence-based.

## Requirements

### Requirement: Verification operating points

`eval` SHALL report true accept rate (TAR) at each requested false accept rate (FAR) operating
point, in addition to AUC and the equal-error threshold. Each estimate SHALL include the number of
genuine and impostor pairs contributing to it and a 95% confidence interval. The default operating
points SHALL be FAR = 0.01 and FAR = 0.001.

#### Scenario: Default operating points

- **WHEN** a labeled pairs file is evaluated without an explicit FAR list
- **THEN** TAR is reported at FAR 0.01 and FAR 0.001, each with pair counts and a 95% confidence interval

#### Scenario: Custom operating points

- **WHEN** one or more FAR values are requested on the command line
- **THEN** only those operating points are reported

#### Scenario: Underpowered estimate

- **WHEN** the number of expected false accepts (impostor pairs x FAR) is less than five
- **THEN** the report marks that operating point as underpowered and still reports its estimate, counts, and confidence interval

### Requirement: Identification evaluation

`identify <dir>` SHALL evaluate 1:N identification over a directory of `<identity>/<image>`
entries. It SHALL report closed-set rank-1 and rank-5, open-set detection-and-identification rate
(DIR), and false positive identification rate (FPIR). Closed-set ranks SHALL use a leave-one-out
protocol; open-set FPIR SHALL use held-out identities.

#### Scenario: Closed-set rank

- **WHEN** every identity has at least two images
- **THEN** rank-1 and rank-5 are reported for probes against a gallery containing the other images of each identity and all images of the other identities

#### Scenario: Open-set false positives

- **WHEN** an identity is held out of the gallery
- **THEN** accepted matches for that identity's probes count as false identifications in FPIR

#### Scenario: Multi-image identity scoring

- **WHEN** an identity has more than one gallery image
- **THEN** its identity score is the maximum cosine similarity over its gallery images

#### Scenario: Insufficient identities

- **WHEN** fewer than two identities are present in the directory
- **THEN** the command exits with a clear error and reports no metrics

#### Scenario: Identity with one image

- **WHEN** an identity has only one image
- **THEN** it cannot contribute a closed-set probe and the report states how many probes were skipped

### Requirement: Quality-stratified metrics

`eval` and `identify` SHALL report metrics stratified by face-size and detection-score bins. Every
bin SHALL include its sample count; an empty bin SHALL be marked empty rather than reported as zero
accuracy.

#### Scenario: Size bins

- **WHEN** an evaluation runs
- **THEN** metrics are reported per face-size bin with sample counts

#### Scenario: Detection-score bins

- **WHEN** an evaluation runs
- **THEN** metrics are reported per detection-score bin with sample counts

#### Scenario: Empty bin

- **WHEN** a bin has no samples
- **THEN** it is marked empty and is not shown as zero accuracy

### Requirement: Gate comparison

`eval` SHALL accept `--gate` to exclude any pair whose images fail the quality gate; `identify` SHALL
accept `--gate` to gate gallery enrollment. Both SHALL report ungated and gated results, the number
of excluded pairs or gallery images, and the gate thresholds used.

#### Scenario: Gated verification

- **WHEN** `eval --gate` is supplied
- **THEN** pairs with a rejected image are excluded and the report includes ungated and gated metrics plus the excluded count

#### Scenario: Gated identification

- **WHEN** `identify --gate` is supplied
- **THEN** rejected gallery images are excluded and the report includes ungated and gated metrics plus the excluded count

#### Scenario: All enrollments excluded

- **WHEN** the gate excludes every gallery image in `identify`
- **THEN** the command exits with a clear error instead of reporting empty metrics

### Requirement: Machine-readable output

`eval` and `identify` SHALL support `--json`, emitting a stable JSON document with all reported
metrics, counts, thresholds, gate status, and provenance. Human-readable output SHALL remain the
default.

#### Scenario: JSON output

- **WHEN** `--json` is supplied
- **THEN** stdout is valid JSON containing the metrics, counts, thresholds, gate status, and provenance

#### Scenario: Default output

- **WHEN** `--json` is not supplied
- **THEN** the human-readable report is produced

#### Scenario: Field compatibility

- **WHEN** a consumer reads a field from an earlier schema version
- **THEN** that field remains present with the same meaning

### Requirement: Provenance and reproducibility

Every evaluation report SHALL record the detector and recognizer checksums, the matching threshold,
the gate thresholds, and the evaluation protocol. Re-running the same inputs and configuration SHALL
produce metrics identical within floating-point tolerance.

#### Scenario: Provenance

- **WHEN** a report is produced
- **THEN** it includes the detector and recognizer checksums, matching threshold, gate thresholds, and protocol name

#### Scenario: Repeatability

- **WHEN** the same evaluation is run twice with the same inputs and configuration
- **THEN** the metrics match within floating-point tolerance

#### Scenario: Non-standard model

- **WHEN** a loaded model's checksum differs from the pinned value
- **THEN** the report records the actual checksum and marks the run as non-standard

### Requirement: Existing verification output remains

The existing `eval` output SHALL remain available: per-pair scores, genuine and impostor summaries,
AUC, equal-error threshold, missed pairs, and elapsed time. New metrics SHALL be additive.

#### Scenario: Legacy fields

- **WHEN** `eval` completes
- **THEN** AUC, the equal-error threshold, and the genuine and impostor summaries are still present

#### Scenario: Pair listing

- **WHEN** `eval` runs in human-readable mode
- **THEN** per-pair scores are still printed

### Requirement: Dataset provenance

`eval` and `identify` SHALL read an optional `dataset.json` at the evaluated dataset root and
include the dataset's name, version, source, licence and notes in human and JSON output. When the
file is absent, the report SHALL label the dataset as an unlabeled local pair set. A malformed file
SHALL produce a clear error rather than a silent fallback.

#### Scenario: Dataset metadata present

- **WHEN** a dataset root contains a valid `dataset.json`
- **THEN** the human and JSON reports include its name, version, source, licence and notes

#### Scenario: Missing metadata

- **WHEN** no `dataset.json` exists at the dataset root
- **THEN** the report labels the dataset as unlabeled local pairs and does not invent source or licence information

#### Scenario: Malformed metadata

- **WHEN** `dataset.json` is malformed or lacks a required field
- **THEN** the command exits with a clear error and produces no report

#### Scenario: Identification dataset

- **WHEN** `identify` evaluates a directory that contains `dataset.json`
- **THEN** the same dataset metadata appears in its human and JSON reports

### Requirement: Standard benchmark import

The evaluation suite SHALL provide a documented LFW importer and a generic normalized-pair
importer that can represent CFP-FP and AgeDB. Each import SHALL write a `same|diff` pairs file and
a `dataset.json` with source and licence. Source images SHALL remain local-only and SHALL NOT be
copied into the repository.

#### Scenario: LFW import

- **WHEN** an LFW directory and its official pair list are present
- **THEN** the importer writes a standard pairs file and dataset metadata, and `eval` can run on them

#### Scenario: Generic pair list

- **WHEN** a normalized CFP-FP or AgeDB pair list is imported
- **THEN** the same pairs-file and metadata contract is produced

#### Scenario: Missing source

- **WHEN** the source pair list or required images are absent
- **THEN** the importer exits with a clear error and writes no partial output

#### Scenario: No image copies

- **WHEN** an import completes
- **THEN** source images remain in their local source tree and only pair and metadata files are written

### Requirement: LFW open-set 1:N split

The evaluation suite SHALL provide a deterministic split builder for a local LFW tree that writes
disjoint gallery, known-probe and unknown-probe sets. The builder SHALL accept a seed and requested
counts, select identities and images deterministically, verify that no image is shared between
gallery and probes and that unknown identities are absent from the gallery, and write a split
manifest plus dataset metadata. It SHALL NOT copy source images or write partial output on failure.

#### Scenario: Deterministic split

- **WHEN** the builder runs twice with the same source, seed and counts
- **THEN** the selected identities, selected images and split manifest are identical

#### Scenario: Disjoint sets

- **WHEN** a split is produced
- **THEN** no image appears in both the gallery and the probe tree and every unknown identity is absent from the gallery

#### Scenario: Requested counts

- **WHEN** the source can supply the requested counts
- **THEN** the split contains exactly the requested number of gallery identities, known probes and unknown probes

#### Scenario: Insufficient source

- **WHEN** the source cannot supply the requested counts
- **THEN** the builder exits with a clear error and writes no partial output

#### Scenario: Existing destination

- **WHEN** the destination directory already contains files
- **THEN** the builder refuses to overwrite it and names the destination in the error

#### Scenario: Local-only output

- **WHEN** a split is written
- **THEN** its entries reference the local source without copying image bytes and the metadata records the LFW source and research-use licence

#### Scenario: Dataset metadata

- **WHEN** the split is evaluated with `identify --gallery`
- **THEN** the probe and gallery roots contain valid `dataset.json` files and the report names the split

### Requirement: Candid evaluation set

The evaluation suite SHALL provide a repeatable local candid-set builder for the existing
identities. It SHALL record source URLs and licences, require a manual audit before evaluation, and
produce portrait-vs-candid 1:1 pairs. The candid set SHALL remain local-only and SHALL use the same
identity labels as the portrait set.

#### Scenario: Build and audit

- **WHEN** the candid builder runs
- **THEN** it records source URLs and licences and writes a manifest for manual audit before pairs are built

#### Scenario: Cross-set pairs

- **WHEN** audited portrait and candid images are available
- **THEN** the tooling produces genuine and impostor portrait-vs-candid pairs for `eval`

#### Scenario: Identity alignment

- **WHEN** the candid set is built
- **THEN** each identity uses the same label as the portrait set so results can be compared

#### Scenario: Rejected image

- **WHEN** an image fails the manual audit
- **THEN** it is excluded from the pair set and recorded as excluded

#### Scenario: Local only

- **WHEN** the set is built
- **THEN** images are not added to the distributed tree and the dataset metadata records the licence

### Requirement: Benchmark report

The project SHALL record a benchmark matrix for the local portrait set, LFW 1:1, the LFW open-set
1:N split, the candid cross-set and any available CFP-FP or AgeDB run. Each entry SHALL include
TAR@FAR, AUC and EER where applicable, 1:N metrics with denominators and 95% confidence intervals,
provenance and run date. A 1:N row SHALL state its gallery, known and unknown probe counts,
threshold source and whether the threshold was selected in-sample.

#### Scenario: Record a run

- **WHEN** a benchmark run completes
- **THEN** its dataset, metrics, provenance and date are recorded in `BENCHMARKS.md`

#### Scenario: Comparable entries

- **WHEN** multiple datasets are reported
- **THEN** they use the same metric names, operating points and confidence-interval notation

#### Scenario: LFW open-set row

- **WHEN** an LFW open-set 1:N run completes
- **THEN** its row states the gallery, known-probe and unknown-probe counts, DIR and FPIR with their denominators and 95% confidence intervals, the threshold and its source, the split protocol and seed, and the run date

#### Scenario: In-sample threshold selection

- **WHEN** a target-FPIR threshold is selected on the same probes that are evaluated
- **THEN** the benchmark labels that row as in-sample and does not present its FPIR as an independent estimate

#### Scenario: Underpowered open-set row

- **WHEN** fewer than five false accepts are expected at the target FPIR
- **THEN** the row is marked underpowered and is not presented as a production claim
