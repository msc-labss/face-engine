//! 1:N identification protocols: closed-set ranks and open-set FPIR.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::gallery::{Gallery, GalleryEntry};
use crate::metrics::{self, RankReport};
use crate::quality::GateReason;

#[derive(Debug, Clone)]
pub struct ProbeRecord {
    pub identity: String,
    pub path: PathBuf,
    pub face_px: f32,
    pub detection_score: f32,
    pub quality_accepted: bool,
    pub quality_reasons: Vec<GateReason>,
    pub rank: Option<usize>,
    pub top_identity: Option<String>,
    pub top_score: Option<f32>,
    pub dir_accepted: bool,
    pub open_false: bool,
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

#[derive(Debug, Clone)]
pub struct IdentifyReport {
    pub identities: usize,
    pub probes: usize,
    pub closed_probes: usize,
    pub skipped: usize,
    pub rank: RankReport,
    pub dir: usize,
    pub fpir: usize,
    pub records: Vec<ProbeRecord>,
    pub by_identity: Vec<IdentityRow>,
    pub size_bins: Vec<IdentityBin>,
    pub score_bins: Vec<IdentityBin>,
}

impl IdentifyReport {
    pub fn rank1_rate(&self) -> f32 {
        rate(self.rank.rank1, self.closed_probes)
    }

    pub fn rank5_rate(&self) -> f32 {
        rate(self.rank.rank5, self.closed_probes)
    }

    pub fn dir_rate(&self) -> f32 {
        rate(self.dir, self.closed_probes)
    }

    pub fn fpir_rate(&self) -> f32 {
        rate(self.fpir, self.probes)
    }
}

fn rate(count: usize, total: usize) -> f32 {
    if total == 0 {
        0.0
    } else {
        count as f32 / total as f32
    }
}

/// Evaluate closed-set ranks and open-set FPIR for every probe against `gallery`.
///
/// Closed-set: the probe image is excluded from the gallery; the rank of the
/// true identity is recorded. Probes whose identity has no other gallery image
/// are counted as skipped. Open-set: the whole true identity is excluded; any
/// accepted match is a false identification. DIR requires rank 1 at or above
/// the threshold; FPIR uses the same threshold.
pub fn evaluate(probes: &[GalleryEntry], gallery: &Gallery, threshold: f32) -> IdentifyReport {
    let mut records = Vec::with_capacity(probes.len());
    let mut ranks = Vec::new();
    let mut identities = BTreeSet::new();

    for probe in probes {
        identities.insert(probe.identity.clone());

        let candidates =
            gallery.rank_identities_excluding(&probe.embedding, Some(&probe.path), None);
        let rank = candidates
            .iter()
            .position(|candidate| candidate.identity == probe.identity)
            .map(|position| position + 1);
        let top = candidates.first();
        let top_identity = top.map(|candidate| candidate.identity.clone());
        let top_score = top.map(|candidate| candidate.score);
        let dir_accepted = rank == Some(1) && top_score.map_or(false, |score| score >= threshold);
        if let Some(rank) = rank {
            ranks.push(rank);
        }

        let open_candidates = gallery.rank_identities_excluding(
            &probe.embedding,
            None,
            Some(&probe.identity),
        );
        let open_false = open_candidates
            .first()
            .map_or(false, |candidate| candidate.score >= threshold);

        records.push(ProbeRecord {
            identity: probe.identity.clone(),
            path: probe.path.clone(),
            face_px: probe.quality.face_px,
            detection_score: probe.quality.detection_score,
            quality_accepted: probe.quality.gate.accepted,
            quality_reasons: probe.quality.gate.reasons.clone(),
            rank,
            top_identity,
            top_score,
            dir_accepted,
            open_false,
        });
    }

    let rank_report = metrics::rank_report(&ranks);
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

    IdentifyReport {
        identities: identities.len(),
        probes: records.len(),
        closed_probes: ranks.len(),
        skipped: records.len() - ranks.len(),
        rank: rank_report,
        dir: records.iter().filter(|record| record.dir_accepted).count(),
        fpir: records.iter().filter(|record| record.open_false).count(),
        records,
        by_identity: by_identity.into_values().collect(),
        size_bins,
        score_bins,
    }
}

fn increment(row: &mut IdentityRow, record: &ProbeRecord) {
    row.probes += 1;
    match record.rank {
        Some(rank) => {
            row.closed_probes += 1;
            if rank == 1 {
                row.rank1 += 1;
            }
            if rank <= 5 {
                row.rank5 += 1;
            }
        }
        None => row.skipped += 1,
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
    match record.rank {
        Some(rank) => {
            bin.closed_probes += 1;
            if rank == 1 {
                bin.rank1 += 1;
            }
        }
        None => {}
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

    #[test]
    fn closed_set_ranks_and_open_set_clean() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let report = evaluate(&entries, &gallery(&entries), 0.5);
        assert_eq!(report.identities, 2);
        assert_eq!(report.probes, 4);
        assert_eq!(report.closed_probes, 4);
        assert_eq!(report.skipped, 0);
        assert_eq!(report.rank.rank1, 4);
        assert_eq!(report.dir, 4);
        assert_eq!(report.fpir, 0);
    }

    #[test]
    fn single_image_identity_is_skipped() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("b", "b/1.jpg", vec![0.0, 1.0]),
            entry("b", "b/2.jpg", vec![0.1, 0.9]),
        ];
        let report = evaluate(&entries, &gallery(&entries), 0.5);
        assert_eq!(report.probes, 3);
        assert_eq!(report.closed_probes, 2);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.rank.rank1, 2);
        assert_eq!(report.dir, 2);
    }

    #[test]
    fn lookalike_causes_open_set_false_identification() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0]),
            entry("a", "a/2.jpg", vec![0.9, 0.1]),
            entry("b", "b/1.jpg", vec![1.0, 0.001]),
            entry("b", "b/2.jpg", vec![0.9, 0.1]),
        ];
        let report = evaluate(&entries, &gallery(&entries), 0.9);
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
        let report = evaluate(&entries, &gated, 0.5);
        assert_eq!(report.probes, 4);
        assert_eq!(report.closed_probes, 3);
        assert_eq!(report.skipped, 1);
    }
}
