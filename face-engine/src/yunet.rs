//! YuNet face detector (OpenCV Zoo, Apache-2.0), run through tract.
//!
//! Input : 1x3x640x640 f32, BGR, raw 0..255
//! Output: per stride 8/16/32 -> cls, obj, bbox(4), kps(10)

use image::RgbImage;
use std::sync::Arc;
use tract_onnx::prelude::*;

pub const INPUT: usize = 640;
const STRIDES: [usize; 3] = [8, 16, 32];

pub struct Detection {
    pub score: f32,
    pub rect: [f32; 4], // x1, y1, x2, y2 in original image coordinates
    pub landmarks: [[f32; 2]; 5],
}

type Plan = TypedRunnableModel;

pub struct Detector {
    plan: Arc<Plan>,
    pub score_threshold: f32,
    pub nms_threshold: f32,
}

impl Detector {
    pub fn load(path: &str) -> TractResult<Detector> {
        if let Err(e) = crate::integrity::verify(path, crate::integrity::YUNET_SHA256) {
            return Err(anyhow::anyhow!("{e}"));
        }
        let plan = tract_onnx::onnx()
            .model_for_path(path)?
            .into_optimized()?
            .into_runnable()?;
        Ok(Detector {
            plan,
            score_threshold: 0.6,
            nms_threshold: 0.3,
        })
    }

    pub fn detect(&self, image: &RgbImage) -> TractResult<Vec<Detection>> {
        let (w, h) = (image.width() as f32, image.height() as f32);

        // Resize to the model's fixed input, preserving nothing (YuNet maps back
        // by scale factor, so aspect ratio is handled by the coordinates).
        let resized = image::imageops::resize(
            image,
            INPUT as u32,
            INPUT as u32,
            image::imageops::FilterType::Triangle,
        );

        let mut input = tract_ndarray::Array4::<f32>::zeros((1, 3, INPUT, INPUT));
        for (x, y, px) in resized.enumerate_pixels() {
            let [r, g, b] = px.0;
            input[[0, 0, y as usize, x as usize]] = b as f32;
            input[[0, 1, y as usize, x as usize]] = g as f32;
            input[[0, 2, y as usize, x as usize]] = r as f32;
        }

        let input: Tensor = input.into();
        let outputs = self.plan.run(tvec!(input.into()))?;
        let mut raw = Vec::new();

        for (level, stride) in STRIDES.iter().enumerate() {
            let grid = INPUT / stride;
            let cls = outputs[level].to_plain_array_view::<f32>()?;
            let obj = outputs[3 + level].to_plain_array_view::<f32>()?;
            let bbox = outputs[6 + level].to_plain_array_view::<f32>()?;
            let kps = outputs[9 + level].to_plain_array_view::<f32>()?;

            for r in 0..grid {
                for c in 0..grid {
                    let i = r * grid + c;
                    let score = cls[[0, i, 0]] * obj[[0, i, 0]];
                    if score < self.score_threshold {
                        continue;
                    }
                    let cx = (c as f32 + bbox[[0, i, 0]]) * *stride as f32;
                    let cy = (r as f32 + bbox[[0, i, 1]]) * *stride as f32;
                    let bw = bbox[[0, i, 2]].exp() * *stride as f32;
                    let bh = bbox[[0, i, 3]].exp() * *stride as f32;

                    let sx = w / INPUT as f32;
                    let sy = h / INPUT as f32;
                    let mut landmarks = [[0.0f32; 2]; 5];
                    for k in 0..5 {
                        landmarks[k][0] = (c as f32 + kps[[0, i, 2 * k]]) * *stride as f32 * sx;
                        landmarks[k][1] = (r as f32 + kps[[0, i, 2 * k + 1]]) * *stride as f32 * sy;
                    }

                    raw.push(Detection {
                        score,
                        rect: [
                            (cx - bw / 2.0) * sx,
                            (cy - bh / 2.0) * sy,
                            (cx + bw / 2.0) * sx,
                            (cy + bh / 2.0) * sy,
                        ],
                        landmarks,
                    });
                }
            }
        }

        Ok(nms(raw, self.nms_threshold))
    }
}

fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let x1 = a[0].max(b[0]);
    let y1 = a[1].max(b[1]);
    let x2 = a[2].min(b[2]);
    let y2 = a[3].min(b[3]);
    let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let area_a = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let area_b = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
    let union = area_a + area_b - inter;
    if union <= 0.0 {
        0.0
    } else {
        inter / union
    }
}

fn nms(mut dets: Vec<Detection>, threshold: f32) -> Vec<Detection> {
    dets.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut keep: Vec<Detection> = Vec::new();
    'outer: for d in dets {
        for k in &keep {
            if iou(&d.rect, &k.rect) > threshold {
                continue 'outer;
            }
        }
        keep.push(d);
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn det(score: f32, rect: [f32; 4]) -> Detection {
        Detection {
            score,
            rect,
            landmarks: [[0.0; 2]; 5],
        }
    }

    #[test]
    fn iou_basics() {
        let a = [0.0, 0.0, 10.0, 10.0];
        assert!((iou(&a, &a) - 1.0).abs() < 1e-6);
        assert_eq!(iou(&a, &[20.0, 20.0, 30.0, 30.0]), 0.0);
        // Half-overlap: intersection 50, union 150.
        assert!((iou(&a, &[5.0, 0.0, 15.0, 10.0]) - 50.0 / 150.0).abs() < 1e-6);
    }

    #[test]
    fn nms_keeps_best_of_overlapping() {
        let kept = nms(
            vec![
                det(0.7, [0.0, 0.0, 10.0, 10.0]),
                det(0.9, [1.0, 1.0, 11.0, 11.0]),
            ],
            0.3,
        );
        assert_eq!(kept.len(), 1);
        assert!((kept[0].score - 0.9).abs() < 1e-6);
    }

    #[test]
    fn nms_keeps_disjoint() {
        let kept = nms(
            vec![
                det(0.8, [0.0, 0.0, 10.0, 10.0]),
                det(0.7, [50.0, 50.0, 60.0, 60.0]),
            ],
            0.3,
        );
        assert_eq!(kept.len(), 2);
    }
}
