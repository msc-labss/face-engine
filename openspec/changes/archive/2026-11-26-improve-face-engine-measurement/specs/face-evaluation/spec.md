# Spec Delta

## Purpose

Measures 1:1 verification and 1:N identification accuracy with explicit operating points,
quality-stratified reporting, and reproducible provenance, so threshold and model decisions are
evidence-based.

## ADDED Requirements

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
