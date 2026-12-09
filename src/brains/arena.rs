use std::cmp::Ordering;
use std::f32::consts::TAU;

use bevy::math::{Mat3, Quat, Vec2, Vec3, ops};
use fluffy_penguin::cge::Network;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::brains::topology::{
    BrainHull, CONTROL_COUNT, CORE_RADIUS, DISH_COUNT, DISH_POSITIONS, MUZZLE_LOCAL,
    OUTPUT_POSITIONS, OUTPUT_RADIUS, SENSE_COUNT, unit_or_zero, vec_len,
};
use crate::world::{ROUND_TICKS, Side, WORLD_SIZE, World};

pub const DEFAULT_SHIPS: usize = 24;
pub const BOUT_TICKS: u32 = 1000;
pub const BREAK_TICKS: u32 = 60;
pub const MIN_BOUT_TICKS: u32 = 300;
pub const ARENA_START_RADIUS: f32 = 220.0;
pub const ARENA_END_RADIUS: f32 = 70.0;
pub const SPAWN_SHARE: f32 = 0.78;
pub const SPAWN_CLEARANCE: f32 = 34.0;
pub const START_TRIES: u32 = 100;

pub const BASE_YAW_RATE: f32 = 0.075;
pub const BASE_PITCH_RATE: f32 = 0.055;
pub const MAX_PITCH: f32 = 1.1;
pub const MAX_BANK: f32 = 0.45;
pub const BASE_THRUST: f32 = 0.14;
pub const RETRO_FACTOR: f32 = 0.5;
pub const DRAG: f32 = 0.045;
pub const BASE_TOP_SPEED: f32 = BASE_THRUST * (1.0 - DRAG) / DRAG;
pub const BOUNDARY_PULL: f32 = 0.02;
pub const SHIP_RESTITUTION: f32 = 0.5;

pub const BOLT_SPEED: f32 = 7.5;
pub const BOLT_RADIUS: f32 = 1.6;
pub const BOLT_TTL: u32 = 52;
pub const FIRE_COOLDOWN: u32 = 22;
pub const LEAD_MAX_TICKS: f32 = 24.0;

pub const SIGHT_RANGE: f32 = 320.0;
pub const THREAT_RANGE: f32 = 140.0;
pub const RIM_BURN_TICKS: u32 = 18;
pub const CREDIT_TICKS: u32 = 90;
pub const SHOCK_DAMP: f32 = 0.55;

pub const ABSORB_POINTS: f32 = 10.0;
pub const MAX_ABSORB_CREDITS_PER_PAIR: u8 = 2;
pub const VITAL_HIT_POINTS: f32 = 35.0;
pub const KILL_POINTS: f32 = 100.0;
pub const SURVIVAL_POINTS: f32 = 20.0;
pub const LAST_STANDING_POINTS: f32 = 60.0;
pub const CORE_HITS_TO_KILL: u8 = 2;
pub const VITAL_LOSSES_TO_KILL: u8 = 3;

/// Scalar right-handed ship frame (`+X` starboard, `+Y` dorsal, `-Z` forward).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipBasis {
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
}

impl ShipBasis {
    pub fn unbanked(yaw: f32, pitch: f32) -> Self {
        let (sy, cy) = ops::sin_cos(yaw);
        let (sp, cp) = ops::sin_cos(pitch);
        Self {
            right: Vec3::new(cy, 0.0, sy),
            up: Vec3::new(-sy * sp, cp, cy * sp),
            forward: Vec3::new(sy * cp, sp, -cy * cp),
        }
    }

    pub fn banked(yaw: f32, pitch: f32, bank: f32) -> Self {
        let u = Self::unbanked(yaw, pitch);
        let (sb, cb) = ops::sin_cos(bank);
        Self {
            right: Vec3::new(
                u.right.x * cb - u.up.x * sb,
                u.right.y * cb - u.up.y * sb,
                u.right.z * cb - u.up.z * sb,
            ),
            up: Vec3::new(
                u.right.x * sb + u.up.x * cb,
                u.right.y * sb + u.up.y * cb,
                u.right.z * sb + u.up.z * cb,
            ),
            forward: u.forward,
        }
    }

    pub fn local_to_world(&self, origin: Vec3, local: Vec3) -> Vec3 {
        Vec3::new(
            origin.x + self.right.x * local.x + self.up.x * local.y - self.forward.x * local.z,
            origin.y + self.right.y * local.x + self.up.y * local.y - self.forward.y * local.z,
            origin.z + self.right.z * local.x + self.up.z * local.y - self.forward.z * local.z,
        )
    }

    pub fn render_quat(&self) -> Quat {
        Quat::from_mat3(&Mat3::from_cols(self.right, self.up, -self.forward))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Bout { played: u32, length: u32 },
    Break { played: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    Hidden(usize),
    Dish(usize),
    Output(usize),
    Spine,
}

impl HitTarget {
    fn priority(self) -> u8 {
        match self {
            HitTarget::Hidden(_) => 0,
            HitTarget::Dish(_) => 1,
            HitTarget::Output(_) => 2,
            HitTarget::Spine => 3,
        }
    }

    fn slot(self) -> usize {
        match self {
            HitTarget::Hidden(s) | HitTarget::Dish(s) | HitTarget::Output(s) => s,
            HitTarget::Spine => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Absorb,
    Vital,
    Core,
    Destroy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatEvent {
    pub id: u64,
    pub tick: u32,
    pub pos: Vec3,
    pub kind: EventKind,
    pub victim_slot: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bolt {
    pub id: u64,
    pub owner: usize,
    pub pos: Vec3,
    pub vel: Vec3,
    pub ttl: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ship {
    pub hull: BrainHull,
    pub hull_revision: u64,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub bank: f32,
    pub dish_alive: [bool; DISH_COUNT],
    pub output_alive: [bool; CONTROL_COUNT],
    pub hidden_alive: Vec<bool>,
    pub core_hits: u8,
    pub vital_lost: u8,
    pub shock_ticks: u32,
    pub rim_burn: u32,
    pub cooldown: u32,
    pub last_attacker: Option<(usize, u32)>,
    pub bout_hits: u32,
    pub absorb_credits: Vec<u8>,
    pub ticks_alive: u32,
    pub destroyed_at: Option<u32>,
    pub echo_cache: [[f32; 3]; DISH_COUNT],
    pub last_senses: [f32; SENSE_COUNT],
    pub last_controls: [f32; CONTROL_COUNT],
    pub survival_banked: f32,
    pub combat_points: f32,
    pub wins: u32,
    pub lobotomies: u32,
    pub kills: u32,
}

impl Ship {
    fn new(hull: BrainHull, hull_revision: u64, ship_count: usize) -> Self {
        let dish_alive = std::array::from_fn(|d| hull.dish_mounted(d));
        let hidden_alive = vec![true; hull.hidden_pods.len()];
        Self {
            hull,
            hull_revision,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            bank: 0.0,
            dish_alive,
            output_alive: [true; CONTROL_COUNT],
            hidden_alive,
            core_hits: 0,
            vital_lost: 0,
            shock_ticks: 0,
            rim_burn: 0,
            cooldown: 0,
            last_attacker: None,
            bout_hits: 0,
            absorb_credits: vec![0; ship_count],
            ticks_alive: 0,
            destroyed_at: None,
            echo_cache: [[0.0; 3]; DISH_COUNT],
            last_senses: [0.0; SENSE_COUNT],
            last_controls: [0.0; CONTROL_COUNT],
            survival_banked: 0.0,
            combat_points: 0.0,
            wins: 0,
            lobotomies: 0,
            kills: 0,
        }
    }

    pub fn is_alive(&self) -> bool {
        self.destroyed_at.is_none()
    }

    pub fn basis(&self) -> ShipBasis {
        ShipBasis::banked(self.yaw, self.pitch, self.bank)
    }

    pub fn unbanked_basis(&self) -> ShipBasis {
        ShipBasis::unbanked(self.yaw, self.pitch)
    }

    pub fn forward_backup(&self) -> f32 {
        self.hull
            .active_forward_backup(&self.output_alive, &self.hidden_alive)
    }

    pub fn cannon_jammed(&self) -> bool {
        !self.output_alive[3] && self.forward_backup() == 0.0
    }

    pub fn total_points(&self) -> f32 {
        self.survival_banked + self.combat_points + self.wins as f32 * LAST_STANDING_POINTS
    }

    fn pod_intact(&self, target: HitTarget) -> bool {
        match target {
            HitTarget::Hidden(s) => self.hidden_alive.get(s).copied().unwrap_or(false),
            HitTarget::Dish(s) => self.dish_alive[s],
            HitTarget::Output(s) => self.output_alive[s],
            HitTarget::Spine => self.is_alive(),
        }
    }

    fn reset_round_totals(&mut self) {
        self.survival_banked = 0.0;
        self.combat_points = 0.0;
        self.wins = 0;
        self.lobotomies = 0;
        self.kills = 0;
    }

    fn reset_for_bout(&mut self, pos: Vec3, yaw: f32, pitch: f32, ship_count: usize) {
        self.pos = pos;
        self.vel = Vec3::ZERO;
        self.yaw = yaw;
        self.pitch = pitch;
        self.bank = 0.0;
        self.dish_alive = std::array::from_fn(|d| self.hull.dish_mounted(d));
        self.output_alive = [true; CONTROL_COUNT];
        self.hidden_alive.clear();
        self.hidden_alive.resize(self.hull.hidden_pods.len(), true);
        self.core_hits = 0;
        self.vital_lost = 0;
        self.shock_ticks = 0;
        self.rim_burn = 0;
        self.cooldown = 0;
        self.last_attacker = None;
        self.bout_hits = 0;
        self.absorb_credits.clear();
        self.absorb_credits.resize(ship_count, 0);
        self.ticks_alive = 0;
        self.destroyed_at = None;
        self.echo_cache = [[0.0; 3]; DISH_COUNT];
        self.last_senses = [0.0; SENSE_COUNT];
        self.last_controls = [0.0; CONTROL_COUNT];
    }
}

/// 3D cosmic neural-constellation dogfight arena for Glass Brains.
pub struct Nebula {
    pub ships: Vec<Ship>,
    pub bolts: Vec<Bolt>,
    pub events: Vec<CombatEvent>,
    pub tick: u32,
    pub current_radius: f32,
    pub phase: Phase,
    pub bouts: u32,
    new_bout_pending: bool,
    next_hull_revision: u64,
    next_bolt_id: u64,
    next_event_id: u64,
    rng: StdRng,
}

#[derive(Clone, Copy)]
struct BoltHit {
    t: f32,
    victim: usize,
    target: HitTarget,
    hit_pos: Vec3,
}

pub fn sweep_segment_sphere(a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let ax = f64::from(a.x);
    let ay = f64::from(a.y);
    let az = f64::from(a.z);
    let dx = f64::from(b.x) - ax;
    let dy = f64::from(b.y) - ay;
    let dz = f64::from(b.z) - az;
    let r = f64::from(radius);
    let r2 = r * r;
    let a2 = ax * ax + ay * ay + az * az;
    if a2 <= r2 {
        return Some(0.0);
    }
    let dd = dx * dx + dy * dy + dz * dz;
    if dd <= 1e-18 {
        return None;
    }
    let half_b = ax * dx + ay * dy + az * dz;
    if half_b >= 0.0 {
        return None;
    }
    let c = a2 - r2;
    let disc = half_b * half_b - dd * c;
    if disc < 0.0 {
        return None;
    }
    let t = ((-half_b - disc.sqrt()) / dd) as f32;
    (0.0..=1.0).contains(&t).then_some(t)
}

fn spawn_spot(rng: &mut StdRng) -> Vec3 {
    let u: f32 = rng.random_range(0.0..1.0);
    let r = ARENA_START_RADIUS * SPAWN_SHARE * ops::powf(u, 1.0 / 3.0);
    let cos_theta: f32 = rng.random_range(-1.0..1.0);
    let sin_theta = ops::sqrt((1.0 - cos_theta * cos_theta).max(0.0));
    let phi: f32 = rng.random_range(0.0..TAU);
    let (sp, cp) = ops::sin_cos(phi);
    Vec3::new(r * sin_theta * cp, r * cos_theta, r * sin_theta * sp)
}

fn spawn_aim(pos: Vec3, rng: &mut StdRng) -> (f32, f32) {
    let inward = unit_or_zero(-pos);
    let base_yaw = if inward.x == 0.0 && inward.z == 0.0 {
        rng.random_range(0.0..TAU)
    } else {
        ops::atan2(inward.x, -inward.z).rem_euclid(TAU)
    };
    let horiz = ops::sqrt(inward.x * inward.x + inward.z * inward.z);
    let base_pitch = ops::atan2(inward.y, horiz);
    let yaw = (base_yaw + rng.random_range(-0.6..0.6)).rem_euclid(TAU);
    let pitch = (base_pitch + rng.random_range(-0.35..0.35)).clamp(-MAX_PITCH, MAX_PITCH);
    (yaw, pitch)
}

fn compare_hits(
    a_owner: usize,
    a_id: u64,
    a: BoltHit,
    b_owner: usize,
    b_id: u64,
    b: BoltHit,
) -> Ordering {
    a.t.total_cmp(&b.t)
        .then_with(|| a_owner.cmp(&b_owner))
        .then_with(|| a_id.cmp(&b_id))
        .then_with(|| a.victim.cmp(&b.victim))
        .then_with(|| a.target.priority().cmp(&b.target.priority()))
        .then_with(|| a.target.slot().cmp(&b.target.slot()))
}

impl Nebula {
    fn emit_event(&mut self, pos: Vec3, kind: EventKind, victim_slot: usize) {
        self.next_event_id += 1;
        self.events.push(CombatEvent {
            id: self.next_event_id,
            tick: self.tick,
            pos,
            kind,
            victim_slot,
        });
    }

    fn start_bout(&mut self, length: u32) {
        self.phase = Phase::Bout { played: 0, length };
        self.current_radius = ARENA_START_RADIUS;
        self.new_bout_pending = true;
        self.bolts.clear();
        let count = self.ships.len();
        let mut spots: Vec<Vec3> = Vec::with_capacity(count);
        for _ in 0..count {
            let mut spot = spawn_spot(&mut self.rng);
            for _ in 0..START_TRIES {
                if spots
                    .iter()
                    .all(|&other| vec_len(other - spot) >= SPAWN_CLEARANCE)
                {
                    break;
                }
                spot = spawn_spot(&mut self.rng);
            }
            spots.push(spot);
        }
        for (ship, spot) in self.ships.iter_mut().zip(spots) {
            let (yaw, pitch) = spawn_aim(spot, &mut self.rng);
            ship.reset_for_bout(spot, yaw, pitch, count);
        }
    }

    #[cfg(test)]
    pub fn set_hull_for_test(&mut self, actor: usize, hull: BrainHull) {
        self.next_hull_revision += 1;
        let rev = self.next_hull_revision;
        let ship = &mut self.ships[actor];
        ship.hull = hull;
        ship.hull_revision = rev;
        ship.dish_alive = std::array::from_fn(|d| ship.hull.dish_mounted(d));
        ship.hidden_alive = vec![true; ship.hull.hidden_pods.len()];
    }

    fn compute_raw_senses(&self, actor: usize) -> [f32; SENSE_COUNT] {
        let ship = &self.ships[actor];
        let u = ship.unbanked_basis();
        let mut raw = [0.0_f32; SENSE_COUNT];

        let mut nearest_rival: Option<(f32, usize)> = None;
        for (other_idx, other) in self.ships.iter().enumerate() {
            if other_idx == actor || !other.is_alive() {
                continue;
            }
            let dist = vec_len(other.pos - ship.pos);
            if dist < SIGHT_RANGE && nearest_rival.is_none_or(|(best, _)| dist < best) {
                nearest_rival = Some((dist, other_idx));
            }
        }
        if let Some((dist, target_idx)) = nearest_rival {
            let target = &self.ships[target_idx];
            let lead_ticks = (dist / BOLT_SPEED).min(LEAD_MAX_TICKS);
            let aim = target.pos + target.vel * lead_ticks;
            let dir = unit_or_zero(aim - ship.pos);
            let closeness = (1.0 - dist / SIGHT_RANGE).clamp(0.0, 1.0);
            raw[0] = dir.dot(u.right) * closeness;
            raw[1] = dir.dot(u.up) * closeness;
            raw[2] = dir.dot(u.forward) * closeness;
        }

        let miss_limit = ship.hull.bounding_radius * 2.5;
        let mut worst_bolt: Option<(f32, Vec3)> = None;
        for bolt in &self.bolts {
            if bolt.owner == actor {
                continue;
            }
            let to_ship = ship.pos - bolt.pos;
            let dist = vec_len(to_ship);
            if dist >= THREAT_RANGE {
                continue;
            }
            let rel_vel = bolt.vel - ship.vel;
            let rv2 = rel_vel.length_squared();
            if rv2 <= 1e-6 {
                continue;
            }
            let closing = to_ship.dot(rel_vel);
            if closing <= 0.0 {
                continue;
            }
            let t_closest = closing / rv2;
            let miss = vec_len(to_ship - rel_vel * t_closest);
            if miss >= miss_limit {
                continue;
            }
            let urgency = (1.0 - dist / THREAT_RANGE).clamp(0.0, 1.0);
            if worst_bolt.is_none_or(|(best, _)| urgency > best) {
                worst_bolt = Some((urgency, unit_or_zero(bolt.pos - ship.pos)));
            }
        }
        if let Some((urgency, bdir)) = worst_bolt {
            raw[3] = bdir.dot(u.right) * urgency;
            raw[4] = bdir.dot(u.up) * urgency;
            raw[5] = urgency;
        }

        let center_dist = vec_len(ship.pos);
        let depth = if self.current_radius > 1e-6 {
            (center_dist / self.current_radius).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let rim_urgency = depth * depth;
        let cdir = unit_or_zero(-ship.pos);
        raw[6] = cdir.dot(u.right) * rim_urgency;
        raw[7] = cdir.dot(u.up) * rim_urgency;
        raw[8] = cdir.dot(u.forward) * rim_urgency;

        raw[9] = (ship.vel.dot(u.forward) / BASE_TOP_SPEED).clamp(-1.0, 1.0);
        raw[10] = if ship.cannon_jammed() {
            -1.0
        } else if ship.cooldown == 0 {
            1.0
        } else {
            0.0
        };
        raw[11] = 1.0;
        raw
    }

    fn drive_ships(&mut self, controls: &[[f32; CONTROL_COUNT]]) {
        for (ship, control) in self.ships.iter_mut().zip(controls) {
            if !ship.is_alive() {
                ship.last_controls = [0.0; CONTROL_COUNT];
                continue;
            }
            let sanitized = control.map(|v| {
                if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            });
            ship.last_controls = sanitized;
            let [yaw_in, pitch_in, thrust_in, _] = sanitized;

            let backup = ship.forward_backup();
            let shock = if ship.shock_ticks > 0 {
                ship.shock_ticks -= 1;
                SHOCK_DAMP
            } else {
                1.0
            };

            let yaw_mult = if ship.output_alive[0] {
                1.0
            } else {
                0.25 + backup
            };
            let yaw_drift = if ship.output_alive[0] {
                0.0
            } else {
                0.012 * ship.hull.turn_scale * (1.0 - backup)
            };
            let pitch_mult = if ship.output_alive[1] {
                1.0
            } else {
                0.25 + backup
            };
            let thrust_mult = if ship.output_alive[2] {
                1.0
            } else {
                0.30 + backup * 0.8
            };

            let yaw_delta =
                yaw_in * BASE_YAW_RATE * ship.hull.turn_scale * shock * yaw_mult + yaw_drift;
            ship.yaw = (ship.yaw + yaw_delta).rem_euclid(TAU);
            let pitch_delta =
                pitch_in * BASE_PITCH_RATE * ship.hull.turn_scale * shock * pitch_mult;
            ship.pitch = (ship.pitch + pitch_delta).clamp(-MAX_PITCH, MAX_PITCH);
            ship.bank = ship.bank * 0.84 + (yaw_delta * 5.0).clamp(-MAX_BANK, MAX_BANK) * 0.16;

            let basis = ship.unbanked_basis();
            let thrust_signed = if thrust_in >= 0.0 {
                thrust_in
            } else {
                thrust_in * RETRO_FACTOR
            };
            let accel = thrust_signed * BASE_THRUST * ship.hull.accel_scale * shock * thrust_mult;
            ship.vel = (ship.vel + basis.forward * accel) * (1.0 - DRAG);
            ship.pos += ship.vel;

            if vec_len(ship.pos) > self.current_radius {
                ship.vel += unit_or_zero(-ship.pos) * BOUNDARY_PULL;
                ship.rim_burn += 1;
            } else {
                ship.rim_burn = ship.rim_burn.saturating_sub(1);
            }
            ship.cooldown = ship.cooldown.saturating_sub(1);
        }
    }

    fn bounce_ships(&mut self) {
        for i in 0..self.ships.len() {
            if !self.ships[i].is_alive() {
                continue;
            }
            for j in i + 1..self.ships.len() {
                let (before, after) = self.ships.split_at_mut(j);
                let (a, b) = (&mut before[i], &mut after[0]);
                if !b.is_alive() {
                    continue;
                }
                let diff = b.pos - a.pos;
                let dist = vec_len(diff);
                let min_dist = a.hull.bounding_radius + b.hull.bounding_radius;
                if dist >= min_dist {
                    continue;
                }
                let normal = if dist > 1e-6 { diff / dist } else { Vec3::X };
                let inv_a = 1.0 / a.hull.mass;
                let inv_b = 1.0 / b.hull.mass;
                let inv_sum = inv_a + inv_b;
                let overlap = min_dist - dist;
                a.pos -= normal * (overlap * inv_a / inv_sum);
                b.pos += normal * (overlap * inv_b / inv_sum);

                let rel_speed = (b.vel - a.vel).dot(normal);
                if rel_speed < 0.0 {
                    let impulse = -(1.0 + SHIP_RESTITUTION) * rel_speed / inv_sum;
                    a.vel -= normal * (impulse * inv_a);
                    b.vel += normal * (impulse * inv_b);
                }
            }
        }
    }

    fn earliest_hit_for_bolt(
        ships: &[Ship],
        prev_states: &[(Vec3, ShipBasis)],
        cur_bases: &[ShipBasis],
        owner: usize,
        bolt_prev: Vec3,
        bolt_now: Vec3,
    ) -> Option<BoltHit> {
        let mut best: Option<BoltHit> = None;
        for (j, ship) in ships.iter().enumerate() {
            if j == owner || !ship.is_alive() {
                continue;
            }
            let (ship_prev, prev_basis) = prev_states[j];
            let cur_basis = cur_bases[j];
            let broad_r = ship.hull.bounding_radius + BOLT_RADIUS;
            if sweep_segment_sphere(bolt_prev - ship_prev, bolt_now - ship.pos, broad_r).is_none() {
                continue;
            }

            let mut consider = |target: HitTarget, local_pos: Vec3, radius: f32| {
                let pod_prev = prev_basis.local_to_world(ship_prev, local_pos);
                let pod_now = cur_basis.local_to_world(ship.pos, local_pos);
                let Some(t) = sweep_segment_sphere(
                    bolt_prev - pod_prev,
                    bolt_now - pod_now,
                    radius + BOLT_RADIUS,
                ) else {
                    return;
                };
                let candidate = BoltHit {
                    t,
                    victim: j,
                    target,
                    hit_pos: bolt_prev + (bolt_now - bolt_prev) * t,
                };
                if best.is_none_or(|cur| {
                    candidate
                        .t
                        .total_cmp(&cur.t)
                        .then_with(|| candidate.victim.cmp(&cur.victim))
                        .then_with(|| candidate.target.priority().cmp(&cur.target.priority()))
                        .then_with(|| candidate.target.slot().cmp(&cur.target.slot()))
                        == Ordering::Less
                }) {
                    best = Some(candidate);
                }
            };

            for (slot, pod) in ship.hull.hidden_pods.iter().enumerate() {
                if ship.hidden_alive[slot] {
                    consider(HitTarget::Hidden(slot), pod.local_pos, pod.radius);
                }
            }
            for slot in 0..DISH_COUNT {
                if ship.dish_alive[slot] {
                    consider(
                        HitTarget::Dish(slot),
                        DISH_POSITIONS[slot],
                        ship.hull.dish_radii[slot],
                    );
                }
            }
            for slot in 0..CONTROL_COUNT {
                if ship.output_alive[slot] {
                    consider(
                        HitTarget::Output(slot),
                        OUTPUT_POSITIONS[slot],
                        OUTPUT_RADIUS,
                    );
                }
            }
            consider(HitTarget::Spine, Vec3::ZERO, CORE_RADIUS);
        }
        best
    }

    fn sweep_existing_bolts(&mut self, prev_states: &[(Vec3, ShipBasis)]) {
        if self.bolts.is_empty() {
            return;
        }
        let cur_bases: Vec<ShipBasis> = self.ships.iter().map(Ship::basis).collect();
        let bolt_count = self.bolts.len();
        let mut bolt_prevs = Vec::with_capacity(bolt_count);
        for bolt in &mut self.bolts {
            bolt_prevs.push(bolt.pos);
            bolt.pos += bolt.vel;
            bolt.ttl = bolt.ttl.saturating_sub(1);
        }

        let mut spent = vec![false; bolt_count];
        let mut candidates: Vec<Option<BoltHit>> = (0..bolt_count)
            .map(|b| {
                Self::earliest_hit_for_bolt(
                    &self.ships,
                    prev_states,
                    &cur_bases,
                    self.bolts[b].owner,
                    bolt_prevs[b],
                    self.bolts[b].pos,
                )
            })
            .collect();

        loop {
            let mut chosen: Option<(usize, BoltHit)> = None;
            for b in 0..bolt_count {
                if spent[b] {
                    continue;
                }
                let Some(hit) = candidates[b] else {
                    continue;
                };
                if chosen.is_none_or(|(best_b, best_hit)| {
                    compare_hits(
                        self.bolts[b].owner,
                        self.bolts[b].id,
                        hit,
                        self.bolts[best_b].owner,
                        self.bolts[best_b].id,
                        best_hit,
                    ) == Ordering::Less
                }) {
                    chosen = Some((b, hit));
                }
            }

            let Some((b_idx, hit)) = chosen else {
                break;
            };
            spent[b_idx] = true;
            let owner = self.bolts[b_idx].owner;
            let victim_idx = hit.victim;

            let destroyed = self.apply_bolt_hit(owner, hit);

            for other_b in 0..bolt_count {
                if spent[other_b] {
                    continue;
                }
                let needs_recompute = candidates[other_b].is_some_and(|other_hit| {
                    other_hit.victim == victim_idx
                        && (destroyed || !self.ships[victim_idx].pod_intact(other_hit.target))
                });
                if needs_recompute {
                    candidates[other_b] = Self::earliest_hit_for_bolt(
                        &self.ships,
                        prev_states,
                        &cur_bases,
                        self.bolts[other_b].owner,
                        bolt_prevs[other_b],
                        self.bolts[other_b].pos,
                    );
                }
            }
        }

        let mut keep_idx = 0;
        self.bolts.retain(|bolt| {
            let keep = !spent[keep_idx] && bolt.ttl > 0;
            keep_idx += 1;
            keep
        });
    }

    fn apply_bolt_hit(&mut self, owner: usize, hit: BoltHit) -> bool {
        let victim_idx = hit.victim;
        let event_kind = match hit.target {
            HitTarget::Hidden(slot) => {
                let shock = self.ships[victim_idx].hull.hidden_pods[slot].shock_ticks;
                self.ships[victim_idx].hidden_alive[slot] = false;
                self.ships[victim_idx].shock_ticks =
                    (self.ships[victim_idx].shock_ticks + shock).min(24);
                EventKind::Absorb
            }
            HitTarget::Dish(slot) => {
                self.ships[victim_idx].dish_alive[slot] = false;
                self.ships[victim_idx].vital_lost += 1;
                EventKind::Vital
            }
            HitTarget::Output(slot) => {
                self.ships[victim_idx].output_alive[slot] = false;
                self.ships[victim_idx].vital_lost += 1;
                EventKind::Vital
            }
            HitTarget::Spine => {
                self.ships[victim_idx].core_hits += 1;
                EventKind::Core
            }
        };

        self.ships[victim_idx].last_attacker = Some((owner, self.tick));
        self.ships[owner].bout_hits += 1;
        match event_kind {
            EventKind::Absorb => {
                let credits = &mut self.ships[owner].absorb_credits[victim_idx];
                if *credits < MAX_ABSORB_CREDITS_PER_PAIR {
                    *credits += 1;
                    self.ships[owner].combat_points += ABSORB_POINTS;
                }
            }
            EventKind::Vital => {
                self.ships[owner].combat_points += VITAL_HIT_POINTS;
                self.ships[owner].lobotomies += 1;
            }
            EventKind::Core => {
                self.ships[owner].combat_points += VITAL_HIT_POINTS;
            }
            EventKind::Destroy => {}
        }
        self.emit_event(hit.hit_pos, event_kind, victim_idx);

        let lethal = self.ships[victim_idx].core_hits >= CORE_HITS_TO_KILL
            || self.ships[victim_idx].vital_lost >= VITAL_LOSSES_TO_KILL;
        if lethal {
            let pos = self.ships[victim_idx].pos;
            self.ships[victim_idx].destroyed_at = Some(self.tick);
            self.ships[owner].combat_points += KILL_POINTS;
            self.ships[owner].kills += 1;
            self.emit_event(pos, EventKind::Destroy, victim_idx);
        }
        lethal
    }

    fn spawn_new_bolts(&mut self) {
        for owner in 0..self.ships.len() {
            let ship = &self.ships[owner];
            if !ship.is_alive() || ship.last_controls[3] <= 0.0 || ship.cooldown > 0 {
                continue;
            }
            let backup = ship.forward_backup();
            if !ship.output_alive[3] && backup == 0.0 {
                continue;
            }
            let (bolt_speed, cooldown) = if ship.output_alive[3] {
                (BOLT_SPEED, FIRE_COOLDOWN)
            } else {
                (
                    BOLT_SPEED * (0.55 + 0.35 * backup),
                    (FIRE_COOLDOWN as f32 * (2.5 - backup)).round() as u32,
                )
            };
            let basis = ship.basis();
            let muzzle = basis.local_to_world(ship.pos, MUZZLE_LOCAL);
            self.next_bolt_id += 1;
            self.bolts.push(Bolt {
                id: self.next_bolt_id,
                owner,
                pos: muzzle,
                vel: basis.forward * bolt_speed,
                ttl: BOLT_TTL,
            });
            self.ships[owner].cooldown = cooldown;
        }
    }

    fn shrink_and_rim_burn(&mut self) {
        let Phase::Bout { played, length } = &mut self.phase else {
            return;
        };
        *played += 1;
        let fraction = *played as f32 / *length as f32;
        self.current_radius =
            ARENA_START_RADIUS - (ARENA_START_RADIUS - ARENA_END_RADIUS) * fraction;

        let mut rim_deaths = Vec::new();
        for i in 0..self.ships.len() {
            if !self.ships[i].is_alive() || self.ships[i].rim_burn < RIM_BURN_TICKS {
                continue;
            }
            self.ships[i].rim_burn = 0;
            self.ships[i].core_hits += 1;
            let pos = self.ships[i].pos;
            self.emit_event(pos, EventKind::Core, i);
            if self.ships[i].core_hits >= CORE_HITS_TO_KILL {
                self.ships[i].destroyed_at = Some(self.tick);
                self.emit_event(pos, EventKind::Destroy, i);
                rim_deaths.push(i);
            }
        }

        for victim in rim_deaths {
            if let Some((attacker, hit_tick)) = self.ships[victim].last_attacker
                && self.tick - hit_tick <= CREDIT_TICKS
                && self.ships[attacker].is_alive()
            {
                self.ships[attacker].combat_points += KILL_POINTS;
                self.ships[attacker].kills += 1;
            }
        }
    }

    fn settle_bout(&mut self) {
        let Phase::Bout { played, length } = self.phase else {
            return;
        };
        let mut alive_count = 0_usize;
        let mut sole_survivor = None;
        for (i, ship) in self.ships.iter_mut().enumerate() {
            if ship.is_alive() {
                ship.ticks_alive += 1;
                alive_count += 1;
                sole_survivor = Some(i);
            }
        }
        if alive_count > 1 && played < length {
            return;
        }

        self.bolts.clear();
        for (i, ship) in self.ships.iter_mut().enumerate() {
            if alive_count == 1 && sole_survivor == Some(i) {
                ship.survival_banked += SURVIVAL_POINTS;
                if ship.bout_hits > 0 {
                    ship.wins += 1;
                }
            } else {
                ship.survival_banked += SURVIVAL_POINTS * (ship.ticks_alive as f32 / length as f32);
            }
        }
        self.bouts += 1;
        self.phase = Phase::Break { played: 0 };
    }
}

impl World for Nebula {
    const NAME: &'static str = "brains";
    const SIDES: &'static [Side] = &[Side {
        name: "brains",
        actors: DEFAULT_SHIPS,
        senses: SENSE_COUNT,
        radius: 12.0,
        tally: "Lobotomies",
        tally_column: "Lobs",
    }];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = [f32; SENSE_COUNT];
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], _size: Vec2, seed: u64) -> Self {
        let mut nebula = Self {
            ships: Vec::new(),
            bolts: Vec::new(),
            events: Vec::new(),
            tick: 0,
            current_radius: ARENA_START_RADIUS,
            phase: Phase::Bout {
                played: 0,
                length: BOUT_TICKS,
            },
            bouts: 0,
            new_bout_pending: false,
            next_hull_revision: 0,
            next_bolt_id: 0,
            next_event_id: 0,
            rng: StdRng::seed_from_u64(seed),
        };
        nebula.reset(counts);
        nebula
    }

    fn reset(&mut self, counts: &[usize]) {
        let count = counts[0];
        self.ships.truncate(count);
        for ship in &mut self.ships {
            ship.reset_round_totals();
        }
        while self.ships.len() < count {
            self.next_hull_revision += 1;
            self.ships.push(Ship::new(
                BrainHull::baseline(),
                self.next_hull_revision,
                count,
            ));
        }
        self.bolts.clear();
        self.events.clear();
        self.tick = 0;
        self.bouts = 0;
        self.start_bout(BOUT_TICKS);
    }

    fn sync_brains(&mut self, brains: &[&Network<f32>]) {
        assert_eq!(
            brains.len(),
            self.ships.len(),
            "sync_brains count {} does not match ship count {}",
            brains.len(),
            self.ships.len()
        );
        for (ship, &network) in self.ships.iter_mut().zip(brains) {
            let new_hull = BrainHull::from_network(network);
            if new_hull.structural_key() != ship.hull.structural_key() {
                self.next_hull_revision += 1;
                ship.hull_revision = self.next_hull_revision;
                ship.dish_alive = std::array::from_fn(|d| new_hull.dish_mounted(d));
                ship.hidden_alive = vec![true; new_hull.hidden_pods.len()];
            }
            ship.hull = new_hull;
        }
    }

    fn reset_brains(&self) -> bool {
        self.new_bout_pending
    }

    fn begin_tick(&mut self) {
        if matches!(self.phase, Phase::Break { .. }) {
            for ship in &mut self.ships {
                ship.last_senses = [0.0; SENSE_COUNT];
            }
            return;
        }
        let raw_all: Vec<[f32; SENSE_COUNT]> = (0..self.ships.len())
            .map(|i| {
                if self.ships[i].is_alive() {
                    self.compute_raw_senses(i)
                } else {
                    [0.0; SENSE_COUNT]
                }
            })
            .collect();

        for (ship, raw) in self.ships.iter_mut().zip(raw_all) {
            if !ship.is_alive() {
                ship.last_senses = [0.0; SENSE_COUNT];
                continue;
            }
            let echo_decay = ship
                .hull
                .active_echo_decay(&ship.output_alive, &ship.hidden_alive);
            let mut masked = [0.0_f32; SENSE_COUNT];
            let dish_ranges: [std::ops::Range<usize>; DISH_COUNT] = [0..3, 3..6, 6..9, 9..11];
            for (d, range) in dish_ranges.into_iter().enumerate() {
                if ship.dish_alive[d] {
                    for (offset, idx) in range.enumerate() {
                        masked[idx] = raw[idx];
                        ship.echo_cache[d][offset] = raw[idx];
                    }
                } else if let Some(decay) = echo_decay {
                    for (offset, idx) in range.enumerate() {
                        ship.echo_cache[d][offset] *= decay;
                        masked[idx] = ship.echo_cache[d][offset];
                    }
                } else {
                    ship.echo_cache[d] = [0.0; 3];
                }
            }
            masked[11] = 1.0;
            ship.last_senses = masked;
        }
    }

    fn senses(&self, actor: usize) -> [f32; SENSE_COUNT] {
        self.ships[actor].last_senses
    }

    fn advance(&mut self, controls: &[[f32; CONTROL_COUNT]]) {
        assert_eq!(controls.len(), self.ships.len());
        self.tick += 1;
        self.new_bout_pending = false;

        if let Phase::Break { played } = &mut self.phase {
            *played += 1;
            if *played == BREAK_TICKS {
                let left = ROUND_TICKS.saturating_sub(self.tick);
                if left >= MIN_BOUT_TICKS + BREAK_TICKS {
                    self.start_bout(BOUT_TICKS.min(left - BREAK_TICKS));
                }
            }
            self.events
                .retain(|ev| self.tick.saturating_sub(ev.tick) <= BREAK_TICKS);
            return;
        }

        let prev_states: Vec<(Vec3, ShipBasis)> =
            self.ships.iter().map(|s| (s.pos, s.basis())).collect();
        self.drive_ships(controls);
        self.bounce_ships();
        self.sweep_existing_bolts(&prev_states);
        self.spawn_new_bolts();
        self.shrink_and_rim_burn();
        self.settle_bout();
        self.events
            .retain(|ev| self.tick.saturating_sub(ev.tick) <= BREAK_TICKS);
    }

    fn score(&self, actor: usize) -> i32 {
        let divisor = (self.bouts + u32::from(matches!(self.phase, Phase::Bout { .. }))).max(1);
        (self.ships[actor].total_points() / divisor as f32).round() as i32
    }

    fn position(&self, actor: usize) -> Vec2 {
        let pos = self.ships[actor].pos;
        WORLD_SIZE / 2.0 + Vec2::new(pos.x, -pos.z)
    }

    fn tally_of(&self, actor: usize) -> u32 {
        self.ships[actor].lobotomies
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brains::topology::{JumperLink, SourcePod, jumper_effectiveness};
    use crate::game::Game;
    use fluffy_penguin::genetic_algorithm::Population;

    const IDLE: [f32; CONTROL_COUNT] = [0.0; CONTROL_COUNT];

    fn two_ship_nebula(seed: u64) -> Nebula {
        let mut n = Nebula::new(&[2], WORLD_SIZE, seed);
        n.ships[0].pos = Vec3::new(0.0, 0.0, 40.0);
        n.ships[0].yaw = 0.0;
        n.ships[0].pitch = 0.0;
        n.ships[0].bank = 0.0;
        n.ships[0].vel = Vec3::ZERO;
        n.ships[1].pos = Vec3::new(0.0, 0.0, -40.0);
        n.ships[1].yaw = std::f32::consts::PI;
        n.ships[1].pitch = 0.0;
        n.ships[1].bank = 0.0;
        n.ships[1].vel = Vec3::ZERO;
        n
    }

    #[test]
    fn scalar_basis_is_right_handed_and_matches_render_quat() {
        for &(yaw, pitch, bank) in &[
            (0.0, 0.0, 0.0),
            (0.7, 0.4, 0.25),
            (2.4, -0.8, -0.35),
            (5.1, 1.0, 0.45),
        ] {
            let b = ShipBasis::banked(yaw, pitch, bank);
            assert!((vec_len(b.right) - 1.0).abs() < 1e-5);
            assert!((vec_len(b.up) - 1.0).abs() < 1e-5);
            assert!((vec_len(b.forward) - 1.0).abs() < 1e-5);
            assert!(b.right.dot(b.up).abs() < 1e-5);
            assert!(b.right.dot(b.forward).abs() < 1e-5);
            assert!(b.up.dot(b.forward).abs() < 1e-5);
            assert!((b.right.cross(b.up) - (-b.forward)).length() < 1e-5);

            let q = b.render_quat();
            let origin = Vec3::new(10.0, -5.0, 22.0);
            let port_dish = DISH_POSITIONS[0];
            let physics_pos = b.local_to_world(origin, port_dish);
            let drawn_pos = origin + q * port_dish;
            assert!((physics_pos - drawn_pos).length() < 1e-4);
        }

        let banking_right = ShipBasis::banked(0.0, 0.0, 0.3);
        assert!(banking_right.right.y < 0.0);
    }

    #[test]
    fn sense_signs_distinguish_directions_lead_rim_and_threats() {
        let mut n = two_ship_nebula(1);
        n.ships[0].pos = Vec3::new(0.0, 0.0, 150.0);
        n.ships[0].yaw = 0.0;
        n.ships[0].pitch = 0.0;
        n.ships[1].pos = Vec3::new(30.0, 20.0, 50.0);
        n.ships[1].vel = Vec3::new(2.0, 0.0, 0.0);
        n.begin_tick();
        let s = n.senses(0);
        assert!(
            s[0] > 0.0 && s[1] > 0.0 && s[2] > 0.0,
            "target senses {s:?}"
        );
        assert!(
            s[8] > 0.4,
            "facing center from +Z rim gives positive forward center {s:?}"
        );
        assert_eq!(s[11], 1.0);

        n.ships[0].yaw = std::f32::consts::PI;
        n.begin_tick();
        let outward = n.senses(0);
        assert!(
            outward[8] < -0.4,
            "facing outward from +Z rim gives negative {outward:?}"
        );

        n.ships[0].yaw = 0.0;
        n.ships[0].pos = Vec3::ZERO;
        n.ships[0].vel = Vec3::ZERO;
        n.bolts.push(Bolt {
            id: 1,
            owner: 1,
            pos: Vec3::new(10.0, 5.0, -60.0),
            vel: Vec3::new(-1.0, -0.5, 7.5),
            ttl: 20,
        });
        n.begin_tick();
        let threat = n.senses(0);
        assert!(
            threat[3] > 0.0 && threat[4] > 0.0 && threat[5] > 0.0,
            "{threat:?}"
        );
    }

    #[test]
    fn stationary_spinning_ship_suffers_no_false_spine_hit_and_point_blank_hits_at_zero() {
        let mut n = two_ship_nebula(2);
        n.ships[1].pos = Vec3::ZERO;
        n.ships[1].yaw = 0.0;
        n.bolts.push(Bolt {
            id: 1,
            owner: 0,
            pos: Vec3::new(CORE_RADIUS + BOLT_RADIUS + 0.05, 0.0, -2.0),
            vel: Vec3::new(0.0, 0.0, 4.0),
            ttl: 10,
        });
        n.ships[1].dish_alive = [false; DISH_COUNT];
        n.ships[1].output_alive = [false; CONTROL_COUNT];
        n.advance(&[IDLE, [1.0, 0.0, 0.0, 0.0]]);
        assert_eq!(n.ships[1].core_hits, 0);

        assert_eq!(
            sweep_segment_sphere(Vec3::new(0.5, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0), 1.0),
            Some(0.0)
        );
    }

    #[test]
    fn newborn_bolts_do_not_hit_on_birth_tick_and_ignore_owner() {
        let mut n = two_ship_nebula(3);
        n.ships[0].pos = Vec3::ZERO;
        n.ships[0].yaw = 0.0;
        n.ships[1].pos = Vec3::new(0.0, 0.0, -32.0);
        n.advance(&[[0.0, 0.0, 0.0, 1.0], IDLE]);
        assert_eq!(n.bolts.len(), 1);
        assert_eq!(n.ships[0].bout_hits, 0);
        assert_eq!(n.ships[1].core_hits, 0);
        assert_eq!(n.ships[1].vital_lost, 0);
    }

    #[test]
    fn chronological_bolt_resolution_is_invariant_to_storage_order() {
        let run_with_order = |reverse: bool| -> (u32, u32) {
            let mut n = Nebula::new(&[3], WORLD_SIZE, 10);
            n.ships[0].pos = Vec3::new(-80.0, 0.0, 0.0);
            n.ships[1].pos = Vec3::new(80.0, 0.0, 0.0);
            n.ships[2].pos = Vec3::ZERO;
            n.ships[2].dish_alive = [false; DISH_COUNT];
            n.ships[2].output_alive = [false; CONTROL_COUNT];
            n.ships[2].core_hits = 1;

            let early_bolt = Bolt {
                id: 1,
                owner: 0,
                pos: Vec3::new(-6.0, 0.0, 0.0),
                vel: Vec3::new(10.0, 0.0, 0.0),
                ttl: 10,
            };
            let late_bolt = Bolt {
                id: 2,
                owner: 1,
                pos: Vec3::new(11.0, 0.0, 0.0),
                vel: Vec3::new(-10.0, 0.0, 0.0),
                ttl: 10,
            };
            if reverse {
                n.bolts.push(late_bolt);
                n.bolts.push(early_bolt);
            } else {
                n.bolts.push(early_bolt);
                n.bolts.push(late_bolt);
            }
            n.advance(&[IDLE, IDLE, IDLE]);
            (n.ships[0].kills, n.ships[1].kills)
        };

        assert_eq!(run_with_order(false), (1, 0));
        assert_eq!(run_with_order(true), (1, 0));

        let r = CORE_RADIUS + BOLT_RADIUS;
        let graze_t = sweep_segment_sphere(Vec3::new(r, 0.0, -7.25), Vec3::new(r, 0.0, 0.25), r);
        assert!(
            graze_t.is_some_and(|t| (t - 7.25 / 7.5).abs() < 1e-4),
            "exact tangent graze must hit: {graze_t:?}"
        );

        let run_passthrough_pod = |reverse: bool| -> (bool, u8, usize) {
            let mut n = Nebula::new(&[3], WORLD_SIZE, 11);
            n.ships[0].pos = Vec3::new(-90.0, 0.0, 0.0);
            n.ships[1].pos = Vec3::new(90.0, 0.0, 0.0);
            let armored = BrainHull::synthetic(56, [12, 12, 12, 8], &[1.0], Vec::new(), Vec::new());
            n.set_hull_for_test(2, armored);
            n.ships[2].pos = Vec3::ZERO;
            n.ships[2].yaw = 0.0;
            n.ships[2].dish_alive = [false; DISH_COUNT];
            n.ships[2].output_alive = [false; CONTROL_COUNT];
            let pod_pos = n.ships[2].hull.hidden_pods[0].local_pos;
            let dir = unit_or_zero(-pod_pos);
            let b_early = Bolt {
                id: 1,
                owner: 0,
                pos: pod_pos - dir * 4.0,
                vel: dir * 6.0,
                ttl: 10,
            };
            let b_late = Bolt {
                id: 2,
                owner: 1,
                pos: pod_pos - dir * 8.0,
                vel: dir * 15.0,
                ttl: 10,
            };
            if reverse {
                n.bolts.push(b_late);
                n.bolts.push(b_early);
            } else {
                n.bolts.push(b_early);
                n.bolts.push(b_late);
            }
            n.advance(&[IDLE, IDLE, IDLE]);
            (
                n.ships[2].hidden_alive[0],
                n.ships[2].core_hits,
                n.bolts.len(),
            )
        };
        assert_eq!(run_passthrough_pod(false), (false, 1, 0));
        assert_eq!(run_passthrough_pod(true), (false, 1, 0));

        let run_retarget_second_ship = |reverse: bool| -> (bool, u8, usize) {
            let mut n = Nebula::new(&[4], WORLD_SIZE, 12);
            n.ships[0].pos = Vec3::new(-120.0, 0.0, 0.0);
            n.ships[1].pos = Vec3::new(120.0, 0.0, 0.0);
            n.ships[2].pos = Vec3::ZERO;
            n.ships[2].dish_alive = [false; DISH_COUNT];
            n.ships[2].output_alive = [false; CONTROL_COUNT];
            n.ships[2].core_hits = 1;
            n.ships[3].pos = Vec3::new(-34.0, 0.0, 0.0);
            n.ships[3].dish_alive = [false; DISH_COUNT];
            n.ships[3].output_alive = [false; CONTROL_COUNT];
            let killer = Bolt {
                id: 1,
                owner: 0,
                pos: Vec3::new(-4.7, 0.0, 0.0),
                vel: Vec3::new(10.0, 0.0, 0.0),
                ttl: 10,
            };
            let passer = Bolt {
                id: 2,
                owner: 1,
                pos: Vec3::new(16.0, 0.0, 0.0),
                vel: Vec3::new(-50.0, 0.0, 0.0),
                ttl: 10,
            };
            if reverse {
                n.bolts.push(passer);
                n.bolts.push(killer);
            } else {
                n.bolts.push(killer);
                n.bolts.push(passer);
            }
            n.advance(&[IDLE, IDLE, IDLE, IDLE]);
            (n.ships[2].is_alive(), n.ships[3].core_hits, n.bolts.len())
        };
        assert_eq!(run_retarget_second_ship(false), (false, 1, 0));
        assert_eq!(run_retarget_second_ship(true), (false, 1, 0));
    }

    #[test]
    fn sensor_lobotomy_zeroes_senses_keeps_bias_and_recurrent_gyros_preserve_echo() {
        let mut n = two_ship_nebula(5);
        n.ships[0].pos = Vec3::new(0.0, 0.0, 50.0);
        n.ships[1].pos = Vec3::new(20.0, 0.0, -20.0);
        n.begin_tick();
        let intact = n.senses(0);
        assert!(intact[0] > 0.0 && intact[2] > 0.0);

        n.ships[0].dish_alive[0] = false;
        n.begin_tick();
        let blind = n.senses(0);
        assert_eq!(&blind[0..3], &[0.0, 0.0, 0.0]);
        assert_eq!(blind[11], 1.0);

        let hull_with_gyro = BrainHull::synthetic(
            54,
            [12, 12, 12, 8],
            &[1.0],
            Vec::new(),
            vec![JumperLink {
                source: SourcePod::Hidden(0),
                strength: jumper_effectiveness(0.8),
                weight: 0.8,
            }],
        );
        n.set_hull_for_test(0, hull_with_gyro);
        n.begin_tick();
        let before_hit = n.senses(0);
        n.ships[0].dish_alive[0] = false;
        n.begin_tick();
        let echo1 = n.senses(0);
        n.begin_tick();
        let echo2 = n.senses(0);
        assert!(echo1[0] > 0.0 && echo1[0] < before_hit[0]);
        assert!(echo2[0] > 0.0 && echo2[0] < echo1[0]);
        assert_eq!(echo2[11], 1.0);

        n.ships[0].dish_alive[3] = false;
        n.begin_tick();
        assert_eq!(n.senses(0)[11], 1.0);
    }

    #[test]
    fn output_lobotomy_degrades_actuators_and_forward_jumpers_restore_capped_backup() {
        let mut n = two_ship_nebula(6);
        n.ships[0].output_alive[3] = false;
        assert!(n.ships[0].cannon_jammed());
        n.begin_tick();
        assert_eq!(n.senses(0)[10], -1.0);
        n.advance(&[[0.0, 0.0, 0.0, 1.0], IDLE]);
        assert!(n.bolts.is_empty());

        let backup_hull = BrainHull::synthetic(
            56,
            [12, 12, 12, 8],
            &[1.0, 1.0],
            vec![
                JumperLink {
                    source: SourcePod::Hidden(0),
                    strength: jumper_effectiveness(0.6),
                    weight: 0.6,
                },
                JumperLink {
                    source: SourcePod::Hidden(1),
                    strength: jumper_effectiveness(0.6),
                    weight: 0.6,
                },
            ],
            Vec::new(),
        );
        n.set_hull_for_test(0, backup_hull);
        n.ships[0].output_alive[3] = false;
        assert!(!n.ships[0].cannon_jammed());
        n.advance(&[[0.0, 0.0, 0.0, 1.0], IDLE]);
        assert_eq!(n.bolts.len(), 1);
        assert!(vec_len(n.bolts[0].vel) < BOLT_SPEED);
        assert!(n.ships[0].cooldown > FIRE_COOLDOWN);
    }

    #[test]
    fn hidden_pod_absorb_caps_points_shocks_defender_and_blocks_vital_loss() {
        let mut n = two_ship_nebula(7);
        let armored = BrainHull::synthetic(
            64,
            [12, 12, 12, 8],
            &[1.0, 1.0, 1.0, 1.0],
            Vec::new(),
            Vec::new(),
        );
        n.set_hull_for_test(1, armored);
        n.ships[1].pos = Vec3::ZERO;
        n.ships[1].yaw = 0.0;
        let pod_positions: Vec<Vec3> = n.ships[1]
            .hull
            .hidden_pods
            .iter()
            .map(|p| p.local_pos)
            .collect();
        for (idx, pos) in pod_positions.into_iter().take(3).enumerate() {
            let dir = unit_or_zero(-pos);
            n.bolts.push(Bolt {
                id: idx as u64 + 1,
                owner: 0,
                pos: pos - dir * 2.0,
                vel: dir * 6.0,
                ttl: 5,
            });
            n.advance(&[IDLE, IDLE]);
        }
        assert_eq!(n.ships[0].lobotomies, 0);
        assert_eq!(n.ships[0].combat_points, 2.0 * ABSORB_POINTS);
        assert_eq!(n.ships[1].vital_lost, 0);
        assert_eq!(n.ships[1].core_hits, 0);
        assert!(n.ships[1].shock_ticks > 0);
    }

    #[test]
    fn simultaneous_rim_deaths_are_order_independent_and_respect_credit_window() {
        let mut n = two_ship_nebula(8);
        n.ships[0].pos = Vec3::new(ARENA_START_RADIUS + 10.0, 0.0, 0.0);
        n.ships[1].pos = Vec3::new(-(ARENA_START_RADIUS + 10.0), 0.0, 0.0);
        n.ships[0].core_hits = 1;
        n.ships[1].core_hits = 1;
        n.ships[0].rim_burn = RIM_BURN_TICKS - 1;
        n.ships[1].rim_burn = RIM_BURN_TICKS - 1;
        n.ships[0].last_attacker = Some((1, 0));
        n.ships[1].last_attacker = Some((0, 0));
        n.advance(&[IDLE, IDLE]);
        assert!(!n.ships[0].is_alive() && !n.ships[1].is_alive());
        assert_eq!((n.ships[0].kills, n.ships[1].kills), (0, 0));

        let mut live_credit = two_ship_nebula(81);
        live_credit.ships[0].pos = Vec3::ZERO;
        live_credit.ships[1].pos = Vec3::new(ARENA_START_RADIUS + 10.0, 0.0, 0.0);
        live_credit.ships[1].core_hits = 1;
        live_credit.ships[1].rim_burn = RIM_BURN_TICKS - 1;
        live_credit.ships[1].last_attacker = Some((0, 0));
        live_credit.advance(&[IDLE, IDLE]);
        assert!(!live_credit.ships[1].is_alive());
        assert_eq!(live_credit.ships[0].kills, 1);

        let mut expired = two_ship_nebula(82);
        expired.tick = CREDIT_TICKS + 1;
        expired.ships[0].pos = Vec3::ZERO;
        expired.ships[1].pos = Vec3::new(ARENA_START_RADIUS + 10.0, 0.0, 0.0);
        expired.ships[1].core_hits = 1;
        expired.ships[1].rim_burn = RIM_BURN_TICKS - 1;
        expired.ships[1].last_attacker = Some((0, 0));
        expired.advance(&[IDLE, IDLE]);
        assert!(!expired.ships[1].is_alive());
        assert_eq!(expired.ships[0].kills, 0);
    }

    #[test]
    fn bout_settlement_sole_survivor_gating_timeout_and_reset_work_cleanly() {
        let mut n = two_ship_nebula(9);
        n.ships[1].destroyed_at = Some(1);
        n.advance(&[IDLE, IDLE]);
        assert!(matches!(n.phase, Phase::Break { played: 0 }));
        assert_eq!(n.ships[0].wins, 0);
        assert_eq!(n.score(0), SURVIVAL_POINTS as i32);

        let mut n2 = two_ship_nebula(9);
        n2.ships[0].bout_hits = 1;
        n2.ships[1].destroyed_at = Some(1);
        n2.advance(&[IDLE, IDLE]);
        assert_eq!(n2.ships[0].wins, 1);
        assert_eq!(n2.score(0), (SURVIVAL_POINTS + LAST_STANDING_POINTS) as i32);

        let mut n3 = two_ship_nebula(9);
        for _ in 0..BOUT_TICKS {
            n3.begin_tick();
            n3.advance(&[IDLE, IDLE]);
        }
        assert!(matches!(n3.phase, Phase::Break { played: 0 }));
        assert!((n3.current_radius - ARENA_END_RADIUS).abs() < 1e-4);
        assert_eq!(n3.ships[0].wins, 0);
        assert_eq!(n3.ships[1].wins, 0);
        for _ in 0..BREAK_TICKS {
            n3.begin_tick();
            assert_eq!(n3.senses(0), [0.0; SENSE_COUNT]);
            n3.advance(&[IDLE, IDLE]);
        }
        assert!(matches!(n3.phase, Phase::Bout { played: 0, .. }));
        assert_eq!(n3.current_radius, ARENA_START_RADIUS);
        assert_eq!(n3.ships[0].ticks_alive, 0);
        assert!(n3.reset_brains());
    }

    #[test]
    fn same_seed_and_controls_play_identical_round_and_sizes_two_and_hundred_work() {
        let play = |count: usize, seed: u64| -> (Vec<i32>, Vec<u32>, u32) {
            let mut n = Nebula::new(&[count], WORLD_SIZE, seed);
            let mut controls = vec![[0.0; CONTROL_COUNT]; count];
            for t in 0..ROUND_TICKS {
                n.begin_tick();
                for (i, c) in controls.iter_mut().enumerate() {
                    let s = n.senses(i);
                    *c = [
                        s[0] * 3.0,
                        s[1] * 3.0,
                        0.8,
                        if t % 17 == i as u32 % 17 { 1.0 } else { -1.0 },
                    ];
                }
                n.advance(&controls);
            }
            assert!(matches!(n.phase, Phase::Break { .. }));
            let scores = (0..count).map(|i| n.score(i)).collect();
            let tallies = (0..count).map(|i| n.tally_of(i)).collect();
            (scores, tallies, n.bouts)
        };

        assert_eq!(play(8, 42), play(8, 42));
        let (_, _, bouts_two) = play(2, 43);
        assert!(bouts_two >= 1);

        let mut hundred = Nebula::new(&[100], WORLD_SIZE, 44);
        let idle = vec![IDLE; 100];
        for _ in 0..10 {
            hundred.begin_tick();
            hundred.advance(&idle);
        }
        assert_eq!(hundred.ships.len(), 100);
    }

    #[test]
    fn reset_preserves_hull_revisions_and_game_syncs_monotonically() {
        let mut game = Game::<Nebula>::start(&[6], WORLD_SIZE, 12);
        let rev_before: Vec<u64> = game.world.ships.iter().map(|s| s.hull_revision).collect();
        game.play_tick();
        let rev_after_weights: Vec<u64> =
            game.world.ships.iter().map(|s| s.hull_revision).collect();
        assert_eq!(rev_before, rev_after_weights);

        let mut pop = Population::with_seed(6, SENSE_COUNT, CONTROL_COUNT, 77);
        for _ in 0..20 {
            for (i, s) in pop.species_mut().iter_mut().enumerate() {
                s.fitness = i as f32;
            }
            pop.evolve();
        }
        game.adopt(vec![pop]).unwrap();
        let rev_after_evolve: Vec<u64> = game.world.ships.iter().map(|s| s.hull_revision).collect();
        assert!(
            rev_after_evolve
                .iter()
                .zip(&rev_before)
                .any(|(after, before)| after > before)
        );
    }
}
