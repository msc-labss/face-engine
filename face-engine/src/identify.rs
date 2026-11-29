//! 1:N identification protocols: closed-set ranks and open-set FPIR.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::gallery::{Candidate, Gallery, GalleryEntry};
use crate::metrics::{self, Interval, RankReport};
use crate::quality::GateReason;

/// Whether the probes are evaluated against their own tree or a separate gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// One tree used as both gallery and probe source. FPIR is a leave-one-out simulation.
    SelfGallery,
    /// A separate gallery and probe tree. Known and unknown probes are classified by identity.
    Disjoint,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::SelfGallery => "self_gallery",
            Protocol::Disjoint => "disjoint_gallery",
        }
    }

    pub fn is_simulated(self) -> bool {
        matches!(self, Protocol::SelfGallery)
    }
}

/// Where the chosen matching threshold came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdSource {
    Explicit,
    Env,
    Default1to1,
    TargetFpir,
}

impl ThresholdSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ThresholdSource::Explicit => "explicit",
            ThresholdSource::Env => "env",
            ThresholdSource::Default1to1 => "default_1to1",
            ThresholdSource::TargetFpir => "target_fpir",
        }
    }
}

/// How the matching threshold is chosen for a run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThresholdPolicy {
    Fixed { value: f32, source: ThresholdSource },
    TargetFpir { target: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvaluateOptions {
    pub protocol: Protocol,
    pub policy: ThresholdPolicy,
    pub gallery_identities_before_gate: usize,
}

#[derive(Debug, Clone)]
pub struct ProbeRecord {
    pub identity: String,
    pub path: PathBuf,
    pub known: bool,
    pub face_px: f32,
    pub iod_px: f32,
    pub detection_score: f32,
    pub blur: f32,
    pub pose_offset: f32,
    pub quality_accepted: bool,
    pub quality_reasons: Vec<GateReason>,
    pub rank: Option<usize>,
    pub top_identity: Option<String>,
    pub top_score: Option<f32>,
    pub dir_accepted: bool,
    pub open_false: bool,
    pub open_identity: Option<String>,
    pub open_score: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct IdentityRow {
    pub identity: String,
    pub probes: usize,
    pub closed_probes: usize,
    pub rank1: usize,
    pub rank5: usize,
    pub dir: usize,
    pub fpir: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Default)]
pub struct IdentityBin {
    pub label: &'static str,
    pub probes: usize,
    pub closed_probes: usize,
    pub rank1: usize,
    pub dir: usize,
    pub fpir: usize,
}

impl IdentityBin {
    pub fn is_empty(&self) -> bool {
        self.probes == 0
    }
}

/// One point in the threshold sweep.
#[derive(Debug, Clone)]
pub struct SweepPoint {
    pub threshold: f32,
    pub dir: usize,
    pub dir_denominator: usize,
    pub fpir: usize,
    pub fpir_denominator: usize,
}

impl SweepPoint {
    pub fn dir_rate(&self) -> Option<f32> {
        rate(self.dir, self.dir_denominator)
    }

    pub fn fpir_rate(&self) -> Option<f32> {
        rate(self.fpir, self.fpir_denominator)
    }
}

#[derive(Debug, Clone)]
pub struct IdentifyReport {
    pub protocol: Protocol,
    pub threshold: f32,
    pub threshold_source: ThresholdSource,
    pub underpowered: bool,
    pub gallery_identities: usize,
    pub gallery_identities_before_gate: usize,
    pub identities: usize,
    pub probes: usize,
    pub known_probes: usize,
    pub unknown_probes: usize,
    pub closed_probes: usize,
    pub skipped: usize,
    pub fpir_simulated: bool,
    pub rank: RankReport,
    pub dir: usize,
    pub fpir: usize,
    pub records: Vec<ProbeRecord>,
    pub by_identity: Vec<IdentityRow>,
    pub size_bins: Vec<IdentityBin>,
    pub score_bins: Vec<IdentityBin>,
    pub sweep: Vec<SweepPoint>,
}

impl IdentifyReport {
    /// DIR denominator: all known probes in disjoint mode, rankable closed probes in self mode.
    pub fn dir_denominator(&self) -> usize {
        if self.protocol == Protocol::Disjoint {
            self.known_probes
        } else {
            self.closed_probes
        }
    }

    /// FPIR denominator: unknown probes in disjoint mode, all probes for the simulation.
    pub fn fpir_denominator(&self) -> usize {
        if self.protocol == Protocol::Disjoint {
            self.unknown_probes
        } else {
            self.probes
        }
    }

    pub fn fpir_defined(&self) -> bool {
        self.fpir_denominator() > 0
    }

    pub fn rank1_rate(&self) -> Option<f32> {
        rate(self.rank.rank1, self.closed_probes)
    }

    pub fn rank5_rate(&self) -> Option<f32> {
        rate(self.rank.rank5, self.closed_probes)
    }

    pub fn dir_rate(&self) -> Option<f32> {
        rate(self.dir, self.dir_denominator())
    }

    pub fn fpir_rate(&self) -> Option<f32> {
        rate(self.fpir, self.fpir_denominator())
    }

    pub fn dir_ci(&self) -> Option<Interval> {
        interval(self.dir, self.dir_denominator())
    }

    pub fn fpir_ci(&self) -> Option<Interval> {
        interval(self.fpir, self.fpir_denominator())
    }
}

fn rate(count: usize, total: usize) -> Option<f32> {
    if total == 0 {
        None
    } else {
        Some(count as f32 / total as f32)
    }
}

fn interval(successes: usize, trials: usize) -> Option<Interval> {
    if trials == 0 {
        None
    } else {
        Some(metrics::wilson(successes, trials))
    }
}

struct Prepared<'a> {
    probe: &'a GalleryEntry,
    known: bool,
    rank: Option<usize>,
    top: Option<Candidate>,
    open: Option<Candidate>,
}

/// Evaluate closed-set ranks and open-set metrics for every probe against `gallery`.
///
/// Self-gallery mode excludes the probe path for ranking and the probe identity for the FPIR
/// simulation. Disjoint mode ranks against the separate gallery without exclusions and uses only
/// unknown probes (identities absent from the gallery) for FPIR.
pub fn evaluate(
    probes: &[GalleryEntry],
    gallery: &Gallery,
    options: EvaluateOptions,
) -> Result<IdentifyReport, String> {
    let gallery_identities: BTreeSet<&str> = gallery
        .entries
        .iter()
        .map(|entry| entry.identity.as_str())
        .collect();
    let mut identities = BTreeSet::new();
    let mut prepared = Vec::with_capacity(probes.len());

    for probe in probes {
        identities.insert(probe.identity.clone());

        let (known, candidates, open) = match options.protocol {
            Protocol::SelfGallery => {
                let candidates =
                    gallery.rank_identities_excluding(&probe.embedding, Some(&probe.path), None);
                let open = gallery
                    .rank_identities_excluding(&probe.embedding, None, Some(&probe.identity))
                    .into_iter()
                    .next();
                (true, candidates, open)
            }
            Protocol::Disjoint => {
                let known = gallery_identities.contains(probe.identity.as_str());
                let candidates = gallery.rank_identities_excluding(&probe.embedding, None, None);
                let open = candidates.first().cloned();
                (known, candidates, open)
            }
        };

        let rank = candidates
            .iter()
            .position(|candidate| candidate.identity == probe.identity)
            .map(|position| position + 1);
        let top = candidates.first().cloned();
        prepared.push(Prepared {
            probe,
            known,
            rank,
            top,
            open,
        });
    }

    let known_probes = prepared.iter().filter(|item| item.known).count();
    let unknown_probes = prepared.len() - known_probes;

    let (threshold, threshold_source, underpowered) = match options.policy {
        ThresholdPolicy::Fixed { value, source } => (value, source, false),
        ThresholdPolicy::TargetFpir { target } => {
            if options.protocol != Protocol::Disjoint {
                return Err("--fpir requires --gallery with a disjoint probe set".into());
            }
            if unknown_probes == 0 {
                return Err(
                    "--fpir: no unknown probes, so FPIR is undefined; supply probes whose identity \
                     is absent from the gallery"
                        .into(),
                );
            }
            let scores: Vec<f32> = prepared
                .iter()
                .filter(|item| !item.known)
                .filter_map(|item| item.open.as_ref().map(|candidate| candidate.score))
                .collect();
            if scores.len() != unknown_probes {
                return Err("--fpir: every unknown probe must have a gallery candidate".into());
            }
            let threshold = select_threshold(&scores, target)?;
            let underpowered = unknown_probes as f64 * (target as f64) < 5.0;
            (threshold, ThresholdSource::TargetFpir, underpowered)
        }
    };

    let mut records = Vec::with_capacity(prepared.len());
    for item in prepared {
        let quality = &item.probe.quality;
        let dir_accepted = item.known
            && item.rank == Some(1)
            && item
                .top
                .as_ref()
                .is_some_and(|candidate| candidate.score >= threshold);
        let open_false = match options.protocol {
            Protocol::SelfGallery => item
                .open
                .as_ref()
                .is_some_and(|candidate| candidate.score >= threshold),
            Protocol::Disjoint => {
                !item.known
                    && item
                        .open
                        .as_ref()
                        .is_some_and(|candidate| candidate.score >= threshold)
            }
        };
        records.push(ProbeRecord {
            identity: item.probe.identity.clone(),
            path: item.probe.path.clone(),
            known: item.known,
            face_px: quality.face_px,
            iod_px: quality.iod_px,
            detection_score: quality.detection_score,
            blur: quality.blur,
            pose_offset: quality.pose_offset,
            quality_accepted: quality.gate.accepted,
            quality_reasons: quality.gate.reasons.clone(),
            rank: item.rank,
            top_identity: item
                .top
                .as_ref()
                .map(|candidate| candidate.identity.clone()),
            top_score: item.top.as_ref().map(|candidate| candidate.score),
            dir_accepted,
            open_false,
            open_identity: item
                .open
                .as_ref()
                .map(|candidate| candidate.identity.clone()),
            open_score: item.open.as_ref().map(|candidate| candidate.score),
        });
    }

    let ranks: Vec<usize> = records.iter().filter_map(|record| record.rank).collect();
    let closed_probes = ranks.len();
    let skipped = records.len() - closed_probes;
    let dir_denominator = if options.protocol == Protocol::Disjoint {
        known_probes
    } else {
        closed_probes
    };
    let fpir_denominator = if options.protocol == Protocol::Disjoint {
        unknown_probes
    } else {
        records.len()
    };
    let sweep = sweep_points(
        &records,
        dir_denominator,
        fpir_denominator,
        threshold,
        options.protocol,
    );

    let mut by_identity: BTreeMap<String, IdentityRow> = BTreeMap::new();
    let mut size_bins: Vec<IdentityBin> = metrics::FACE_PX_BIN_LABELS
        .iter()
        .map(|&label| IdentityBin {
            label,
            ..IdentityBin::default()
        })
        .collect();
    let mut score_bins: Vec<IdentityBin> = metrics::SCORE_BIN_LABELS
        .iter()
        .map(|&label| IdentityBin {
            label,
            ..IdentityBin::default()
        })
        .collect();

    for record in &records {
        let row = by_identity
            .entry(record.identity.clone())
            .or_insert_with(|| IdentityRow {
                identity: record.identity.clone(),
                probes: 0,
                closed_probes: 0,
                rank1: 0,
                rank5: 0,
                dir: 0,
                fpir: 0,
                skipped: 0,
            });
        increment(row, record);
        increment_bin(&mut size_bins[metrics::face_px_bin(record.face_px)], record);
        increment_bin(
            &mut score_bins[metrics::score_bin(record.detection_score)],
            record,
        );
    }

    Ok(IdentifyReport {
        protocol: options.protocol,
        threshold,
        threshold_source,
        underpowered,
        gallery_identities: gallery_identities.len(),
        gallery_identities_before_gate: options.gallery_identities_before_gate,
        identities: identities.len(),
        probes: records.len(),
        known_probes,
        unknown_probes,
        closed_probes,
        skipped,
        fpir_simulated: options.protocol.is_simulated(),
        rank: metrics::rank_report(&ranks),
        dir: records.iter().filter(|record| record.dir_accepted).count(),
        fpir: records.iter().filter(|record| record.open_false).count(),
        records,
        by_identity: by_identity.into_values().collect(),
        size_bins,
        score_bins,
        sweep,
    })
}

/// Number of probes whose identity is absent from the gallery.
pub fn unknown_probe_count(probes: &[GalleryEntry], gallery: &Gallery) -> usize {
    let gallery_identities: BTreeSet<&str> = gallery
        .entries
        .iter()
        .map(|entry| entry.identity.as_str())
        .collect();
    probes
        .iter()
        .filter(|probe| !gallery_identities.contains(probe.identity.as_str()))
        .count()
}

/// Smallest observed threshold whose false-accept count is at or below the target.
fn select_threshold(scores: &[f32], target: f32) -> Result<f32, String> {
    if !target.is_finite() || !(0.0..=1.0).contains(&target) {
        return Err(format!("--fpir must be in [0, 1], got {target}"));
    }
    if scores.is_empty() {
        return Err("--fpir: no unknown-probe scores to calibrate on".into());
    }

    let mut sorted = scores.to_vec();
    sorted.sort_by(f32::total_cmp);
    let allowed = (target as f64 * sorted.len() as f64).floor() as usize;

    let mut unique = sorted.clone();
    unique.dedup();
    for &threshold in &unique {
        let count = sorted.len() - sorted.partition_point(|&score| score < threshold);
        if count <= allowed {
            return Ok(threshold);
        }
    }

    let max = *sorted.last().expect("non-empty");
    let mut threshold = max + 1e-6;
    if threshold > 1.0 {
        threshold = 1.0;
    }
    let count = sorted.len() - sorted.partition_point(|&score| score < threshold);
    if count <= allowed {
        return Ok(threshold);
    }
    let best = count as f32 / sorted.len() as f32;
    Err(format!(
        "--fpir {target:.4} cannot be met: best achievable FPIR is {best:.4} at threshold \
         {threshold:.3}"
    ))
}

fn sweep_points(
    records: &[ProbeRecord],
    dir_denominator: usize,
    fpir_denominator: usize,
    selected: f32,
    protocol: Protocol,
) -> Vec<SweepPoint> {
    let mut thresholds: Vec<f32> = (30..=50).map(|step| step as f32 / 100.0).collect();
    if !thresholds
        .iter()
        .any(|threshold| (threshold - selected).abs() < 1e-6)
    {
        thresholds.push(selected);
    }
    thresholds.sort_by(f32::total_cmp);
    thresholds.dedup();

    thresholds
        .into_iter()
        .map(|threshold| SweepPoint {
            threshold,
            dir: records
                .iter()
                .filter(|record| dir_accepted_at(record, threshold))
                .count(),
            dir_denominator,
            fpir: records
                .iter()
                .filter(|record| open_false_at(record, threshold, protocol))
                .count(),
            fpir_denominator,
        })
        .collect()
}

fn dir_accepted_at(record: &ProbeRecord, threshold: f32) -> bool {
    record.known
        && record.rank == Some(1)
        && record.top_score.is_some_and(|score| score >= threshold)
}

fn open_false_at(record: &ProbeRecord, threshold: f32, protocol: Protocol) -> bool {
    match protocol {
        Protocol::SelfGallery => record.open_score.is_some_and(|score| score >= threshold),
        Protocol::Disjoint => {
            !record.known && record.open_score.is_some_and(|score| score >= threshold)
        }
    }
}

/// Paths that appear in both trees, using canonical paths when possible.
pub fn overlapping_paths(gallery: &Gallery, probes: &[GalleryEntry]) -> Vec<PathBuf> {
    let gallery_paths: BTreeSet<PathBuf> = gallery
        .entries
        .iter()
        .map(|entry| canonical_or_self(&entry.path))
        .collect();
    probes
        .iter()
        .filter(|probe| gallery_paths.contains(&canonical_or_self(&probe.path)))
        .map(|probe| probe.path.clone())
        .collect()
}

fn canonical_or_self(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn increment(row: &mut IdentityRow, record: &ProbeRecord) {
    row.probes += 1;
    if let Some(rank) = record.rank {
        row.closed_probes += 1;
        if rank == 1 {
            row.rank1 += 1;
        }
        if rank <= 5 {
            row.rank5 += 1;
        }
    } else {
        row.skipped += 1;
    }
    if record.dir_accepted {
        row.dir += 1;
    }
    if record.open_false {
        row.fpir += 1;
    }
}

fn increment_bin(bin: &mut IdentityBin, record: &ProbeRecord) {
    bin.probes += 1;
    if let Some(rank) = record.rank {
        bin.closed_probes += 1;
        if rank == 1 {
            bin.rank1 += 1;
        }
    }
    if record.dir_accepted {
        bin.dir += 1;
    }
    if record.open_false {
        bin.fpir += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::{GateDecision, Quality};
    use std::path::PathBuf;

    fn quality(accepted: bool) -> Quality {
        Quality {
            face_px: 120.0,
            iod_px: 30.0,
            detection_score: 0.9,
            blur: 100.0,
            pose_offset: 0.1,
            gate: GateDecision {
                accepted,
                reasons: Vec::new(),
            },
        }
    }

    fn entry(identity: &str, file: &str, embedding: Vec<f32>) -> GalleryEntry {
        GalleryEntry {
            identity: identity.to_string(),
            path: PathBuf::from(file),
            embedding,
            quality: quality(true),
        }
    }

    fn gallery(entries: &[GalleryEntry]) -> Gallery {
        Gallery {
            entries: entries.to_vec(),
        }
    }

    fn options(protocol: Protocol, value: f32) -> EvaluateOptions {
        EvaluateOptions {
            protocol,
            policy: ThresholdPolicy::Fixed {
                value,
                source: ThresholdSource::Explicit,
            },
            gallery_identities_before_gate: 0,
        }
    }

    fn eval(
        probes: &[GalleryEntry],
        gallery: &Gallery,
        protocol: Protocol,
        threshold: f32,
    ) -> IdentifyReport {
        evaluate(probes, gallery, options(protocol, threshold)).expect("evaluate")
    }

    #[test]
    fn closed_set_ranks_and_open_set_clean() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let report = eval(&entries, &gallery(&entries), Protocol::SelfGallery, 0.5);
        assert_eq!(report.identities, 2);
        assert_eq!(report.probes, 4);
        assert_eq!(report.known_probes, 4);
        assert_eq!(report.unknown_probes, 0);
        assert_eq!(report.closed_probes, 4);
        assert_eq!(report.skipped, 0);
        assert_eq!(report.rank.rank1, 4);
        assert_eq!(report.dir, 4);
        assert_eq!(report.fpir, 0);
        assert!(report.fpir_simulated);
        assert_eq!(report.fpir_denominator(), 4);
    }

    #[test]
    fn single_image_identity_is_skipped() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let report = eval(&entries, &gallery(&entries), Protocol::SelfGallery, 0.5);
        assert_eq!(report.probes, 3);
        assert_eq!(report.closed_probes, 2);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.rank.rank1, 2);
        assert_eq!(report.dir, 2);
        assert_eq!(report.dir_denominator(), 2);
    }

    #[test]
    fn lookalike_causes_open_set_false_identification() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![1.0, 0.001]),
            entry("b", "b/2.jpg", vec![0.9, 0.1]),
        ];
        let report = eval(&entries, &gallery(&entries), Protocol::SelfGallery, 0.9);
        assert_eq!(report.fpir, 4);
        assert_eq!(report.rank.rank1, 0);
        assert_eq!(report.dir, 0);
    }

    #[test]
    fn gated_gallery_can_skip_more_probes() {
        let mut rejected = entry("a", "a/1.jpg", vec![1.0, 0.0]);
        rejected.quality = quality(false);
        let entries = vec![
            rejected,
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let gated = Gallery::from_entries(entries.clone(), true);
        let report = eval(&entries, &gated, Protocol::SelfGallery, 0.5);
        assert_eq!(report.probes, 4);
        assert_eq!(report.closed_probes, 3);
        assert_eq!(report.skipped, 1);
    }

    #[test]
    fn disjoint_partition_and_denominators() {
        let gallery_entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
        ];
        let probes = vec![
            entry("a", "probes/a.jpg", vec![0.9, 0.1]),
            entry("c", "probes/c.jpg", vec![0.9, 0.1]),
            entry("d", "probes/d.jpg", vec![0.1, 0.9]),
        ];
        let report = eval(&probes, &gallery(&gallery_entries), Protocol::Disjoint, 0.5);
        assert_eq!(report.known_probes, 1);
        assert_eq!(report.unknown_probes, 2);
        assert_eq!(report.dir_denominator(), 1);
        assert_eq!(report.fpir_denominator(), 2);
        assert_eq!(
            report.fpir, 2,
            "both unknown probes match an enrolled identity"
        );
        assert_eq!(
            report.skipped, 2,
            "unknown probes have no true-identity rank"
        );
    }

    #[test]
    fn known_misidentification_is_not_fpir() {
        let gallery_entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
        ];
        let probes = vec![entry("a", "probes/a.jpg", vec![0.0, 1.0])];
        let report = eval(&probes, &gallery(&gallery_entries), Protocol::Disjoint, 0.5);
        assert_eq!(report.known_probes, 1);
        assert_eq!(report.unknown_probes, 0);
        assert_eq!(report.dir, 0, "top match is b, not a");
        assert_eq!(report.fpir, 0, "known probes never feed FPIR");
        assert!(
            !report.fpir_defined(),
            "no unknown probes means undefined FPIR"
        );
        assert_eq!(report.fpir_rate(), None);
    }

    #[test]
    fn target_fpir_selects_a_threshold_and_marks_underpowered() {
        let gallery_entries = vec![entry("a", "a/1.jpg", vec![1.0, 0.0])];
        let probes = vec![
            entry("x", "p/x1.jpg", vec![1.0, 0.1]),
            entry("x", "p/x2.jpg", vec![1.0, 0.2]),
            entry("y", "p/y1.jpg", vec![1.0, 0.3]),
        ];
        let report = evaluate(
            &probes,
            &gallery(&gallery_entries),
            EvaluateOptions {
                protocol: Protocol::Disjoint,
                policy: ThresholdPolicy::TargetFpir { target: 0.0 },
                gallery_identities_before_gate: 1,
            },
        )
        .expect("target fpir");
        assert_eq!(report.fpir, 0);
        assert_eq!(report.threshold_source, ThresholdSource::TargetFpir);
        assert!(report.underpowered);
    }

    #[test]
    fn target_fpir_clears_a_tied_top_score_group() {
        let gallery_entries = vec![entry("a", "a/1.jpg", vec![1.0, 0.0])];
        let probes = vec![
            entry("x", "p/x1.jpg", vec![1.0, 0.1]),
            entry("x", "p/x2.jpg", vec![1.0, 0.1]),
            entry("y", "p/y1.jpg", vec![1.0, 0.3]),
        ];
        let report = evaluate(
            &probes,
            &gallery(&gallery_entries),
            EvaluateOptions {
                protocol: Protocol::Disjoint,
                policy: ThresholdPolicy::TargetFpir { target: 0.5 },
                gallery_identities_before_gate: 1,
            },
        )
        .expect("tied top scores still have a valid threshold");
        assert_eq!(report.fpir, 0);
        assert!(report.threshold > 0.99);
        assert!(report.underpowered);
    }

    #[test]
    fn unknown_probe_count_matches_the_partition() {
        let gallery_entries = vec![entry("a", "a/1.jpg", vec![1.0, 0.0])];
        let probes = vec![
            entry("a", "p/a.jpg", vec![1.0, 0.0]),
            entry("b", "p/b.jpg", vec![0.0, 1.0]),
        ];
        assert_eq!(unknown_probe_count(&probes, &gallery(&gallery_entries)), 1);
    }

    #[test]
    fn sweep_is_monotonic_and_includes_selected_point() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let report = eval(&entries, &gallery(&entries), Protocol::SelfGallery, 0.39);
        assert!(report
            .sweep
            .iter()
            .any(|point| (point.threshold - 0.39).abs() < 1e-6));
        for pair in report.sweep.windows(2) {
            assert!(pair[0].dir >= pair[1].dir);
            assert!(pair[0].fpir >= pair[1].fpir);
        }
    }

    #[test]
    fn gated_gallery_turns_probe_unknown() {
        let mut rejected = entry("b", "b/1.jpg", vec![0.0, 1.0]);
        rejected.quality = quality(false);
        let gallery_entries = vec![entry("a", "a/1.jpg", vec![1.0, 0.0]), rejected];
        let gated = Gallery::from_entries(gallery_entries, true);
        let probes = vec![
            entry("a", "probes/a.jpg", vec![1.0, 0.0]),
            entry("b", "probes/b.jpg", vec![0.0, 1.0]),
        ];
        let report = evaluate(
            &probes,
            &gated,
            EvaluateOptions {
                protocol: Protocol::Disjoint,
                policy: ThresholdPolicy::Fixed {
                    value: 0.5,
                    source: ThresholdSource::Explicit,
                },
                gallery_identities_before_gate: 2,
            },
        )
        .expect("gated disjoint");
        assert_eq!(report.gallery_identities, 1);
        assert_eq!(report.gallery_identities_before_gate, 2);
        assert_eq!(report.known_probes, 1);
        assert_eq!(report.unknown_probes, 1);
        assert_eq!(report.fpir_denominator(), 1);
    }

    #[test]
    fn target_fpir_errors_when_a_perfect_score_blocks_zero() {
        let gallery_entries = vec![entry("a", "a/1.jpg", vec![1.0, 0.0])];
        let probes = vec![entry("x", "probes/x.jpg", vec![1.0, 0.0])];
        let error = evaluate(
            &probes,
            &gallery(&gallery_entries),
            EvaluateOptions {
                protocol: Protocol::Disjoint,
                policy: ThresholdPolicy::TargetFpir { target: 0.0 },
                gallery_identities_before_gate: 1,
            },
        )
        .expect_err("perfect score cannot meet FPIR 0");
        assert!(error.contains("cannot be met"), "{error}");
    }

    #[test]
    fn overlapping_paths_are_reported() {
        let gallery_entries = vec![entry("a", "same.jpg", vec![1.0, 0.0])];
        let probes = vec![
            entry("a", "same.jpg", vec![1.0, 0.0]),
            entry("b", "other.jpg", vec![0.0, 1.0]),
        ];
        let overlaps = overlapping_paths(&gallery(&gallery_entries), &probes);
        assert_eq!(overlaps, vec![PathBuf::from("same.jpg")]);
    }
}
