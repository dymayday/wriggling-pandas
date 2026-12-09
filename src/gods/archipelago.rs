use std::f32::consts::TAU;

use bevy::math::{Vec2, ops};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::world::{Eyes, Side, WORLD_HEIGHT, WORLD_WIDTH, World};

pub const ARENA_RADIUS: f32 = 240.0;
pub const PLAZA_RADIUS: f32 = 110.0;
pub const OUTER_RING_INNER: f32 = 142.0;
pub const BRIDGE_HALF_WIDTH: f32 = 16.0;
pub const TOTEM_RING_RADIUS: f32 = 195.0;
pub const TOTEM_RADIUS: f32 = 18.0;
pub const MORTAL_RADIUS: f32 = 6.0;
pub const DEITY_RADIUS: f32 = 26.0;
pub const FRUIT_RADIUS: f32 = 6.0;
pub const BLESS_RADIUS: f32 = 38.0;
pub const SMITE_RADIUS: f32 = 50.0;

pub const MORTAL_SPEED: f32 = 2.0;
pub const WATER_SPEED_SCALE: f32 = 0.55;
pub const BLESSED_SPEED_MULT: f32 = 1.25;
pub const DASH_SPEED_MULT: f32 = 2.25;
pub const MORTAL_TURN_RATE: f32 = 0.11;
pub const CURSOR_SPEED: f32 = 8.5;

pub const MAX_MANA: f32 = 100.0;
pub const START_MANA: f32 = 60.0;
pub const MANA_REGEN: f32 = 0.55;
pub const BLESS_COST: f32 = 28.0;
pub const SMITE_COST: f32 = 34.0;
pub const BLESS_COOLDOWN: u32 = 28;
pub const SMITE_COOLDOWN: u32 = 36;
pub const BLESS_BEAM_TICKS: u32 = 36;
pub const SMITE_TELEGRAPH_TICKS: u32 = 18;
pub const SMITE_FLASH_TICKS: u32 = 14;
pub const BLESSED_TICKS: u32 = 90;
pub const DASH_TICKS: u32 = 14;
pub const DASH_COOLDOWN: u32 = 75;
pub const STUN_TICKS: u32 = 35;

pub const WILD_FRUIT_COUNT: usize = 16;
pub const WILD_RESPAWN_TICKS: u32 = 100;
pub const MAX_BLESSED_PER_DEITY: usize = 5;
pub const BLESSED_FRUIT_TTL: u32 = 420;

pub const WILD_PICKUP_POINTS: i32 = 12;
pub const BLESSED_PICKUP_POINTS: i32 = 20;
pub const LURE_POINTS: i32 = 8;
pub const WILD_DELIVERY_POINTS: i32 = 50;
pub const WILD_SACRIFICE_POINTS: i32 = 10;
pub const LOYAL_DELIVERY_POINTS: i32 = 55;
pub const BLESSED_SACRIFICE_POINTS: i32 = 100;
pub const SCAM_DELIVERY_POINTS: i32 = 75;
pub const RIVAL_SCAM_SACRIFICE_POINTS: i32 = 15;
pub const SCAMMED_PENALTY: i32 = 25;
pub const SMITE_MORTAL_PENALTY: i32 = 40;
pub const HERETIC_SMITE_POINTS: i32 = 45;
pub const WRONGFUL_SMITE_PENALTY: i32 = 10;

pub const MORTAL_SENSES: usize = 12;
pub const DEITY_SENSES: usize = 10;
pub const CONTROL_COUNT: usize = 3;

const CENTRE: Vec2 = Vec2::new(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0);
const CURSOR_CLAMP_RADIUS: f32 = ARENA_RADIUS - 12.0;
const BLESS_PROJECT_RADIUS: f32 = PLAZA_RADIUS - FRUIT_RADIUS - MORTAL_RADIUS;
const WILD_SPAWN_RADIUS: f32 = PLAZA_RADIUS - FRUIT_RADIUS;
const WILD_SPAWN_TRIES: usize = 64;
const ACTION_THRESHOLD: f32 = 0.35;
const BLESS_BUFF_LIMIT: usize = 3;
const STUN_FRICTION: f32 = 0.85;
const SMITE_KNOCKBACK: f32 = 5.0;
const MAX_KNOCKBACK: f32 = 6.0;
const EYE_INNER_DEG: f32 = 10.0;
const EYE_OUTER_DEG: f32 = 135.0;
const FRUIT_EYE_RANGE: f32 = 240.0;
const BLESS_EYE_RANGE: f32 = 260.0;
const SMITE_EYE_RANGE: f32 = 160.0;
const WILD_EYE_WEIGHT: f32 = 0.75;
const DEITY_OFFSET_SCALE: f32 = 180.0;
const DEITY_PROXIMITY_FAR: f32 = 140.0;
const SMITE_AIM_NEAR: f32 = 10.0;
const SMITE_AIM_FAR: f32 = 60.0;
const BRIDGE_ARCH_HEIGHT: f32 = 2.5;
const CANAL_SURFACE_Y: f32 = -1.5;

const _: () = assert!(MORTAL_SENSES >= DEITY_SENSES);
const _: () = assert!(BLESS_PROJECT_RADIUS > 0.0);
const _: () = assert!(SMITE_TELEGRAPH_TICKS >= 1 && SMITE_FLASH_TICKS >= 1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Plaza,
    Bridge,
    Canal,
    OuterRing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FruitOrigin {
    Wild,
    Blessed(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fruit {
    pub pos: Vec2,
    pub origin: FruitOrigin,
    pub spawned_at: u32,
    pub expires_in: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mortal {
    pub pos: Vec2,
    pub vel: Vec2,
    pub heading: f32,
    pub speed: f32,
    pub carrying: Option<FruitOrigin>,
    pub blessed_ticks: u32,
    pub dash_ticks: u32,
    pub stun_ticks: u32,
    pub score: i32,
    pub deliveries: u32,
    pub scam_deliveries: u32,
    pub dodges: u32,
    pub(crate) dash_cooldown: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Deity {
    pub cursor: Vec2,
    pub mana: f32,
    pub bless_cd: u32,
    pub smite_cd: u32,
    pub score: i32,
    pub sacrifices: u32,
    pub blessed_sacrifices: u32,
    pub smites_landed: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Totem {
    pub pos: Vec2,
    pub angle: f32,
    pub deity: usize,
    pub last_sacrifice_at: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlessingBeam {
    pub pos: Vec2,
    pub deity: usize,
    pub remaining: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmiteStrike {
    pub pos: Vec2,
    pub deity: usize,
    pub telegraph_left: u32,
    pub flash_left: u32,
    pub(crate) initial_targets: Vec<usize>,
}

pub struct Senses {
    values: [f32; MORTAL_SENSES],
    len: usize,
}

impl AsRef<[f32]> for Senses {
    fn as_ref(&self) -> &[f32] {
        &self.values[..self.len]
    }
}

pub struct Archipelago {
    pub tick: u32,
    pub mortals: Vec<Mortal>,
    pub deities: Vec<Deity>,
    pub totems: Vec<Totem>,
    pub fruits: Vec<Fruit>,
    pub blessings: Vec<BlessingBeam>,
    pub smites: Vec<SmiteStrike>,
    wild_respawns: Vec<u32>,
    rng: StdRng,
}

pub fn totem_axes(deity: usize, deity_count: usize) -> (f32, Vec2, Vec2) {
    let theta = TAU * deity as f32 / deity_count.max(1) as f32;
    let (sin, cos) = ops::sin_cos(theta);
    (theta, Vec2::new(cos, sin), Vec2::new(-sin, cos))
}

pub fn bridge_half_width(deity_count: usize) -> f32 {
    BRIDGE_HALF_WIDTH.min(TAU * PLAZA_RADIUS / (deity_count.max(1) as f32 * 3.0))
}

pub fn terrain_at(pos: Vec2, deity_count: usize) -> Terrain {
    let rel = pos - CENTRE;
    let r = rel.length();
    if r <= PLAZA_RADIUS {
        return Terrain::Plaza;
    }
    if r >= OUTER_RING_INNER {
        return Terrain::OuterRing;
    }
    let hw = bridge_half_width(deity_count);
    for d in 0..deity_count {
        let (_, radial, tangent) = totem_axes(d, deity_count);
        if rel.dot(radial) > 0.0 && rel.dot(tangent).abs() <= hw {
            return Terrain::Bridge;
        }
    }
    Terrain::Canal
}

pub fn bridge_arch_y(r: f32) -> f32 {
    let t = ((r - PLAZA_RADIUS) / (OUTER_RING_INNER - PLAZA_RADIUS)).clamp(0.0, 1.0);
    BRIDGE_ARCH_HEIGHT * (1.0 - (2.0 * t - 1.0).powi(2))
}

pub fn surface_y(pos: Vec2, deity_count: usize) -> f32 {
    match terrain_at(pos, deity_count) {
        Terrain::Plaza | Terrain::OuterRing => 0.0,
        Terrain::Bridge => bridge_arch_y((pos - CENTRE).length()),
        Terrain::Canal => CANAL_SURFACE_Y,
    }
}

fn clamp_in_circle(pos: Vec2, max_radius: f32) -> Vec2 {
    let rel = pos - CENTRE;
    let dist = rel.length();
    if dist > max_radius && dist > 0.0 {
        CENTRE + rel * (max_radius / dist)
    } else {
        pos
    }
}

fn sanitize_controls(controls: &[f32; CONTROL_COUNT]) -> [f32; CONTROL_COUNT] {
    controls.map(|v| {
        if v.is_finite() {
            v.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    })
}

fn mortal_axes(heading: f32) -> (Vec2, Vec2) {
    let (sin, cos) = ops::sin_cos(heading);
    (Vec2::new(sin, cos), Vec2::new(cos, -sin))
}

fn bearing_sin_cos(from: Vec2, heading: f32, target: Vec2) -> (f32, f32) {
    let d = target - from;
    if d.length() < 1e-3 {
        return (0.0, 0.0);
    }
    let (forward, right) = mortal_axes(heading);
    ops::sin_cos(ops::atan2(d.dot(right), d.dot(forward)))
}

fn proximity_score(dist: f32, near: f32, far: f32) -> f32 {
    if dist <= near {
        1.0
    } else if dist >= far {
        0.0
    } else {
        1.0 - (dist - near) / (far - near)
    }
}

fn random_in_disc(rng: &mut StdRng, max_radius: f32) -> Vec2 {
    let angle = rng.random_range(0.0..TAU);
    let r = max_radius * rng.random_range(0.0_f32..1.0).sqrt();
    let (sin, cos) = ops::sin_cos(angle);
    CENTRE + Vec2::new(cos, sin) * r
}

impl Archipelago {
    pub fn new(mortal_count: usize, deity_count: usize, seed: u64) -> Self {
        let mut world = Self {
            tick: 0,
            mortals: Vec::new(),
            deities: Vec::new(),
            totems: Vec::new(),
            fruits: Vec::new(),
            blessings: Vec::new(),
            smites: Vec::new(),
            wild_respawns: Vec::new(),
            rng: StdRng::seed_from_u64(seed),
        };
        world.reset_counts(mortal_count, deity_count);
        world
    }

    pub fn reset_counts(&mut self, mortal_count: usize, deity_count: usize) {
        self.tick = 0;
        self.fruits.clear();
        self.blessings.clear();
        self.smites.clear();
        self.wild_respawns.clear();

        self.totems = (0..deity_count)
            .map(|d| {
                let (angle, radial, _) = totem_axes(d, deity_count);
                Totem {
                    pos: CENTRE + radial * TOTEM_RING_RADIUS,
                    angle,
                    deity: d,
                    last_sacrifice_at: None,
                }
            })
            .collect();

        self.deities = (0..deity_count)
            .map(|_| Deity {
                cursor: CENTRE,
                mana: START_MANA,
                bless_cd: 0,
                smite_cd: 0,
                score: 0,
                sacrifices: 0,
                blessed_sacrifices: 0,
                smites_landed: 0,
            })
            .collect();

        self.mortals = (0..mortal_count)
            .map(|_| Mortal {
                pos: random_in_disc(&mut self.rng, PLAZA_RADIUS - MORTAL_RADIUS),
                vel: Vec2::ZERO,
                heading: self.rng.random_range(0.0..TAU),
                speed: 0.0,
                carrying: None,
                blessed_ticks: 0,
                dash_ticks: 0,
                stun_ticks: 0,
                score: 0,
                deliveries: 0,
                scam_deliveries: 0,
                dodges: 0,
                dash_cooldown: 0,
            })
            .collect();

        for _ in 0..WILD_FRUIT_COUNT {
            self.spawn_wild_fruit();
        }
    }

    fn spawn_wild_fruit(&mut self) {
        let min_gap = 2.0 * FRUIT_RADIUS;
        let mut best_pos = CENTRE;
        let mut best_clearance = -1.0_f32;
        for _ in 0..WILD_SPAWN_TRIES {
            let candidate = random_in_disc(&mut self.rng, WILD_SPAWN_RADIUS);
            let clearance = self
                .fruits
                .iter()
                .map(|f| f.pos.distance(candidate))
                .fold(f32::INFINITY, f32::min);
            if clearance >= min_gap {
                best_pos = candidate;
                break;
            }
            if clearance > best_clearance {
                best_clearance = clearance;
                best_pos = candidate;
            }
        }
        self.fruits.push(Fruit {
            pos: best_pos,
            origin: FruitOrigin::Wild,
            spawned_at: self.tick,
            expires_in: None,
        });
    }

    pub fn is_closer_to_rival_totem(&self, pos: Vec2, deity: usize) -> bool {
        let own_d2 = pos.distance_squared(self.totems[deity].pos);
        self.totems
            .iter()
            .enumerate()
            .any(|(t, totem)| t != deity && pos.distance_squared(totem.pos) < own_d2)
    }

    pub fn is_scammer_of(
        &self,
        pos: Vec2,
        carrying: Option<FruitOrigin>,
        stun_ticks: u32,
        deity: usize,
    ) -> bool {
        stun_ticks == 0
            && carrying == Some(FruitOrigin::Blessed(deity))
            && terrain_at(pos, self.deities.len()) != Terrain::Plaza
            && self.is_closer_to_rival_totem(pos, deity)
    }

    fn nearest_totem(&self, pos: Vec2, exclude: Option<usize>) -> Option<usize> {
        self.totems
            .iter()
            .enumerate()
            .filter(|&(t, _)| exclude != Some(t))
            .min_by(|(ia, a), (ib, b)| {
                pos.distance_squared(a.pos)
                    .total_cmp(&pos.distance_squared(b.pos))
                    .then_with(|| ia.cmp(ib))
            })
            .map(|(t, _)| t)
    }

    pub fn mortal_senses(&self, mortal_idx: usize) -> [f32; MORTAL_SENSES] {
        let m = &self.mortals[mortal_idx];
        let eyes = Eyes {
            pos: m.pos,
            heading: m.heading,
            radius: MORTAL_RADIUS,
            inner_deg: EYE_INNER_DEG,
            outer_deg: EYE_OUTER_DEG,
        };

        let (fruit_eyes, bless_eyes) = if m.carrying.is_some() {
            ([0.0; 2], [0.0; 2])
        } else {
            let wild = eyes.nearest(
                self.fruits
                    .iter()
                    .filter(|f| f.origin == FruitOrigin::Wild)
                    .map(|f| f.pos),
                FRUIT_RADIUS,
                FRUIT_EYE_RANGE,
            );
            let blessed = eyes.nearest(
                self.fruits
                    .iter()
                    .filter(|f| matches!(f.origin, FruitOrigin::Blessed(_)))
                    .map(|f| f.pos),
                FRUIT_RADIUS,
                FRUIT_EYE_RANGE,
            );
            let merged = [
                (wild[0] * WILD_EYE_WEIGHT).max(blessed[0]),
                (wild[1] * WILD_EYE_WEIGHT).max(blessed[1]),
            ];
            let beams = eyes.nearest(
                self.blessings.iter().map(|b| b.pos),
                BLESS_RADIUS * 0.5,
                BLESS_EYE_RANGE,
            );
            (merged, beams)
        };

        let (loyal_sin, loyal_cos, rival_sin, rival_cos) = match m.carrying {
            None => (0.0, 0.0, 0.0, 0.0),
            Some(FruitOrigin::Wild) => match self.nearest_totem(m.pos, None) {
                Some(t) => {
                    let (s, c) = bearing_sin_cos(m.pos, m.heading, self.totems[t].pos);
                    (s, c, 0.0, 0.0)
                }
                None => (0.0, 0.0, 0.0, 0.0),
            },
            Some(FruitOrigin::Blessed(owner)) => {
                let (ls, lc) = bearing_sin_cos(m.pos, m.heading, self.totems[owner].pos);
                let (rs, rc) = match self.nearest_totem(m.pos, Some(owner)) {
                    Some(rival) => bearing_sin_cos(m.pos, m.heading, self.totems[rival].pos),
                    None => (0.0, 0.0),
                };
                (ls, lc, rs, rc)
            }
        };

        let mut smite_eyes = [0.0_f32; 2];
        let mut inside_smite = 0.0_f32;
        for s in &self.smites {
            if s.telegraph_left == 0 {
                continue;
            }
            let progress = 1.0 - s.telegraph_left as f32 / SMITE_TELEGRAPH_TICKS as f32;
            let weight = 0.5 + 0.5 * progress;
            let seen = eyes.nearest([s.pos], SMITE_RADIUS * 0.5, SMITE_EYE_RANGE);
            smite_eyes[0] = smite_eyes[0].max(seen[0] * weight);
            smite_eyes[1] = smite_eyes[1].max(seen[1] * weight);
            if m.pos.distance(s.pos) <= SMITE_RADIUS {
                inside_smite = inside_smite.max(0.4 + 0.6 * progress);
            }
        }

        [
            fruit_eyes[0].clamp(-1.0, 1.0),
            fruit_eyes[1].clamp(-1.0, 1.0),
            bless_eyes[0].clamp(-1.0, 1.0),
            bless_eyes[1].clamp(-1.0, 1.0),
            loyal_sin.clamp(-1.0, 1.0),
            loyal_cos.clamp(-1.0, 1.0),
            rival_sin.clamp(-1.0, 1.0),
            rival_cos.clamp(-1.0, 1.0),
            smite_eyes[0].clamp(-1.0, 1.0),
            smite_eyes[1].clamp(-1.0, 1.0),
            inside_smite.clamp(-1.0, 1.0),
            1.0,
        ]
    }

    pub fn deity_senses(&self, deity_idx: usize) -> [f32; DEITY_SENSES] {
        let deity = &self.deities[deity_idx];
        let (_, radial, tangent) = totem_axes(deity_idx, self.deities.len());
        let to_totem = deity.cursor - self.totems[deity_idx].pos;
        let own_r = (to_totem.dot(radial) / ARENA_RADIUS).clamp(-1.0, 1.0);
        let own_t = (to_totem.dot(tangent) / ARENA_RADIUS).clamp(-1.0, 1.0);

        let nearest_empty = self
            .mortals
            .iter()
            .enumerate()
            .filter(|(_, m)| m.stun_ticks == 0 && m.carrying.is_none())
            .min_by(|(ia, a), (ib, b)| {
                deity
                    .cursor
                    .distance_squared(a.pos)
                    .total_cmp(&deity.cursor.distance_squared(b.pos))
                    .then_with(|| ia.cmp(ib))
            })
            .map(|(_, m)| m.pos);

        let (empty_r, empty_t, empty_close) = match nearest_empty {
            Some(pos) => {
                let d = pos - deity.cursor;
                (
                    (d.dot(radial) / DEITY_OFFSET_SCALE).clamp(-1.0, 1.0),
                    (d.dot(tangent) / DEITY_OFFSET_SCALE).clamp(-1.0, 1.0),
                    proximity_score(d.length(), BLESS_RADIUS, DEITY_PROXIMITY_FAR),
                )
            }
            None => (0.0, 0.0, 0.0),
        };

        let nearest_scammer = self
            .mortals
            .iter()
            .enumerate()
            .filter(|(_, m)| self.is_scammer_of(m.pos, m.carrying, m.stun_ticks, deity_idx))
            .min_by(|(ia, a), (ib, b)| {
                deity
                    .cursor
                    .distance_squared(a.pos)
                    .total_cmp(&deity.cursor.distance_squared(b.pos))
                    .then_with(|| ia.cmp(ib))
            })
            .map(|(_, m)| m.pos);

        let (scam_r, scam_t, scam_close) = match nearest_scammer {
            Some(pos) => {
                let d = pos - deity.cursor;
                (
                    (d.dot(radial) / DEITY_OFFSET_SCALE).clamp(-1.0, 1.0),
                    (d.dot(tangent) / DEITY_OFFSET_SCALE).clamp(-1.0, 1.0),
                    proximity_score(d.length(), SMITE_AIM_NEAR, SMITE_AIM_FAR),
                )
            }
            None => (0.0, 0.0, 0.0),
        };

        [
            own_r,
            own_t,
            empty_r,
            empty_t,
            empty_close,
            scam_r,
            scam_t,
            scam_close,
            (deity.mana / MAX_MANA).clamp(0.0, 1.0),
            1.0,
        ]
    }

    pub fn advance_tick(&mut self, controls: &[[f32; CONTROL_COUNT]]) {
        let m_count = self.mortals.len();
        let d_count = self.deities.len();
        assert_eq!(controls.len(), m_count + d_count);

        let pre_stunned: Vec<bool> = self.mortals.iter().map(|m| m.stun_ticks > 0).collect();

        for (i, m) in self.mortals.iter_mut().enumerate() {
            let [turn, thrust, dash] = sanitize_controls(&controls[i]);
            m.blessed_ticks = m.blessed_ticks.saturating_sub(1);
            m.dash_ticks = m.dash_ticks.saturating_sub(1);
            m.dash_cooldown = m.dash_cooldown.saturating_sub(1);

            let prev = m.pos;
            if m.stun_ticks > 0 {
                m.pos += m.vel;
                m.vel *= STUN_FRICTION;
            } else {
                m.heading = (m.heading + turn * MORTAL_TURN_RATE).rem_euclid(TAU);
                if dash > ACTION_THRESHOLD && m.dash_cooldown == 0 {
                    m.dash_ticks = DASH_TICKS;
                    m.dash_cooldown = DASH_COOLDOWN;
                }
                let terrain_scale = if terrain_at(m.pos, d_count) == Terrain::Canal {
                    WATER_SPEED_SCALE
                } else {
                    1.0
                };
                let bless_scale = if m.blessed_ticks > 0 {
                    BLESSED_SPEED_MULT
                } else {
                    1.0
                };
                let dash_scale = if m.dash_ticks > 0 {
                    DASH_SPEED_MULT
                } else {
                    1.0
                };
                let (forward, _) = mortal_axes(m.heading);
                m.vel = forward
                    * (thrust.max(0.0) * MORTAL_SPEED * terrain_scale * bless_scale * dash_scale);
                m.pos += m.vel;
            }
            m.pos = clamp_in_circle(m.pos, ARENA_RADIUS - MORTAL_RADIUS);
            m.speed = m.pos.distance(prev);
        }

        let pre_blessings = self.blessings.len();
        let pre_smites = self.smites.len();

        for d in 0..d_count {
            let [move_r, move_t, miracle] = sanitize_controls(&controls[m_count + d]);
            let (_, radial, tangent) = totem_axes(d, d_count);
            let deity = &mut self.deities[d];
            deity.mana = (deity.mana + MANA_REGEN).min(MAX_MANA);
            deity.bless_cd = deity.bless_cd.saturating_sub(1);
            deity.smite_cd = deity.smite_cd.saturating_sub(1);

            let step = Vec2::new(move_r, move_t).clamp_length_max(1.0) * CURSOR_SPEED;
            deity.cursor = clamp_in_circle(
                deity.cursor + radial * step.x + tangent * step.y,
                CURSOR_CLAMP_RADIUS,
            );
            let cursor = deity.cursor;

            if miracle > ACTION_THRESHOLD && deity.mana >= BLESS_COST && deity.bless_cd == 0 {
                deity.mana -= BLESS_COST;
                deity.bless_cd = BLESS_COOLDOWN;
                let bless_pos = clamp_in_circle(cursor, BLESS_PROJECT_RADIUS);
                self.blessings.push(BlessingBeam {
                    pos: bless_pos,
                    deity: d,
                    remaining: BLESS_BEAM_TICKS,
                });
                let owned: Vec<usize> = self
                    .fruits
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.origin == FruitOrigin::Blessed(d))
                    .map(|(idx, _)| idx)
                    .collect();
                if owned.len() >= MAX_BLESSED_PER_DEITY
                    && let Some(&oldest) = owned
                        .iter()
                        .min_by_key(|&&idx| (self.fruits[idx].spawned_at, idx))
                {
                    self.fruits.remove(oldest);
                }
                self.fruits.push(Fruit {
                    pos: bless_pos,
                    origin: FruitOrigin::Blessed(d),
                    spawned_at: self.tick,
                    expires_in: Some(BLESSED_FRUIT_TTL),
                });
                let mut candidates: Vec<(usize, f32)> = self
                    .mortals
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        m.stun_ticks == 0
                            && m.carrying.is_none()
                            && m.pos.distance(bless_pos) <= BLESS_RADIUS
                    })
                    .map(|(idx, m)| (idx, m.pos.distance_squared(bless_pos)))
                    .collect();
                candidates.sort_by(|(ia, da), (ib, db)| da.total_cmp(db).then_with(|| ia.cmp(ib)));
                for (idx, _) in candidates.into_iter().take(BLESS_BUFF_LIMIT) {
                    self.mortals[idx].blessed_ticks = BLESSED_TICKS;
                }
            } else if miracle < -ACTION_THRESHOLD && deity.mana >= SMITE_COST && deity.smite_cd == 0
            {
                deity.mana -= SMITE_COST;
                deity.smite_cd = SMITE_COOLDOWN;
                let initial_targets = self
                    .mortals
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.stun_ticks == 0 && m.pos.distance(cursor) <= SMITE_RADIUS)
                    .map(|(idx, _)| idx)
                    .collect();
                self.smites.push(SmiteStrike {
                    pos: cursor,
                    deity: d,
                    telegraph_left: SMITE_TELEGRAPH_TICKS,
                    flash_left: SMITE_FLASH_TICKS,
                    initial_targets,
                });
            }
        }

        for beam in &mut self.blessings[..pre_blessings] {
            beam.remaining = beam.remaining.saturating_sub(1);
        }
        self.blessings.retain(|b| b.remaining > 0);

        let mut detonating = Vec::new();
        for (idx, strike) in self.smites[..pre_smites].iter_mut().enumerate() {
            if strike.telegraph_left > 0 {
                strike.telegraph_left -= 1;
                if strike.telegraph_left == 0 {
                    detonating.push(idx);
                }
            } else {
                strike.flash_left = strike.flash_left.saturating_sub(1);
            }
        }

        if !detonating.is_empty() {
            let snap: Vec<(Vec2, Option<FruitOrigin>, u32)> = self
                .mortals
                .iter()
                .map(|m| (m.pos, m.carrying, m.stun_ticks))
                .collect();
            let mut hit = vec![false; m_count];
            let mut knockback = vec![Vec2::ZERO; m_count];

            for &s_idx in &detonating {
                let s_pos = self.smites[s_idx].pos;
                let s_deity = self.smites[s_idx].deity;
                for i in 0..m_count {
                    let (m_pos, m_carry, m_stun) = snap[i];
                    if m_stun == 0 && m_pos.distance(s_pos) <= SMITE_RADIUS {
                        if self.is_scammer_of(m_pos, m_carry, m_stun, s_deity) {
                            self.deities[s_deity].score += HERETIC_SMITE_POINTS;
                            self.deities[s_deity].smites_landed += 1;
                        } else {
                            self.deities[s_deity].score -= WRONGFUL_SMITE_PENALTY;
                        }
                        let dir = (m_pos - s_pos).try_normalize().unwrap_or(Vec2::X);
                        knockback[i] += dir * SMITE_KNOCKBACK;
                        hit[i] = true;
                    }
                }
                for &i in &self.smites[s_idx].initial_targets {
                    if i < m_count && snap[i].2 == 0 && snap[i].0.distance(s_pos) > SMITE_RADIUS {
                        self.mortals[i].dodges += 1;
                    }
                }
            }

            for i in 0..m_count {
                if hit[i] {
                    let m = &mut self.mortals[i];
                    m.score -= SMITE_MORTAL_PENALTY;
                    m.carrying = None;
                    m.dash_ticks = 0;
                    m.stun_ticks = STUN_TICKS;
                    m.vel = knockback[i].clamp_length_max(MAX_KNOCKBACK);
                }
            }
        }
        self.smites
            .retain(|s| s.telegraph_left > 0 || s.flash_left > 0);

        let pickup_reach = FRUIT_RADIUS + MORTAL_RADIUS;
        let mut remaining_fruits = Vec::with_capacity(self.fruits.len());
        let fruits = std::mem::take(&mut self.fruits);
        for fruit in fruits {
            let blessed_fruit = matches!(fruit.origin, FruitOrigin::Blessed(_));
            let picker = self
                .mortals
                .iter()
                .enumerate()
                .filter(|(_, m)| {
                    m.stun_ticks == 0
                        && m.dash_ticks == 0
                        && m.carrying.is_none()
                        && m.pos.distance(fruit.pos) <= pickup_reach
                        && (!blessed_fruit || terrain_at(m.pos, d_count) == Terrain::Plaza)
                })
                .min_by(|(ia, a), (ib, b)| {
                    a.pos
                        .distance_squared(fruit.pos)
                        .total_cmp(&b.pos.distance_squared(fruit.pos))
                        .then_with(|| ia.cmp(ib))
                })
                .map(|(idx, _)| idx);

            if let Some(m_idx) = picker {
                let m = &mut self.mortals[m_idx];
                m.carrying = Some(fruit.origin);
                match fruit.origin {
                    FruitOrigin::Wild => {
                        m.score += WILD_PICKUP_POINTS;
                        self.wild_respawns.push(WILD_RESPAWN_TICKS);
                    }
                    FruitOrigin::Blessed(owner) => {
                        m.score += BLESSED_PICKUP_POINTS;
                        m.blessed_ticks = BLESSED_TICKS;
                        self.deities[owner].score += LURE_POINTS;
                    }
                }
            } else {
                remaining_fruits.push(fruit);
            }
        }
        self.fruits = remaining_fruits;

        let delivery_reach = TOTEM_RADIUS + MORTAL_RADIUS;
        for m in &mut self.mortals {
            if m.stun_ticks > 0 || m.dash_ticks > 0 {
                continue;
            }
            let Some(origin) = m.carrying else {
                continue;
            };
            let target_totem = self
                .totems
                .iter()
                .enumerate()
                .filter(|(_, t)| m.pos.distance(t.pos) <= delivery_reach)
                .min_by(|(ia, a), (ib, b)| {
                    m.pos
                        .distance_squared(a.pos)
                        .total_cmp(&m.pos.distance_squared(b.pos))
                        .then_with(|| ia.cmp(ib))
                })
                .map(|(t, _)| t);

            if let Some(t) = target_totem {
                m.carrying = None;
                m.deliveries += 1;
                self.totems[t].last_sacrifice_at = Some(self.tick);
                self.deities[t].sacrifices += 1;
                match origin {
                    FruitOrigin::Wild => {
                        m.score += WILD_DELIVERY_POINTS;
                        self.deities[t].score += WILD_SACRIFICE_POINTS;
                    }
                    FruitOrigin::Blessed(owner) if owner == t => {
                        m.score += LOYAL_DELIVERY_POINTS;
                        self.deities[owner].score += BLESSED_SACRIFICE_POINTS;
                        self.deities[owner].blessed_sacrifices += 1;
                    }
                    FruitOrigin::Blessed(owner) => {
                        m.score += SCAM_DELIVERY_POINTS;
                        m.scam_deliveries += 1;
                        self.deities[t].score += RIVAL_SCAM_SACRIFICE_POINTS;
                        self.deities[owner].score -= SCAMMED_PENALTY;
                    }
                }
            }
        }

        for (i, m) in self.mortals.iter_mut().enumerate() {
            if pre_stunned[i] {
                m.stun_ticks = m.stun_ticks.saturating_sub(1);
            }
        }

        for fruit in &mut self.fruits {
            if let Some(ttl) = &mut fruit.expires_in {
                *ttl = ttl.saturating_sub(1);
            }
        }
        self.fruits.retain(|f| f.expires_in != Some(0));

        let mut spawned = 0;
        self.wild_respawns.retain_mut(|timer| {
            *timer = timer.saturating_sub(1);
            if *timer == 0 {
                spawned += 1;
                false
            } else {
                true
            }
        });
        for _ in 0..spawned {
            self.spawn_wild_fruit();
        }

        self.tick += 1;
    }
}

impl World for Archipelago {
    const NAME: &'static str = "gods";
    const SIDES: &'static [Side] = &[
        Side {
            name: "mortals",
            actors: 48,
            senses: MORTAL_SENSES,
            radius: MORTAL_RADIUS,
            tally: "Offerings",
            tally_column: "offer",
        },
        Side {
            name: "deities",
            actors: 8,
            senses: DEITY_SENSES,
            radius: DEITY_RADIUS,
            tally: "Blessed",
            tally_column: "bless",
        },
    ];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = Senses;
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], _size: Vec2, seed: u64) -> Self {
        Archipelago::new(counts[0], counts[1], seed)
    }

    fn reset(&mut self, counts: &[usize]) {
        self.reset_counts(counts[0], counts[1]);
    }

    fn senses(&self, actor: usize) -> Self::Senses {
        let mut values = [0.0; MORTAL_SENSES];
        if actor < self.mortals.len() {
            values = self.mortal_senses(actor);
            Senses {
                values,
                len: MORTAL_SENSES,
            }
        } else {
            let deity = self.deity_senses(actor - self.mortals.len());
            values[..DEITY_SENSES].copy_from_slice(&deity);
            Senses {
                values,
                len: DEITY_SENSES,
            }
        }
    }

    fn advance(&mut self, controls: &[Self::Controls]) {
        self.advance_tick(controls);
    }

    fn score(&self, actor: usize) -> i32 {
        if actor < self.mortals.len() {
            self.mortals[actor].score
        } else {
            self.deities[actor - self.mortals.len()].score
        }
    }

    fn position(&self, actor: usize) -> Vec2 {
        if actor < self.mortals.len() {
            self.mortals[actor].pos
        } else {
            self.totems[actor - self.mortals.len()].pos
        }
    }

    fn tally_of(&self, actor: usize) -> u32 {
        if actor < self.mortals.len() {
            self.mortals[actor].deliveries
        } else {
            self.deities[actor - self.mortals.len()].blessed_sacrifices
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use fluffy_penguin::genetic_algorithm::Population;

    fn idle_controls(world: &Archipelago) -> Vec<[f32; CONTROL_COUNT]> {
        vec![[0.0; CONTROL_COUNT]; world.mortals.len() + world.deities.len()]
    }

    fn bare_world(mortals: usize, deities: usize) -> Archipelago {
        let mut w = Archipelago::new(mortals, deities, 7);
        w.fruits.clear();
        w.wild_respawns.clear();
        w.blessings.clear();
        w.smites.clear();
        for m in &mut w.mortals {
            m.pos = CENTRE;
            m.heading = 0.0;
            m.vel = Vec2::ZERO;
            m.speed = 0.0;
            m.carrying = None;
            m.blessed_ticks = 0;
            m.dash_ticks = 0;
            m.dash_cooldown = 0;
            m.stun_ticks = 0;
            m.score = 0;
            m.deliveries = 0;
            m.scam_deliveries = 0;
            m.dodges = 0;
        }
        w
    }

    #[test]
    fn terrain_and_bridges_have_canal_gaps_and_no_phantom_opposite_bridges() {
        for n in [2, 3, 8, 32, 224] {
            let hw = bridge_half_width(n);
            let half_chord = PLAZA_RADIUS * ops::sin_cos(std::f32::consts::PI / n as f32).0;
            assert!(hw < half_chord, "n={n}: hw={hw} >= half_chord={half_chord}");

            let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
            let (_, radial0, _) = totem_axes(0, n);
            assert_eq!(terrain_at(CENTRE + radial0 * mid_r, n), Terrain::Bridge);

            let half_step = std::f32::consts::PI / n as f32;
            let (sin, cos) = ops::sin_cos(half_step);
            let between = CENTRE + Vec2::new(cos, sin) * mid_r;
            assert_eq!(terrain_at(between, n), Terrain::Canal, "n={n}");
        }

        let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
        let opposite_of_deity_0 = CENTRE + Vec2::new(-mid_r, 0.0);
        assert_eq!(terrain_at(opposite_of_deity_0, 3), Terrain::Canal);
        assert!((surface_y(CENTRE, 8) - 0.0).abs() < 1e-6);
        assert!((surface_y(CENTRE + Vec2::new(mid_r, 0.0), 8) - BRIDGE_ARCH_HEIGHT).abs() < 1e-5);
        assert!((surface_y(opposite_of_deity_0, 3) - CANAL_SURFACE_Y).abs() < 1e-6);
    }

    #[test]
    fn canal_slows_mortals_while_bridges_keep_full_speed() {
        let mut w = bare_world(2, 8);
        let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
        w.mortals[0].pos = CENTRE + Vec2::new(mid_r, 0.0);
        w.mortals[0].heading = std::f32::consts::FRAC_PI_2;
        let (sin, cos) = ops::sin_cos(std::f32::consts::PI / 8.0);
        w.mortals[1].pos = CENTRE + Vec2::new(cos, sin) * mid_r;
        w.mortals[1].heading = 0.0;

        let mut c = idle_controls(&w);
        c[0] = [0.0, 1.0, 0.0];
        c[1] = [0.0, 1.0, 0.0];
        w.advance_tick(&c);

        assert!((w.mortals[0].speed - MORTAL_SPEED).abs() < 1e-4);
        assert!((w.mortals[1].speed - MORTAL_SPEED * WATER_SPEED_SCALE).abs() < 1e-4);
    }

    #[test]
    fn blessing_projects_onto_plaza_replaces_oldest_and_blocks_edge_pickup() {
        let mut w = bare_world(2, 2);
        w.deities[0].mana = MAX_MANA;
        w.deities[0].cursor = CENTRE + Vec2::new(-114.0, 0.0);
        w.mortals[0].pos = CENTRE + Vec2::new(-114.0, 0.0);
        w.mortals[1].pos = CENTRE + Vec2::new(0.0, 60.0);

        let mut c = idle_controls(&w);
        c[2] = [0.0, 0.0, 1.0];
        w.advance_tick(&c);

        assert_eq!(w.fruits.len(), 1);
        assert!((w.fruits[0].pos.distance(CENTRE) - BLESS_PROJECT_RADIUS).abs() < 1e-4);
        assert_eq!(w.mortals[0].carrying, None);
        assert_eq!(w.deities[0].score, 0);

        let mut w2 = bare_world(1, 2);
        w2.deities[0].mana = MAX_MANA;
        w2.deities[0].cursor = Vec2::new(300.0, 205.0);
        w2.mortals[0].pos = Vec2::new(48_197.0 / 128.0, 232.639_13);
        let mut c2 = idle_controls(&w2);
        c2[1] = [0.0, 0.0, 1.0];
        w2.advance_tick(&c2);
        assert_eq!(terrain_at(w2.mortals[0].pos, 2), Terrain::Canal);
        assert_eq!(w2.mortals[0].carrying, None);

        let mut w3 = bare_world(1, 2);
        w3.deities[0].mana = MAX_MANA;
        w3.deities[0].cursor = CENTRE + Vec2::new(-98.0, 0.0);
        w3.mortals[0].pos = CENTRE + Vec2::new(-98.0, 0.0);
        let mut c3 = idle_controls(&w3);
        c3[1] = [0.0, 0.0, 1.0];
        w3.advance_tick(&c3);
        assert_eq!(w3.mortals[0].carrying, Some(FruitOrigin::Blessed(0)));
        assert_eq!(w3.deities[0].score, LURE_POINTS);
        assert!(!w3.is_scammer_of(w3.mortals[0].pos, w3.mortals[0].carrying, 0, 0));

        w3.deities[0].mana = MAX_MANA;
        w3.deities[0].smite_cd = 0;
        let mut smite_c = idle_controls(&w3);
        smite_c[1] = [0.0, 0.0, -1.0];
        w3.advance_tick(&smite_c);
        for _ in 0..SMITE_TELEGRAPH_TICKS {
            w3.advance_tick(&idle_controls(&w3));
        }
        assert_eq!(w3.deities[0].score, LURE_POINTS - WRONGFUL_SMITE_PENALTY);
        assert_eq!(w3.deities[0].smites_landed, 0);

        let mut cap = bare_world(1, 2);
        cap.mortals[0].pos = CENTRE + Vec2::new(0.0, 200.0);
        for step in 0..=MAX_BLESSED_PER_DEITY {
            cap.deities[0].mana = MAX_MANA;
            cap.deities[0].bless_cd = 0;
            cap.deities[0].cursor = CENTRE + Vec2::new(10.0 * step as f32, 0.0);
            let mut ctrl = idle_controls(&cap);
            ctrl[1] = [0.0, 0.0, 1.0];
            cap.advance_tick(&ctrl);
        }
        assert_eq!(cap.fruits.len(), MAX_BLESSED_PER_DEITY);
        assert!(cap.fruits.iter().all(|f| f.spawned_at >= 1));
    }

    #[test]
    fn wild_fruit_respawn_terminates_on_saturated_plaza() {
        let mut w = bare_world(2, 32);
        for gx in -6..=6 {
            for gy in -6..=6 {
                let p = CENTRE + Vec2::new(gx as f32 * 16.0, gy as f32 * 16.0);
                if p.distance(CENTRE) <= WILD_SPAWN_RADIUS {
                    w.fruits.push(Fruit {
                        pos: p,
                        origin: FruitOrigin::Blessed(0),
                        spawned_at: 0,
                        expires_in: Some(BLESSED_FRUIT_TTL),
                    });
                }
            }
        }
        let before = w.fruits.len();
        w.spawn_wild_fruit();
        assert_eq!(w.fruits.len(), before + 1);
        assert!(w.fruits.last().unwrap().pos.distance(CENTRE) <= WILD_SPAWN_RADIUS);
    }

    #[test]
    fn scoring_truth_table_and_delivery_tie_breaks() {
        let mut w = bare_world(3, 8);
        w.mortals[0].pos = w.totems[0].pos;
        w.mortals[0].carrying = Some(FruitOrigin::Wild);
        w.mortals[1].pos = w.totems[1].pos;
        w.mortals[1].carrying = Some(FruitOrigin::Blessed(1));
        w.mortals[2].pos = w.totems[2].pos;
        w.mortals[2].carrying = Some(FruitOrigin::Blessed(0));

        w.advance_tick(&idle_controls(&w));

        assert_eq!(w.mortals[0].score, WILD_DELIVERY_POINTS);
        assert_eq!(w.deities[0].score, WILD_SACRIFICE_POINTS - SCAMMED_PENALTY);
        assert_eq!(w.mortals[1].score, LOYAL_DELIVERY_POINTS);
        assert_eq!(w.deities[1].score, BLESSED_SACRIFICE_POINTS);
        assert_eq!(w.deities[1].blessed_sacrifices, 1);
        assert_eq!(w.mortals[2].score, SCAM_DELIVERY_POINTS);
        assert_eq!(w.mortals[2].scam_deliveries, 1);
        assert_eq!(w.deities[2].score, RIVAL_SCAM_SACRIFICE_POINTS);
        assert_eq!(w.totems[0].last_sacrifice_at, Some(0));
        assert_eq!(w.totems[1].last_sacrifice_at, Some(0));
        assert_eq!(w.totems[2].last_sacrifice_at, Some(0));

        let mut overlap = bare_world(1, 32);
        let mid = 0.5 * (overlap.totems[0].pos + overlap.totems[1].pos);
        overlap.mortals[0].pos = mid;
        overlap.mortals[0].carrying = Some(FruitOrigin::Wild);
        overlap.advance_tick(&idle_controls(&overlap));
        assert_eq!(overlap.deities[0].sacrifices, 1);
        assert_eq!(overlap.deities[1].sacrifices, 0);
    }

    #[test]
    fn smite_escape_math_and_dash_lockout_hold_through_advance() {
        let run_escape = |blessed: bool, canal: bool, dash: bool| -> bool {
            let mut w = bare_world(1, 8);
            let start = if canal {
                let (sin, cos) = ops::sin_cos(std::f32::consts::PI / 8.0);
                CENTRE + Vec2::new(cos, sin) * 126.0
            } else {
                CENTRE + Vec2::new(0.0, -40.0)
            };
            w.mortals[0].pos = start;
            w.mortals[0].heading = 0.0;
            w.mortals[0].carrying = Some(FruitOrigin::Blessed(0));
            if blessed {
                w.mortals[0].blessed_ticks = BLESSED_TICKS;
            }
            w.deities[0].mana = MAX_MANA;
            w.deities[0].cursor = start;

            let mut cast = idle_controls(&w);
            cast[1] = [0.0, 0.0, -1.0];
            w.advance_tick(&cast);

            for t in 0..SMITE_TELEGRAPH_TICKS {
                let mut step = idle_controls(&w);
                step[0] = [0.0, 1.0, if dash && t == 0 { 1.0 } else { 0.0 }];
                w.advance_tick(&step);
            }
            w.mortals[0].stun_ticks > 0
        };

        assert!(run_escape(false, false, false));
        assert!(run_escape(true, false, false));
        assert!(run_escape(true, true, false));
        assert!(!run_escape(false, false, true));
        assert!(!run_escape(true, false, true));

        let mut dash_block = bare_world(1, 2);
        dash_block.mortals[0].pos = CENTRE;
        dash_block.fruits.push(Fruit {
            pos: CENTRE,
            origin: FruitOrigin::Wild,
            spawned_at: 0,
            expires_in: None,
        });
        let mut c = idle_controls(&dash_block);
        c[0] = [0.0, 0.0, 1.0];
        dash_block.advance_tick(&c);
        assert_eq!(dash_block.mortals[0].dash_ticks, DASH_TICKS);
        assert_eq!(dash_block.mortals[0].carrying, None);
    }

    #[test]
    fn smite_detonation_precedes_delivery_handles_simultaneous_strikes_and_exact_center() {
        let mut w = bare_world(1, 2);
        let scam_pos = w.totems[1].pos + Vec2::new(TOTEM_RADIUS + MORTAL_RADIUS + 1.0, 0.0);
        w.mortals[0].pos = scam_pos;
        w.mortals[0].carrying = Some(FruitOrigin::Blessed(0));
        w.deities[0].mana = MAX_MANA;
        w.deities[1].mana = MAX_MANA;
        w.deities[0].cursor = scam_pos;
        w.deities[1].cursor = scam_pos;

        let mut cast = idle_controls(&w);
        cast[1] = [0.0, 0.0, -1.0];
        cast[2] = [0.0, 0.0, -1.0];
        w.advance_tick(&cast);

        for _ in 0..SMITE_TELEGRAPH_TICKS - 1 {
            w.advance_tick(&idle_controls(&w));
        }
        w.mortals[0].pos = w.totems[1].pos;
        w.advance_tick(&idle_controls(&w));

        assert_eq!(w.mortals[0].deliveries, 0);
        assert_eq!(w.mortals[0].carrying, None);
        assert_eq!(w.mortals[0].score, -SMITE_MORTAL_PENALTY);
        assert_eq!(w.mortals[0].stun_ticks, STUN_TICKS);
        assert!(w.mortals[0].vel.is_finite());
        assert_eq!(w.deities[0].score, HERETIC_SMITE_POINTS);
        assert_eq!(w.deities[0].smites_landed, 1);
        assert_eq!(w.deities[1].score, -WRONGFUL_SMITE_PENALTY);
    }

    #[test]
    fn canonical_deity_frame_is_rotationally_symmetric() {
        let mut w = bare_world(2, 8);
        for deity in &mut w.deities {
            deity.mana = START_MANA;
        }
        w.mortals[0].pos = CENTRE;
        w.mortals[1].pos = CENTRE;
        let s0 = w.deity_senses(0);
        for d in 1..8 {
            let sd = w.deity_senses(d);
            for k in 0..DEITY_SENSES {
                assert!(
                    (s0[k] - sd[k]).abs() < 1e-4,
                    "deity {d} sense {k}: {} vs {}",
                    s0[k],
                    sd[k]
                );
            }
        }

        let mut c = idle_controls(&w);
        for d in 0..8 {
            c[2 + d] = [0.5, -0.4, 0.0];
        }
        w.advance_tick(&c);
        let d0 = (w.deities[0].cursor - CENTRE).length();
        for (d, deity) in w.deities.iter().enumerate().skip(1) {
            let dd = (deity.cursor - CENTRE).length();
            assert!((d0 - dd).abs() < 1e-4, "deity {d}: {d0} vs {dd}");
        }
    }

    #[test]
    fn non_finite_controls_sense_bounds_determinism_and_adopt_resizes() {
        let mut a = Archipelago::new(12, 6, 42);
        let mut b = Archipelago::new(12, 6, 42);
        let mut bad = vec![[0.0; CONTROL_COUNT]; 18];
        let mut zero = vec![[0.0; CONTROL_COUNT]; 18];
        bad[0] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
        bad[12] = [f32::NEG_INFINITY, f32::NAN, f32::INFINITY];
        zero[0] = [0.0, 0.0, 0.0];
        zero[12] = [0.0, 0.0, 0.0];
        a.advance_tick(&bad);
        b.advance_tick(&zero);
        assert_eq!(a.mortals, b.mortals);
        assert_eq!(a.deities, b.deities);
        assert_eq!(a.fruits, b.fruits);

        for actor in 0..(a.mortals.len() + a.deities.len()) {
            let senses = a.senses(actor);
            assert!(
                senses
                    .as_ref()
                    .iter()
                    .all(|v| v.is_finite() && (-1.0..=1.0).contains(v))
            );
        }

        let mut game = Game::<Archipelago>::new(9);
        for (m, d) in [(2, 2), (200, 32), (220, 40)] {
            let pops = vec![
                Population::with_seed(m, MORTAL_SENSES, CONTROL_COUNT, 1),
                Population::with_seed(d, DEITY_SENSES, CONTROL_COUNT, 2),
            ];
            game.adopt(pops).unwrap();
            assert_eq!(game.world.mortals.len(), m);
            assert_eq!(game.world.deities.len(), d);
            assert_eq!(game.world.totems.len(), d);
            game.play_tick();
        }
    }
}
