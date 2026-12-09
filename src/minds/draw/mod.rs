use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use self::space::{ABYSS, EYE, FAR, FIELD_OF_VIEW, FOG_END, FOG_START, NEAR};

mod effects;
mod layout;
mod rings;
#[cfg(test)]
pub(super) mod samples;
mod space;
mod strokes;

/// The `minds` mode's look, in 3D.
pub fn plugin(_app: &mut App) {}

/// The camera in front of the box, a little above its middle, looking at its centre. It never
/// moves, and it glows: bright colours bloom and fade to white, and the distance dims them into
/// the dark.
pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            near: NEAR,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(Vec3::ZERO, Vec3::Y),
        Hdr,
        Bloom::NATURAL,
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        DistanceFog {
            color: ABYSS,
            falloff: FogFalloff::Linear {
                start: FOG_START,
                end: FOG_END,
            },
            ..default()
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_glows() {
        let mut world = bevy::ecs::world::World::new();
        let entity = world.spawn_empty().id();
        camera(&mut world.commands().entity(entity));
        world.flush();

        assert!(world.get::<Camera3d>(entity).is_some());
        assert!(world.get::<Hdr>(entity).is_some());
        assert!(world.get::<Bloom>(entity).is_some());
        assert!(world.get::<DistanceFog>(entity).is_some());
        assert!(world.get::<Msaa>(entity).is_none());
        assert_eq!(
            world.get::<Tonemapping>(entity),
            Some(&Tonemapping::TonyMcMapface)
        );
        assert_eq!(
            world.get::<DebandDither>(entity),
            Some(&DebandDither::Enabled)
        );
        let Some(Projection::Perspective(optics)) = world.get::<Projection>(entity) else {
            panic!("the camera has no perspective");
        };
        assert_eq!(
            (optics.fov, optics.near, optics.far),
            (FIELD_OF_VIEW, NEAR, FAR)
        );
        assert_eq!(optics.near_clip_plane, Vec4::new(0.0, 0.0, -1.0, -NEAR));
        let view = world.get::<Transform>(entity).unwrap();
        assert_eq!(view.translation, EYE);
        assert!((view.rotation * Vec3::NEG_Z).distance(-EYE.normalize()) < 1e-6);
    }
}
