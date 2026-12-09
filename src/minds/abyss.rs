use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, ops};
use fluffy_penguin::cge::Network;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::minds::angler::{ANGLER_RADIUS, ANGLERS, Angler};
use crate::world::{Side, World};

/// The box of water, from the origin: width, height (seabed to ceiling), depth (back to front).
pub const BOX: Vec3 = Vec3::new(960.0, 540.0, 540.0);
pub const CREATURE_RADIUS: f32 = 8.0;
pub const SENSE_COUNT: usize = 11;
/// `[yaw, pitch, thrust]`.
pub const CONTROL_COUNT: usize = 3;
/// The length of a fresh network: every control fed by every sense.
pub const FRESH_GENES: usize = CONTROL_COUNT * (1 + SENSE_COUNT);
pub const EAT_REACH: f32 = 12.0;
pub const MAX_PITCH: f32 = 70.0_f32.to_radians();
pub const THRUST: f32 = 0.08;
pub const DRAG: f32 = 0.03;
/// The top speed of a body of mass 1.
pub const TOP_SPEED: f32 = THRUST * (1.0 - DRAG) / DRAG;
/// Radians per tick at full yaw or pitch, at mass 1.
pub const TURN_RATE: f32 = 0.08;
/// How far a mote sinks each tick.
pub const MOTE_SINK: f32 = 0.15;
/// The fewest motes a round has: as many as creatures, and never fewer than this.
pub const MIN_MOTES: usize = 8;
/// How far from every angler's mouth a creature is put back.
pub const RESPAWN_CLEARANCE: f32 = 250.0;
/// How many spots are drawn for a creature before the last one is kept.
pub const START_TRIES: u32 = 100;
/// How far the glow sense reaches: the gap to a mote or a lure.
pub const GLOW_RANGE: f32 = 120.0;
/// How far the angler senses reach: the gap to an angler's body.
pub const ANGLER_RANGE: f32 = 300.0;
/// How far ahead the wall sense reaches.
pub const WALL_RANGE: f32 = 150.0;
pub const MOTE_POINTS: i32 = 10;
pub const CATCH_POINTS: i32 = 50;

/// A body's mass from its network's length: 1 for a fresh network.
pub fn mass(genes: usize) -> f32 {
    0.5 + 0.5 * genes as f32 / FRESH_GENES as f32
}

/// Controls as the rules apply them: a value that is not finite is 0, yaw and pitch are within
/// -1..1 and thrust within 0..1.
pub fn sanitized(controls: [f32; CONTROL_COUNT]) -> [f32; CONTROL_COUNT] {
    let [yaw, pitch, thrust] = controls.map(|v| if v.is_finite() { v } else { 0.0 });
    [
        yaw.clamp(-1.0, 1.0),
        pitch.clamp(-1.0, 1.0),
        thrust.clamp(0.0, 1.0),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// The frame of a body facing along `yaw` and `pitch`: right-handed with `y` up, a positive yaw
/// turning toward the right and a positive pitch toward the up.
pub fn frame(yaw: f32, pitch: f32) -> Frame {
    let (sin_yaw, cos_yaw) = ops::sin_cos(yaw);
    let (sin_pitch, cos_pitch) = ops::sin_cos(pitch);
    let forward = Vec3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw);
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    Frame { forward, right, up }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Creature {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub mass: f32,
    pub motes: u32,
    pub caught: u32,
    /// The tick and place of its last meal.
    pub last_meal: Option<(u32, Vec3)>,
    /// The tick and place of its last catch.
    pub last_catch: Option<(u32, Vec3)>,
}

impl Creature {
    pub fn frame(&self) -> Frame {
        frame(self.yaw, self.pitch)
    }

    fn swim(&mut self, controls: [f32; CONTROL_COUNT]) {
        let [yaw, pitch, thrust] = sanitized(controls);
        self.yaw = (self.yaw + yaw * TURN_RATE / self.mass).rem_euclid(TAU);
        self.pitch = (self.pitch + pitch * TURN_RATE / self.mass).clamp(-MAX_PITCH, MAX_PITCH);
        self.vel += self.frame().forward * (thrust * THRUST / self.mass);
        self.vel *= 1.0 - DRAG;
        (self.pos, self.vel) = walled(self.pos + self.vel, self.vel, CREATURE_RADIUS);
    }
}

fn nearest(from: Vec3, things: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    things.min_by(|a, b| {
        a.distance_squared(from)
            .total_cmp(&b.distance_squared(from))
    })
}

fn pull(f: &Frame, from: Vec3, at: Vec3, radii: f32, range: f32) -> [f32; 3] {
    let to = at - from;
    let distance = to.length();
    let gap = (distance - radii).max(0.0);
    if gap >= range || distance == 0.0 {
        return [0.0; 3];
    }
    let toward = to / distance * (1.0 - gap / range);
    [f.right, f.up, f.forward].map(|axis| toward.dot(axis).clamp(-1.0, 1.0))
}

fn wall_distance(pos: Vec3, forward: Vec3) -> f32 {
    let (lo, hi) = (Vec3::splat(CREATURE_RADIUS), BOX - CREATURE_RADIUS);
    (0..3)
        .filter(|&axis| forward[axis] != 0.0)
        .map(|axis| {
            let wall = if forward[axis] > 0.0 {
                hi[axis]
            } else {
                lo[axis]
            };
            (wall - pos[axis]) / forward[axis]
        })
        .fold(f32::INFINITY, f32::min)
        .max(0.0)
}

pub(super) fn random_spot(rng: &mut StdRng, inset: f32) -> Vec3 {
    let hi = BOX - inset;
    Vec3::new(
        rng.random_range(inset..=hi.x),
        rng.random_range(inset..=hi.y),
        rng.random_range(inset..=hi.z),
    )
}

pub(super) fn walled(pos: Vec3, vel: Vec3, inset: f32) -> (Vec3, Vec3) {
    let (lo, hi) = (Vec3::splat(inset), BOX - inset);
    let into_wall =
        (pos.cmplt(lo) & vel.cmplt(Vec3::ZERO)) | (pos.cmpgt(hi) & vel.cmpgt(Vec3::ZERO));
    (pos.clamp(lo, hi), Vec3::select(into_wall, Vec3::ZERO, vel))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mote {
    pub pos: Vec3,
    moved_on: Option<u32>,
}

impl Mote {
    fn at_random(rng: &mut StdRng, moved_on: Option<u32>) -> Self {
        Mote {
            pos: random_spot(rng, 0.0),
            moved_on,
        }
    }
}

impl Abyss {
    /// Sets each creature's mass from its network's length, one length per creature in actor
    /// order.
    pub fn set_masses(&mut self, genes: &[usize]) {
        assert_eq!(
            genes.len(),
            self.creatures.len(),
            "one network length per creature"
        );
        for (creature, &length) in self.creatures.iter_mut().zip(genes) {
            creature.mass = mass(length);
        }
    }

    fn put_back(&mut self, creature: usize) {
        let mut spot = random_spot(&mut self.rng, CREATURE_RADIUS);
        for _ in 0..START_TRIES {
            let clear = |a: &Angler| a.mouth().distance(spot) >= RESPAWN_CLEARANCE;
            if self.anglers.iter().all(clear) {
                break;
            }
            spot = random_spot(&mut self.rng, CREATURE_RADIUS);
        }
        let yaw = self.rng.random_range(0.0..TAU);
        let c = &mut self.creatures[creature];
        (c.pos, c.vel, c.yaw, c.pitch) = (spot, Vec3::ZERO, yaw, 0.0);
    }

    fn eat(&mut self) {
        let tick = self.tick;
        for creature in &mut self.creatures {
            for mote in &mut self.motes {
                if mote.moved_on != Some(tick) && mote.pos.distance(creature.pos) <= EAT_REACH {
                    creature.motes += 1;
                    creature.last_meal = Some((tick, mote.pos));
                    *mote = Mote::at_random(&mut self.rng, Some(tick));
                }
            }
        }
    }

    fn hunt(&mut self) {
        let mut taken = vec![false; self.creatures.len()];
        for angler in &mut self.anglers {
            angler.act(&self.creatures, &mut taken, self.tick, &mut self.rng);
        }
        for creature in (0..taken.len()).filter(|&i| taken[i]) {
            let c = &mut self.creatures[creature];
            c.caught += 1;
            c.last_catch = Some((self.tick, c.pos));
            self.put_back(creature);
        }
    }

    fn sink(&mut self) {
        for mote in &mut self.motes {
            mote.pos.y -= MOTE_SINK;
            if mote.pos.y <= 0.0 {
                mote.pos.y = BOX.y;
            }
        }
    }
}

pub struct Abyss {
    pub creatures: Vec<Creature>,
    pub motes: Vec<Mote>,
    pub anglers: Vec<Angler>,
    /// Ticks played since `reset`.
    pub tick: u32,
    pub(crate) lures_hidden: bool,
    rng: StdRng,
}

impl World for Abyss {
    const NAME: &'static str = "minds";
    const SIDES: &'static [Side] = &[Side {
        name: "creatures",
        actors: 40,
        senses: SENSE_COUNT,
        radius: CREATURE_RADIUS,
        tally: "Motes",
        tally_column: "motes",
    }];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = [f32; SENSE_COUNT];
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], _size: Vec2, seed: u64) -> Self {
        let mut abyss = Abyss {
            creatures: Vec::new(),
            motes: Vec::new(),
            anglers: Vec::new(),
            tick: 0,
            lures_hidden: false,
            rng: StdRng::seed_from_u64(seed),
        };
        abyss.reset(counts);
        abyss
    }

    fn reset(&mut self, counts: &[usize]) {
        self.tick = 0;
        self.anglers = (0..ANGLERS)
            .map(|_| Angler::placed(&mut self.rng))
            .collect();
        self.motes = (0..counts[0].max(MIN_MOTES))
            .map(|_| Mote::at_random(&mut self.rng, None))
            .collect();
        let fresh = Creature {
            pos: BOX / 2.0,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            mass: 1.0,
            motes: 0,
            caught: 0,
            last_meal: None,
            last_catch: None,
        };
        self.creatures = vec![fresh; counts[0]];
        for creature in 0..counts[0] {
            self.put_back(creature);
        }
    }

    fn sync_brains(&mut self, brains: &[&Network<f32>]) {
        let genes: Vec<usize> = brains.iter().map(|b| b.genome().len()).collect();
        self.set_masses(&genes);
    }

    fn senses(&self, actor: usize) -> [f32; SENSE_COUNT] {
        let c = &self.creatures[actor];
        let f = c.frame();
        let lures = self
            .anglers
            .iter()
            .filter(|_| !self.lures_hidden)
            .map(Angler::lure);
        let glow = nearest(c.pos, self.motes.iter().map(|m| m.pos).chain(lures));
        let [glow_right, glow_up, glow_ahead] = glow.map_or([0.0; 3], |at| {
            pull(&f, c.pos, at, CREATURE_RADIUS, GLOW_RANGE)
        });
        let angler = self.anglers.iter().min_by(|a, b| {
            let near = |x: &Angler| x.pos.distance_squared(c.pos);
            near(a).total_cmp(&near(b))
        });
        let [angler_right, angler_up, angler_ahead] = angler.map_or([0.0; 3], |a| {
            pull(
                &f,
                c.pos,
                a.pos,
                CREATURE_RADIUS + ANGLER_RADIUS,
                ANGLER_RANGE,
            )
        });
        let hungry = angler.is_some_and(|a| {
            a.hungry() && a.pos.distance(c.pos) - CREATURE_RADIUS - ANGLER_RADIUS < ANGLER_RANGE
        });
        [
            glow_right,
            glow_up,
            glow_ahead,
            angler_right,
            angler_up,
            angler_ahead,
            if hungry { 1.0 } else { 0.0 },
            (1.0 - wall_distance(c.pos, f.forward) / WALL_RANGE).clamp(0.0, 1.0),
            ops::sin(c.pitch),
            (c.vel.dot(f.forward) / TOP_SPEED).clamp(-1.0, 1.0),
            1.0,
        ]
    }

    fn advance(&mut self, controls: &[Self::Controls]) {
        assert_eq!(controls.len(), self.creatures.len());
        self.tick += 1;
        for (creature, &control) in self.creatures.iter_mut().zip(controls) {
            creature.swim(control);
        }
        self.eat();
        self.hunt();
        self.sink();
    }

    fn score(&self, actor: usize) -> i32 {
        let c = &self.creatures[actor];
        MOTE_POINTS * c.motes as i32 - CATCH_POINTS * c.caught as i32
    }

    fn position(&self, actor: usize) -> Vec2 {
        self.creatures[actor].pos.truncate()
    }

    fn tally_of(&self, actor: usize) -> u32 {
        self.creatures[actor].motes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::angler::AnglerState;
    use crate::world::{ROUND_TICKS, WORLD_SIZE};

    const PITCHES: [f32; 5] = [-1.2, -0.5, 0.0, 0.5, 1.2];
    const YAWS: [f32; 6] = [-3.0, -1.0, 0.0, 0.7, 2.0, 3.1];

    #[test]
    fn mass_formula() {
        assert_eq!(FRESH_GENES, 36);
        assert_eq!(mass(36), 1.0);
        assert_eq!(mass(72), 1.5);
        assert_eq!(mass(18), 0.75);
    }

    #[test]
    fn sanitized_controls() {
        assert_eq!(
            sanitized([f32::NAN, f32::INFINITY, f32::NEG_INFINITY]),
            [0.0; 3]
        );
        assert_eq!(sanitized([2.0, -3.0, 1.5]), [1.0, -1.0, 1.0]);
        assert_eq!(sanitized([0.25, -0.5, -0.5]), [0.25, -0.5, 0.0]);
    }

    #[test]
    fn frame_is_right_handed() {
        for yaw in YAWS {
            for pitch in PITCHES {
                let f = frame(yaw, pitch);
                let (sin_yaw, cos_yaw) = ops::sin_cos(yaw);
                let (sin_pitch, cos_pitch) = ops::sin_cos(pitch);
                let forward = Vec3::new(cos_pitch * cos_yaw, sin_pitch, cos_pitch * sin_yaw);
                assert_eq!(f.forward, forward);
                assert_eq!(f.right, forward.cross(Vec3::Y).normalize());
                assert_eq!(f.up, f.right.cross(f.forward));
                for v in [f.forward, f.right, f.up] {
                    assert!((v.length() - 1.0).abs() < 1e-5, "{yaw} {pitch}");
                }
                assert!(f.forward.dot(f.right).abs() < 1e-5);
                assert!(f.forward.dot(f.up).abs() < 1e-5);
                assert!(f.right.dot(f.up).abs() < 1e-5);
                assert!(f.up.y > 0.0);
                let turned = frame(yaw + 0.01, pitch).forward - f.forward;
                assert!(turned.dot(f.right) > 0.0, "yaw {yaw} {pitch}");
                let raised = frame(yaw, pitch + 0.01).forward - f.forward;
                assert!(raised.dot(f.up) > 0.0, "pitch {yaw} {pitch}");
            }
        }
    }

    #[test]
    fn top_speed_and_max_pitch() {
        assert!((TOP_SPEED - 2.586_666_7).abs() < 1e-5);
        assert!((MAX_PITCH - 1.221_730_5).abs() < 1e-6);
    }

    const MIDDLE: Vec3 = Vec3::new(480.0, 270.0, 270.0);
    const FAR_MOTE: Vec3 = Vec3::new(40.0, 500.0, 40.0);
    const STILL: [f32; CONTROL_COUNT] = [0.0; CONTROL_COUNT];
    const FULL_THRUST: [f32; CONTROL_COUNT] = [0.0, 0.0, 1.0];

    fn park(abyss: &mut Abyss) {
        for (angler, at) in abyss
            .anglers
            .iter_mut()
            .zip([Vec3::new(930.0, 30.0, 30.0), Vec3::new(930.0, 30.0, 510.0)])
        {
            angler.pos = at;
            angler.state = AnglerState::Digesting;
            angler.ticks = 0;
        }
    }

    fn scene(spots: &[Vec3]) -> Abyss {
        let mut abyss = Abyss::new(&[spots.len()], WORLD_SIZE, 1);
        for (c, &spot) in abyss.creatures.iter_mut().zip(spots) {
            (c.pos, c.vel, c.yaw, c.pitch) = (spot, Vec3::ZERO, 0.0, 0.0);
        }
        for mote in &mut abyss.motes {
            mote.pos = FAR_MOTE;
        }
        park(&mut abyss);
        abyss
    }

    fn tick_with(abyss: &mut Abyss, controls: [f32; CONTROL_COUNT]) {
        let all = vec![controls; abyss.creatures.len()];
        abyss.advance(&all);
    }

    fn busy(t: u32, creatures: usize) -> Vec<[f32; CONTROL_COUNT]> {
        (0..creatures)
            .map(|i| {
                let a = t as f32 * 0.01 + i as f32;
                [(a * 1.3).cos(), (a * 0.9).sin(), (a * 0.7).sin() + 0.4]
            })
            .collect()
    }

    fn inside(pos: Vec3, inset: f32) -> bool {
        pos.cmpge(Vec3::splat(inset)).all() && pos.cmple(BOX - inset).all()
    }

    #[test]
    fn control_signs_match_the_frame() {
        let start = |abyss: &mut Abyss| {
            (abyss.creatures[0].yaw, abyss.creatures[0].pitch) = (0.3, 0.2);
            abyss.creatures[0].frame()
        };
        let mut abyss = scene(&[MIDDLE]);
        let before = start(&mut abyss);
        tick_with(&mut abyss, [1.0, 0.0, 0.0]);
        assert!((abyss.creatures[0].frame().forward - before.forward).dot(before.right) > 0.0);
        let mut abyss = scene(&[MIDDLE]);
        let before = start(&mut abyss);
        tick_with(&mut abyss, [0.0, 1.0, 0.0]);
        assert!((abyss.creatures[0].frame().forward - before.forward).dot(before.up) > 0.0);
    }

    #[test]
    fn controls_go_through_sanitized_and_pitch_stops_at_70_degrees() {
        let mut calm = scene(&[MIDDLE]);
        let mut wild = scene(&[MIDDLE]);
        for _ in 0..50 {
            tick_with(&mut calm, [0.0, 0.0, 0.0]);
            tick_with(&mut wild, [f32::NAN, f32::INFINITY, f32::NAN]);
            assert_eq!(calm.creatures, wild.creatures);
        }
        let mut up = scene(&[MIDDLE]);
        let mut down = scene(&[MIDDLE]);
        for _ in 0..200 {
            tick_with(&mut up, [0.0, 1.0, 0.0]);
            tick_with(&mut down, [0.0, -5.0, 0.0]);
        }
        assert_eq!(up.creatures[0].pitch, MAX_PITCH);
        assert_eq!(down.creatures[0].pitch, -MAX_PITCH);
    }

    #[test]
    fn top_speed_and_the_mass_relation() {
        let mut light = scene(&[Vec3::new(100.0, 270.0, 270.0)]);
        let mut heavy = scene(&[Vec3::new(100.0, 270.0, 270.0)]);
        heavy.set_masses(&[72]);
        for _ in 0..200 {
            tick_with(&mut light, FULL_THRUST);
            tick_with(&mut heavy, FULL_THRUST);
        }
        let speed = |abyss: &Abyss| abyss.creatures[0].vel.length();
        assert!(
            (speed(&light) / TOP_SPEED - 1.0).abs() < 0.01,
            "{}",
            speed(&light)
        );
        assert!(
            (speed(&heavy) / (TOP_SPEED * 2.0 / 3.0) - 1.0).abs() < 0.01,
            "{}",
            speed(&heavy)
        );
        let turned = |abyss: &mut Abyss| {
            abyss.creatures[0].yaw = 1.0;
            tick_with(abyss, [1.0, 0.0, 0.0]);
            abyss.creatures[0].yaw - 1.0
        };
        assert!((turned(&mut light) - TURN_RATE).abs() < 1e-6);
        assert!((turned(&mut heavy) - TURN_RATE * 2.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn masses_follow_the_hook() {
        let masses =
            |abyss: &Abyss| -> Vec<f32> { abyss.creatures.iter().map(|c| c.mass).collect() };
        let mut abyss = Abyss::new(&[3], WORLD_SIZE, 2);
        assert_eq!(masses(&abyss), [1.0; 3]);
        abyss.set_masses(&[36, 72, 18]);
        assert_eq!(masses(&abyss), [1.0, 1.5, 0.75]);
        abyss.reset(&[3]);
        assert_eq!(masses(&abyss), [1.0; 3]);
        for wrong in [&[36, 36][..], &[36, 36, 36, 36][..]] {
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                abyss.set_masses(wrong);
            }));
            assert!(refused.is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn synced_brains_set_the_masses() {
        let mut game = crate::game::Game::<Abyss>::new(5);
        assert!(game.world.creatures.iter().all(|c| c.mass == 1.0));
        let grown = crate::game::evolved(
            fluffy_penguin::genetic_algorithm::Population::with_seed(
                40,
                SENSE_COUNT,
                CONTROL_COUNT,
                5,
            ),
            6,
        );
        game.adopt(vec![grown])
            .expect("the abyss adopts the grown population");
        let lengths: Vec<usize> = game.populations[0]
            .species()
            .iter()
            .map(|s| s.ann().genome().len())
            .collect();
        assert!(lengths.iter().any(|&l| l != FRESH_GENES), "{lengths:?}");
        for (creature, &length) in game.world.creatures.iter().zip(&lengths) {
            assert_eq!(creature.mass, mass(length));
        }
    }

    #[test]
    fn walls_keep_creatures_inside_and_let_them_slide() {
        let (lo, hi) = (Vec3::splat(CREATURE_RADIUS), BOX - CREATURE_RADIUS);
        let faces = [
            (Vec3::X, 0.0, 0.0, Vec3::Z),
            (Vec3::NEG_X, std::f32::consts::PI, 0.0, Vec3::Z),
            (Vec3::Z, std::f32::consts::FRAC_PI_2, 0.0, Vec3::X),
            (Vec3::NEG_Z, -std::f32::consts::FRAC_PI_2, 0.0, Vec3::X),
            (Vec3::Y, 0.0, MAX_PITCH, Vec3::Z),
            (Vec3::NEG_Y, 0.0, -MAX_PITCH, Vec3::Z),
        ];
        for (normal, yaw, pitch, along) in faces {
            let wall = Vec3::select(normal.cmpgt(Vec3::ZERO), hi, lo);
            let axis = normal.abs();
            let start = MIDDLE * (Vec3::ONE - axis) + (wall - normal) * axis;
            let mut abyss = scene(&[start]);
            let c = &mut abyss.creatures[0];
            (c.yaw, c.pitch, c.vel) = (yaw, pitch, normal * 3.0 + along);
            tick_with(&mut abyss, FULL_THRUST);
            let c = &abyss.creatures[0];
            assert_eq!(c.pos.dot(axis), wall.dot(axis), "{normal}");
            assert_eq!(c.vel.dot(axis), 0.0, "{normal}");
            assert!(c.vel.dot(along) > 0.9, "{normal} {}", c.vel);
            for _ in 0..200 {
                tick_with(&mut abyss, FULL_THRUST);
                assert!(
                    inside(abyss.creatures[0].pos, CREATURE_RADIUS),
                    "{normal} {}",
                    abyss.creatures[0].pos
                );
            }
        }
    }

    #[test]
    fn eating() {
        let near = |offset: f32| {
            let mut abyss = scene(&[MIDDLE + Vec3::X * offset]);
            abyss.motes[0].pos = MIDDLE;
            tick_with(&mut abyss, STILL);
            abyss
        };
        let fed = near(11.9);
        let c = &fed.creatures[0];
        assert_eq!((c.motes, c.last_meal), (1, Some((1, MIDDLE))));
        assert_ne!(fed.motes[0].pos, MIDDLE - Vec3::Y * MOTE_SINK);
        let hungry = near(12.1);
        assert_eq!(
            (hungry.creatures[0].motes, hungry.creatures[0].last_meal),
            (0, None)
        );
        assert_eq!(hungry.motes[0].pos, MIDDLE - Vec3::Y * MOTE_SINK);

        let mut shared = scene(&[MIDDLE + Vec3::X * 5.0, MIDDLE - Vec3::X * 5.0]);
        shared.motes[0].pos = MIDDLE;
        tick_with(&mut shared, STILL);
        assert_eq!(
            (shared.creatures[0].motes, shared.creatures[1].motes),
            (1, 0)
        );

        let sunk = {
            let mut probe = scene(&[MIDDLE, FAR_MOTE + Vec3::X * 300.0]);
            probe.motes[0].pos = MIDDLE;
            tick_with(&mut probe, STILL);
            probe.motes[0].pos
        };
        assert!(sunk.distance(MIDDLE) > 2.0 * EAT_REACH, "{sunk}");
        assert!(inside(sunk, CREATURE_RADIUS), "{sunk}");
        let mut again = scene(&[MIDDLE, sunk]);
        again.motes[0].pos = MIDDLE;
        tick_with(&mut again, STILL);
        assert_eq!(again.motes[0].pos, sunk);
        assert_eq!((again.creatures[0].motes, again.creatures[1].motes), (1, 0));
        tick_with(&mut again, STILL);
        assert_eq!(
            (again.creatures[1].motes, again.creatures[1].last_meal),
            (1, Some((2, sunk)))
        );
    }

    #[test]
    fn motes_sink_and_wrap() {
        let mut abyss = scene(&[MIDDLE]);
        abyss.motes[0].pos = Vec3::new(100.0, 0.1, 200.0);
        abyss.motes[1].pos = Vec3::new(300.0, 300.0, 400.0);
        tick_with(&mut abyss, STILL);
        assert_eq!(abyss.motes[0].pos, Vec3::new(100.0, BOX.y, 200.0));
        assert_eq!(
            abyss.motes[1].pos,
            Vec3::new(300.0, 300.0 - MOTE_SINK, 400.0)
        );
    }

    #[test]
    fn a_lure_is_not_a_meal() {
        let mut abyss = scene(&[MIDDLE]);
        let hold = |abyss: &mut Abyss| {
            park(abyss);
            abyss.anglers[0].pos = MIDDLE + Vec3::new(100.0, 0.0, 0.0);
            abyss.anglers[0].yaw = std::f32::consts::PI;
            abyss.anglers[0].lure()
        };
        let lure = hold(&mut abyss);
        abyss.creatures[0].pos = lure - Vec3::X * 30.0;
        let mut closest = f32::INFINITY;
        for _ in 0..30 {
            tick_with(&mut abyss, FULL_THRUST);
            closest = closest.min(abyss.creatures[0].pos.distance(lure));
            hold(&mut abyss);
        }
        assert!(closest < EAT_REACH, "{closest}");
        assert_eq!(
            (abyss.creatures[0].motes, abyss.creatures[0].last_meal),
            (0, None)
        );
    }

    fn assert_round_start(abyss: &Abyss, creatures: usize) {
        assert_eq!(abyss.tick, 0);
        assert_eq!(abyss.anglers.len(), ANGLERS);
        for a in &abyss.anglers {
            assert!(inside(a.pos, ANGLER_RADIUS), "{}", a.pos);
            assert_eq!(
                (a.state, a.ticks, a.pitch, &a.lunge),
                (AnglerState::Cruising, 0, 0.0, &None)
            );
            assert!(a.hungry());
        }
        assert_eq!(abyss.motes.len(), creatures.max(8));
        for m in &abyss.motes {
            assert!(inside(m.pos, 0.0), "{}", m.pos);
        }
        assert_eq!(abyss.creatures.len(), creatures);
        let mut placed_far = 0;
        for c in &abyss.creatures {
            assert!(inside(c.pos, CREATURE_RADIUS), "{}", c.pos);
            assert_eq!((c.vel, c.pitch, c.mass), (Vec3::ZERO, 0.0, 1.0));
            assert_eq!(
                (c.motes, c.caught, c.last_meal, c.last_catch),
                (0, 0, None, None)
            );
            if abyss
                .anglers
                .iter()
                .all(|a| a.mouth().distance(c.pos) >= RESPAWN_CLEARANCE)
            {
                placed_far += 1;
            }
        }
        assert_eq!(placed_far, creatures);
    }

    #[test]
    fn round_start() {
        let mut abyss = Abyss::new(&[40], WORLD_SIZE, 3);
        assert_round_start(&abyss, 40);
        assert!(!abyss.lures_hidden);
        for t in 0..300 {
            abyss.advance(&busy(t, 40));
        }
        abyss.creatures[0].motes = 4;
        abyss.creatures[1].caught = 2;
        abyss.creatures[1].last_catch = Some((5, MIDDLE));
        abyss.creatures[2].last_meal = Some((6, MIDDLE));
        abyss.set_masses(&[72; 40]);
        abyss.reset(&[40]);
        assert_round_start(&abyss, 40);
        abyss.reset(&[3]);
        assert_round_start(&abyss, 3);
        abyss.set_masses(&[36, 40, 50]);
        abyss.reset(&[60]);
        assert_round_start(&abyss, 60);
    }

    #[test]
    fn score_and_tally() {
        let mut abyss = scene(&[MIDDLE, MIDDLE + Vec3::X * 100.0]);
        (abyss.creatures[0].motes, abyss.creatures[0].caught) = (7, 1);
        (abyss.creatures[1].motes, abyss.creatures[1].caught) = (1, 2);
        assert_eq!((abyss.score(0), abyss.score(1)), (20, -90));
        assert_eq!((abyss.tally_of(0), abyss.tally_of(1)), (7, 1));
        assert_eq!(abyss.position(1), Vec2::new(580.0, 270.0));
    }

    fn played(seed: u64, ticks: u32) -> Abyss {
        let mut abyss = Abyss::new(&[12], WORLD_SIZE, seed);
        abyss.set_masses(&[18, 36, 72, 40, 36, 36, 50, 36, 36, 20, 36, 90]);
        for t in 0..ticks {
            abyss.advance(&busy(t, 12));
        }
        abyss
    }

    #[test]
    fn same_seed_same_round() {
        let (a, b) = (played(9, 500), played(9, 500));
        assert_eq!(
            (&a.creatures, &a.motes, &a.anglers, a.tick),
            (&b.creatures, &b.motes, &b.anglers, b.tick)
        );
        let other = played(10, 500);
        assert_ne!(a.creatures, other.creatures);
    }

    #[test]
    fn populations_of_2_and_500_play_a_round() {
        for creatures in [2, 500] {
            let mut abyss = Abyss::new(&[creatures], WORLD_SIZE, 4);
            abyss.set_masses(&vec![FRESH_GENES; creatures]);
            for t in 0..ROUND_TICKS {
                abyss.advance(&busy(t, creatures));
            }
            assert_eq!(abyss.tick, ROUND_TICKS);
            assert!(
                abyss
                    .creatures
                    .iter()
                    .all(|c| inside(c.pos, CREATURE_RADIUS))
            );
        }
    }

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    fn glow(senses: &[f32; SENSE_COUNT]) -> [f32; 3] {
        [senses[0], senses[1], senses[2]]
    }

    fn body(senses: &[f32; SENSE_COUNT]) -> [f32; 3] {
        [senses[3], senses[4], senses[5]]
    }

    fn posed(spot: Vec3, yaw: f32, pitch: f32) -> Abyss {
        let mut abyss = scene(&[spot]);
        (abyss.creatures[0].yaw, abyss.creatures[0].pitch) = (yaw, pitch);
        abyss
    }

    #[test]
    fn pulls_point_the_right_way() {
        let (yaw, pitch) = (0.6, 0.3);
        let f = frame(yaw, pitch);
        let c = 1.0 - (100.0 - CREATURE_RADIUS) / GLOW_RANGE;
        for (dir, want) in [
            (f.forward, [0.0, 0.0, c]),
            (f.right, [c, 0.0, 0.0]),
            (f.up, [0.0, c, 0.0]),
            (-f.forward, [0.0, 0.0, -c]),
        ] {
            let mut abyss = posed(MIDDLE, yaw, pitch);
            abyss.motes[0].pos = MIDDLE + dir * 100.0;
            let senses = abyss.senses(0);
            assert!(close(glow(&senses), want), "{dir} {senses:?}");
            assert_eq!(body(&senses), [0.0; 3]);
        }
        let c = 1.0 - (150.0 - CREATURE_RADIUS - ANGLER_RADIUS) / ANGLER_RANGE;
        for (dir, want) in [
            (f.forward, [0.0, 0.0, c]),
            (f.right, [c, 0.0, 0.0]),
            (f.up, [0.0, c, 0.0]),
            (-f.forward, [0.0, 0.0, -c]),
        ] {
            let mut abyss = posed(MIDDLE, yaw, pitch);
            abyss.anglers[0].pos = MIDDLE + dir * 150.0;
            assert!(close(body(&abyss.senses(0)), want), "{dir}");
        }
        let mut abyss = posed(MIDDLE, yaw, pitch);
        abyss.motes[0].pos = MIDDLE + f.forward * (CREATURE_RADIUS + GLOW_RANGE + 0.1);
        abyss.anglers[0].pos =
            MIDDLE + f.right * (CREATURE_RADIUS + ANGLER_RADIUS + ANGLER_RANGE + 0.1);
        let senses = abyss.senses(0);
        assert_eq!((glow(&senses), body(&senses)), ([0.0; 3], [0.0; 3]));
    }

    fn lure_at(abyss: &mut Abyss, at: Vec3) {
        let a = &mut abyss.anglers[0];
        a.pos = at;
        a.pos = at - (a.lure() - a.pos);
        assert!(a.lure().distance(at) < 1e-3);
    }

    #[test]
    fn the_lure_is_a_glow() {
        let f = frame(0.0, 0.0);
        let spot = MIDDLE + f.forward * 100.0 + f.up * 20.0;
        let mut lured = posed(MIDDLE, 0.0, 0.0);
        lure_at(&mut lured, spot);
        lured.anglers[0].yaw = 2.0;
        lure_at(&mut lured, spot);
        let mut fed = posed(MIDDLE, 0.0, 0.0);
        fed.motes[0].pos = spot;
        assert!(glow(&fed.senses(0))[2] > 0.0);
        assert!(close(glow(&lured.senses(0)), glow(&fed.senses(0))));
        lured.lures_hidden = true;
        assert_eq!(glow(&lured.senses(0)), [0.0; 3]);
    }

    #[test]
    fn the_nearest_glow_wins() {
        let f = frame(0.0, 0.0);
        for (mote, lure, rightward) in [(60.0, 90.0, true), (90.0, 60.0, false)] {
            let mut abyss = posed(MIDDLE, 0.0, 0.0);
            abyss.motes[0].pos = MIDDLE + f.right * mote;
            abyss.anglers[0].yaw = 1.0;
            lure_at(&mut abyss, MIDDLE - f.right * lure);
            let right = glow(&abyss.senses(0))[0];
            assert_eq!(right > 0.0, rightward, "{right}");
            let nearest = mote.min(lure);
            assert!((right.abs() - (1.0 - (nearest - CREATURE_RADIUS) / GLOW_RANGE)).abs() < 1e-5);
        }
    }

    #[test]
    fn hungry_sense() {
        let f = frame(0.0, 0.0);
        for (state, hungry) in [
            (AnglerState::Cruising, 1.0),
            (AnglerState::Lunging, 1.0),
            (AnglerState::CoolingDown, 0.0),
            (AnglerState::Digesting, 0.0),
        ] {
            let mut abyss = posed(MIDDLE, 0.0, 0.0);
            abyss.anglers[0].pos = MIDDLE + f.forward * 150.0;
            abyss.anglers[0].state = state;
            assert_eq!(abyss.senses(0)[6], hungry, "{state:?}");
            abyss.anglers[0].pos = MIDDLE + f.forward * 400.0;
            assert_eq!(abyss.senses(0)[6], 0.0, "{state:?}");
        }
        for (cooling, hungry, sense) in [(150.0, 200.0, 0.0), (200.0, 150.0, 1.0)] {
            let mut abyss = posed(MIDDLE, 0.0, 0.0);
            abyss.anglers[0].pos = MIDDLE + f.forward * cooling;
            abyss.anglers[0].state = AnglerState::CoolingDown;
            abyss.anglers[1].pos = MIDDLE + f.right * hungry;
            abyss.anglers[1].state = AnglerState::Cruising;
            let senses = abyss.senses(0);
            assert_eq!(senses[6], sense);
            let [right, _, ahead] = body(&senses);
            assert_eq!(ahead > right, cooling < hungry, "{senses:?}");
        }
    }

    #[test]
    fn wall_ahead() {
        let wall = BOX.x - CREATURE_RADIUS;
        let at = |x: f32, yaw: f32| posed(Vec3::new(x, 270.0, 270.0), yaw, 0.0).senses(0)[7];
        assert_eq!(at(wall, 0.0), 1.0);
        assert!((at(wall - 75.0, 0.0) - 0.5).abs() < 1e-5);
        assert_eq!(at(wall - 150.0, 0.0), 0.0);
        assert_eq!(at(wall - 300.0, 0.0), 0.0);
        assert_eq!(at(wall, std::f32::consts::PI), 0.0);
        let floor = posed(
            Vec3::new(480.0, CREATURE_RADIUS + 30.0, 270.0),
            0.0,
            -MAX_PITCH,
        );
        let expected = 1.0 - 30.0 / ops::sin(MAX_PITCH) / WALL_RANGE;
        assert!((floor.senses(0)[7] - expected).abs() < 1e-5);
    }

    #[test]
    fn pitch_and_speed() {
        for pitch in [-MAX_PITCH, -0.3, 0.0, 0.8, MAX_PITCH] {
            let mut abyss = posed(MIDDLE, 0.4, pitch);
            let forward = abyss.creatures[0].frame().forward;
            for (speed, sensed) in [(2.0, 1.0), (0.5, 0.5), (-0.5, -0.5), (-3.0, -1.0)] {
                abyss.creatures[0].vel = forward * TOP_SPEED * speed;
                let senses = abyss.senses(0);
                assert_eq!(senses[8], ops::sin(pitch));
                assert!((senses[9] - sensed).abs() < 1e-5, "{speed} {senses:?}");
                assert_eq!(senses[10], 1.0);
            }
        }
    }

    fn in_range(senses: &[f32; SENSE_COUNT]) -> bool {
        senses.iter().all(|s| s.is_finite() && s.abs() <= 1.0)
    }

    #[test]
    fn senses_stay_in_range_and_finite() {
        for seed in [1, 2, 3] {
            let mut abyss = Abyss::new(&[12], WORLD_SIZE, seed);
            for t in 0..2_000 {
                for i in 0..12 {
                    assert!(in_range(&abyss.senses(i)), "{seed} {t} {i}");
                }
                abyss.advance(&busy(t, 12));
            }
        }
        let mut abyss = posed(MIDDLE, 0.0, 0.0);
        abyss.motes[0].pos = MIDDLE;
        abyss.anglers[0].pos = MIDDLE;
        let senses = abyss.senses(0);
        assert!(in_range(&senses), "{senses:?}");
        assert_eq!((glow(&senses), body(&senses)), ([0.0; 3], [0.0; 3]));
        for corner in [Vec3::splat(CREATURE_RADIUS), BOX - CREATURE_RADIUS] {
            for pitch in [-MAX_PITCH, 0.0, MAX_PITCH] {
                let senses = posed(corner, 1.0, pitch).senses(0);
                assert!(in_range(&senses), "{corner} {senses:?}");
            }
        }
    }
}
