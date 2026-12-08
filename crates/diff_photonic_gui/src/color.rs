//! RGBA Colors & Perceptual Scientific Colormaps (Inferno, Viridis, Coolwarm).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const BLACK: Self = Self::new(0, 0, 0, 255);
    pub const WHITE: Self = Self::new(237, 242, 247, 255);      // #EDF2F7 text/primary
    pub const RED: Self = Self::new(248, 113, 113, 255);        // #F87171 status/fail
    pub const GREEN: Self = Self::new(52, 211, 153, 255);       // #34D399 status/pass
    pub const BLUE: Self = Self::new(59, 130, 246, 255);        // #3B82F6 accent/blue
    pub const CYAN: Self = Self::new(34, 211, 238, 255);        // #22D3EE accent/cyan
    pub const YELLOW: Self = Self::new(251, 191, 36, 255);      // #FBBF24 status/warn
    pub const VIOLET: Self = Self::new(167, 139, 250, 255);     // #A78BFA status/quantum
    pub const GRAY: Self = Self::new(148, 163, 184, 255);       // #94A3B8 text/secondary
    pub const DARK_BG: Self = Self::new(10, 13, 20, 255);       // #0A0D14 bg/canvas
    pub const PANEL_BG: Self = Self::new(17, 22, 34, 255);      // #111622 bg/panel
    pub const ELEVATED_BG: Self = Self::new(24, 31, 46, 255);   // #181F2E bg/elevated
    pub const SELECTED_BG: Self = Self::new(22, 50, 79, 255);   // #16324F bg/selected
    pub const GRID_LINE: Self = Self::new(31, 40, 59, 255);     // #1F283B border/subtle
    pub const STRONG_BORDER: Self = Self::new(46, 59, 86, 255); // #2E3B56 border/strong

    /// Linear interpolation between two colors.
    pub fn lerp(c1: Self, c2: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let r = (c1.r as f64 * (1.0 - t) + c2.r as f64 * t).round() as u8;
        let g = (c1.g as f64 * (1.0 - t) + c2.g as f64 * t).round() as u8;
        let b = (c1.b as f64 * (1.0 - t) + c2.b as f64 * t).round() as u8;
        let a = (c1.a as f64 * (1.0 - t) + c2.a as f64 * t).round() as u8;
        Self::new(r, g, b, a)
    }

    /// Inferno scientific colormap for optical field intensity:
    /// Maps normalized scalar $v \in [0.0, 1.0]$ to [Black -> Dark Purple -> Red -> Orange -> Yellow].
    pub fn inferno(v: f64) -> Self {
        let v = v.clamp(0.0, 1.0);
        if v < 0.25 {
            let t = v / 0.25;
            Self::lerp(Self::new(0, 0, 4, 255), Self::new(87, 16, 110, 255), t)
        } else if v < 0.50 {
            let t = (v - 0.25) / 0.25;
            Self::lerp(Self::new(87, 16, 110, 255), Self::new(187, 55, 84, 255), t)
        } else if v < 0.75 {
            let t = (v - 0.50) / 0.25;
            Self::lerp(Self::new(187, 55, 84, 255), Self::new(249, 142, 9, 255), t)
        } else {
            let t = (v - 0.75) / 0.25;
            Self::lerp(Self::new(249, 142, 9, 255), Self::new(252, 255, 164, 255), t)
        }
    }

    /// Viridis scientific colormap.
    pub fn viridis(v: f64) -> Self {
        let v = v.clamp(0.0, 1.0);
        if v < 0.33 {
            let t = v / 0.33;
            Self::lerp(Self::new(68, 1, 84, 255), Self::new(49, 104, 142, 255), t)
        } else if v < 0.66 {
            let t = (v - 0.33) / 0.33;
            Self::lerp(Self::new(49, 104, 142, 255), Self::new(53, 183, 121, 255), t)
        } else {
            let t = (v - 0.66) / 0.34;
            Self::lerp(Self::new(53, 183, 121, 255), Self::new(253, 231, 37, 255), t)
        }
    }

    /// Diverging Coolwarm colormap for signed distributions like Wigner quasi-probability:
    /// Maps normalized scalar $v \in [0.0, 1.0]$ with 0.5 as zero.
    /// v < 0.5: Cyan/Blue (negative quasi-probability)
    /// v = 0.5: Dark gray (zero)
    /// v > 0.5: Red/Yellow (positive probability)
    pub fn coolwarm(v: f64) -> Self {
        let v = v.clamp(0.0, 1.0);
        if v < 0.5 {
            let t = v / 0.5;
            Self::lerp(Self::new(30, 140, 255, 255), Self::new(24, 26, 32, 255), t)
        } else {
            let t = (v - 0.5) / 0.5;
            Self::lerp(Self::new(24, 26, 32, 255), Self::new(255, 60, 40, 255), t)
        }
    }
}
