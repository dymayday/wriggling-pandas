use std::collections::HashMap;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::ops;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::minds::abyss::{CONTROL_COUNT, SENSE_COUNT};
use crate::minds::body::{Shape, Source};

pub(super) const ORB_RADIUS: f32 = 1.8;
pub(super) const OUTPUT_RADIUS: f32 = 2.4;
pub(super) const FRESH_HULL: Vec2 = Vec2::new(16.0, 44.0);
pub(super) const ARC_MARGIN: f32 = 1.5;
pub(super) const ARC_STEP: f32 = 0.5;
pub(super) const ON_AXIS: f32 = 1.0e-3;
pub(super) const FIN_CHORD: f32 = 5.0;
pub(super) const FIN_SPAN: f32 = 2.5;
pub(super) const FIN_SWING: f32 = 25.0_f32.to_radians();
pub(super) const JET_LENGTH: f32 = 8.0;
pub(super) const JET_RADIUS: f32 = 1.2;

const FRESH_TAIL_STATION: f32 = 15.0;
const STATION_STEP: f32 = 8.0;
const OUTPUT_LIFT: f32 = 4.0;
const THRUST_SETBACK: f32 = 3.0;
const NOSE_RING_RADIUS: f32 = 4.6;
const TENDRIL_REACH: f32 = 14.0;
const TENDRIL_SPLAY: f32 = 5.0;
const TENDRIL_SEGMENTS: usize = 4;
const LEAST_RING_RADIUS: f32 = 3.5;
const RING_ROOM_PER_ORB: f32 = 5.0;
const GOLDEN_ANGLE: f32 = 2.399_963_2;
const BIAS_DROP: f32 = 3.5;
const PARALLEL_STEP: f32 = 1.2;
const ARC_SEGMENTS: usize = 4;
const SELF_LOOP_RADIUS: f32 = 1.6;
const SELF_LOOP_SIDE: Vec3 = Vec3::new(FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2);
const HULL_WIDENING: f32 = 1.02;
const FIN_SWINGS: [f32; 3] = [-1.0, 0.0, 1.0];

const SIN_60: f32 = 0.866_025_4;
const HULL_RING_SIDES: usize = 6;
const HULL_NOSE: usize = 0;
const HULL_TAIL: usize = 19;
const HULL_RINGS: [(f32, f32); 3] = [
    (6.0 / 16.0, -13.0 / 44.0),
    (8.0 / 16.0, 0.0),
    (7.5 / 16.0, 17.0 / 44.0),
];

const fn hull_ring(radius: f32, station: f32) -> [Vec3; HULL_RING_SIDES] {
    let (side, half) = (radius * SIN_60, radius * 0.5);
    [
        Vec3::new(0.0, radius, station),
        Vec3::new(side, half, station),
        Vec3::new(side, -half, station),
        Vec3::new(0.0, -radius, station),
        Vec3::new(-side, -half, station),
        Vec3::new(-side, half, station),
    ]
}

const fn ring_point(ring: usize, k: usize) -> usize {
    1 + HULL_RING_SIDES * ring + k % HULL_RING_SIDES
}

pub(super) const HULL_POINTS: [Vec3; 20] = {
    let mut points = [Vec3::ZERO; 20];
    points[HULL_NOSE] = Vec3::new(0.0, 0.0, -0.5);
    points[HULL_TAIL] = Vec3::new(0.0, 0.0, 0.5);
    let mut ring = 0;
    while ring < HULL_RINGS.len() {
        let around = hull_ring(HULL_RINGS[ring].0, HULL_RINGS[ring].1);
        let mut k = 0;
        while k < HULL_RING_SIDES {
            points[ring_point(ring, k)] = around[k];
            k += 1;
        }
        ring += 1;
    }
    points
};

pub(super) const HULL_EDGES: [(usize, usize); 42] = {
    let mut edges = [(0, 0); 42];
    let mut k = 0;
    while k < HULL_RING_SIDES {
        edges[k] = (HULL_NOSE, ring_point(0, k));
        edges[6 + k] = (ring_point(0, k), ring_point(0, k + 1));
        edges[12 + k] = (ring_point(0, k), ring_point(1, k));
        edges[18 + k] = (ring_point(1, k), ring_point(1, k + 1));
        edges[24 + k] = (ring_point(1, k), ring_point(2, k));
        edges[30 + k] = (ring_point(2, k), ring_point(2, k + 1));
        edges[36 + k] = (ring_point(2, k), HULL_TAIL);
        k += 1;
    }
    edges
};

pub(super) const HULL_FACES: [[usize; 3]; 36] = {
    let mut faces = [[0; 3]; 36];
    let mut k = 0;
    while k < HULL_RING_SIDES {
        faces[k] = [HULL_NOSE, ring_point(0, k), ring_point(0, k + 1)];
        let mut band = 0;
        while band < 2 {
            let (ahead, astern) = (band, band + 1);
            let at = 6 + 12 * band + 2 * k;
            faces[at] = [
                ring_point(ahead, k),
                ring_point(astern, k),
                ring_point(ahead, k + 1),
            ];
            faces[at + 1] = [
                ring_point(ahead, k + 1),
                ring_point(astern, k),
                ring_point(astern, k + 1),
            ];
            band += 1;
        }
        faces[30 + k] = [HULL_TAIL, ring_point(2, k + 1), ring_point(2, k)];
        k += 1;
    }
    faces
};

#[derive(PartialEq, Clone, Debug)]
pub(super) struct Layout {
    pub(super) roots: [Option<Vec3>; SENSE_COUNT],
    pub(super) tendrils: Vec<(usize, [Vec3; TENDRIL_SEGMENTS + 1])>,
    pub(super) orbs: Vec<Vec3>,
    pub(super) paths: Vec<Vec<Vec3>>,
    pub(super) mounts: [Vec3; CONTROL_COUNT],
    pub(super) hull: Vec2,
}

pub(super) fn orb_radius(control: Option<usize>) -> f32 {
    if control.is_some() {
        OUTPUT_RADIUS
    } else {
        ORB_RADIUS
    }
}

pub(super) fn rudder_turn(yaw: f32) -> Quat {
    Quat::from_rotation_y(FIN_SWING * yaw)
}

pub(super) fn elevator_turn(pitch: f32) -> Quat {
    Quat::from_rotation_x(-FIN_SWING * pitch)
}

pub(super) fn tail_points(layout: &Layout) -> Vec<Vec3> {
    let [rudder, elevator, jet] = layout.mounts;
    let plate = |span: Vec3| {
        [-FIN_SPAN, FIN_SPAN]
            .into_iter()
            .flat_map(move |side| [0.0, FIN_CHORD].map(|chord| span * side + Vec3::Z * chord))
    };
    let swung = |mount: Vec3, span: Vec3, turn: fn(f32) -> Quat| {
        FIN_SWINGS
            .into_iter()
            .flat_map(move |swing| plate(span).map(move |corner| mount + turn(swing) * corner))
    };
    let jet_box = [-JET_RADIUS, JET_RADIUS].into_iter().flat_map(move |x| {
        [-JET_RADIUS, JET_RADIUS]
            .into_iter()
            .flat_map(move |y| [0.0, JET_LENGTH].map(|z| jet + Vec3::new(x, y, z)))
    });
    swung(rudder, Vec3::Y, rudder_turn)
        .chain(swung(elevator, Vec3::X, elevator_turn))
        .chain(jet_box)
        .collect()
}

pub(super) fn hull_face(face: [usize; 3], hull: Vec2) -> (Vec3, Vec3) {
    let size = Vec3::new(hull.x, hull.x, hull.y);
    let [a, b, c] = face.map(|point| HULL_POINTS[point] * size);
    ((b - a).cross(c - a).normalize(), a)
}

pub(super) fn clearance(hull: Vec2, at: Vec3) -> f32 {
    HULL_FACES
        .into_iter()
        .map(|face| {
            let (outside, on_plane) = hull_face(face, hull);
            outside.dot(on_plane - at)
        })
        .fold(f32::INFINITY, f32::min)
}

pub(super) fn hull_mesh() -> Mesh {
    let (positions, normals): (Vec<Vec3>, Vec<Vec3>) = HULL_FACES
        .into_iter()
        .flat_map(|face| {
            let (outside, _) = hull_face(face, Vec2::ONE);
            face.map(|point| (HULL_POINTS[point], outside))
        })
        .unzip();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
}

fn side(from: Vec3, to: Vec3) -> Vec3 {
    (to - from)
        .cross(Vec3::NEG_Z)
        .try_normalize()
        .unwrap_or(Vec3::X)
}

pub(super) fn outward(from: Vec3, to: Vec3) -> Vec3 {
    let off_axis = ((from + to) / 2.0).truncate();
    if off_axis.length() >= ON_AXIS {
        return off_axis.normalize().extend(0.0);
    }
    let along = (to - from).normalize_or_zero();
    let over = Vec3::Y - Vec3::Y.dot(along) * along;
    if over.length() >= ON_AXIS {
        over.normalize()
    } else {
        side(from, to)
    }
}

fn bows_alike(from: Vec3, to: Vec3) -> bool {
    outward(from, to).dot(outward(to, from)) > 0.0
}

fn round_the_axis(radius: f32, turn: f32, station: f32) -> Vec3 {
    let (sin, cos) = ops::sin_cos(turn);
    Vec3::new(radius * sin, radius * cos, station)
}

fn slot_turn(label: usize) -> f32 {
    label as f32 * TAU / SENSE_COUNT as f32
}

fn tendril(label: usize, nose: f32) -> [Vec3; TENDRIL_SEGMENTS + 1] {
    std::array::from_fn(|point| {
        let along = point as f32 / TENDRIL_SEGMENTS as f32;
        round_the_axis(
            NOSE_RING_RADIUS + TENDRIL_SPLAY * along * along,
            slot_turn(label),
            nose - TENDRIL_REACH * along,
        )
    })
}

fn output_seats(tail: f32) -> [Vec3; CONTROL_COUNT] {
    [
        Vec3::new(0.0, OUTPUT_LIFT, tail),
        Vec3::new(0.0, -OUTPUT_LIFT, tail),
        Vec3::new(0.0, 0.0, tail + THRUST_SETBACK),
    ]
}

fn orbs(shape: &Shape, tail: f32, deepest: usize) -> Vec<Vec3> {
    let seats = output_seats(tail);
    let seat = |control: Option<usize>| control.and_then(|control| seats.get(control));
    let mut crowd = vec![0_usize; deepest + 1];
    for &(_, depth, control) in &shape.neurons {
        if seat(control).is_none() {
            crowd[depth] += 1;
        }
    }
    let mut placed = vec![0_usize; deepest + 1];
    shape
        .neurons
        .iter()
        .map(|&(_, depth, control)| {
            if let Some(&seat) = seat(control) {
                return seat;
            }
            let nth = placed[depth];
            placed[depth] += 1;
            let count = crowd[depth] as f32;
            round_the_axis(
                LEAST_RING_RADIUS.max(count * RING_ROOM_PER_ORB / TAU),
                nth as f32 * TAU / count + depth as f32 * GOLDEN_ANGLE,
                tail - STATION_STEP * depth as f32,
            )
        })
        .collect()
}

fn fitted_hull(shape: &Shape, orbs: &[Vec3], deepest: usize) -> Vec2 {
    let mut hull = FRESH_HULL + Vec2::Y * STATION_STEP * deepest as f32;
    let cramped = |hull: Vec2| {
        orbs.iter()
            .zip(&shape.neurons)
            .any(|(&orb, &(_, _, control))| clearance(hull, orb) < orb_radius(control))
    };
    while cramped(hull) {
        hull.x *= HULL_WIDENING;
    }
    hull
}

fn self_loop(orb: Vec3) -> Vec<Vec3> {
    let centre = orb + Vec3::Y * SELF_LOOP_RADIUS;
    let beside = SELF_LOOP_SIDE * SELF_LOOP_RADIUS;
    vec![
        orb,
        centre + beside,
        centre + Vec3::Y * SELF_LOOP_RADIUS,
        centre - beside,
        orb,
    ]
}

fn arc(from: Vec3, to: Vec3, raise: f32, hull: Vec2) -> Vec<Vec3> {
    let (middle, out) = ((from + to) / 2.0, outward(from, to));
    let mut bow = from.distance(to) / 3.0;
    while clearance(hull, middle + out * bow) > -ARC_MARGIN {
        bow += ARC_STEP;
    }
    let bow = bow + raise;
    (0..=ARC_SEGMENTS)
        .map(|point| {
            let along = point as f32 / ARC_SEGMENTS as f32;
            from.lerp(to, along) + out * (bow * 4.0 * along * (1.0 - along))
        })
        .collect()
}

pub(super) fn layout(shape: &Shape) -> Layout {
    let deepest = shape
        .neurons
        .iter()
        .map(|&(_, depth, _)| depth)
        .max()
        .unwrap_or(0);
    let tail = FRESH_TAIL_STATION + STATION_STEP / 2.0 * deepest as f32;
    let nose = -tail;
    let slot = |label: usize| round_the_axis(NOSE_RING_RADIUS, slot_turn(label), nose);

    let orbs = orbs(shape, tail, deepest);
    let hull = fitted_hull(shape, &orbs, deepest);

    let mut roots = [None; SENSE_COUNT];
    let mut tendrils = Vec::with_capacity(shape.sensors.len());
    for &label in &shape.sensors {
        if let Some(root) = roots.get_mut(label) {
            *root = Some(slot(label));
            tendrils.push((label, tendril(label, nose)));
        }
    }

    let mut earlier: HashMap<(Source, usize, bool), usize> = HashMap::new();
    let paths = shape
        .links
        .iter()
        .map(|&(source, to, recurrent)| {
            let target = orbs[to];
            let from = match source {
                Source::Sensor(label) => slot(label),
                Source::Neuron(neuron) => orbs[neuron],
                Source::Bias => target - Vec3::Y * BIAS_DROP,
            };
            let lane = match source {
                Source::Neuron(neuron) if recurrent && neuron > to && bows_alike(from, target) => {
                    (Source::Neuron(to), neuron, recurrent)
                }
                _ => (source, to, recurrent),
            };
            let twins = earlier.entry(lane).or_default();
            let raise = PARALLEL_STEP * *twins as f32;
            *twins += 1;
            if !recurrent && raise == 0.0 {
                vec![from, target]
            } else if !recurrent {
                vec![
                    from,
                    (from + target) / 2.0 + side(from, target) * raise,
                    target,
                ]
            } else if source == Source::Neuron(to) {
                self_loop(target)
            } else {
                arc(from, target, raise, hull)
            }
        })
        .collect();

    Layout {
        roots,
        tendrils,
        orbs,
        paths,
        mounts: output_seats(tail).map(|seat| seat + Vec3::Z * OUTPUT_RADIUS),
        hull,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};
    use std::f32::consts::PI;

    use super::*;
    use crate::minds::abyss::CREATURE_RADIUS;
    use crate::minds::draw::samples::{
        deep, fresh, links_like, looped, neuron_with_id, output, reciprocal, tangled, wide,
    };

    const RUDDER: std::ops::Range<usize> = 0..12;
    const ELEVATOR: std::ops::Range<usize> = 12..24;
    const JET: std::ops::Range<usize> = 24..32;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    fn from_axis(at: Vec3) -> f32 {
        at.truncate().length()
    }

    fn deepest(shape: &Shape) -> usize {
        shape
            .neurons
            .iter()
            .filter(|(_, _, control)| control.is_none())
            .map(|&(_, depth, _)| depth)
            .max()
            .unwrap_or(0)
    }

    fn orbs_clear(shape: &Shape, body: &Layout, hull: Vec2) -> bool {
        body.orbs
            .iter()
            .zip(&shape.neurons)
            .all(|(&orb, &(_, _, control))| clearance(hull, orb) >= orb_radius(control))
    }

    fn without_recurrent(shape: &Shape) -> Shape {
        let mut plain = shape.clone();
        plain.links.retain(|&(_, _, recurrent)| !recurrent);
        plain
    }

    fn face_normal(face: [usize; 3], size: Vec3) -> (Vec3, Vec3) {
        let [a, b, c] = face.map(|point| HULL_POINTS[point] * size);
        ((b - a).cross(c - a).normalize(), a)
    }

    fn assert_arcs_leave_the_glass(shape: &Shape) -> usize {
        let body = layout(shape);
        let mut earlier: HashMap<(usize, usize), usize> = HashMap::new();
        let mut arcs = 0;
        for (link, &(source, to, recurrent)) in shape.links.iter().enumerate() {
            let Source::Neuron(source) = source else {
                continue;
            };
            if !recurrent || source == to {
                continue;
            }
            let (from, target) = (body.orbs[source], body.orbs[to]);
            let bow = if outward(from, target) == outward(target, from) {
                (source.min(to), source.max(to))
            } else {
                (source, to)
            };
            let twins = earlier.entry(bow).or_default();
            let k = *twins as f32;
            *twins += 1;
            arcs += 1;

            let path = &body.paths[link];
            assert_eq!(path.len(), 5);
            assert_eq!((path[0], path[4]), (from, target));
            for neuron in [source, to] {
                let radius = orb_radius(shape.neurons[neuron].2);
                assert!(clearance(body.hull, body.orbs[neuron]) >= radius);
            }

            let (middle, out) = ((from + target) / 2.0, outward(from, target));
            let lift = path[2].distance(middle);
            assert!(clearance(body.hull, path[2]) <= -ARC_MARGIN + 1e-4);
            assert!(close(path[2], middle + out * lift), "link {link}");
            let fit = lift - 1.2 * k;
            let third = from.distance(target) / 3.0;
            assert!(
                (fit - third).abs() < 1e-4
                    || clearance(body.hull, middle + out * (fit - ARC_STEP)) > -ARC_MARGIN,
                "link {link}: {fit} against {third}"
            );
        }
        arcs
    }

    fn assert_a_third_stays_inside(shape: &Shape, source: usize, to: usize) {
        let body = layout(shape);
        let [arc] = links_like(shape, Source::Neuron(source), to, true)[..] else {
            panic!("the shape has one such arc");
        };
        let (from, target) = (body.orbs[source], body.orbs[to]);
        let (middle, out) = ((from + target) / 2.0, outward(from, target));
        let third = from.distance(target) / 3.0;
        assert!(clearance(body.hull, middle + out * third) > 0.0);
        let lift = body.paths[arc][2].distance(middle);
        assert!(lift > third);
        assert!(close(body.paths[arc][2], middle + out * lift));
    }

    #[test]
    fn a_fresh_body() {
        let shape = fresh();
        let body = layout(&shape);

        let labels: Vec<usize> = body.tendrils.iter().map(|&(label, _)| label).collect();
        assert_eq!(labels, (0..SENSE_COUNT).collect::<Vec<_>>());
        assert_eq!(body.roots[0], Some(Vec3::new(0.0, 4.6, -15.0)));
        for (label, points) in &body.tendrils {
            let root = body.roots[*label].expect("a read sense has a root");
            let turn = *label as f32 * TAU / SENSE_COUNT as f32;
            let out = Vec3::new(turn.sin(), turn.cos(), 0.0);
            assert!(close(root, out * 4.6 + Vec3::Z * -15.0), "{label}");
            assert_eq!(points[0], root);
            assert!(close(points[4], root + out * 5.0 + Vec3::NEG_Z * 14.0));
            for pair in points.windows(2) {
                assert!(pair[1].z < pair[0].z);
                assert!(from_axis(pair[1]) > from_axis(pair[0]));
            }
            let straight = (points[0] + points[4]) / 2.0;
            assert!(from_axis(points[2]) < from_axis(straight) - 0.5);
        }

        assert_eq!(body.orbs.len(), 3);
        assert_eq!(body.orbs[output(&shape, 0)], Vec3::new(0.0, 4.0, 15.0));
        assert_eq!(body.orbs[output(&shape, 1)], Vec3::new(0.0, -4.0, 15.0));
        assert_eq!(body.orbs[output(&shape, 2)], Vec3::new(0.0, 0.0, 18.0));

        assert_eq!(body.paths.len(), 33);
        for (path, &(source, to, _)) in body.paths.iter().zip(&shape.links) {
            let Source::Sensor(label) = source else {
                panic!("a fresh link comes from a sense");
            };
            assert_eq!(path, &vec![body.roots[label].unwrap(), body.orbs[to]]);
        }
        assert_eq!(body.hull, FRESH_HULL);
        assert_eq!(FRESH_HULL, Vec2::new(2.0 * CREATURE_RADIUS, 44.0));
    }

    #[test]
    fn a_pruned_sense_leaves_its_slot_empty() {
        let whole = layout(&fresh());
        let mut shape = fresh();
        shape.sensors.retain(|&label| label != 4);
        shape
            .links
            .retain(|&(source, _, _)| source != Source::Sensor(4));
        let body = layout(&shape);

        assert_eq!(body.roots[4], None);
        assert_eq!(body.tendrils.len(), 10);
        assert!(body.tendrils.iter().all(|&(label, _)| label != 4));
        for label in (0..SENSE_COUNT).filter(|&label| label != 4) {
            assert_eq!(body.roots[label], whole.roots[label]);
        }
        assert_eq!(body.paths.len(), 30);
        assert!(
            body.paths
                .iter()
                .all(|path| path[0] != whole.roots[4].unwrap())
        );
        assert_eq!(body.orbs, whole.orbs);
        assert_eq!(body.hull, whole.hull);
    }

    #[test]
    fn deeper_neurons_stand_nearer_the_nose() {
        let shape = deep(4);
        let body = layout(&shape);
        let station = |depth: usize| match depth {
            0 => body.orbs[output(&shape, 0)].z,
            _ => body.orbs[neuron_with_id(&shape, 2 + depth)].z,
        };
        for depth in 1..=4 {
            assert_eq!(station(depth), station(depth - 1) - 8.0);
        }
        assert_eq!(station(0), 31.0);
        for root in body.roots {
            let root = root.expect("every sense is read");
            assert_eq!(root.z, station(4) - 30.0);
            assert_eq!(root.z, -station(0));
        }
        assert_eq!(body.orbs[output(&shape, 1)].z, station(0));
        assert_eq!(body.orbs[output(&shape, 2)].z, station(0) + 3.0);
    }

    #[test]
    fn a_crowded_layer_is_a_wide_one() {
        for (count, radius) in [
            (20, 20.0 * 5.0 / TAU),
            (2, 3.5),
            (1, 3.5),
            (5, 5.0 * 5.0 / TAU),
        ] {
            let shape = wide(count);
            let body = layout(&shape);
            let ring: Vec<Vec3> = (0..count)
                .map(|nth| body.orbs[neuron_with_id(&shape, 3 + nth)])
                .collect();
            let chord = 2.0 * radius * (PI / count as f32).sin();
            for (nth, orb) in ring.iter().enumerate() {
                assert!((from_axis(*orb) - radius).abs() < 1e-4, "{count}");
                assert_eq!(orb.z, ring[0].z);
                if count > 1 {
                    let next = ring[(nth + 1) % count];
                    assert!((orb.distance(next) - chord).abs() < 1e-3, "{count} {nth}");
                }
            }
        }
    }

    #[test]
    fn links_sharing_both_ends_part() {
        let shape = tangled();
        let body = layout(&shape);
        let (near, yaw) = (neuron_with_id(&shape, 3), output(&shape, 0));
        let (from, to) = (body.orbs[near], body.orbs[yaw]);
        let forward = |shape: &Shape| links_like(shape, Source::Neuron(near), yaw, false);
        let arcs = |shape: &Shape| links_like(shape, Source::Neuron(near), yaw, true);

        let [nested, jumper] = forward(&shape)[..] else {
            panic!("the nested link is doubled once");
        };
        let straight = vec![from, to];
        let bowed = body.paths[jumper].clone();
        let side = (to - from).cross(Vec3::NEG_Z).normalize();
        assert_eq!(body.paths[nested], straight);
        assert_eq!(bowed.len(), 3);
        assert_eq!((bowed[0], bowed[2]), (from, to));
        assert!(close(bowed[1], (from + to) / 2.0 + side * 1.2));

        for at in [shape.links.len(), 0] {
            let mut with_arc = shape.clone();
            with_arc.links.insert(at, (Source::Neuron(near), yaw, true));
            let drawn = layout(&with_arc);
            let [nested, jumper] = forward(&with_arc)[..] else {
                panic!("the forward links are still two");
            };
            assert_eq!(drawn.paths[nested], straight);
            assert_eq!(drawn.paths[jumper], bowed);
            let arc = drawn.paths[arcs(&with_arc)[0]].clone();
            assert_eq!(arc.len(), 5);

            let mut alone = with_arc.clone();
            alone
                .links
                .retain(|&link| link != (Source::Neuron(near), yaw, false));
            assert_eq!(layout(&alone).paths[arcs(&alone)[0]], arc);

            let mut doubled = with_arc.clone();
            doubled.links.push((Source::Neuron(near), yaw, true));
            let twice = layout(&doubled);
            let [first, second] = arcs(&doubled)[..] else {
                panic!("the arc is doubled once");
            };
            assert_eq!(twice.paths[first], arc);
            assert!(close(
                twice.paths[second][2],
                arc[2] + outward(from, to) * 1.2
            ));
            let [nested, jumper] = forward(&doubled)[..] else {
                panic!("the forward links are still two");
            };
            assert_eq!(twice.paths[nested], straight);
            assert_eq!(twice.paths[jumper], bowed);
        }
    }

    #[test]
    fn recurrent_links_bow_outside() {
        let shape = tangled();
        let body = layout(&shape);
        let (near, far) = (neuron_with_id(&shape, 3), neuron_with_id(&shape, 4));
        let (yaw, pitch) = (output(&shape, 0), output(&shape, 1));

        let arc = &body.paths[links_like(&shape, Source::Neuron(near), far, true)[0]];
        let (from, to) = (body.orbs[near], body.orbs[far]);
        let middle = (from + to) / 2.0;
        assert_eq!(arc.len(), 5);
        assert_eq!((arc[0], arc[4]), (from, to));
        assert!(from_axis(middle) > ON_AXIS);
        let away = middle.truncate().normalize().extend(0.0);
        assert!(arc[2].distance(middle) >= from.distance(to) / 3.0 - 1e-4);
        assert!(close((arc[2] - middle).normalize(), away));

        let own = &body.paths[links_like(&shape, Source::Neuron(near), near, true)[0]];
        assert_eq!(own.len(), 5);
        assert_eq!((own[0], own[4]), (from, from));
        assert!(own[2].distance(from) > 1.6);
        for point in own {
            assert!(point.y >= from.y && point.distance(from) <= 3.2 + 1e-4);
        }

        let down = &body.paths[links_like(&shape, Source::Neuron(yaw), pitch, true)[0]];
        let straight = (body.orbs[yaw] + body.orbs[pitch]) / 2.0;
        assert_eq!(from_axis(straight), 0.0);
        assert!(down[2].x > 8.0 / 3.0);
        assert!((down[2].y - straight.y).abs() < 1e-6 && (down[2].z - straight.z).abs() < 1e-6);
        let mut reversed = shape.clone();
        reversed.links.push((Source::Neuron(pitch), yaw, true));
        let back = layout(&reversed);
        let up = &back.paths[links_like(&reversed, Source::Neuron(pitch), yaw, true)[0]];
        assert!((up[2].x + down[2].x).abs() < 1e-4, "{} {}", up[2], down[2]);
        assert!(close(up[2] * Vec3::new(-1.0, 1.0, 1.0), down[2]));

        let mut pair = wide(2);
        let (left, right) = (neuron_with_id(&pair, 3), neuron_with_id(&pair, 4));
        pair.links.push((Source::Neuron(left), right, true));
        let opposite = layout(&pair);
        let (from, to) = (opposite.orbs[left], opposite.orbs[right]);
        let middle = (from + to) / 2.0;
        assert!(from_axis(middle) < ON_AXIS);
        let along = (to - from).normalize();
        let over = (Vec3::Y - Vec3::Y.dot(along) * along).normalize();
        assert!(over.y > 0.0 && over.z.abs() < 1e-6 && over.dot(along).abs() < 1e-6);
        let arc = &opposite.paths[links_like(&pair, Source::Neuron(left), right, true)[0]];
        assert!(close((arc[2] - middle).normalize(), over));
        assert!(close(outward(from, to), over));

        let (high, low) = (Vec3::new(3.0, 1.0, 0.0), Vec3::new(-3.0, -1.0, 0.0));
        let nudged = high + Vec3::X * 5.0e-4;
        let along = (low - nudged).normalize();
        let over = (Vec3::Y - Vec3::Y.dot(along) * along).normalize();
        assert!(close(outward(nudged, low), over));
        assert!(close(outward(high + Vec3::X * 4.0e-3, low), Vec3::X));
        let (top, bottom) = (Vec3::new(0.0, 4.0, 5.0), Vec3::new(0.0, -4.0, 5.0));
        assert!(close(outward(top, bottom), Vec3::X));
        assert!(close(outward(bottom, top), Vec3::NEG_X));
        for (from, to) in [
            (nudged, low),
            (high, low),
            (top, bottom),
            (bottom, top),
            (top, top),
            (Vec3::ZERO, Vec3::Z),
            (Vec3::ZERO, Vec3::ZERO),
        ] {
            let out = outward(from, to);
            assert!(out.is_finite() && (out.length() - 1.0).abs() < 1e-5);
        }

        for drawn in [&body, &back, &opposite] {
            assert!(drawn.paths.iter().flatten().all(|point| point.is_finite()));
        }
    }

    #[test]
    fn reciprocal_arcs_part() {
        let shape = reciprocal();
        let (yaw, thrust) = (output(&shape, 0), output(&shape, 2));
        let there = |shape: &Shape| links_like(shape, Source::Neuron(yaw), thrust, true);
        let back = |shape: &Shape| links_like(shape, Source::Neuron(thrust), yaw, true);
        let body = layout(&shape);
        let (from, to) = (body.orbs[yaw], body.orbs[thrust]);
        let out = outward(from, to);
        assert!(from_axis((from + to) / 2.0) > ON_AXIS);
        assert_eq!(outward(to, from), out);

        let (fitted, raised) = (&body.paths[there(&shape)[0]], &body.paths[back(&shape)[0]]);
        assert_eq!((fitted.len(), raised.len()), (5, 5));
        assert_eq!((fitted[0], fitted[4]), (from, to));
        assert_eq!((raised[0], raised[4]), (to, from));
        assert!(close(raised[2], fitted[2] + out * 1.2));
        for point in 1..4 {
            let apart = raised[4 - point].distance(fitted[point]);
            assert!(apart > 0.8, "{point}: {apart}");
        }
        for arc in [fitted, raised] {
            assert!(clearance(body.hull, arc[2]) <= -ARC_MARGIN + 1e-4);
        }
        assert_eq!(assert_arcs_leave_the_glass(&shape), 2);
        assert_eq!(body.hull, layout(&fresh()).hull);

        let mut swapped = shape.clone();
        let last = swapped.links.len() - 1;
        swapped.links.swap(last - 1, last);
        let turned = layout(&swapped);
        let inner = &turned.paths[back(&swapped)[0]];
        for point in 0..5 {
            assert!(close(inner[point], fitted[4 - point]), "{point}");
        }
        assert!(close(
            turned.paths[there(&swapped)[0]][2],
            fitted[2] + out * 1.2
        ));

        let mut tripled = shape.clone();
        tripled.links.push((Source::Neuron(yaw), thrust, true));
        let thrice = layout(&tripled);
        let [first, third] = there(&tripled)[..] else {
            panic!("the arc is doubled once");
        };
        assert_eq!(&thrice.paths[first], fitted);
        assert_eq!(&thrice.paths[back(&tripled)[0]], raised);
        assert!(close(thrice.paths[third][2], fitted[2] + out * 2.4));
        assert_eq!(assert_arcs_leave_the_glass(&tripled), 3);

        let mut level = wide(2);
        let (left, right) = (neuron_with_id(&level, 3), neuron_with_id(&level, 4));
        level.links.extend([
            (Source::Neuron(left), right, true),
            (Source::Neuron(right), left, true),
        ]);
        let drawn = layout(&level);
        let (from, to) = (drawn.orbs[left], drawn.orbs[right]);
        let over = outward(from, to);
        assert!(from_axis((from + to) / 2.0) < ON_AXIS);
        assert_eq!(outward(to, from), over);
        let across = &drawn.paths[links_like(&level, Source::Neuron(left), right, true)[0]];
        let home = &drawn.paths[links_like(&level, Source::Neuron(right), left, true)[0]];
        assert!(close(home[2], across[2] + over * 1.2));
        assert_eq!(assert_arcs_leave_the_glass(&level), 2);
    }

    #[test]
    fn recurrent_arcs_leave_the_glass() {
        let shape = tangled();
        let body = layout(&shape);
        let (near, far) = (neuron_with_id(&shape, 3), neuron_with_id(&shape, 4));
        let (yaw, pitch) = (output(&shape, 0), output(&shape, 1));

        let mut pair = wide(2);
        pair.links.push((Source::Neuron(1), 2, true));
        let mut doubled = shape.clone();
        doubled.links.push((Source::Neuron(yaw), pitch, true));
        assert_eq!(assert_arcs_leave_the_glass(&shape), 2);
        assert_eq!(assert_arcs_leave_the_glass(&looped(8)), 1);
        assert_eq!(assert_arcs_leave_the_glass(&pair), 1);
        assert_eq!(assert_arcs_leave_the_glass(&doubled), 3);

        assert_a_third_stays_inside(&shape, yaw, pitch);
        assert_a_third_stays_inside(&looped(8), 1, 2);

        let twice = layout(&doubled);
        let [first, second] = links_like(&doubled, Source::Neuron(yaw), pitch, true)[..] else {
            panic!("the arc is doubled once");
        };
        let out = outward(twice.orbs[yaw], twice.orbs[pitch]);
        assert!(close(
            twice.paths[second][2],
            twice.paths[first][2] + out * 1.2
        ));
        assert!(
            clearance(twice.hull, twice.paths[second][2])
                < clearance(twice.hull, twice.paths[first][2])
        );

        let arc = links_like(&shape, Source::Neuron(near), far, true)[0];
        let mut lent = shape.clone();
        lent.links.insert(arc, (Source::Neuron(near), far, false));
        let drawn = layout(&lent);
        assert_eq!(drawn.paths[arc], vec![body.orbs[near], body.orbs[far]]);
        assert_eq!(drawn.paths[arc + 1], body.paths[arc]);

        assert_eq!(layout(&looped(8)).hull, layout(&deep(8)).hull);
        assert_eq!(body.hull, layout(&without_recurrent(&shape)).hull);
    }

    #[test]
    fn every_orb_clears_the_glass() {
        for shape in [fresh(), deep(8), deep(20), wide(20), tangled()] {
            let body = layout(&shape);
            assert!(orbs_clear(&shape, &body, body.hull));
            assert_eq!(body.hull.y, 44.0 + 8.0 * deepest(&shape) as f32);
            let tighter = Vec2::new(body.hull.x / 1.02, body.hull.y);
            assert!(body.hull.x == 16.0 || !orbs_clear(&shape, &body, tighter));
            assert!(body.hull.x >= 16.0);
        }

        let shape = deep(20);
        let body = layout(&shape);
        let foremost = body.orbs[neuron_with_id(&shape, 22)];
        assert!(foremost.z < HULL_POINTS[1].z * body.hull.y);
        assert!(body.hull.x > 16.0);

        let behind_the_nose = Vec3::new(0.0, 0.0, -20.0);
        let inside = clearance(FRESH_HULL, behind_the_nose);
        assert!(inside > 0.0 && inside < 2.0, "{inside}");
        assert!(clearance(FRESH_HULL, behind_the_nose + Vec3::X * 6.0) < 0.0);
        assert!(clearance(FRESH_HULL, behind_the_nose + Vec3::Y * 6.0) < 0.0);
    }

    #[test]
    fn the_hull_is_a_spindle() {
        let size = Vec3::new(FRESH_HULL.x, FRESH_HULL.x, FRESH_HULL.y);
        let edges: HashSet<(usize, usize)> = HULL_EDGES
            .iter()
            .map(|&(a, b)| (a.min(b), a.max(b)))
            .collect();
        assert_eq!((HULL_POINTS.len(), HULL_FACES.len()), (20, 36));
        assert_eq!(edges.len(), 42);
        assert!(edges.iter().all(|&(a, b)| a != b && b < 20));
        for face in HULL_FACES {
            let (normal, on_plane) = face_normal(face, size);
            let middle = face
                .iter()
                .map(|&point| HULL_POINTS[point] * size)
                .sum::<Vec3>()
                / 3.0;
            assert!(normal.truncate().dot(middle.truncate()) > 0.0, "{face:?}");
            for point in HULL_POINTS {
                assert!(normal.dot(point * size - on_plane) < 1e-4, "{face:?}");
            }
            let sides = [(0, 1), (1, 2), (2, 0)]
                .iter()
                .filter(|&&(a, b)| {
                    let (a, b) = (face[a], face[b]);
                    edges.contains(&(a.min(b), a.max(b)))
                })
                .count();
            assert!(sides >= 2, "{face:?}");
        }

        let mesh = hull_mesh();
        assert_eq!(mesh.count_vertices(), 108);
        assert!(mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_some());

        let widest = HULL_POINTS
            .iter()
            .map(|&point| from_axis(point * size))
            .fold(0.0, f32::max);
        assert!((widest - CREATURE_RADIUS).abs() < 1e-5);
        assert_eq!(HULL_POINTS[0] * size, Vec3::new(0.0, 0.0, -22.0));
        assert_eq!(HULL_POINTS[19] * size, Vec3::new(0.0, 0.0, 22.0));
        let middle = clearance(FRESH_HULL, Vec3::ZERO);
        assert!(middle > 0.0 && middle < 8.0);

        let mut stations = vec![HULL_POINTS[0].z];
        for ring in 0..3 {
            let points = &HULL_POINTS[1 + 6 * ring..7 + 6 * ring];
            let radius = points[0].y;
            assert!(points[0].x == 0.0 && radius > 0.0);
            for (k, point) in points.iter().enumerate() {
                let turn = k as f32 * TAU / 6.0;
                assert_eq!(point.z, points[0].z);
                assert!((from_axis(*point) - radius).abs() < 1e-6);
                assert!((point.x - radius * turn.sin()).abs() < 1e-6);
                assert!((point.y - radius * turn.cos()).abs() < 1e-6);
                assert_eq!(points[(6 - k) % 6], *point * Vec3::new(-1.0, 1.0, 1.0));
            }
            stations.push(points[0].z);
        }
        stations.push(HULL_POINTS[19].z);
        assert!(stations.windows(2).all(|pair| pair[0] < pair[1]));
        for end in [HULL_POINTS[0], HULL_POINTS[19]] {
            assert!(end.x == 0.0 && end.y == 0.0);
        }

        for x in [1.0, 4.0, 9.0] {
            for y in [-5.0, 0.0, 5.0] {
                for z in [-12.0, 0.0, 12.0] {
                    let right = clearance(FRESH_HULL, Vec3::new(x, y, z));
                    let left = clearance(FRESH_HULL, Vec3::new(-x, y, z));
                    assert!((right - left).abs() < 1e-4, "{x} {y} {z}");
                }
            }
        }
        assert!(clearance(FRESH_HULL, Vec3::new(9.0, 0.0, 0.0)) < 0.0);
    }

    #[test]
    fn the_tail_is_mounted_behind_the_outputs() {
        for shape in [fresh(), deep(4)] {
            let body = layout(&shape);
            for control in 0..CONTROL_COUNT {
                let orb = body.orbs[output(&shape, control)];
                assert_eq!(body.mounts[control], orb + Vec3::Z * OUTPUT_RADIUS);
            }
            let reached = tail_points(&body);
            assert_eq!(reached.len(), 32);
            assert!(reached.iter().all(|point| point.is_finite()));

            let astern = |part: std::ops::Range<usize>, mount: Vec3| {
                reached[part]
                    .iter()
                    .map(|point| point.z - mount.z)
                    .fold(f32::NEG_INFINITY, f32::max)
            };
            let spread = |part: std::ops::Range<usize>, way: Vec3, mount: Vec3| {
                let along: Vec<f32> = reached[part]
                    .iter()
                    .map(|&point| (point - mount).dot(way))
                    .collect();
                (
                    along.iter().copied().fold(f32::INFINITY, f32::min),
                    along.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                )
            };
            let [rudder, elevator, jet] = body.mounts;
            for (part, mount) in [(RUDDER, rudder), (ELEVATOR, elevator), (JET, jet)] {
                assert!(reached[part].iter().all(|point| point.z >= mount.z - 1e-5));
            }
            assert!((astern(RUDDER, rudder) - FIN_CHORD).abs() < 1e-5);
            assert!((astern(ELEVATOR, elevator) - FIN_CHORD).abs() < 1e-5);
            assert!((astern(JET, jet) - JET_LENGTH).abs() < 1e-5);

            let swung = FIN_CHORD * FIN_SWING.sin();
            let (left, right) = spread(RUDDER, Vec3::X, rudder);
            assert!((left + swung).abs() < 1e-5 && (right - swung).abs() < 1e-5);
            let (below, above) = spread(ELEVATOR, Vec3::Y, elevator);
            assert!((below + swung).abs() < 1e-5 && (above - swung).abs() < 1e-5);
            for (part, way, mount, reach) in [
                (RUDDER, Vec3::Y, rudder, FIN_SPAN),
                (ELEVATOR, Vec3::X, elevator, FIN_SPAN),
                (JET, Vec3::X, jet, JET_RADIUS),
                (JET, Vec3::Y, jet, JET_RADIUS),
            ] {
                let (least, most) = spread(part, way, mount);
                assert!((least + reach).abs() < 1e-5 && (most - reach).abs() < 1e-5);
            }

            let plates = [
                (RUDDER, rudder, Vec3::Y, rudder_turn as fn(f32) -> Quat),
                (ELEVATOR, elevator, Vec3::X, elevator_turn),
            ];
            for (part, mount, span, turn) in plates {
                let farthest_astern = astern(part.clone(), mount);
                let farthest_out = reached[part]
                    .iter()
                    .map(|&point| from_axis(point))
                    .fold(0.0, f32::max);
                for step in 0..=20 {
                    let swing = turn(step as f32 / 10.0 - 1.0);
                    for side in [-FIN_SPAN, FIN_SPAN] {
                        for chord in [0.0, FIN_CHORD] {
                            let corner = mount + swing * (span * side + Vec3::Z * chord);
                            assert!(corner.z - mount.z <= farthest_astern + 1e-5);
                            assert!(from_axis(corner) <= farthest_out + 1e-5);
                        }
                    }
                }
            }
        }

        assert!((rudder_turn(1.0) * Vec3::Z).x > 0.0);
        assert!((elevator_turn(1.0) * Vec3::Z).y > 0.0);
        assert_eq!(rudder_turn(0.0), Quat::IDENTITY);
        assert_eq!(elevator_turn(0.0), Quat::IDENTITY);
    }

    #[test]
    fn the_same_shape_gives_the_same_layout() {
        let shapes = [
            fresh(),
            deep(8),
            deep(20),
            wide(20),
            tangled(),
            looped(8),
            reciprocal(),
        ];
        for shape in shapes {
            assert_eq!(layout(&shape), layout(&shape.clone()));
        }
    }
}
