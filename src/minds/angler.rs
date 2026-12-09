use std::f32::consts::TAU;

use bevy::math::Vec3;
use rand::RngExt;
use rand::rngs::StdRng;

use crate::minds::abyss::{BOX, Frame, frame, random_spot};

pub const ANGLERS: usize = 2;
pub const ANGLER_RADIUS: f32 = 30.0;
pub const COOLDOWN_TICKS: u32 = 60;
pub const DIGEST_TICKS: u32 = 240;
const STALK_AHEAD: f32 = 50.0;
const STALK_UP: f32 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnglerState {
    Cruising,
    Lunging,
    CoolingDown,
    Digesting,
}

/// An angler's latest lunge, kept until the next one starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Lunge {
    pub started: u32,
    pub from: Vec3,
    pub target: usize,
    pub by_lure: bool,
    pub caught: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Angler {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub state: AnglerState,
    /// Ticks spent in `state`.
    pub ticks: u32,
    pub lunge: Option<Lunge>,
    wander: Vec3,
}

impl Angler {
    /// A round's start: a random spot inset by its radius, hungry, level, facing a random yaw.
    pub(super) fn placed(rng: &mut StdRng) -> Self {
        let pos = random_spot(rng, ANGLER_RADIUS);
        let yaw = rng.random_range(0.0..TAU);
        let wander = random_spot(rng, ANGLER_RADIUS);
        Angler {
            pos,
            yaw,
            pitch: 0.0,
            state: AnglerState::Cruising,
            ticks: 0,
            lunge: None,
            wander,
        }
    }

    pub fn frame(&self) -> Frame {
        frame(self.yaw, self.pitch)
    }

    pub fn mouth(&self) -> Vec3 {
        self.pos + self.frame().forward * ANGLER_RADIUS
    }

    /// Ahead of and above the mouth on its stalk, kept inside the box.
    pub fn lure(&self) -> Vec3 {
        let f = self.frame();
        (self.mouth() + f.forward * STALK_AHEAD + f.up * STALK_UP).clamp(Vec3::ZERO, BOX)
    }

    /// Whether it can strike or is striking: what the creatures' `hungry` sense and its eyes show.
    pub fn hungry(&self) -> bool {
        matches!(self.state, AnglerState::Cruising | AnglerState::Lunging)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn angler(pos: Vec3, yaw: f32, pitch: f32, state: AnglerState) -> Angler {
        Angler {
            pos,
            yaw,
            pitch,
            state,
            ticks: 0,
            lunge: None,
            wander: pos,
        }
    }

    #[test]
    fn mouth_and_lure() {
        let middle = BOX / 2.0;
        for (yaw, pitch) in [(0.0, 0.0), (1.0, 0.3), (-2.0, -0.7)] {
            let a = angler(middle, yaw, pitch, AnglerState::Cruising);
            let f = a.frame();
            assert!((a.mouth() - (middle + f.forward * 30.0)).length() < 1e-4);
            let lure = a.mouth() + f.forward * 50.0 + f.up * 25.0;
            assert!((a.lure() - lure).length() < 1e-4);
        }
        let at_wall = angler(
            Vec3::new(930.0, 270.0, 270.0),
            0.0,
            0.0,
            AnglerState::Cruising,
        );
        assert_eq!(at_wall.mouth(), Vec3::new(960.0, 270.0, 270.0));
        assert_eq!(at_wall.lure(), Vec3::new(960.0, 295.0, 270.0));
        for pos in [Vec3::new(30.0, 30.0, 30.0), BOX - 30.0] {
            for (yaw, pitch) in [(0.0, -0.78), (3.0, 0.78), (1.5, 0.0), (-1.5, 1.2)] {
                let lure = angler(pos, yaw, pitch, AnglerState::Cruising).lure();
                assert!(
                    lure.cmpge(Vec3::ZERO).all() && lure.cmple(BOX).all(),
                    "{lure}"
                );
            }
        }
    }

    #[test]
    fn hungry_reads_cruising_and_lunging() {
        let at = |state| angler(BOX / 2.0, 0.0, 0.0, state).hungry();
        assert!(at(AnglerState::Cruising));
        assert!(at(AnglerState::Lunging));
        assert!(!at(AnglerState::CoolingDown));
        assert!(!at(AnglerState::Digesting));
    }
}
