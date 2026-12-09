use bevy::math::{Vec2, Vec3, ops};
use rand::rngs::StdRng;

use crate::minds::angler::Angler;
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mote {
    pub pos: Vec3,
    moved_on: Option<u32>,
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

    fn new(_counts: &[usize], _size: Vec2, _seed: u64) -> Self {
        todo!()
    }

    fn reset(&mut self, _counts: &[usize]) {
        todo!()
    }

    fn begin_round(&mut self, _genes: &[usize]) {
        todo!()
    }

    fn senses(&self, _actor: usize) -> [f32; SENSE_COUNT] {
        todo!()
    }

    fn advance(&mut self, _controls: &[Self::Controls]) {
        todo!()
    }

    fn score(&self, _actor: usize) -> i32 {
        todo!()
    }

    fn position(&self, actor: usize) -> Vec2 {
        self.creatures[actor].pos.truncate()
    }

    fn tally_of(&self, _actor: usize) -> u32 {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
