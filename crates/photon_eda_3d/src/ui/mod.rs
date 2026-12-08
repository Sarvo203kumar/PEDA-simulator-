pub mod coverage;
pub mod hierarchy;
pub mod klayout_2d;
pub mod menu_bar;
pub mod properties;
pub mod theme;
pub mod transcript;
pub mod waveform;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// Returns false while the primary OS window is minimized or below safe drawable bounds
/// so neither egui nor Bevy Camera viewports issue out-of-bounds scissor rects.
pub fn primary_window_ready(windows: &Query<&Window, With<PrimaryWindow>>) -> bool {
    windows
        .get_single()
        .map(|w| w.physical_width() >= 16 && w.physical_height() >= 16)
        .unwrap_or(false)
}

