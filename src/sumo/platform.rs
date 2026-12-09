use std::f32::consts::TAU;
use std::ops::RangeInclusive;

use bevy::math::{Vec2, ops};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::world::{Eyes, ROUND_TICKS, Side, WORLD_HEIGHT, WORLD_SIZE, World};

pub const PLATFORM_RADIUS: f32 = 250.0;
pub const BOT_RADIUS: f32 = 10.0;
pub const BOUT_TICKS: u32 = 1000;
pub const BREAK_TICKS: u32 = 60;
/// A bout is planned only if it and its break fit in the ticks left.
pub const MIN_BOUT_TICKS: u32 = 300;
pub const BOUT_TICKS_RANGE: RangeInclusive<u32> = MIN_BOUT_TICKS..=ROUND_TICKS - BREAK_TICKS;
pub const START_SHARE: f32 = 0.85;
pub const START_TRIES: u32 = 100;
/// Radians per tick at full turn.
pub const TURN_RATE: f32 = 0.12;
pub const THRUST: f32 = 0.08;
pub const DRAG: f32 = 0.03;
pub const BRACE_DRAG: f32 = 0.08;
pub const BRACE_MASS: f32 = 2.0;
pub const TOP_SPEED: f32 = THRUST * (1.0 - DRAG) / DRAG;
pub const BOUNCE: f32 = 0.8;
pub const KICK: f32 = 2.0;
pub const HIT_SPEED: f32 = 0.5;
pub const CREDIT_TICKS: u32 = 90;
/// Inner, outer.
pub const EYE_DEG: (f32, f32) = (10.0, 120.0);
/// How far the rim ahead, the eyes and the closing rival reach.
pub const SIGHT: f32 = 150.0;
pub const SURVIVAL_POINTS: f32 = 50.0;
pub const KNOCKOUT_POINTS: f32 = 100.0;
pub const LAST_STANDING_POINTS: f32 = 50.0;
pub const SENSE_COUNT: usize = 10;
/// `[turn, thrust, brace]`.
pub const CONTROL_COUNT: usize = 3;
/// The bots a game may start with.
pub const BOTS: RangeInclusive<usize> = 2..=200;
/// The radii a platform may start at.
pub const RADII: RangeInclusive<f32> = 100.0..=1000.0;

/// The board a platform of `radius` is played on: `WORLD_SIZE` scaled by
/// `radius / PLATFORM_RADIUS`, so the default radius is the default board.
pub fn board_for(radius: f32) -> Vec2 {
    WORLD_SIZE * (radius / PLATFORM_RADIUS)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub heading: f32,
    pub braced: bool,
    /// The world tick on which it fell in this bout; `None` while it stands.
    pub fell_at: Option<u32>,
    /// The rival of its last hit in this bout, and the world tick of it.
    pub last_touch: Option<(usize, u32)>,
    /// Ticks stood in this bout.
    pub stood: u32,
    /// The round so far: banked shares of bouts stood (1.0 is a whole bout), knockouts,
    /// bouts won as the last one standing.
    pub survival: f32,
    pub knockouts: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Bout { played: u32, length: u32 },
    Break { played: u32 },
}

pub struct Platform {
    pub bots: Vec<Bot>,
    /// Ticks played since `reset`.
    pub tick: u32,
    pub radius: f32,
    pub phase: Phase,
    /// Bouts banked this round.
    pub bouts: u32,
    /// The radius every bout starts at: `PLATFORM_RADIUS * size.y / WORLD_HEIGHT`.
    pub full_radius: f32,
    /// The board's centre, where the platform stands.
    pub centre: Vec2,
    size: Vec2,
    bout_ticks: u32,
    rng: StdRng,
}

impl Platform {
    pub fn set_bout_ticks(&mut self, ticks: u32) {
        assert!(BOUT_TICKS_RANGE.contains(&ticks), "{ticks}");
        if ticks != self.bout_ticks {
            self.bout_ticks = ticks;
            self.reset(&[self.bots.len()]);
        }
    }

    fn start_bout(&mut self, length: u32) {
        self.radius = self.full_radius;
        self.phase = Phase::Bout { played: 0, length };
        for i in 0..self.bots.len() {
            let mut spot = self.start_spot();
            for _ in 0..START_TRIES {
                let free = |b: &Bot| b.pos.distance(spot) >= 2.0 * BOT_RADIUS;
                if self.bots[..i].iter().all(free) {
                    break;
                }
                spot = self.start_spot();
            }
            let heading = self.rng.random_range(0.0..TAU);
            self.bots[i] = Bot {
                pos: spot,
                vel: Vec2::ZERO,
                heading,
                braced: false,
                fell_at: None,
                last_touch: None,
                stood: 0,
                ..self.bots[i]
            };
        }
    }

    fn start_spot(&mut self) -> Vec2 {
        let distance = START_SHARE * self.full_radius * self.rng.random_range(0.0..=1.0_f32).sqrt();
        let (forward, _) = axes(self.rng.random_range(0.0..TAU));
        self.centre + forward * distance
    }

    fn drive(&mut self, controls: &[[f32; CONTROL_COUNT]]) {
        for (bot, control) in self.bots.iter_mut().zip(controls) {
            if bot.fell_at.is_some() {
                continue;
            }
            let [turn, thrust, brace] = control.map(|v| if v.is_finite() { v } else { 0.0 });
            bot.braced = brace > 0.0;
            bot.heading = (bot.heading + turn.clamp(-1.0, 1.0) * TURN_RATE).rem_euclid(TAU);
            if bot.braced {
                bot.vel *= 1.0 - BRACE_DRAG;
            } else {
                let (forward, _) = axes(bot.heading);
                bot.vel += forward * thrust.clamp(0.0, 1.0) * THRUST;
                bot.vel *= 1.0 - DRAG;
            }
            bot.pos += bot.vel;
        }
    }

    fn collide(&mut self) {
        for i in 0..self.bots.len() {
            if self.bots[i].fell_at.is_some() {
                continue;
            }
            for j in i + 1..self.bots.len() {
                let (before, after) = self.bots.split_at_mut(j);
                let (a, b) = (&mut before[i], &mut after[0]);
                if b.fell_at.is_none() && bump(a, b) {
                    a.last_touch = Some((j, self.tick));
                    b.last_touch = Some((i, self.tick));
                }
            }
        }
    }

    fn shrink_and_fall(&mut self) {
        let Phase::Bout { played, length } = self.phase else {
            return;
        };
        self.radius = self.full_radius * (1.0 - played as f32 / length as f32);
        for bot in &mut self.bots {
            if bot.fell_at.is_none() && bot.pos.distance(self.centre) >= self.radius {
                bot.fell_at = Some(self.tick);
            }
        }
    }

    fn settle(&mut self) {
        let Phase::Bout { length, .. } = self.phase else {
            return;
        };
        for fallen in 0..self.bots.len() {
            if self.bots[fallen].fell_at != Some(self.tick) {
                continue;
            }
            if let Some((toucher, at)) = self.bots[fallen].last_touch
                && self.tick - at <= CREDIT_TICKS
                && self.bots[toucher].fell_at.is_none()
            {
                self.bots[toucher].knockouts += 1;
            }
        }
        let mut standing = 0;
        for bot in &mut self.bots {
            if bot.fell_at.is_none() {
                bot.stood += 1;
                standing += 1;
            }
        }
        if standing > 1 {
            return;
        }
        for bot in &mut self.bots {
            if bot.fell_at.is_none() {
                bot.survival += 1.0;
                bot.wins += 1;
            } else {
                bot.survival += bot.stood as f32 / length as f32;
            }
        }
        self.bouts += 1;
        self.phase = Phase::Break { played: 0 };
    }
}

fn axes(heading: f32) -> (Vec2, Vec2) {
    let (sin, cos) = ops::sin_cos(heading);
    (Vec2::new(sin, cos), Vec2::new(cos, -sin))
}

fn mass(bot: &Bot) -> f32 {
    if bot.braced { BRACE_MASS } else { 1.0 }
}

fn bump(a: &mut Bot, b: &mut Bot) -> bool {
    let d = a.pos.distance(b.pos);
    if d >= 2.0 * BOT_RADIUS {
        return false;
    }
    let n = if d > 0.0 {
        (b.pos - a.pos) / d
    } else {
        Vec2::X
    };
    let (ma, mb) = (mass(a), mass(b));
    let overlap = 2.0 * BOT_RADIUS - d;
    a.pos -= n * overlap * mb / (ma + mb);
    b.pos += n * overlap * ma / (ma + mb);
    let closing = (a.vel - b.vel).dot(n);
    if closing <= 0.0 {
        return false;
    }
    let parting = (BOUNCE * closing).max(KICK);
    let impulse = (closing + parting) / (1.0 / ma + 1.0 / mb);
    a.vel -= n * impulse / ma;
    b.vel += n * impulse / mb;
    closing > HIT_SPEED
}

impl World for Platform {
    const NAME: &'static str = "sumo";
    const SIDES: &'static [Side] = &[Side {
        name: "bots",
        actors: 40,
        senses: SENSE_COUNT,
        radius: BOT_RADIUS,
        tally: "Knockouts",
        tally_column: "KOs",
    }];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = [f32; SENSE_COUNT];
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], size: Vec2, seed: u64) -> Self {
        let full_radius = PLATFORM_RADIUS * size.y / WORLD_HEIGHT;
        let mut platform = Self {
            bots: Vec::new(),
            tick: 0,
            radius: full_radius,
            phase: Phase::Bout {
                played: 0,
                length: BOUT_TICKS,
            },
            bouts: 0,
            full_radius,
            centre: size / 2.0,
            size,
            bout_ticks: BOUT_TICKS,
            rng: StdRng::seed_from_u64(seed),
        };
        platform.reset(counts);
        platform
    }

    fn size(&self) -> Vec2 {
        self.size
    }

    fn reset(&mut self, counts: &[usize]) {
        let fresh = Bot {
            pos: self.centre,
            vel: Vec2::ZERO,
            heading: 0.0,
            braced: false,
            fell_at: None,
            last_touch: None,
            stood: 0,
            survival: 0.0,
            knockouts: 0,
            wins: 0,
        };
        self.bots = vec![fresh; counts[0]];
        (self.tick, self.bouts) = (0, 0);
        self.start_bout(self.bout_ticks);
    }

    fn senses(&self, actor: usize) -> [f32; SENSE_COUNT] {
        let bot = &self.bots[actor];
        if matches!(self.phase, Phase::Break { .. }) || bot.fell_at.is_some() {
            return [0.0; SENSE_COUNT];
        }
        let (forward, right) = axes(bot.heading);
        let (q, r) = (bot.pos - self.centre, self.radius);
        let ahead = q.dot(forward);
        let rim = -ahead + (ahead.powi(2) - q.length_squared() + r * r).max(0.0).sqrt();
        let rivals = self
            .bots
            .iter()
            .enumerate()
            .filter(|&(i, b)| i != actor && b.fell_at.is_none())
            .map(|(_, b)| b);
        let eyes = Eyes {
            pos: bot.pos,
            heading: bot.heading,
            radius: BOT_RADIUS,
            inner_deg: EYE_DEG.0,
            outer_deg: EYE_DEG.1,
        };
        let [left_eye, right_eye] = eyes.nearest(rivals.clone().map(|b| b.pos), BOT_RADIUS, SIGHT);
        let closing = rivals
            .map(|b| (b, b.pos.distance(bot.pos)))
            .filter(|&(_, d)| d - 2.0 * BOT_RADIUS < SIGHT)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .filter(|&(_, d)| d > 0.0)
            .map_or(0.0, |(b, d)| (bot.vel - b.vel).dot((b.pos - bot.pos) / d));
        let unit = |v: f32| v.clamp(-1.0, 1.0);
        [
            (1.0 - rim / SIGHT).clamp(0.0, 1.0),
            unit(-q.dot(right) / r),
            unit(-ahead / r),
            (q.length() / r).clamp(0.0, 1.0),
            left_eye,
            right_eye,
            unit(closing / (2.0 * TOP_SPEED)),
            unit(bot.vel.dot(forward) / TOP_SPEED),
            unit(bot.vel.dot(right) / TOP_SPEED),
            1.0,
        ]
    }

    fn advance(&mut self, controls: &[Self::Controls]) {
        assert_eq!(controls.len(), self.bots.len());
        self.tick += 1;
        match self.phase {
            Phase::Bout { played, length } => {
                self.phase = Phase::Bout {
                    played: played + 1,
                    length,
                };
                self.drive(controls);
                self.collide();
                self.shrink_and_fall();
                self.settle();
            }
            Phase::Break { played } => {
                self.phase = Phase::Break { played: played + 1 };
                let left = ROUND_TICKS.saturating_sub(self.tick);
                if played + 1 >= BREAK_TICKS && left >= MIN_BOUT_TICKS + BREAK_TICKS {
                    self.start_bout(self.bout_ticks.min(left - BREAK_TICKS));
                }
            }
        }
    }

    fn score(&self, actor: usize) -> i32 {
        let bot = &self.bots[actor];
        let bouts = match self.phase {
            Phase::Bout { .. } => self.bouts + 1,
            Phase::Break { .. } => self.bouts,
        };
        let points = SURVIVAL_POINTS * bot.survival
            + KNOCKOUT_POINTS * bot.knockouts as f32
            + LAST_STANDING_POINTS * bot.wins as f32;
        (points / bouts as f32).round() as i32
    }

    fn position(&self, actor: usize) -> Vec2 {
        self.bots[actor].pos
    }

    fn tally_of(&self, actor: usize) -> u32 {
        self.bots[actor].knockouts
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::game::Game;

    const STILL: [f32; CONTROL_COUNT] = [0.0; CONTROL_COUNT];
    const FULL_DRIVE: [f32; CONTROL_COUNT] = [1.0, 1.0, -1.0];
    const FULL_BRACE: [f32; CONTROL_COUNT] = [1.0, 1.0, 1.0];

    fn scene(spots: &[Vec2]) -> Platform {
        let mut p = Platform::new(&[spots.len()], WORLD_SIZE, 1);
        for (bot, &spot) in p.bots.iter_mut().zip(spots) {
            (bot.pos, bot.vel, bot.heading) = (p.centre + spot, Vec2::ZERO, 0.0);
        }
        p
    }

    fn ring(n: usize) -> Vec<Vec2> {
        (0..n)
            .map(|k| {
                let a = k as f32 * TAU / n as f32;
                Vec2::new(a.sin(), a.cos()) * PLATFORM_RADIUS * 0.6
            })
            .collect()
    }

    fn tick_with(p: &mut Platform, controls: [f32; CONTROL_COUNT]) {
        let all = vec![controls; p.bots.len()];
        p.advance(&all);
    }

    fn tick(p: &mut Platform) {
        tick_with(p, STILL);
    }

    fn busy(t: u32, bots: usize) -> Vec<[f32; CONTROL_COUNT]> {
        (0..bots)
            .map(|i| {
                let a = t as f32 * 0.01 + i as f32;
                [(a * 1.3).cos(), a.sin() * 0.6 + 0.6, (a * 0.7).sin() - 0.8]
            })
            .collect()
    }

    fn standing(p: &Platform) -> usize {
        p.bots.iter().filter(|b| b.fell_at.is_none()).count()
    }

    fn knockouts(p: &Platform) -> Vec<u32> {
        p.bots.iter().map(|b| b.knockouts).collect()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    fn started_on_the_platform(p: &Platform) -> bool {
        p.bots
            .iter()
            .all(|b| b.pos.distance(p.centre) <= START_SHARE * p.full_radius + 1e-3)
    }

    fn touch(p: &mut Platform, toucher: usize, touched: usize, closing: f32, on_tick: u32) {
        let home = p.bots[toucher].pos;
        p.tick = on_tick;
        p.bots[toucher].pos = p.bots[touched].pos - Vec2::X * (2.0 * BOT_RADIUS - 1.0);
        p.bots[toucher].vel = Vec2::X * closing;
        p.collide();
        p.bots[toucher].pos = home;
        for bot in &mut p.bots {
            bot.vel = Vec2::ZERO;
        }
    }

    fn push_off(p: &mut Platform, bot: usize) {
        let out = (p.bots[bot].pos - p.centre).normalize();
        p.bots[bot].pos = p.centre + out * (PLATFORM_RADIUS + 1.0);
    }

    fn fall(p: &mut Platform, fallers: &[usize], on_tick: u32) {
        p.tick = on_tick - 1;
        for &f in fallers {
            push_off(p, f);
        }
        tick(p);
        for &f in fallers {
            assert_eq!(p.bots[f].fell_at, Some(on_tick), "bot {f}");
        }
    }

    #[test]
    fn a_bot_falls_when_its_centre_reaches_the_rim() {
        let next_radius = PLATFORM_RADIUS * (1.0 - 1.0 / BOUT_TICKS as f32);
        let at_the_rim = |offset: f32| {
            let mut p = scene(&[
                Vec2::X * (next_radius + offset),
                Vec2::ZERO,
                -Vec2::X * 100.0,
            ]);
            tick(&mut p);
            assert_eq!(p.radius, next_radius);
            p
        };
        assert_eq!(at_the_rim(-0.01).bots[0].fell_at, None);

        let mut p = at_the_rim(0.01);
        assert_eq!(p.bots[0].fell_at, Some(p.tick));
        let fell_from = p.bots[0].pos;
        let mut ticks = 0;
        while p.bots[0].fell_at.is_some() {
            assert_eq!(p.bots[0].pos, fell_from);
            tick_with(&mut p, FULL_DRIVE);
            ticks += 1;
            assert!(ticks <= BOUT_TICKS + BREAK_TICKS);
        }
        assert_eq!(
            p.phase,
            Phase::Bout {
                played: 0,
                length: BOUT_TICKS
            }
        );
    }

    #[test]
    fn a_fallen_bot_is_out_until_the_next_bout() {
        let (spot, far) = (-Vec2::X * 100.0, Vec2::X * 150.0);
        let below = spot - Vec2::Y * 3.0 * BOT_RADIUS;
        for (fallen, driver) in [(0, 1), (1, 0)] {
            let driven_past = |fallen_spot: Vec2| {
                let mut spots = [Vec2::ZERO, Vec2::ZERO, far];
                (spots[fallen], spots[driver]) = (fallen_spot, below);
                let mut p = scene(&spots);
                p.bots[fallen].fell_at = Some(0);
                p.bots[driver].vel = Vec2::Y * TOP_SPEED;
                let mut controls = [STILL; 3];
                controls[driver] = [0.0, 1.0, -1.0];
                for _ in 0..30 {
                    p.advance(&controls);
                }
                (p.bots[driver].clone(), p.centre)
            };
            let (past, centre) = driven_past(spot);
            assert!(past.pos.y > centre.y + spot.y + 2.0 * BOT_RADIUS);
            assert_eq!(past.last_touch, None);
            assert_eq!(past, driven_past(-Vec2::Y * 150.0).0);
        }

        let mut p = scene(&[spot, below, far]);
        p.bots[0].vel = -Vec2::Y;
        let seen = p.senses(1);
        assert!(seen[4] > 0.0 && seen[5] > 0.0 && seen[6] > 0.0, "{seen:?}");
        p.bots[0].fell_at = Some(0);
        let unseen = p.senses(1);
        assert_eq!((unseen[4], unseen[5], unseen[6]), (0.0, 0.0, 0.0));

        let mut p = scene(&[Vec2::X * (PLATFORM_RADIUS - 1.0), Vec2::ZERO, far * -0.6]);
        p.bots[0].heading = FRAC_PI_2;
        p.bots[0].vel = Vec2::X * TOP_SPEED;
        tick_with(&mut p, FULL_DRIVE);
        assert_eq!(p.bots[0].fell_at, Some(p.tick));
        let fell = p.bots[0].clone();
        assert_ne!(fell.vel, Vec2::ZERO);
        for controls in [FULL_DRIVE, FULL_BRACE, FULL_DRIVE] {
            tick_with(&mut p, controls);
            let b = &p.bots[0];
            assert_eq!(
                (b.pos, b.vel, b.heading),
                (fell.pos, fell.vel, fell.heading)
            );
            assert_eq!(p.senses(0), [0.0; SENSE_COUNT]);
        }
    }

    #[test]
    fn a_knockout_goes_to_the_last_touch() {
        let fresh = || scene(&ring(5));
        let (victim, a, b, c) = (0, 1, 2, 3);

        let mut p = fresh();
        touch(&mut p, a, victim, TOP_SPEED, 10);
        touch(&mut p, b, victim, TOP_SPEED, 20);
        touch(&mut p, c, victim, HIT_SPEED, 30);
        fall(&mut p, &[victim], 40);
        assert_eq!(knockouts(&p), [0, 0, 1, 0, 0]);

        for (late, credited) in [(0, 1), (1, 0)] {
            let mut p = fresh();
            touch(&mut p, a, victim, TOP_SPEED, 10);
            fall(&mut p, &[victim], 10 + CREDIT_TICKS + late);
            assert_eq!(knockouts(&p), [0, credited, 0, 0, 0]);
        }

        let mut p = fresh();
        fall(&mut p, &[victim], 10);
        assert_eq!(knockouts(&p), [0; 5]);

        let mut p = fresh();
        touch(&mut p, a, victim, TOP_SPEED, 10);
        fall(&mut p, &[victim, a], 20);
        assert_eq!(knockouts(&p), [0; 5]);

        let mut p = fresh();
        touch(&mut p, a, victim, TOP_SPEED, 10);
        fall(&mut p, &[a], 15);
        fall(&mut p, &[victim], 20);
        assert_eq!(knockouts(&p), [1, 0, 0, 0, 0]);

        let mut p = fresh();
        touch(&mut p, a, victim, TOP_SPEED, 10);
        p.phase = Phase::Break {
            played: BREAK_TICKS - 1,
        };
        tick(&mut p);
        assert!(matches!(p.phase, Phase::Bout { played: 0, .. }));
        for (bot, spot) in p.bots.iter_mut().zip(ring(5)) {
            bot.pos = p.centre + spot;
        }
        fall(&mut p, &[victim], 20);
        assert_eq!(knockouts(&p), [0; 5]);

        let mut p = fresh();
        touch(&mut p, a, victim, HIT_SPEED, 10);
        assert_eq!(
            (p.bots[a].last_touch, p.bots[victim].last_touch),
            (None, None)
        );
        touch(&mut p, a, victim, TOP_SPEED, 11);
        assert_eq!(
            (p.bots[a].last_touch, p.bots[victim].last_touch),
            (Some((victim, 11)), Some((a, 11)))
        );

        let mut p = fresh();
        touch(&mut p, a, victim, TOP_SPEED, 10);
        touch(&mut p, a, b, TOP_SPEED, 11);
        fall(&mut p, &[victim, b], 20);
        assert_eq!(knockouts(&p), [0, 2, 0, 0, 0]);
    }

    #[test]
    fn the_last_one_standing_is_paid_in_full() {
        let length = BOUT_TICKS as f32;
        let mut p = scene(&ring(3));
        for _ in 0..4 {
            tick(&mut p);
        }
        fall(&mut p, &[0], 5);
        for _ in 0..3 {
            tick(&mut p);
        }
        fall(&mut p, &[1], 9);
        assert_eq!((p.phase, p.bouts), (Phase::Break { played: 0 }, 1));
        let paid: Vec<(f32, u32)> = p.bots.iter().map(|b| (b.survival, b.wins)).collect();
        assert_eq!(paid, [(4.0 / length, 0), (8.0 / length, 0), (1.0, 1)]);

        let mut p = scene(&ring(3));
        for _ in 0..2 {
            tick(&mut p);
        }
        fall(&mut p, &[0], 3);
        for _ in 0..2 {
            tick(&mut p);
        }
        fall(&mut p, &[1, 2], 6);
        assert_eq!((p.phase, p.bouts), (Phase::Break { played: 0 }, 1));
        let paid: Vec<(f32, u32)> = p.bots.iter().map(|b| (b.survival, b.wins)).collect();
        assert_eq!(
            paid,
            [(2.0 / length, 0), (5.0 / length, 0), (5.0 / length, 0)]
        );
    }

    #[test]
    fn a_break_follows_every_bout() {
        let mut p = scene(&ring(3));
        for _ in 0..5 {
            tick(&mut p);
        }
        let now = p.tick;
        touch(&mut p, 1, 2, TOP_SPEED, now);
        push_off(&mut p, 0);
        push_off(&mut p, 1);
        p.advance(&[STILL, STILL, [0.0, 0.0, 1.0]]);
        assert_eq!(p.phase, Phase::Break { played: 0 });
        let last = &p.bots[2];
        assert!(last.fell_at.is_none() && last.braced && last.last_touch.is_some());
        assert_eq!((last.stood, last.knockouts), (6, 1));

        let banked = |p: &Platform| {
            let bots: Vec<(f32, u32, u32)> = p
                .bots
                .iter()
                .map(|b| (b.survival, b.knockouts, b.wins))
                .collect();
            (bots, p.bouts)
        };
        let still = |p: &Platform| {
            let bots: Vec<(Vec2, f32, i32)> = (0..p.bots.len())
                .map(|i| (p.bots[i].pos, p.bots[i].heading, p.score(i)))
                .collect();
            (bots, p.radius)
        };
        let (at_the_end, frozen) = (banked(&p), still(&p));
        for k in 1..=BREAK_TICKS {
            assert!(matches!(p.phase, Phase::Break { .. }));
            for i in 0..p.bots.len() {
                assert_eq!(p.senses(i), [0.0; SENSE_COUNT], "break tick {k}, bot {i}");
            }
            tick_with(&mut p, if k % 2 == 0 { FULL_DRIVE } else { FULL_BRACE });
            if k < BREAK_TICKS {
                assert_eq!(still(&p), frozen, "break tick {k}");
            }
        }
        assert_eq!(
            p.phase,
            Phase::Bout {
                played: 0,
                length: BOUT_TICKS
            }
        );
        assert_eq!(p.radius, PLATFORM_RADIUS);
        assert!(started_on_the_platform(&p));
        for b in &p.bots {
            assert_eq!(
                (b.fell_at, b.vel, b.braced, b.last_touch, b.stood),
                (None, Vec2::ZERO, false, None, 0)
            );
        }
        assert_eq!(banked(&p), at_the_end);
    }

    #[test]
    fn the_rim_shrinks_to_nothing_by_the_last_tick() {
        let mut p = Platform::new(&[Platform::SIDES[0].actors], WORLD_SIZE, 2);
        let mut ended = None;
        for t in 1..=BOUT_TICKS {
            tick(&mut p);
            assert_eq!(
                p.radius,
                PLATFORM_RADIUS * (1.0 - t as f32 / BOUT_TICKS as f32)
            );
            if matches!(p.phase, Phase::Break { .. }) {
                ended = Some(t);
                break;
            }
            assert!(standing(&p) >= 2);
        }
        assert!(ended.is_some_and(|t| t < BOUT_TICKS), "{ended:?}");
        assert!(standing(&p) <= 1);

        let mut p = Platform::new(&[1], WORLD_SIZE, 3);
        p.bots[0].pos = p.centre;
        p.phase = Phase::Bout {
            played: BOUT_TICKS - 1,
            length: BOUT_TICKS,
        };
        tick(&mut p);
        assert_eq!(p.radius, 0.0);
        assert_eq!(p.bots[0].fell_at, Some(p.tick));
    }

    #[test]
    fn bouts_and_breaks_fill_the_round() {
        let n = Platform::SIDES[0].actors;
        for seed in 1..=5 {
            for moving in [false, true] {
                let mut p = Platform::new(&[n], WORLD_SIZE, seed);
                assert_eq!(
                    p.phase,
                    Phase::Bout {
                        played: 0,
                        length: BOUT_TICKS
                    }
                );
                let (mut bouts, mut break_ticks) = (1, 0);
                for t in 0..ROUND_TICKS {
                    let in_break = matches!(p.phase, Phase::Break { .. });
                    if t == ROUND_TICKS - 1 {
                        assert!(in_break, "seed {seed}");
                    }
                    p.advance(&if moving { busy(t, n) } else { vec![STILL; n] });
                    match (in_break, p.phase) {
                        (false, Phase::Break { .. }) => break_ticks = 0,
                        (true, Phase::Break { .. }) => break_ticks += 1,
                        (true, Phase::Bout { played, length }) => {
                            assert_eq!((played, break_ticks + 1), (0, BREAK_TICKS));
                            let left = ROUND_TICKS - p.tick;
                            assert!(left >= MIN_BOUT_TICKS + BREAK_TICKS, "seed {seed}");
                            assert_eq!(length, BOUT_TICKS.min(left - BREAK_TICKS), "seed {seed}");
                            bouts += 1;
                        }
                        (false, Phase::Bout { .. }) => {}
                    }
                }
                assert_eq!(p.tick, ROUND_TICKS);
                assert!(break_ticks >= BREAK_TICKS, "seed {seed}");
                assert_eq!(p.bouts, bouts, "seed {seed}");
                assert!(bouts >= 2, "seed {seed}: {bouts}");
            }
        }

        let planned = |left: u32| {
            let mut p = Platform::new(&[2], WORLD_SIZE, 1);
            p.phase = Phase::Break {
                played: BREAK_TICKS - 1,
            };
            p.tick = ROUND_TICKS - left - 1;
            tick(&mut p);
            p.phase
        };
        assert_eq!(
            planned(MIN_BOUT_TICKS + BREAK_TICKS),
            Phase::Bout {
                played: 0,
                length: MIN_BOUT_TICKS
            }
        );
        assert_eq!(
            planned(MIN_BOUT_TICKS + BREAK_TICKS - 1),
            Phase::Break {
                played: BREAK_TICKS
            }
        );
        assert_eq!(
            planned(2 * BOUT_TICKS),
            Phase::Bout {
                played: 0,
                length: BOUT_TICKS
            }
        );
    }

    #[test]
    fn the_default_bout_length_leaves_a_fresh_platform_alone() {
        let n = Platform::SIDES[0].actors;
        let mut p = Platform::new(&[n], WORLD_SIZE, 9);
        let before = p.bots.clone();
        p.set_bout_ticks(BOUT_TICKS);
        assert_eq!(p.bots, before);
        tick(&mut p);
        let mut fresh = Platform::new(&[n], WORLD_SIZE, 9);
        tick(&mut fresh);
        assert_eq!(p.bots, fresh.bots);
    }

    #[test]
    fn a_set_bout_length_paces_the_rim_all_round() {
        let n = Platform::SIDES[0].actors;
        for ticks in [*BOUT_TICKS_RANGE.start(), 1700, *BOUT_TICKS_RANGE.end()] {
            let mut p = Platform::new(&[n], WORLD_SIZE, 1);
            p.set_bout_ticks(ticks);
            let fresh = Phase::Bout {
                played: 0,
                length: ticks,
            };
            assert_eq!((p.phase, p.tick, p.bouts), (fresh, 0, 0));
            assert!(started_on_the_platform(&p));
            let mut bouts = 1;
            for t in 0..ROUND_TICKS {
                let was_break = matches!(p.phase, Phase::Break { .. });
                p.advance(&busy(t, n));
                if let Phase::Bout { played, length } = p.phase {
                    if was_break {
                        let left = ROUND_TICKS - p.tick;
                        assert_eq!(length, ticks.min(left - BREAK_TICKS), "{ticks}");
                        bouts += 1;
                    }
                    let radius = PLATFORM_RADIUS * (1.0 - played as f32 / length as f32);
                    assert_eq!(p.radius, radius, "{ticks}");
                }
            }
            assert!(
                matches!(p.phase, Phase::Break { played } if played >= BREAK_TICKS),
                "{ticks}"
            );
            assert_eq!(p.bouts, bouts, "{ticks}");
            p.reset(&[n]);
            assert_eq!(p.phase, fresh);
        }
    }

    #[test]
    fn the_score_is_the_mean_per_bout() {
        let mut p = Platform::new(&[2], WORLD_SIZE, 1);
        (p.bots[0].survival, p.bots[0].knockouts, p.bots[0].wins) = (1.5, 3, 1);
        p.bouts = 2;
        let points = SURVIVAL_POINTS * 1.5 + KNOCKOUT_POINTS * 3.0 + LAST_STANDING_POINTS;
        p.phase = Phase::Break { played: 0 };
        assert_eq!(p.score(0), (points / 2.0).round() as i32);
        p.phase = Phase::Bout {
            played: 0,
            length: BOUT_TICKS,
        };
        assert_eq!(p.score(0), (points / 3.0).round() as i32);
        assert_eq!(p.score(1), 0);

        let mut p = scene(&ring(3));
        touch(&mut p, 1, 0, TOP_SPEED, 0);
        assert_eq!(p.score(1), 0);
        fall(&mut p, &[0], 1);
        assert!(matches!(p.phase, Phase::Bout { .. }));
        assert_eq!(p.score(1), KNOCKOUT_POINTS.round() as i32);

        let n = Platform::SIDES[0].actors;
        let mut p = Platform::new(&[n], WORLD_SIZE, 4);
        let mut t = 0;
        while p.bouts == 0 && p.bots.iter().all(|b| b.knockouts == 0) {
            assert!((0..n).all(|i| p.score(i) == 0), "tick {t}");
            p.advance(&busy(t, n));
            t += 1;
        }
        assert!(t > 1);
    }

    #[test]
    fn a_brace_resists_a_ram() {
        let slide = |brace: f32| {
            let target = -Vec2::X * 40.0;
            let mut p = scene(&[target - Vec2::X * (2.0 * BOT_RADIUS + 1.0), target]);
            p.bots[0].vel = Vec2::X * TOP_SPEED;
            for _ in 0..300 {
                p.advance(&[STILL, [0.0, 0.0, brace]]);
            }
            assert_eq!(standing(&p), 2);
            p.bots[1].pos.distance(p.centre + target) / BOT_RADIUS
        };
        let (loose, braced) = (slide(0.0), slide(1.0));
        assert!((6.0..=10.0).contains(&loose), "{loose}");
        assert!((1.0..=3.0).contains(&braced), "{braced}");
    }

    #[test]
    fn a_gentle_touch_kicks_and_a_hard_one_bounces() {
        let between = (KICK + KICK / BOUNCE) / 2.0;
        let hard = 2.0 * KICK / BOUNCE;
        for (closing, parting) in [(0.2, KICK), (between, KICK), (hard, BOUNCE * hard)] {
            for braced in [[false, false], [false, true], [true, false]] {
                let mut p = scene(&[-Vec2::X * (BOT_RADIUS - 0.5), Vec2::X * (BOT_RADIUS - 0.5)]);
                let met = [Vec2::new(0.3 + closing, 0.4), Vec2::new(0.3, -0.2)];
                for ((bot, &vel), &on) in p.bots.iter_mut().zip(&met).zip(&braced) {
                    (bot.vel, bot.braced) = (vel, on);
                }
                p.collide();
                let left = [p.bots[0].vel, p.bots[1].vel];
                let case = format!("closing {closing}, braced {braced:?}");
                assert!(close((left[1] - left[0]).x, parting), "{case}: {left:?}");
                assert_eq!((left[0].y, left[1].y), (met[0].y, met[1].y), "{case}");
                let change = [left[0] - met[0], left[1] - met[1]];
                let mass = braced.map(|on| if on { BRACE_MASS } else { 1.0 });
                let momentum = |v: [Vec2; 2]| v[0] * mass[0] + v[1] * mass[1];
                assert!((momentum(left) - momentum(met)).length() < 1e-5, "{case}");
                let [a, b] = change.map(|c| c.length());
                match braced {
                    [false, false] => {
                        assert!(close(a, b) && close(a, (closing + parting) / 2.0), "{case}")
                    }
                    [false, true] => assert!(close(b, a / BRACE_MASS), "{case}"),
                    _ => assert!(close(a, b / BRACE_MASS), "{case}"),
                }
            }
        }
    }

    #[test]
    fn a_parting_pair_is_only_moved_apart() {
        for braced in [false, true] {
            let mut p = scene(&[-Vec2::X * 7.0, Vec2::X * 7.0]);
            let parting = [-Vec2::X, Vec2::new(0.5, 1.0)];
            (p.bots[0].vel, p.bots[1].vel, p.bots[1].braced) = (parting[0], parting[1], braced);
            p.collide();
            assert_eq!([p.bots[0].vel, p.bots[1].vel], parting);
            assert!(close(
                p.bots[0].pos.distance(p.bots[1].pos),
                2.0 * BOT_RADIUS
            ));
            assert_eq!((p.bots[0].last_touch, p.bots[1].last_touch), (None, None));
            let moved = [
                p.bots[0].pos.distance(p.centre - Vec2::X * 7.0),
                p.bots[1].pos.distance(p.centre + Vec2::X * 7.0),
            ];
            if braced {
                assert!(close(moved[0], BRACE_MASS * moved[1]), "{moved:?}");
            } else {
                assert!(close(moved[0], moved[1]), "{moved:?}");
            }
        }

        let mut p = scene(&[Vec2::ZERO, Vec2::ZERO]);
        p.collide();
        let (a, b) = (&p.bots[0], &p.bots[1]);
        assert!([a.pos, a.vel, b.pos, b.vel].iter().all(|v| !v.is_nan()));
        assert_eq!(a.pos.y, b.pos.y);
        assert!(close(b.pos.x - a.pos.x, 2.0 * BOT_RADIUS));
    }

    #[test]
    fn odd_controls_are_no_control() {
        let after = |control: [f32; CONTROL_COUNT]| {
            let mut p = scene(&[Vec2::ZERO, Vec2::X * 150.0]);
            (p.bots[0].heading, p.bots[0].vel) = (0.3, Vec2::new(0.5, 1.0));
            p.advance(&[control, STILL]);
            p.bots[0].clone()
        };
        for brace in [-1.0, 1.0] {
            let obeyed = [1.0, 1.0, brace];
            for place in 0..CONTROL_COUNT {
                for odd in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                    let (mut with_odd, mut with_zero) = (obeyed, obeyed);
                    (with_odd[place], with_zero[place]) = (odd, 0.0);
                    assert_eq!(after(with_odd), after(with_zero), "{with_odd:?}");
                }
            }
        }
        assert_eq!(after([1.0, 0.0, -1.0]).heading, 0.3 + TURN_RATE);
        assert_eq!(after([5.0, 0.5, -1.0]), after([1.0, 0.5, -1.0]));
        assert_eq!(after([0.0, 5.0, -1.0]), after([0.0, 1.0, -1.0]));
        assert_eq!(after([0.0, -1.0, -1.0]), after([0.0, 0.0, -1.0]));
        assert!(!after([0.0, 1.0, 0.0]).braced);
        assert!(after([0.0, 1.0, 0.1]).braced);
    }

    #[test]
    fn a_braced_bot_turns_but_cannot_thrust() {
        let mut p = scene(&[Vec2::ZERO, Vec2::X * 150.0]);
        p.bots[0].vel = Vec2::Y * 2.0;
        for _ in 0..5 {
            let (heading, vel) = (p.bots[0].heading, p.bots[0].vel);
            p.advance(&[FULL_BRACE, STILL]);
            let b = &p.bots[0];
            assert!(b.braced);
            assert!(close(b.heading, heading + TURN_RATE));
            assert!(
                (b.vel - vel * (1.0 - BRACE_DRAG)).length() < 1e-6,
                "{}",
                b.vel
            );
        }
    }

    #[test]
    fn bots_slide_when_they_turn() {
        let mut p = scene(&[Vec2::ZERO, Vec2::X * 150.0]);
        p.bots[0].vel = Vec2::Y * 2.0;
        for _ in 0..10 {
            p.advance(&[[1.0, 0.0, -1.0], STILL]);
            assert!(p.bots[0].vel.x == 0.0 && p.bots[0].vel.y > 0.0);
        }
        assert!(close(p.bots[0].heading, 10.0 * TURN_RATE));
    }

    #[test]
    fn senses_read_the_rim_the_centre_and_rivals() {
        let far = Vec2::new(-150.0, -150.0);
        let lone = |spot: Vec2, heading: f32| {
            let mut p = scene(&[spot, far]);
            p.bots[0].heading = heading;
            p.senses(0)
        };
        assert!(close(
            lone(Vec2::X * (PLATFORM_RADIUS - SIGHT), FRAC_PI_2)[0],
            0.0
        ));
        let s = lone(Vec2::X * (PLATFORM_RADIUS - SIGHT / 2.0), FRAC_PI_2);
        assert!(close(s[0], 0.5));
        let depth = 100.0 / PLATFORM_RADIUS;
        let s = lone(Vec2::X * 100.0, 0.0);
        assert!(
            close(s[1], -depth) && close(s[2], 0.0) && close(s[3], depth),
            "{s:?}"
        );
        let s = lone(-Vec2::Y * 100.0, 0.0);
        assert!(
            close(s[1], 0.0) && close(s[2], depth) && close(s[3], depth),
            "{s:?}"
        );
        let s = lone(Vec2::ZERO, 0.7);
        assert_eq!((s[1], s[2], s[3]), (0.0, 0.0, 0.0));

        let pair = |rival: Vec2, rival_vel: Vec2| {
            let mut p = scene(&[Vec2::ZERO, rival]);
            p.bots[1].vel = rival_vel;
            p.senses(0)
        };
        let left = Vec2::new((-30f32).to_radians().sin(), 30f32.to_radians().cos());
        let s = pair(left * 50.0, Vec2::ZERO);
        assert!(s[4] > 0.0 && s[5] == 0.0, "{s:?}");
        let v = 1.0;
        let s = pair(-Vec2::Y * 50.0, Vec2::Y * v);
        assert_eq!((s[4], s[5]), (0.0, 0.0));
        assert!(close(s[6], v / (2.0 * TOP_SPEED)), "{s:?}");
        let beyond = 2.0 * BOT_RADIUS + SIGHT + 1.0;
        assert_eq!(pair(-Vec2::Y * beyond, Vec2::Y * v)[6], 0.0);
        assert_eq!(pair(Vec2::ZERO, Vec2::Y * v)[6], 0.0);

        let mut p = scene(&[Vec2::ZERO, far]);
        (p.bots[0].heading, p.bots[0].vel) = (FRAC_PI_2, Vec2::new(2.0, -1.0));
        let s = p.senses(0);
        assert!(
            close(s[7], 2.0 / TOP_SPEED) && close(s[8], 1.0 / TOP_SPEED),
            "{s:?}"
        );
        assert_eq!(s[9], 1.0);
    }

    fn assert_senses_in_range(p: &Platform) {
        for i in 0..p.bots.len() {
            let s = p.senses(i);
            assert!(s.iter().all(|v| (-1.0..=1.0).contains(v)), "{i}: {s:?}");
        }
    }

    #[test]
    fn senses_stay_in_range() {
        let n = Platform::SIDES[0].actors;
        let mut p = Platform::new(&[n], WORLD_SIZE, 3);
        for t in 0..ROUND_TICKS {
            assert_senses_in_range(&p);
            p.advance(&busy(t, n));
        }

        let mut p = scene(&[-Vec2::X * 100.0, Vec2::X * 100.0]);
        p.bots[0].vel = Vec2::X * 3.0 * TOP_SPEED;
        let mut hit = false;
        for _ in 0..60 {
            assert_senses_in_range(&p);
            tick(&mut p);
            hit |= p.bots[1].last_touch.is_some();
        }
        assert!(hit);
    }

    #[test]
    fn the_same_seed_plays_the_same_round() {
        let n = Platform::SIDES[0].actors;
        let (mut a, mut b) = (
            Platform::new(&[n], WORLD_SIZE, 7),
            Platform::new(&[n], WORLD_SIZE, 7),
        );
        for t in 0..ROUND_TICKS {
            a.advance(&busy(t, n));
            b.advance(&busy(t, n));
        }
        assert_eq!(
            (&a.bots, a.phase, a.radius, a.bouts),
            (&b.bots, b.phase, b.radius, b.bouts)
        );
        assert!(a.bots.iter().any(|bot| bot.knockouts > 0));
        assert!(a.bouts >= 3, "{}", a.bouts);
    }

    #[test]
    fn other_counts_play_a_round() {
        let mut game = Game::<Platform>::new(5);
        game.adopt(vec![Population::new(2, SENSE_COUNT, CONTROL_COUNT)])
            .unwrap();
        assert_eq!(game.world.bots.len(), 2);
        for _ in 0..ROUND_TICKS {
            game.play_tick();
            assert!(finite(&game.world));
        }

        let mut p = Platform::new(&[500], WORLD_SIZE, 5);
        assert_eq!(p.bots.len(), 500);
        assert!(started_on_the_platform(&p));
        for _ in 0..ROUND_TICKS {
            tick(&mut p);
            assert!(finite(&p));
        }
    }

    fn finite(p: &Platform) -> bool {
        p.bots
            .iter()
            .all(|b| b.pos.is_finite() && b.vel.is_finite())
    }

    #[test]
    fn a_platform_of_any_radius() {
        let board = board_for(500.0);
        let mut p = Platform::new(&[40], board, 1);
        assert_eq!(
            (p.full_radius, p.centre, p.size()),
            (500.0, board / 2.0, board)
        );
        assert_eq!(p.radius, 500.0);
        assert!(started_on_the_platform(&p));
        assert!(
            p.bots
                .iter()
                .any(|b| b.pos.distance(p.centre) > PLATFORM_RADIUS)
        );
        assert_eq!(
            p.phase,
            Phase::Bout {
                played: 0,
                length: BOUT_TICKS
            }
        );
        for t in 1..=BOUT_TICKS {
            tick(&mut p);
            assert_eq!(p.radius, 500.0 * (1.0 - t as f32 / BOUT_TICKS as f32));
            if matches!(p.phase, Phase::Break { .. }) {
                break;
            }
        }

        let mut p = Platform::new(&[2], board, 1);
        p.bots[0].pos = p.centre + Vec2::new(300.0, 0.0);
        p.bots[1].pos = p.centre - Vec2::new(300.0, 0.0);
        for bot in &mut p.bots {
            bot.vel = Vec2::ZERO;
        }
        tick(&mut p);
        assert_eq!(p.bots[0].fell_at, None);

        let n = Platform::SIDES[0].actors;
        let mut p = Platform::new(&[n], board, 3);
        for t in 0..ROUND_TICKS {
            assert_senses_in_range(&p);
            p.advance(&busy(t, n));
        }
    }

    #[test]
    fn the_default_board_is_today_s() {
        assert_eq!(board_for(PLATFORM_RADIUS), WORLD_SIZE);
        let p = Platform::new(&[40], WORLD_SIZE, 1);
        assert_eq!(
            (p.full_radius, p.centre, p.size()),
            (PLATFORM_RADIUS, WORLD_SIZE / 2.0, WORLD_SIZE)
        );
    }

    #[test]
    fn the_extremes_play_a_round() {
        for (bots, radius) in [(*BOTS.end(), *RADII.start()), (*BOTS.start(), *RADII.end())] {
            let mut p = Platform::new(&[bots], board_for(radius), 6);
            assert_eq!((p.bots.len(), p.full_radius), (bots, radius));
            for t in 0..ROUND_TICKS {
                p.advance(&busy(t, bots));
                assert!(finite(&p), "{bots} bots, radius {radius}, tick {t}");
            }
            assert!(
                matches!(p.phase, Phase::Break { .. }),
                "{bots} bots, radius {radius}"
            );
        }
    }

    #[test]
    fn a_set_bout_length_keeps_the_radius() {
        let mut p = Platform::new(&[40], board_for(500.0), 1);
        p.set_bout_ticks(2000);
        assert_eq!(
            (p.phase, p.radius, p.full_radius),
            (
                Phase::Bout {
                    played: 0,
                    length: 2000
                },
                500.0,
                500.0
            )
        );
        assert!(started_on_the_platform(&p));
        assert!(
            p.bots
                .iter()
                .any(|b| b.pos.distance(p.centre) > PLATFORM_RADIUS)
        );
    }

    #[test]
    fn a_loaded_save_keeps_the_radius() {
        let mut game = Game::<Platform>::start(&[40], board_for(500.0), 3);
        game.adopt(vec![Population::new(60, SENSE_COUNT, CONTROL_COUNT)])
            .unwrap();
        assert_eq!((game.world.bots.len(), game.world.full_radius), (60, 500.0));
        assert_eq!(game.world.size(), board_for(500.0));
        for _ in 0..ROUND_TICKS {
            game.play_tick();
            assert!(finite(&game.world));
        }
        assert_eq!(game.world.full_radius, 500.0);
    }
}
