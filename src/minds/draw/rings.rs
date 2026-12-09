use bevy::prelude::*;

use super::layout::{HULL_POINTS, Layout, tail_points};
use super::strokes::shade;
use crate::rings::RING_COLORS;

pub(super) const HALO_RADIUS: f32 = 9.0;
pub(super) const HALO_TIP: f32 = 25.0_f32.to_radians();
pub(super) const HALO_GAIN: f32 = 3.0;
const _: () = assert!(HALO_GAIN > 1.0);
const HALO_CLEARANCE: f32 = 4.0;

pub(super) fn upward_reach(layout: &Layout, scale: f32, pitch: f32) -> f32 {
    let glass = Vec3::new(layout.hull.x, layout.hull.x, layout.hull.y);
    let (long, wide) = layout
        .roots
        .iter()
        .flatten()
        .chain(layout.tendrils.iter().flat_map(|(_, points)| points))
        .chain(&layout.orbs)
        .chain(layout.paths.iter().flatten())
        .copied()
        .chain(HULL_POINTS.iter().map(|&point| point * glass))
        .chain(tail_points(layout))
        .fold((0.0_f32, 0.0_f32), |(long, wide), point| {
            (long.max(point.z.abs()), wide.max(point.truncate().length()))
        });
    scale * (long * pitch.sin().abs() + wide * pitch.cos())
}

pub(super) fn halo(centre: Vec3, reach: f32) -> Transform {
    let lift = reach + HALO_CLEARANCE + HALO_RADIUS * HALO_TIP.sin();
    Transform::from_translation(centre + Vec3::Y * lift)
        .with_rotation(Quat::from_rotation_x(HALO_TIP))
}

pub(super) fn halo_color(rank: usize) -> LinearRgba {
    let (red, green, blue) = RING_COLORS[rank];
    shade(Color::srgb_u8(red, green, blue).to_linear(), HALO_GAIN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::abyss::frame;
    use crate::minds::body::{Shape, Source};
    use crate::minds::draw::layout::{clearance, layout};
    use crate::minds::draw::samples::{deep, fresh, looped, output, tangled};
    use crate::minds::draw::space::{body_transform, to_scene};

    const SCALES: [f32; 2] = [0.87, 1.37];
    const PITCHES: [f32; 5] = [-70.0, -35.0, 0.0, 35.0, 70.0];
    const YAWS: [f32; 3] = [0.0, 2.0, -1.3];
    const PLACE: Vec3 = Vec3::new(300.0, 200.0, 100.0);

    fn senseless() -> Shape {
        let mut shape = fresh();
        shape.sensors.clear();
        shape.links = (0..3)
            .map(|control| (Source::Bias, output(&shape, control), false))
            .collect();
        shape
    }

    fn glass_points(body: &Layout) -> Vec<Vec3> {
        let size = Vec3::new(body.hull.x, body.hull.x, body.hull.y);
        HULL_POINTS.iter().map(|&point| point * size).collect()
    }

    fn layout_points(body: &Layout) -> Vec<Vec3> {
        body.roots
            .iter()
            .flatten()
            .chain(body.tendrils.iter().flat_map(|(_, points)| points))
            .chain(&body.orbs)
            .chain(body.paths.iter().flatten())
            .copied()
            .collect()
    }

    fn lowest_rim(ring: &Transform) -> f32 {
        (0..360)
            .map(|degree| {
                let (sin, cos) = (degree as f32).to_radians().sin_cos();
                ring.transform_point(Vec3::new(cos, 0.0, sin) * HALO_RADIUS)
                    .y
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn highest(points: &[Vec3], pose: &Transform) -> f32 {
        points
            .iter()
            .map(|&point| pose.transform_point(point).y)
            .fold(f32::NEG_INFINITY, f32::max)
    }

    fn first_arc(shape: &Shape) -> usize {
        shape
            .links
            .iter()
            .position(|&(source, to, recurrent)| recurrent && source != Source::Neuron(to))
            .expect("the shape has a recurrent arc")
    }

    #[test]
    fn a_halo_clears_any_pitch() {
        let centre = to_scene(PLACE);
        let turned = Quat::from_rotation_x(HALO_TIP);
        for shape in [fresh(), deep(4), tangled(), looped(8), senseless()] {
            let body = layout(&shape);
            let parts = [
                layout_points(&body),
                glass_points(&body),
                tail_points(&body),
            ];
            for scale in SCALES {
                for pitch in PITCHES.map(f32::to_radians) {
                    let ring = halo(centre, upward_reach(&body, scale, pitch));
                    let rim = lowest_rim(&ring);
                    assert_eq!(
                        (ring.translation.x, ring.translation.z),
                        (centre.x, centre.z)
                    );
                    assert_eq!((ring.rotation, ring.scale), (turned, Vec3::ONE));
                    assert!(
                        (rim - (ring.translation.y - HALO_RADIUS * HALO_TIP.sin())).abs() < 1e-3
                    );
                    for yaw in YAWS {
                        let pose = body_transform(PLACE, frame(yaw, pitch).forward, scale);
                        for part in &parts {
                            assert!(highest(part, &pose) <= rim - 4.0 + 1e-3, "{pitch} {scale}");
                        }
                    }
                }
            }
        }
        assert!((turned * Vec3::Y).z > 0.0 && (turned * Vec3::Y).y > 0.0);

        let pruned = layout(&senseless());
        assert!(pruned.tendrils.is_empty() && pruned.roots.iter().all(Option::is_none));
        let nose_down = (-70.0_f32).to_radians();
        for scale in SCALES {
            let pose = body_transform(PLACE, frame(0.0, nose_down).forward, scale);
            let tail = highest(&tail_points(&pruned), &pose);
            assert!(tail > highest(&layout_points(&pruned), &pose));
            assert!(tail > highest(&glass_points(&pruned), &pose));
            assert!((tail - centre.y - 27.1 * scale).abs() < 0.05 * scale);
            let rim = lowest_rim(&halo(centre, upward_reach(&pruned, scale, nose_down)));
            assert!(tail <= rim - 4.0 + 1e-3);
        }

        let mut longer = pruned.clone();
        longer.mounts[2].z += 30.0;
        assert!(upward_reach(&longer, 1.0, nose_down) > upward_reach(&pruned, 1.0, nose_down));

        for shape in [tangled(), looped(8)] {
            let body = layout(&shape);
            let arc = first_arc(&shape);
            let middle = body.paths[arc][2];
            assert!(clearance(body.hull, middle) < 0.0);
            assert!(layout_points(&body).contains(&middle));
            let mut bowed = body.clone();
            bowed.paths[arc][2] += middle.truncate().normalize().extend(0.0) * 30.0;
            assert!(upward_reach(&bowed, 1.0, 0.0) > upward_reach(&body, 1.0, 0.0));
        }

        let body = layout(&fresh());
        assert!(upward_reach(&body, 1.37, 0.3) > upward_reach(&body, 0.87, 0.3));
        assert_eq!(
            upward_reach(&body, 1.0, 0.5),
            upward_reach(&body, 1.0, -0.5)
        );
    }

    #[test]
    fn halos_are_gold_silver_bronze() {
        for (rank, (red, green, blue)) in RING_COLORS.into_iter().enumerate() {
            let metal = Color::srgb_u8(red, green, blue).to_linear();
            let glow = halo_color(rank);
            assert_eq!(glow.alpha, 1.0);
            assert_eq!(
                [glow.red, glow.green, glow.blue],
                [metal.red, metal.green, metal.blue].map(|channel| channel * HALO_GAIN)
            );
        }
        assert_ne!(halo_color(0), halo_color(1));
        assert_ne!(halo_color(1), halo_color(2));
    }
}
