use bevy::prelude::*;

use crate::app::CustomHud;

pub const EXTRA_CONTROLS: &[&str] = &[
    "Wheel: zoom   Drag: orbit   Middle or Shift+Drag: pan",
    "Right-Drag: free-fly (WASD / Q E / Shift)",
    "Click / F / [ ]: follow spire   Z: reset view",
];

pub fn plugin(app: &mut App) {
    app.insert_resource(CustomHud {
        extra_controls: EXTRA_CONTROLS,
    });
}
