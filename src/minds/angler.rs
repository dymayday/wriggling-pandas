use std::f32::consts::{PI, TAU};

use bevy::math::{Vec2, Vec3, ops};
use rand::RngExt;
use rand::rngs::StdRng;

use crate::minds::abyss::{
    BOX, CREATURE_RADIUS, Creature, EAT_REACH, Frame, MAX_PITCH, TOP_SPEED, TURN_RATE, frame,
    random_spot, walled,
};

pub const ANGLERS: usize = 2;
pub const ANGLER_RADIUS: f32 = 30.0;
pub const COOLDOWN_TICKS: u32 = 60;
pub const DIGEST_TICKS: u32 = 240;
const STALK_AHEAD: f32 = 50.0;
const STALK_UP: f32 = 25.0;
pub const CRUISE_SPEED: f32 = TOP_SPEED / 3.0;
/// Radians per tick: a quarter of a creature's at mass 1.
pub const ANGLER_TURN_RATE: f32 = TURN_RATE / 4.0;
/// The pitch an angler keeps within, but for a lunge's facing.
pub const CRUISE_PITCH: f32 = std::f32::consts::FRAC_PI_4;
/// A creature whose gap is under this is chased.
pub const CHASE_GAP: f32 = 350.0;
/// A wander point this near is drawn again.
pub const WANDER_REACH: f32 = 50.0;
/// How near the mouth a creature in the cone triggers a strike.
pub const STRIKE_REACH: f32 = 80.0;
/// The cosine of the cone's half angle, 40 degrees.
pub const STRIKE_COS: f32 = 0.766_044_4;
pub const LUNGE_SPEED: f32 = 10.0;
pub const LUNGE_TICKS: u32 = 9;
/// How near the mouth a lunge catches a creature.
pub const CATCH_REACH: f32 = 20.0;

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

    fn enter(&mut self, state: AnglerState) {
        (self.state, self.ticks) = (state, 0);
    }

    pub(super) fn act(
        &mut self,
        creatures: &[Creature],
        taken: &mut [bool],
        tick: u32,
        rng: &mut StdRng,
    ) -> Option<usize> {
        if self.state == AnglerState::Cruising
            && let Some((target, by_lure)) = self.trigger(creatures, taken)
        {
            self.strike(creatures[target].pos, target, by_lure, tick);
        }
        if self.state == AnglerState::Lunging {
            return self.lunge_step(creatures, taken);
        }
        let speed = match self.state {
            AnglerState::Digesting => CRUISE_SPEED / 2.0,
            _ => CRUISE_SPEED,
        };
        self.cruise(creatures, taken, speed, rng);
        self.ticks += 1;
        let rested = match self.state {
            AnglerState::CoolingDown => COOLDOWN_TICKS,
            AnglerState::Digesting => DIGEST_TICKS,
            _ => u32::MAX,
        };
        if self.ticks >= rested {
            self.enter(AnglerState::Cruising);
        }
        None
    }

    fn trigger(&self, creatures: &[Creature], taken: &[bool]) -> Option<(usize, bool)> {
        let (lure, mouth, forward) = (self.lure(), self.mouth(), self.frame().forward);
        let free = |&(i, _): &(usize, &Creature)| !taken[i];
        let touching = |(_, c): &(usize, &Creature)| c.pos.distance(lure) <= EAT_REACH;
        let in_cone = |(_, c): &(usize, &Creature)| {
            let to = c.pos - self.pos;
            c.pos.distance(mouth) <= STRIKE_REACH && to.dot(forward) >= STRIKE_COS * to.length()
        };
        let mut free_creatures = creatures.iter().enumerate().filter(free);
        if let Some((i, _)) = free_creatures.clone().find(touching) {
            return Some((i, true));
        }
        free_creatures.find(in_cone).map(|(i, _)| (i, false))
    }

    fn strike(&mut self, at: Vec3, target: usize, by_lure: bool, tick: u32) {
        let to = at - self.pos;
        if to != Vec3::ZERO {
            let level = Vec2::new(to.x, to.z).length();
            self.yaw = ops::atan2(to.z, to.x).rem_euclid(TAU);
            self.pitch = ops::atan2(to.y, level).clamp(-MAX_PITCH, MAX_PITCH);
        }
        self.lunge = Some(Lunge {
            started: tick,
            from: self.pos,
            target,
            by_lure,
            caught: None,
        });
        self.enter(AnglerState::Lunging);
    }

    fn lunge_step(&mut self, creatures: &[Creature], taken: &mut [bool]) -> Option<usize> {
        self.pos = walled(
            self.pos + self.frame().forward * LUNGE_SPEED,
            Vec3::ZERO,
            ANGLER_RADIUS,
        )
        .0;
        self.ticks += 1;
        let mouth = self.mouth();
        let caught = (0..creatures.len())
            .find(|&i| !taken[i] && creatures[i].pos.distance(mouth) <= CATCH_REACH);
        if let Some(i) = caught {
            taken[i] = true;
            if let Some(lunge) = &mut self.lunge {
                lunge.caught = Some(i);
            }
            self.enter(AnglerState::Digesting);
        } else if self.ticks >= LUNGE_TICKS {
            self.enter(AnglerState::CoolingDown);
        }
        caught
    }

    fn cruise(&mut self, creatures: &[Creature], taken: &[bool], speed: f32, rng: &mut StdRng) {
        let chased = (0..creatures.len())
            .filter(|&i| !taken[i])
            .map(|i| (creatures[i].pos, creatures[i].pos.distance(self.pos)))
            .filter(|&(_, d)| d - ANGLER_RADIUS - CREATURE_RADIUS < CHASE_GAP)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let goal = match chased {
            Some((pos, _)) => pos,
            None => {
                if self.pos.distance(self.wander) < WANDER_REACH {
                    self.wander = random_spot(rng, ANGLER_RADIUS);
                }
                self.wander
            }
        };
        self.steer(goal - self.pos);
        self.pos = walled(
            self.pos + self.frame().forward * speed,
            Vec3::ZERO,
            ANGLER_RADIUS,
        )
        .0;
    }

    fn steer(&mut self, to: Vec3) {
        if to == Vec3::ZERO {
            return;
        }
        let level = Vec2::new(to.x, to.z).length();
        let yaw = ops::atan2(to.z, to.x);
        let pitch = ops::atan2(to.y, level).clamp(-CRUISE_PITCH, CRUISE_PITCH);
        let turn = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        let rate = ANGLER_TURN_RATE;
        self.yaw = (self.yaw + turn.clamp(-rate, rate)).rem_euclid(TAU);
        self.pitch += (pitch - self.pitch).clamp(-rate, rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minds::abyss::{
        Abyss, CATCH_POINTS, CONTROL_COUNT, CREATURE_RADIUS, EAT_REACH, MAX_PITCH,
        RESPAWN_CLEARANCE,
    };
    use crate::world::{WORLD_SIZE, World};

    const MIDDLE: Vec3 = Vec3::new(480.0, 270.0, 270.0);
    const PARK: Vec3 = Vec3::new(40.0, 500.0, 40.0);
    const STILL: [f32; CONTROL_COUNT] = [0.0; CONTROL_COUNT];
    const COS_40: f32 = 0.766_044_4;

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

    fn park(abyss: &mut Abyss) {
        abyss.anglers[1] = angler(PARK, 0.0, 0.0, AnglerState::Digesting);
    }

    fn staged(spots: &[Vec3], pos: Vec3, yaw: f32, pitch: f32) -> Abyss {
        let mut abyss = Abyss::new(&[spots.len()], WORLD_SIZE, 5);
        for (c, &spot) in abyss.creatures.iter_mut().zip(spots) {
            (c.pos, c.vel, c.yaw, c.pitch) = (spot, Vec3::ZERO, 0.0, 0.0);
        }
        abyss.anglers[0] = angler(pos, yaw, pitch, AnglerState::Cruising);
        park(&mut abyss);
        abyss
    }

    fn step(abyss: &mut Abyss) {
        park(abyss);
        let still = vec![STILL; abyss.creatures.len()];
        abyss.advance(&still);
    }

    fn wall_staging() -> Abyss {
        staged(
            &[Vec3::new(952.0, 295.0, 270.0)],
            Vec3::new(930.0, 270.0, 270.0),
            0.0,
            0.0,
        )
    }

    fn facing(a: &Angler, at: Vec3) -> f32 {
        a.frame().forward.dot((at - a.pos).normalize())
    }

    #[test]
    fn cruising_steers_and_wanders() {
        let start = Vec3::new(300.0, 270.0, 270.0);
        let prey = Vec3::new(300.0, 270.0, 500.0);
        let mut abyss = staged(&[prey], start, 0.0, 0.0);
        abyss.anglers[0].wander = Vec3::new(100.0, 270.0, 100.0);
        let before = facing(&abyss.anglers[0], prey);
        for _ in 0..20 {
            step(&mut abyss);
        }
        assert_eq!(abyss.anglers[0].state, AnglerState::Cruising);
        assert!(facing(&abyss.anglers[0], prey) > before + 0.2);

        let goal = Vec3::new(300.0, 270.0, 450.0);
        let mut abyss = staged(&[Vec3::new(900.0, 500.0, 500.0)], start, 0.0, 0.0);
        abyss.anglers[0].wander = goal;
        let before = facing(&abyss.anglers[0], goal);
        for _ in 0..20 {
            step(&mut abyss);
        }
        assert!(facing(&abyss.anglers[0], goal) > before + 0.2);
        assert_eq!(abyss.anglers[0].wander, goal);

        let mut abyss = staged(&[Vec3::new(900.0, 500.0, 500.0)], start, 0.0, 0.0);
        let near = start + Vec3::X * 56.0;
        abyss.anglers[0].wander = near;
        let mut redrawn = None;
        for t in 0..20 {
            let close = abyss.anglers[0].pos.distance(near) < WANDER_REACH;
            step(&mut abyss);
            if abyss.anglers[0].wander != near {
                redrawn = Some(t);
                assert!(close, "redrawn at {t} before it came within reach");
                break;
            }
        }
        assert!(redrawn.is_some());
        let wander = abyss.anglers[0].wander;
        assert!(
            wander.cmpge(Vec3::splat(ANGLER_RADIUS)).all()
                && wander.cmple(BOX - ANGLER_RADIUS).all()
        );
    }

    #[test]
    fn hiding_the_lure_changes_sensing_only() {
        let mut shown = wall_staging();
        let mut hidden = wall_staging();
        hidden.lures_hidden = true;
        let (seen, unseen) = (shown.senses(0), hidden.senses(0));
        assert_ne!(seen[..3], unseen[..3]);
        assert_eq!(seen[3..], unseen[3..]);
        step(&mut shown);
        step(&mut hidden);
        assert_eq!(shown.anglers[0].lunge, hidden.anglers[0].lunge);
        assert!(matches!(
            shown.anglers[0].lunge,
            Some(Lunge {
                target: 0,
                by_lure: true,
                ..
            })
        ));
    }

    #[test]
    fn a_strike_needs_hunger_and_a_trigger() {
        let in_cone = MIDDLE + Vec3::new(70.0, 10.0, 0.0);
        for (state, strikes) in [
            (AnglerState::Cruising, true),
            (AnglerState::CoolingDown, false),
            (AnglerState::Digesting, false),
        ] {
            let mut abyss = staged(&[in_cone], MIDDLE, 0.0, 0.0);
            abyss.anglers[0].state = state;
            step(&mut abyss);
            assert_eq!(abyss.anglers[0].lunge.is_some(), strikes, "{state:?}");
        }
        let mut abyss = staged(&[in_cone], MIDDLE, 0.0, 0.0);
        step(&mut abyss);
        assert!(matches!(
            abyss.anglers[0].lunge,
            Some(Lunge {
                by_lure: false,
                target: 0,
                ..
            })
        ));

        let beside = MIDDLE + Vec3::new(20.0, 0.0, 60.0);
        let a = angler(MIDDLE, 0.0, 0.0, AnglerState::Cruising);
        assert!(beside.distance(a.mouth()) <= STRIKE_REACH);
        assert!(beside.distance(a.lure()) > EAT_REACH);
        let mut abyss = staged(&[beside], MIDDLE, 0.0, 0.0);
        step(&mut abyss);
        assert_eq!(abyss.anglers[0].lunge, None);

        let abyss = wall_staging();
        let (a, c) = (&abyss.anglers[0], abyss.creatures[0].pos);
        assert!(facing(a, c) < COS_40);
        assert!(c.distance(a.lure()) <= EAT_REACH);
        let mut abyss = wall_staging();
        step(&mut abyss);
        assert!(abyss.anglers[0].lunge.as_ref().is_some_and(|l| l.by_lure));
    }

    #[test]
    fn the_target_is_a_lure_toucher_first() {
        let lure = angler(MIDDLE, 0.0, 0.0, AnglerState::Cruising).lure();
        let in_cone = MIDDLE + Vec3::new(60.0, -10.0, 0.0);
        let mut abyss = staged(&[in_cone, lure], MIDDLE, 0.0, 0.0);
        step(&mut abyss);
        let lunge = abyss.anglers[0].lunge.clone().unwrap();
        assert_eq!((lunge.target, lunge.by_lure), (1, true));

        let mut abyss = staged(&[lure + Vec3::X * 3.0, lure], MIDDLE, 0.0, 0.0);
        step(&mut abyss);
        let lunge = abyss.anglers[0].lunge.clone().unwrap();
        assert_eq!((lunge.target, lunge.by_lure), (0, true));
    }

    #[test]
    fn a_lunge_aims_from_the_centre_and_slides_along_walls() {
        let prey = MIDDLE + Vec3::new(60.0, 30.0, 20.0);
        let mut abyss = staged(&[prey], MIDDLE, 0.0, 0.0);
        step(&mut abyss);
        let a = &abyss.anglers[0];
        assert_eq!(a.state, AnglerState::Lunging);
        assert_eq!(a.lunge.as_ref().unwrap().from, MIDDLE);
        assert!(a.frame().forward.dot((prey - MIDDLE).normalize()) > 0.999_99);
        assert!((a.pos - (MIDDLE + a.frame().forward * LUNGE_SPEED)).length() < 1e-4);

        let pitch = 45.0_f32.to_radians();
        let above = MIDDLE + Vec3::new(13.02, 73.86, 0.0);
        let mut abyss = staged(&[above], MIDDLE, 0.0, pitch);
        assert!(facing(&abyss.anglers[0], above) >= COS_40);
        step(&mut abyss);
        assert_eq!(abyss.anglers[0].state, AnglerState::Lunging);
        assert_eq!(abyss.anglers[0].pitch, MAX_PITCH);

        let mut abyss = staged(
            &[PARK + Vec3::X * 300.0],
            Vec3::new(928.0, 270.0, 270.0),
            0.0,
            30.0_f32.to_radians(),
        );
        let a = &mut abyss.anglers[0];
        (a.state, a.ticks) = (AnglerState::Lunging, 3);
        let (yaw, pitch) = (a.yaw, a.pitch);
        step(&mut abyss);
        let a = &abyss.anglers[0];
        assert!(
            (a.pos - Vec3::new(930.0, 270.0 + LUNGE_SPEED / 2.0, 270.0)).length() < 1e-4,
            "{}",
            a.pos
        );
        assert_eq!((a.yaw, a.pitch), (yaw, pitch));
    }

    fn caught_resting_at(abyss: &mut Abyss) {
        for _ in 0..LUNGE_TICKS {
            step(abyss);
            if abyss.creatures[0].caught > 0 {
                break;
            }
        }
        assert_eq!(abyss.creatures[0].caught, 1);
        let lunge = abyss.anglers[0].lunge.clone().unwrap();
        assert_eq!(
            (lunge.target, lunge.by_lure, lunge.caught),
            (0, true, Some(0))
        );
    }

    #[test]
    fn resting_touchers_are_caught() {
        let cruise = CRUISE_PITCH;
        for pitch in [0.0, cruise, -cruise] {
            let lure = angler(MIDDLE, 0.4, pitch, AnglerState::Cruising).lure();
            let mut abyss = staged(&[lure], MIDDLE, 0.4, pitch);
            caught_resting_at(&mut abyss);
        }
        let floor = Vec3::new(480.0, ANGLER_RADIUS, 270.0);
        let lure = angler(floor, 0.0, -cruise, AnglerState::Cruising).lure();
        assert_eq!(lure.y, 0.0);
        let mut abyss = staged(&[lure + Vec3::Y * CREATURE_RADIUS], floor, 0.0, -cruise);
        caught_resting_at(&mut abyss);
    }

    #[test]
    fn a_catch_ends_the_lunge_and_starts_digesting() {
        let lure = angler(MIDDLE, 0.0, 0.0, AnglerState::Cruising).lure();
        let mut abyss = staged(&[lure], MIDDLE, 0.0, 0.0);
        caught_resting_at(&mut abyss);
        let c = &abyss.creatures[0];
        assert_eq!(abyss.score(0), -CATCH_POINTS);
        assert_eq!(c.last_catch, Some((abyss.tick, lure)));
        assert_eq!((c.vel, c.pitch), (Vec3::ZERO, 0.0));
        for a in &abyss.anglers {
            assert!(a.mouth().distance(c.pos) >= RESPAWN_CLEARANCE);
        }
        assert_eq!(
            (abyss.anglers[0].state, abyss.anglers[0].ticks),
            (AnglerState::Digesting, 0)
        );
        let mut digesting = 0;
        while abyss.anglers[0].state == AnglerState::Digesting {
            let was = abyss.anglers[0].pos;
            abyss.creatures[0].pos = PARK + Vec3::X * 300.0;
            step(&mut abyss);
            if abyss.anglers[0].state == AnglerState::Digesting {
                assert!((abyss.anglers[0].pos.distance(was) - CRUISE_SPEED / 2.0).abs() < 1e-3);
            }
            digesting += 1;
        }
        assert_eq!(digesting, DIGEST_TICKS);
        assert_eq!(abyss.anglers[0].state, AnglerState::Cruising);
        assert!(abyss.anglers[0].hungry());

        let pitch = 45.0_f32.to_radians();
        let above = MIDDLE + Vec3::new(13.02, 73.86, 0.0);
        let mut abyss = staged(&[above], MIDDLE, 0.0, pitch);
        step(&mut abyss);
        assert_eq!(abyss.anglers[0].pitch, MAX_PITCH);
        let away = PARK + Vec3::X * 300.0;
        abyss.creatures[0].pos = away;
        let mut lunging = 1;
        while abyss.anglers[0].state == AnglerState::Lunging {
            step(&mut abyss);
            lunging += 1;
        }
        assert_eq!(lunging, LUNGE_TICKS);
        assert_eq!(abyss.anglers[0].state, AnglerState::CoolingDown);
        assert_eq!(abyss.anglers[0].lunge.as_ref().unwrap().caught, None);
        let (mut cooling, mut cooled_pitch) = (0, MAX_PITCH);
        while abyss.anglers[0].state == AnglerState::CoolingDown {
            let was = abyss.anglers[0].pos;
            let a = &abyss.anglers[0];
            abyss.creatures[0].pos =
                (a.pos + a.frame().forward * 60.0).clamp(Vec3::splat(8.0), BOX - 8.0);
            step(&mut abyss);
            cooling += 1;
            let a = &abyss.anglers[0];
            if a.state == AnglerState::CoolingDown {
                assert!((a.pos.distance(was) - CRUISE_SPEED).abs() < 1e-3);
                cooled_pitch = a.pitch;
            }
        }
        assert_eq!(cooling, COOLDOWN_TICKS);
        assert!(abyss.anglers[0].hungry());
        let a = &abyss.anglers[0];
        abyss.creatures[0].pos =
            (a.pos + a.frame().forward * 60.0).clamp(Vec3::splat(8.0), BOX - 8.0);
        step(&mut abyss);
        let started = abyss.anglers[0].lunge.as_ref().unwrap().started;
        assert_eq!(started, abyss.tick);
        assert!(cooled_pitch.abs() <= CRUISE_PITCH, "{cooled_pitch}");
    }

    #[test]
    fn one_creature_one_catch_per_tick() {
        let mut abyss = wall_staging();
        let prey = abyss.creatures[0].pos;
        abyss.anglers[1] = angler(
            prey - Vec3::new(80.0, 25.0, 0.0),
            0.0,
            0.0,
            AnglerState::Cruising,
        );
        assert!(abyss.anglers[1].lure().distance(prey) < 1e-3);
        abyss.advance(&[STILL]);
        assert_eq!(abyss.creatures[0].caught, 1);
        assert_eq!(abyss.score(0), -CATCH_POINTS);
        assert_eq!(abyss.anglers[0].state, AnglerState::Digesting);
        assert_eq!(
            (abyss.anglers[1].state, &abyss.anglers[1].lunge),
            (AnglerState::Cruising, &None)
        );

        let prey = MIDDLE;
        let mut abyss = staged(&[prey], prey - Vec3::new(80.0, 25.0, 0.0), 0.0, 0.0);
        abyss.anglers[1] = angler(
            prey + Vec3::new(80.0, -25.0, 0.0),
            std::f32::consts::PI,
            0.0,
            AnglerState::Cruising,
        );
        assert!(abyss.anglers[0].lure().distance(prey) < 1e-3);
        assert!(abyss.anglers[1].lure().distance(prey) < 1e-3);
        let mut ticks = 0;
        while abyss.creatures[0].caught == 0 && ticks < LUNGE_TICKS {
            abyss.advance(&[STILL]);
            ticks += 1;
            if abyss.creatures[0].caught == 0 {
                let mouths = abyss
                    .anglers
                    .iter()
                    .filter(|a| a.mouth().distance(prey) <= CATCH_REACH);
                assert_eq!(mouths.count(), 0);
            }
        }
        assert_eq!(abyss.creatures[0].caught, 1);
        assert_eq!(abyss.score(0), -CATCH_POINTS);
        let states: Vec<AnglerState> = abyss.anglers.iter().map(|a| a.state).collect();
        assert_eq!(states, [AnglerState::Digesting, AnglerState::Lunging]);
        let second = abyss.anglers[1].lunge.as_ref().unwrap();
        assert_eq!(second.caught, None);
        let mouths_on_prey = abyss
            .anglers
            .iter()
            .filter(|a| a.mouth().distance(prey) <= CATCH_REACH)
            .count();
        assert_eq!(mouths_on_prey, 2);
    }

    #[test]
    fn the_lunge_record() {
        let mut abyss = wall_staging();
        step(&mut abyss);
        let tick = abyss.tick;
        assert!(matches!(
            abyss.anglers[0].lunge,
            Some(Lunge { started, target: 0, by_lure: true, caught: Some(0), .. }) if started == tick
        ));
        assert_eq!(abyss.anglers[0].state, AnglerState::Digesting);
        let record = abyss.anglers[0].lunge.clone();
        for _ in 0..DIGEST_TICKS + 30 {
            abyss.creatures[0].pos = PARK + Vec3::X * 300.0;
            step(&mut abyss);
            assert_eq!(abyss.anglers[0].lunge, record);
        }
        assert_eq!(abyss.anglers[0].state, AnglerState::Cruising);

        let mut abyss = staged(
            &[
                MIDDLE + Vec3::new(70.0, 0.0, 0.0),
                MIDDLE + Vec3::new(55.0, 0.0, 4.0),
            ],
            MIDDLE,
            0.0,
            0.0,
        );
        step(&mut abyss);
        let lunge = abyss.anglers[0].lunge.clone().unwrap();
        assert_eq!(
            (lunge.target, lunge.by_lure, lunge.caught),
            (0, false, Some(1))
        );
        assert_eq!(
            (abyss.creatures[0].caught, abyss.creatures[1].caught),
            (0, 1)
        );
    }

    #[test]
    fn the_lure_stays_in_the_box() {
        let (lo, hi) = (ANGLER_RADIUS, BOX - ANGLER_RADIUS);
        let mut spots = Vec::new();
        for x in [lo, BOX.x / 2.0, hi.x] {
            for y in [lo, BOX.y / 2.0, hi.y] {
                for z in [lo, BOX.z / 2.0, hi.z] {
                    spots.push(Vec3::new(x, y, z));
                }
            }
        }
        for pos in spots {
            for yaw in (0..16).map(|k| k as f32 * TAU / 16.0) {
                for pitch in (-7..=7).map(|k| k as f32 * MAX_PITCH / 7.0) {
                    let lure = angler(pos, yaw, pitch, AnglerState::Cruising).lure();
                    assert!(
                        lure.cmpge(Vec3::ZERO).all() && lure.cmple(BOX).all(),
                        "{pos} {yaw} {pitch} {lure}"
                    );
                }
            }
        }
    }
}
