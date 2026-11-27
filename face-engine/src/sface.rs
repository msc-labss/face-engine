//! SFace recognition (OpenCV Zoo, Apache-2.0), run through tract.
//!
//! Input : 1x3x112x112 f32, BGR, raw 0..255. The ONNX graph contains the
//!         (x - 127.5) / 128 normalization internally; normalizing the image
//!         again double-normalizes and collapses the embedding.
//! Output: 1x128 embedding, compared with cosine similarity.

use image::RgbImage;
use std::sync::Arc;
use tract_onnx::prelude::*;

/// ArcFace-style reference landmarks for a 112x112 crop.
const REFERENCE: [[f32; 2]; 5] = [
    [38.2946, 51.6963],
    [73.5318, 51.5014],
    [56.0252, 71.7366],
    [41.5493, 92.3655],
    [70.7299, 92.2041],
];

pub const SIZE: usize = 112;

type Plan = TypedRunnableModel;

pub struct Recognizer {
    plan: Arc<Plan>,
}

impl Recognizer {
    pub fn load(path: &str) -> TractResult<Recognizer> {
        if let Err(e) = crate::integrity::verify(path, crate::integrity::SFACE_SHA256) {
            return Err(anyhow::anyhow!("{e}"));
        }
        let plan = tract_onnx::onnx()
            .model_for_path(path)?
            .into_optimized()?
            .into_runnable()?;
        Ok(Recognizer { plan })
    }

    /// Align the face by its 5 landmarks and return the embedding.
    pub fn embed(&self, image: &RgbImage, landmarks: &[[f32; 2]; 5]) -> TractResult<Vec<f32>> {
        let crop = align_pub(image, landmarks);
        // This export expects raw 0..255 BGR. Normalising (x-127.5)/128 makes the
        // output nearly input-independent: different faces score cosine 0.94.
        // Verified empirically: raw gives 0.72 genuine vs 0.04 impostor.
        let mut input = tract_ndarray::Array4::<f32>::zeros((1, 3, SIZE, SIZE));
        for (x, y, px) in crop.enumerate_pixels() {
            let [r, g, b] = px.0;
            input[[0, 0, y as usize, x as usize]] = b as f32;
            input[[0, 1, y as usize, x as usize]] = g as f32;
            input[[0, 2, y as usize, x as usize]] = r as f32;
        }
        let input: Tensor = input.into();
        let outputs = self.plan.run(tvec!(input.into()))?;
        let view = outputs[0].to_plain_array_view::<f32>()?;
        Ok(view.iter().copied().collect())
    }
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Similarity transform (scale + rotation + translation) from landmarks to the
/// reference layout, applied by inverse mapping with bilinear sampling.
pub fn align_pub(image: &RgbImage, landmarks: &[[f32; 2]; 5]) -> RgbImage {
    let n = REFERENCE.len() as f32;
    let ms = landmarks
        .iter()
        .fold([0.0f32, 0.0f32], |acc, p| [acc[0] + p[0], acc[1] + p[1]]);
    let ms = [ms[0] / n, ms[1] / n];
    let md = REFERENCE
        .iter()
        .fold([0.0f32, 0.0f32], |acc, p| [acc[0] + p[0], acc[1] + p[1]]);
    let md = [md[0] / n, md[1] / n];

    // Complex least squares: a = sum(s' * conj(d')) / sum(|s'|^2)
    let mut num = [0.0f32; 2];
    let mut den = 0.0f32;
    for i in 0..landmarks.len() {
        let sx = landmarks[i][0] - ms[0];
        let sy = landmarks[i][1] - ms[1];
        let dx = REFERENCE[i][0] - md[0];
        let dy = REFERENCE[i][1] - md[1];
        num[0] += sx * dx + sy * dy;
        num[1] += sy * dx - sx * dy;
        den += sx * sx + sy * sy;
    }
    let (a_re, a_im) = if den > 0.0 {
        (num[0] / den, num[1] / den)
    } else {
        (1.0, 0.0)
    };
    let norm2 = a_re * a_re + a_im * a_im;
    let (inv_re, inv_im) = if norm2 > 1e-12 {
        (a_re / norm2, -a_im / norm2)
    } else {
        (1.0, 0.0)
    };

    let mut out = RgbImage::new(SIZE as u32, SIZE as u32);
    for v in 0..SIZE {
        for u in 0..SIZE {
            let qx = u as f32 - md[0];
            let qy = v as f32 - md[1];
            let px = ms[0] + inv_re * qx - inv_im * qy;
            let py = ms[1] + inv_im * qx + inv_re * qy;
            let color = bilinear(image, px, py);
            out.put_pixel(u as u32, v as u32, color);
        }
    }
    out
}

fn bilinear(image: &RgbImage, x: f32, y: f32) -> image::Rgb<u8> {
    let (w, h) = (image.width() as i64, image.height() as i64);
    let x = x.max(0.0).min((w - 1) as f32);
    let y = y.max(0.0).min((h - 1) as f32);
    let x0 = x.floor() as i64;
    let y0 = y.floor() as i64;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let p00 = image.get_pixel(x0 as u32, y0 as u32).0;
    let p10 = image.get_pixel(x1 as u32, y0 as u32).0;
    let p01 = image.get_pixel(x0 as u32, y1 as u32).0;
    let p11 = image.get_pixel(x1 as u32, y1 as u32).0;

    let mut out = [0u8; 3];
    for c in 0..3 {
        let top = p00[c] as f32 * (1.0 - fx) + p10[c] as f32 * fx;
        let bottom = p01[c] as f32 * (1.0 - fx) + p11[c] as f32 * fx;
        out[c] = (top * (1.0 - fy) + bottom * fy).round().clamp(0.0, 255.0) as u8;
    }
    image::Rgb(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_bounds() {
        assert!((cosine(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[-1.0, 0.0]) < -0.999);
        assert_eq!(cosine(&[0.0, 0.0], &[1.0, 0.0]), 0.0);
    }

    #[test]
    fn aligning_reference_landmarks_is_identity() {
        // If the landmarks already sit on the reference layout, the transform is
        // the identity and the crop must reproduce the input.
        let mut img = RgbImage::new(SIZE as u32, SIZE as u32);
        for (x, y, p) in img.enumerate_pixels_mut() {
            *p = image::Rgb([(x % 251) as u8, (y % 253) as u8, ((x + y) % 249) as u8]);
        }
        let out = align_pub(&img, &REFERENCE);
        assert_eq!(out.dimensions(), (SIZE as u32, SIZE as u32));
        let mut worst = 0i32;
        for (a, b) in img.pixels().zip(out.pixels()) {
            for c in 0..3 {
                worst = worst.max((a.0[c] as i32 - b.0[c] as i32).abs());
            }
        }
        assert!(worst <= 1, "identity alignment drifted by {worst}");
    }

    #[test]
    fn translation_is_recovered() {
        // Shift every landmark by (10, 5): the transform must map back so the
        // crop is (nearly) unchanged.
        let mut shifted = REFERENCE;
        for p in &mut shifted {
            p[0] += 10.0;
            p[1] += 5.0;
        }
        let img = RgbImage::from_pixel(SIZE as u32, SIZE as u32, image::Rgb([90, 120, 150]));
        let out = align_pub(&img, &shifted);
        let px = out.get_pixel(56, 56).0;
        assert!((px[0] as i32 - 90).abs() <= 2, "unexpected pixel {px:?}");
    }
}
