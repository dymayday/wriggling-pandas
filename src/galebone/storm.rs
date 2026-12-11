use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

use bevy::math::{Quat, Vec2, Vec3, ops};
use fluffy_penguin::cge::Network;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::galebone::blueprint::{
    BASE_REF_HEIGHT, CONTROL_COUNT, MAX_TIERS, SENSE_COUNT, TIER_HEIGHT, TowerBlueprint,
};
use crate::game::EVOLVE_INTERVAL;
use crate::world::{Side, WORLD_SIZE, World};

pub const DEFAULT_TOWERS: usize = 24;
pub const BOUT_ACTIVE_TICKS: u32 = 1_200;
pub const BOUT_BREAK_TICKS: u32 = 50;
pub const BOUT_TOTAL_TICKS: u32 = BOUT_ACTIVE_TICKS + BOUT_BREAK_TICKS;
pub const BOUT_COUNT: u32 = 4;
pub const DT: f32 = 1.0 / 90.0;
pub const MAX_LEAN_RAD: f32 = 0.28;
pub const TMD_STROKE: f32 = 0.22;
pub const MAX_EVENTS: usize = 128;

pub const DRAG_COEFF: f32 = 6.0;
pub const VORTEX_COEFF: f32 = 0.62;
pub const WHIP_COEFF: f32 = 0.85;
pub const GRAV_LEAN_COEFF: f32 = 135.0;
pub const P_DELTA_COEFF: f32 = 42.0;
pub const YIELD_COEFF: f32 = 3_250.0;
pub const HARVEST_SCALE: f32 = 1.5;
pub const SHEAR_PENALTY_PER_CROWN_SQ: f32 = 450.0;

const LEAN_SLEW_RATE: f32 = 1.15;
const FEATHER_SLEW_RATE: f32 = 4.5;
const FATIGUE_LIMIT: f32 = 0.055;
const INSTANT_FRACTURE_STRESS: f32 = 1.45;
const FATIGUE_RECOVERY_RATE: f32 = 0.45;
const PRECURSOR_TICKS: u32 = 45;

const STACK_LAYOUT: [(f32, f32, f32, f32); DEFAULT_TOWERS] = [
    (0.0, 48.0, 11.5, 13.5),
    (-44.0, 32.0, 13.0, 12.8),
    (46.0, 26.0, 10.5, 12.6),
    (-86.0, 22.0, 12.2, 11.8),
    (-22.0, 4.0, 9.8, 11.2),
    (24.0, -4.0, 11.0, 11.5),
    (88.0, 14.0, 10.2, 11.8),
    (-124.0, -6.0, 14.2, 12.0),
    (-64.0, -24.0, 11.4, 11.0),
    (-6.0, -40.0, 13.5, 11.6),
    (58.0, -34.0, 9.4, 11.2),
    (118.0, -20.0, 12.8, 12.2),
    (-154.0, -46.0, 15.0, 12.4),
    (-102.0, -62.0, 10.6, 11.4),
    (-46.0, -76.0, 12.4, 11.2),
    (14.0, -84.0, 10.8, 11.0),
    (78.0, -74.0, 13.8, 11.8),
    (140.0, -60.0, 11.2, 12.2),
    (-142.0, -112.0, 16.0, 12.6),
    (-84.0, -124.0, 12.0, 11.5),
    (-24.0, -134.0, 14.5, 11.8),
    (42.0, -128.0, 11.6, 11.4),
    (106.0, -116.0, 15.4, 12.4),
    (160.0, -104.0, 13.2, 12.8),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeaStackPose {
    pub pos: Vec2,
    pub plinth_y: f32,
    pub rock_radius: f32,
    pub variant: usize,
}

pub fn sea_stack_pose(slot: usize) -> SeaStackPose {
    if let Some(&(x, z, plinth_y, rock_radius)) = STACK_LAYOUT.get(slot) {
        SeaStackPose {
            pos: Vec2::new(x, z),
            plinth_y,
            rock_radius,
            variant: slot % 4,
        }
    } else {
        let extra = (slot - DEFAULT_TOWERS) as f32;
        let angle = extra * 2.399_963_1;
        let radius = 195.0 + 18.0 * ops::sqrt(extra + 1.0);
        let (s, c) = ops::sin_cos(angle);
        SeaStackPose {
            pos: Vec2::new(radius * c, -40.0 + radius * s * 0.72),
            plinth_y: 9.0 + (slot % 5) as f32 * 1.4,
            rock_radius: 11.5,
            variant: slot % 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TierWorldPose {
    pub bottom_pos: Vec3,
    pub top_pos: Vec3,
    pub center_pos: Vec3,
    pub radius_bottom: f32,
    pub radius_top: f32,
    pub twist_rad: f32,
    pub tilt_quat: Quat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StormState {
    pub bout: u8,
    pub bout_tick: u32,
    pub in_break: bool,
    pub wind_vec: Vec2,
    pub wind_speed: f32,
    pub wind_azimuth: f32,
    pub gust_factor: f32,
    pub baro_precursor: f32,
    pub vortex_intensity: f32,
    pub category: u8,
    pub lightning_flash: f32,
}

impl Default for StormState {
    fn default() -> Self {
        Self {
            bout: 0,
            bout_tick: 0,
            in_break: false,
            wind_vec: Vec2::new(0.6, 0.0),
            wind_speed: 0.6,
            wind_azimuth: 0.0,
            gust_factor: 0.0,
            baro_precursor: 0.0,
            vortex_intensity: 0.22,
            category: 3,
            lightning_flash: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FractureEvent {
    pub id: u64,
    pub tick: u32,
    pub tower: usize,
    pub tier: usize,
    pub severed_tiers: usize,
    pub world_pos: Vec3,
    pub launch_vel: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tower {
    pub blueprint: TowerBlueprint,
    pub blueprint_revision: u64,
    pub intact_tiers: usize,
    pub lean: Vec2,
    pub sway: Vec2,
    pub sway_vel: Vec2,
    pub feather: f32,
    pub tmd_pos: f32,
    pub tmd_vel: f32,
    pub vortex_phase: f32,
    pub last_controls: [f32; CONTROL_COUNT],
    pub tier_stress: [f32; MAX_TIERS],
    pub tier_fatigue: [f32; MAX_TIERS],
    pub escrow_energy: [f32; MAX_TIERS],
    pub banked_energy: f32,
    pub shear_penalty: f32,
    pub fractures: u32,
}

impl Tower {
    pub fn from_blueprint(blueprint: TowerBlueprint) -> Self {
        let intact_tiers = blueprint.tiers.len();
        Self {
            blueprint,
            blueprint_revision: 0,
            intact_tiers,
            lean: Vec2::ZERO,
            sway: Vec2::ZERO,
            sway_vel: Vec2::ZERO,
            feather: 0.0,
            tmd_pos: 0.0,
            tmd_vel: 0.0,
            vortex_phase: 0.0,
            last_controls: [0.0; CONTROL_COUNT],
            tier_stress: [0.0; MAX_TIERS],
            tier_fatigue: [0.0; MAX_TIERS],
            escrow_energy: [0.0; MAX_TIERS],
            banked_energy: 0.0,
            shear_penalty: 0.0,
            fractures: 0,
        }
    }

    fn reset_for_bout(&mut self) {
        self.intact_tiers = self.blueprint.tiers.len();
        self.lean = Vec2::ZERO;
        self.sway = Vec2::ZERO;
        self.sway_vel = Vec2::ZERO;
        self.feather = 0.0;
        self.tmd_pos = 0.0;
        self.tmd_vel = 0.0;
        self.vortex_phase = 0.0;
        self.last_controls = [0.0; CONTROL_COUNT];
        self.tier_stress = [0.0; MAX_TIERS];
        self.tier_fatigue = [0.0; MAX_TIERS];
        self.escrow_energy = [0.0; MAX_TIERS];
    }

    pub fn peak_stress(&self) -> f32 {
        self.tier_stress[..self.intact_tiers.min(MAX_TIERS)]
            .iter()
            .copied()
            .fold(0.0_f32, f32::max)
    }

    pub fn intact_height(&self) -> f32 {
        self.blueprint.intact_height(self.intact_tiers)
    }
}

pub fn tier_world_pose(stack: SeaStackPose, tower: &Tower, tier: usize) -> TierWorldPose {
    let bp = &tower.blueprint;
    let clamped = tier.min(bp.tiers.len().saturating_sub(1));
    let spec = &bp.tiers[clamped];
    let total_vis_h = bp.visual_total_height.max(1.0);
    let y0 = spec.visual_y_bottom;
    let y1 = y0 + spec.visual_height;
    let bend = |y: f32| -> Vec3 {
        let ratio = (y / total_vis_h).clamp(0.0, 1.0);
        let sway_factor = ops::powf(ratio, 0.6);
        let off = tower.lean * y + tower.sway * y * sway_factor;
        Vec3::new(stack.pos.x + off.x, stack.plinth_y + y, stack.pos.y + off.y)
    };
    let bottom_pos = bend(y0);
    let top_pos = bend(y1);
    let center_pos = bottom_pos.lerp(top_pos, 0.5);
    let seg = (top_pos - bottom_pos).normalize_or(Vec3::Y);
    let tilt_quat = Quat::from_rotation_arc(Vec3::Y, seg);
    let radius_bottom = spec.radius;
    let radius_top = bp
        .tiers
        .get(clamped + 1)
        .map_or(spec.radius * 0.92, |next| next.radius);
    let twist_rad = bp.twist_per_tier * (y0 / TIER_HEIGHT);
    TierWorldPose {
        bottom_pos,
        top_pos,
        center_pos,
        radius_bottom,
        radius_top,
        twist_rad,
        tilt_quat,
    }
}

pub fn crown_world_pos(stack: SeaStackPose, tower: &Tower) -> Vec3 {
    if tower.intact_tiers == 0 || tower.blueprint.tiers.is_empty() {
        Vec3::new(stack.pos.x, stack.plinth_y + 1.5, stack.pos.y)
    } else {
        tier_world_pose(stack, tower, tower.intact_tiers - 1).top_pos
    }
}

#[derive(Debug, Clone, Copy)]
struct GustWindow {
    start_tick: u32,
    duration: u32,
    boost: f32,
}

#[derive(Debug, Clone, Copy)]
struct BoutProfile {
    base_azimuth: f32,
    drift_amp: f32,
    drift_freq: f32,
    drift_phase: f32,
    reversal_rad: f32,
    reversal_center: f32,
    reversal_tau: f32,
    speed_start: f32,
    speed_end: f32,
    vortex_intensity: f32,
    gusts: [Option<GustWindow>; 3],
}

#[derive(Debug, Clone, Copy)]
struct RoundStormProfile {
    bouts: [BoutProfile; BOUT_COUNT as usize],
    vortex_phase_seed: f32,
}

impl RoundStormProfile {
    fn from_seed(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let az_0 = rng.random_range(0.0..TAU);
        let shift_1 = rng.random_range(105.0_f32.to_radians()..155.0_f32.to_radians());
        let az_1 = (az_0 + shift_1).rem_euclid(TAU);
        let shift_2 = rng.random_range(75.0_f32.to_radians()..135.0_f32.to_radians());
        let az_2 = (az_1 + shift_2).rem_euclid(TAU);
        let shift_3 = rng.random_range(65.0_f32.to_radians()..145.0_f32.to_radians());
        let az_3 = (az_2 + shift_3).rem_euclid(TAU);

        let rev_sign = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        let rev_mag = rng.random_range(175.0_f32.to_radians()..195.0_f32.to_radians());
        let rev_tau = rev_mag / (2.0 * 0.75);

        let bout_0 = BoutProfile {
            base_azimuth: az_0,
            drift_amp: 22.0_f32.to_radians(),
            drift_freq: rng.random_range(0.18..0.28),
            drift_phase: rng.random_range(0.0..TAU),
            reversal_rad: 0.0,
            reversal_center: 0.0,
            reversal_tau: 1.0,
            speed_start: 0.58,
            speed_end: 0.96,
            vortex_intensity: 0.22,
            gusts: [
                Some(GustWindow {
                    start_tick: rng.random_range(520..760),
                    duration: 100,
                    boost: 0.20,
                }),
                None,
                None,
            ],
        };

        let bout_1 = BoutProfile {
            base_azimuth: az_1,
            drift_amp: 18.0_f32.to_radians(),
            drift_freq: rng.random_range(0.24..0.36),
            drift_phase: rng.random_range(0.0..TAU),
            reversal_rad: 0.0,
            reversal_center: 0.0,
            reversal_tau: 1.0,
            speed_start: 0.76,
            speed_end: 1.16,
            vortex_intensity: 0.78,
            gusts: [
                Some(GustWindow {
                    start_tick: rng.random_range(260..420),
                    duration: 110,
                    boost: 0.34,
                }),
                Some(GustWindow {
                    start_tick: rng.random_range(760..940),
                    duration: 110,
                    boost: 0.34,
                }),
                None,
            ],
        };

        let bout_2 = BoutProfile {
            base_azimuth: az_2,
            drift_amp: 12.0_f32.to_radians(),
            drift_freq: rng.random_range(0.20..0.32),
            drift_phase: rng.random_range(0.0..TAU),
            reversal_rad: rev_sign * rev_mag,
            reversal_center: rng.random_range(520.0..660.0) * DT,
            reversal_tau: rev_tau,
            speed_start: 0.86,
            speed_end: 1.32,
            vortex_intensity: 0.88,
            gusts: [
                Some(GustWindow {
                    start_tick: rng.random_range(220..360),
                    duration: 110,
                    boost: 0.38,
                }),
                Some(GustWindow {
                    start_tick: rng.random_range(820..980),
                    duration: 110,
                    boost: 0.38,
                }),
                None,
            ],
        };

        let bout_3 = BoutProfile {
            base_azimuth: az_3,
            drift_amp: 48.0_f32.to_radians(),
            drift_freq: rng.random_range(0.32..0.48),
            drift_phase: rng.random_range(0.0..TAU),
            reversal_rad: 0.0,
            reversal_center: 0.0,
            reversal_tau: 1.0,
            speed_start: 1.00,
            speed_end: 1.42,
            vortex_intensity: 1.00,
            gusts: [
                Some(GustWindow {
                    start_tick: rng.random_range(180..290),
                    duration: 110,
                    boost: 0.42,
                }),
                Some(GustWindow {
                    start_tick: rng.random_range(520..650),
                    duration: 110,
                    boost: 0.42,
                }),
                Some(GustWindow {
                    start_tick: rng.random_range(880..1010),
                    duration: 110,
                    boost: 0.42,
                }),
            ],
        };

        Self {
            bouts: [bout_0, bout_1, bout_2, bout_3],
            vortex_phase_seed: rng.random_range(0.0..TAU),
        }
    }

    fn sample(&self, bout: u8, bout_tick: u32) -> StormState {
        let profile = self.bouts[(bout as usize).min(BOUT_COUNT as usize - 1)];
        let in_break = bout_tick >= BOUT_ACTIVE_TICKS;
        let clamped_tick = bout_tick.min(BOUT_ACTIVE_TICKS);
        let t = clamped_tick as f32 * DT;
        let progress = clamped_tick as f32 / BOUT_ACTIVE_TICKS as f32;

        let rev_offset = if profile.reversal_rad != 0.0 {
            0.5 * profile.reversal_rad
                * (1.0 + ops::tanh((t - profile.reversal_center) / profile.reversal_tau))
        } else {
            0.0
        };
        let drift = profile.drift_amp * ops::sin(profile.drift_freq * t + profile.drift_phase);
        let wind_azimuth = (profile.base_azimuth + drift + rev_offset).rem_euclid(TAU);

        let (wind_speed, gust_factor, baro_precursor, vortex_intensity, lightning_flash) =
            if in_break {
                let break_frac = (bout_tick - BOUT_ACTIVE_TICKS) as f32 / BOUT_BREAK_TICKS as f32;
                let eased = (profile.speed_end * (1.0 - 0.55 * break_frac)).max(0.45);
                (eased, 0.0, 0.0, profile.vortex_intensity * 0.25, 0.0)
            } else {
                let base_speed =
                    profile.speed_start + (profile.speed_end - profile.speed_start) * progress;
                let mut gust_boost = 0.0_f32;
                let mut gust_factor = 0.0_f32;
                let mut baro_precursor = 0.0_f32;
                let mut lightning_flash = 0.0_f32;
                for gust in profile.gusts.iter().flatten() {
                    if bout_tick + PRECURSOR_TICKS >= gust.start_tick
                        && bout_tick < gust.start_tick
                    {
                        let ramp = 1.0 - (gust.start_tick - bout_tick) as f32 / PRECURSOR_TICKS as f32;
                        baro_precursor = baro_precursor.max(ramp.clamp(0.0, 1.0));
                    } else if bout_tick >= gust.start_tick
                        && bout_tick < gust.start_tick + gust.duration
                    {
                        let frac = (bout_tick - gust.start_tick) as f32 / gust.duration as f32;
                        let env = ops::powf(ops::sin(frac * PI).max(0.0), 0.85);
                        gust_boost += gust.boost * env;
                        gust_factor = gust_factor.max((env * gust.boost / 0.42).clamp(0.0, 1.0));
                        let hold = if frac < 0.72 {
                            1.0
                        } else {
                            ((1.0 - frac) / 0.28).clamp(0.0, 1.0)
                        };
                        baro_precursor = baro_precursor.max(hold);
                        let flicker = 0.45 + 0.55 * (0.5 + 0.5 * ops::sin(t * 29.0 + profile.drift_phase));
                        lightning_flash =
                            lightning_flash.max((ops::powf(env, 4.0) * flicker).clamp(0.0, 1.0));
                    }
                }
                (
                    (base_speed + gust_boost).clamp(0.0, 1.80),
                    gust_factor,
                    baro_precursor,
                    profile.vortex_intensity,
                    lightning_flash,
                )
            };

        let category = match bout {
            0 if wind_speed < 0.85 => 3,
            0 => 4,
            1 if wind_speed < 1.12 => 4,
            1 => 5,
            2 if wind_speed < 1.32 => 5,
            _ => 6,
        };
        let (sin_az, cos_az) = ops::sin_cos(wind_azimuth);
        StormState {
            bout,
            bout_tick,
            in_break,
            wind_vec: Vec2::new(cos_az * wind_speed, sin_az * wind_speed),
            wind_speed,
            wind_azimuth,
            gust_factor,
            baro_precursor,
            vortex_intensity,
            category,
            lightning_flash,
        }
    }
}

#[derive(Clone, Copy)]
struct StepContext {
    storm: StormState,
    tick: u32,
    w_dir: Vec2,
    w_perp: Vec2,
    phase_seed: f32,
}

pub struct StormArena {
    pub towers: Vec<Tower>,
    pub stacks: Vec<SeaStackPose>,
    pub storm: StormState,
    pub tick: u32,
    pub round_index: u64,
    pub events: VecDeque<FractureEvent>,
    pub next_event_id: u64,
    new_bout_pending: bool,
    epoch_round: usize,
    force_new_storm: bool,
    epoch_storm_seed: u64,
    storm_profile: RoundStormProfile,
    rng: StdRng,
}

impl StormArena {
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.towers.len()
    }

    #[cfg(test)]
    pub fn set_blueprint_for_test(&mut self, actor: usize, blueprint: TowerBlueprint) {
        let rev = self.towers[actor].blueprint_revision.wrapping_add(1);
        self.towers[actor] = Tower::from_blueprint(blueprint);
        self.towers[actor].blueprint_revision = rev;
    }

    #[cfg(test)]
    pub fn set_tick_for_test(&mut self, tick: u32) {
        self.tick = tick;
    }

    fn wind_frame(&self) -> (Vec2, Vec2) {
        let (sin_az, cos_az) = ops::sin_cos(self.storm.wind_azimuth);
        (Vec2::new(cos_az, sin_az), Vec2::new(-sin_az, cos_az))
    }

    fn step_tower(
        tower_idx: usize,
        tower: &mut Tower,
        stack: SeaStackPose,
        ctx: StepContext,
        events: &mut VecDeque<FractureEvent>,
        next_event_id: &mut u64,
    ) {
        let StepContext {
            storm,
            tick,
            w_dir,
            w_perp,
            phase_seed,
        } = ctx;
        let c = tower.last_controls;
        let lean_cmd = Vec2::new(c[0], c[1]).clamp_length_max(1.0);
        let tmd_cmd = c[2].clamp(-1.0, 1.0);
        let feather_cmd = ops::powf(0.5 * (c[3].clamp(-1.0, 1.0) + 1.0), 1.5);

        let target_lean = lean_cmd * MAX_LEAN_RAD;
        let lean_delta = target_lean - tower.lean;
        let max_lean_step = LEAN_SLEW_RATE * DT;
        if lean_delta.length_squared() <= max_lean_step * max_lean_step {
            tower.lean = target_lean;
        } else {
            tower.lean += lean_delta.normalize_or_zero() * max_lean_step;
        }

        let feather_step = FEATHER_SLEW_RATE * DT;
        tower.feather = (tower.feather
            + (feather_cmd - tower.feather).clamp(-feather_step, feather_step))
        .clamp(0.0, 1.0);

        let n = tower.intact_tiers.min(tower.blueprint.tiers.len());
        if n == 0 {
            tower.tier_stress = [0.0; MAX_TIERS];
            tower.tier_fatigue = [0.0; MAX_TIERS];
            return;
        }

        let mut h_total = 0.0_f32;
        let mut total_mass = 0.0_f32;
        let mut mass_y_sum = 0.0_f32;
        let mut inertia_sum = 0.0_f32;
        let mut brace_stiff_weighted = 0.0_f32;
        let mut f_ref = [0.0_f32; MAX_TIERS];
        let mut m_ref_total = 0.0_f32;

        for (j, tier) in tower.blueprint.tiers.iter().take(n).enumerate() {
            h_total += tier.height;
            total_mass += tier.mass;
            mass_y_sum += tier.mass * tier.y_mid;
            inertia_sum += tier.mass * tier.y_mid * tier.y_mid;
            brace_stiff_weighted += tier.height * tier.brace_stiff_mult;
            let shear = 0.76 + 0.011 * tier.y_mid;
            let f_j = 2.0 * tier.radius * tier.height * shear * shear;
            f_ref[j] = f_j;
            m_ref_total += tier.y_mid * f_j;
        }

        let y_cm = mass_y_sum / total_mass.max(1e-3);
        let i_eff = inertia_sum.max(1.0);
        let m_ref_denom = m_ref_total.max(1e-3);
        let avg_brace_stiff = (brace_stiff_weighted / h_total.max(1.0)).max(1.0);
        let omega_base = (5.8
            * ops::powf(BASE_REF_HEIGHT / h_total.max(BASE_REF_HEIGHT), 0.60))
        .clamp(2.2, 6.2);
        let omega_n = omega_base * ops::sqrt(avg_brace_stiff);
        let k_eff = i_eff * omega_n * omega_n;
        let parasitic = tower.blueprint.parasitic_core_inertia;
        let i_dyn = i_eff * (1.0 + parasitic);

        let m_wind_base = DRAG_COEFF
            * storm.wind_speed
            * storm.wind_speed
            * tower.blueprint.cladding_drag_mult
            * m_ref_denom;
        let louver_drag = 1.0 - 0.58 * tower.feather;
        let m_wind = w_dir * (m_wind_base * louver_drag);

        let sim_time = tick as f32 * DT;
        let vortex_omega = omega_n * (0.94 + 0.12 * ops::sin(0.37 * sim_time + phase_seed));
        tower.vortex_phase = (tower.vortex_phase + vortex_omega * DT).rem_euclid(TAU);
        let vortex_suppression = tower.blueprint.vortex_suppression(h_total);
        let m_vortex = w_perp
            * (VORTEX_COEFF
                * m_wind_base
                * storm.vortex_intensity
                * (1.0 - 0.50 * tower.feather)
                * vortex_suppression
                * ops::sin(tower.vortex_phase));

        let m_lean_vec = tower.lean * (GRAV_LEAN_COEFF * total_mass * y_cm);
        let m_lean_eccentric = m_lean_vec.length();
        let m_gravity =
            m_lean_vec + tower.sway * (P_DELTA_COEFF * total_mass * (1.0 + parasitic) * y_cm);

        let damper_strength = tower.blueprint.active_damper_strength(n);
        let mu = (0.01 + 0.045 * damper_strength).min(0.20);
        let omega_tmd = 0.98 * omega_n;
        let zeta_tmd = 0.24;
        let u_tmd = tmd_cmd * (0.35 + 2.2 * damper_strength.min(4.0));
        let zeta_tower = 0.055 + 0.045 * damper_strength.min(4.0);
        let m_tmd_scalar = mu
            * i_eff
            * TMD_STROKE
            * (omega_tmd * omega_tmd * tower.tmd_pos
                + 2.0 * zeta_tmd * omega_tmd * tower.tmd_vel
                + u_tmd * omega_tmd);

        let sway_accel = (m_wind
            + m_vortex
            + m_gravity
            - tower.sway * k_eff
            - tower.sway_vel * (2.0 * zeta_tower * omega_n * i_eff)
            + w_perp * m_tmd_scalar)
            / i_dyn;
        let tmd_accel = -omega_tmd * omega_tmd * tower.tmd_pos
            - 2.0 * zeta_tmd * omega_tmd * tower.tmd_vel
            - (sway_accel.dot(w_perp) / TMD_STROKE)
            - u_tmd * omega_tmd;

        tower.sway_vel += sway_accel * DT;
        tower.sway = (tower.sway + tower.sway_vel * DT).clamp_length_max(0.85);
        tower.tmd_vel += tmd_accel * DT;
        tower.tmd_pos += tower.tmd_vel * DT;
        if tower.tmd_pos > 1.0 {
            tower.tmd_pos = 1.0;
            tower.tmd_vel = tower.tmd_vel.min(0.0);
        } else if tower.tmd_pos < -1.0 {
            tower.tmd_pos = -1.0;
            tower.tmd_vel = tower.tmd_vel.max(0.0);
        }

        let raw_sway_vel_cross = tower.sway_vel.dot(w_perp).abs();
        let base_bend_moment = k_eff * tower.sway.length() + 0.28 * m_lean_eccentric;
        let twist_norm = tower.blueprint.twist_per_tier / 0.42;
        let whip_scale = WHIP_COEFF
            * m_wind_base
            * (0.25 + 0.75 * storm.vortex_intensity)
            * (raw_sway_vel_cross / 1.2).min(2.0)
            * vortex_suppression
            * (1.0 - 0.50 * tower.feather);

        for slot in n..MAX_TIERS {
            tower.tier_stress[slot] = 0.0;
            tower.tier_fatigue[slot] = 0.0;
        }

        let h_denom = h_total.max(1.0);
        for k in 0..n {
            let tier = &tower.blueprint.tiers[k];
            if tier.height <= 0.0 {
                tower.tier_stress[k] = 0.0;
                tower.tier_fatigue[k] = 0.0;
                continue;
            }
            let mut share_num = 0.0_f32;
            for (j, &fj) in f_ref.iter().enumerate().take(n).skip(k) {
                share_num += (tower.blueprint.tiers[j].y_mid - tier.y_bottom) * fj;
            }
            let share_k = (share_num / m_ref_denom).clamp(0.0, 1.0);
            let u = (tier.y_mid / h_denom).clamp(0.0, 1.0);
            let whip_profile = 4.0 * u * (1.0 - u);
            let whip_moment = whip_scale * whip_profile;
            let m_demand = base_bend_moment * share_k + whip_moment;
            let buttress_mult = if k == 0 {
                1.75
            } else if k == 1 {
                1.28
            } else {
                1.0
            };
            let m_yield = YIELD_COEFF
                * tier.radius
                * tier.radius
                * tower.blueprint.wall_thickness
                * buttress_mult
                * tier.brace_yield_mult;
            let torsion_mult = 1.0 + 0.12 * twist_norm * twist_norm / tier.brace_yield_mult;
            let stress = (m_demand * torsion_mult) / m_yield.max(1e-3);
            tower.tier_stress[k] = stress;
            if stress > 1.0 {
                tower.tier_fatigue[k] += (stress - 1.0) * DT;
            } else {
                tower.tier_fatigue[k] = (tower.tier_fatigue[k] - FATIGUE_RECOVERY_RATE * DT).max(0.0);
            }
        }

        for k in 0..n {
            if tower.blueprint.tiers[k].height <= 0.0 {
                continue;
            }
            if tower.tier_fatigue[k] >= FATIGUE_LIMIT
                || tower.tier_stress[k] >= INSTANT_FRACTURE_STRESS
            {
                let old_intact = n;
                let severed_tiers = old_intact - k;
                let pose = tier_world_pose(stack, tower, k);
                let launch_vel = Vec3::new(
                    w_dir.x * (12.0 + 18.0 * storm.wind_speed) + tower.sway_vel.x * 16.0,
                    6.0 + 4.0 * storm.wind_speed,
                    w_dir.y * (12.0 + 18.0 * storm.wind_speed) + tower.sway_vel.y * 16.0,
                );
                for slot in k..old_intact {
                    tower.escrow_energy[slot] = 0.0;
                    tower.tier_stress[slot] = 0.0;
                    tower.tier_fatigue[slot] = 0.0;
                }
                for escrow in tower.escrow_energy.iter_mut().take(k) {
                    *escrow *= 0.65;
                }
                let delta_crown_sq = (tower.blueprint.crown_sq(old_intact)
                    - tower.blueprint.crown_sq(k))
                .max(0.0);
                tower.shear_penalty += SHEAR_PENALTY_PER_CROWN_SQ * delta_crown_sq;
                tower.intact_tiers = k;
                tower.sway_vel *= 0.55;
                tower.fractures = tower.fractures.saturating_add(1);

                let id = *next_event_id;
                *next_event_id = next_event_id.wrapping_add(1);
                if events.len() >= MAX_EVENTS {
                    events.pop_front();
                }
                events.push_back(FractureEvent {
                    id,
                    tick,
                    tower: tower_idx,
                    tier: k,
                    severed_tiers,
                    world_pos: pose.bottom_pos,
                    launch_vel,
                });
                break;
            }
        }

        let harvest_eff =
            (1.0 - tower.feather) * (0.25 + 0.75 * storm.wind_speed.clamp(0.0, 1.6));
        let stability = 1.0 - 0.35 * (tower.sway.length() / 0.40).clamp(0.0, 1.0);
        let mut h_acc = 0.0_f32;
        let mut prev_crown = 0.0_f32;
        let intact_after = tower.intact_tiers.min(tower.blueprint.tiers.len());
        for k in 0..intact_after {
            h_acc += tower.blueprint.tiers[k].height;
            let scaled = h_acc / 20.0;
            let next_crown = scaled * scaled;
            let delta_k = (next_crown - prev_crown).max(0.0);
            prev_crown = next_crown;
            let slice_gain = HARVEST_SCALE * delta_k * harvest_eff * stability;
            tower.banked_energy += 0.15 * slice_gain;
            tower.escrow_energy[k] += 0.85 * slice_gain;
        }

        if storm.bout_tick + 1 == BOUT_ACTIVE_TICKS {
            for k in 0..intact_after {
                tower.banked_energy += tower.escrow_energy[k];
                tower.escrow_energy[k] = 0.0;
            }
        }
    }
}

impl World for StormArena {
    const NAME: &'static str = "galebone";
    const SIDES: &'static [Side] = &[Side {
        name: "spires",
        actors: DEFAULT_TOWERS,
        senses: SENSE_COUNT,
        radius: 10.0,
        tally: "MWh",
        tally_column: "MWH",
    }];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = [f32; SENSE_COUNT];
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], _size: Vec2, seed: u64) -> Self {
        let count = counts.first().copied().unwrap_or(DEFAULT_TOWERS);
        let mut rng = StdRng::seed_from_u64(seed);
        let epoch_storm_seed = rng.random::<u64>();
        let storm_profile = RoundStormProfile::from_seed(epoch_storm_seed);
        let storm = storm_profile.sample(0, 0);
        let stacks = (0..count).map(sea_stack_pose).collect();
        let towers = (0..count)
            .map(|_| Tower::from_blueprint(TowerBlueprint::baseline()))
            .collect();
        Self {
            towers,
            stacks,
            storm,
            tick: 0,
            round_index: 0,
            events: VecDeque::with_capacity(MAX_EVENTS),
            next_event_id: 1,
            new_bout_pending: true,
            epoch_round: 0,
            force_new_storm: false,
            epoch_storm_seed,
            storm_profile,
            rng,
        }
    }

    fn on_adopt(&mut self, generation: usize) {
        self.epoch_round = generation.wrapping_sub(1);
        self.force_new_storm = true;
    }

    fn reset(&mut self, counts: &[usize]) {
        let count = counts.first().copied().unwrap_or(DEFAULT_TOWERS);
        self.stacks = (0..count).map(sea_stack_pose).collect();
        if self.towers.len() != count {
            self.towers = (0..count)
                .map(|_| Tower::from_blueprint(TowerBlueprint::baseline()))
                .collect();
        } else {
            for tower in &mut self.towers {
                let bp = tower.blueprint.clone();
                let rev = tower.blueprint_revision;
                *tower = Tower::from_blueprint(bp);
                tower.blueprint_revision = rev;
            }
        }
        self.tick = 0;
        self.round_index = self.round_index.wrapping_add(1);
        self.epoch_round = self.epoch_round.wrapping_add(1);
        self.events.clear();
        self.new_bout_pending = true;
        if self.force_new_storm || self.epoch_round.is_multiple_of(EVOLVE_INTERVAL) {
            self.force_new_storm = false;
            self.epoch_storm_seed = self.rng.random::<u64>();
            self.storm_profile = RoundStormProfile::from_seed(self.epoch_storm_seed);
        }
        self.storm = self.storm_profile.sample(0, 0);
    }

    fn sync_brains(&mut self, brains: &[&Network<f32>]) {
        for (tower, brain) in self.towers.iter_mut().zip(brains) {
            let next = TowerBlueprint::from_network(brain);
            let rev = tower.blueprint_revision.wrapping_add(1);
            *tower = Tower::from_blueprint(next);
            tower.blueprint_revision = rev;
        }
    }

    fn reset_brains(&self) -> bool {
        self.new_bout_pending
    }

    fn begin_tick(&mut self) {
        let bout = (self.tick / BOUT_TOTAL_TICKS).min(BOUT_COUNT - 1) as u8;
        let bout_tick = self.tick % BOUT_TOTAL_TICKS;
        self.new_bout_pending = bout_tick == 0;
        if self.tick > 0 && bout_tick == 0 {
            for tower in &mut self.towers {
                tower.reset_for_bout();
            }
        }
        self.storm = self.storm_profile.sample(bout, bout_tick);
    }

    fn senses(&self, actor: usize) -> Self::Senses {
        let tower = &self.towers[actor];
        let (w_dir, w_perp) = self.wind_frame();
        let intact_ratio =
            (tower.intact_height() / tower.blueprint.designed_height.max(1.0)).clamp(0.0, 1.0);
        [
            self.storm.wind_vec.x,
            self.storm.wind_vec.y,
            self.storm.wind_speed,
            self.storm.baro_precursor,
            ((tower.lean.x + tower.sway.x) / 0.45).clamp(-1.5, 1.5),
            ((tower.lean.y + tower.sway.y) / 0.45).clamp(-1.5, 1.5),
            (tower.sway_vel.dot(w_dir) / 1.5).clamp(-1.5, 1.5),
            (tower.sway_vel.dot(w_perp) / 1.5).clamp(-1.5, 1.5),
            tower.peak_stress().clamp(0.0, 1.5),
            intact_ratio,
            tower.tmd_pos.clamp(-1.0, 1.0),
            (tower.tmd_vel / 3.0).clamp(-1.5, 1.5),
        ]
    }

    fn advance(&mut self, controls: &[Self::Controls]) {
        if !self.storm.in_break {
            let (w_dir, w_perp) = self.wind_frame();
            let ctx = StepContext {
                storm: self.storm,
                tick: self.tick,
                w_dir,
                w_perp,
                phase_seed: self.storm_profile.vortex_phase_seed,
            };
            for (idx, tower) in self.towers.iter_mut().enumerate() {
                let raw = controls.get(idx).copied().unwrap_or([0.0; CONTROL_COUNT]);
                tower.last_controls = raw.map(|v| if v.is_finite() { v } else { 0.0 });
                let stack = self
                    .stacks
                    .get(idx)
                    .copied()
                    .unwrap_or_else(|| sea_stack_pose(idx));
                Self::step_tower(
                    idx,
                    tower,
                    stack,
                    ctx,
                    &mut self.events,
                    &mut self.next_event_id,
                );
            }
        }
        self.tick = self.tick.saturating_add(1);
    }

    fn score(&self, actor: usize) -> i32 {
        let tower = &self.towers[actor];
        (tower.banked_energy - tower.shear_penalty).round() as i32
    }

    fn position(&self, actor: usize) -> Vec2 {
        let p = self
            .stacks
            .get(actor)
            .copied()
            .unwrap_or_else(|| sea_stack_pose(actor))
            .pos;
        let nx = ((p.x + 200.0) / 400.0).clamp(0.0, 1.0);
        let ny = ((p.y + 200.0) / 300.0).clamp(0.0, 1.0);
        Vec2::new(nx * WORLD_SIZE.x, ny * WORLD_SIZE.y)
    }

    fn tally_of(&self, actor: usize) -> u32 {
        (self.towers[actor].banked_energy.max(0.0) / 100.0).round() as u32
    }
}

#[cfg(test)]
mod storm_epoch_tests {
    use super::*;

    #[test]
    fn on_adopt_realigns_storm_epoch_to_loaded_generation() {
        let mut arena = StormArena::new(&[4], WORLD_SIZE, 17);
        for _ in 0..13 {
            arena.reset(&[4]);
        }
        let before_adopt = arena.epoch_storm_seed;
        arena.on_adopt(70);
        arena.reset(&[4]);
        let gen70_seed = arena.epoch_storm_seed;
        assert_ne!(gen70_seed, before_adopt);
        for _ in 71..80 {
            arena.reset(&[4]);
            assert_eq!(arena.epoch_storm_seed, gen70_seed);
        }
        arena.reset(&[4]);
        assert_ne!(arena.epoch_storm_seed, gen70_seed);
    }
}
