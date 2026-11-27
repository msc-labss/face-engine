# face-quality Specification

## Purpose

Assesses face-crop quality and gates enrollment so low-resolution, blurry, or off-pose faces cannot
poison a gallery, while keeping the recognition path itself unchanged.

## Requirements

### Requirement: Quality metrics

For each detected face, the system SHALL compute the largest bounding-box side in pixels, the
inter-ocular distance in pixels, the detection score, a blur score (variance of the Laplacian over
the aligned crop), and a landmark-derived pose offset that increases with yaw. These values SHALL be
available to the scan, gallery, stream, and evaluation paths.

#### Scenario: Metrics computed

- **WHEN** a face is detected
- **THEN** all five quality values are available to the calling path

#### Scenario: No face

- **WHEN** no face is detected in an image
- **THEN** no quality record is emitted for that image

### Requirement: Gate decision with reasons

The system SHALL classify each detected face as accepted or rejected for enrollment using
configurable thresholds. Each rejection SHALL include one or more reasons: `too_small`,
`low_detection_score`, `blurry`, or `off_pose`.

#### Scenario: Accepted face

- **WHEN** every quality metric meets its threshold
- **THEN** the face is accepted with no rejection reasons

#### Scenario: Rejected small face

- **WHEN** the face size is below the minimum threshold
- **THEN** the face is rejected with reason `too_small`

#### Scenario: Multiple failures

- **WHEN** more than one quality metric fails its threshold
- **THEN** all failing reasons are reported

#### Scenario: Independent decisions

- **WHEN** multiple faces are assessed
- **THEN** each face receives its own gate decision based on its own metrics

#### Scenario: Threshold override

- **WHEN** a quality threshold is overridden
- **THEN** the gate uses the new value and the report records it

#### Scenario: Invalid threshold

- **WHEN** a threshold is outside its valid range
- **THEN** the command exits with a clear error

### Requirement: Enrollment gating

`gallery` and `stream` SHALL apply the gate during gallery enrollment, skip rejected faces, continue
with the remaining images, and report the number skipped and the reason counts. A rejected face
SHALL NOT be used as a gallery reference.

#### Scenario: Skip a bad enrollment

- **WHEN** an enrollment image is rejected by the gate
- **THEN** it is not added to the gallery and a skip with its reason is reported

#### Scenario: Continue after a rejection

- **WHEN** some enrollment images are rejected
- **THEN** the command still enrolls the accepted images and completes normally

#### Scenario: All enrollments rejected

- **WHEN** every enrollment image is rejected
- **THEN** the command reports zero enrolled faces and a clear message

### Requirement: Scan reporting

`scan` SHALL report the quality metrics and gate status for every image, alongside the existing
path, face count, best score, and largest face size columns. The existing columns SHALL keep their
names and meanings.

#### Scenario: Scan row

- **WHEN** an image is scanned
- **THEN** its row includes the quality metrics and gate status

#### Scenario: Header-compatible output

- **WHEN** a consumer reads the TSV by header name
- **THEN** the existing column names still resolve to the same values

#### Scenario: No-face row

- **WHEN** an image has no face
- **THEN** its quality fields are empty and its gate status is `no_face`

### Requirement: Identification probe behavior

Quality gating SHALL apply to gallery enrollment by default and SHALL NOT reject identification
probes by default. A low-quality probe SHALL still be ranked or matched, and its record SHALL
include the quality status. Probe gating SHALL be opt-in.

#### Scenario: Low-quality probe

- **WHEN** a probe fails the quality gate and probe gating is not enabled
- **THEN** it is still matched and the result includes its quality status

#### Scenario: Opt-in probe gating

- **WHEN** probe gating is enabled and the probe fails the gate
- **THEN** the result is marked rejected and no match is returned

#### Scenario: Same image as enrollment and probe

- **WHEN** an image is used both for enrollment and as a probe
- **THEN** the gate can reject it for enrollment while still allowing it to be probed by default

### Requirement: Gate transparency

Every gated report SHALL record the thresholds used and the counts of accepted and rejected faces.
A gate decision SHALL be explainable from the report without re-running the command.

#### Scenario: Report thresholds

- **WHEN** a gated report is produced
- **THEN** it includes the threshold values and the accepted and rejected counts

#### Scenario: Explain a rejection

- **WHEN** a face is rejected
- **THEN** the report names the failing metric or metrics and the observed values

### Requirement: Recognition unchanged for accepted faces

For a face that passes the gate, enrollment and matching SHALL produce the same embedding and cosine
score as the ungated path. The gate SHALL only include or exclude faces; it SHALL NOT alter their
preprocessing or embeddings.

#### Scenario: Same embedding

- **WHEN** a face passes the gate
- **THEN** its embedding matches the ungated embedding within floating-point tolerance

#### Scenario: Sample set still passes

- **WHEN** the gate defaults are applied to the six single-face images used by `samples/pairs.txt`
- **THEN** every one is accepted and the existing pipeline test still passes
