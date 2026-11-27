//! Evaluation metrics: TAR@FAR operating points, confidence intervals, ranks, and bins.

/// A two-sided confidence interval for a proportion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub low: f32,
    pub high: f32,
}

/// Wilson score interval for a binomial proportion at 95% confidence.
///
/// The interval is nominal: verification pairs share images, so the effective
/// sample size is smaller than the pair count. Treat it as a useful guide, not
/// as a strict independence-based bound.
pub fn wilson(successes: usize, trials: usize) -> Interval {
    if trials == 0 {
        return Interval {
            low: 0.0,
            high: 1.0,
        };
    }
    let n = trials as f64;
    let p = successes as f64 / n;
    let z = 1.959_963_984_540_054_f64;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let half = z * ((p * (1.0 - p) / n) + z2 / (4.0 * n * n)).sqrt() / denom;
    Interval {
        low: (center - half).clamp(0.0, 1.0) as f32,
        high: (center + half).clamp(0.0, 1.0) as f32,
    }
}

/// One verification operating point: the TAR achieved at a target FAR.
#[derive(Debug, Clone)]
pub struct OperatingPoint {
    pub far_target: f32,
    pub far_achieved: f32,
    pub tar: f32,
    pub threshold: f32,
    pub genuine_n: usize,
    pub impostor_n: usize,
    pub tar_count: usize,
    pub far_count: usize,
    pub tar_ci: Interval,
    pub far_ci: Interval,
    pub underpowered: bool,
}

fn count_ge(sorted: &[f32], threshold: f32) -> usize {
    let first = sorted.partition_point(|&score| score < threshold);
    sorted.len() - first
}

/// Compute the smallest observed threshold whose empirical FAR is at or below
/// `far_target`, and the TAR at that threshold.
///
/// Returns `None` when either score set is empty or the target is not finite.
/// The underpowered flag is set when fewer than five false accepts are expected
/// at the target (`impostor_n * far_target < 5`).
pub fn tar_at_far(genuine: &[f32], impostor: &[f32], far_target: f32) -> Option<OperatingPoint> {
    if genuine.is_empty() || impostor.is_empty() || !far_target.is_finite() {
        return None;
    }
    let target = far_target.clamp(0.0, 1.0);

    let mut impostor_sorted: Vec<f32> =
        impostor.iter().copied().filter(|s| s.is_finite()).collect();
    impostor_sorted.sort_by(|a, b| a.total_cmp(b));
    if impostor_sorted.is_empty() {
        return None;
    }
    let mut genuine_sorted: Vec<f32> = genuine.iter().copied().filter(|s| s.is_finite()).collect();
    genuine_sorted.sort_by(|a, b| a.total_cmp(b));
    if genuine_sorted.is_empty() {
        return None;
    }

    let mut unique = impostor_sorted.clone();
    unique.dedup();
    let threshold = unique
        .iter()
        .copied()
        .find(|&t| count_ge(&impostor_sorted, t) as f32 / impostor_sorted.len() as f32 <= target)
        .unwrap_or_else(|| impostor_sorted[impostor_sorted.len() - 1] + 1e-6);

    let gen_n = genuine_sorted.len();
    let imp_n = impostor_sorted.len();
    let tar_count = count_ge(&genuine_sorted, threshold);
    let far_count = count_ge(&impostor_sorted, threshold);
    let tar = tar_count as f32 / gen_n as f32;
    let far_achieved = far_count as f32 / imp_n as f32;

    Some(OperatingPoint {
        far_target: target,
        far_achieved,
        tar,
        threshold,
        genuine_n: gen_n,
        impostor_n: imp_n,
        tar_count,
        far_count,
        tar_ci: wilson(tar_count, gen_n),
        far_ci: wilson(far_count, imp_n),
        underpowered: imp_n as f32 * target < 5.0,
    })
}

/// Closed-set rank counts. A rank of 0 means the true identity was not found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RankReport {
    pub probes: usize,
    pub rank1: usize,
    pub rank5: usize,
}

impl RankReport {
    pub fn rank1_rate(&self) -> f32 {
        if self.probes == 0 {
            0.0
        } else {
            self.rank1 as f32 / self.probes as f32
        }
    }

    pub fn rank5_rate(&self) -> f32 {
        if self.probes == 0 {
            0.0
        } else {
            self.rank5 as f32 / self.probes as f32
        }
    }
}

/// Count rank-1 and rank-5 hits from 1-based ranks. Ranks above 5 and 0 do not count.
pub fn rank_report(ranks: &[usize]) -> RankReport {
    let mut report = RankReport {
        probes: ranks.len(),
        ..RankReport::default()
    };
    for &rank in ranks {
        if rank == 1 {
            report.rank1 += 1;
        }
        if (1..=5).contains(&rank) {
            report.rank5 += 1;
        }
    }
    report
}

pub const FACE_PX_BIN_LABELS: [&str; 4] = ["<64", "64-127", "128-255", ">=256"];
pub const SCORE_BIN_LABELS: [&str; 4] = ["<0.70", "0.70-0.79", "0.80-0.89", ">=0.90"];

/// Face-size bin: [0,64), [64,128), [128,256), [256,inf).
pub fn face_px_bin(px: f32) -> usize {
    if !px.is_finite() || px < 64.0 {
        0
    } else if px < 128.0 {
        1
    } else if px < 256.0 {
        2
    } else {
        3
    }
}

/// Detection-score bin: [0,0.7), [0.7,0.8), [0.8,0.9), [0.9,1.0].
pub fn score_bin(score: f32) -> usize {
    if !score.is_finite() || score < 0.7 {
        0
    } else if score < 0.8 {
        1
    } else if score < 0.9 {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_bounds_are_reasonable() {
        let zero = wilson(0, 10);
        assert_eq!(zero.low, 0.0);
        assert!(zero.high > 0.25 && zero.high < 0.32, "{zero:?}");

        let full = wilson(10, 10);
        assert!(full.low > 0.69 && full.low < 0.75, "{full:?}");
        assert_eq!(full.high, 1.0);

        let empty = wilson(0, 0);
        assert_eq!(
            empty,
            Interval {
                low: 0.0,
                high: 1.0
            }
        );
    }

    #[test]
    fn tar_at_far_known_roc() {
        let genuine = [0.9, 0.8, 0.7];
        let impostor: Vec<f32> = (1..=100).map(|i| i as f32 / 200.0).collect();
        let op = tar_at_far(&genuine, &impostor, 0.2).expect("operating point");

        assert!((op.threshold - 0.405).abs() < 1e-5, "{op:?}");
        assert!((op.far_achieved - 0.2).abs() < 1e-5, "{op:?}");
        assert!((op.tar - 1.0).abs() < 1e-6, "{op:?}");
        assert!(!op.underpowered, "{op:?}");
        assert_eq!(op.genuine_n, 3);
        assert_eq!(op.impostor_n, 100);
    }

    #[test]
    fn tar_at_far_zero_target_is_underpowered() {
        let genuine = [0.9, 0.8];
        let impostor: Vec<f32> = (1..=100).map(|i| i as f32 / 200.0).collect();
        let op = tar_at_far(&genuine, &impostor, 0.0).expect("operating point");
        assert!((op.far_achieved - 0.0).abs() < 1e-6);
        assert!(op.threshold > 0.5);
        assert!(op.underpowered);
    }

    #[test]
    fn tar_at_far_requires_both_sets() {
        assert!(tar_at_far(&[], &[0.1], 0.01).is_none());
        assert!(tar_at_far(&[0.9], &[], 0.01).is_none());
        assert!(tar_at_far(&[0.9], &[0.1], f32::NAN).is_none());
    }

    #[test]
    fn rank_report_counts_ties_and_skips() {
        let report = rank_report(&[1, 1, 2, 5, 10, 0]);
        assert_eq!(report.probes, 6);
        assert_eq!(report.rank1, 2);
        assert_eq!(report.rank5, 4);
        assert!((report.rank1_rate() - 2.0 / 6.0).abs() < 1e-6);
        assert_eq!(rank_report(&[]), RankReport::default());
    }

    #[test]
    fn bins_are_half_open() {
        assert_eq!(face_px_bin(63.9), 0);
        assert_eq!(face_px_bin(64.0), 1);
        assert_eq!(face_px_bin(128.0), 2);
        assert_eq!(face_px_bin(256.0), 3);
        assert_eq!(score_bin(0.69), 0);
        assert_eq!(score_bin(0.7), 1);
        assert_eq!(score_bin(0.8), 2);
        assert_eq!(score_bin(0.9), 3);
        assert_eq!(score_bin(1.0), 3);
    }
}
