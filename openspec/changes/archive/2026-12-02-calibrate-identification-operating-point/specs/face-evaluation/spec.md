# Spec Delta

## MODIFIED Requirements

### Requirement: Identification evaluation

`identify <probes> [--gallery <gallery>]` SHALL evaluate 1:N identification over
`<identity>/<image>` trees. With `--gallery`, probes are ranked against the separate gallery;
without it, the probe tree is its own gallery. The report SHALL state the protocol, the gallery and
probe counts, and every denominator it uses.

#### Scenario: Closed-set rank

- **WHEN** every identity has at least two images in the probe tree
- **THEN** rank-1 and rank-5 are reported for probes against a gallery containing the other images of each identity and all images of the other identities

#### Scenario: Disjoint gallery rank

- **WHEN** `--gallery` supplies a separate gallery tree
- **THEN** each probe is ranked against that gallery and its rank is reported without excluding any gallery image by path

#### Scenario: Open-set false positives

- **WHEN** a probe's identity is absent from the gallery
- **THEN** an accepted match for that probe counts as a false identification in FPIR

#### Scenario: Multi-image identity scoring

- **WHEN** an identity has more than one gallery image
- **THEN** its identity score is the maximum cosine similarity over its gallery images

#### Scenario: Insufficient identities

- **WHEN** fewer than two identities are present in the gallery
- **THEN** the command exits with a clear error and reports no metrics

#### Scenario: Identity with one image

- **WHEN** an identity has only one image in the self-gallery mode
- **THEN** it cannot contribute a closed-set probe, the report states how many probes were skipped, and the same probe is still evaluated against a disjoint gallery when one is supplied

## ADDED Requirements

### Requirement: Known and unknown probe sets

With `--gallery`, the system SHALL classify every probe as known when its identity appears in the
gallery and unknown otherwise. Only unknown probes SHALL contribute to FPIR. Known probes SHALL
contribute to DIR, including identities with a single gallery image.

#### Scenario: Known and unknown partition

- **WHEN** the probe tree contains identities both present in and absent from the gallery
- **THEN** the report counts known and unknown probes separately and uses each set only for its own metric

#### Scenario: Empty unknown set

- **WHEN** every probe identity appears in the gallery
- **THEN** FPIR is reported as undefined with an explanation, not as zero

#### Scenario: Known probe misidentification

- **WHEN** a known probe's top match is another identity above the threshold
- **THEN** it reduces DIR and is not counted in FPIR

### Requirement: Identification denominators

The report SHALL compute DIR over all rankable known probes and FPIR over all unknown probes. In
disjoint mode every known probe is rankable; in self-gallery mode rankable means the identity has a
gallery mate. Probes that cannot contribute to a metric SHALL be counted and labelled, never
silently dropped. In self-gallery mode the leave-one-identity-out result SHALL be labelled as a
simulation and SHALL NOT be presented as standard open-set FPIR.

#### Scenario: DIR denominator

- **WHEN** an identification run completes
- **THEN** DIR equals correct accepted rankable known probes divided by all rankable known probes

#### Scenario: Unrankable known probe

- **WHEN** a self-gallery probe's identity has no other image
- **THEN** it is counted as skipped and excluded from the DIR denominator while remaining in the probe total

#### Scenario: FPIR denominator

- **WHEN** unknown probes are present
- **THEN** FPIR equals falsely accepted unknown probes divided by all unknown probes

#### Scenario: Self-gallery simulation

- **WHEN** `identify` runs without `--gallery`
- **THEN** the report labels the leave-one-identity-out result as a simulation and keeps closed-set rank counts separate

### Requirement: Identification operating point

`identify` SHALL accept the existing `--threshold <value>` or the new `--fpir <target>`, but not
both. With `--fpir` it SHALL select the smallest observed threshold whose measured FPIR is at or
below the target and report the achieved FPIR, the resulting DIR, both sample counts, and a 95%
confidence interval. Without either flag it SHALL use the configured 1:1 threshold
(`FACE_ENGINE_THRESHOLD`, otherwise 0.363) and record the source as `env` or `default_1to1`.

#### Scenario: Explicit threshold

- **WHEN** `--threshold 0.39` is supplied
- **THEN** every decision uses 0.39 and the report records the threshold and its source as explicit

#### Scenario: Environment threshold

- **WHEN** no threshold flag is supplied and `FACE_ENGINE_THRESHOLD` is set
- **THEN** the report uses that value and records the source as env

#### Scenario: Target FPIR

- **WHEN** `--fpir 0.01` is supplied with unknown probes present
- **THEN** the selected threshold achieves FPIR at or below 0.01 and the report includes the achieved FPIR, DIR, counts, and confidence intervals

#### Scenario: No unknown probes

- **WHEN** `--fpir` is supplied and neither the ungated nor the gated gallery contains an unknown probe
- **THEN** the command exits with a clear error because FPIR is undefined

#### Scenario: Gating creates unknowns

- **WHEN** `--gate` removes every gallery image of an identity whose probes are present
- **THEN** the gated report counts those probes as unknown, selects the operating point from them, and the ungated report reuses that threshold with FPIR undefined

#### Scenario: Conflicting flags

- **WHEN** both `--threshold` and `--fpir` are supplied
- **THEN** the command exits with a clear error

#### Scenario: Underpowered target

- **WHEN** the expected number of false accepts is less than five
- **THEN** the operating point is marked underpowered and still reported

### Requirement: Threshold sweep

Every identification report SHALL include a threshold sweep listing DIR, FPIR, their counts, and
confidence intervals at each reported threshold. The chosen operating point SHALL appear in the
sweep. Human output SHALL print the sweep as a table and JSON output SHALL expose it as an array.

#### Scenario: Sweep table

- **WHEN** an identification run completes
- **THEN** the report shows multiple thresholds with DIR and FPIR at each, including the chosen operating point

#### Scenario: Monotonic decisions

- **WHEN** the threshold rises
- **THEN** neither the accepted DIR count nor the false FPIR count increases

#### Scenario: Empty metric at a threshold

- **WHEN** a sweep point has no known or no unknown probes
- **THEN** that metric is reported as undefined with its denominator, not as zero

### Requirement: Identification probe records

The machine-readable report SHALL include one record per probe with its identity, path, rank, top
identity and score, whether it was accepted for DIR, whether it was a false identification, and the
observed quality metrics `face_px`, `iod_px`, `detection_score`, `blur`, and `pose_offset`. The
human report SHALL list every false identification and every known probe that failed DIR with the
same evidence.

#### Scenario: Per-probe evidence

- **WHEN** an identification report is produced
- **THEN** every JSON probe record contains the decision and the five quality metrics

#### Scenario: Human failure listing

- **WHEN** a probe is falsely identified or a known probe fails DIR
- **THEN** the human report prints that probe's identity, path, rank, top match, score, and quality metrics

#### Scenario: FPIR audit

- **WHEN** a probe is counted as a false identification
- **THEN** its record names the competing identity and score

### Requirement: Gated gallery exclusion detail

`identify --gate` SHALL report each excluded gallery image with its path, rejection reasons, and
observed `face_px`, `iod_px`, `detection_score`, `blur`, and `pose_offset` in both human and JSON
output.

#### Scenario: Gated gallery exclusions

- **WHEN** `identify --gate` excludes gallery images
- **THEN** the report lists each excluded path, its rejection reasons, and its observed metrics

### Requirement: Identification benchmark provenance

Every 1:N benchmark entry SHALL record the gallery/probe split, the number of known and unknown
probes, the threshold source, the DIR and FPIR denominators, the selected operating point, and the
dataset provenance. A self-gallery simulation SHALL be labelled as such.

#### Scenario: Disjoint benchmark entry

- **WHEN** a 1:N run with a disjoint gallery is added to the benchmark report
- **THEN** the entry states the split, unknown-probe count, threshold source, denominators, and operating point

#### Scenario: Simulation entry

- **WHEN** a self-gallery 1:N run is recorded
- **THEN** the entry labels its FPIR as a leave-one-identity-out simulation
