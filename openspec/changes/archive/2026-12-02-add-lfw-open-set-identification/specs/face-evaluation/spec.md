# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
