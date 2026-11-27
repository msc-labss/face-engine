# Spec Delta

## ADDED Requirements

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

The project SHALL record a benchmark matrix for the local portrait set, LFW, the candid cross-set,
and any available CFP-FP or AgeDB run. Each entry SHALL include TAR@FAR, AUC and EER, 1:N metrics
where applicable, the dataset provenance, and the run date.

#### Scenario: Record a run

- **WHEN** a benchmark run completes
- **THEN** its dataset, metrics, provenance and date are recorded in `BENCHMARKS.md`

#### Scenario: Comparable entries

- **WHEN** multiple datasets are reported
- **THEN** they use the same metric names, operating points and confidence-interval notation
