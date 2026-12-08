pub mod chip_layout;
pub mod die_stack;
pub mod quantum_viz;

use crate::app_state::{EdaState, UiState};
use bevy::prelude::*;

pub fn sync_scene_mode_system(mut eda: ResMut<EdaState>, mut ui_state: ResMut<UiState>) {
    if let Some(mode) = eda.requested_scene_3d.take() {
        ui_state.scene_3d_mode = mode;
    }
}
