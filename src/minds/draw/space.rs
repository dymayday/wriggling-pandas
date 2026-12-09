use bevy::prelude::*;

use crate::minds::abyss::BOX;

pub(super) const EYE: Vec3 = Vec3::new(0.0, 110.0, 1400.0);
pub(super) const FIELD_OF_VIEW: f32 = 30.0_f32.to_radians();
pub(super) const NEAR: f32 = 0.1;
pub(super) const FAR: f32 = 5000.0;
pub(super) const FOG_START: f32 = 900.0;
pub(super) const FOG_END: f32 = 3000.0;
pub(super) const MAX_ROAM: f32 = 3200.0;
pub(super) const ABYSS: Color = Color::srgb(0.008, 0.045, 0.15);
const NARROWEST_UNOPENED_ASPECT: f32 = 16.0 / 9.0;
const REFERENCE_HEIGHT: f32 = 1440.0;
const REFERENCE_LINE_WIDTHS: [f32; 2] = [2.0, 5.0];
const THINNEST_LINE: f32 = 1.0;

pub(super) fn to_scene(at: Vec3) -> Vec3 {
    at - BOX / 2.0
}

pub(super) fn body_transform(at: Vec3, forward: Vec3, scale: f32) -> Transform {
    Transform::from_translation(to_scene(at))
        .looking_to(forward, Vec3::Y)
        .with_scale(Vec3::splat(scale))
}

pub(super) fn field_of_view(aspect: f32) -> f32 {
    if aspect >= NARROWEST_UNOPENED_ASPECT {
        FIELD_OF_VIEW
    } else {
        2.0 * ((FIELD_OF_VIEW / 2.0).tan() * NARROWEST_UNOPENED_ASPECT / aspect).atan()
    }
}

pub(super) fn light_left(distance: f32) -> f32 {
    ((FOG_END - distance) / (FOG_END - FOG_START)).clamp(0.0, 1.0)
}

pub(super) fn light_from(eye: Vec3, scene: Vec3) -> f32 {
    light_left(eye.distance(scene))
}

#[cfg(test)]
pub(super) fn light_at(scene: Vec3) -> f32 {
    light_from(EYE, scene)
}

pub(super) fn usable(size: Option<UVec2>) -> Option<UVec2> {
    size.filter(|size| size.x > 0 && size.y > 0)
}

pub(super) fn lens(target: Option<UVec2>) -> f32 {
    target.map_or(FIELD_OF_VIEW, |size| {
        field_of_view(size.x as f32 / size.y as f32)
    })
}

pub(super) fn line_widths(target: Option<UVec2>) -> [f32; 2] {
    let height = target.map_or(REFERENCE_HEIGHT, |size| size.y as f32);
    REFERENCE_LINE_WIDTHS.map(|width| (width * height / REFERENCE_HEIGHT).max(THINNEST_LINE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::abyss::{BOX, MAX_PITCH, frame};
    use bevy::camera::CameraProjection;

    fn corners() -> Vec<Vec3> {
        (0..8)
            .map(|i| {
                let pick = |bit: usize, side: f32| if i >> bit & 1 == 1 { side } else { 0.0 };
                to_scene(Vec3::new(pick(0, BOX.x), pick(1, BOX.y), pick(2, BOX.z)))
            })
            .collect()
    }

    fn spawned_camera() -> (bevy::ecs::world::World, Entity) {
        let mut world = bevy::ecs::world::World::new();
        let entity = world.spawn_empty().id();
        crate::minds::draw::camera(&mut world.commands().entity(entity));
        world.flush();
        (world, entity)
    }

    fn framed(aspect_ratio: f32, fov: f32) -> Vec<Vec3> {
        let (world, entity) = spawned_camera();
        let view_from_world = world
            .get::<Transform>(entity)
            .unwrap()
            .to_matrix()
            .inverse();
        let optics = PerspectiveProjection {
            fov,
            aspect_ratio,
            near: NEAR,
            far: FAR,
            ..default()
        };
        let clip_from_view = optics.get_clip_from_view();
        corners()
            .into_iter()
            .map(|corner| {
                let seen = view_from_world.transform_point3(corner);
                assert!(-seen.z > NEAR && -seen.z < FAR, "{corner}");
                clip_from_view.project_point3(seen)
            })
            .collect()
    }

    #[test]
    fn the_map_is_a_translation() {
        assert_eq!(to_scene(BOX / 2.0), Vec3::ZERO);
        assert_eq!(to_scene(Vec3::new(100.0, 0.0, 100.0)).y, -270.0);
        assert_eq!(to_scene(Vec3::new(100.0, 100.0, 540.0)).z, 270.0);
        for (a, b) in [
            (Vec3::new(1.0, 2.0, 3.0), Vec3::new(40.0, 50.0, 60.0)),
            (Vec3::ZERO, BOX),
            (Vec3::new(900.0, 16.0, 8.0), Vec3::new(32.0, 500.0, 512.0)),
        ] {
            assert_eq!(to_scene(a) - to_scene(b), a - b);
        }
    }

    #[test]
    fn the_body_faces_the_given_forward() {
        let place = Vec3::new(200.0, 300.0, 400.0);
        for (yaw, pitch) in [
            (0.0, 0.0),
            (0.0, MAX_PITCH),
            (0.0, -MAX_PITCH),
            (2.0, 0.3),
            (-2.5, -0.6),
        ] {
            let forward = frame(yaw, pitch).forward;
            let body = body_transform(place, forward, 1.3);
            assert!(
                (body.rotation * Vec3::NEG_Z).distance(forward) < 1e-4,
                "{yaw} {pitch}"
            );
            assert!((body.rotation * Vec3::Y).y > 0.0, "{yaw} {pitch}");
            assert_eq!(body.translation, to_scene(place));
            assert_eq!(body.scale, Vec3::splat(1.3));
        }
    }

    #[test]
    fn the_box_is_in_view() {
        for aspect in [16.0 / 9.0, 4.0 / 3.0, 1.0] {
            for seen in framed(aspect, field_of_view(aspect)) {
                assert!(
                    seen.x.abs() <= 0.98 && seen.y.abs() <= 0.98,
                    "{aspect} {seen}"
                );
            }
        }
        assert_eq!(field_of_view(16.0 / 9.0), 30.0_f32.to_radians());
        assert_eq!(field_of_view(21.0 / 9.0), 30.0_f32.to_radians());
        assert!(
            framed(4.0 / 3.0, FIELD_OF_VIEW)
                .iter()
                .any(|seen| seen.x.abs() > 1.0)
        );
    }

    #[test]
    fn the_fog_keeps_the_far_corner_lit() {
        assert!(light_at(Vec3::new(0.0, 0.0, 270.0)) >= 0.85);
        let farthest = corners()
            .into_iter()
            .map(light_at)
            .fold(f32::INFINITY, f32::min);
        assert!((0.5..0.85).contains(&farthest), "{farthest}");
        assert_eq!(light_left(FOG_START), 1.0);
        assert_eq!(light_left(FOG_END), 0.0);
        assert_eq!(light_left(0.0), 1.0);
        assert_eq!(light_left(2.0 * FOG_END), 0.0);
        assert_eq!(
            light_at(Vec3::new(30.0, -40.0, 50.0)),
            light_left(EYE.distance(Vec3::new(30.0, -40.0, 50.0)))
        );

        let (world, entity) = spawned_camera();
        let fog = world.get::<DistanceFog>(entity).unwrap();
        assert_eq!(fog.color, ABYSS);
        let FogFalloff::Linear { start, end } = fog.falloff else {
            panic!("the fog is not linear");
        };
        assert_eq!((start, end), (FOG_START, FOG_END));
    }

    #[test]
    fn lines_keep_their_proportion() {
        assert_eq!(line_widths(Some(UVec2::new(2560, 1440))), [2.0, 5.0]);
        assert_eq!(line_widths(None), [2.0, 5.0]);
        assert_eq!(line_widths(Some(UVec2::new(1920, 1080))), [1.5, 3.75]);
        assert_eq!(line_widths(Some(UVec2::new(1280, 720))), [1.0, 2.5]);
        for height in (0..=4320).step_by(8).chain([1, 2, 3]) {
            let [thin, thick] = line_widths(Some(UVec2::new(1000, height)));
            assert!(thin >= 1.0 && thick >= 1.0, "{height}");
            assert!(thick >= thin, "{height}");
        }
    }

    #[test]
    fn a_target_with_a_zero_side_is_no_target() {
        assert_eq!(usable(None), None);
        assert_eq!(usable(Some(UVec2::new(0, 1440))), None);
        assert_eq!(usable(Some(UVec2::new(2560, 0))), None);
        assert_eq!(usable(Some(UVec2::ZERO)), None);
        for size in [UVec2::new(2560, 1440), UVec2::ONE] {
            assert_eq!(usable(Some(size)), Some(size));
        }

        assert_eq!(lens(None), 30.0_f32.to_radians());
        assert_eq!(lens(Some(UVec2::new(2560, 1440))), 30.0_f32.to_radians());
        let opened = lens(Some(UVec2::new(1440, 1080)));
        assert_eq!(opened, field_of_view(4.0 / 3.0));
        assert!(opened > 30.0_f32.to_radians() && opened.is_finite());
    }
}
