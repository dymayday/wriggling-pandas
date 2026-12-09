use bevy::prelude::*;

/// The `minds` mode's look, in 3D.
pub fn plugin(_app: &mut App) {}

/// The camera in front of the box, looking at its centre.
pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Transform::from_xyz(0.0, 110.0, 1400.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
