use bevy::prelude::*;

pub fn plugin(_app: &mut App) {}

/// The camera over the platform, whose centre is the 3D origin.
pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Transform::from_xyz(0.0, 450.0, 450.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
