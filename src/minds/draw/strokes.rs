use bevy::color::{ColorToComponents, Mix};
use bevy::prelude::*;
use fluffy_penguin::activation::isrlu;

use super::effects::{flare, lunge_trail, respawn_ring, shards, shown_state, stalk};
use super::layout::{HULL_EDGES, HULL_POINTS, Layout};
use super::space::{light_from, to_scene};
use super::{BROW, Built, angler_pose, body_pose, body_scale, since};
use crate::minds::abyss::{Abyss, CONTROL_COUNT, sanitized};
use crate::minds::angler::AnglerState;
use crate::minds::body::{BodyPlan, Source};

pub(super) const POSITIVE: LinearRgba = LinearRgba::rgb(0.1, 0.85, 1.0);
pub(super) const NEGATIVE: LinearRgba = LinearRgba::rgb(1.0, 0.12, 0.75);
pub(super) const AMBER: LinearRgba = LinearRgba::rgb(1.0, 0.5, 0.04);
pub(super) const GOLD: LinearRgba = LinearRgba::rgb(1.0, 0.72, 0.18);
pub(super) const ANGLER_PINK: LinearRgba = LinearRgba::rgb(1.0, 0.2, 0.6);
pub(super) const RED: LinearRgba = LinearRgba::rgb(1.0, 0.06, 0.04);
pub(super) const PALE: LinearRgba = LinearRgba::rgb(0.6, 0.9, 1.0);
pub(super) const GLASS: LinearRgba = LinearRgba::rgb(0.4, 0.62, 1.0);

pub(super) const SILENT: f32 = 0.02;
pub(super) const FILAMENT_FLOOR: f32 = 0.3;
pub(super) const BEAD_FLOOR: f32 = 1.0;
pub(super) const BEAD_GAIN: f32 = 8.0;
pub(super) const BEAD_LENGTH: f32 = 1.6;
const EDGE_LEVEL: f32 = 0.3;
pub(super) const TENDRIL_FLOOR: f32 = 0.3;
const BEAD_PERIOD: u32 = 30;
const LINK_PHASE: f32 = 0.618_034;
const SLOT_PHASE: f32 = 0.381_966;
const ORB_REST: f32 = 0.45;

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub(super) enum Kind {
    Filament,
    Arc,
    Tendril,
    Bead,
    Edge,
    Stalk,
    Shard,
    Trail,
    Ring,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub(super) struct Stroke {
    pub(super) from: Vec3,
    pub(super) to: Vec3,
    pub(super) color: LinearRgba,
    pub(super) kind: Kind,
}

pub(super) struct Live<'a> {
    pub(super) senses: &'a [f32],
    pub(super) alpha: f32,
    pub(super) tick: u32,
    pub(super) slot: usize,
    pub(super) flare: f32,
}

pub(super) fn shade(hue: LinearRgba, level: f32) -> LinearRgba {
    LinearRgba::from_vec3(hue.to_vec3() * level)
}

pub(super) fn family(label: usize) -> LinearRgba {
    match label {
        0..=2 => GOLD,
        3..=5 => ANGLER_PINK,
        6 => RED,
        _ => PALE,
    }
}

fn hue_of_sign(value: f32) -> LinearRgba {
    if value < 0.0 { NEGATIVE } else { POSITIVE }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

pub(super) fn sense(live: &Live, label: usize) -> f32 {
    live.senses.get(label).copied().map_or(0.0, finite_or_zero)
}

pub(super) fn signal(plan: &BodyPlan, link: usize, live: &Live) -> f32 {
    if live.tick == 0 {
        return 0.0;
    }
    let link = &plan.links[link];
    let carried = match link.from {
        Source::Sensor(label) => isrlu(sense(live, label), live.alpha),
        Source::Neuron(neuron) => plan.neurons[neuron].value,
        Source::Bias => 1.0,
    };
    finite_or_zero(link.weight * carried)
}

pub(super) fn brightness(signal: f32) -> f32 {
    signal.abs() / (1.0 + signal.abs())
}

pub(super) fn lit(signal: f32) -> Option<f32> {
    (signal.abs() >= SILENT).then(|| brightness(signal))
}

pub(super) fn filament_level(lit: Option<f32>) -> f32 {
    FILAMENT_FLOOR + lit.unwrap_or(0.0)
}

pub(super) fn bead_level(brightness: f32) -> f32 {
    BEAD_FLOOR + BEAD_GAIN * brightness
}

pub(super) fn bead_place(tick: u32, link: usize, slot: usize) -> f32 {
    let phase = (LINK_PHASE * link as f32 + SLOT_PHASE * slot as f32).fract();
    ((tick % BEAD_PERIOD) as f32 / BEAD_PERIOD as f32 + phase).fract()
}

pub(super) fn length(path: &[Vec3]) -> f32 {
    path.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

pub(super) fn bead_ends(path: &[Vec3], place: f32) -> Option<[Vec3; 2]> {
    let centre = place.clamp(0.0, 1.0) * length(path);
    let mut walked = 0.0;
    let mut holder = None;
    for pair in path.windows(2) {
        let long = pair[0].distance(pair[1]);
        if long > 0.0 {
            holder = Some((pair[0], (pair[1] - pair[0]) / long, long, walked));
            walked += long;
            if centre < walked {
                break;
            }
        }
    }
    let (from, along, long, before) = holder?;
    let at = (centre - before).clamp(0.0, long);
    let rear = (at - BEAD_LENGTH / 2.0).max(0.0);
    let front = (at + BEAD_LENGTH / 2.0).min(long);
    Some([from + along * rear, from + along * front])
}

pub(super) fn orb_scale(value: f32, tick: u32) -> f32 {
    if tick == 0 || !value.is_finite() {
        return ORB_REST;
    }
    ORB_REST + (1.0 - ORB_REST) * value.abs().min(1.0)
}

pub(super) fn shown_controls(plan: &BodyPlan, tick: u32) -> [f32; CONTROL_COUNT] {
    let mut controls = [0.0; CONTROL_COUNT];
    if tick == 0 {
        return controls;
    }
    for root in &plan.neurons {
        if let Some(shown) = root.control.and_then(|control| controls.get_mut(control)) {
            *shown = root.value * root.weight;
        }
    }
    sanitized(controls)
}

pub(super) fn body_strokes(
    plan: &BodyPlan,
    layout: &Layout,
    live: &Live,
    body: &Transform,
    light: f32,
    out: &mut Vec<Stroke>,
) {
    let mut draw = |from: Vec3, to: Vec3, hue: LinearRgba, level: f32, kind: Kind| {
        out.push(Stroke {
            from: body.transform_point(from),
            to: body.transform_point(to),
            color: shade(hue, level * light),
            kind,
        });
    };

    let glass = Vec3::new(layout.hull.x, layout.hull.x, layout.hull.y);
    for (from, to) in HULL_EDGES {
        draw(
            HULL_POINTS[from] * glass,
            HULL_POINTS[to] * glass,
            GLASS,
            EDGE_LEVEL,
            Kind::Edge,
        );
    }

    for (label, points) in &layout.tendrils {
        let heard = if live.tick == 0 {
            0.0
        } else {
            sense(live, *label).abs()
        };
        let hue = family(*label).mix(&GOLD, live.flare);
        let level = (TENDRIL_FLOOR + heard).min(1.0);
        for pair in points.windows(2) {
            draw(pair[0], pair[1], hue, level, Kind::Tendril);
        }
    }

    for (index, (link, path)) in plan.links.iter().zip(&layout.paths).enumerate() {
        let signal = signal(plan, index, live);
        let lit = lit(signal);
        let (hue, kind) = if link.recurrent {
            (AMBER, Kind::Arc)
        } else {
            (hue_of_sign(link.weight), Kind::Filament)
        };
        for pair in path.windows(2) {
            draw(pair[0], pair[1], hue, filament_level(lit), kind);
        }
        let place = bead_place(live.tick, index, live.slot);
        if let Some((lit, [rear, front])) = lit.zip(bead_ends(path, place)) {
            draw(
                rear,
                front,
                hue_of_sign(signal),
                bead_level(lit),
                Kind::Bead,
            );
        }
    }
}

pub(super) fn frame_strokes(abyss: &Abyss, bodies: &[Built], eye: Vec3, out: &mut Vec<Stroke>) {
    out.clear();
    let tick = abyss.tick;
    for (slot, (creature, built)) in abyss.creatures.iter().zip(bodies).enumerate() {
        let body = body_pose(creature, built.plan.genes, tick);
        let light = light_from(eye, body.translation);
        if light > 0.0 {
            let live = Live {
                senses: &built.senses,
                alpha: built.alpha,
                tick,
                slot,
                flare: flare(since(creature.last_meal, tick)),
            };
            body_strokes(&built.plan, &built.layout, &live, &body, light, out);
        }
        if let Some((_, place)) = creature.last_catch {
            let (place, caught) = (to_scene(place), since(creature.last_catch, tick));
            let shard_light = light_from(eye, place);
            if shard_light > 0.0 {
                shards(place, caught, shard_light, out);
            }
            if light > 0.0 {
                let reach = body_scale(built.plan.genes) * built.layout.hull.y / 2.0;
                respawn_ring(body.translation, reach, caught, light, out);
            }
        }
    }
    for angler in &abyss.anglers {
        let body = angler_pose(angler);
        let light = light_from(eye, body.translation);
        if light <= 0.0 {
            continue;
        }
        let lure = to_scene(angler.lure());
        stalk(body.transform_point(BROW), lure, light, out);
        if let (AnglerState::Lunging, Some(lunge)) = (shown_state(angler, tick), &angler.lunge) {
            lunge_trail(to_scene(lunge.from), body.translation, light, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::abyss::{SENSE_COUNT, frame};
    use crate::minds::angler::{ANGLER_RADIUS, Lunge};
    use crate::minds::body::Link;
    use crate::minds::draw::effects::SHARD_REACH;
    use crate::minds::draw::layout::layout;
    use crate::minds::draw::samples::{
        fresh, grown, links_like, neuron_with_id, output, plan, reciprocal, rest,
        strike_that_catches_at_once, tangled,
    };
    use crate::minds::draw::space::{EYE, body_transform, light_at};
    use crate::world::{WORLD_SIZE, World};

    const HUES: [LinearRgba; 8] = [
        POSITIVE,
        NEGATIVE,
        AMBER,
        GOLD,
        ANGLER_PINK,
        RED,
        PALE,
        GLASS,
    ];
    const LOUD: [f32; SENSE_COUNT] = [0.9, -0.8, 0.7, -0.6, 0.5, 1.0, 1.0, -0.4, 0.3, -0.9, 1.0];
    const EVEN: [f32; SENSE_COUNT] = [0.5; SENSE_COUNT];

    fn live(senses: &[f32], tick: u32) -> Live<'_> {
        Live {
            senses,
            alpha: 1.0,
            tick,
            slot: 0,
            flare: 0.0,
        }
    }

    fn pose() -> Transform {
        body_transform(Vec3::new(100.0, 200.0, 300.0), frame(1.0, 0.4).forward, 1.3)
    }

    fn drawn_under(plan: &BodyPlan, live: &Live, light: f32) -> Vec<Stroke> {
        let mut out = Vec::new();
        body_strokes(plan, &layout(&plan.shape()), live, &pose(), light, &mut out);
        out
    }

    fn drawn(plan: &BodyPlan, live: &Live) -> Vec<Stroke> {
        drawn_under(plan, live, 1.0)
    }

    fn of_kind(strokes: &[Stroke], kind: Kind) -> Vec<Stroke> {
        strokes
            .iter()
            .copied()
            .filter(|stroke| stroke.kind == kind)
            .collect()
    }

    fn by_link(plan: &BodyPlan, strokes: &[Stroke]) -> Vec<(Vec<Stroke>, Option<Stroke>)> {
        let mut rest = strokes
            .iter()
            .copied()
            .skip_while(|stroke| matches!(stroke.kind, Kind::Edge | Kind::Tendril))
            .peekable();
        let per_link: Vec<_> = layout(&plan.shape())
            .paths
            .iter()
            .map(|path| {
                let segments: Vec<Stroke> = rest.by_ref().take(path.len() - 1).collect();
                assert_eq!(segments.len(), path.len() - 1);
                assert!(
                    segments
                        .iter()
                        .all(|stroke| matches!(stroke.kind, Kind::Filament | Kind::Arc))
                );
                (segments, rest.next_if(|stroke| stroke.kind == Kind::Bead))
            })
            .collect();
        assert_eq!(rest.next(), None);
        per_link
    }

    fn rgb(color: LinearRgba) -> [f32; 3] {
        [color.red, color.green, color.blue]
    }

    fn brighter(a: LinearRgba, b: LinearRgba, hue: LinearRgba) -> bool {
        let lit: Vec<bool> = (0..3)
            .map(|channel| match rgb(hue)[channel] > 0.0 {
                true => rgb(a)[channel] > rgb(b)[channel],
                false => rgb(a)[channel] == 0.0 && rgb(b)[channel] == 0.0,
            })
            .collect();
        lit.iter().all(|&held| held) && rgb(hue).iter().any(|&channel| channel > 0.0)
    }

    fn to_polyline(point: Vec3, path: &[Vec3]) -> f32 {
        path.windows(2)
            .map(|pair| {
                let (from, along) = (pair[0], pair[1] - pair[0]);
                let reach = ((point - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                point.distance(from + along * reach)
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn with_bias(weight: f32) -> (BodyPlan, usize) {
        let mut body = plan(&tangled());
        let bias = body
            .links
            .iter()
            .position(|link| link.from == Source::Bias)
            .expect("the tangled plan has a bias");
        body.links[bias].weight = weight;
        (body, bias)
    }

    #[test]
    fn a_fresh_body_is_its_network() {
        let body = plan(&fresh());
        let placed = layout(&fresh());
        let strokes = drawn(&body, &live(&EVEN, 7));
        assert_eq!(of_kind(&strokes, Kind::Edge).len(), 42);
        assert_eq!(of_kind(&strokes, Kind::Tendril).len(), 44);
        assert_eq!(of_kind(&strokes, Kind::Arc).len(), 0);
        let filaments = of_kind(&strokes, Kind::Filament);
        assert_eq!(filaments.len(), 33);
        for ((stroke, link), path) in filaments.iter().zip(&body.links).zip(&placed.paths) {
            let Source::Sensor(label) = link.from else {
                panic!("a fresh link comes from a sense");
            };
            let root = placed.roots[label].expect("a read sense has a root");
            assert_eq!(stroke.from, pose().transform_point(root));
            assert_eq!(stroke.to, pose().transform_point(placed.orbs[link.to]));
            assert_eq!((path[0], path[1]), (root, placed.orbs[link.to]));
        }
        assert_eq!(of_kind(&strokes, Kind::Bead).len(), 33);
        let kinds: Vec<Kind> = strokes.iter().map(|stroke| stroke.kind).collect();
        assert!(kinds[..42].iter().all(|&kind| kind == Kind::Edge));
        assert!(kinds[42..86].iter().all(|&kind| kind == Kind::Tendril));
        for pair in kinds[86..].chunks(2) {
            assert_eq!(pair, [Kind::Filament, Kind::Bead]);
        }

        let mut pruned = body.clone();
        pruned.sensors.retain(|&label| label != 4);
        pruned.links.retain(|link| link.from != Source::Sensor(4));
        let strokes = drawn(&pruned, &live(&EVEN, 7));
        let slot = pose().transform_point(placed.roots[4].unwrap());
        assert_eq!(of_kind(&strokes, Kind::Edge).len(), 42);
        assert_eq!(of_kind(&strokes, Kind::Tendril).len(), 40);
        assert_eq!(of_kind(&strokes, Kind::Filament).len(), 30);
        assert!(strokes.iter().all(|stroke| stroke.from != slot));
    }

    #[test]
    fn the_signal_is_what_the_link_delivers() {
        let shape = tangled();
        let mut body = plan(&shape);
        let (near, far, yaw) = (
            neuron_with_id(&shape, 3),
            neuron_with_id(&shape, 4),
            output(&shape, 0),
        );
        let sensed = links_like(&shape, Source::Sensor(3), far, false)[0];
        let [nested, jumper] = links_like(&shape, Source::Neuron(near), yaw, false)[..] else {
            panic!("the nested link is doubled once");
        };
        let recurrent = links_like(&shape, Source::Neuron(near), far, true)[0];
        let own = links_like(&shape, Source::Neuron(near), near, true)[0];
        let bias = links_like(&shape, Source::Bias, near, false)[0];
        for (link, weight) in [
            (sensed, 0.7),
            (nested, -0.4),
            (jumper, 0.9),
            (recurrent, 1.5),
            (own, -2.0),
            (bias, -0.3),
        ] {
            body.links[link].weight = weight;
        }
        body.neurons[near].value = -0.6;

        let mut senses = LOUD;
        senses[3] = -0.6;
        let mut heard = live(&senses, 7);
        assert_eq!(sense(&heard, 3), -0.6);
        assert_eq!(signal(&body, sensed, &heard), 0.7 * isrlu(-0.6, 1.0));
        heard.alpha = 3.0;
        assert_eq!(signal(&body, sensed, &heard), 0.7 * isrlu(-0.6, 3.0));
        assert_ne!(isrlu(-0.6, 1.0), isrlu(-0.6, 3.0));
        assert_eq!(signal(&body, nested, &heard), -0.4 * -0.6);
        assert_eq!(signal(&body, jumper, &heard), 0.9 * -0.6);
        assert_eq!(signal(&body, recurrent, &heard), 1.5 * -0.6);
        assert_eq!(signal(&body, own, &heard), -2.0 * -0.6);
        assert_eq!(signal(&body, bias, &heard), -0.3);
        heard.tick = 0;
        for link in [sensed, nested, jumper, recurrent, own, bias] {
            assert_eq!(signal(&body, link, &heard), 0.0);
        }

        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            body.neurons[near].value = value;
            assert_eq!(signal(&body, nested, &live(&senses, 7)), 0.0);
        }
        body.neurons[near].value = 0.5;
        body.links[bias].weight = f32::NAN;
        assert_eq!(signal(&body, bias, &live(&senses, 7)), 0.0);
        body.links[bias].weight = 0.5;

        body.links[sensed].weight = 1.0;
        for invalid in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            senses[3] = invalid;
            for alpha in [1.0, 3.0] {
                let heard = Live {
                    alpha,
                    ..live(&senses, 7)
                };
                assert_eq!(sense(&heard, 3), 0.0);
                assert_eq!(signal(&body, sensed, &heard), 0.0);
                let (filament, bead) = &by_link(&body, &drawn(&body, &heard))[sensed];
                assert_eq!(*bead, None);
                assert_eq!(filament[0].color, shade(POSITIVE, FILAMENT_FLOOR));
            }
        }
        assert_eq!(sense(&live(&senses, 7), SENSE_COUNT + 5), 0.0);
    }

    #[test]
    fn a_silent_link_has_no_bead() {
        for weight in [0.0, 0.0199, -0.0199] {
            let (body, bias) = with_bias(weight);
            let (filament, bead) = &by_link(&body, &drawn(&body, &live(&LOUD, 7)))[bias];
            let (at_rest, _) = &by_link(&body, &drawn(&body, &live(&LOUD, 0)))[bias];
            let hue = if weight < 0.0 { NEGATIVE } else { POSITIVE };
            assert_eq!(*bead, None, "{weight}");
            assert_eq!(filament[0].color, at_rest[0].color);
            assert_eq!(filament[0].color, shade(hue, FILAMENT_FLOOR));
        }
        for (weight, hue) in [(0.02, POSITIVE), (-0.02, NEGATIVE)] {
            let (body, bias) = with_bias(weight);
            let (filament, bead) = &by_link(&body, &drawn(&body, &live(&LOUD, 7)))[bias];
            let bead = bead.expect("a link at the cutoff carries a bead");
            assert_eq!(bead.color, shade(hue, bead_level(brightness(0.02))));
            assert!(brighter(filament[0].color, shade(hue, FILAMENT_FLOOR), hue));
        }
        assert_eq!(lit(0.0199), None);
        assert_eq!(lit(-0.0199), None);
        assert_eq!(lit(0.0), None);
        assert_eq!(lit(0.02), Some(brightness(0.02)));
        assert_eq!(lit(-0.02), Some(brightness(0.02)));
        assert_eq!(filament_level(None), FILAMENT_FLOOR);
        assert!(filament_level(lit(0.02)) > FILAMENT_FLOOR);

        let shape = tangled();
        let mut body = plan(&shape);
        let far = neuron_with_id(&shape, 4);
        let sensed = links_like(&shape, Source::Sensor(3), far, false)[0];
        body.links[sensed].weight = 1.0;
        let mut senses = LOUD;
        senses[3] = 0.01;
        let (filament, bead) = &by_link(&body, &drawn(&body, &live(&senses, 7)))[sensed];
        assert_eq!(*bead, None);
        assert_eq!(filament[0].color, shade(POSITIVE, FILAMENT_FLOOR));

        let levels: Vec<(LinearRgba, LinearRgba)> = [0.05, 0.4, 3.0]
            .into_iter()
            .map(|weight| {
                let (body, bias) = with_bias(weight);
                let (filament, bead) = &by_link(&body, &drawn(&body, &live(&LOUD, 7)))[bias];
                (filament[0].color, bead.unwrap().color)
            })
            .collect();
        for pair in levels.windows(2) {
            assert!(brighter(pair[1].0, pair[0].0, POSITIVE));
            assert!(brighter(pair[1].1, pair[0].1, POSITIVE));
        }

        let near = neuron_with_id(&shape, 3);
        let nested = links_like(&shape, Source::Neuron(near), output(&shape, 0), false)[0];
        for (weight, value, bead_hue, filament_hue) in [
            (-0.8, -0.5, POSITIVE, NEGATIVE),
            (0.8, -0.5, NEGATIVE, POSITIVE),
            (-0.8, 0.5, NEGATIVE, NEGATIVE),
            (0.8, 0.5, POSITIVE, POSITIVE),
        ] {
            let mut body = plan(&shape);
            body.links[nested].weight = weight;
            body.neurons[near].value = value;
            let (filament, bead) = &by_link(&body, &drawn(&body, &live(&LOUD, 7)))[nested];
            let level = brightness(weight * value);
            assert_eq!(bead.unwrap().color, shade(bead_hue, bead_level(level)));
            assert_eq!(
                filament[0].color,
                shade(filament_hue, filament_level(Some(level)))
            );
        }
    }

    #[test]
    fn a_tendril_follows_its_sense() {
        let body = plan(&fresh());
        let tendrils = |senses: &[f32], flare: f32| {
            let heard = Live {
                flare,
                ..live(senses, 7)
            };
            of_kind(&drawn(&body, &heard), Kind::Tendril)
        };
        let of_label = |strokes: &[Stroke], label: usize| strokes[4 * label].color;

        let quiet = tendrils(&[0.0; SENSE_COUNT], 0.0);
        let low = tendrils(&[0.2; SENSE_COUNT], 0.0);
        let high = tendrils(&[0.6; SENSE_COUNT], 0.0);
        let negative = tendrils(&[-0.6; SENSE_COUNT], 0.0);
        let flared = tendrils(&[0.6; SENSE_COUNT], 1.0);
        let saturated = tendrils(&[5.0; SENSE_COUNT], 0.0);
        for label in 0..SENSE_COUNT {
            let hue = family(label);
            assert_eq!(of_label(&quiet, label), shade(hue, 0.3));
            assert_eq!(of_label(&low, label), shade(hue, 0.3 + 0.2));
            assert_eq!(of_label(&high, label), shade(hue, 0.3 + 0.6));
            assert!(brighter(
                of_label(&low, label),
                of_label(&quiet, label),
                hue
            ));
            assert!(brighter(of_label(&high, label), of_label(&low, label), hue));
            assert_eq!(of_label(&negative, label), of_label(&high, label));
            assert_eq!(of_label(&saturated, label), shade(hue, 1.0));
            assert_eq!(of_label(&flared, label), shade(GOLD, 0.3 + 0.6));
            for segment in 0..4 {
                assert_eq!(high[4 * label + segment].color, of_label(&high, label));
            }
        }
        assert_eq!([family(0), family(1), family(2)], [GOLD; 3]);
        assert_eq!([family(3), family(4), family(5)], [ANGLER_PINK; 3]);
        assert_eq!(family(6), RED);
        assert_eq!([family(7), family(8), family(9), family(10)], [PALE; 4]);

        for invalid in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            for stroke in tendrils(&[invalid; SENSE_COUNT], 0.0) {
                let label = (0..SENSE_COUNT)
                    .find(|&label| stroke.color == shade(family(label), 0.3))
                    .expect("an invalid sense leaves its tendril at the floor");
                assert!(rgb(stroke.color).iter().all(|channel| channel.is_finite()));
                assert!(label < SENSE_COUNT);
            }
        }
    }

    #[test]
    fn beads_ride_the_tick() {
        for (link, slot) in [(0, 0), (3, 1), (17, 39), (250, 7)] {
            for tick in 0..5000 {
                let place = bead_place(tick, link, slot);
                assert!((0.0..1.0).contains(&place));
                assert_eq!(bead_place(tick + 30, link, slot), place);
            }
            for tick in 0..60 {
                let step = bead_place(tick + 1, link, slot) - bead_place(tick, link, slot);
                assert!((step.rem_euclid(1.0) - 1.0 / 30.0).abs() < 1e-5);
            }
        }
        assert_ne!(bead_place(5, 0, 0), bead_place(5, 1, 0));
        assert_ne!(bead_place(5, 0, 0), bead_place(5, 0, 1));

        let (source, target) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(9.0, -4.0, 6.0));
        let straight = [source, target];
        let along =
            |point: Vec3| (point - source).dot(target - source) / source.distance_squared(target);
        let visits: Vec<f32> = (0..30)
            .map(|tick| {
                let [rear, front] = bead_ends(&straight, bead_place(tick, 0, 0)).unwrap();
                assert!(to_polyline(rear, &straight) < 1e-4);
                assert!(to_polyline(front, &straight) < 1e-4);
                assert!(along(front) > along(rear));
                along((rear + front) / 2.0)
            })
            .collect();
        assert!(visits.windows(2).all(|pair| pair[1] > pair[0]));
        assert!(visits[0] < 0.05 && visits[29] > 0.9);

        let shape = tangled();
        let placed = layout(&shape);
        let (near, far, yaw) = (
            neuron_with_id(&shape, 3),
            neuron_with_id(&shape, 4),
            output(&shape, 0),
        );
        let bowed = links_like(&shape, Source::Neuron(near), yaw, false)[1];
        let arc = links_like(&shape, Source::Neuron(near), far, true)[0];
        let own = links_like(&shape, Source::Neuron(near), near, true)[0];
        for (link, points) in [(bowed, 3), (arc, 5), (own, 5)] {
            let path = &placed.paths[link];
            assert_eq!(path.len(), points);
            let total = length(path);
            let joints: Vec<f32> = path
                .windows(2)
                .scan(0.0, |walked, pair| {
                    *walked += pair[0].distance(pair[1]);
                    Some(*walked)
                })
                .chain([0.0])
                .collect();
            let places = (0..30)
                .map(|tick| bead_place(tick, link, 0))
                .chain((0..=200).map(|step| step as f32 / 200.0));
            for place in places {
                let [rear, front] = bead_ends(path, place).unwrap();
                for step in 0..=4 {
                    let on_bead = rear.lerp(front, step as f32 / 4.0);
                    assert!(to_polyline(on_bead, path) < 1e-3, "{link} {place}");
                }
                let long = rear.distance(front);
                assert!(long > 0.0 && long <= BEAD_LENGTH + 1e-4, "{link} {place}");
                let centre = place * total;
                if joints
                    .iter()
                    .all(|joint| (joint - centre).abs() >= 0.8 + 1e-3)
                {
                    assert!((long - BEAD_LENGTH).abs() < 1e-3, "{link} {place}");
                }
            }
            assert!((bead_ends(path, -3.0).unwrap()[0]).distance(path[0]) < 1e-5);
            assert!((bead_ends(path, 7.0).unwrap()[1]).distance(path[points - 1]) < 1e-5);
        }

        let corner = [Vec3::ZERO, Vec3::X * 2.0, Vec3::new(2.0, 2.0, 0.0)];
        assert_eq!(
            bead_ends(&corner, 0.5),
            Some([corner[1], corner[1] + Vec3::Y * 0.8])
        );
        assert_eq!(
            bead_ends(&corner, 1.0),
            Some([corner[2] - Vec3::Y * 0.8, corner[2]])
        );

        assert_eq!(bead_ends(&[source, source], 0.5), None);
        assert_eq!(bead_ends(&[source], 0.5), None);
        assert_eq!(bead_ends(&[], 0.5), None);
        assert_eq!(length(&[source, source]), 0.0);
        assert!((length(&[source, target, source]) - 2.0 * source.distance(target)).abs() < 1e-4);
        let [rear, front] = bead_ends(&[source, source, target], 0.0).unwrap();
        assert!(rear == source && front.distance(source) > 0.0);
    }

    #[test]
    fn reciprocal_arcs_each_carry_their_bead() {
        let shape = reciprocal();
        let body = plan(&shape);
        let (yaw, thrust) = (output(&shape, 0), output(&shape, 2));
        let there = links_like(&shape, Source::Neuron(yaw), thrust, true)[0];
        let back = links_like(&shape, Source::Neuron(thrust), yaw, true)[0];
        let per_link = by_link(&body, &drawn(&body, &live(&LOUD, 7)));
        let joints = |link: usize| -> Vec<Vec3> {
            let (segments, _) = &per_link[link];
            assert_eq!(segments.len(), 4);
            assert!(segments.iter().all(|stroke| stroke.kind == Kind::Arc));
            let last = segments[segments.len() - 1].to;
            segments
                .iter()
                .map(|stroke| stroke.from)
                .chain([last])
                .collect()
        };
        let (fitted, raised) = (joints(there), joints(back));
        assert!(fitted[2].distance(raised[2]) > 1.5);
        for (link, own, other) in [(there, &fitted, &raised), (back, &raised, &fitted)] {
            let bead = per_link[link].1.expect("a lit arc carries a bead");
            assert!(bead.from.distance(bead.to) > 0.0);
            let middle = (bead.from + bead.to) / 2.0;
            assert!(to_polyline(bead.from, own) < 1e-3 && to_polyline(bead.to, own) < 1e-3);
            assert!(to_polyline(middle, other) > 1e-2);
        }
    }

    #[test]
    fn a_bead_is_a_pulse() {
        for step in 0..50 {
            let signal = SILENT * (100.0 / SILENT).powf(step as f32 / 49.0);
            let level = lit(signal).expect("a signal at or above the cutoff is lit");
            assert!(bead_level(level) > filament_level(Some(level)) + 0.3);
        }
        for (hue, sign) in [(POSITIVE, 1.0), (NEGATIVE, -1.0)] {
            for strength in [0.02, 50.0] {
                for light in [1.0, 0.4] {
                    let (body, bias) = with_bias(sign * strength);
                    let strokes = drawn_under(&body, &live(&LOUD, 7), light);
                    let (filament, bead) = &by_link(&body, &strokes)[bias];
                    let bead = bead.expect("a lit link carries a bead");
                    assert!(brighter(bead.color, filament[0].color, hue));
                    assert!(bead.from.distance(bead.to) <= BEAD_LENGTH * 1.3 + 1e-4);
                    assert!(bead.from.distance(bead.to) > 0.0);
                }
            }
        }
    }

    #[test]
    fn brightness_never_touches_alpha() {
        for hue in HUES {
            assert!(hue.alpha == 1.0 && rgb(hue).iter().any(|&channel| channel > 0.0));
            assert!(rgb(hue).iter().all(|&channel| channel >= 0.0));
            assert_eq!(shade(hue, 1.0), hue);
            for level in [0.0, 0.02, 0.5, 1.0, 4.5] {
                let shaded = shade(hue, level);
                assert_eq!(shaded.alpha, 1.0);
                assert_eq!(rgb(shaded), rgb(hue).map(|channel| channel * level));
            }
        }
        let faint = LinearRgba::new(0.2, 0.4, 0.6, 0.3);
        assert_eq!(shade(faint, 0.5), LinearRgba::new(0.1, 0.2, 0.3, 1.0));

        let mut bodies = [plan(&tangled()), grown(100, 10)];
        for body in &mut bodies {
            for (nth, neuron) in body.neurons.iter_mut().enumerate() {
                neuron.value = [0.9, -0.7, 0.3][nth % 3];
            }
            for (nth, link) in body.links.iter_mut().enumerate() {
                link.weight = [1.5, -2.0, 0.4, -0.1][nth % 4];
            }
            for light in [1.0, 0.5, 0.0] {
                for tick in [0, 7] {
                    for flare in [0.0, 1.0] {
                        let heard = Live {
                            flare,
                            ..live(&LOUD, tick)
                        };
                        let strokes = drawn_under(body, &heard, light);
                        assert!(!strokes.is_empty());
                        for stroke in strokes {
                            assert_eq!(stroke.color.alpha, 1.0);
                            assert!(
                                rgb(stroke.color)
                                    .iter()
                                    .all(|channel| channel.is_finite() && *channel >= 0.0)
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn orbs_swell_with_their_output() {
        assert_eq!(orb_scale(0.0, 7), 0.45);
        for full in [1.0, -1.0, 7.0, -7.0] {
            assert_eq!(orb_scale(full, 7), 1.0);
        }
        let rising: Vec<f32> = (0..=10)
            .map(|step| orb_scale(step as f32 / 10.0, 7))
            .collect();
        assert!(rising.windows(2).all(|pair| pair[1] > pair[0]));
        assert_eq!(orb_scale(-0.4, 7), orb_scale(0.4, 7));
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(orb_scale(invalid, 7), 0.45);
        }
        assert_eq!(orb_scale(0.8, 0), 0.45);
    }

    #[test]
    fn controls_shown_are_the_engines() {
        let shape = fresh();
        let mut body = plan(&shape);
        let set = |body: &mut BodyPlan, control: usize, value: f32, weight: f32| {
            let root = &mut body.neurons[output(&shape, control)];
            (root.value, root.weight) = (value, weight);
        };
        set(&mut body, 0, 0.25, 2.0);
        set(&mut body, 1, 0.75, -4.0);
        set(&mut body, 2, -0.5, -4.0);
        assert_eq!(shown_controls(&body, 7), [0.5, -1.0, 1.0]);
        assert_eq!(shown_controls(&body, 0), [0.0; 3]);

        set(&mut body, 0, f32::NAN, 2.0);
        set(&mut body, 1, f32::INFINITY, 1.0);
        set(&mut body, 2, 1.0, f32::NEG_INFINITY);
        assert_eq!(shown_controls(&body, 7), [0.0; 3]);

        set(&mut body, 0, 0.25, 2.0);
        set(&mut body, 1, -0.25, 2.0);
        set(&mut body, 2, 0.125, 2.0);
        for (neuron, id) in body.neurons.iter_mut().zip([5, 9, 2]) {
            neuron.id = id;
        }
        assert_eq!(shown_controls(&body, 7), [0.5, -0.5, 0.25]);
        body.neurons.swap(0, 2);
        assert_eq!(shown_controls(&body, 7), [0.5, -0.5, 0.25]);
        body.neurons.retain(|neuron| neuron.control != Some(1));
        assert_eq!(shown_controls(&body, 7), [0.5, 0.0, 0.25]);
    }

    #[test]
    fn weights_move_nothing() {
        for shape in [tangled(), grown(100, 10).shape()] {
            let calm = plan(&shape);
            let mut wild = calm.clone();
            for (nth, neuron) in wild.neurons.iter_mut().enumerate() {
                (neuron.value, neuron.weight) = ([0.9, -0.7, 0.0][nth % 3], -1.5);
            }
            for (nth, link) in wild.links.iter_mut().enumerate() {
                link.weight = [1.5, -2.0, 0.0, -0.01][nth % 4];
            }
            let still = |body: &BodyPlan, senses: &[f32]| -> Vec<(Vec3, Vec3, Kind)> {
                drawn(body, &live(senses, 7))
                    .iter()
                    .filter(|stroke| stroke.kind != Kind::Bead)
                    .map(|stroke| (stroke.from, stroke.to, stroke.kind))
                    .collect()
            };
            let (before, after) = (still(&calm, &EVEN), still(&wild, &LOUD));
            assert_eq!(before, after);
            for kind in [Kind::Edge, Kind::Tendril, Kind::Filament, Kind::Arc] {
                assert!(before.iter().any(|&(_, _, found)| found == kind));
            }
        }
    }

    #[test]
    fn nothing_is_lit_at_tick_0() {
        for mut body in [plan(&tangled()), grown(100, 10)] {
            for (nth, link) in body.links.iter_mut().enumerate() {
                link.weight = [1.5, -2.0][nth % 2];
            }
            let strokes = drawn(&body, &live(&LOUD, 0));
            assert_eq!(of_kind(&strokes, Kind::Bead).len(), 0);
            assert!(!of_kind(&strokes, Kind::Arc).is_empty());
            for stroke in of_kind(&strokes, Kind::Arc) {
                assert_eq!(stroke.color, shade(AMBER, FILAMENT_FLOOR));
            }
            for stroke in of_kind(&strokes, Kind::Filament) {
                assert!(
                    [POSITIVE, NEGATIVE]
                        .iter()
                        .any(|&hue| stroke.color == shade(hue, FILAMENT_FLOOR))
                );
            }
            for stroke in of_kind(&strokes, Kind::Tendril) {
                assert!((0..SENSE_COUNT).any(|label| stroke.color == shade(family(label), 0.3)));
            }
            assert!(!of_kind(&drawn(&body, &live(&LOUD, 7)), Kind::Bead).is_empty());
        }
    }

    #[test]
    fn a_plan_stays_in_its_budget() {
        let mut looping = plan(&fresh());
        looping.links.extend((0..20).map(|nth| Link {
            from: Source::Neuron(nth % 3),
            to: nth % 3,
            weight: 2.0,
            recurrent: true,
        }));
        looping.genes += 20;
        for body in [plan(&fresh()), plan(&tangled()), grown(100, 10), looping] {
            let recurrent = body.links.iter().filter(|link| link.recurrent).count();
            let strokes = drawn(&body, &live(&LOUD, 7)).len();
            assert!(strokes <= 3 * body.genes + 2 * recurrent + 100, "{strokes}");
            assert!(strokes > 42 + body.links.len());
        }
        assert_eq!(drawn(&plan(&fresh()), &live(&LOUD, 7)).len(), 42 + 44 + 66);
    }

    #[test]
    fn the_fog_dims_a_whole_body() {
        let mut body = grown(100, 10);
        for (nth, link) in body.links.iter_mut().enumerate() {
            link.weight = [1.5, -2.0, 0.4][nth % 3];
        }
        let heard = live(&LOUD, 7);
        let clear = drawn_under(&body, &heard, 1.0);
        let dimmed = drawn_under(&body, &heard, 0.5);
        let dark = drawn_under(&body, &heard, 0.0);
        assert_eq!((clear.len(), clear.len()), (dimmed.len(), dark.len()));
        for kind in [
            Kind::Edge,
            Kind::Tendril,
            Kind::Filament,
            Kind::Arc,
            Kind::Bead,
        ] {
            assert!(clear.iter().any(|stroke| stroke.kind == kind));
        }
        for ((clear, dimmed), dark) in clear.iter().zip(&dimmed).zip(&dark) {
            for other in [dimmed, dark] {
                assert_eq!(
                    (other.from, other.to, other.kind),
                    (clear.from, clear.to, clear.kind)
                );
                assert_eq!(other.color.alpha, 1.0);
            }
            assert_eq!(clear.color.alpha, 1.0);
            for channel in 0..3 {
                let full = rgb(clear.color)[channel];
                assert!((rgb(dimmed.color)[channel] - full / 2.0).abs() < 1e-6);
                assert_eq!(rgb(dark.color)[channel], 0.0);
            }
        }
    }

    fn held(body: &BodyPlan, senses: &[f32]) -> Built {
        let shape = body.shape();
        Built {
            plan: body.clone(),
            layout: layout(&shape),
            shape,
            senses: senses.to_vec(),
            alpha: 1.0,
        }
    }

    fn frame_of(abyss: &Abyss, bodies: &[Built]) -> Vec<Stroke> {
        let stale = Stroke {
            from: Vec3::ZERO,
            to: Vec3::ONE,
            color: shade(RED, 9.0),
            kind: Kind::Ring,
        };
        let mut out = vec![stale; 3];
        frame_strokes(abyss, bodies, EYE, &mut out);
        assert!(!out.contains(&stale));
        out
    }

    fn busy_frame(body: &BodyPlan) -> (Abyss, Vec<Built>) {
        let mut abyss = Abyss::new(&[40], WORLD_SIZE, 3);
        abyss.tick = 400;
        for angler in &mut abyss.anglers {
            (angler.state, angler.ticks) = (AnglerState::Lunging, 4);
            angler.lunge = Some(Lunge {
                started: 396,
                from: angler.pos - angler.frame().forward * 40.0,
                target: 0,
                by_lure: false,
                caught: None,
            });
        }
        for slot in [3, 7] {
            abyss.creatures[slot].last_catch = Some((395, Vec3::new(500.0, 300.0, 200.0)));
        }
        (abyss, vec![held(body, &LOUD); 40])
    }

    #[test]
    fn a_frame_stays_in_its_budget() {
        let (abyss, bodies) = busy_frame(&grown(100, 10));
        let strokes = frame_of(&abyss, &bodies);
        assert!(strokes.len() <= 18_000, "{}", strokes.len());
        assert!(strokes.len() > 40 * 300, "{}", strokes.len());
        for (kind, count) in [
            (Kind::Edge, 40 * 42),
            (Kind::Tendril, 40 * 44),
            (Kind::Bead, 40 * 97),
            (Kind::Trail, 12),
            (Kind::Stalk, 8),
            (Kind::Shard, 28),
            (Kind::Ring, 32),
        ] {
            assert_eq!(of_kind(&strokes, kind).len(), count, "{kind:?}");
        }

        let (abyss, bodies) = busy_frame(&plan(&fresh()));
        let strokes = frame_of(&abyss, &bodies);
        assert!(strokes.len() < 7_000, "{}", strokes.len());
        assert_eq!(of_kind(&strokes, Kind::Bead).len(), 40 * 33);
    }

    #[test]
    fn the_frame_draws_the_strike() {
        let mut abyss = Abyss::new(&[4], WORLD_SIZE, 3);
        abyss.tick = 400;
        let bodies = vec![held(&plan(&fresh()), &LOUD); 4];

        let calm = frame_of(&abyss, &bodies);
        for kind in [Kind::Trail, Kind::Shard, Kind::Ring] {
            assert!(of_kind(&calm, kind).is_empty(), "{kind:?}");
        }
        let stalks = of_kind(&calm, Kind::Stalk);
        assert_eq!(stalks.len(), 8);
        for (angler, stalk) in abyss.anglers.iter().zip(stalks.chunks(4)) {
            assert_eq!(stalk[3].to, to_scene(angler.lure()));
            assert!(stalk.windows(2).all(|pair| pair[0].to == pair[1].from));
            assert!(stalk[0].from.distance(to_scene(angler.pos)) < ANGLER_RADIUS);
        }

        let from = abyss.anglers[0].pos - Vec3::new(30.0, 10.0, 20.0);
        (abyss.anglers[0].state, abyss.anglers[0].ticks) = (AnglerState::Lunging, 2);
        abyss.anglers[0].lunge = Some(Lunge {
            started: 398,
            from,
            target: 0,
            by_lure: true,
            caught: None,
        });
        let striking = frame_of(&abyss, &bodies);
        let trail = of_kind(&striking, Kind::Trail);
        assert_eq!(trail.len(), 6);
        let covered = to_scene(abyss.anglers[0].pos) - to_scene(from);
        for streak in &trail {
            assert!((streak.to - streak.from).distance(covered) < 1e-3);
        }
        let middle = trail.iter().map(|streak| streak.from).sum::<Vec3>() / 6.0;
        assert!(middle.distance(to_scene(from)) < 1e-3);
        assert_eq!(of_kind(&striking, Kind::Stalk).len(), 8);

        abyss.anglers[0].state = AnglerState::Digesting;
        assert!(of_kind(&frame_of(&abyss, &bodies), Kind::Trail).is_empty());

        let place = Vec3::new(200.0, 300.0, 100.0);
        abyss.creatures[1].last_catch = Some((395, place));
        let caught = frame_of(&abyss, &bodies);
        let shards = of_kind(&caught, Kind::Shard);
        assert_eq!(shards.len(), 14);
        for shard in &shards {
            let (near, far) = (shard.from - to_scene(place), shard.to - to_scene(place));
            assert!(far.length() <= SHARD_REACH && near.length() < far.length());
            assert!(near.cross(far).length() < 1e-2);
        }
        let ring = of_kind(&caught, Kind::Ring);
        assert_eq!(ring.len(), 16);
        let centre = ring.iter().map(|stroke| stroke.from).sum::<Vec3>() / 16.0;
        assert!(centre.distance(to_scene(abyss.creatures[1].pos)) < 1e-2);

        abyss.tick = 395 + 36;
        let fading = frame_of(&abyss, &bodies);
        assert_eq!(of_kind(&fading, Kind::Shard).len(), 14);
        assert!(of_kind(&fading, Kind::Ring).is_empty());
        abyss.tick = 395 + 72;
        let gone = frame_of(&abyss, &bodies);
        assert!(of_kind(&gone, Kind::Shard).is_empty() && of_kind(&gone, Kind::Ring).is_empty());
        abyss.tick = 394;
        let ahead = frame_of(&abyss, &bodies);
        assert!(of_kind(&ahead, Kind::Shard).is_empty() && of_kind(&ahead, Kind::Ring).is_empty());
    }

    #[test]
    fn a_strike_that_catches_at_once_leaves_its_trail() {
        let mut abyss = Abyss::new(&[1], WORLD_SIZE, 3);
        let bodies = vec![held(&plan(&fresh()), &LOUD)];
        strike_that_catches_at_once(&mut abyss);
        let striker = abyss.anglers[0].clone();
        let lunge = striker.lunge.clone().expect("it struck");
        assert_eq!(striker.state, AnglerState::Digesting);
        assert_eq!((lunge.started, lunge.caught), (abyss.tick, Some(0)));
        assert_eq!(
            abyss.creatures[0].last_catch.map(|kept| kept.0),
            Some(abyss.tick)
        );

        let struck = frame_of(&abyss, &bodies);
        let trail = of_kind(&struck, Kind::Trail);
        assert_eq!(trail.len(), 6);
        let covered = to_scene(striker.pos) - to_scene(lunge.from);
        assert!(covered.length() > 1.0);
        for streak in &trail {
            assert!((streak.to - streak.from).distance(covered) < 1e-3);
        }
        assert!(of_kind(&struck, Kind::Shard).is_empty());
        assert_eq!(of_kind(&struck, Kind::Ring).len(), 16);
        assert!(struck.iter().all(|stroke| stroke.from != stroke.to));

        rest(&mut abyss);
        assert_eq!(abyss.anglers[0].state, AnglerState::Digesting);
        let after = frame_of(&abyss, &bodies);
        assert!(of_kind(&after, Kind::Trail).is_empty());
        assert_eq!(of_kind(&after, Kind::Shard).len(), 14);
        assert!(after.iter().all(|stroke| stroke.from != stroke.to));
    }

    #[test]
    fn far_bodies_are_dimmer() {
        let mut abyss = Abyss::new(&[2], WORLD_SIZE, 3);
        abyss.tick = 400;
        let (near, far) = (Vec3::new(480.0, 270.0, 530.0), Vec3::new(10.0, 10.0, 10.0));
        for (creature, place) in abyss.creatures.iter_mut().zip([near, far]) {
            (creature.pos, creature.yaw, creature.pitch) = (place, 1.0, 0.3);
        }
        let bodies = vec![held(&grown(100, 10), &LOUD); 2];
        let own: Vec<Stroke> = frame_of(&abyss, &bodies)
            .into_iter()
            .filter(|stroke| stroke.kind != Kind::Stalk)
            .collect();
        let (front, back) = own.split_at(own.len() / 2);
        let (lit, dim) = (light_at(to_scene(near)), light_at(to_scene(far)));
        assert!(dim < lit && dim > 0.0);
        assert_eq!(front.len(), back.len());
        for (bright, faint) in front.iter().zip(back) {
            assert_eq!(bright.kind, faint.kind);
            assert_eq!((bright.color.alpha, faint.color.alpha), (1.0, 1.0));
            for channel in 0..3 {
                let (bright, faint) = (rgb(bright.color)[channel], rgb(faint.color)[channel]);
                assert!(
                    (bright * dim - faint * lit).abs() < 1e-4,
                    "{bright} {faint}"
                );
            }
        }
        assert!(
            front
                .iter()
                .any(|stroke| stroke.kind == Kind::Bead && rgb(stroke.color)[2] > 0.0)
        );

        let (abyss, bodies) = busy_frame(&grown(100, 10));
        assert!(
            frame_of(&abyss, &bodies)
                .iter()
                .all(|stroke| stroke.color.alpha == 1.0)
        );

        let mut fogged = Vec::new();
        frame_strokes(&abyss, &bodies, Vec3::new(0.0, 0.0, 4500.0), &mut fogged);
        assert!(fogged.is_empty());
    }
}
