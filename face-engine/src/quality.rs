//! Face quality assessment and enrollment gating.

use image::RgbImage;
use std::env;

use crate::sface;
use crate::yunet::Detection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GateReason {
    TooSmall,
    LowDetectionScore,
    Blurry,
    OffPose,
}

impl GateReason {
    pub fn as_str(self) -> &'static str {
        match self {
            GateReason::TooSmall => "too_small",
            GateReason::LowDetectionScore => "low_detection_score",
            GateReason::Blurry => "blurry",
            GateReason::OffPose => "off_pose",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualityThresholds {
    pub min_face_px: f32,
    pub min_detection_score: f32,
    pub min_blur: f32,
    pub max_pose_offset: f32,
}

impl Default for QualityThresholds {
    fn default() -> Self {
        Self {
            min_face_px: 80.0,
            min_detection_score: 0.80,
            min_blur: 50.0,
            max_pose_offset: 0.25,
        }
    }
}

impl QualityThresholds {
    pub fn validate(&self) -> Result<(), String> {
        if !self.min_face_px.is_finite() || self.min_face_px <= 0.0 {
            return Err(format!(
                "FACE_ENGINE_MIN_FACE_PX must be a positive number, got {}",
                self.min_face_px
            ));
        }
        if !self.min_detection_score.is_finite() || !(0.0..=1.0).contains(&self.min_detection_score) {
            return Err(format!(
                "FACE_ENGINE_MIN_SCORE must be in [0, 1], got {}",
                self.min_detection_score
            ));
        }
        if !self.min_blur.is_finite() || self.min_blur < 0.0 {
            return Err(format!(
                "FACE_ENGINE_MIN_BLUR must be zero or greater, got {}",
                self.min_blur
            ));
        }
        if !self.max_pose_offset.is_finite() || !(0.0..=1.0).contains(&self.max_pose_offset) {
            return Err(format!(
                "FACE_ENGINE_MAX_POSE must be in [0, 1], got {}",
                self.max_pose_offset
            ));
        }
        Ok(())
    }

    /// Defaults with optional `FACE_ENGINE_*` overrides, following the existing
    /// `FACE_ENGINE_THRESHOLD` pattern.
    pub fn from_env() -> Result<Self, String> {
        let mut thresholds = Self::default();
        if let Some(value) = parse_env("FACE_ENGINE_MIN_FACE_PX")? {
            thresholds.min_face_px = value;
        }
        if let Some(value) = parse_env("FACE_ENGINE_MIN_SCORE")? {
            thresholds.min_detection_score = value;
        }
        if let Some(value) = parse_env("FACE_ENGINE_MIN_BLUR")? {
            thresholds.min_blur = value;
        }
        if let Some(value) = parse_env("FACE_ENGINE_MAX_POSE")? {
            thresholds.max_pose_offset = value;
        }
        thresholds.validate()?;
        Ok(thresholds)
    }
}

fn parse_env(name: &str) -> Result<Option<f32>, String> {
    match env::var(name) {
        Ok(value) => value
            .parse::<f32>()
            .map(Some)
            .map_err(|_| format!("{name}: not a number: {value:?}")),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(env::VarError::NotUnicode(_)) => Err(format!("{name}: not valid UTF-8")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateDecision {
    pub accepted: bool,
    pub reasons: Vec<GateReason>,
}

impl GateDecision {
    pub fn reason_labels(&self) -> String {
        self.reasons
            .iter()
            .map(|reason| reason.as_str())
            .collect::<Vec<_>>()
            .join(",")
    }
}

#[derive(Debug, Clone)]
pub struct Quality {
    pub face_px: f32,
    pub iod_px: f32,
    pub detection_score: f32,
    pub blur: f32,
    pub pose_offset: f32,
    pub gate: GateDecision,
}

impl Quality {
    pub fn gate_label(&self) -> &'static str {
        if self.gate.accepted {
            "accept"
        } else {
            "reject"
        }
    }
}

/// Assess a detected face. The blur score is computed on the aligned 112x112
/// crop, so it describes the recognition input rather than the raw box.
pub fn assess(
    image: &RgbImage,
    detection: &Detection,
    thresholds: &QualityThresholds,
) -> Quality {
    let face_px = (detection.rect[2] - detection.rect[0])
        .max(detection.rect[3] - detection.rect[1])
        .max(0.0);

    let [eye_a, eye_b] = [detection.landmarks[0], detection.landmarks[1]];
    let iod_px = ((eye_a[0] - eye_b[0]).powi(2) + (eye_a[1] - eye_b[1]).powi(2)).sqrt();
    let pose_offset = if iod_px <= 1e-6 {
        1.0
    } else {
        let eye_mid_x = (eye_a[0] + eye_b[0]) / 2.0;
        ((detection.landmarks[2][0] - eye_mid_x).abs() / iod_px).clamp(0.0, 1.0)
    };

    let crop = sface::align_pub(image, &detection.landmarks);
    let blur = blur_score(&crop);

    let mut reasons = Vec::new();
    if !face_px.is_finite() || face_px < thresholds.min_face_px {
        reasons.push(GateReason::TooSmall);
    }
    if !detection.score.is_finite() || detection.score < thresholds.min_detection_score {
        reasons.push(GateReason::LowDetectionScore);
    }
    if !blur.is_finite() || blur < thresholds.min_blur {
        reasons.push(GateReason::Blurry);
    }
    if pose_offset > thresholds.max_pose_offset {
        reasons.push(GateReason::OffPose);
    }

    Quality {
        face_px,
        iod_px,
        detection_score: detection.score,
        blur,
        pose_offset,
        gate: GateDecision {
            accepted: reasons.is_empty(),
            reasons,
        },
    }
}

/// Variance of the Laplacian response over the luma of the crop.
fn blur_score(crop: &RgbImage) -> f32 {
    let width = crop.width() as usize;
    let height = crop.height() as usize;
    if width < 3 || height < 3 {
        return 0.0;
    }
    let luma: Vec<f32> = crop
        .pixels()
        .map(|pixel| {
            let [r, g, b] = pixel.0;
            0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
        })
        .collect();

    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    let mut count = 0.0f64;
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let i = y * width + x;
            let laplacian =
                luma[i - width] + luma[i + width] + luma[i - 1] + luma[i + 1] - 4.0 * luma[i];
            let value = laplacian as f64;
            sum += value;
            sum2 += value * value;
            count += 1.0;
        }
    }
    let mean = sum / count;
    ((sum2 / count) - mean * mean).max(0.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn detection(rect: [f32; 4], score: f32, landmarks: [[f32; 2]; 5]) -> Detection {
        Detection {
            score,
            rect,
            landmarks,
        }
    }

    fn frontal() -> [[f32; 2]; 5] {
        [
            [40.0, 50.0],
            [60.0, 50.0],
            [50.0, 60.0],
            [42.0, 70.0],
            [58.0, 70.0],
        ]
    }

    fn textured() -> RgbImage {
        let mut image = RgbImage::new(112, 112);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let value = if (x / 4 + y / 4) % 2 == 0 { 0 } else { 255 };
            *pixel = Rgb([value, value, value]);
        }
        image
    }

    fn permissive() -> QualityThresholds {
        QualityThresholds {
            min_face_px: 1.0,
            min_detection_score: 0.0,
            min_blur: 0.0,
            max_pose_offset: 1.0,
        }
    }

    #[test]
    fn computes_face_size_and_iod() {
        let image = textured();
        let det = detection([10.0, 10.0, 110.0, 210.0], 0.9, frontal());
        let quality = assess(&image, &det, &permissive());
        assert!((quality.face_px - 200.0).abs() < 1e-6);
        assert!((quality.iod_px - 20.0).abs() < 1e-6);
        assert!(quality.gate.accepted, "{quality:?}");
    }

    #[test]
    fn flat_crop_is_blurry_and_textured_is_not() {
        let thresholds = QualityThresholds {
            min_blur: 1.0,
            ..permissive()
        };
        let det = detection([0.0, 0.0, 112.0, 112.0], 1.0, frontal());

        let flat = RgbImage::from_pixel(112, 112, Rgb([128, 128, 128]));
        let flat_quality = assess(&flat, &det, &thresholds);
        assert!(flat_quality.blur < 1.0, "{flat_quality:?}");
        assert!(flat_quality
            .gate
            .reasons
            .contains(&GateReason::Blurry));

        let textured_quality = assess(&textured(), &det, &thresholds);
        assert!(textured_quality.blur > 1.0, "{textured_quality:?}");
        assert!(!textured_quality
            .gate
            .reasons
            .contains(&GateReason::Blurry));
    }

    #[test]
    fn pose_offset_is_zero_frontal_and_high_shifted() {
        let image = textured();
        let frontal_quality = assess(&image, &detection([0.0, 0.0, 112.0, 112.0], 1.0, frontal()), &permissive());
        assert!(frontal_quality.pose_offset.abs() < 1e-6);

        let mut shifted = frontal();
        shifted[2][0] = 70.0;
        let shifted_quality = assess(
            &image,
            &detection([0.0, 0.0, 112.0, 112.0], 1.0, shifted),
            &permissive(),
        );
        assert!((shifted_quality.pose_offset - 1.0).abs() < 1e-6);
    }

    #[test]
    fn zero_iod_is_off_pose() {
        let image = textured();
        let mut landmarks = frontal();
        landmarks[1] = landmarks[0];
        let thresholds = QualityThresholds {
            max_pose_offset: 0.25,
            ..permissive()
        };
        let quality = assess(
            &image,
            &detection([0.0, 0.0, 112.0, 112.0], 1.0, landmarks),
            &thresholds,
        );
        assert_eq!(quality.pose_offset, 1.0);
        assert!(quality.gate.reasons.contains(&GateReason::OffPose));
    }

    #[test]
    fn reports_all_failing_reasons() {
        let flat = RgbImage::from_pixel(112, 112, Rgb([128, 128, 128]));
        let mut landmarks = frontal();
        landmarks[2][0] = 70.0;
        let det = detection([0.0, 0.0, 20.0, 20.0], 0.5, landmarks);
        let quality = assess(&flat, &det, &QualityThresholds::default());
        assert!(!quality.gate.accepted);
        assert!(quality.gate.reasons.contains(&GateReason::TooSmall));
        assert!(quality
            .gate
            .reasons
            .contains(&GateReason::LowDetectionScore));
        assert!(quality.gate.reasons.contains(&GateReason::Blurry));
        assert!(quality.gate.reasons.contains(&GateReason::OffPose));
    }

    #[test]
    fn rejects_invalid_thresholds() {
        let mut thresholds = QualityThresholds::default();
        thresholds.min_face_px = 0.0;
        assert!(thresholds.validate().is_err());

        thresholds = QualityThresholds::default();
        thresholds.min_detection_score = 1.5;
        assert!(thresholds.validate().is_err());

        thresholds = QualityThresholds::default();
        thresholds.min_blur = -1.0;
        assert!(thresholds.validate().is_err());

        thresholds = QualityThresholds::default();
        thresholds.max_pose_offset = 2.0;
        assert!(thresholds.validate().is_err());
    }
}
