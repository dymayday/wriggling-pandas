use std::collections::VecDeque;
use std::f32::consts::TAU;

use bevy::math::{Quat, Vec2, Vec3, ops};
use fluffy_penguin::cge::Network;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::galebone::blueprint::{
    CONTROL_COUNT, MAX_TIERS, SENSE_COUNT, TowerBlueprint,
};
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
            vortex_intensity: 0.2,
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
    let twist_rad = bp.twist_per_tier * (y0 / crate::galebone::blueprint::TIER_HEIGHT);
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

pub struct StormArena {
    pub towers: Vec<Tower>,
    pub stacks: Vec<SeaStackPose>,
    pub storm: StormState,
    pub tick: u32,
    pub round_index: u64,
    pub events: VecDeque<FractureEvent>,
    pub next_event_id: u64,
    new_bout_pending: bool,
    rng: StdRng,
}

impl StormArena {
    pub fn count(&self) -> usize {
        self.towers.len()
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
        let rng = StdRng::seed_from_u64(seed);
        let stacks = (0..count).map(sea_stack_pose).collect();
        let towers = (0..count)
            .map(|_| Tower::from_blueprint(TowerBlueprint::baseline()))
            .collect();
        Self {
            towers,
            stacks,
            storm: StormState::default(),
            tick: 0,
            round_index: 0,
            events: VecDeque::with_capacity(MAX_EVENTS),
            next_event_id: 1,
            new_bout_pending: true,
            rng,
        }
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
        self.events.clear();
        self.new_bout_pending = true;
        let _ = self.rng.random::<u64>();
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
        let az = (self.tick as f32 * 0.002).rem_euclid(TAU);
        let (s, c) = ops::sin_cos(az);
        self.storm = StormState {
            bout,
            bout_tick,
            in_break: bout_tick >= BOUT_ACTIVE_TICKS,
            wind_vec: Vec2::new(c * 0.75, s * 0.75),
            wind_speed: 0.75,
            wind_azimuth: az,
            gust_factor: 0.0,
            baro_precursor: 0.0,
            vortex_intensity: 0.3,
            category: 3 + bout,
            lightning_flash: 0.0,
        };
    }

    fn senses(&self, _actor: usize) -> Self::Senses {
        [0.0; SENSE_COUNT]
    }

    fn advance(&mut self, _controls: &[Self::Controls]) {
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
