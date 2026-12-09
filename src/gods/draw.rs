use bevy::prelude::*;

pub fn plugin(_app: &mut App) {}

pub fn camera(camera: &mut EntityCommands) {
    camera.insert(Camera3d::default());
}
