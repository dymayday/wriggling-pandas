use std::f32::consts::TAU;

use bevy::prelude::*;

use super::strokes::{GLASS, Kind, PALE, Stroke, shade};
use crate::minds::angler::{ANGLER_RADIUS, Angler, AnglerState, DIGEST_TICKS};

pub(super) const CATCH_TICKS: u32 = 72;
pub(super) const FLASH_TICKS: u32 = 10;
pub(super) const RESPAWN_TICKS: u32 = 36;
pub(super) const MEAL_TICKS: u32 = 18;
pub(super) const SHARDS: usize = 14;
pub(super) const SHARD_REACH: f32 = 34.0;
pub(super) const ANGLER_BODY: f32 = 27.0;

const SHARD_TAIL: f32 = 0.7;
const GOLDEN_ANGLE: f32 = 2.399_963_2;
const NEWBORN_SIZE: f32 = 0.25;
const RING_STROKES: usize = 16;
const TRAIL_STREAKS: usize = 6;
const TRAIL_SPREAD: f32 = 18.0;
const TRAIL_LEVEL: f32 = 0.7;
const STALK_SEGMENTS: usize = 4;
const STALK_ARCH: f32 = 0.25;
const STALK_LEVEL: f32 = 0.5;
const CRUISING_GAPE: f32 = 12.0_f32.to_radians();
const LUNGING_GAPE: f32 = 70.0_f32.to_radians();
const COOLING_GAPE: f32 = 35.0_f32.to_radians();
const FED_SWELL: f32 = 0.1;
const _: () = assert!(ANGLER_BODY * (1.0 + FED_SWELL) <= ANGLER_RADIUS);

fn fading(since: Option<u32>, ticks: u32) -> Option<f32> {
    since
        .filter(|&since| since < ticks)
        .map(|since| 1.0 - since as f32 / ticks as f32)
}

pub(super) fn catch_flash(since: Option<u32>) -> Option<f32> {
    fading(since, FLASH_TICKS)
}

fn shard_way(nth: usize) -> Vec3 {
    let height = 1.0 - (2 * nth + 1) as f32 / SHARDS as f32;
    let (sin, cos) = (nth as f32 * GOLDEN_ANGLE).sin_cos();
    let girth = (1.0 - height * height).sqrt();
    Vec3::new(girth * cos, height, girth * sin)
}

pub(super) fn shards(at: Vec3, since: Option<u32>, light: f32, out: &mut Vec<Stroke>) {
    let Some(left) = fading(since.filter(|&since| since > 0), CATCH_TICKS) else {
        return;
    };
    let reach = SHARD_REACH * (1.0 - left * left);
    out.extend((0..SHARDS).map(|nth| Stroke {
        from: at + shard_way(nth) * (reach * SHARD_TAIL),
        to: at + shard_way(nth) * reach,
        color: shade(GLASS, left * light),
        kind: Kind::Shard,
    }));
}

pub(super) fn respawn_growth(since: Option<u32>) -> f32 {
    fading(since, RESPAWN_TICKS).map_or(1.0, |left| 1.0 - (1.0 - NEWBORN_SIZE) * left)
}

pub(super) fn respawn_ring(
    at: Vec3,
    reach: f32,
    since: Option<u32>,
    light: f32,
    out: &mut Vec<Stroke>,
) {
    let Some(left) = fading(since, RESPAWN_TICKS) else {
        return;
    };
    let on_ring = |nth: usize| {
        let turn = (nth % RING_STROKES) as f32 * TAU / RING_STROKES as f32;
        at + Vec2::from_angle(turn).extend(0.0) * (reach * (1.0 + left))
    };
    out.extend((0..RING_STROKES).map(|nth| Stroke {
        from: on_ring(nth),
        to: on_ring(nth + 1),
        color: shade(PALE, left * light),
        kind: Kind::Ring,
    }));
}

pub(super) fn meal_flash(since: Option<u32>) -> Option<f32> {
    fading(since, MEAL_TICKS)
}

pub(super) fn flare(since: Option<u32>) -> f32 {
    meal_flash(since).unwrap_or(0.0)
}

pub(super) fn lunge_trail(from: Vec3, to: Vec3, light: f32, out: &mut Vec<Stroke>) {
    let Some(along) = (to - from).try_normalize() else {
        return;
    };
    let (across, over) = along.any_orthonormal_pair();
    out.extend((0..TRAIL_STREAKS).map(|nth| {
        let (sin, cos) = (nth as f32 * TAU / TRAIL_STREAKS as f32).sin_cos();
        let beside = (across * cos + over * sin) * TRAIL_SPREAD;
        Stroke {
            from: from + beside,
            to: to + beside,
            color: shade(PALE, TRAIL_LEVEL * light),
            kind: Kind::Trail,
        }
    }));
}

pub(super) fn stalk(brow: Vec3, lure: Vec3, light: f32, out: &mut Vec<Stroke>) {
    let arch = Vec3::Y * (STALK_ARCH * brow.distance(lure));
    let on_stalk = |point: usize| {
        let along = point as f32 / STALK_SEGMENTS as f32;
        brow.lerp(lure, along) + arch * (4.0 * along * (1.0 - along))
    };
    out.extend(
        (0..STALK_SEGMENTS)
            .map(|segment| (on_stalk(segment), on_stalk(segment + 1)))
            .filter(|(from, to)| from != to)
            .map(|(from, to)| Stroke {
                from,
                to,
                color: shade(PALE, STALK_LEVEL * light),
                kind: Kind::Stalk,
            }),
    );
}

pub(super) fn shown_state(angler: &Angler, tick: u32) -> AnglerState {
    match &angler.lunge {
        Some(lunge) if lunge.started == tick => AnglerState::Lunging,
        _ => angler.state,
    }
}

pub(super) fn gape(state: AnglerState) -> f32 {
    match state {
        AnglerState::Cruising => CRUISING_GAPE,
        AnglerState::Lunging => LUNGING_GAPE,
        AnglerState::CoolingDown => COOLING_GAPE,
        AnglerState::Digesting => 0.0,
    }
}

pub(super) fn ember(state: AnglerState, ticks: u32) -> Option<f32> {
    match state {
        AnglerState::Digesting => fading(Some(ticks), DIGEST_TICKS),
        _ => None,
    }
}

pub(super) fn swell(state: AnglerState, ticks: u32) -> f32 {
    let left = ember(state, ticks).unwrap_or(0.0);
    1.0 + FED_SWELL * left * left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::abyss::Abyss;
    use crate::minds::draw::samples::strike_that_catches_at_once;
    use crate::world::{WORLD_SIZE, World};

    const STATES: [AnglerState; 4] = [
        AnglerState::Cruising,
        AnglerState::Lunging,
        AnglerState::CoolingDown,
        AnglerState::Digesting,
    ];

    fn rgb(color: LinearRgba) -> [f32; 3] {
        [color.red, color.green, color.blue]
    }

    fn shards_at(at: Vec3, since: Option<u32>, light: f32) -> Vec<Stroke> {
        let mut out = Vec::new();
        shards(at, since, light, &mut out);
        out
    }

    fn ring_at(at: Vec3, reach: f32, since: Option<u32>, light: f32) -> Vec<Stroke> {
        let mut out = Vec::new();
        respawn_ring(at, reach, since, light, &mut out);
        out
    }

    fn trail(from: Vec3, to: Vec3, light: f32) -> Vec<Stroke> {
        let mut out = Vec::new();
        lunge_trail(from, to, light, &mut out);
        out
    }

    fn stalk_between(brow: Vec3, lure: Vec3, light: f32) -> Vec<Stroke> {
        let mut out = Vec::new();
        stalk(brow, lure, light, &mut out);
        out
    }

    #[test]
    fn a_catch_is_gone_at_72_ticks() {
        assert_eq!(catch_flash(Some(0)), Some(1.0));
        let shrunk = catch_flash(Some(5)).expect("the flash lasts ten ticks");
        assert!(shrunk > 0.0 && shrunk < 1.0);
        assert!(catch_flash(Some(9)).unwrap() < shrunk);
        for gone in [Some(10), Some(11), Some(u32::MAX), None] {
            assert_eq!(catch_flash(gone), None);
        }

        let at = Vec3::new(40.0, -90.0, 120.0);
        assert!(shards_at(at, Some(0), 1.0).is_empty());
        for since in 1..CATCH_TICKS {
            let flying = shards_at(at, Some(since), 1.0);
            assert_eq!(flying.len(), SHARDS);
            for shard in flying {
                assert!(shard.from.distance(shard.to) > 0.1, "{since}");
            }
        }
        for gone in [Some(72), Some(73), Some(u32::MAX), None] {
            assert!(shards_at(at, gone, 1.0).is_empty());
        }

        let (early, late) = (shards_at(at, Some(10), 1.0), shards_at(at, Some(40), 1.0));
        let mut ways = Vec::new();
        for (near, far) in early.iter().zip(&late) {
            let way = (far.to - at).normalize();
            for shard in [near, far] {
                assert_eq!(shard.kind, Kind::Shard);
                let (inner, outer) = (shard.from.distance(at), shard.to.distance(at));
                assert!(inner < outer && outer <= SHARD_REACH + 1e-4);
                assert!((shard.from - at).normalize().distance(way) < 1e-4);
                assert!((shard.to - at).normalize().distance(way) < 1e-4);
            }
            assert!(far.to.distance(at) > near.to.distance(at));
            for channel in 0..3 {
                assert!(rgb(far.color)[channel] < rgb(near.color)[channel]);
            }
            ways.push(way);
        }
        for (nth, way) in ways.iter().enumerate() {
            for other in &ways[nth + 1..] {
                assert!(way.distance(*other) > 0.3);
            }
        }
        let moved = shards_at(at + Vec3::X * 7.0, Some(40), 1.0);
        for (shard, moved) in late.iter().zip(&moved) {
            assert!((moved.to - shard.to).distance(Vec3::X * 7.0) < 1e-4);
        }
        for halfway in shards_at(at, Some(36), 1.0) {
            assert!((halfway.to.distance(at) - 0.75 * SHARD_REACH).abs() < 1e-3);
            assert_eq!(halfway.color, shade(GLASS, 0.5));
        }
        let last = shards_at(at, Some(71), 1.0);
        assert!(last.iter().all(|shard| shard.to.distance(at) > 33.0));
    }

    #[test]
    fn a_respawn_grows_in_36_ticks() {
        assert_eq!(respawn_growth(Some(0)), 0.25);
        let sizes: Vec<f32> = (0..=36).map(|since| respawn_growth(Some(since))).collect();
        assert!(sizes.windows(2).all(|pair| pair[1] > pair[0]));
        for grown in [Some(36), Some(37), Some(u32::MAX), None] {
            assert_eq!(respawn_growth(grown), 1.0);
        }

        let at = Vec3::new(-200.0, 30.0, 80.0);
        let radius = |ring: &[Stroke]| {
            for stroke in ring {
                assert_eq!(stroke.kind, Kind::Ring);
                for point in [stroke.from, stroke.to] {
                    assert_eq!(point.z, at.z);
                    assert!((point.distance(at) - ring[0].from.distance(at)).abs() < 1e-3);
                }
            }
            for (stroke, next) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                assert!(stroke.to.distance(next.from) < 1e-3);
            }
            ring[0].from.distance(at)
        };
        let opening = ring_at(at, 20.0, Some(0), 1.0);
        let closing = ring_at(at, 20.0, Some(20), 1.0);
        assert_eq!((opening.len(), closing.len()), (16, 16));
        assert!((radius(&opening) - 40.0).abs() < 1e-3);
        assert!(radius(&closing) < radius(&opening) && radius(&closing) > 20.0);
        assert!(radius(&ring_at(at, 20.0, Some(35), 1.0)) > 20.0);
        for gone in [Some(36), Some(u32::MAX), None] {
            assert!(ring_at(at, 20.0, gone, 1.0).is_empty());
        }
    }

    #[test]
    fn a_meal_flashes_for_18_ticks() {
        assert_eq!(meal_flash(Some(0)), Some(1.0));
        assert_eq!(flare(Some(0)), 1.0);
        let fading: Vec<f32> = (0..18).map(|since| flare(Some(since))).collect();
        assert!(fading.windows(2).all(|pair| pair[1] < pair[0]));
        for since in 0..18 {
            assert_eq!(meal_flash(Some(since)), Some(flare(Some(since))));
            assert!(flare(Some(since)) > 0.0);
        }
        for gone in [Some(18), Some(19), Some(u32::MAX), None] {
            assert_eq!(meal_flash(gone), None);
            assert_eq!(flare(gone), 0.0);
        }
    }

    #[test]
    fn a_lunge_leaves_six_streaks() {
        for (from, to) in [
            (Vec3::new(10.0, 20.0, 30.0), Vec3::new(70.0, -15.0, 50.0)),
            (Vec3::ZERO, Vec3::Y * 84.0),
            (Vec3::ZERO, Vec3::NEG_Z * 3.0),
        ] {
            let streaks = trail(from, to, 1.0);
            assert_eq!(streaks.len(), 6);
            for (nth, streak) in streaks.iter().enumerate() {
                assert_eq!(streak.kind, Kind::Trail);
                assert!((streak.to - streak.from).distance(to - from) < 1e-3);
                let beside = streak.from - from;
                assert!((beside.length() - 18.0).abs() < 1e-3);
                assert!(beside.dot(to - from).abs() < 1e-2);
                for other in &streaks[nth + 1..] {
                    assert!(streak.from.distance(other.from) > 17.0);
                }
            }
        }
        let still = Vec3::new(4.0, 5.0, 6.0);
        assert!(trail(still, still, 1.0).is_empty());
    }

    #[test]
    fn the_stalk_reaches_the_lure() {
        for (brow, lure) in [
            (Vec3::new(10.0, 20.0, 30.0), Vec3::new(55.0, 48.0, 30.0)),
            (Vec3::ZERO, Vec3::X * 40.0),
            (Vec3::ZERO, Vec3::NEG_Y * 40.0),
        ] {
            let curve = stalk_between(brow, lure, 1.0);
            assert_eq!(curve.len(), 4);
            assert_eq!((curve[0].from, curve[3].to), (brow, lure));
            for pair in curve.windows(2) {
                assert_eq!(pair[0].to, pair[1].from);
            }
            assert!(curve.iter().all(|stroke| stroke.kind == Kind::Stalk));
            let (middle, straight) = (curve[1].to, (brow + lure) / 2.0);
            assert!(middle.y > straight.y + 1.0);
            assert!((middle - straight).truncate().x.abs() < 1e-4);
            assert!((middle.z - straight.z).abs() < 1e-4);
        }
        assert!(stalk_between(Vec3::ONE, Vec3::ONE, 1.0).is_empty());
        let short = stalk_between(Vec3::ONE, Vec3::ONE + Vec3::X * 1.0e-3, 1.0);
        assert_eq!(short.len(), 4);
        for stroke in short {
            assert!(stroke.from.is_finite() && stroke.from != stroke.to);
        }
    }

    #[test]
    fn jaws_and_ember_follow_the_state() {
        assert_eq!(gape(AnglerState::Lunging), 70.0_f32.to_radians());
        assert_eq!(gape(AnglerState::Digesting), 0.0);
        let cooling = gape(AnglerState::CoolingDown);
        let cruising = gape(AnglerState::Cruising);
        assert!(cooling > cruising && cooling < gape(AnglerState::Lunging));
        assert!(cruising > 0.0 && cruising < 20.0_f32.to_radians());

        assert_eq!(ember(AnglerState::Digesting, 0), Some(1.0));
        let cooling: Vec<f32> = (0..DIGEST_TICKS)
            .map(|ticks| ember(AnglerState::Digesting, ticks).expect("it is still digesting"))
            .collect();
        assert!(cooling.windows(2).all(|pair| pair[1] < pair[0]));
        assert!(cooling[cooling.len() - 1] > 0.0 && cooling[cooling.len() - 1] < 0.01);
        assert_eq!(ember(AnglerState::Digesting, DIGEST_TICKS), None);
        assert_eq!(ember(AnglerState::Digesting, u32::MAX), None);

        assert_eq!(swell(AnglerState::Digesting, 0), 1.1);
        assert_eq!(swell(AnglerState::Digesting, DIGEST_TICKS), 1.0);
        assert_eq!(swell(AnglerState::Digesting, u32::MAX), 1.0);
        for state in STATES {
            for ticks in (0..=DIGEST_TICKS + 5).chain([u32::MAX]) {
                let swollen = swell(state, ticks);
                assert!(ANGLER_BODY * swollen <= ANGLER_RADIUS);
                assert!(swollen >= 1.0);
                if state != AnglerState::Digesting {
                    assert_eq!(swollen, 1.0);
                    assert_eq!(ember(state, ticks), None);
                }
            }
        }
        let easing: Vec<f32> = (0..=DIGEST_TICKS)
            .map(|ticks| swell(AnglerState::Digesting, ticks))
            .collect();
        assert!(easing.windows(2).all(|pair| pair[1] < pair[0]));
    }

    #[test]
    fn a_strike_shows_from_the_tick_it_starts() {
        let mut abyss = Abyss::new(&[1], WORLD_SIZE, 3);
        strike_that_catches_at_once(&mut abyss);
        let (tick, striker) = (abyss.tick, abyss.anglers[0].clone());
        let started = striker.lunge.as_ref().map(|lunge| lunge.started);
        assert_eq!(
            (striker.state, started),
            (AnglerState::Digesting, Some(tick))
        );
        assert!(!striker.hungry());

        assert_eq!(shown_state(&striker, tick), AnglerState::Lunging);
        assert_eq!(shown_state(&striker, tick + 1), AnglerState::Digesting);
        assert_eq!(shown_state(&striker, tick - 1), AnglerState::Digesting);
        for state in STATES {
            let mut posed = striker.clone();
            posed.state = state;
            assert_eq!(shown_state(&posed, tick), AnglerState::Lunging);
            assert_eq!(shown_state(&posed, tick + 1), state);
            posed.lunge = None;
            assert_eq!(shown_state(&posed, tick), state);
        }
    }

    #[test]
    fn effects_keep_alpha_1() {
        let at = Vec3::new(40.0, -90.0, 120.0);
        let elsewhere = Vec3::new(70.0, -60.0, 100.0);
        let drawn = |light: f32| {
            [
                shards_at(at, Some(1), light),
                shards_at(at, Some(CATCH_TICKS - 1), light),
                ring_at(at, 20.0, Some(0), light),
                ring_at(at, 20.0, Some(RESPAWN_TICKS - 1), light),
                trail(at, elsewhere, light),
                stalk_between(at, elsewhere, light),
            ]
        };
        let (clear, dimmed) = (drawn(1.0), drawn(0.5));
        for (clear, dimmed) in clear.iter().zip(&dimmed) {
            assert!(!clear.is_empty());
            assert_eq!(clear.len(), dimmed.len());
            let mut seen = false;
            for (clear, dimmed) in clear.iter().zip(dimmed) {
                assert_eq!((clear.color.alpha, dimmed.color.alpha), (1.0, 1.0));
                assert_eq!((clear.from, clear.to), (dimmed.from, dimmed.to));
                for channel in 0..3 {
                    let full = rgb(clear.color)[channel];
                    assert!(full.is_finite() && full >= 0.0);
                    assert!((rgb(dimmed.color)[channel] - full / 2.0).abs() < 1e-6);
                    seen |= full > 0.0;
                }
            }
            assert!(seen);
        }

        let early = shards_at(at, Some(10), 1.0);
        let late = shards_at(at, Some(40), 1.0);
        for (early, late) in early.iter().zip(&late) {
            let mut held = 0;
            for channel in 0..3 {
                if rgb(early.color)[channel] > 0.0 {
                    assert!(rgb(late.color)[channel] < rgb(early.color)[channel]);
                    held += 1;
                }
            }
            assert!(held > 0);
        }
    }
}
