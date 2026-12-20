use super::bitmap::Bgra;
use crate::config::IconConfig;

/// Luma copy of `src` with the configured weights; alpha is kept.
pub fn grayscale(src: &Bgra, cfg: &IconConfig) -> Bgra {
    let mut out = src.clone();
    for p in out.data.chunks_exact_mut(4) {
        let luma = f32::from(p[2]) * cfg.gray_r + f32::from(p[1]) * cfg.gray_g + f32::from(p[0]) * cfg.gray_b;
        let v = luma.round().clamp(0.0, 255.0) as u8;
        p[..3].fill(v);
    }
    out
}
