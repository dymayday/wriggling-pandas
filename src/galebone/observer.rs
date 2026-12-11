use bevy::prelude::*;

use crate::galebone::scene::Observer;
use crate::observer::input_plugin;

pub fn plugin(app: &mut App) {
    input_plugin(app);
    app.init_resource::<Observer>();
}
