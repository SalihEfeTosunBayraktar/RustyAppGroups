//! Hue / saturation / value math of the color picker (all components 0..=1).

use crate::config::RgbaColor;

const SECTORS: f32 = 6.0;
const CHANNEL_MAX: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

impl Hsv {
    pub fn from_rgb(c: RgbaColor) -> Self {
        let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
        let d = max - min;
        let sector = if d == 0.0 {
            0.0
        } else if max == c.r {
            ((c.g - c.b) / d).rem_euclid(SECTORS)
        } else if max == c.g {
            (c.b - c.r) / d + 2.0
        } else {
            (c.r - c.g) / d + 4.0
        };
        Self { h: sector / SECTORS, s: if max == 0.0 { 0.0 } else { d / max }, v: max }
    }

    pub fn to_rgb(self) -> RgbaColor {
        let channel = |n: f32| {
            let k = (n + self.h * SECTORS).rem_euclid(SECTORS);
            self.v - self.v * self.s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        RgbaColor { r: channel(5.0), g: channel(3.0), b: channel(1.0), a: 1.0 }
    }

    /// The fully saturated color of this hue.
    pub fn pure(self) -> RgbaColor {
        Self { h: self.h, s: 1.0, v: 1.0 }.to_rgb()
    }

    pub fn to_hex(self) -> String {
        let c = self.to_rgb();
        let byte = |v: f32| (v * CHANNEL_MAX).round() as u8;
        format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors_survive_the_round_trip() {
        for hex in ["#FF0000", "#00FF00", "#0000FF", "#5B8DEF", "#E09A3E", "#7B8794", "#000000", "#FFFFFF", "#FF00FE"] {
            assert_eq!(Hsv::from_rgb(RgbaColor::from_hex(hex).unwrap()).to_hex(), hex);
        }
    }

    #[test]
    fn hue_wraps_back_to_red() {
        assert_eq!(Hsv { h: 1.0, s: 1.0, v: 1.0 }.to_hex(), "#FF0000");
    }
}
