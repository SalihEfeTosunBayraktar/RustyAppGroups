//! Easing curves and timelines of the popup animations (pure; time in ms).

/// Exponential ease-out used by the slide-in (`1 - 2^(-10 t)`, exact 1 at the end).
pub fn expo_out(t: f64) -> f64 {
    if t >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * t.max(0.0)) }
}

/// Circular ease-in used by the slide-out.
pub fn circ_in(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t * t).sqrt()
}

/// Circular ease-out used by the content translate.
pub fn circ_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    (1.0 - t * t).sqrt()
}

/// Frame count for `duration_ms` at one frame per `interval_ms` (at least 1).
pub fn steps(duration_ms: u32, interval_ms: u32) -> u32 {
    (duration_ms / interval_ms.max(1)).max(1)
}

/// Window positions for each frame from `start` to `end`; the last frame is exactly `end`.
pub fn slide_frames(start: (i32, i32), end: (i32, i32), steps: u32, ease: fn(f64) -> f64) -> Vec<(i32, i32)> {
    (1..=steps)
        .map(|i| {
            if i == steps {
                return end;
            }
            let e = ease(f64::from(i) / f64::from(steps));
            let lerp = |a: i32, b: i32| (f64::from(a) + f64::from(b - a) * e).round() as i32;
            (lerp(start.0, end.0), lerp(start.1, end.1))
        })
        .collect()
}

/// Content entrance: linear fade plus a circ-out translate toward zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentAnim {
    pub fade_ms: u32,
    pub translate_ms: u32,
    pub horizontal: bool,
    pub from: f32,
}

/// Content state at one moment: opacity and translation in DIPs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContentFrame {
    pub opacity: f32,
    pub dx: f32,
    pub dy: f32,
}

impl ContentFrame {
    pub const REST: Self = Self { opacity: 1.0, dx: 0.0, dy: 0.0 };
}

impl ContentAnim {
    pub fn at(&self, elapsed_ms: f64) -> ContentFrame {
        let fade = (elapsed_ms / f64::from(self.fade_ms.max(1))).clamp(0.0, 1.0) as f32;
        let travel = self.from * (1.0 - circ_out(elapsed_ms / f64::from(self.translate_ms.max(1))) as f32);
        let (dx, dy) = if self.horizontal { (travel, 0.0) } else { (0.0, travel) };
        ContentFrame { opacity: fade, dx, dy }
    }

    pub fn duration_ms(&self) -> u32 {
        self.fade_ms.max(self.translate_ms)
    }
}

/// Content opacity `elapsed_ms` into a fade-out lasting `fade_ms` (1 at the start, 0 at the end).
pub fn fade_out(elapsed_ms: f64, fade_ms: u32) -> f32 {
    1.0 - (elapsed_ms / f64::from(fade_ms.max(1))).clamp(0.0, 1.0) as f32
}

/// Opacity of an icon that arrived `elapsed_ms` ago and fades in over `fade_ms`.
pub fn reveal(elapsed_ms: f64, fade_ms: u32) -> f32 {
    (elapsed_ms / f64::from(fade_ms.max(1))).clamp(0.0, 1.0) as f32
}
