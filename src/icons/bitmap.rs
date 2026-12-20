/// Straight-alpha (non-premultiplied) BGRA pixel buffer, top-down rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bgra {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Bgra {
    pub fn transparent(width: u32, height: u32) -> Self {
        Self { width, height, data: vec![0; (width * height * 4) as usize] }
    }

    pub fn from_raw(width: u32, height: u32, data: Vec<u8>) -> Option<Self> {
        (data.len() == (width * height * 4) as usize).then_some(Self { width, height, data })
    }

    /// True when every pixel is fully transparent (a failed extraction).
    pub fn is_blank(&self) -> bool {
        self.data.chunks_exact(4).all(|p| p[3] == 0)
    }

    pub fn premultiplied(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        for p in out.chunks_exact_mut(4) {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
        out
    }

    /// Builds a straight-alpha buffer from premultiplied pixels.
    pub fn from_premultiplied(width: u32, height: u32, mut data: Vec<u8>) -> Option<Self> {
        for p in data.chunks_exact_mut(4) {
            let a = u32::from(p[3]);
            if a != 0 && a != 255 {
                for c in &mut p[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Self::from_raw(width, height, data)
    }

    /// Bounding box `(x, y, w, h)` of pixels with any alpha.
    pub fn content_bounds(&self) -> Option<(u32, u32, u32, u32)> {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for (i, p) in self.data.chunks_exact(4).enumerate() {
            if p[3] > 0 {
                let (x, y) = (i as u32 % self.width, i as u32 / self.width);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        (x1 >= x0 && y1 >= y0 && x0 != u32::MAX).then(|| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }

    pub fn crop(&self, x: u32, y: u32, w: u32, h: u32) -> Bgra {
        let mut out = Bgra::transparent(w, h);
        for row in 0..h {
            let s = (((y + row) * self.width + x) * 4) as usize;
            let d = (row * w * 4) as usize;
            out.data[d..d + (w * 4) as usize].copy_from_slice(&self.data[s..s + (w * 4) as usize]);
        }
        out
    }

    /// Source-over blend of `src` onto this buffer at (x, y); out-of-range parts are clipped.
    pub fn blend(&mut self, src: &Bgra, x: u32, y: u32) {
        for sy in 0..src.height.min(self.height.saturating_sub(y)) {
            for sx in 0..src.width.min(self.width.saturating_sub(x)) {
                let s = ((sy * src.width + sx) * 4) as usize;
                let d = (((y + sy) * self.width + x + sx) * 4) as usize;
                blend_pixel(&mut self.data[d..d + 4], &src.data[s..s + 4]);
            }
        }
    }
}

fn blend_pixel(dst: &mut [u8], src: &[u8]) {
    let (sa, da) = (f32::from(src[3]) / 255.0, f32::from(dst[3]) / 255.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        let c = (f32::from(src[i]) * sa + f32::from(dst[i]) * da * (1.0 - sa)) / out_a;
        dst[i] = c.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round() as u8;
}

/// Size that fits `(w, h)` into a `target` square keeping aspect ratio (never zero).
pub fn fit_size(w: u32, h: u32, target: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (target, target);
    }
    let scale = f64::from(target) / f64::from(w.max(h));
    let fw = ((f64::from(w) * scale).round() as u32).clamp(1, target);
    let fh = ((f64::from(h) * scale).round() as u32).clamp(1, target);
    (fw, fh)
}
