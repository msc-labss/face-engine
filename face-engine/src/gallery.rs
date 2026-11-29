//! In-memory identity gallery, enrollment, and ranking.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::quality::{self, GateReason, Quality, QualityThresholds};
use crate::sface::{cosine, Recognizer};
use crate::yunet::Detector;

#[derive(Debug, Clone)]
pub struct GalleryEntry {
    pub identity: String,
    pub path: PathBuf,
    pub embedding: Vec<f32>,
    pub quality: Quality,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub identity: String,
    pub path: PathBuf,
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct EnrollmentRejection {
    pub path: PathBuf,
    pub reasons: Vec<GateReason>,
    pub face_px: f32,
    pub iod_px: f32,
    pub detection_score: f32,
    pub blur: f32,
    pub pose_offset: f32,
}

#[derive(Debug, Clone, Default)]
pub struct EnrollmentStats {
    /// Faces that pass the quality gate.
    pub accepted: usize,
    /// Faces that fail the gate, including the rejection details.
    pub skipped: usize,
    /// Images with no detected face.
    pub no_face: usize,
    /// Images that could not be decoded or embedded.
    pub errors: usize,
    pub rejections: Vec<EnrollmentRejection>,
}

impl EnrollmentStats {
    pub fn reason_counts(&self) -> Vec<(GateReason, usize)> {
        let mut counts: BTreeMap<GateReason, usize> = BTreeMap::new();
        for rejection in &self.rejections {
            for &reason in &rejection.reasons {
                *counts.entry(reason).or_insert(0) += 1;
            }
        }
        counts.into_iter().collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Gallery {
    pub entries: Vec<GalleryEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityMode {
    /// The label is the image path; used by `gallery` and `stream`.
    Path,
    /// The label is the first path component below the root; used by `identify`.
    TopLevel,
}

impl Gallery {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn add(&mut self, entry: GalleryEntry) {
        self.entries.push(entry);
    }

    /// Build a gallery from loaded entries, optionally dropping gate failures.
    pub fn from_entries(entries: Vec<GalleryEntry>, gate: bool) -> Self {
        if gate {
            Self {
                entries: entries
                    .into_iter()
                    .filter(|entry| entry.quality.gate.accepted)
                    .collect(),
            }
        } else {
            Self { entries }
        }
    }

    /// Rank individual gallery images by cosine similarity.
    pub fn rank_images(&self, probe: &[f32]) -> Vec<Candidate> {
        let mut candidates: Vec<Candidate> = self
            .entries
            .iter()
            .map(|entry| Candidate {
                identity: entry.identity.clone(),
                path: entry.path.clone(),
                score: cosine(probe, &entry.embedding),
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.path.cmp(&b.path))
        });
        candidates
    }

    /// Rank identities by their best image. Ties break by identity name.
    pub fn rank_identities(&self, probe: &[f32]) -> Vec<Candidate> {
        self.rank_identities_excluding(probe, None, None)
    }

    /// Rank identities while excluding one image (leave-one-out) and/or one
    /// identity (open-set held-out protocol).
    pub fn rank_identities_excluding(
        &self,
        probe: &[f32],
        exclude_path: Option<&Path>,
        exclude_identity: Option<&str>,
    ) -> Vec<Candidate> {
        let mut best: HashMap<&str, Candidate> = HashMap::new();
        for entry in &self.entries {
            if let Some(path) = exclude_path {
                if same_path(&entry.path, path) {
                    continue;
                }
            }
            if let Some(identity) = exclude_identity {
                if entry.identity == identity {
                    continue;
                }
            }
            let score = cosine(probe, &entry.embedding);
            match best.get_mut(entry.identity.as_str()) {
                Some(candidate) if score > candidate.score => {
                    candidate.path = entry.path.clone();
                    candidate.score = score;
                }
                None => {
                    best.insert(
                        entry.identity.as_str(),
                        Candidate {
                            identity: entry.identity.clone(),
                            path: entry.path.clone(),
                            score,
                        },
                    );
                }
                _ => {}
            }
        }
        let mut candidates: Vec<Candidate> = best.into_values().collect();
        candidates.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.identity.cmp(&b.identity))
        });
        candidates
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "jpg" | "jpeg" | "png"
            )
        })
        .unwrap_or(false)
}

fn collect_images(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if recursive {
                collect_images(&path, true, out)?;
            }
        } else if is_image(&path) {
            out.push(path);
        }
    }
    Ok(())
}

fn identity_for(root: &Path, path: &Path, mode: IdentityMode) -> String {
    match mode {
        IdentityMode::Path => path.display().to_string(),
        IdentityMode::TopLevel => path
            .strip_prefix(root)
            .ok()
            .and_then(|relative| relative.components().next())
            .map(|component| component.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
    }
}

/// Detect and embed every image below `root`, computing quality for each face.
///
/// All entries are returned, including gate failures; use `Gallery::from_entries`
/// with `gate = true` to drop them. `exclude_probe` skips a probe image when
/// ranking a directory against itself.
pub fn load_entries(
    root: &Path,
    recursive: bool,
    identity_mode: IdentityMode,
    detector: &Detector,
    recognizer: &Recognizer,
    thresholds: &QualityThresholds,
    exclude_probe: Option<&Path>,
) -> Result<(Vec<GalleryEntry>, EnrollmentStats), Box<dyn std::error::Error>> {
    let mut files = Vec::new();
    collect_images(root, recursive, &mut files)?;
    files.sort();

    let mut entries = Vec::new();
    let mut stats = EnrollmentStats::default();

    for path in files {
        if let Some(probe) = exclude_probe {
            if same_path(&path, probe) {
                continue;
            }
        }
        let image = match image::open(&path) {
            Ok(image) => image.to_rgb8(),
            Err(error) => {
                stats.errors += 1;
                eprintln!("skip {}: {error}", path.display());
                continue;
            }
        };
        let detections = match detector.detect(&image) {
            Ok(detections) => detections,
            Err(error) => {
                stats.errors += 1;
                eprintln!("skip {}: detection failed: {error}", path.display());
                continue;
            }
        };
        let Some(best) = detections.iter().max_by(|a, b| {
            let aa = (a.rect[2] - a.rect[0]) * (a.rect[3] - a.rect[1]);
            let bb = (b.rect[2] - b.rect[0]) * (b.rect[3] - b.rect[1]);
            aa.total_cmp(&bb)
        }) else {
            stats.no_face += 1;
            eprintln!("skip {}: no face", path.display());
            continue;
        };
        let embedding = match recognizer.embed(&image, &best.landmarks) {
            Ok(embedding) => embedding,
            Err(error) => {
                stats.errors += 1;
                eprintln!("skip {}: embedding failed: {error}", path.display());
                continue;
            }
        };
        let quality = quality::assess(&image, best, thresholds);
        if quality.gate.accepted {
            stats.accepted += 1;
        } else {
            stats.skipped += 1;
            stats.rejections.push(EnrollmentRejection {
                path: path.clone(),
                reasons: quality.gate.reasons.clone(),
                face_px: quality.face_px,
                iod_px: quality.iod_px,
                detection_score: quality.detection_score,
                blur: quality.blur,
                pose_offset: quality.pose_offset,
            });
        }
        entries.push(GalleryEntry {
            identity: identity_for(root, &path, identity_mode),
            path,
            embedding,
            quality,
        });
    }

    Ok((entries, stats))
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
                reasons: if accepted {
                    Vec::new()
                } else {
                    vec![GateReason::TooSmall]
                },
            },
        }
    }

    fn entry(identity: &str, file: &str, embedding: Vec<f32>, accepted: bool) -> GalleryEntry {
        GalleryEntry {
            identity: identity.to_string(),
            path: PathBuf::from(file),
            embedding,
            quality: quality(accepted),
        }
    }

    #[test]
    fn ranks_images_by_similarity() {
        let gallery = Gallery {
            entries: vec![
                entry("a", "a/1.jpg", vec![1.0, 0.0], true),
                entry("b", "b/1.jpg", vec![0.0, 1.0], true),
            ],
        };
        let ranked = gallery.rank_images(&[1.0, 0.1]);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].identity, "a");
        assert!(ranked[0].score > ranked[1].score);
    }

    #[test]
    fn groups_identities_by_best_image() {
        let gallery = Gallery {
            entries: vec![
                entry("a", "a/1.jpg", vec![0.8, 0.2], true),
                entry("a", "a/2.jpg", vec![1.0, 0.0], true),
                entry("b", "b/1.jpg", vec![0.9, 0.1], true),
            ],
        };
        let ranked = gallery.rank_identities(&[1.0, 0.0]);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].identity, "a");
        assert!((ranked[0].score - 1.0).abs() < 1e-6);
        assert_eq!(ranked[0].path, PathBuf::from("a/2.jpg"));
    }

    #[test]
    fn excludes_probe_and_identity() {
        let gallery = Gallery {
            entries: vec![
                entry("a", "a/1.jpg", vec![1.0, 0.0], true),
                entry("a", "a/2.jpg", vec![0.95, 0.05], true),
                entry("b", "b/1.jpg", vec![0.8, 0.2], true),
            ],
        };
        let leave_one_out =
            gallery.rank_identities_excluding(&[1.0, 0.0], Some(Path::new("a/1.jpg")), None);
        assert_eq!(leave_one_out[0].identity, "a");
        assert_eq!(leave_one_out[0].path, PathBuf::from("a/2.jpg"));

        let held_out = gallery.rank_identities_excluding(&[1.0, 0.0], None, Some("a"));
        assert_eq!(held_out.len(), 1);
        assert_eq!(held_out[0].identity, "b");
    }

    #[test]
    fn gate_filters_entries() {
        let entries = vec![
            entry("a", "a/1.jpg", vec![1.0, 0.0], true),
            entry("a", "a/2.jpg", vec![0.0, 1.0], false),
        ];
        assert_eq!(Gallery::from_entries(entries.clone(), true).len(), 1);
        assert_eq!(Gallery::from_entries(entries, false).len(), 2);
    }

    #[test]
    fn enrollment_stats_count_reasons() {
        let mut stats = EnrollmentStats::default();
        stats.rejections.push(EnrollmentRejection {
            path: PathBuf::from("a.jpg"),
            reasons: vec![GateReason::TooSmall, GateReason::Blurry],
            face_px: 45.0,
            iod_px: 15.0,
            detection_score: 0.7,
            blur: 10.0,
            pose_offset: 0.1,
        });
        stats.rejections.push(EnrollmentRejection {
            path: PathBuf::from("b.jpg"),
            reasons: vec![GateReason::TooSmall],
            face_px: 50.0,
            iod_px: 18.0,
            detection_score: 0.9,
            blur: 100.0,
            pose_offset: 0.1,
        });
        let counts = stats.reason_counts();
        assert!(counts.contains(&(GateReason::TooSmall, 2)));
        assert!(counts.contains(&(GateReason::Blurry, 1)));
    }

    #[test]
    fn empty_gallery_ranks_nothing() {
        let gallery = Gallery::new();
        assert!(gallery.is_empty());
        assert!(gallery.rank_images(&[1.0, 0.0]).is_empty());
        assert!(gallery.rank_identities(&[1.0, 0.0]).is_empty());
    }
}
