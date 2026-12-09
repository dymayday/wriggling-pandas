use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{CameraProjection, Hdr, ShadowLodOrigin};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel};
use bevy::light::NotShadowCaster;
use bevy::mesh::PrimitiveTopology;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::{AppKeys, KeyCapture, Simulation};
use crate::brains::arena::{
    ARENA_START_RADIUS, BOLT_RADIUS, BOLT_TTL, BREAK_TICKS, CombatEvent, EventKind, FIRE_COOLDOWN,
    Nebula, Phase, Ship,
};
use crate::brains::materials::{
    BoundaryFieldMaterial, CrystalMaterial, GlassDomeMaterial, MetallicBrassMaterial,
    NebulaSkyMaterial, NeuralOrbMaterial, PlasmaBeamMaterial, PortalVortexMaterial,
    SmokePuffMaterial, ThrusterPlumeMaterial, TrailRibbonMaterial, register_materials,
};
use crate::brains::meshes::{
    cannon_barrel_mesh, crystal_rock_base_mesh, crystal_shard_mesh, crystal_splinter_mesh,
    geodesic_dome_mesh, gimbal_ring_mesh, parabolic_dish_mesh, plasma_lance_mesh, portal_ring_mesh,
    starburst_mesh, thruster_nozzle_mesh, thruster_plume_mesh,
};
use crate::brains::topology::{
    BrainHull, CONTROL_COUNT, CORE_RADIUS, DISH_COUNT, DISH_POSITIONS, Endpoint, HIDDEN_RADIUS,
    MUZZLE_LOCAL, OUTPUT_POSITIONS, OUTPUT_RADIUS, SourcePod, unit_or_zero, vec_len,
};
use crate::game::Game;
use crate::rings::RING_COLORS;
use crate::world::World;

pub const EYE: Vec3 = Vec3::new(178.0, 66.0, 594.0);
pub const AIM: Vec3 = Vec3::new(-22.0, -6.0, 0.0);
pub const FIELD_OF_VIEW: f32 = 52.0_f32.to_radians();
pub const FAR: f32 = 6000.0;

const STARTER_VISUAL_SCALE: f32 = 1.35;
const EVOLVED_VISUAL_SCALE: f32 = 1.78;
const MIN_ZOOM: f32 = 0.04;
const MAX_ZOOM: f32 = 2.40;
const MIN_FOLLOW_ZOOM: f32 = 0.35;
const MAX_FOLLOW_ZOOM: f32 = 2.40;
const ZOOM_PER_LINE: f32 = 1.12;
const ORBIT_SENSITIVITY: f32 = 0.0055;
const PAN_SENSITIVITY: f32 = 0.00145;
const MIN_PITCH: f32 = -1.48;
const MAX_PITCH: f32 = 1.48;
const FOLLOW_DISTANCE: f32 = 72.0;
const FOLLOW_DAMPING: f32 = 8.5;
const FLY_SPEED: f32 = 240.0;
const FLY_BOOST_MULTIPLIER: f32 = 2.75;
const FLY_WHEEL_STEP: f32 = 36.0;
const MAX_OBSERVER_RADIUS: f32 = 1850.0;
const MAX_FOCUS_RADIUS: f32 = 1500.0;
const EXIT_FLY_MIN_DIST: f32 = 65.0;
const EXIT_FLY_MAX_DIST: f32 = 350.0;
const HERO_OFFSET_FORWARD: f32 = 24.0;
const HERO_OFFSET_RIGHT: f32 = 62.0;
const HERO_OFFSET_UP: f32 = 22.0;
const IMPACT_DISTANCE_HORIZ: f32 = 90.0;
const IMPACT_HEIGHT: f32 = 36.0;
const IMPACT_SHIP_CLEARANCE: f32 = 42.0;
const IMPACT_BEAM_FRAME_MAX_SPAN: f32 = 170.0;
const IMPACT_LIGHT_LIFETIME: u32 = 6;
const IMPACT_LIGHT_PEAK_INTENSITY: f32 = 1_200_000_000.0;
const IMPACT_LIGHT_RANGE: f32 = 260.0;

const SHARD_LIFETIME: u32 = 28;
const DESTROY_LIFETIME: u32 = 42;
const FLASH_LIFETIME: u32 = 12;
const WAVE_LIFETIME: u32 = 16;
const WAVE_DESTROY_LIFETIME: u32 = 22;
const SPARK_LIFETIME: u32 = 16;
const SPARK_DESTROY_LIFETIME: u32 = 22;
const BURST_SMOKE_LIFETIME: u32 = 30;
const BEAM_LIFETIME: u32 = 14;
const LIGHTNING_LIFETIME: u32 = 14;
const _: () = assert!(SHARD_LIFETIME < BREAK_TICKS);
const _: () = assert!(DESTROY_LIFETIME < BREAK_TICKS);

const DUST_MOTE_COUNT: usize = 80;
const PORTAL_PYLONS: usize = 16;
const MAX_VFX_BURSTS: usize = 48;
const SHARDS_PER_BURST: usize = 14;
const SPARKS_PER_BURST: usize = 20;
const SMOKE_PUFFS_PER_BURST: usize = 12;
const MAX_LIGHTNING_EVENTS: usize = 16;
const LIGHTNING_ARCS_PER_EVENT: usize = 5;
const LIGHTNING_SEGMENTS_PER_ARC: usize = 6;
const DAMAGE_SMOKE_COUNT: usize = 8;
const DAMAGE_SPARK_COUNT: usize = 8;
const TRAIL_POINTS: usize = 32;
const TRAIL_TELEPORT_DIST_SQ: f32 = 40.0 * 40.0;
const FADE_TIERS: usize = 4;

const SKY: Color = Color::srgb_u8(2, 3, 12);
const AMBIENT_BRIGHTNESS: f32 = 132.0;
const KEY_LIGHT: f32 = 6600.0;
const RIM_LIGHT: f32 = 4400.0;
const CYAN_VORTEX_LIGHT_INTENSITY: f32 = 3_000_000_000.0;
const VIOLET_ACCENT_LIGHT_INTENSITY: f32 = 950_000_000.0;

pub fn plugin(app: &mut App) {
    register_materials(app);
    app.add_plugins(crate::brains::hud::plugin)
        .insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb_u8(85, 100, 185),
            brightness: AMBIENT_BRIGHTNESS,
            ..default()
        })
        .insert_resource(BenchView::from_env())
        .init_resource::<CameraRig>()
        .init_resource::<KeyCapture>()
        .init_resource::<Art>()
        .init_resource::<ShipTrails>()
        .init_resource::<CrystalObstacles>()
        .add_message::<MouseWheel>()
        .add_message::<CursorMoved>()
        .add_message::<KeyboardInput>()
        .add_systems(Startup, setup)
        .add_systems(
            PreUpdate,
            sync_fly_capture
                .after(bevy::input::InputSystems)
                .before(AppKeys),
        )
        .add_systems(FixedUpdate, record_trails.after(Simulation))
        .add_systems(
            Update,
            (
                sync_boundary,
                sync_ships,
                (
                    sync_cores,
                    sync_dishes,
                    sync_dish_cores,
                    sync_outputs,
                    sync_hiddens,
                    sync_struts,
                    sync_gyros,
                    sync_muzzle_flashes,
                    sync_damage_smoke,
                    sync_damage_sparks,
                    sync_leader_trim,
                ),
                sync_bolts,
                (steer_camera, sync_interactive_camera, sync_bench_camera).chain(),
                (
                    sync_thrusters,
                    sync_vfx_flashes,
                    sync_vfx_waves,
                    sync_vfx_shards,
                    sync_vfx_sparks,
                    sync_vfx_smoke,
                    sync_vfx_beams,
                    sync_vfx_lightning,
                    sync_impact_light,
                    sync_trails,
                ),
                sync_rings,
            )
                .chain()
                .after(Simulation),
        );
}

pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        ShadowLodOrigin,
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
        Hdr,
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        Bloom {
            intensity: 0.19,
            low_frequency_boost: 0.68,
            low_frequency_boost_curvature: 0.90,
            high_pass_frequency: 1.0,
            prefilter: BloomPrefilter {
                threshold: 1.35,
                threshold_softness: 0.28,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..default()
        },
        DistanceFog {
            color: Color::srgba(0.018, 0.012, 0.068, 1.0),
            falloff: FogFalloff::Linear {
                start: 620.0,
                end: 2100.0,
            },
            ..default()
        },
    ));
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
enum BenchView {
    Wide,
    Hero,
    Impact,
}

impl BenchView {
    fn from_env() -> Self {
        let shot_active = std::env::var_os("WRIGGLING_PANDAS_SHOT").is_some_and(|p| !p.is_empty());
        if !shot_active {
            return Self::Wide;
        }
        match std::env::var("WRIGGLING_PANDAS_BRAINS_VIEW")
            .ok()
            .as_deref()
        {
            Some("hero") => Self::Hero,
            Some("impact") => Self::Impact,
            _ => Self::Wide,
        }
    }
}

fn default_orbit_distance() -> f32 {
    vec_len(EYE - AIM)
}

fn default_orbit_yaw() -> f32 {
    let offset = EYE - AIM;
    offset.x.atan2(offset.z)
}

fn default_orbit_pitch() -> f32 {
    let offset = EYE - AIM;
    (offset.y / vec_len(offset).max(1e-4))
        .clamp(-1.0, 1.0)
        .asin()
}

fn clamp_length(v: Vec3, max_len: f32) -> Vec3 {
    let len = vec_len(v);
    if len > max_len && len > 1e-6 {
        v * (max_len / len)
    } else {
        v
    }
}

fn clamp_outward(old: Vec3, next: Vec3, max_len: f32) -> Vec3 {
    clamp_length(next, max_len.max(vec_len(old)))
}

fn is_fly_movement_key(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KeyW
            | KeyCode::KeyA
            | KeyCode::KeyS
            | KeyCode::KeyD
            | KeyCode::KeyQ
            | KeyCode::KeyE
    )
}

fn look_direction(yaw: f32, pitch: f32) -> Vec3 {
    let (sin_p, cos_p) = pitch.sin_cos();
    let (sin_y, cos_y) = yaw.sin_cos();
    Vec3::new(cos_p * sin_y, sin_p, cos_p * cos_y)
}

fn yaw_pitch_from_dir(dir: Vec3) -> (f32, f32) {
    let d = unit_or_zero(dir);
    let pitch = d.y.clamp(-1.0, 1.0).asin().clamp(MIN_PITCH, MAX_PITCH);
    let yaw = d.x.atan2(d.z);
    (yaw, pitch)
}

#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct CameraRig {
    pub focus: Vec3,
    pub zoom: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub follow_rank: Option<usize>,
    pub fly_toggled: bool,
    pub fly_holding_rmb: bool,
    rmb_cancelled: bool,
    pub fly_eye: Vec3,
    pub fly_yaw: f32,
    pub fly_pitch: f32,
    smoothed_eye: Option<Vec3>,
    smoothed_aim: Option<Vec3>,
}

impl Default for CameraRig {
    fn default() -> Self {
        let (fly_yaw, fly_pitch) = yaw_pitch_from_dir(AIM - EYE);
        Self {
            focus: AIM,
            zoom: 1.0,
            yaw: 0.0,
            pitch: default_orbit_pitch(),
            follow_rank: None,
            fly_toggled: false,
            fly_holding_rmb: false,
            rmb_cancelled: false,
            fly_eye: EYE,
            fly_yaw,
            fly_pitch,
            smoothed_eye: None,
            smoothed_aim: None,
        }
    }
}

impl CameraRig {
    pub fn is_flying(&self) -> bool {
        self.fly_toggled || self.fly_holding_rmb
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn apply_zoom_lines(&mut self, lines: f32) {
        if self.is_flying() {
            let fwd = look_direction(self.fly_yaw, self.fly_pitch);
            let candidate = self.fly_eye + fwd * (lines * FLY_WHEEL_STEP);
            self.fly_eye = clamp_outward(self.fly_eye, candidate, MAX_OBSERVER_RADIUS);
            return;
        }
        let (min_z, max_z) = if self.follow_rank.is_some() {
            (MIN_FOLLOW_ZOOM, MAX_FOLLOW_ZOOM)
        } else {
            (MIN_ZOOM, MAX_ZOOM)
        };
        self.zoom = (self.zoom * ZOOM_PER_LINE.powf(-lines)).clamp(min_z, max_z);
    }

    fn apply_orbit_delta(&mut self, delta: Vec2) {
        self.yaw -= delta.x * ORBIT_SENSITIVITY;
        self.pitch = (self.pitch + delta.y * ORBIT_SENSITIVITY).clamp(MIN_PITCH, MAX_PITCH);
    }

    fn apply_fly_look_delta(&mut self, delta: Vec2) {
        self.fly_yaw -= delta.x * ORBIT_SENSITIVITY;
        self.fly_pitch = (self.fly_pitch - delta.y * ORBIT_SENSITIVITY).clamp(MIN_PITCH, MAX_PITCH);
    }

    fn apply_fly_move(&mut self, forward_in: f32, right_in: f32, up_in: f32, boost: bool, dt: f32) {
        let fwd = look_direction(self.fly_yaw, self.fly_pitch);
        let right = {
            let cross = fwd.cross(Vec3::Y);
            if cross.length_squared() > 1e-6 {
                cross.normalize()
            } else {
                Vec3::X
            }
        };
        let mut dir = fwd * forward_in + right * right_in + Vec3::Y * up_in;
        let len = vec_len(dir);
        if len > 1.0 {
            dir /= len;
        }
        if len > 1e-5 && dt > 0.0 {
            let speed = FLY_SPEED * if boost { FLY_BOOST_MULTIPLIER } else { 1.0 };
            let candidate = self.fly_eye + dir * (speed * dt);
            self.fly_eye = clamp_outward(self.fly_eye, candidate, MAX_OBSERVER_RADIUS);
        }
    }

    fn sync_orbit_from_pose(&mut self, eye: Vec3, focus: Vec3) {
        self.focus = focus;
        let offset = eye - focus;
        let dist = vec_len(offset);
        if dist > 1e-3 {
            self.zoom = (dist / default_orbit_distance()).clamp(MIN_ZOOM, MAX_ZOOM);
            self.pitch = (offset.y / dist)
                .clamp(-1.0, 1.0)
                .asin()
                .clamp(MIN_PITCH, MAX_PITCH);
            self.yaw = offset.x.atan2(offset.z) - default_orbit_yaw();
        }
    }

    fn apply_pan_delta(&mut self, delta: Vec2, cur_eye: Vec3, cur_aim: Vec3) {
        if self.follow_rank.is_some() {
            self.follow_rank = None;
            self.sync_orbit_from_pose(cur_eye, cur_aim);
        }
        let fwd = unit_or_zero(cur_aim - cur_eye);
        let right = {
            let cross = fwd.cross(Vec3::Y);
            if cross.length_squared() > 1e-6 {
                cross.normalize()
            } else {
                Vec3::X
            }
        };
        let up = unit_or_zero(right.cross(fwd));
        let dist = (default_orbit_distance() * self.zoom).max(20.0);
        let scale = dist * PAN_SENSITIVITY;
        let candidate = self.focus + (-right * delta.x + up * delta.y) * scale;
        self.focus = clamp_outward(self.focus, candidate, MAX_FOCUS_RADIUS);
    }

    fn enter_fly_from(&mut self, cur_eye: Vec3, cur_aim: Vec3) {
        self.follow_rank = None;
        self.fly_eye = cur_eye;
        let (yaw, pitch) = yaw_pitch_from_dir(cur_aim - cur_eye);
        self.fly_yaw = yaw;
        self.fly_pitch = pitch;
        self.smoothed_eye = Some(self.fly_eye);
        self.smoothed_aim = Some(self.fly_eye + look_direction(yaw, pitch) * 100.0);
    }

    fn exit_fly(&mut self) {
        let fwd = look_direction(self.fly_yaw, self.fly_pitch);
        let orbit_dist =
            (default_orbit_distance() * self.zoom).clamp(EXIT_FLY_MIN_DIST, EXIT_FLY_MAX_DIST);
        let focus = self.fly_eye + fwd * orbit_dist;
        self.sync_orbit_from_pose(self.fly_eye, focus);
        self.smoothed_eye = Some(self.fly_eye);
        self.smoothed_aim = Some(self.focus);
    }

    fn cycle_follow(&mut self) {
        if self.fly_holding_rmb {
            self.rmb_cancelled = true;
        }
        self.fly_toggled = false;
        self.fly_holding_rmb = false;
        self.follow_rank = match self.follow_rank {
            None => Some(0),
            Some(0) => Some(1),
            Some(1) => Some(2),
            Some(_) => None,
        };
    }

    fn free_pose(&self) -> (Vec3, Vec3) {
        let dist = default_orbit_distance() * self.zoom;
        let (sin_p, cos_p) = self.pitch.sin_cos();
        let (sin_y, cos_y) = (default_orbit_yaw() + self.yaw).sin_cos();
        let offset = Vec3::new(cos_p * sin_y, sin_p, cos_p * cos_y) * dist;
        (self.focus + offset, self.focus)
    }

    fn follow_ship<'a>(&self, game: &'a Game<Nebula>) -> Option<&'a Ship> {
        let rank = self.follow_rank?;
        let top = game.top(0, RING_COLORS.len());
        let exact = top
            .get(rank)
            .and_then(|&specimen| game.world.ships.get(game.actor(0, specimen)))
            .filter(|ship| ship.is_alive());
        exact
            .or_else(|| {
                top.iter()
                    .filter_map(|&specimen| game.world.ships.get(game.actor(0, specimen)))
                    .find(|ship| ship.is_alive())
            })
            .or_else(|| game.world.ships.iter().find(|ship| ship.is_alive()))
    }

    fn desired_pose(&self, game: &Game<Nebula>) -> (Vec3, Vec3) {
        if self.is_flying() {
            let fwd = look_direction(self.fly_yaw, self.fly_pitch);
            return (self.fly_eye, self.fly_eye + fwd * 100.0);
        }
        if let Some(ship) = self.follow_ship(game) {
            let basis = ship.basis();
            let base_dir =
                unit_or_zero(basis.right * 0.72 + basis.up * 0.34 + basis.forward * 0.60);
            let orbit_delta = Quat::from_euler(
                EulerRot::YXZ,
                self.yaw,
                self.pitch - default_orbit_pitch(),
                0.0,
            );
            let clamped_zoom = self.zoom.clamp(MIN_FOLLOW_ZOOM, MAX_FOLLOW_ZOOM);
            let offset = orbit_delta * base_dir * (FOLLOW_DISTANCE * clamped_zoom);
            (ship.pos + offset, ship.pos)
        } else {
            self.free_pose()
        }
    }

    fn current_pose(&self, game: &Game<Nebula>) -> (Vec3, Vec3) {
        match (self.smoothed_eye, self.smoothed_aim) {
            (Some(eye), Some(aim)) if eye.distance_squared(aim) > 1e-4 => (eye, aim),
            _ => self.desired_pose(game),
        }
    }
}

#[derive(Component)]
struct BoundaryRing;

#[derive(Component)]
struct BoundaryField;

#[derive(Component)]
struct ShipRoot {
    slot: usize,
    revision: u64,
}

#[derive(Component)]
struct CoreMesh(usize);

#[derive(Component)]
struct DishMesh {
    slot: usize,
    dish: usize,
}

#[derive(Component)]
struct DishCoreMesh {
    slot: usize,
    dish: usize,
}

#[derive(Component)]
struct LeaderTrimMesh {
    slot: usize,
    is_evolved: bool,
}

#[derive(Component)]
struct OutputMesh {
    slot: usize,
    output: usize,
}

#[derive(Component)]
struct HiddenPodMesh {
    slot: usize,
    hidden: usize,
}

#[derive(Component)]
struct StrutMesh {
    slot: usize,
    index: usize,
    from: Endpoint,
    to: Endpoint,
}

#[derive(Component)]
struct GyroMesh {
    slot: usize,
    source: SourcePod,
    phase: f32,
}

#[derive(Component)]
struct ThrusterMesh {
    slot: usize,
    base_offset: Vec3,
    width_scale: f32,
    length_scale: f32,
    phase: f32,
}

#[derive(Component)]
struct MuzzleFlash {
    slot: usize,
}

#[derive(Component)]
struct DamageSmoke {
    slot: usize,
    idx: usize,
}

#[derive(Component)]
struct DamageSpark {
    slot: usize,
    idx: usize,
}

#[derive(Component)]
struct BoltVisual(usize);

#[derive(Component)]
struct BurstFlash(usize);

#[derive(Component)]
struct BurstWave(usize);

#[derive(Component)]
struct BurstShard {
    burst: usize,
    shard: usize,
}

#[derive(Component)]
struct BurstSpark {
    burst: usize,
    spark: usize,
}

#[derive(Component)]
struct BurstSmoke {
    burst: usize,
    puff: usize,
}

#[derive(Component)]
struct ImpactBeam {
    event: usize,
    is_core: bool,
}

#[derive(Component)]
struct LightningSegment {
    event: usize,
    arc: usize,
    seg: usize,
}

#[derive(Component)]
struct TrailRibbon {
    slot: usize,
    mesh: Handle<Mesh>,
    last_eye: Vec3,
    last_live_head: Vec3,
    last_version: u64,
    last_half_width: f32,
    populated: bool,
}

#[derive(Component)]
struct TopRing(usize);

#[derive(Component)]
struct ImpactLight;

#[derive(Resource, Default)]
struct CrystalObstacles {
    clusters: Vec<(Vec3, f32)>,
}

#[derive(Default, Clone)]
struct ShipTrail {
    revision: u64,
    version: u64,
    points: VecDeque<Vec3>,
}

#[derive(Resource, Default)]
struct ShipTrails {
    initialized: bool,
    in_break: bool,
    last_bouts: u32,
    last_tick: u32,
    ship_count: usize,
    trails: Vec<ShipTrail>,
}

impl ShipTrails {
    fn reset_all(&mut self, ship_count: usize, bouts: u32) {
        self.trails.resize_with(ship_count, ShipTrail::default);
        self.trails.truncate(ship_count);
        for trail in &mut self.trails {
            trail.revision = 0;
            if !trail.points.is_empty() {
                trail.points.clear();
            }
            trail.version = trail.version.wrapping_add(1);
        }
        self.ship_count = ship_count;
        self.last_bouts = bouts;
        self.initialized = true;
    }

    fn record(&mut self, nebula: &Nebula) {
        let ship_count = nebula.ships.len();
        let now_break = matches!(nebula.phase, Phase::Break { .. });
        let bout_restarted = self.in_break && !now_break;
        let structural_reset = !self.initialized
            || nebula.bouts != self.last_bouts
            || nebula.tick < self.last_tick
            || ship_count != self.ship_count
            || bout_restarted;
        if structural_reset {
            self.reset_all(ship_count, nebula.bouts);
        } else if nebula.tick == self.last_tick && now_break == self.in_break {
            return;
        }
        self.in_break = now_break;
        self.last_tick = nebula.tick;
        if now_break {
            for trail in &mut self.trails {
                if !trail.points.is_empty() {
                    trail.points.clear();
                    trail.version = trail.version.wrapping_add(1);
                }
            }
            return;
        }

        for (slot, ship) in nebula.ships.iter().enumerate() {
            let trail = &mut self.trails[slot];
            if !ship.is_alive() {
                if !trail.points.is_empty() {
                    trail.points.clear();
                    trail.version = trail.version.wrapping_add(1);
                }
                continue;
            }
            let emit_pos = ship.pos - ship.basis().forward * (12.2 * ship_visual_scale(ship));
            let mut changed = false;
            if trail.revision != ship.hull_revision {
                if !trail.points.is_empty() {
                    trail.points.clear();
                    changed = true;
                }
                trail.revision = ship.hull_revision;
            }
            if let Some(&prev) = trail.points.back() {
                let dist_sq = prev.distance_squared(emit_pos);
                if dist_sq > TRAIL_TELEPORT_DIST_SQ {
                    trail.points.clear();
                    trail.points.push_back(emit_pos);
                    changed = true;
                } else if dist_sq > 144.0 {
                    let steps = (dist_sq.sqrt() / 4.5).ceil() as usize;
                    let steps = steps.clamp(2, 6);
                    for s in 1..=steps {
                        let frac = s as f32 / steps as f32;
                        trail.points.push_back(prev.lerp(emit_pos, frac));
                        while trail.points.len() > TRAIL_POINTS {
                            trail.points.pop_front();
                        }
                    }
                    changed = true;
                } else if dist_sq >= 7.5 {
                    trail.points.push_back(emit_pos);
                    while trail.points.len() > TRAIL_POINTS {
                        trail.points.pop_front();
                    }
                    changed = true;
                }
            } else {
                trail.points.push_back(emit_pos);
                changed = true;
            }
            if changed {
                trail.version = trail.version.wrapping_add(1);
            }
        }
    }
}

#[derive(Resource, Default)]
struct Art {
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    gyro_torus: Handle<Mesh>,
    plasma_lance: Handle<Mesh>,
    thruster_plume: Handle<Mesh>,
    starburst: Handle<Mesh>,
    shockwave_torus: Handle<Mesh>,
    ring_torus: Handle<Mesh>,
    ring_torus_closeup: Handle<Mesh>,
    shard_mesh: Handle<Mesh>,
    geodesic_dome: Handle<Mesh>,
    parabolic_dish: Handle<Mesh>,
    thruster_nozzle: Handle<Mesh>,
    cannon_barrel: Handle<Mesh>,
    gimbal_ring: Handle<Mesh>,
    collar_ring: Handle<Mesh>,

    brass_metal: Handle<MetallicBrassMaterial>,
    steel_metal: Handle<MetallicBrassMaterial>,
    leader_gold_trim: Handle<MetallicBrassMaterial>,
    leader_silver_trim: Handle<MetallicBrassMaterial>,
    leader_bronze_trim: Handle<MetallicBrassMaterial>,
    orb_cyan: Handle<NeuralOrbMaterial>,
    orb_magenta: Handle<NeuralOrbMaterial>,
    orb_gold: Handle<NeuralOrbMaterial>,
    orb_shocked: Handle<NeuralOrbMaterial>,
    orb_damaged: Handle<NeuralOrbMaterial>,
    muzzle_glow: Handle<StandardMaterial>,
    muzzle_flash_mat: Handle<StandardMaterial>,
    dish_core_idle: Handle<StandardMaterial>,
    dish_core_excited: Handle<StandardMaterial>,
    strut_pos: Handle<StandardMaterial>,
    strut_neg: Handle<StandardMaterial>,
    strut_forward: Handle<StandardMaterial>,
    gyro_gold: Handle<StandardMaterial>,
    bolt_core_mat: Handle<StandardMaterial>,
    bolt_sheath_mat: Handle<StandardMaterial>,
    bolt_tip_flare_mat: Handle<StandardMaterial>,
    beam_core_mat: Handle<PlasmaBeamMaterial>,
    beam_sheath_mat: Handle<PlasmaBeamMaterial>,
    flash_absorb: Handle<StandardMaterial>,
    flash_vital: Handle<StandardMaterial>,
    flash_core: Handle<StandardMaterial>,
    wave_absorb: [Handle<StandardMaterial>; FADE_TIERS],
    wave_vital: [Handle<StandardMaterial>; FADE_TIERS],
    wave_core: [Handle<StandardMaterial>; FADE_TIERS],
    shard_magenta: Handle<StandardMaterial>,
    shard_cyan: Handle<StandardMaterial>,
    shard_violet: Handle<StandardMaterial>,
    spark_absorb: Handle<StandardMaterial>,
    spark_vital: Handle<StandardMaterial>,
    spark_core: Handle<StandardMaterial>,
    spark_ember: Handle<StandardMaterial>,
    lightning_magenta: Handle<PlasmaBeamMaterial>,
    burst_smoke_mat: Handle<SmokePuffMaterial>,
    damage_smoke_mat: Handle<SmokePuffMaterial>,
    damage_spark_mat: Handle<StandardMaterial>,
    trail_starter: Handle<TrailRibbonMaterial>,
    trail_standard: Handle<TrailRibbonMaterial>,
    trail_gold: Handle<TrailRibbonMaterial>,
    trail_silver: Handle<TrailRibbonMaterial>,
    trail_bronze: Handle<TrailRibbonMaterial>,
    glass_starter: Handle<GlassDomeMaterial>,
    glass_lineages: [Handle<GlassDomeMaterial>; 4],
    dish_crystal: Handle<GlassDomeMaterial>,
    dish_crystal_excited: Handle<GlassDomeMaterial>,
    thruster_plume_outer: Handle<ThrusterPlumeMaterial>,
    thruster_plume_inner: Handle<ThrusterPlumeMaterial>,
    portal_vortex_mat: Handle<PortalVortexMaterial>,
    boundary_field_mat: Handle<BoundaryFieldMaterial>,

    bolt_pool_size: usize,
    trail_pool_ships: usize,
}

fn hdr_emissive_mat(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    emissive: LinearRgba,
    metallic: f32,
    roughness: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: base,
        emissive,
        perceptual_roughness: roughness,
        metallic,
        ..default()
    })
}

fn hdr_add_mat(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    emissive: LinearRgba,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: base,
        emissive,
        perceptual_roughness: 0.15,
        metallic: 0.0,
        alpha_mode: AlphaMode::Add,
        ..default()
    })
}

fn hdr_fade_tier_mats(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    peak_emissive: LinearRgba,
    gains: [f32; FADE_TIERS],
) -> [Handle<StandardMaterial>; FADE_TIERS] {
    let base_srgba = base.to_srgba();
    std::array::from_fn(|i| {
        let g = gains[i];
        hdr_add_mat(
            materials,
            Color::srgba(
                base_srgba.red,
                base_srgba.green,
                base_srgba.blue,
                base_srgba.alpha * g,
            ),
            LinearRgba::rgb(
                peak_emissive.red * g,
                peak_emissive.green * g,
                peak_emissive.blue * g,
            ),
        )
    })
}

fn hdr_crystal_shard_mat(
    materials: &mut Assets<StandardMaterial>,
    base: Color,
    emissive: LinearRgba,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: base,
        emissive,
        perceptual_roughness: 0.08,
        metallic: 0.16,
        alpha_mode: AlphaMode::Blend,
        ..default()
    })
}

fn strut_radius(weight: f32) -> f32 {
    (0.11 + 0.068 * weight.abs().min(1.5)).min(0.21)
}

#[derive(SystemParam)]
struct SceneAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    sky_materials: ResMut<'w, Assets<NebulaSkyMaterial>>,
    crystal_materials: ResMut<'w, Assets<CrystalMaterial>>,
    vortex_materials: ResMut<'w, Assets<PortalVortexMaterial>>,
    boundary_materials: ResMut<'w, Assets<BoundaryFieldMaterial>>,
    glass_materials: ResMut<'w, Assets<GlassDomeMaterial>>,
    thruster_materials: ResMut<'w, Assets<ThrusterPlumeMaterial>>,
    brass_materials: ResMut<'w, Assets<MetallicBrassMaterial>>,
    orb_materials: ResMut<'w, Assets<NeuralOrbMaterial>>,
    smoke_materials: ResMut<'w, Assets<SmokePuffMaterial>>,
    beam_materials: ResMut<'w, Assets<PlasmaBeamMaterial>>,
    trail_materials: ResMut<'w, Assets<TrailRibbonMaterial>>,
}

struct CrystalPalette<'a> {
    shard_mesh: &'a Handle<Mesh>,
    rock_mesh: &'a Handle<Mesh>,
    crystal_mats: &'a [Handle<CrystalMaterial>],
    rock_mat: &'a Handle<CrystalMaterial>,
}

struct CrystalClusterSpec {
    origin: Vec3,
    up_dir: Vec3,
    scale: f32,
    shard_count: usize,
    primary_mat: usize,
}

fn spawn_crystal_cluster(
    commands: &mut Commands,
    palette: &CrystalPalette<'_>,
    spec: CrystalClusterSpec,
    rng: &mut StdRng,
) {
    let cluster_rot = Quat::from_rotation_arc(Vec3::Y, spec.up_dir.normalize_or_zero());
    let rock_spin = Quat::from_rotation_y(rng.random_range(0.0..TAU));
    commands.spawn((
        Mesh3d(palette.rock_mesh.clone()),
        MeshMaterial3d(palette.rock_mat.clone()),
        Transform::from_translation(spec.origin)
            .with_rotation(cluster_rot * rock_spin)
            .with_scale(Vec3::new(
                spec.scale * 0.40,
                spec.scale * 0.56,
                spec.scale * 0.40,
            )),
        NotShadowCaster,
    ));

    let count = spec.shard_count.max(1);
    for idx in 0..count {
        let is_hero = idx == 0;
        let angle = if is_hero {
            rng.random_range(0.0..TAU)
        } else {
            let step = TAU / (count - 1).max(1) as f32;
            (idx - 1) as f32 * step + rng.random_range(-0.28..0.28)
        };
        let radial = if is_hero {
            rng.random_range(0.0..spec.scale * 0.05)
        } else {
            rng.random_range(spec.scale * 0.11..spec.scale * 0.23)
        };
        let local_offset = Vec3::new(
            angle.cos() * radial,
            -spec.scale * 0.05,
            angle.sin() * radial,
        );
        let tilt = if is_hero {
            rng.random_range(0.04..0.14)
        } else {
            rng.random_range(0.20..0.46)
        };
        let tilt_axis = Vec3::new(-angle.sin(), 0.0, angle.cos());
        let local_rot = Quat::from_axis_angle(tilt_axis, tilt)
            * Quat::from_rotation_y(rng.random_range(0.0..TAU));

        let height = if is_hero {
            spec.scale * rng.random_range(1.20..1.48)
        } else {
            spec.scale * rng.random_range(0.56..1.04)
        };
        let radius = if is_hero {
            spec.scale * rng.random_range(0.18..0.24)
        } else {
            spec.scale * rng.random_range(0.11..0.18)
        };

        let mat_idx = if is_hero || idx % 3 != 0 {
            spec.primary_mat % palette.crystal_mats.len()
        } else {
            (spec.primary_mat + 1 + (idx / 3)) % palette.crystal_mats.len()
        };

        let world_pos = spec.origin + cluster_rot * local_offset;
        commands.spawn((
            Mesh3d(palette.shard_mesh.clone()),
            MeshMaterial3d(palette.crystal_mats[mat_idx].clone()),
            Transform::from_translation(world_pos)
                .with_rotation(cluster_rot * local_rot)
                .with_scale(Vec3::new(radius, height, radius)),
            NotShadowCaster,
        ));
    }
}

fn setup(
    mut commands: Commands,
    mut art: ResMut<Art>,
    mut crystal_obstacles: ResMut<CrystalObstacles>,
    assets: SceneAssets,
) {
    let SceneAssets {
        mut meshes,
        mut materials,
        mut sky_materials,
        mut crystal_materials,
        mut vortex_materials,
        mut boundary_materials,
        mut glass_materials,
        mut thruster_materials,
        mut brass_materials,
        mut orb_materials,
        mut smoke_materials,
        mut beam_materials,
        mut trail_materials,
    } = assets;
    art.sphere = meshes.add(Sphere::new(1.0).mesh().uv(24, 16));
    art.cylinder = meshes.add(Cylinder::new(1.0, 1.0));
    art.gyro_torus = meshes.add(
        Torus::new(0.88, 1.0)
            .mesh()
            .minor_resolution(18)
            .major_resolution(48),
    );
    art.plasma_lance = meshes.add(plasma_lance_mesh());
    art.thruster_plume = meshes.add(thruster_plume_mesh());
    art.starburst = meshes.add(starburst_mesh());
    art.shockwave_torus = meshes.add(
        Torus::new(0.980, 1.0)
            .mesh()
            .minor_resolution(12)
            .major_resolution(64),
    );
    art.ring_torus = meshes.add(
        Torus::new(0.984, 1.0)
            .mesh()
            .minor_resolution(20)
            .major_resolution(72),
    );
    art.ring_torus_closeup = meshes.add(
        Torus::new(0.991, 1.0)
            .mesh()
            .minor_resolution(20)
            .major_resolution(72),
    );
    art.shard_mesh = meshes.add(crystal_splinter_mesh());
    art.geodesic_dome = meshes.add(geodesic_dome_mesh());
    art.parabolic_dish = meshes.add(parabolic_dish_mesh());
    art.thruster_nozzle = meshes.add(thruster_nozzle_mesh());
    art.cannon_barrel = meshes.add(cannon_barrel_mesh());
    art.gimbal_ring = meshes.add(gimbal_ring_mesh(0.935, 1.0, 32));
    art.collar_ring = meshes.add(gimbal_ring_mesh(0.74, 1.0, 16));

    art.brass_metal = brass_materials.add(MetallicBrassMaterial {
        base_metal: LinearRgba::rgb(0.62, 0.38, 0.06),
        highlight_metal: LinearRgba::rgb(1.42, 1.06, 0.36),
        rim_tint: LinearRgba::rgb(1.48, 1.15, 0.44),
        params: Vec4::new(0.16, 1.32, 1.24, 0.54),
    });
    art.steel_metal = brass_materials.add(MetallicBrassMaterial {
        base_metal: LinearRgba::rgb(0.14, 0.17, 0.25),
        highlight_metal: LinearRgba::rgb(0.76, 0.86, 1.04),
        rim_tint: LinearRgba::rgb(0.72, 0.86, 1.08),
        params: Vec4::new(0.20, 1.28, 1.16, 0.58),
    });
    art.leader_gold_trim = brass_materials.add(MetallicBrassMaterial {
        base_metal: LinearRgba::rgb(0.82, 0.52, 0.07),
        highlight_metal: LinearRgba::rgb(1.62, 1.24, 0.42),
        rim_tint: LinearRgba::rgb(1.58, 1.22, 0.46),
        params: Vec4::new(0.12, 1.48, 1.36, 0.68),
    });
    art.leader_silver_trim = brass_materials.add(MetallicBrassMaterial {
        base_metal: LinearRgba::rgb(0.46, 0.52, 0.64),
        highlight_metal: LinearRgba::rgb(1.32, 1.40, 1.54),
        rim_tint: LinearRgba::rgb(1.08, 1.24, 1.44),
        params: Vec4::new(0.12, 1.46, 1.38, 0.68),
    });
    art.leader_bronze_trim = brass_materials.add(MetallicBrassMaterial {
        base_metal: LinearRgba::rgb(0.68, 0.26, 0.06),
        highlight_metal: LinearRgba::rgb(1.38, 0.72, 0.24),
        rim_tint: LinearRgba::rgb(1.28, 0.66, 0.22),
        params: Vec4::new(0.15, 1.40, 1.28, 0.64),
    });
    art.orb_cyan = orb_materials.add(NeuralOrbMaterial {
        core_color: LinearRgba::rgb(0.12, 5.2, 8.8),
        rim_color: LinearRgba::rgb(0.0, 2.8, 7.2),
        params: Vec4::new(0.95, 1.85, 2.0, 0.0),
    });
    art.orb_magenta = orb_materials.add(NeuralOrbMaterial {
        core_color: LinearRgba::rgb(8.8, 0.12, 7.8),
        rim_color: LinearRgba::rgb(7.2, 0.0, 6.2),
        params: Vec4::new(0.98, 1.85, 2.0, 0.0),
    });
    art.orb_gold = orb_materials.add(NeuralOrbMaterial {
        core_color: LinearRgba::rgb(9.0, 4.6, 0.10),
        rim_color: LinearRgba::rgb(6.6, 2.2, 0.0),
        params: Vec4::new(0.95, 1.85, 2.0, 0.0),
    });
    art.orb_shocked = orb_materials.add(NeuralOrbMaterial {
        core_color: LinearRgba::rgb(10.5, 6.2, 0.45),
        rim_color: LinearRgba::rgb(7.6, 2.8, 0.02),
        params: Vec4::new(1.0, 1.9, 1.9, 0.0),
    });
    art.orb_damaged = orb_materials.add(NeuralOrbMaterial {
        core_color: LinearRgba::rgb(11.2, 1.6, 0.12),
        rim_color: LinearRgba::rgb(8.2, 0.35, 0.0),
        params: Vec4::new(1.0, 1.9, 1.9, 0.0),
    });
    art.muzzle_glow = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(248, 60, 235),
        LinearRgba::rgb(4.4, 0.12, 4.8),
        0.2,
        0.14,
    );
    art.muzzle_flash_mat = hdr_add_mat(
        &mut materials,
        Color::srgba(1.0, 0.78, 0.98, 0.95),
        LinearRgba::rgb(18.0, 6.5, 16.0),
    );
    art.dish_core_idle = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(0, 145, 225),
        LinearRgba::rgb(0.0, 2.2, 4.8),
        0.12,
        0.12,
    );
    art.dish_core_excited = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(40, 225, 255),
        LinearRgba::rgb(0.4, 4.8, 8.2),
        0.08,
        0.10,
    );
    art.strut_pos = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(0, 205, 255),
        LinearRgba::rgb(0.08, 3.1, 5.6),
        0.10,
        0.12,
    );
    art.strut_neg = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(245, 20, 220),
        LinearRgba::rgb(4.6, 0.12, 4.8),
        0.10,
        0.12,
    );
    art.strut_forward = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 182, 24),
        LinearRgba::rgb(5.4, 3.1, 0.16),
        0.12,
        0.12,
    );
    art.gyro_gold = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 204, 48),
        LinearRgba::rgb(4.8, 2.8, 0.12),
        0.88,
        0.14,
    );
    art.thruster_plume_outer = thruster_materials.add(ThrusterPlumeMaterial {
        core_color: LinearRgba::rgb(0.95, 3.60, 5.80),
        mid_color: LinearRgba::rgb(0.14, 2.25, 5.20),
        tail_color: LinearRgba::rgb(0.03, 0.62, 2.85),
        params: Vec4::new(1.75, 2.35, 0.28, 0.78),
        flow: Vec4::new(0.0, 0.68, 0.0, 0.0),
    });
    art.thruster_plume_inner = thruster_materials.add(ThrusterPlumeMaterial {
        core_color: LinearRgba::rgb(4.60, 5.60, 6.20),
        mid_color: LinearRgba::rgb(0.65, 3.45, 5.60),
        tail_color: LinearRgba::rgb(0.08, 0.95, 3.20),
        params: Vec4::new(2.05, 3.30, 0.26, 0.70),
        flow: Vec4::new(0.0, 0.45, 0.0, 0.0),
    });
    art.glass_starter = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.02, 0.18, 0.72),
        rim_color: LinearRgba::rgb(0.14, 0.92, 1.85),
        edge_color: LinearRgba::rgb(0.14, 1.08, 1.92),
        params: Vec4::new(3.0, 0.018, 0.001, 1.04),
    });
    art.glass_lineages = [
        glass_materials.add(GlassDomeMaterial {
            tint_color: LinearRgba::rgb(0.02, 0.24, 0.92),
            rim_color: LinearRgba::rgb(0.10, 1.55, 2.75),
            edge_color: LinearRgba::rgb(0.14, 1.75, 2.95),
            params: Vec4::new(3.1, 0.020, 0.001, 1.38),
        }),
        glass_materials.add(GlassDomeMaterial {
            tint_color: LinearRgba::rgb(0.46, 0.04, 0.56),
            rim_color: LinearRgba::rgb(2.55, 0.24, 2.15),
            edge_color: LinearRgba::rgb(2.75, 0.42, 2.45),
            params: Vec4::new(3.1, 0.020, 0.001, 1.38),
        }),
        glass_materials.add(GlassDomeMaterial {
            tint_color: LinearRgba::rgb(0.04, 0.34, 0.58),
            rim_color: LinearRgba::rgb(0.85, 2.15, 2.75),
            edge_color: LinearRgba::rgb(1.15, 2.35, 2.85),
            params: Vec4::new(3.1, 0.020, 0.001, 1.32),
        }),
        glass_materials.add(GlassDomeMaterial {
            tint_color: LinearRgba::rgb(0.52, 0.22, 0.01),
            rim_color: LinearRgba::rgb(2.55, 1.42, 0.08),
            edge_color: LinearRgba::rgb(2.75, 1.68, 0.22),
            params: Vec4::new(3.1, 0.020, 0.001, 1.38),
        }),
    ];
    art.dish_crystal = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.06, 0.38, 1.08),
        rim_color: LinearRgba::rgb(0.26, 1.08, 1.92),
        edge_color: LinearRgba::rgb(0.24, 1.34, 2.08),
        params: Vec4::new(2.6, 0.036, 0.088, 1.26),
    });
    art.dish_crystal_excited = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.18, 0.76, 1.44),
        rim_color: LinearRgba::rgb(0.56, 1.58, 2.24),
        edge_color: LinearRgba::rgb(0.64, 1.76, 2.38),
        params: Vec4::new(2.4, 0.040, 0.155, 1.52),
    });
    art.bolt_core_mat = hdr_emissive_mat(
        &mut materials,
        Color::srgb(1.0, 0.90, 0.99),
        LinearRgba::rgb(17.5, 5.2, 13.5),
        0.0,
        0.08,
    );
    art.bolt_sheath_mat = hdr_add_mat(
        &mut materials,
        Color::srgba(1.0, 0.35, 0.92, 0.58),
        LinearRgba::rgb(9.5, 1.0, 7.2),
    );
    art.bolt_tip_flare_mat = hdr_add_mat(
        &mut materials,
        Color::srgba(1.0, 0.92, 1.0, 0.98),
        LinearRgba::rgb(24.0, 12.0, 22.0),
    );
    art.beam_core_mat = beam_materials.add(PlasmaBeamMaterial {
        core_color: LinearRgba::rgb(18.0, 11.5, 17.0),
        sheath_color: LinearRgba::rgb(10.5, 0.9, 9.6),
        params: Vec4::new(1.0, 2.8, 1.35, 0.0),
    });
    art.beam_sheath_mat = beam_materials.add(PlasmaBeamMaterial {
        core_color: LinearRgba::rgb(8.5, 0.7, 8.0),
        sheath_color: LinearRgba::rgb(4.0, 0.14, 5.2),
        params: Vec4::new(0.88, 2.4, 1.25, 0.0),
    });
    art.flash_absorb = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(165, 250, 255, 250),
        LinearRgba::rgb(8.0, 21.0, 26.0),
    );
    art.flash_vital = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 224, 250, 254),
        LinearRgba::rgb(26.0, 12.5, 22.0),
    );
    art.flash_core = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 240, 248, 255),
        LinearRgba::rgb(28.0, 15.0, 24.0),
    );
    let wave_gains = [0.78, 0.44, 0.20, 0.07];
    art.wave_absorb = hdr_fade_tier_mats(
        &mut materials,
        Color::srgba_u8(110, 244, 255, 190),
        LinearRgba::rgb(1.4, 7.6, 11.0),
        wave_gains,
    );
    art.wave_vital = hdr_fade_tier_mats(
        &mut materials,
        Color::srgba_u8(255, 118, 238, 195),
        LinearRgba::rgb(11.5, 1.5, 8.8),
        wave_gains,
    );
    art.wave_core = hdr_fade_tier_mats(
        &mut materials,
        Color::srgba_u8(255, 214, 102, 205),
        LinearRgba::rgb(13.5, 8.2, 1.25),
        wave_gains,
    );
    art.shard_magenta = hdr_crystal_shard_mat(
        &mut materials,
        Color::srgba_u8(245, 28, 212, 220),
        LinearRgba::rgb(6.5, 0.15, 5.2),
    );
    art.shard_cyan = hdr_crystal_shard_mat(
        &mut materials,
        Color::srgba_u8(24, 232, 255, 220),
        LinearRgba::rgb(0.15, 5.5, 8.8),
    );
    art.shard_violet = hdr_crystal_shard_mat(
        &mut materials,
        Color::srgba_u8(165, 34, 255, 220),
        LinearRgba::rgb(4.2, 0.25, 8.5),
    );
    art.spark_absorb = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(165, 250, 255, 240),
        LinearRgba::rgb(2.2, 11.5, 15.0),
    );
    art.spark_vital = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 95, 235, 240),
        LinearRgba::rgb(14.0, 1.2, 11.5),
    );
    art.spark_core = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 150, 245, 245),
        LinearRgba::rgb(16.0, 3.2, 13.5),
    );
    art.spark_ember = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 162, 36, 250),
        LinearRgba::rgb(22.0, 6.2, 0.35),
    );
    art.lightning_magenta = beam_materials.add(PlasmaBeamMaterial {
        core_color: LinearRgba::rgb(15.5, 8.2, 16.5),
        sheath_color: LinearRgba::rgb(8.2, 0.9, 10.2),
        params: Vec4::new(0.95, 2.6, 1.35, 0.0),
    });
    art.burst_smoke_mat = smoke_materials.add(SmokePuffMaterial {
        smoke_color: LinearRgba::rgb(0.014, 0.010, 0.028),
        ember_tint: LinearRgba::rgb(0.10, 0.04, 0.22),
        params: Vec4::new(0.82, 0.20, 2.1, 0.02),
    });
    art.damage_smoke_mat = smoke_materials.add(SmokePuffMaterial {
        smoke_color: LinearRgba::rgb(0.014, 0.010, 0.028),
        ember_tint: LinearRgba::rgb(0.10, 0.04, 0.22),
        params: Vec4::new(0.82, 0.24, 2.1, 0.02),
    });
    art.damage_spark_mat = hdr_add_mat(
        &mut materials,
        Color::srgba(0.0, 0.0, 0.0, 1.0),
        LinearRgba::rgb(22.0, 6.2, 0.35),
    );
    art.trail_starter = trail_materials.add(TrailRibbonMaterial {
        head_color: LinearRgba::rgb(0.35, 2.25, 4.40),
        tail_color: LinearRgba::rgb(0.06, 0.72, 2.15),
        params: Vec4::new(1.08, 5.0, 1.75, 0.05),
    });
    art.trail_standard = trail_materials.add(TrailRibbonMaterial {
        head_color: LinearRgba::rgb(0.55, 3.60, 6.40),
        tail_color: LinearRgba::rgb(0.08, 1.15, 3.40),
        params: Vec4::new(1.30, 4.8, 1.65, 0.045),
    });
    art.trail_gold = trail_materials.add(TrailRibbonMaterial {
        head_color: LinearRgba::rgb(6.80, 3.95, 0.36),
        tail_color: LinearRgba::rgb(3.20, 1.35, 0.08),
        params: Vec4::new(1.35, 4.6, 1.60, 0.045),
    });
    art.trail_silver = trail_materials.add(TrailRibbonMaterial {
        head_color: LinearRgba::rgb(4.80, 5.45, 6.20),
        tail_color: LinearRgba::rgb(1.40, 2.20, 3.40),
        params: Vec4::new(1.30, 4.6, 1.60, 0.045),
    });
    art.trail_bronze = trail_materials.add(TrailRibbonMaterial {
        head_color: LinearRgba::rgb(6.20, 2.45, 0.30),
        tail_color: LinearRgba::rgb(2.60, 0.78, 0.10),
        params: Vec4::new(1.30, 4.6, 1.60, 0.045),
    });

    let sky_mesh = meshes.add(Sphere::new(2600.0).mesh().uv(48, 32));
    let sky_mat = sky_materials.add(NebulaSkyMaterial::default());
    commands.spawn((
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::IDENTITY,
        NotShadowCaster,
        NoFrustumCulling,
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(205, 235, 255),
            illuminance: KEY_LIGHT,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(0.55, -0.7, -0.45), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(245, 95, 255),
            illuminance: RIM_LIGHT,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.7, 0.35, 0.6), Vec3::Y),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb_u8(45, 225, 255),
            intensity: CYAN_VORTEX_LIGHT_INTENSITY,
            range: 1550.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -148.0, -405.0),
    ));
    commands.spawn((
        PointLight {
            color: Color::srgb_u8(165, 75, 255),
            intensity: VIOLET_ACCENT_LIGHT_INTENSITY,
            range: 1000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-320.0, 140.0, 180.0),
    ));
    commands.spawn((
        ImpactLight,
        PointLight {
            color: Color::srgb_u8(255, 138, 246),
            intensity: 0.0,
            range: IMPACT_LIGHT_RANGE,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::IDENTITY,
    ));

    let mut rng = StdRng::seed_from_u64(11);
    let dust_mats = [
        hdr_add_mat(
            &mut materials,
            Color::srgba_u8(110, 225, 255, 110),
            LinearRgba::rgb(0.18, 0.55, 0.78),
        ),
        hdr_add_mat(
            &mut materials,
            Color::srgba_u8(185, 125, 255, 105),
            LinearRgba::rgb(0.42, 0.22, 0.72),
        ),
    ];
    for i in 0..DUST_MOTE_COUNT {
        let r = rng.random_range(340.0..820.0);
        let z_u: f32 = rng.random_range(-0.85..0.85);
        let sin_t = (1.0 - z_u * z_u).max(0.0).sqrt();
        let phi = rng.random_range(0.0..TAU);
        let pos = Vec3::new(r * sin_t * phi.cos(), r * z_u, r * sin_t * phi.sin());
        let size = rng.random_range(0.45..1.05);
        commands.spawn((
            Mesh3d(art.shard_mesh.clone()),
            MeshMaterial3d(dust_mats[i % dust_mats.len()].clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(size)),
            NotShadowCaster,
        ));
    }

    let crystal_shard = meshes.add(crystal_shard_mesh());
    let crystal_rock = meshes.add(crystal_rock_base_mesh());
    let mut make_crystal_layer = |depth_layer: f32, tip_boost: f32| {
        let mats = [
            crystal_materials.add(CrystalMaterial {
                base_color: LinearRgba::rgb(0.008, 0.003, 0.042),
                tip_color: LinearRgba::rgb(0.68, 0.14, 1.28),
                rim_color: LinearRgba::rgb(0.76, 0.34, 1.55),
                params: Vec4::new(2.3, 1.08, 0.92 * tip_boost, depth_layer),
            }),
            crystal_materials.add(CrystalMaterial {
                base_color: LinearRgba::rgb(0.003, 0.012, 0.040),
                tip_color: LinearRgba::rgb(0.05, 1.05, 1.38),
                rim_color: LinearRgba::rgb(0.14, 1.32, 1.65),
                params: Vec4::new(2.2, 1.12, 0.96 * tip_boost, depth_layer),
            }),
            crystal_materials.add(CrystalMaterial {
                base_color: LinearRgba::rgb(0.004, 0.006, 0.046),
                tip_color: LinearRgba::rgb(0.18, 0.52, 1.36),
                rim_color: LinearRgba::rgb(0.16, 1.08, 1.62),
                params: Vec4::new(2.4, 1.06, 0.88 * tip_boost, depth_layer),
            }),
            crystal_materials.add(CrystalMaterial {
                base_color: LinearRgba::rgb(0.014, 0.003, 0.038),
                tip_color: LinearRgba::rgb(1.08, 0.12, 1.16),
                rim_color: LinearRgba::rgb(1.32, 0.24, 1.46),
                params: Vec4::new(2.3, 1.08, 0.92 * tip_boost, depth_layer),
            }),
        ];
        let rock = crystal_materials.add(CrystalMaterial {
            base_color: LinearRgba::rgb(0.008, 0.003, 0.024),
            tip_color: LinearRgba::rgb(0.048, 0.016, 0.125),
            rim_color: LinearRgba::rgb(0.46, 0.24, 1.18),
            params: Vec4::new(2.4, 0.78, 0.0, depth_layer),
        });
        (mats, rock)
    };
    let (fg_crystal_mats, fg_rock_mat) = make_crystal_layer(0.0, 1.32);
    let (mid_crystal_mats, mid_rock_mat) = make_crystal_layer(0.28, 1.20);
    let (far_crystal_mats, far_rock_mat) = make_crystal_layer(1.0, 0.48);

    let fg_palette = CrystalPalette {
        shard_mesh: &crystal_shard,
        rock_mesh: &crystal_rock,
        crystal_mats: &fg_crystal_mats,
        rock_mat: &fg_rock_mat,
    };
    let mid_palette = CrystalPalette {
        shard_mesh: &crystal_shard,
        rock_mesh: &crystal_rock,
        crystal_mats: &mid_crystal_mats,
        rock_mat: &mid_rock_mat,
    };
    let far_palette = CrystalPalette {
        shard_mesh: &crystal_shard,
        rock_mesh: &crystal_rock,
        crystal_mats: &far_crystal_mats,
        rock_mat: &far_rock_mat,
    };

    let cam_fwd = (AIM - EYE).normalize();
    let cam_right = cam_fwd.cross(Vec3::Y).normalize();
    let cam_up = cam_right.cross(cam_fwd).normalize();
    let cam_point =
        |cx: f32, cy: f32, depth: f32| EYE + cam_right * cx + cam_up * cy + cam_fwd * depth;

    crystal_obstacles.clusters.clear();
    let foreground_clusters = [
        CrystalClusterSpec {
            origin: cam_point(-332.0, -208.0, 316.0),
            up_dir: cam_right * 0.46 + cam_up * 0.88 - cam_fwd * 0.10,
            scale: 120.0,
            shard_count: 6,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: cam_point(-278.0, -234.0, 356.0),
            up_dir: cam_right * 0.36 + cam_up * 0.92 - cam_fwd * 0.10,
            scale: 82.0,
            shard_count: 5,
            primary_mat: 0,
        },
        CrystalClusterSpec {
            origin: cam_point(-398.0, -142.0, 396.0),
            up_dir: cam_right * 0.40 + cam_up * 0.91 - cam_fwd * 0.08,
            scale: 142.0,
            shard_count: 6,
            primary_mat: 2,
        },
        CrystalClusterSpec {
            origin: cam_point(-354.0, -238.0, 276.0),
            up_dir: cam_right * 0.52 + cam_up * 0.84 - cam_fwd * 0.12,
            scale: 102.0,
            shard_count: 5,
            primary_mat: 3,
        },
        CrystalClusterSpec {
            origin: cam_point(360.0, -248.0, 384.0),
            up_dir: -cam_right * 0.54 + cam_up * 0.83 - cam_fwd * 0.12,
            scale: 80.0,
            shard_count: 5,
            primary_mat: 3,
        },
    ];
    for spec in foreground_clusters {
        let center = spec.origin + spec.up_dir.normalize_or_zero() * (spec.scale * 0.55);
        crystal_obstacles.clusters.push((center, spec.scale * 0.85));
        spawn_crystal_cluster(&mut commands, &fg_palette, spec, &mut rng);
    }

    let floor_basalt_ridges: [(Vec3, Vec3, f32); 7] = [
        (
            Vec3::new(-248.0, -184.0, 244.0),
            Vec3::new(106.0, 48.0, 78.0),
            0.35,
        ),
        (
            Vec3::new(-162.0, -182.0, 262.0),
            Vec3::new(94.0, 44.0, 72.0),
            1.20,
        ),
        (
            Vec3::new(-78.0, -188.0, 272.0),
            Vec3::new(98.0, 40.0, 68.0),
            2.15,
        ),
        (
            Vec3::new(8.0, -190.0, 264.0),
            Vec3::new(104.0, 38.0, 74.0),
            0.80,
        ),
        (
            Vec3::new(96.0, -184.0, 248.0),
            Vec3::new(94.0, 40.0, 68.0),
            2.75,
        ),
        (
            Vec3::new(178.0, -186.0, 224.0),
            Vec3::new(86.0, 42.0, 64.0),
            1.65,
        ),
        (
            Vec3::new(-32.0, -202.0, 204.0),
            Vec3::new(130.0, 44.0, 82.0),
            0.50,
        ),
    ];
    for (origin, scale, yaw) in floor_basalt_ridges {
        commands.spawn((
            Mesh3d(crystal_rock.clone()),
            MeshMaterial3d(fg_rock_mat.clone()),
            Transform::from_translation(origin)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(scale),
            NotShadowCaster,
        ));
    }

    let floor_ridge_clusters = [
        CrystalClusterSpec {
            origin: Vec3::new(-258.0, -180.0, 238.0),
            up_dir: Vec3::new(0.54, 0.82, -0.20).normalize(),
            scale: 86.0,
            shard_count: 6,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: Vec3::new(-194.0, -176.0, 258.0),
            up_dir: Vec3::new(0.58, 0.79, -0.18).normalize(),
            scale: 58.0,
            shard_count: 5,
            primary_mat: 0,
        },
        CrystalClusterSpec {
            origin: Vec3::new(-64.0, -186.0, 270.0),
            up_dir: Vec3::new(-0.48, 0.85, -0.22).normalize(),
            scale: 46.0,
            shard_count: 4,
            primary_mat: 2,
        },
        CrystalClusterSpec {
            origin: Vec3::new(-16.0, -184.0, 256.0),
            up_dir: Vec3::new(0.38, 0.90, -0.22).normalize(),
            scale: 36.0,
            shard_count: 3,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: Vec3::new(108.0, -178.0, 246.0),
            up_dir: Vec3::new(-0.46, 0.87, -0.18).normalize(),
            scale: 48.0,
            shard_count: 4,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: Vec3::new(164.0, -184.0, 228.0),
            up_dir: Vec3::new(-0.58, 0.79, -0.18).normalize(),
            scale: 38.0,
            shard_count: 4,
            primary_mat: 3,
        },
    ];
    for spec in floor_ridge_clusters {
        let center = spec.origin + spec.up_dir.normalize_or_zero() * (spec.scale * 0.55);
        crystal_obstacles.clusters.push((center, spec.scale * 0.85));
        spawn_crystal_cluster(&mut commands, &fg_palette, spec, &mut rng);
    }

    let midground_specs: [(Vec3, Vec3, f32, usize, usize); 11] = [
        (
            Vec3::new(-775.0, -325.0, -245.0),
            Vec3::new(0.36, 0.92, 0.14),
            220.0,
            6,
            1,
        ),
        (
            Vec3::new(-755.0, -280.0, -85.0),
            Vec3::new(0.42, 0.89, -0.12),
            234.0,
            6,
            2,
        ),
        (
            Vec3::new(-648.0, -262.0, 85.0),
            Vec3::new(0.38, 0.90, -0.20),
            196.0,
            5,
            0,
        ),
        (
            Vec3::new(-865.0, -345.0, -425.0),
            Vec3::new(0.32, 0.93, 0.16),
            204.0,
            5,
            1,
        ),
        (
            Vec3::new(-855.0, -245.0, -215.0),
            Vec3::new(0.46, 0.88, 0.10),
            248.0,
            6,
            0,
        ),
        (
            Vec3::new(-915.0, -365.0, -545.0),
            Vec3::new(0.30, 0.94, 0.14),
            188.0,
            5,
            2,
        ),
        (
            Vec3::new(-558.0, -274.0, 215.0),
            Vec3::new(0.46, 0.87, -0.16),
            180.0,
            5,
            1,
        ),
        (
            Vec3::new(565.0, -398.0, -375.0),
            Vec3::new(-0.46, 0.87, 0.16),
            168.0,
            5,
            3,
        ),
        (
            Vec3::new(665.0, -365.0, -175.0),
            Vec3::new(-0.56, 0.82, -0.12),
            188.0,
            5,
            0,
        ),
        (
            Vec3::new(595.0, -352.0, 55.0),
            Vec3::new(-0.52, 0.84, -0.18),
            154.0,
            4,
            1,
        ),
        (
            Vec3::new(498.0, -412.0, -545.0),
            Vec3::new(-0.38, 0.91, 0.16),
            174.0,
            4,
            3,
        ),
    ];
    for (origin, up_raw, scale, shard_count, primary_mat) in midground_specs {
        let up_dir = up_raw.normalize();
        let center = origin + up_dir * (scale * 0.55);
        crystal_obstacles.clusters.push((center, scale * 0.85));
        spawn_crystal_cluster(
            &mut commands,
            &mid_palette,
            CrystalClusterSpec {
                origin,
                up_dir,
                scale,
                shard_count,
                primary_mat,
            },
            &mut rng,
        );
    }

    let far_specs: [(Vec3, Vec3, f32, usize, usize); 11] = [
        (
            Vec3::new(-950.0, -405.0, -1020.0),
            Vec3::new(0.38, 0.92, 0.08),
            475.0,
            6,
            0,
        ),
        (
            Vec3::new(-740.0, -445.0, -1160.0),
            Vec3::new(0.32, 0.94, 0.10),
            430.0,
            5,
            2,
        ),
        (
            Vec3::new(-545.0, -475.0, -970.0),
            Vec3::new(0.42, 0.90, 0.08),
            390.0,
            5,
            1,
        ),
        (
            Vec3::new(-355.0, -505.0, -1220.0),
            Vec3::new(0.28, 0.95, 0.08),
            365.0,
            5,
            0,
        ),
        (
            Vec3::new(-825.0, -430.0, -1320.0),
            Vec3::new(0.34, 0.93, 0.10),
            445.0,
            5,
            1,
        ),
        (
            Vec3::new(-415.0, -475.0, -1100.0),
            Vec3::new(0.36, 0.93, 0.06),
            405.0,
            5,
            3,
        ),
        (
            Vec3::new(-185.0, -555.0, -1330.0),
            Vec3::new(0.24, 0.96, 0.08),
            315.0,
            4,
            2,
        ),
        (
            Vec3::new(265.0, -565.0, -1180.0),
            Vec3::new(-0.34, 0.93, 0.08),
            275.0,
            4,
            3,
        ),
        (
            Vec3::new(515.0, -525.0, -1260.0),
            Vec3::new(-0.42, 0.90, 0.08),
            305.0,
            4,
            0,
        ),
        (
            Vec3::new(745.0, -495.0, -1040.0),
            Vec3::new(-0.46, 0.88, 0.08),
            330.0,
            4,
            1,
        ),
        (
            Vec3::new(925.0, -470.0, -1220.0),
            Vec3::new(-0.38, 0.92, 0.08),
            345.0,
            4,
            3,
        ),
    ];
    for (origin, up_raw, scale, shard_count, primary_mat) in far_specs {
        let up_dir = up_raw.normalize();
        spawn_crystal_cluster(
            &mut commands,
            &far_palette,
            CrystalClusterSpec {
                origin,
                up_dir,
                scale,
                shard_count,
                primary_mat,
            },
            &mut rng,
        );
    }

    let portal_ring = meshes.add(portal_ring_mesh(48, 205.0, 22.0, 18.0));
    let portal_upper_ring = meshes.add(portal_ring_mesh(48, 207.0, 14.0, 10.0));
    let portal_lower_ring = meshes.add(portal_ring_mesh(48, 214.0, 14.0, 10.0));
    let portal_brass_upper = meshes.add(portal_ring_mesh(48, 207.0, 4.8, 3.2));
    let portal_brass_lower = meshes.add(portal_ring_mesh(48, 215.5, 3.2, 2.2));
    let portal_pylon = meshes.add(Cuboid::new(11.0, 50.0, 18.0));
    let portal_inner_energy = meshes.add(
        Torus::new(190.5, 193.8)
            .mesh()
            .minor_resolution(14)
            .major_resolution(72),
    );
    let portal_vortex_quad = meshes.add(Plane3d::default().mesh().size(2.0, 2.0));

    let portal_stone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(20, 26, 48),
        emissive: LinearRgba::rgb(0.014, 0.042, 0.095),
        metallic: 0.78,
        perceptual_roughness: 0.34,
        ..default()
    });
    let portal_dark_stone_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(13, 17, 34),
        emissive: LinearRgba::rgb(0.008, 0.024, 0.058),
        metallic: 0.80,
        perceptual_roughness: 0.36,
        ..default()
    });
    let portal_energy_mat = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(105, 248, 255),
        LinearRgba::rgb(0.45, 2.45, 3.25),
        0.15,
        0.16,
    );
    art.portal_vortex_mat = vortex_materials.add(PortalVortexMaterial::default());

    commands
        .spawn((
            Transform::from_xyz(0.0, -148.0, -405.0).with_rotation(Quat::from_rotation_x(0.42)),
            Visibility::Inherited,
        ))
        .with_children(|portal| {
            portal.spawn((
                Mesh3d(portal_ring),
                MeshMaterial3d(portal_stone_mat.clone()),
                Transform::IDENTITY,
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_upper_ring),
                MeshMaterial3d(portal_stone_mat.clone()),
                Transform::from_xyz(0.0, 31.0, 0.0),
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_lower_ring),
                MeshMaterial3d(portal_dark_stone_mat.clone()),
                Transform::from_xyz(0.0, -18.0, 0.0),
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_brass_upper),
                MeshMaterial3d(art.brass_metal.clone()),
                Transform::from_xyz(0.0, 37.2, 0.0),
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_brass_lower),
                MeshMaterial3d(art.brass_metal.clone()),
                Transform::from_xyz(0.0, 10.5, 0.0),
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_inner_energy),
                MeshMaterial3d(portal_energy_mat),
                Transform::from_xyz(0.0, 2.0, 0.0),
                NotShadowCaster,
            ));
            portal.spawn((
                Mesh3d(portal_vortex_quad),
                MeshMaterial3d(art.portal_vortex_mat.clone()),
                Transform::from_xyz(0.0, 2.5, 0.0).with_scale(Vec3::splat(195.0)),
                NotShadowCaster,
            ));

            for i in 0..PORTAL_PYLONS {
                let angle = i as f32 * TAU / PORTAL_PYLONS as f32;
                let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
                let rot = Quat::from_rotation_y(-angle);

                portal.spawn((
                    Mesh3d(portal_pylon.clone()),
                    MeshMaterial3d(portal_dark_stone_mat.clone()),
                    Transform::from_translation(radial * 207.0 + Vec3::Y * 7.0)
                        .with_rotation(rot * Quat::from_rotation_z(-0.05)),
                    NotShadowCaster,
                ));

                let crystal_h = if i % 2 == 0 { 72.0 } else { 48.0 };
                let crystal_r = if i % 2 == 0 { 9.2 } else { 6.8 };
                let crystal_mat = mid_crystal_mats[if i % 2 == 0 { 1 } else { 0 }].clone();
                portal.spawn((
                    Mesh3d(crystal_shard.clone()),
                    MeshMaterial3d(crystal_mat),
                    Transform::from_translation(radial * 213.0 + Vec3::Y * 26.0)
                        .with_rotation(rot * Quat::from_rotation_z(-0.28))
                        .with_scale(Vec3::new(crystal_r, crystal_h, crystal_r)),
                    NotShadowCaster,
                ));
            }
        });

    let boundary_sphere = meshes.add(Sphere::new(1.0).mesh().uv(48, 32));
    art.boundary_field_mat = boundary_materials.add(BoundaryFieldMaterial::default());
    commands.spawn((
        BoundaryField,
        Mesh3d(boundary_sphere),
        MeshMaterial3d(art.boundary_field_mat.clone()),
        Transform::from_scale(Vec3::splat(ARENA_START_RADIUS)),
        NotShadowCaster,
    ));

    let boundary_mesh = meshes.add(
        Torus::new(0.997, 1.0)
            .mesh()
            .minor_resolution(12)
            .major_resolution(96),
    );
    let boundary_mat = hdr_add_mat(
        &mut materials,
        Color::srgba(0.18, 0.88, 1.0, 0.08),
        LinearRgba::rgb(0.02, 0.12, 0.18),
    );
    commands.spawn((
        BoundaryRing,
        Mesh3d(boundary_mesh),
        MeshMaterial3d(boundary_mat),
        Transform::from_scale(Vec3::splat(ARENA_START_RADIUS)),
        NotShadowCaster,
    ));

    let halo_emissives = [
        LinearRgba::rgb(3.2, 2.0, 0.18),
        LinearRgba::rgb(1.8, 2.4, 3.4),
        LinearRgba::rgb(2.6, 0.95, 0.18),
    ];
    for (rank, (r, g, b)) in RING_COLORS.into_iter().enumerate() {
        let emissive = halo_emissives
            .get(rank)
            .copied()
            .unwrap_or_else(|| LinearRgba::from(Color::srgb_u8(r, g, b)));
        commands.spawn((
            TopRing(rank),
            Mesh3d(art.ring_torus.clone()),
            MeshMaterial3d(hdr_emissive_mat(
                &mut materials,
                Color::srgb_u8(r, g, b),
                emissive,
                0.85,
                0.16,
            )),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }

    for burst in 0..MAX_VFX_BURSTS {
        commands.spawn((
            BurstFlash(burst),
            Mesh3d(art.starburst.clone()),
            MeshMaterial3d(art.flash_vital.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        commands.spawn((
            BurstWave(burst),
            Mesh3d(art.shockwave_torus.clone()),
            MeshMaterial3d(art.wave_vital[0].clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        for shard in 0..SHARDS_PER_BURST {
            commands.spawn((
                BurstShard { burst, shard },
                Mesh3d(art.shard_mesh.clone()),
                MeshMaterial3d(art.shard_magenta.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
        for spark in 0..SPARKS_PER_BURST {
            commands.spawn((
                BurstSpark { burst, spark },
                Mesh3d(art.cylinder.clone()),
                MeshMaterial3d(art.spark_vital.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
        for puff in 0..SMOKE_PUFFS_PER_BURST {
            commands.spawn((
                BurstSmoke { burst, puff },
                Mesh3d(art.sphere.clone()),
                MeshMaterial3d(art.burst_smoke_mat.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }

    for event in 0..MAX_LIGHTNING_EVENTS {
        commands.spawn((
            ImpactBeam {
                event,
                is_core: true,
            },
            Mesh3d(art.cylinder.clone()),
            MeshMaterial3d(art.beam_core_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        commands.spawn((
            ImpactBeam {
                event,
                is_core: false,
            },
            Mesh3d(art.cylinder.clone()),
            MeshMaterial3d(art.beam_sheath_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        for arc in 0..LIGHTNING_ARCS_PER_EVENT {
            for seg in 0..LIGHTNING_SEGMENTS_PER_ARC {
                commands.spawn((
                    LightningSegment { event, arc, seg },
                    Mesh3d(art.cylinder.clone()),
                    MeshMaterial3d(art.lightning_magenta.clone()),
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    NotShadowCaster,
                ));
            }
        }
    }
}

fn ensure_bolt_pool(commands: &mut Commands, art: &mut Art, needed: usize) {
    while art.bolt_pool_size < needed {
        let idx = art.bolt_pool_size;
        commands
            .spawn((
                BoltVisual(idx),
                Mesh3d(art.plasma_lance.clone()),
                MeshMaterial3d(art.bolt_core_mat.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .with_children(|bolt_root| {
                bolt_root.spawn((
                    Mesh3d(art.plasma_lance.clone()),
                    MeshMaterial3d(art.bolt_sheath_mat.clone()),
                    Transform::from_xyz(0.0, -2.0, 0.0).with_scale(Vec3::new(1.75, 1.28, 1.75)),
                    NotShadowCaster,
                ));
                bolt_root.spawn((
                    Mesh3d(art.starburst.clone()),
                    MeshMaterial3d(art.bolt_tip_flare_mat.clone()),
                    Transform::from_xyz(0.0, 3.8, 0.0).with_scale(Vec3::new(1.65, 2.35, 1.65)),
                    NotShadowCaster,
                ));
            });
        art.bolt_pool_size += 1;
    }
}

fn empty_trail_ribbon_mesh() -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3]);
    mesh
}

fn ensure_trail_pool(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    art: &mut Art,
    ship_count: usize,
) {
    while art.trail_pool_ships < ship_count {
        let slot = art.trail_pool_ships;
        let mesh = meshes.add(empty_trail_ribbon_mesh());
        commands.spawn((
            TrailRibbon {
                slot,
                mesh: mesh.clone(),
                last_eye: Vec3::splat(f32::NAN),
                last_live_head: Vec3::splat(f32::NAN),
                last_version: u64::MAX,
                last_half_width: -1.0,
                populated: false,
            },
            Mesh3d(mesh),
            MeshMaterial3d(art.trail_standard.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
            NoFrustumCulling,
        ));
        art.trail_pool_ships += 1;
    }
}

fn cylinder_between(from: Vec3, to: Vec3, radius: f32) -> Transform {
    let diff = to - from;
    let length = vec_len(diff);
    if length < 1e-5 {
        return Transform::from_translation(from).with_scale(Vec3::splat(0.0));
    }
    let dir = diff / length;
    let rot = Quat::from_rotation_arc(Vec3::Y, dir);
    Transform {
        translation: (from + to) * 0.5,
        rotation: rot,
        scale: Vec3::new(radius, length, radius),
    }
}

fn ship_is_evolved(hull: &BrainHull) -> bool {
    !hull.hidden_pods.is_empty() || !hull.gyros.is_empty() || !hull.forward_links.is_empty()
}

fn ship_visual_scale(ship: &Ship) -> f32 {
    if ship_is_evolved(&ship.hull) {
        EVOLVED_VISUAL_SCALE
    } else {
        STARTER_VISUAL_SCALE
    }
}

fn hero_camera_offset_scale(ship: &Ship) -> f32 {
    ship_visual_scale(ship) / 1.65
}

fn hull_complexity(hull: &BrainHull) -> usize {
    hull.hidden_pods.len()
        + hull.gyros.len() * 2
        + hull.forward_links.len() * 2
        + hull.gene_count.saturating_sub(52) / 6
}

fn spawn_ship_entity(commands: &mut Commands, art: &Art, slot: usize, ship: &Ship) {
    let hull = &ship.hull;
    let is_evolved = ship_is_evolved(hull);
    let glass = if !is_evolved {
        art.glass_starter.clone()
    } else {
        art.glass_lineages[slot % art.glass_lineages.len()].clone()
    };
    let frame_mat = if is_evolved {
        art.brass_metal.clone()
    } else {
        art.steel_metal.clone()
    };

    let root_tf = Transform::from_translation(ship.pos).with_rotation(ship.basis().render_quat());
    let shown = if ship.is_alive() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    commands
        .spawn((
            ShipRoot {
                slot,
                revision: ship.hull_revision,
            },
            root_tf,
            shown,
        ))
        .with_children(|ship_root| {
            ship_root
                .spawn((
                    Transform::from_scale(Vec3::splat(ship_visual_scale(ship))),
                    Visibility::Inherited,
                ))
                .with_children(|root| {
                    let spine_radius = if is_evolved { 1.32 } else { 0.96 };
                    let spine_length = if is_evolved { 23.5 } else { 22.0 };
                    root.spawn((
                        Mesh3d(art.cylinder.clone()),
                        MeshMaterial3d(art.brass_metal.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::new(spine_radius, spine_length, spine_radius)),
                        NotShadowCaster,
                    ));

                    root.spawn((
                        CoreMesh(slot),
                        Mesh3d(art.sphere.clone()),
                        MeshMaterial3d(art.orb_gold.clone()),
                        Transform::from_scale(Vec3::splat(CORE_RADIUS * 0.88)),
                        NotShadowCaster,
                    ));

                    root.spawn((
                        Mesh3d(art.collar_ring.clone()),
                        MeshMaterial3d(frame_mat.clone()),
                        Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::splat(CORE_RADIUS * 1.08)),
                        NotShadowCaster,
                    ));

                    if is_evolved {
                        let dome_r = 7.8 + (hull.hidden_pods.len().min(6) as f32) * 0.38;
                        let gimbal_r = dome_r * 1.035;

                        root.spawn((
                            Mesh3d(art.gimbal_ring.clone()),
                            MeshMaterial3d(art.brass_metal.clone()),
                            Transform::from_rotation(Quat::from_euler(
                                EulerRot::XYZ,
                                0.28,
                                0.0,
                                0.22,
                            ))
                            .with_scale(Vec3::splat(CORE_RADIUS * 1.48)),
                            NotShadowCaster,
                        ));

                        root.spawn((
                            Mesh3d(art.cylinder.clone()),
                            MeshMaterial3d(art.brass_metal.clone()),
                            Transform::from_xyz(0.0, 0.4, 0.0)
                                .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                                .with_scale(Vec3::new(0.82, 11.2, 0.82)),
                            NotShadowCaster,
                        ));

                        for collar_z in [-7.8_f32, 7.6] {
                            root.spawn((
                                Mesh3d(art.collar_ring.clone()),
                                MeshMaterial3d(art.brass_metal.clone()),
                                Transform::from_xyz(0.0, 0.0, collar_z)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::splat(2.15)),
                                NotShadowCaster,
                            ));
                        }

                        for side in [-1.0_f32, 1.0] {
                            let lobe_center = Vec3::new(side * 5.6, 0.4, 0.0);
                            root.spawn((
                                Mesh3d(art.geodesic_dome.clone()),
                                MeshMaterial3d(glass.clone()),
                                Transform::from_translation(lobe_center)
                                    .with_rotation(Quat::from_rotation_y(side * 0.35))
                                    .with_scale(Vec3::splat(dome_r)),
                                NotShadowCaster,
                            ));

                            root.spawn((
                                LeaderTrimMesh {
                                    slot,
                                    is_evolved: true,
                                },
                                Mesh3d(art.gimbal_ring.clone()),
                                MeshMaterial3d(art.brass_metal.clone()),
                                Transform::from_translation(lobe_center)
                                    .with_rotation(Quat::from_euler(
                                        EulerRot::XYZ,
                                        0.28,
                                        0.0,
                                        side * 0.20,
                                    ))
                                    .with_scale(Vec3::splat(gimbal_r)),
                                NotShadowCaster,
                            ));

                            root.spawn((
                                LeaderTrimMesh {
                                    slot,
                                    is_evolved: true,
                                },
                                Mesh3d(art.gimbal_ring.clone()),
                                MeshMaterial3d(art.brass_metal.clone()),
                                Transform::from_translation(lobe_center)
                                    .with_rotation(Quat::from_euler(
                                        EulerRot::XYZ,
                                        FRAC_PI_2 - 0.14,
                                        side * 0.36,
                                        0.0,
                                    ))
                                    .with_scale(Vec3::splat(gimbal_r * 0.992)),
                                NotShadowCaster,
                            ));
                        }

                        let barrel_y = -1.6;
                        let barrel_breech_z = -2.2;
                        let barrel_len = barrel_breech_z - MUZZLE_LOCAL.z;
                        root.spawn((
                            Mesh3d(art.cannon_barrel.clone()),
                            MeshMaterial3d(art.brass_metal.clone()),
                            Transform::from_xyz(0.0, barrel_y, barrel_breech_z)
                                .with_scale(Vec3::new(1.32, 1.32, barrel_len)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            Mesh3d(art.collar_ring.clone()),
                            MeshMaterial3d(art.steel_metal.clone()),
                            Transform::from_xyz(0.0, barrel_y, -4.4)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(1.38)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            Mesh3d(art.collar_ring.clone()),
                            MeshMaterial3d(art.muzzle_glow.clone()),
                            Transform::from_xyz(0.0, barrel_y, MUZZLE_LOCAL.z + 0.35)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(0.92)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            MuzzleFlash { slot },
                            Mesh3d(art.starburst.clone()),
                            MeshMaterial3d(art.muzzle_flash_mat.clone()),
                            Transform::from_xyz(0.0, barrel_y, MUZZLE_LOCAL.z - 0.9)
                                .with_scale(Vec3::splat(5.5)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));

                        for (side_idx, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
                            let nozzle_pos =
                                Vec3::new(side * 3.15, -0.35, OUTPUT_POSITIONS[2].z + 0.85);
                            let nozzle_rot = Quat::from_rotation_y(-side * 0.08);
                            root.spawn((
                                Mesh3d(art.thruster_nozzle.clone()),
                                MeshMaterial3d(art.steel_metal.clone()),
                                Transform::from_translation(nozzle_pos)
                                    .with_rotation(nozzle_rot)
                                    .with_scale(Vec3::splat(1.78)),
                                NotShadowCaster,
                            ));
                            root.spawn((
                                Mesh3d(art.collar_ring.clone()),
                                MeshMaterial3d(art.brass_metal.clone()),
                                Transform::from_translation(nozzle_pos - Vec3::Z * 0.82)
                                    .with_rotation(nozzle_rot * Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::splat(1.22)),
                                NotShadowCaster,
                            ));

                            let plume_base = nozzle_pos + Vec3::Z * 0.90;
                            let phase = slot as f32 * 1.3 + side_idx as f32 * 2.1;
                            root.spawn((
                                ThrusterMesh {
                                    slot,
                                    base_offset: plume_base,
                                    width_scale: 1.85,
                                    length_scale: 1.55,
                                    phase,
                                },
                                Mesh3d(art.thruster_plume.clone()),
                                MeshMaterial3d(art.thruster_plume_outer.clone()),
                                Transform::from_translation(plume_base)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::new(1.85, 14.5, 1.85)),
                                Visibility::Inherited,
                                NotShadowCaster,
                            ));
                            root.spawn((
                                ThrusterMesh {
                                    slot,
                                    base_offset: plume_base,
                                    width_scale: 0.92,
                                    length_scale: 1.08,
                                    phase: phase + 0.9,
                                },
                                Mesh3d(art.thruster_plume.clone()),
                                MeshMaterial3d(art.thruster_plume_inner.clone()),
                                Transform::from_translation(plume_base)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::new(0.92, 10.2, 0.92)),
                                Visibility::Inherited,
                                NotShadowCaster,
                            ));
                        }
                    } else {
                        let dome_r = 6.8;
                        root.spawn((
                            Mesh3d(art.geodesic_dome.clone()),
                            MeshMaterial3d(glass),
                            Transform::from_scale(Vec3::splat(dome_r)),
                            NotShadowCaster,
                        ));

                        root.spawn((
                            LeaderTrimMesh {
                                slot,
                                is_evolved: false,
                            },
                            Mesh3d(art.gimbal_ring.clone()),
                            MeshMaterial3d(art.steel_metal.clone()),
                            Transform::from_rotation(Quat::from_rotation_x(0.14))
                                .with_scale(Vec3::splat(dome_r * 1.04)),
                            NotShadowCaster,
                        ));

                        let barrel_breech_z = -2.2;
                        let barrel_len = barrel_breech_z - MUZZLE_LOCAL.z;
                        root.spawn((
                            Mesh3d(art.cannon_barrel.clone()),
                            MeshMaterial3d(art.brass_metal.clone()),
                            Transform::from_xyz(0.0, -0.5, barrel_breech_z)
                                .with_scale(Vec3::new(0.84, 0.84, barrel_len)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            Mesh3d(art.collar_ring.clone()),
                            MeshMaterial3d(art.steel_metal.clone()),
                            Transform::from_xyz(0.0, -0.5, -4.4)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(0.96)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            Mesh3d(art.collar_ring.clone()),
                            MeshMaterial3d(art.muzzle_glow.clone()),
                            Transform::from_xyz(0.0, -0.5, MUZZLE_LOCAL.z + 0.35)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(0.68)),
                            NotShadowCaster,
                        ));
                        root.spawn((
                            MuzzleFlash { slot },
                            Mesh3d(art.starburst.clone()),
                            MeshMaterial3d(art.muzzle_flash_mat.clone()),
                            Transform::from_xyz(0.0, -0.5, MUZZLE_LOCAL.z - 0.8)
                                .with_scale(Vec3::splat(4.5)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));

                        let nozzle_pos =
                            Vec3::new(0.0, 0.0, OUTPUT_POSITIONS[2].z + OUTPUT_RADIUS + 0.55);
                        root.spawn((
                            Mesh3d(art.thruster_nozzle.clone()),
                            MeshMaterial3d(art.steel_metal.clone()),
                            Transform::from_translation(nozzle_pos).with_scale(Vec3::splat(1.58)),
                            NotShadowCaster,
                        ));

                        let plume_base = nozzle_pos + Vec3::Z * 0.80;
                        let phase = slot as f32 * 1.3;
                        root.spawn((
                            ThrusterMesh {
                                slot,
                                base_offset: plume_base,
                                width_scale: 1.55,
                                length_scale: 1.28,
                                phase,
                            },
                            Mesh3d(art.thruster_plume.clone()),
                            MeshMaterial3d(art.thruster_plume_outer.clone()),
                            Transform::from_translation(plume_base)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::new(1.55, 12.2, 1.55)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ));
                        root.spawn((
                            ThrusterMesh {
                                slot,
                                base_offset: plume_base,
                                width_scale: 0.76,
                                length_scale: 0.88,
                                phase: phase + 0.9,
                            },
                            Mesh3d(art.thruster_plume.clone()),
                            MeshMaterial3d(art.thruster_plume_inner.clone()),
                            Transform::from_translation(plume_base)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::new(0.76, 8.2, 0.76)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ));
                    }

                    for idx in 0..DAMAGE_SMOKE_COUNT {
                        root.spawn((
                            DamageSmoke { slot, idx },
                            Mesh3d(art.sphere.clone()),
                            MeshMaterial3d(art.damage_smoke_mat.clone()),
                            Transform::IDENTITY,
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                    }
                    for idx in 0..DAMAGE_SPARK_COUNT {
                        root.spawn((
                            DamageSpark { slot, idx },
                            Mesh3d(art.starburst.clone()),
                            MeshMaterial3d(art.damage_spark_mat.clone()),
                            Transform::IDENTITY,
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                    }

                    let dish_scale_mult = if is_evolved { 1.44 } else { 1.14 };
                    for dish in 0..DISH_COUNT {
                        if !hull.dish_mounted(dish) {
                            continue;
                        }
                        let r = hull.dish_radii[dish] * dish_scale_mult;
                        root.spawn((
                            DishMesh { slot, dish },
                            Mesh3d(art.parabolic_dish.clone()),
                            MeshMaterial3d(art.dish_crystal.clone()),
                            Transform::from_translation(DISH_POSITIONS[dish])
                                .with_scale(Vec3::splat(r)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ))
                        .with_children(|dish_node| {
                            dish_node.spawn((
                                Mesh3d(art.collar_ring.clone()),
                                MeshMaterial3d(frame_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 0.34)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::splat(0.38)),
                                NotShadowCaster,
                            ));
                            dish_node.spawn((
                                DishCoreMesh { slot, dish },
                                Mesh3d(art.sphere.clone()),
                                MeshMaterial3d(art.dish_core_idle.clone()),
                                Transform::from_xyz(0.0, 0.0, -0.10).with_scale(Vec3::splat(0.22)),
                                NotShadowCaster,
                            ));
                        });
                    }

                    for (output, &pos) in OUTPUT_POSITIONS.iter().enumerate() {
                        let orb_mat = if output.is_multiple_of(2) {
                            art.orb_cyan.clone()
                        } else {
                            art.orb_magenta.clone()
                        };
                        root.spawn((
                            OutputMesh { slot, output },
                            Mesh3d(art.sphere.clone()),
                            MeshMaterial3d(orb_mat),
                            Transform::from_translation(pos)
                                .with_scale(Vec3::splat(OUTPUT_RADIUS * 0.86)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ))
                        .with_children(|pod_node| {
                            pod_node.spawn((
                                Mesh3d(art.collar_ring.clone()),
                                MeshMaterial3d(frame_mat.clone()),
                                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::splat(1.24)),
                                NotShadowCaster,
                            ));
                        });
                    }

                    for (hidden, pod) in hull.hidden_pods.iter().enumerate() {
                        let orb_mat = match hidden % 3 {
                            0 => art.orb_magenta.clone(),
                            1 => art.orb_cyan.clone(),
                            _ => art.orb_gold.clone(),
                        };
                        root.spawn((
                            HiddenPodMesh { slot, hidden },
                            Mesh3d(art.sphere.clone()),
                            MeshMaterial3d(orb_mat),
                            Transform::from_translation(pod.local_pos)
                                .with_scale(Vec3::splat(HIDDEN_RADIUS * 0.88)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ))
                        .with_children(|pod_node| {
                            pod_node.spawn((
                                Mesh3d(art.collar_ring.clone()),
                                MeshMaterial3d(art.brass_metal.clone()),
                                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::splat(1.26)),
                                NotShadowCaster,
                            ));
                        });
                    }

                    for (index, strut) in hull.synapses.iter().enumerate() {
                        let from_pos = hull.endpoint_pos(strut.from);
                        let to_pos = hull.endpoint_pos(strut.to);
                        let mat = if strut.is_forward_jumper {
                            art.strut_forward.clone()
                        } else if strut.weight >= 0.0 {
                            art.strut_pos.clone()
                        } else {
                            art.strut_neg.clone()
                        };
                        let radius = strut_radius(strut.weight);
                        root.spawn((
                            StrutMesh {
                                slot,
                                index,
                                from: strut.from,
                                to: strut.to,
                            },
                            Mesh3d(art.cylinder.clone()),
                            MeshMaterial3d(mat),
                            cylinder_between(from_pos, to_pos, radius),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ));
                    }

                    for (g_idx, link) in hull.gyros.iter().enumerate() {
                        let center = hull.source_pos(link.source);
                        let r = match link.source {
                            SourcePod::Output(_) => OUTPUT_RADIUS * 1.45,
                            SourcePod::Hidden(_) => HIDDEN_RADIUS * 1.4,
                        };
                        root.spawn((
                            GyroMesh {
                                slot,
                                source: link.source,
                                phase: g_idx as f32 * 1.1,
                            },
                            Mesh3d(art.gyro_torus.clone()),
                            MeshMaterial3d(art.gyro_gold.clone()),
                            Transform::from_translation(center).with_scale(Vec3::splat(r)),
                            Visibility::Inherited,
                            NotShadowCaster,
                        ));
                    }
                });
        });
}

type BoundaryFilter = Or<(With<BoundaryRing>, With<BoundaryField>)>;

fn sync_boundary(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut boundaries: Query<&mut Transform, BoundaryFilter>,
    mut boundary_materials: ResMut<Assets<BoundaryFieldMaterial>>,
    mut vortex_materials: ResMut<Assets<PortalVortexMaterial>>,
    mut thruster_materials: ResMut<Assets<ThrusterPlumeMaterial>>,
    mut beam_materials: ResMut<Assets<PlasmaBeamMaterial>>,
) {
    let radius = game.world.current_radius.max(1.0);
    let scale = Vec3::splat(radius);
    for mut tf in &mut boundaries {
        if tf.scale != scale {
            tf.scale = scale;
        }
    }

    let shrink_progress = (1.0 - radius / ARENA_START_RADIUS).clamp(0.0, 1.0);
    let field_time = game.world.tick as f32 * 0.04;
    if let Some(mut mat) = boundary_materials.get_mut(&art.boundary_field_mat) {
        mat.params.x = shrink_progress;
        mat.params.y = field_time;
    }

    if let Some(mut mat) = vortex_materials.get_mut(&art.portal_vortex_mat) {
        mat.params.x = game.world.tick as f32 * 0.035;
    }

    let plume_time = game.world.tick as f32 * 0.16;
    for handle in [&art.thruster_plume_outer, &art.thruster_plume_inner] {
        if let Some(mut mat) = thruster_materials.get_mut(handle) {
            mat.flow.x = plume_time;
        }
    }

    let beam_time = game.world.tick as f32 * 0.24;
    for handle in [
        &art.beam_core_mat,
        &art.beam_sheath_mat,
        &art.lightning_magenta,
    ] {
        if let Some(mut mat) = beam_materials.get_mut(handle) {
            mat.params.w = beam_time;
        }
    }
}

fn sync_ships(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut commands: Commands,
    mut roots: Query<(Entity, &ShipRoot, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let mut alive_root = vec![false; nebula.ships.len()];
    for (entity, root, mut tf, mut vis) in &mut roots {
        match nebula.ships.get(root.slot) {
            Some(ship) if ship.hull_revision == root.revision => {
                alive_root[root.slot] = true;
                let target_tf =
                    Transform::from_translation(ship.pos).with_rotation(ship.basis().render_quat());
                tf.set_if_neq(target_tf);
                let target_vis = if ship.is_alive() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                vis.set_if_neq(target_vis);
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    for (slot, ship) in nebula.ships.iter().enumerate() {
        if !alive_root[slot] {
            spawn_ship_entity(&mut commands, &art, slot, ship);
        }
    }
}

fn source_alive(ship: &Ship, src: SourcePod) -> bool {
    src.is_alive(&ship.output_alive, &ship.hidden_alive) && ship.is_alive()
}

fn sync_cores(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut cores: Query<(&CoreMesh, &mut MeshMaterial3d<NeuralOrbMaterial>)>,
) {
    let nebula = &game.world;
    for (core, mut mat) in &mut cores {
        let Some(ship) = nebula.ships.get(core.0) else {
            continue;
        };
        let want = if ship.core_hits > 0 {
            &art.orb_damaged
        } else {
            &art.orb_gold
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

fn dish_sense_energy(ship: &Ship, dish: usize) -> f32 {
    let start = dish * 3;
    let end = if dish == 3 { 11 } else { start + 3 };
    ship.last_senses[start..end]
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f32, f32::max)
}

fn sync_dishes(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut dishes: Query<(
        &DishMesh,
        &mut Visibility,
        &mut MeshMaterial3d<GlassDomeMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (dish, mut vis, mut mat) in &mut dishes {
        let Some(ship) = nebula.ships.get(dish.slot) else {
            continue;
        };
        let alive = ship.dish_alive[dish.dish];
        vis.set_if_neq(if alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if alive {
            let want = if dish_sense_energy(ship, dish.dish) > 0.35 {
                &art.dish_crystal_excited
            } else {
                &art.dish_crystal
            };
            if mat.0 != *want {
                mat.0 = want.clone();
            }
        }
    }
}

fn sync_dish_cores(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut cores: Query<(&DishCoreMesh, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let nebula = &game.world;
    for (core, mut mat) in &mut cores {
        let Some(ship) = nebula.ships.get(core.slot) else {
            continue;
        };
        if !ship.dish_alive[core.dish] {
            continue;
        }
        let want = if dish_sense_energy(ship, core.dish) > 0.35 {
            &art.dish_core_excited
        } else {
            &art.dish_core_idle
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

fn sync_leader_trim(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut trims: Query<(&LeaderTrimMesh, &mut MeshMaterial3d<MetallicBrassMaterial>)>,
) {
    let top = game.top(0, RING_COLORS.len());
    let mut leader_slots: [Option<usize>; 3] = [None; 3];
    for (rank, &specimen) in top.iter().take(3).enumerate() {
        let slot = game.actor(0, specimen);
        if game.world.ships.get(slot).is_some_and(Ship::is_alive) {
            leader_slots[rank] = Some(slot);
        }
    }
    for (trim, mut mat) in &mut trims {
        let want = if leader_slots[0] == Some(trim.slot) {
            &art.leader_gold_trim
        } else if leader_slots[1] == Some(trim.slot) {
            &art.leader_silver_trim
        } else if leader_slots[2] == Some(trim.slot) {
            &art.leader_bronze_trim
        } else if trim.is_evolved {
            &art.brass_metal
        } else {
            &art.steel_metal
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

fn sync_outputs(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut outputs: Query<(
        &OutputMesh,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<NeuralOrbMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (out, mut tf, mut vis, mut mat) in &mut outputs {
        let Some(ship) = nebula.ships.get(out.slot) else {
            continue;
        };
        let alive = ship.output_alive[out.output];
        vis.set_if_neq(if alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if alive {
            let want = if ship.shock_ticks > 0 {
                &art.orb_shocked
            } else if out.output.is_multiple_of(2) {
                &art.orb_cyan
            } else {
                &art.orb_magenta
            };
            if mat.0 != *want {
                mat.0 = want.clone();
            }
            let pulse = 1.0 + 0.18 * ship.last_controls[out.output].abs().clamp(0.0, 1.0);
            let target_scale = Vec3::splat(OUTPUT_RADIUS * 0.86 * pulse);
            if (tf.scale - target_scale).length_squared() > 1e-6 {
                tf.scale = target_scale;
            }
        }
    }
}

fn sync_hiddens(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut hiddens: Query<(
        &HiddenPodMesh,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<NeuralOrbMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (hid, mut tf, mut vis, mut mat) in &mut hiddens {
        let Some(ship) = nebula.ships.get(hid.slot) else {
            continue;
        };
        let alive = ship.hidden_alive.get(hid.hidden).copied().unwrap_or(false);
        vis.set_if_neq(if alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if alive {
            let want = if ship.shock_ticks > 0 {
                &art.orb_shocked
            } else {
                match hid.hidden % 3 {
                    0 => &art.orb_magenta,
                    1 => &art.orb_cyan,
                    _ => &art.orb_gold,
                }
            };
            if mat.0 != *want {
                mat.0 = want.clone();
            }
            let ctrl = ship.last_controls[hid.hidden % CONTROL_COUNT]
                .abs()
                .clamp(0.0, 1.0);
            let target_scale = Vec3::splat(HIDDEN_RADIUS * 0.88 * (1.0 + 0.12 * ctrl));
            if (tf.scale - target_scale).length_squared() > 1e-6 {
                tf.scale = target_scale;
            }
        }
    }
}

fn sync_struts(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut struts: Query<(
        &StrutMesh,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (strut, mut tf, mut vis, mut mat) in &mut struts {
        let Some(ship) = nebula.ships.get(strut.slot) else {
            continue;
        };
        let alive = ship.is_alive()
            && strut
                .from
                .is_alive(&ship.dish_alive, &ship.output_alive, &ship.hidden_alive)
            && strut
                .to
                .is_alive(&ship.dish_alive, &ship.output_alive, &ship.hidden_alive);
        vis.set_if_neq(if alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if alive && let Some(edge) = ship.hull.synapses.get(strut.index) {
            let want = if edge.is_forward_jumper {
                &art.strut_forward
            } else if edge.weight >= 0.0 {
                &art.strut_pos
            } else {
                &art.strut_neg
            };
            if mat.0 != *want {
                mat.0 = want.clone();
            }
            let radius = strut_radius(edge.weight);
            if (tf.scale.x - radius).abs() > 1e-5 {
                tf.scale.x = radius;
                tf.scale.z = radius;
            }
        }
    }
}

fn sync_gyros(
    game: Res<Game<Nebula>>,
    mut gyros: Query<(&GyroMesh, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let tick_angle = nebula.tick as f32 * 0.09;
    for (gyro, mut tf, mut vis) in &mut gyros {
        let Some(ship) = nebula.ships.get(gyro.slot) else {
            continue;
        };
        let alive = source_alive(ship, gyro.source);
        vis.set_if_neq(if alive {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if alive {
            tf.rotation = Quat::from_euler(
                EulerRot::XYZ,
                tick_angle + gyro.phase,
                tick_angle * 0.7 - gyro.phase,
                0.35,
            );
        }
    }
}

fn hash_unit(seed: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x as f64 / u64::MAX as f64) as f32
}

fn hash_signed(seed: u64) -> f32 {
    hash_unit(seed) * 2.0 - 1.0
}

fn sync_thrusters(
    game: Res<Game<Nebula>>,
    view: Res<BenchView>,
    cameras: Query<&Transform, (With<Camera3d>, Without<ThrusterMesh>)>,
    mut thrusters: Query<(&ThrusterMesh, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let tick_f = nebula.tick as f32;
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let hero_slot = (*view == BenchView::Hero)
        .then(|| hero_target_ship(&game).map(|(slot, _)| slot))
        .flatten();
    for (thruster, mut tf, mut vis) in &mut thrusters {
        let Some(ship) = nebula.ships.get(thruster.slot) else {
            continue;
        };
        let thrust = ship.last_controls[2].max(0.0);
        let cruise = 0.38 + (vec_len(ship.vel) / 2.8).clamp(0.0, 0.45);
        let drive = thrust.max(cruise);
        let active = ship.is_alive() && drive > 0.05;
        vis.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if active {
            let mult = if ship.output_alive[2] { 1.0 } else { 0.48 };
            let pulse = 0.90 + 0.14 * (tick_f * 0.85 + thruster.phase).sin();
            let cam_dist = eye.distance(ship.pos);
            let closeup_scale = if hero_slot == Some(thruster.slot) {
                1.0
            } else if *view == BenchView::Impact {
                let t = ((cam_dist - 80.0) / 110.0).clamp(0.0, 1.0);
                0.31 + 0.11 * t
            } else if cam_dist < 155.0 {
                let t = ((cam_dist - 80.0) / 75.0).clamp(0.0, 1.0);
                0.36 + 0.64 * t
            } else {
                1.0
            };
            let len = (14.0 + 18.0 * drive) * mult * thruster.length_scale * pulse * closeup_scale;
            let width_mult = 0.82 + 0.18 * closeup_scale;
            let width = thruster.width_scale * mult * (1.02 + 0.28 * drive) * width_mult;
            tf.scale = Vec3::new(width, len, width);
            tf.translation = thruster.base_offset;
        }
    }
}

fn sync_muzzle_flashes(
    game: Res<Game<Nebula>>,
    mut flashes: Query<(&MuzzleFlash, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let trigger_min = FIRE_COOLDOWN.saturating_sub(2);
    for (flash, mut tf, mut vis) in &mut flashes {
        let Some(ship) = nebula.ships.get(flash.slot) else {
            continue;
        };
        let active = ship.is_alive() && ship.cooldown >= trigger_min;
        vis.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if active {
            let freshness = (ship.cooldown - trigger_min) as f32 / 2.0;
            let scale = 3.4 + 3.8 * freshness;
            let spin = nebula.tick as f32 * 0.9 + flash.slot as f32 * 1.7;
            tf.rotation = Quat::from_euler(EulerRot::XYZ, spin * 0.6, spin * 0.4, spin);
            tf.scale = Vec3::new(scale, scale, scale * 1.35);
        }
    }
}

fn sync_damage_smoke(
    game: Res<Game<Nebula>>,
    mut puffs: Query<(&DamageSmoke, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    for (puff, mut tf, mut vis) in &mut puffs {
        let Some(ship) = nebula.ships.get(puff.slot) else {
            continue;
        };
        let wounded = ship.is_alive() && (ship.core_hits > 0 || ship.vital_lost > 0);
        vis.set_if_neq(if wounded {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if wounded {
            let severity = (f32::from(ship.core_hits) + f32::from(ship.vital_lost) * 0.65).min(2.5);
            let cycle = 36_u32;
            let phase_tick = (nebula.tick + (puff.slot as u32 * 7) + (puff.idx as u32 * 9)) % cycle;
            let t = phase_tick as f32 / cycle as f32;
            let basis = ship.basis();
            let vel_aft_world = -ship.vel;
            let local_aft = Vec3::new(
                vel_aft_world.dot(basis.right),
                vel_aft_world.dot(basis.up),
                -vel_aft_world.dot(basis.forward),
            );
            let drift_dir = (Vec3::Z * 1.35 + local_aft * 0.35).normalize_or_zero();
            let side_angle = puff.idx as f32 * 1.65 + t * 2.4;
            let swirl = Vec3::new(
                side_angle.cos() * (1.2 + 2.4 * t),
                0.8 + side_angle.sin() * (0.9 + 1.8 * t),
                0.0,
            );
            let pos = drift_dir * (2.6 + 22.0 * t) + swirl * 0.72;
            let envelope = (t * 4.5).min(1.0) * ((1.0 - t) * 3.2).min(1.0);
            let radius = (2.1 + 3.8 * t) * envelope.max(0.16) * (0.85 + 0.24 * severity);
            let rot = Quat::from_euler(EulerRot::XYZ, t * 2.8, t * 2.1 + puff.idx as f32, t * 1.4);
            tf.set_if_neq(
                Transform::from_translation(pos)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(radius * 1.05, radius * 0.86, radius * 1.38)),
            );
        }
    }
}

fn sync_damage_sparks(
    game: Res<Game<Nebula>>,
    mut sparks: Query<(&DamageSpark, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    for (spark, mut tf, mut vis) in &mut sparks {
        let Some(ship) = nebula.ships.get(spark.slot) else {
            continue;
        };
        let wounded = ship.is_alive() && (ship.core_hits > 0 || ship.vital_lost > 0);
        if !wounded {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let cycle = 24_u32;
        let phase_tick = (nebula.tick + (spark.slot as u32 * 5) + (spark.idx as u32 * 6)) % cycle;
        let t = phase_tick as f32 / cycle as f32;
        let seed = ((nebula.tick / cycle) as u64)
            .wrapping_mul(31)
            .wrapping_add(spark.slot as u64 * 17)
            .wrapping_add(spark.idx as u64 * 7);
        let basis = ship.basis();
        let vel_aft_world = -ship.vel;
        let local_aft = Vec3::new(
            vel_aft_world.dot(basis.right),
            vel_aft_world.dot(basis.up),
            -vel_aft_world.dot(basis.forward),
        );
        let drift_dir = (Vec3::Z * 1.4 + local_aft * 0.35).normalize_or_zero();
        let spread = Vec3::new(
            hash_signed(seed + 1) * (1.8 + 4.4 * t),
            0.5 + hash_signed(seed + 2) * (1.4 + 3.2 * t),
            0.0,
        );
        let pos = drift_dir * (2.2 + 20.0 * t) + spread;
        let fade = (1.0 - t).max(0.24);
        let ember_r = (0.48 + hash_unit(seed + 4) * 0.34) * (0.68 + 0.32 * fade);
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            hash_unit(seed + 5) * TAU + t * 4.0,
            hash_unit(seed + 6) * TAU - t * 3.0,
            hash_unit(seed + 7) * TAU,
        );
        tf.set_if_neq(
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(Vec3::new(ember_r * 1.35, ember_r * 3.1, ember_r * 1.35)),
        );
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_bolts(
    game: Res<Game<Nebula>>,
    mut art: ResMut<Art>,
    mut commands: Commands,
    mut visuals: Query<(&BoltVisual, &mut Transform, &mut Visibility)>,
) {
    let bolts = &game.world.bolts;
    let initial_target = game.world.ships.len() * (BOLT_TTL / FIRE_COOLDOWN + 1) as usize;
    let needed = bolts.len().max(initial_target);
    ensure_bolt_pool(&mut commands, &mut art, needed);

    let lance_scale = Vec3::new(BOLT_RADIUS * 0.72, 1.0, BOLT_RADIUS * 0.72);
    for (visual, mut tf, mut vis) in &mut visuals {
        match bolts.get(visual.0) {
            Some(bolt) => {
                let dir = unit_or_zero(bolt.vel);
                let rot = if dir.length_squared() > 1e-6 {
                    Quat::from_rotation_arc(Vec3::Y, dir)
                } else {
                    Quat::IDENTITY
                };
                tf.set_if_neq(
                    Transform::from_translation(bolt.pos)
                        .with_rotation(rot)
                        .with_scale(lance_scale),
                );
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn recent_combat_events(nebula: &Nebula) -> Vec<&CombatEvent> {
    nebula
        .events
        .iter()
        .rev()
        .filter(|ev| {
            let lifetime = if ev.kind == EventKind::Destroy {
                DESTROY_LIFETIME
            } else {
                SHARD_LIFETIME
            };
            nebula.tick.saturating_sub(ev.tick) < lifetime
        })
        .take(MAX_VFX_BURSTS)
        .collect()
}

fn fib_sphere_direction(seed: u64, index: usize, total: usize) -> Vec3 {
    let idx = (seed as usize).wrapping_mul(17).wrapping_add(index);
    let y = 1.0 - 2.0 * ((index as f32 + 0.5) / total.max(1) as f32);
    let r = (1.0 - y * y).max(0.0).sqrt();
    let theta = idx as f32 * 2.399_963_1;
    Vec3::new(theta.cos() * r, y, theta.sin() * r)
}

fn sync_vfx_flashes(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    cameras: Query<&Transform, (With<Camera3d>, Without<BurstFlash>)>,
    mut flashes: Query<(
        &BurstFlash,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let recent = recent_combat_events(nebula);
    for (flash, mut tf, mut vis, mut mat) in &mut flashes {
        let Some(&ev) = recent.get(flash.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let flash_cap = if ev.kind == EventKind::Destroy {
            FLASH_LIFETIME + 2
        } else {
            FLASH_LIFETIME
        };
        if age >= flash_cap {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let frac = 1.0 - age as f32 / flash_cap as f32;
        let wide_boost = (eye.distance(ev.pos) / 260.0).clamp(1.0, 1.45);
        let max_r = match ev.kind {
            EventKind::Absorb => 14.8,
            EventKind::Vital => 22.8,
            EventKind::Core => 28.0,
            EventKind::Destroy => 36.5,
        } * wide_boost;
        let snap = match age {
            0..=1 => 1.0,
            2 => 0.92,
            3 => 0.84,
            _ => frac.powf(0.85),
        };
        let radius = max_r * snap;
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            hash_unit(ev.id.wrapping_mul(13)) * TAU + age as f32 * 0.22,
            hash_unit(ev.id.wrapping_mul(29)) * TAU - age as f32 * 0.18,
            hash_unit(ev.id.wrapping_mul(43)) * TAU,
        );
        tf.set_if_neq(
            Transform::from_translation(ev.pos)
                .with_rotation(rot)
                .with_scale(Vec3::splat(radius.max(0.1))),
        );
        let want = match ev.kind {
            EventKind::Absorb => &art.flash_absorb,
            EventKind::Vital => &art.flash_vital,
            EventKind::Core | EventKind::Destroy => &art.flash_core,
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_vfx_waves(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    cameras: Query<&Transform, (With<Camera3d>, Without<BurstWave>)>,
    mut waves: Query<(
        &BurstWave,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let recent = recent_combat_events(nebula);
    for (wave, mut tf, mut vis, mut mat) in &mut waves {
        let Some(&ev) = recent.get(wave.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let lifetime = if ev.kind == EventKind::Destroy {
            WAVE_DESTROY_LIFETIME
        } else {
            WAVE_LIFETIME
        };
        if age >= lifetime {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let progress = age as f32 / lifetime as f32;
        let max_r = match ev.kind {
            EventKind::Absorb => 18.0,
            EventKind::Vital => 26.0,
            EventKind::Core => 28.0,
            EventKind::Destroy => 46.0,
        };
        let ease = 1.0 - (1.0 - progress).powi(2);
        let radius = 3.0 + (max_r - 3.0) * ease;
        let mut target = billboard_ring_transform_from(ev.pos, radius, eye);
        let tilt_x = hash_signed(ev.id.wrapping_mul(19)) * 0.28;
        let tilt_z = hash_signed(ev.id.wrapping_mul(37)) * 0.28;
        target.rotation *= Quat::from_euler(EulerRot::XYZ, tilt_x, 0.0, tilt_z);
        target.scale.y *= (1.0 - 0.58 * progress).max(0.22);
        tf.set_if_neq(target);

        let tier = ((progress * FADE_TIERS as f32) as usize).min(FADE_TIERS - 1);
        let want = match ev.kind {
            EventKind::Absorb => &art.wave_absorb[tier],
            EventKind::Vital => &art.wave_vital[tier],
            EventKind::Core | EventKind::Destroy => &art.wave_core[tier],
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_vfx_shards(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut shards: Query<(
        &BurstShard,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    let recent = recent_combat_events(nebula);
    for (shard, mut tf, mut vis, mut mat) in &mut shards {
        let Some(&ev) = recent.get(shard.burst) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let lifetime = if ev.kind == EventKind::Destroy {
            DESTROY_LIFETIME
        } else {
            SHARD_LIFETIME
        };
        if age >= lifetime {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let progress = age as f32 / lifetime as f32;
        let seed = ev.id.wrapping_mul(41).wrapping_add(shard.shard as u64 * 13);
        let dir = fib_sphere_direction(ev.id, shard.shard, SHARDS_PER_BURST);
        let speed_jitter = 0.72 + 0.66 * hash_unit(seed);
        let base_speed = if ev.kind == EventKind::Destroy {
            1.75
        } else {
            1.15
        };
        let pos = ev.pos + dir * (3.2 + age as f32 * base_speed * speed_jitter);
        let base_size = if ev.kind == EventKind::Destroy {
            3.6
        } else {
            2.5
        };
        let size = (1.0 - progress.powf(1.4)) * base_size * (0.68 + 0.56 * hash_unit(seed + 1));
        let spin_x = (0.18 + 0.24 * hash_unit(seed + 2)) * age as f32 + hash_unit(seed + 3) * TAU;
        let spin_y = (0.14 + 0.22 * hash_unit(seed + 4)) * age as f32 + hash_unit(seed + 5) * TAU;
        let spin_z = (0.12 + 0.18 * hash_unit(seed + 6)) * age as f32;
        let rot = Quat::from_euler(EulerRot::XYZ, spin_x, spin_y, spin_z);
        let s = size.max(0.06);
        tf.set_if_neq(
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(Vec3::new(s * 0.78, s * 1.48, s * 0.58)),
        );
        let want = match ev.kind {
            EventKind::Absorb => match (ev.id as usize + shard.shard) % 3 {
                0 | 1 => &art.shard_cyan,
                _ => &art.shard_violet,
            },
            EventKind::Vital | EventKind::Core | EventKind::Destroy => {
                match (ev.id as usize + shard.shard) % 3 {
                    0 => &art.shard_magenta,
                    1 => &art.shard_cyan,
                    _ => &art.shard_violet,
                }
            }
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_vfx_sparks(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut sparks: Query<(
        &BurstSpark,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    let recent = recent_combat_events(nebula);
    for (spark, mut tf, mut vis, mut mat) in &mut sparks {
        let Some(&ev) = recent.get(spark.burst) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let lifetime = if ev.kind == EventKind::Destroy {
            SPARK_DESTROY_LIFETIME
        } else {
            SPARK_LIFETIME
        };
        if age >= lifetime {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let progress = age as f32 / lifetime as f32;
        let seed = ev.id.wrapping_mul(67).wrapping_add(spark.spark as u64 * 23);
        let dir = fib_sphere_direction(ev.id.wrapping_add(7), spark.spark, SPARKS_PER_BURST);
        let speed_jitter = 0.80 + 0.55 * hash_unit(seed);
        let base_speed = if ev.kind == EventKind::Destroy {
            3.15
        } else {
            2.10
        };
        let pos = ev.pos + dir * (age as f32 * base_speed * speed_jitter);
        let rot = Quat::from_rotation_arc(Vec3::Y, dir);
        let fade = (1.0 - progress).max(0.08);
        let streak_len = (5.2 + 4.4 * hash_unit(seed + 1)) * fade;
        let streak_r = (0.25 + 0.15 * fade)
            * if ev.kind == EventKind::Destroy {
                1.38
            } else {
                1.15
            };
        tf.set_if_neq(
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(Vec3::new(streak_r, streak_len, streak_r)),
        );
        let want = match ev.kind {
            EventKind::Absorb => &art.spark_absorb,
            EventKind::Vital => {
                if (ev.id as usize + spark.spark) % 3 != 2 {
                    &art.spark_ember
                } else {
                    &art.spark_vital
                }
            }
            EventKind::Core | EventKind::Destroy => {
                if (ev.id as usize + spark.spark) % 3 != 2 {
                    &art.spark_ember
                } else {
                    &art.spark_core
                }
            }
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_vfx_smoke(
    game: Res<Game<Nebula>>,
    mut puffs: Query<(&BurstSmoke, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let recent = recent_combat_events(nebula);
    for (puff, mut tf, mut vis) in &mut puffs {
        let Some(&ev) = recent.get(puff.burst) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if !matches!(
            ev.kind,
            EventKind::Vital | EventKind::Core | EventKind::Destroy
        ) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let age = nebula.tick.saturating_sub(ev.tick);
        if age >= BURST_SMOKE_LIFETIME {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let progress = age as f32 / BURST_SMOKE_LIFETIME as f32;
        let seed = ev.id.wrapping_mul(73).wrapping_add(puff.puff as u64 * 29);
        let dir = fib_sphere_direction(ev.id.wrapping_add(19), puff.puff, SMOKE_PUFFS_PER_BURST);
        let drift_speed = if ev.kind == EventKind::Destroy {
            0.62
        } else {
            0.44
        };
        let pos = ev.pos
            + dir * (1.8 + age as f32 * drift_speed * (0.45 + 0.72 * hash_unit(seed)))
            + Vec3::Y * (age as f32 * 0.22 + hash_signed(seed + 5) * 1.6);
        let base_r = if ev.kind == EventKind::Destroy {
            3.5 + 6.4 * progress.sqrt()
        } else {
            2.6 + 5.0 * progress.sqrt()
        };
        let tail_fade = ((1.0 - progress) * 4.2).min(1.0);
        let radius = base_r * (0.72 + 0.54 * hash_unit(seed + 1)) * tail_fade.max(0.18);
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            hash_unit(seed + 2) * TAU + progress * 1.4,
            hash_unit(seed + 3) * TAU - progress * 1.1,
            hash_unit(seed + 4) * TAU,
        );
        tf.set_if_neq(
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(Vec3::new(radius * 1.32, radius * 0.88, radius * 1.12)),
        );
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn ship_muzzle_world(ship: &Ship) -> Vec3 {
    let barrel_y = if ship_is_evolved(&ship.hull) {
        -1.6
    } else {
        -0.5
    };
    ship.basis().local_to_world(
        ship.pos,
        Vec3::new(0.0, barrel_y, MUZZLE_LOCAL.z) * ship_visual_scale(ship),
    )
}

fn event_attacker<'a>(nebula: &'a Nebula, ev: &CombatEvent) -> Option<(usize, &'a Ship)> {
    let (attacker_slot, hit_tick) = nebula
        .ships
        .get(ev.victim_slot)
        .and_then(|ship| ship.last_attacker)?;
    if hit_tick != ev.tick {
        return None;
    }
    let attacker = nebula.ships.get(attacker_slot)?;
    Some((attacker_slot, attacker))
}

fn impact_event_attacker_muzzle(nebula: &Nebula, ev: &CombatEvent) -> Option<(usize, Vec3)> {
    let (attacker_slot, attacker) = event_attacker(nebula, ev)?;
    if !attacker.is_alive() {
        return None;
    }
    let muzzle = ship_muzzle_world(attacker);
    let dist = muzzle.distance(ev.pos);
    if (6.0..=IMPACT_BEAM_FRAME_MAX_SPAN).contains(&dist) {
        Some((attacker_slot, muzzle))
    } else {
        None
    }
}

fn impact_beam_endpoints(nebula: &Nebula, ev: &CombatEvent) -> Option<(Vec3, Vec3)> {
    let (_, attacker) = event_attacker(nebula, ev)?;
    let muzzle = ship_muzzle_world(attacker);
    let diff = muzzle - ev.pos;
    let dist = vec_len(diff);
    if dist < 6.0 {
        return None;
    }
    let origin = if attacker.is_alive() && dist <= 260.0 {
        muzzle
    } else {
        ev.pos + (diff / dist) * dist.min(130.0)
    };
    Some((origin, ev.pos))
}

fn sync_vfx_beams(
    game: Res<Game<Nebula>>,
    cameras: Query<&Transform, (With<Camera3d>, Without<ImpactBeam>)>,
    mut beams: Query<(&ImpactBeam, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let fresh: Vec<&CombatEvent> = nebula
        .events
        .iter()
        .rev()
        .filter(|ev| {
            matches!(
                ev.kind,
                EventKind::Vital | EventKind::Core | EventKind::Destroy
            ) && nebula.tick.saturating_sub(ev.tick) <= BEAM_LIFETIME
        })
        .take(MAX_LIGHTNING_EVENTS)
        .collect();

    for (beam, mut tf, mut vis) in &mut beams {
        let Some(&ev) = fresh.get(beam.event) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some((origin, target)) = impact_beam_endpoints(nebula, ev) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let age_taper = (1.0 - 0.32 * (age as f32 / (BEAM_LIFETIME + 1) as f32)).max(0.45);
        let mid = (origin + target) * 0.5;
        let wide_boost = (eye.distance(mid) / 220.0).clamp(1.0, 1.85);
        let base_r = if beam.is_core { 0.36 } else { 1.15 };
        let radius = base_r * age_taper * wide_boost;
        tf.set_if_neq(cylinder_between(origin, target, radius));
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn lightning_arc_endpoints(nebula: &Nebula, ev: &CombatEvent, arc: usize) -> (Vec3, Vec3) {
    let main_len = if ev.kind == EventKind::Destroy {
        36.0
    } else {
        28.0
    };
    let beam_dir = impact_beam_endpoints(nebula, ev).map(|(origin, target)| {
        let diff = origin - target;
        let dist = vec_len(diff).max(1e-4);
        (diff / dist, dist)
    });

    if arc == 0 {
        if let Some((dir, dist)) = beam_dir {
            let wrap_len = (dist * 0.85).clamp(20.0, 110.0);
            return (ev.pos, ev.pos + dir * wrap_len);
        }
        let dir = fib_sphere_direction(ev.id.wrapping_mul(11), 0, LIGHTNING_ARCS_PER_EVENT);
        return (ev.pos, ev.pos + dir * main_len);
    }

    if arc == 1 {
        if let Some((dir, dist)) = beam_dir {
            let wrap_len = (dist * 0.62).clamp(18.0, 78.0);
            return (ev.pos, ev.pos + dir * wrap_len);
        }
        let dir = fib_sphere_direction(
            ev.id.wrapping_mul(11).wrapping_add(17),
            1,
            LIGHTNING_ARCS_PER_EVENT,
        );
        let len = (18.0 + 12.0 * hash_unit(ev.id.wrapping_add(31))).min(main_len);
        return (ev.pos, ev.pos + dir * len);
    }

    if arc == 2 {
        let dir = fib_sphere_direction(
            ev.id.wrapping_mul(17).wrapping_add(29),
            2,
            LIGHTNING_ARCS_PER_EVENT,
        );
        let len = (18.0 + 10.0 * hash_unit(ev.id.wrapping_add(47))).min(main_len);
        return (ev.pos, ev.pos + dir * len);
    }

    let parent_arc = if arc == 3 { 0 } else { 2 };
    let (p_start, p_end) = lightning_arc_endpoints(nebula, ev, parent_arc);
    let fork_t = 0.28 + 0.30 * hash_unit(ev.id.wrapping_add(arc as u64 * 41));
    let fork_origin = p_start.lerp(p_end, fork_t);
    let branch_dir = fib_sphere_direction(
        ev.id.wrapping_mul(23).wrapping_add(arc as u64 * 13),
        arc,
        LIGHTNING_ARCS_PER_EVENT,
    );
    let branch_len = 12.0 + 8.0 * hash_unit(ev.id.wrapping_add(arc as u64 * 59));
    let target = fork_origin + branch_dir * branch_len;
    let offset = target - ev.pos;
    let clamped = if vec_len(offset) > 34.0 {
        ev.pos + unit_or_zero(offset) * 34.0
    } else {
        target
    };
    (fork_origin, clamped)
}

fn lightning_vertex(start: Vec3, end: Vec3, k: usize, seed: u64) -> Vec3 {
    let t = k as f32 / LIGHTNING_SEGMENTS_PER_ARC as f32;
    let base = start.lerp(end, t);
    if k == 0 || k == LIGHTNING_SEGMENTS_PER_ARC {
        return base;
    }
    let span = end - start;
    let len = vec_len(span);
    if len < 1e-4 {
        return base;
    }
    let axis = span / len;
    let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(up_ref).normalize();
    let v = axis.cross(u).normalize();
    let amp = (t * PI).sin() * (len * 0.18).min(7.5);
    let ju = hash_signed(seed.wrapping_add(k as u64 * 19)) * amp;
    let jv = hash_signed(seed.wrapping_add(k as u64 * 47 + 3)) * amp;
    base + u * ju + v * jv
}

fn sync_vfx_lightning(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    cameras: Query<&Transform, (With<Camera3d>, Without<LightningSegment>)>,
    mut segments: Query<(
        &LightningSegment,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<PlasmaBeamMaterial>,
    )>,
) {
    let nebula = &game.world;
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let fresh: Vec<&CombatEvent> = nebula
        .events
        .iter()
        .rev()
        .filter(|ev| {
            matches!(
                ev.kind,
                EventKind::Vital | EventKind::Core | EventKind::Destroy
            ) && nebula.tick.saturating_sub(ev.tick) <= LIGHTNING_LIFETIME
        })
        .take(MAX_LIGHTNING_EVENTS)
        .collect();

    for (seg, mut tf, mut vis, mut mat) in &mut segments {
        let Some(&ev) = fresh.get(seg.event) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let (start, end) = lightning_arc_endpoints(nebula, ev, seg.arc);
        let crackle_step = (age / 2) as u64;
        let seed = ev
            .id
            .wrapping_mul(53)
            .wrapping_add(seg.arc as u64 * 101)
            .wrapping_add(crackle_step * 211);
        let p0 = lightning_vertex(start, end, seg.seg, seed);
        let p1 = lightning_vertex(start, end, seg.seg + 1, seed);
        let t_mid = (seg.seg as f32 + 0.5) / LIGHTNING_SEGMENTS_PER_ARC as f32;
        let age_fade = 1.0 - 0.30 * (age as f32 / (LIGHTNING_LIFETIME + 1) as f32);
        let wide_boost = (eye.distance(ev.pos) / 240.0).clamp(1.0, 1.65);
        let (r_root, r_tip) = if seg.arc < 3 {
            (0.28, 0.10)
        } else {
            (0.18, 0.08)
        };
        let radius = ((r_root + (r_tip - r_root) * t_mid) * age_fade * wide_boost).max(0.06);
        tf.set_if_neq(cylinder_between(p0, p1, radius));

        if mat.0 != art.lightning_magenta {
            mat.0 = art.lightning_magenta.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

fn sync_impact_light(
    game: Res<Game<Nebula>>,
    mut lights: Query<(&mut PointLight, &mut Transform), With<ImpactLight>>,
) {
    let nebula = &game.world;
    let freshest = nebula
        .events
        .iter()
        .filter(|ev| {
            matches!(
                ev.kind,
                EventKind::Vital | EventKind::Core | EventKind::Destroy
            ) && nebula.tick.saturating_sub(ev.tick) <= IMPACT_LIGHT_LIFETIME
        })
        .max_by_key(|ev| (ev.tick, event_priority(ev.kind), ev.id));

    for (mut light, mut tf) in &mut lights {
        if let Some(ev) = freshest {
            let age = nebula.tick.saturating_sub(ev.tick);
            let fade = (1.0 - age as f32 / (IMPACT_LIGHT_LIFETIME + 1) as f32).powf(1.35);
            light.intensity = IMPACT_LIGHT_PEAK_INTENSITY * fade;
            light.color = match ev.kind {
                EventKind::Destroy | EventKind::Core => Color::srgb_u8(255, 165, 250),
                _ => Color::srgb_u8(255, 128, 245),
            };
            tf.translation = ev.pos;
        } else if light.intensity != 0.0 {
            light.intensity = 0.0;
        }
    }
}

fn chaikin_smooth(points: &[Vec3]) -> Vec<Vec3> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut smoothed = Vec::with_capacity((points.len() - 1) * 2);
    smoothed.push(points[0]);
    for (idx, pair) in points.windows(2).enumerate() {
        let a = pair[0];
        let b = pair[1];
        if idx > 0 {
            smoothed.push(a.lerp(b, 0.25));
        }
        if idx + 2 < points.len() {
            smoothed.push(a.lerp(b, 0.75));
        }
    }
    if let Some(&last) = points.last() {
        smoothed.push(last);
    }
    smoothed
}

fn record_trails(game: Res<Game<Nebula>>, mut trails: ResMut<ShipTrails>) {
    trails.record(&game.world);
}

fn write_trail_ribbon_mesh(
    mesh: &mut Mesh,
    poly: &[Vec3],
    eye: Vec3,
    base_half_width: f32,
) -> bool {
    if poly.len() < 2 {
        return false;
    }
    let mut cum_len = Vec::with_capacity(poly.len());
    cum_len.push(0.0_f32);
    for pair in poly.windows(2) {
        let prev = *cum_len.last().unwrap_or(&0.0);
        cum_len.push(prev + pair[0].distance(pair[1]));
    }
    let total_len = *cum_len.last().unwrap_or(&0.0);
    if total_len < 1e-3 {
        return false;
    }

    let mut left_pts = Vec::with_capacity(poly.len());
    let mut right_pts = Vec::with_capacity(poly.len());
    let mut norms = Vec::with_capacity(poly.len());
    let mut u_vals = Vec::with_capacity(poly.len());
    let mut prev_side: Option<Vec3> = None;

    for i in 0..poly.len() {
        let p = poly[i];
        let raw_tangent = if i == 0 {
            poly[1] - poly[0]
        } else if i + 1 == poly.len() {
            poly[i] - poly[i - 1]
        } else {
            let central = poly[i + 1] - poly[i - 1];
            if central.length_squared() > 1e-6 {
                central
            } else {
                poly[i + 1] - poly[i]
            }
        };
        let tangent = raw_tangent.normalize_or_zero();
        let to_cam = (eye - p).normalize_or_zero();
        let raw_side = tangent.cross(to_cam);
        let mut side = if raw_side.length_squared() > 1e-6 {
            raw_side.normalize()
        } else if let Some(prev) = prev_side {
            prev
        } else {
            let fallback = tangent.cross(Vec3::Y);
            if fallback.length_squared() > 1e-6 {
                fallback.normalize()
            } else {
                tangent.cross(Vec3::X).normalize_or_zero()
            }
        };
        if let Some(prev) = prev_side
            && side.dot(prev) < 0.0
        {
            side = -side;
        }
        prev_side = Some(side);

        let u = (cum_len[i] / total_len).clamp(0.0, 1.0);
        let head_ramp = (u / 0.06).clamp(0.45, 1.0);
        let tail_taper = (1.0 - u).powf(0.75);
        let half_w = (base_half_width * head_ramp * tail_taper).max(0.12);

        left_pts.push(p - side * half_w);
        right_pts.push(p + side * half_w);
        norms.push(if to_cam.length_squared() > 1e-6 {
            to_cam
        } else {
            Vec3::Y
        });
        u_vals.push(u);
    }

    let segs = poly.len() - 1;
    let mut positions = Vec::with_capacity(segs * 6);
    let mut normals = Vec::with_capacity(segs * 6);
    let mut uvs = Vec::with_capacity(segs * 6);

    for i in 0..segs {
        let l0 = left_pts[i].to_array();
        let r0 = right_pts[i].to_array();
        let l1 = left_pts[i + 1].to_array();
        let r1 = right_pts[i + 1].to_array();
        let n0 = norms[i].to_array();
        let n1 = norms[i + 1].to_array();
        let u0 = u_vals[i];
        let u1 = u_vals[i + 1];

        positions.extend_from_slice(&[l0, r0, r1, l0, r1, l1]);
        normals.extend_from_slice(&[n0, n0, n1, n0, n1, n1]);
        uvs.extend_from_slice(&[
            [u0, 0.0],
            [u0, 1.0],
            [u1, 1.0],
            [u0, 0.0],
            [u1, 1.0],
            [u1, 0.0],
        ]);
    }

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    true
}

fn sync_trails(
    game: Res<Game<Nebula>>,
    mut art: ResMut<Art>,
    mut trails: ResMut<ShipTrails>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    cameras: Query<&Transform, (With<Camera3d>, Without<TrailRibbon>)>,
    mut ribbons: Query<(
        &mut TrailRibbon,
        &mut Visibility,
        &mut MeshMaterial3d<TrailRibbonMaterial>,
    )>,
) {
    let nebula = &game.world;
    ensure_trail_pool(&mut commands, &mut meshes, &mut art, nebula.ships.len());
    trails.record(nebula);
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);

    let top = game.top(0, RING_COLORS.len());
    let mut leader_slots: [Option<usize>; 3] = [None; 3];
    for (rank, &specimen) in top.iter().take(3).enumerate() {
        let slot = game.actor(0, specimen);
        if nebula.ships.get(slot).is_some_and(Ship::is_alive) {
            leader_slots[rank] = Some(slot);
        }
    }

    for (mut ribbon, mut vis, mut mat) in &mut ribbons {
        let Some(ship) = nebula.ships.get(ribbon.slot) else {
            ribbon.populated = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if !ship.is_alive() {
            ribbon.populated = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let Some(trail) = trails.trails.get(ribbon.slot) else {
            ribbon.populated = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        if trail.points.is_empty() {
            ribbon.populated = false;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }

        let live_head = ship.pos - ship.basis().forward * (12.2 * ship_visual_scale(ship));
        let is_leader = leader_slots.contains(&Some(ribbon.slot));
        let is_evolved = ship_is_evolved(&ship.hull);
        let base_half_width = if is_leader {
            2.4
        } else if is_evolved {
            1.65
        } else {
            1.05
        };

        let unchanged = ribbon.populated
            && ribbon.last_version == trail.version
            && ribbon.last_eye.distance_squared(eye) < 1e-6
            && ribbon.last_live_head.distance_squared(live_head) < 1e-6
            && (ribbon.last_half_width - base_half_width).abs() < 1e-5;

        if !unchanged {
            let mut raw = Vec::with_capacity(trail.points.len() + 1);
            if let Some(&newest) = trail.points.back()
                && live_head.distance_squared(newest) <= TRAIL_TELEPORT_DIST_SQ
            {
                raw.push(live_head);
            }
            for &pt in trail.points.iter().rev() {
                if let Some(&prev) = raw.last() {
                    let d2 = prev.distance_squared(pt);
                    if d2 > TRAIL_TELEPORT_DIST_SQ {
                        break;
                    }
                    if d2 < 1e-3 {
                        continue;
                    }
                }
                raw.push(pt);
            }
            let pass1 = chaikin_smooth(&raw);
            let poly = chaikin_smooth(&pass1);

            let updated = meshes.get_mut(&ribbon.mesh).is_some_and(|mut mesh| {
                write_trail_ribbon_mesh(&mut mesh, &poly, eye, base_half_width)
            });
            if !updated {
                ribbon.populated = false;
                vis.set_if_neq(Visibility::Hidden);
                continue;
            }
            ribbon.last_eye = eye;
            ribbon.last_live_head = live_head;
            ribbon.last_version = trail.version;
            ribbon.last_half_width = base_half_width;
            ribbon.populated = true;
        }

        let want = if leader_slots[0] == Some(ribbon.slot) {
            &art.trail_gold
        } else if leader_slots[1] == Some(ribbon.slot) {
            &art.trail_silver
        } else if leader_slots[2] == Some(ribbon.slot) {
            &art.trail_bronze
        } else if is_evolved {
            &art.trail_standard
        } else {
            &art.trail_starter
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        vis.set_if_neq(Visibility::Inherited);
    }
}

pub fn billboard_ring_transform_from(ship_pos: Vec3, radius: f32, eye: Vec3) -> Transform {
    let mut tf = Transform::from_translation(ship_pos).looking_at(eye, Vec3::Y);
    tf.rotation *= Quat::from_rotation_x(-FRAC_PI_2);
    tf.scale = Vec3::splat(radius);
    tf
}

#[cfg(test)]
pub fn billboard_ring_transform(ship_pos: Vec3, radius: f32) -> Transform {
    billboard_ring_transform_from(ship_pos, radius, EYE)
}

fn event_priority(kind: EventKind) -> u8 {
    match kind {
        EventKind::Absorb => 0,
        EventKind::Vital => 1,
        EventKind::Core => 2,
        EventKind::Destroy => 3,
    }
}

fn closest_alive_pair_centroid(ships: &[Ship]) -> Option<Vec3> {
    let alive: Vec<Vec3> = ships
        .iter()
        .filter(|ship| ship.is_alive())
        .map(|ship| ship.pos)
        .collect();
    let mut best: Option<(f32, Vec3)> = None;
    for (i, &a) in alive.iter().enumerate() {
        for &b in &alive[i + 1..] {
            let dist_sq = a.distance_squared(b);
            if best.is_none_or(|(best_d, _)| dist_sq < best_d) {
                best = Some((dist_sq, (a + b) * 0.5));
            }
        }
    }
    best.map(|(_, center)| center)
        .or_else(|| alive.first().copied())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Orbit,
    Pan,
    FlyLook,
}

#[derive(SystemParam)]
struct CameraSteerInputs<'w, 's> {
    wheel: MessageReader<'w, 's, MouseWheel>,
    cursor_moved: MessageReader<'w, 's, CursorMoved>,
    keys: MessageReader<'w, 's, KeyboardInput>,
    buttons: Option<Res<'w, ButtonInput<MouseButton>>>,
    key_codes: Option<Res<'w, ButtonInput<KeyCode>>>,
    pixels_per_line: Option<Res<'w, MouseScrollPixelsPerLine>>,
    time: Res<'w, Time>,
}

fn sync_fly_capture(
    view: Res<BenchView>,
    game: Res<Game<Nebula>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut keys: MessageReader<KeyboardInput>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    mut rig: ResMut<CameraRig>,
    mut capture: ResMut<KeyCapture>,
) {
    let mut next_capture = KeyCapture::default();
    if *view != BenchView::Wide || windows.single().is_err() {
        for _ in keys.read() {}
        capture.set_if_neq(next_capture);
        return;
    }

    let rmb_pressed = buttons
        .as_deref()
        .is_some_and(|b| b.pressed(MouseButton::Right));

    let mut next_rig = *rig;
    if !rmb_pressed {
        next_rig.rmb_cancelled = false;
    }
    let was_flying = next_rig.is_flying();
    let (cur_eye, cur_aim) = next_rig.current_pose(&game);

    if game.gen_input.is_some() {
        for _ in keys.read() {}
        if next_rig.fly_holding_rmb {
            next_rig.fly_holding_rmb = false;
            next_rig.rmb_cancelled = rmb_pressed;
            if !next_rig.fly_toggled {
                next_rig.exit_fly();
            }
        }
        rig.set_if_neq(next_rig);
        capture.set_if_neq(next_capture);
        return;
    }

    next_rig.fly_holding_rmb = rmb_pressed && !next_rig.rmb_cancelled;

    for key in keys.read() {
        if key.state != ButtonState::Pressed || key.repeat {
            continue;
        }
        match &key.logical_key {
            Key::Character(c) if c.eq_ignore_ascii_case("v") => {
                next_rig.fly_toggled = !next_rig.fly_toggled;
            }
            Key::Escape if next_rig.is_flying() && game.fast_forward.is_none() => {
                next_rig.fly_toggled = false;
                if next_rig.fly_holding_rmb {
                    next_rig.fly_holding_rmb = false;
                    next_rig.rmb_cancelled = true;
                }
                next_capture.consume_escape = true;
            }
            _ => {}
        }
    }

    let now_flying = next_rig.is_flying();
    if now_flying && !was_flying {
        next_rig.enter_fly_from(cur_eye, cur_aim);
    } else if !now_flying && was_flying {
        next_rig.exit_fly();
    }

    next_capture.suppress_fly_keys = was_flying || now_flying;
    rig.set_if_neq(next_rig);
    capture.set_if_neq(next_capture);
}

fn steer_camera(
    view: Res<BenchView>,
    game: Res<Game<Nebula>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut inputs: CameraSteerInputs,
    mut rig: ResMut<CameraRig>,
    mut last_drag: Local<Option<(DragMode, Option<Vec2>)>>,
) {
    if *view != BenchView::Wide {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };

    let mut next = *rig;
    let ppl = inputs
        .pixels_per_line
        .as_deref()
        .map_or(24.0, |p| **p)
        .max(1.0);
    let lines: f32 = inputs
        .wheel
        .read()
        .map(|turn| match turn.unit {
            MouseScrollUnit::Line => turn.y,
            MouseScrollUnit::Pixel => turn.y / ppl,
        })
        .sum();
    if lines.abs() > 1e-6 {
        next.apply_zoom_lines(lines);
    }

    let left_pressed = inputs
        .buttons
        .as_deref()
        .is_some_and(|b| b.pressed(MouseButton::Left));
    let right_pressed = inputs
        .buttons
        .as_deref()
        .is_some_and(|b| b.pressed(MouseButton::Right));
    let middle_pressed = inputs
        .buttons
        .as_deref()
        .is_some_and(|b| b.pressed(MouseButton::Middle));
    let shift_pressed = inputs
        .key_codes
        .as_deref()
        .is_some_and(|k| k.pressed(KeyCode::ShiftLeft) || k.pressed(KeyCode::ShiftRight));

    let active_drag = if next.is_flying() {
        if right_pressed || (next.fly_toggled && left_pressed) {
            Some(DragMode::FlyLook)
        } else {
            None
        }
    } else if middle_pressed || (left_pressed && shift_pressed) {
        Some(DragMode::Pan)
    } else if left_pressed {
        Some(DragMode::Orbit)
    } else {
        None
    };

    if active_drag != last_drag.map(|(mode, _)| mode) {
        *last_drag = active_drag.map(|mode| (mode, window.cursor_position()));
    }

    let mut drag_delta = Vec2::ZERO;
    for ev in inputs.cursor_moved.read() {
        if let Some((mode, prev_pos)) = *last_drag {
            let step = ev
                .delta
                .or_else(|| prev_pos.map(|prev| ev.position - prev))
                .unwrap_or(Vec2::ZERO);
            drag_delta += step;
            *last_drag = Some((mode, Some(ev.position)));
        }
    }
    if let Some((mode, _)) = *last_drag
        && drag_delta.length_squared() > 0.0
    {
        match mode {
            DragMode::Orbit => next.apply_orbit_delta(drag_delta),
            DragMode::Pan => {
                let (cur_eye, cur_aim) = next.current_pose(&game);
                next.apply_pan_delta(drag_delta, cur_eye, cur_aim);
            }
            DragMode::FlyLook => next.apply_fly_look_delta(drag_delta),
        }
    }

    if next.is_flying()
        && game.gen_input.is_none()
        && let Some(keys_held) = inputs.key_codes.as_deref()
    {
        let forward_in = (if keys_held.pressed(KeyCode::KeyW) {
            1.0
        } else {
            0.0
        }) - (if keys_held.pressed(KeyCode::KeyS) {
            1.0
        } else {
            0.0
        });
        let right_in = (if keys_held.pressed(KeyCode::KeyD) {
            1.0
        } else {
            0.0
        }) - (if keys_held.pressed(KeyCode::KeyA) {
            1.0
        } else {
            0.0
        });
        let up_in = (if keys_held.pressed(KeyCode::KeyE) {
            1.0
        } else {
            0.0
        }) - (if keys_held.pressed(KeyCode::KeyQ) {
            1.0
        } else {
            0.0
        });
        let dt = inputs.time.delta_secs().clamp(0.0, 0.1);
        next.apply_fly_move(forward_in, right_in, up_in, shift_pressed, dt);
    }

    let mut follow_presses = 0_usize;
    let mut reset_presses = 0_usize;
    for key in inputs.keys.read() {
        if key.state != ButtonState::Pressed || key.repeat {
            continue;
        }
        if next.is_flying() && is_fly_movement_key(key.key_code) {
            continue;
        }
        if let Key::Character(c) = &key.logical_key {
            if c.eq_ignore_ascii_case("f") {
                follow_presses += 1;
            } else if c.eq_ignore_ascii_case("z") {
                reset_presses += 1;
            }
        }
    }
    if game.gen_input.is_none() {
        for _ in 0..follow_presses {
            next.cycle_follow();
        }
        if reset_presses > 0 {
            let keep_cancelled = right_pressed;
            next.reset();
            next.rmb_cancelled = keep_cancelled;
            *last_drag = None;
        }
    }

    rig.set_if_neq(next);
}

fn sync_interactive_camera(
    view: Res<BenchView>,
    game: Res<Game<Nebula>>,
    time: Res<Time>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut rig: ResMut<CameraRig>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if *view != BenchView::Wide || windows.single().is_err() {
        return;
    }
    let Some(mut cam_tf) = cameras.iter_mut().next() else {
        return;
    };

    let (target_eye, target_aim) = rig.desired_pose(&game);
    let (eye, aim) = if rig.follow_rank.is_some() {
        let dt = time.delta_secs().clamp(0.0, 0.1);
        let alpha = if dt > 0.0 {
            1.0 - (-FOLLOW_DAMPING * dt).exp()
        } else {
            1.0
        };
        let eye = rig
            .smoothed_eye
            .map_or(target_eye, |prev| prev.lerp(target_eye, alpha));
        let aim = rig
            .smoothed_aim
            .map_or(target_aim, |prev| prev.lerp(target_aim, alpha));
        (eye, aim)
    } else {
        (target_eye, target_aim)
    };
    rig.smoothed_eye = Some(eye);
    rig.smoothed_aim = Some(aim);
    cam_tf.set_if_neq(Transform::from_translation(eye).looking_at(aim, Vec3::Y));
}

fn hero_isolation_score(slot: usize, ship: &Ship, ships: &[Ship]) -> (u8, i32) {
    let basis = ship.basis();
    let eye = ship.pos
        + basis.right * HERO_OFFSET_RIGHT
        + basis.up * HERO_OFFSET_UP
        + basis.forward * HERO_OFFSET_FORWARD;
    let cam_seg = ship.pos - eye;
    let cam_len_sq = cam_seg.length_squared().max(1.0);

    let mut min_neighbor_dist = f32::INFINITY;
    let mut min_ray_dist = f32::INFINITY;
    for (other_slot, other) in ships.iter().enumerate() {
        if other_slot == slot || !other.is_alive() {
            continue;
        }
        min_neighbor_dist = min_neighbor_dist.min(ship.pos.distance(other.pos));
        let to_other = other.pos - eye;
        let t = (to_other.dot(cam_seg) / cam_len_sq).clamp(0.0, 1.35);
        let closest = eye + cam_seg * t;
        min_ray_dist = min_ray_dist.min(other.pos.distance(closest));
    }

    let tier = if min_neighbor_dist >= 68.0 && min_ray_dist >= 48.0 {
        2
    } else if min_neighbor_dist >= 44.0 && min_ray_dist >= 32.0 {
        1
    } else {
        0
    };
    let clearance_bonus = (min_neighbor_dist.min(130.0) * 3.0) as i32;
    (tier, clearance_bonus)
}

fn hero_target_ship(game: &Game<Nebula>) -> Option<(usize, &Ship)> {
    let nebula = &game.world;
    let active_lightning: Vec<Vec3> = nebula
        .events
        .iter()
        .rev()
        .filter(|ev| {
            matches!(
                ev.kind,
                EventKind::Vital | EventKind::Core | EventKind::Destroy
            ) && nebula.tick.saturating_sub(ev.tick) <= LIGHTNING_LIFETIME
        })
        .take(MAX_LIGHTNING_EVENTS)
        .map(|ev| ev.pos)
        .collect();
    let clear_of_lightning = |pos: Vec3| {
        active_lightning
            .iter()
            .all(|&ev_pos| ev_pos.distance_squared(pos) > 25.0 * 25.0)
    };
    nebula
        .ships
        .iter()
        .enumerate()
        .filter(|(_, ship)| {
            ship.is_alive() && !ship.hull.hidden_pods.is_empty() && clear_of_lightning(ship.pos)
        })
        .max_by_key(|&(slot, ship)| {
            let (iso_tier, iso_bonus) = hero_isolation_score(slot, ship, &nebula.ships);
            (
                iso_tier,
                nebula.score(slot) + iso_bonus + (hull_complexity(&ship.hull) as i32) * 8,
            )
        })
        .or_else(|| {
            nebula
                .ships
                .iter()
                .enumerate()
                .filter(|(_, ship)| ship.is_alive() && !ship.hull.hidden_pods.is_empty())
                .max_by_key(|&(slot, ship)| {
                    let (iso_tier, iso_bonus) = hero_isolation_score(slot, ship, &nebula.ships);
                    (
                        iso_tier,
                        nebula.score(slot) + iso_bonus + (hull_complexity(&ship.hull) as i32) * 8,
                    )
                })
        })
        .or_else(|| {
            game.top(0, RING_COLORS.len())
                .into_iter()
                .filter_map(|specimen| {
                    let slot = game.actor(0, specimen);
                    nebula.ships.get(slot).map(|ship| (slot, ship))
                })
                .find(|(_, ship)| ship.is_alive())
        })
        .or_else(|| {
            nebula
                .ships
                .iter()
                .enumerate()
                .find(|(_, ship)| ship.is_alive())
        })
}

fn project_ndc_with_up(point: Vec3, eye: Vec3, aim: Vec3, up: Vec3) -> Option<(Vec2, f32)> {
    let proj = PerspectiveProjection {
        fov: FIELD_OF_VIEW,
        aspect_ratio: 16.0 / 9.0,
        far: FAR,
        ..default()
    };
    let cam_tf = Transform::from_translation(eye).looking_at(aim, up);
    let view = cam_tf.to_matrix().inverse();
    let view_pos = view * point.extend(1.0);
    let depth = -view_pos.z;
    if depth <= 1e-4 {
        return None;
    }
    let clip = proj.get_clip_from_view() * view_pos;
    if clip.w <= 1e-4 {
        return None;
    }
    Some((Vec2::new(clip.x / clip.w, clip.y / clip.w), depth))
}

fn project_ndc(point: Vec3, eye: Vec3, aim: Vec3) -> Option<Vec2> {
    project_ndc_with_up(point, eye, aim, Vec3::Y).map(|(ndc, _)| ndc)
}

fn in_top_left_hud_zone(ndc: Vec2) -> bool {
    ndc.x < -0.18 && ndc.y > 0.34
}

fn in_bottom_right_hud_zone(ndc: Vec2) -> bool {
    ndc.x > 0.44 && ndc.y < -0.68
}

fn in_hud_margin(ndc: Vec2) -> bool {
    in_top_left_hud_zone(ndc) || in_bottom_right_hud_zone(ndc)
}

fn hero_camera_pose(
    slot: usize,
    ship: &Ship,
    ships: &[Ship],
    trails: &ShipTrails,
    obstacles: &CrystalObstacles,
) -> (Vec3, Vec3) {
    let basis = ship.basis();
    let up = if basis.up.length_squared() > 0.5 {
        basis.up
    } else {
        Vec3::Y
    };
    let scale = hero_camera_offset_scale(ship);
    let off_r = HERO_OFFSET_RIGHT * scale;
    let off_u = HERO_OFFSET_UP * scale;
    let off_f = HERO_OFFSET_FORWARD * scale;
    let default_offset = basis.right * off_r + basis.up * off_u + basis.forward * off_f;
    let candidates = [
        default_offset,
        -basis.right * off_r + basis.up * off_u + basis.forward * off_f,
        basis.right * off_r - basis.up * off_u + basis.forward * off_f,
        -basis.right * off_r - basis.up * off_u + basis.forward * off_f,
        basis.right * off_r + basis.up * off_u - basis.forward * off_f,
        -basis.right * off_r + basis.up * off_u - basis.forward * off_f,
        Quat::from_axis_angle(up, 0.35) * default_offset,
        Quat::from_axis_angle(up, -0.35) * default_offset,
        Quat::from_axis_angle(up, PI + 0.35) * default_offset,
        Quat::from_axis_angle(up, PI - 0.35) * default_offset,
    ];
    let inv_tan_half_fov = 1.0 / (FIELD_OF_VIEW * 0.5).tan();
    let mut best_eye = ship.pos + default_offset;
    let mut best_penalty = f32::INFINITY;

    for (idx, offset) in candidates.into_iter().enumerate() {
        let eye = ship.pos + offset;
        let mut penalty = 0.0_f32;
        for &(center, radius) in &obstacles.clusters {
            if let Some((ndc, depth)) = project_ndc_with_up(center, eye, ship.pos, up)
                && depth < 540.0
            {
                let ndc_r_y = (radius / depth) * inv_tan_half_fov;
                let ndc_r_x = ndc_r_y / (16.0 / 9.0);
                if ndc.x.abs() - ndc_r_x < 1.04 && ndc.y.abs() - ndc_r_y < 1.04 {
                    let proximity = (540.0 - depth).max(40.0);
                    penalty += proximity * 8.0;
                }
            }
        }
        for (other_slot, other) in ships.iter().enumerate() {
            if other_slot == slot || !other.is_alive() {
                continue;
            }
            if let Some((ndc, depth)) = project_ndc_with_up(other.pos, eye, ship.pos, up)
                && depth < 380.0
                && ndc.x.abs() < 1.06
                && ndc.y.abs() < 1.06
            {
                penalty += (420.0 - depth).max(50.0) * 12.0;
            }
        }
        for (other_slot, trail) in trails.trails.iter().enumerate() {
            if other_slot == slot {
                continue;
            }
            for &pt in trail.points.iter().step_by(3) {
                if let Some((ndc, depth)) = project_ndc_with_up(pt, eye, ship.pos, up)
                    && depth < 340.0
                    && ndc.x.abs() < 1.0
                    && ndc.y.abs() < 1.0
                {
                    penalty += 120.0;
                }
            }
        }
        if idx == 0 && penalty == 0.0 {
            return (eye, up);
        }
        let total = penalty + idx as f32 * 0.5;
        if total < best_penalty {
            best_penalty = total;
            best_eye = eye;
        }
    }
    (best_eye, up)
}

fn point_to_segment_distance_2d(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn impact_beam_camera_pose(
    attacker_slot: usize,
    attacker_muzzle: Vec3,
    victim_slot: usize,
    target_pos: Vec3,
    ships: &[Ship],
    obstacles: &CrystalObstacles,
) -> (Vec3, Vec3) {
    let mid = (attacker_muzzle + target_pos) * 0.5;
    let span = attacker_muzzle.distance(target_pos);
    let dist = (span * 1.15 + 102.0).clamp(124.0, 204.0);
    let beam_dir = unit_or_zero(target_pos - attacker_muzzle);
    let horiz_beam = Vec3::new(beam_dir.x, 0.0, beam_dir.z);
    let side_base = if horiz_beam.length_squared() > 1e-4 {
        Vec3::new(-horiz_beam.z, 0.0, horiz_beam.x).normalize()
    } else {
        Vec3::X
    };
    let attacker_pos = ships
        .get(attacker_slot)
        .map_or(attacker_muzzle, |ship| ship.pos);
    let portal_center = Vec3::new(0.0, -148.0, -405.0);
    let clearance_sq = IMPACT_SHIP_CLEARANCE * IMPACT_SHIP_CLEARANCE;
    let ray_clearance_sq = 28.0 * 28.0;
    let mut best_eye = mid + side_base * dist + Vec3::Y * 36.0;
    let mut best_score = f32::NEG_INFINITY;

    for side in [1.0_f32, -1.0] {
        for yaw in [0.0_f32, 0.20, -0.20, 0.40, -0.40, 0.62, -0.62, 0.84, -0.84] {
            for elev in [32.0_f32, 20.0, 44.0, 10.0, -4.0] {
                let horiz_r = (dist * dist - elev * elev).max(36.0 * 36.0).sqrt();
                let radial = Quat::from_rotation_y(yaw) * (side_base * side);
                let candidate = mid + radial * horiz_r + Vec3::Y * elev;
                let seg = mid - candidate;
                let seg_len_sq = seg.length_squared().max(1.0);

                let Some((atk_ndc, _)) = project_ndc_with_up(attacker_pos, candidate, mid, Vec3::Y)
                else {
                    continue;
                };
                let Some((muz_ndc, muz_depth)) =
                    project_ndc_with_up(attacker_muzzle, candidate, mid, Vec3::Y)
                else {
                    continue;
                };
                let Some((tgt_ndc, tgt_depth)) =
                    project_ndc_with_up(target_pos, candidate, mid, Vec3::Y)
                else {
                    continue;
                };
                let beam_max_depth = muz_depth.max(tgt_depth) + 32.0;

                let mut score = atk_ndc.distance(tgt_ndc) * 2200.0
                    + (atk_ndc.x - tgt_ndc.x).abs() * 600.0
                    - yaw.abs() * 280.0
                    - (elev - 36.0).abs() * 7.0;

                for ndc in [atk_ndc, muz_ndc, tgt_ndc] {
                    if ndc.x.abs() > 0.72 || ndc.y.abs() > 0.68 {
                        score -= 40_000.0;
                    }
                    if in_hud_margin(ndc) {
                        score -= 50_000.0;
                    }
                }

                if let Some((portal_ndc, _)) =
                    project_ndc_with_up(portal_center, candidate, mid, Vec3::Y)
                    && portal_ndc.x.abs() < 0.76
                    && portal_ndc.y.abs() < 0.68
                    && !in_hud_margin(portal_ndc)
                {
                    score += 4_500.0;
                }

                for (slot, ship) in ships.iter().enumerate() {
                    if !ship.is_alive() || slot == attacker_slot || slot == victim_slot {
                        continue;
                    }
                    let to_ship = ship.pos - candidate;
                    let eye_d2 = to_ship.length_squared();
                    if eye_d2 < clearance_sq {
                        score -= 30_000.0 + (clearance_sq - eye_d2);
                    }
                    let t = to_ship.dot(seg) / seg_len_sq;
                    if (0.0..0.78).contains(&t) {
                        let closest = candidate + seg * t;
                        let ray_d2 = ship.pos.distance_squared(closest);
                        if ray_d2 < ray_clearance_sq {
                            score -= 22_000.0 + (ray_clearance_sq - ray_d2);
                        }
                    }
                    if let Some((ndc, depth)) =
                        project_ndc_with_up(ship.pos, candidate, mid, Vec3::Y)
                    {
                        if in_hud_margin(ndc) {
                            score -= 8_000.0;
                        }
                        if depth < beam_max_depth {
                            let beam_ndc_dist = point_to_segment_distance_2d(ndc, muz_ndc, tgt_ndc);
                            if beam_ndc_dist < 0.32 {
                                let depth_weight = if depth < muz_depth.min(tgt_depth) {
                                    1.60
                                } else {
                                    1.05
                                };
                                score -= 26_000.0 * depth_weight * (1.0 - beam_ndc_dist / 0.32);
                            }
                            let atk_d = ndc.distance(atk_ndc);
                            if atk_d < 0.28 {
                                score -= 14_000.0 * (1.0 - atk_d / 0.28);
                            }
                            let tgt_d = ndc.distance(tgt_ndc);
                            if tgt_d < 0.28 {
                                score -= 14_000.0 * (1.0 - tgt_d / 0.28);
                            }
                        }
                        if depth < dist * 0.85 && ndc.x.abs() < 1.15 && ndc.y.abs() < 1.15 {
                            let prox = (1.0 - depth / (dist * 0.85)).clamp(0.0, 1.0);
                            score -= 22_000.0 * prox;
                            if ndc.y > 0.42 {
                                score -= 14_000.0 * (0.4 + 0.6 * prox);
                            }
                            if depth < 95.0 {
                                score -= 24_000.0;
                            }
                        }
                        if depth < dist * 1.18
                            && (ndc.x.abs() > 0.76 && ndc.x.abs() < 1.16
                                || ndc.y.abs() > 0.66 && ndc.y.abs() < 1.16)
                        {
                            score -= 10_000.0;
                        }
                    }
                }

                for &(center, radius) in &obstacles.clusters {
                    let to_c = center - candidate;
                    let t = to_c.dot(seg) / seg_len_sq;
                    if (0.0..1.05).contains(&t) {
                        let closest = candidate + seg * t;
                        if center.distance(closest) < radius {
                            score -= 35_000.0;
                        }
                    }
                }

                if score > best_score {
                    best_score = score;
                    best_eye = candidate;
                }
            }
        }
    }
    (best_eye, mid)
}

fn impact_camera_pose(focus: Vec3, beam_origin: Option<Vec3>, ships: &[Ship]) -> (Vec3, Vec3) {
    const AZIMUTHS: [f32; 12] = [
        0.0, 0.45, -0.45, 0.90, -0.90, 1.35, -1.35, 1.80, -1.80, 2.35, -2.35, PI,
    ];
    let clearance_sq = IMPACT_SHIP_CLEARANCE * IMPACT_SHIP_CLEARANCE;
    let ray_clearance_sq = 28.0 * 28.0;
    let mut best_eye = focus + Vec3::new(0.0, IMPACT_HEIGHT, IMPACT_DISTANCE_HORIZ);
    let mut best_aim = focus;
    let mut best_score = f32::NEG_INFINITY;
    for az in AZIMUTHS {
        let (sin_a, cos_a) = az.sin_cos();
        let candidate = focus
            + Vec3::new(
                sin_a * IMPACT_DISTANCE_HORIZ,
                IMPACT_HEIGHT,
                cos_a * IMPACT_DISTANCE_HORIZ,
            );
        let base_tf = Transform::from_translation(candidate).looking_at(focus, Vec3::Y);
        let aim = if beam_origin.is_some() {
            focus - base_tf.right().as_vec3() * 9.0 + base_tf.up().as_vec3() * 6.0
        } else {
            focus
        };
        let seg = aim - candidate;
        let seg_len_sq = seg.length_squared().max(1.0);
        let view_dir = seg / seg_len_sq.sqrt();
        let mut min_eye_sq = f32::INFINITY;
        let mut min_fg_ray_sq = f32::INFINITY;
        let mut hud_blocked = false;
        for ship in ships.iter().filter(|ship| ship.is_alive()) {
            let to_ship = ship.pos - candidate;
            min_eye_sq = min_eye_sq.min(to_ship.length_squared());
            let t = to_ship.dot(seg) / seg_len_sq;
            if (0.0..0.55).contains(&t) {
                let closest = candidate + seg * t;
                min_fg_ray_sq = min_fg_ray_sq.min(ship.pos.distance_squared(closest));
            }
            if let Some(ndc) = project_ndc(ship.pos, candidate, aim)
                && in_hud_margin(ndc)
            {
                hud_blocked = true;
            }
        }
        let beam_good = if let Some(origin) = beam_origin {
            let beam_dir = unit_or_zero(origin - focus);
            let side_view = beam_dir.dot(view_dir).abs() < 0.80;
            let origin_clear =
                project_ndc(origin, candidate, aim).is_none_or(|ndc| !in_hud_margin(ndc));
            side_view && origin_clear
        } else {
            true
        };
        if min_eye_sq >= clearance_sq
            && min_fg_ray_sq >= ray_clearance_sq
            && !hud_blocked
            && beam_good
        {
            return (candidate, aim);
        }
        let mut score = min_eye_sq.min(min_fg_ray_sq);
        if hud_blocked {
            score -= 25_000.0;
        }
        if !beam_good {
            score -= 10_000.0;
        }
        if score > best_score {
            best_score = score;
            best_eye = candidate;
            best_aim = aim;
        }
    }
    (best_eye, best_aim)
}

fn sync_bench_camera(
    game: Res<Game<Nebula>>,
    view: Res<BenchView>,
    trails: Res<ShipTrails>,
    obstacles: Res<CrystalObstacles>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if *view == BenchView::Wide {
        return;
    }
    let Some(mut cam_tf) = cameras.iter_mut().next() else {
        return;
    };
    let nebula = &game.world;
    match *view {
        BenchView::Wide => {}
        BenchView::Hero => {
            if let Some((slot, ship)) = hero_target_ship(&game) {
                let (eye, up) = hero_camera_pose(slot, ship, &nebula.ships, &trails, &obstacles);
                let target = Transform::from_translation(eye).looking_at(ship.pos, up);
                cam_tf.set_if_neq(target);
            }
        }
        BenchView::Impact => {
            let best_ev = nebula
                .events
                .iter()
                .filter(|ev| {
                    matches!(
                        ev.kind,
                        EventKind::Vital | EventKind::Core | EventKind::Destroy
                    ) && nebula.tick.saturating_sub(ev.tick) <= BEAM_LIFETIME
                })
                .max_by_key(|ev| {
                    let span_info = impact_event_attacker_muzzle(nebula, ev)
                        .map(|(_, muzzle)| muzzle.distance(ev.pos));
                    let span_tier: u8 = match span_info {
                        Some(d) if (48.0..=155.0).contains(&d) => 2,
                        Some(d) if d >= 24.0 => 1,
                        _ => 0,
                    };
                    let has_close_attacker = span_info.is_some();
                    let flash_cap = if ev.kind == EventKind::Destroy {
                        FLASH_LIFETIME + 2
                    } else {
                        FLASH_LIFETIME
                    };
                    let has_flash = nebula.tick.saturating_sub(ev.tick) < flash_cap;
                    (
                        span_tier,
                        has_close_attacker,
                        has_flash,
                        event_priority(ev.kind),
                        ev.tick,
                        ev.id,
                    )
                })
                .or_else(|| {
                    nebula
                        .events
                        .iter()
                        .filter(|ev| nebula.tick.saturating_sub(ev.tick) <= BEAM_LIFETIME)
                        .max_by_key(|ev| (event_priority(ev.kind), ev.tick, ev.id))
                });
            if let Some(ev) = best_ev {
                let (eye, aim) = if let Some((attacker_slot, muzzle)) =
                    impact_event_attacker_muzzle(nebula, ev)
                {
                    impact_beam_camera_pose(
                        attacker_slot,
                        muzzle,
                        ev.victim_slot,
                        ev.pos,
                        &nebula.ships,
                        &obstacles,
                    )
                } else {
                    let origin = impact_beam_endpoints(nebula, ev).map(|(o, _)| o);
                    impact_camera_pose(ev.pos, origin, &nebula.ships)
                };
                let target = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
                cam_tf.set_if_neq(target);
            } else if let Some(pos) = closest_alive_pair_centroid(&nebula.ships) {
                let (eye, aim) = impact_camera_pose(pos, None, &nebula.ships);
                let target = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
                cam_tf.set_if_neq(target);
            }
        }
    }
}

fn sync_rings(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    cameras: Query<&Transform, (With<Camera3d>, Without<TopRing>)>,
    mut rings: Query<(&TopRing, &mut Mesh3d, &mut Transform, &mut Visibility)>,
) {
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let top = game.top(0, RING_COLORS.len());
    for (ring, mut mesh, mut tf, mut vis) in &mut rings {
        let wearer = top
            .get(ring.0)
            .map(|&specimen| &game.world.ships[game.actor(0, specimen)])
            .filter(|ship| ship.is_alive());
        match wearer {
            Some(ship) => {
                let cam_dist = eye.distance(ship.pos);
                let want_mesh = if cam_dist < 280.0 {
                    &art.ring_torus_closeup
                } else {
                    &art.ring_torus
                };
                if mesh.0 != *want_mesh {
                    mesh.0 = want_mesh.clone();
                }
                let base_radius = ship.hull.bounding_radius * ship_visual_scale(ship) * 1.14;
                let clamped_radius = if cam_dist >= 260.0 {
                    base_radius * ((cam_dist - 260.0) / 140.0).clamp(0.80, 1.0)
                } else {
                    base_radius
                };
                let target = billboard_ring_transform_from(ship.pos, clamped_radius, eye);
                tf.set_if_neq(target);
                let show = if cam_dist < 260.0 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
                vis.set_if_neq(show);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::brains::arena::DEFAULT_SHIPS;
    use crate::brains::topology::{BrainHull, CONTROL_COUNT, SENSE_COUNT};

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Game::<Nebula>::start(
                &[DEFAULT_SHIPS],
                crate::world::WORLD_SIZE,
                1,
            ))
            .add_plugins(plugin);
        app
    }

    #[test]
    fn camera_frames_the_starting_arena_across_landscape_aspects() {
        let padded_radius = ARENA_START_RADIUS + 15.05;
        for aspect in [16.0 / 9.0, 1.0_f32] {
            let proj = PerspectiveProjection {
                fov: FIELD_OF_VIEW,
                aspect_ratio: aspect,
                far: FAR,
                ..default()
            };
            let cam_tf = Transform::from_translation(EYE).looking_at(AIM, Vec3::Y);
            let view = cam_tf.to_matrix().inverse();
            let clip = proj.get_clip_from_view() * view;

            let mut max_abs_x = 0.0_f32;
            let mut max_abs_y = 0.0_f32;
            for i in 0..64 {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 64.0;
                let r = (1.0 - y * y).max(0.0).sqrt();
                let az = i as f32 * 2.399_963_1;
                let p = Vec3::new(az.cos() * r, y, az.sin() * r) * padded_radius;
                let v = clip * p.extend(1.0);
                assert!(v.w > 0.0);
                max_abs_x = max_abs_x.max((v.x / v.w).abs());
                max_abs_y = max_abs_y.max((v.y / v.w).abs());
            }
            assert!(
                max_abs_x <= 0.90,
                "aspect {aspect}: max_abs_x = {max_abs_x}"
            );
            assert!(
                max_abs_y <= 0.90,
                "aspect {aspect}: max_abs_y = {max_abs_y}"
            );
        }
        const { assert!(FAR >= 3000.0) };
    }

    #[test]
    fn billboarded_ring_normal_faces_the_camera() {
        for pos in [
            Vec3::ZERO,
            Vec3::new(120.0, 60.0, -80.0),
            Vec3::new(-90.0, -70.0, 110.0),
        ] {
            let tf = billboard_ring_transform(pos, 18.0);
            let normal = (tf.rotation * Vec3::Y).normalize();
            let to_eye = (EYE - pos).normalize();
            assert!(
                normal.dot(to_eye) > 0.999,
                "pos {pos:?}: dot = {}",
                normal.dot(to_eye)
            );
        }
    }

    #[test]
    fn ships_sync_preserve_entities_across_weights_rebuild_on_structure_and_grow_bolt_pool() {
        let mut app = test_app();
        app.update();

        let roots_before: Vec<(usize, Entity)> = app
            .world_mut()
            .query::<(Entity, &ShipRoot)>()
            .iter(app.world())
            .map(|(e, r)| (r.slot, e))
            .collect();
        assert_eq!(roots_before.len(), DEFAULT_SHIPS);

        app.world_mut().resource_mut::<Game<Nebula>>().play_tick();
        app.update();
        let roots_after_tick: Vec<(usize, Entity)> = app
            .world_mut()
            .query::<(Entity, &ShipRoot)>()
            .iter(app.world())
            .map(|(e, r)| (r.slot, e))
            .collect();
        assert_eq!(roots_before, roots_after_tick);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].hull.synapses[0].weight = 0.2;
        }
        app.update();
        let strut_pos = app.world().resource::<Art>().strut_pos.clone();
        let strut_neg = app.world().resource::<Art>().strut_neg.clone();
        let (strut0_pos_mat, strut0_pos_scale) = app
            .world_mut()
            .query::<(&StrutMesh, &MeshMaterial3d<StandardMaterial>, &Transform)>()
            .iter(app.world())
            .find(|(s, _, _)| s.slot == 0 && s.index == 0)
            .map(|(_, m, tf)| (m.0.clone(), tf.scale.x))
            .unwrap();
        assert_eq!(strut0_pos_mat, strut_pos);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].hull.synapses[0].weight = -1.2;
        }
        app.update();
        let (strut0_neg_mat, strut0_neg_scale) = app
            .world_mut()
            .query::<(&StrutMesh, &MeshMaterial3d<StandardMaterial>, &Transform)>()
            .iter(app.world())
            .find(|(s, _, _)| s.slot == 0 && s.index == 0)
            .map(|(_, m, tf)| (m.0.clone(), tf.scale.x))
            .unwrap();
        assert_eq!(strut0_neg_mat, strut_neg);
        assert!(strut0_neg_scale > strut0_pos_scale);
        let roots_after_weight_flip: Vec<(usize, Entity)> = app
            .world_mut()
            .query::<(Entity, &ShipRoot)>()
            .iter(app.world())
            .map(|(e, r)| (r.slot, e))
            .collect();
        assert_eq!(roots_before, roots_after_weight_flip);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            let armored = BrainHull::synthetic(
                68,
                [12, 12, 12, 8],
                &[1.0, 1.0, 1.0, 1.0],
                Vec::new(),
                Vec::new(),
            );
            game.world.set_hull_for_test(0, armored);
            game.world.ships[0].combat_points = 100.0;
        }
        app.update();

        let slot0_after = app
            .world_mut()
            .query::<(Entity, &ShipRoot)>()
            .iter(app.world())
            .find(|(_, r)| r.slot == 0)
            .unwrap()
            .0;
        let slot0_before = roots_before.iter().find(|(s, _)| *s == 0).unwrap().1;
        assert_ne!(slot0_after, slot0_before);

        let gold_vis = app
            .world_mut()
            .query::<(&TopRing, &Visibility)>()
            .iter(app.world())
            .find(|(r, _)| r.0 == 0)
            .unwrap()
            .1;
        assert_eq!(*gold_vis, Visibility::Inherited);

        app.world_mut().resource_mut::<Game<Nebula>>().world.ships[0].destroyed_at = Some(1);
        app.update();
        let gold_vis_dead = app
            .world_mut()
            .query::<(&TopRing, &Visibility)>()
            .iter(app.world())
            .find(|(r, _)| r.0 == 0)
            .unwrap()
            .1;
        assert_eq!(*gold_vis_dead, Visibility::Hidden);

        let big_pop = Population::with_seed(100, SENSE_COUNT, CONTROL_COUNT, 5);
        app.world_mut()
            .resource_mut::<Game<Nebula>>()
            .adopt(vec![big_pop])
            .unwrap();
        app.update();
        let root_count = app
            .world_mut()
            .query::<&ShipRoot>()
            .iter(app.world())
            .count();
        assert_eq!(root_count, 100);
        let bolt_pool = app
            .world_mut()
            .query::<&BoltVisual>()
            .iter(app.world())
            .count();
        assert!(bolt_pool >= 300, "bolt pool was {bolt_pool}");

        let small_pop = Population::with_seed(12, SENSE_COUNT, CONTROL_COUNT, 6);
        app.world_mut()
            .resource_mut::<Game<Nebula>>()
            .adopt(vec![small_pop])
            .unwrap();
        app.update();
        let shrunk_count = app
            .world_mut()
            .query::<&ShipRoot>()
            .iter(app.world())
            .count();
        assert_eq!(shrunk_count, 12);
    }

    #[test]
    fn bench_camera_and_ring_billboard_track_hero_and_impact_views() {
        let custom_eye = Vec3::new(-140.0, 95.0, 180.0);
        let ring_tf = billboard_ring_transform_from(Vec3::new(20.0, -10.0, 30.0), 15.0, custom_eye);
        let normal = (ring_tf.rotation * Vec3::Y).normalize();
        let to_eye = (custom_eye - Vec3::new(20.0, -10.0, 30.0)).normalize();
        assert!(normal.dot(to_eye) > 0.999);

        let mut app = test_app();
        app.insert_resource(BenchView::Hero);
        let cam_entity = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
            ))
            .id();
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].combat_points = 120.0;
            game.world.ships[0].pos = Vec3::new(40.0, 12.0, -25.0);
        }
        app.update();

        let ship0 = &app.world().resource::<Game<Nebula>>().world.ships[0];
        let ship0_pos = ship0.pos;
        let expected_hero_dist = Vec3::new(HERO_OFFSET_RIGHT, HERO_OFFSET_UP, HERO_OFFSET_FORWARD)
            .length()
            * hero_camera_offset_scale(ship0);
        let cam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        assert!((cam_tf.translation.distance(ship0_pos) - expected_hero_dist).abs() < 1e-2);
        let cam_look = cam_tf.forward().as_vec3();
        assert!(cam_look.dot((ship0_pos - cam_tf.translation).normalize()) > 0.999);

        let gold_tf = *app
            .world_mut()
            .query::<(&TopRing, &Transform)>()
            .iter(app.world())
            .find(|(r, _)| r.0 == 0)
            .unwrap()
            .1;
        let gold_normal = (gold_tf.rotation * Vec3::Y).normalize();
        let to_cam = (cam_tf.translation - ship0_pos).normalize();
        assert!(gold_normal.dot(to_cam) > 0.999);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            let evolved =
                BrainHull::synthetic(72, [12, 12, 12, 8], &[1.1, -0.8], Vec::new(), Vec::new());
            game.world.set_hull_for_test(3, evolved);
            game.world.ships[3].combat_points = 40.0;
            game.world.ships[3].pos = Vec3::new(-45.0, 8.0, 15.0);
        }
        app.update();
        let ship3 = &app.world().resource::<Game<Nebula>>().world.ships[3];
        let ship3_pos = ship3.pos;
        let expected_evolved_dist =
            Vec3::new(HERO_OFFSET_RIGHT, HERO_OFFSET_UP, HERO_OFFSET_FORWARD).length()
                * hero_camera_offset_scale(ship3);
        let evolved_cam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        assert!(
            (evolved_cam_tf.translation.distance(ship3_pos) - expected_evolved_dist).abs() < 1e-2
        );
        assert!(
            evolved_cam_tf
                .forward()
                .as_vec3()
                .dot((ship3_pos - evolved_cam_tf.translation).normalize())
                > 0.999
        );

        app.insert_resource(BenchView::Impact);
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            for (idx, ship) in game.world.ships.iter_mut().enumerate() {
                ship.pos = Vec3::new(-180.0 + idx as f32 * 4.0, -140.0, -160.0);
            }
            game.world.tick = 100;
            game.world.events.push(CombatEvent {
                id: 1,
                tick: 97,
                pos: Vec3::new(10.0, 20.0, 30.0),
                kind: EventKind::Vital,
                victim_slot: 1,
            });
            game.world.events.push(CombatEvent {
                id: 2,
                tick: 95,
                pos: Vec3::new(-30.0, 15.0, 25.0),
                kind: EventKind::Destroy,
                victim_slot: 2,
            });
        }
        app.update();

        let impact_pos = Vec3::new(-30.0, 15.0, 25.0);
        let impact_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        let expected_impact_eye = impact_pos + Vec3::new(0.0, IMPACT_HEIGHT, IMPACT_DISTANCE_HORIZ);
        assert!((impact_tf.translation - expected_impact_eye).length() < 1e-3);

        let (light_intensity, light_pos) = app
            .world_mut()
            .query_filtered::<(&PointLight, &Transform), With<ImpactLight>>()
            .single(app.world())
            .map(|(l, tf)| (l.intensity, tf.translation))
            .unwrap();
        assert!(light_intensity > 0.0);
        assert!((light_pos - Vec3::new(10.0, 20.0, 30.0)).length() < 1e-3);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].pos = expected_impact_eye;
        }
        app.update();
        let nudged_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        assert!(
            nudged_tf.translation.distance(expected_impact_eye) > IMPACT_SHIP_CLEARANCE,
            "impact camera failed to dodge stray foreground ship"
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[4].pos = Vec3::new(-85.0, 18.0, 25.0);
            game.world.ships[2].last_attacker = Some((4, 95));
        }
        app.update();
        let beam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        let attacker_muzzle =
            ship_muzzle_world(&app.world().resource::<Game<Nebula>>().world.ships[4]);
        let beam_mid = (attacker_muzzle + impact_pos) * 0.5;
        let to_mid = (beam_mid - beam_tf.translation).normalize();
        assert!(beam_tf.forward().as_vec3().dot(to_mid) > 0.999);
        assert!(
            project_ndc(attacker_muzzle, beam_tf.translation, beam_mid).is_some_and(|ndc| {
                ndc.x.abs() <= 0.85 && ndc.y.abs() <= 0.85 && !in_top_left_hud_zone(ndc)
            })
        );
        assert!(
            project_ndc(impact_pos, beam_tf.translation, beam_mid).is_some_and(|ndc| {
                ndc.x.abs() <= 0.85 && ndc.y.abs() <= 0.85 && !in_top_left_hud_zone(ndc)
            })
        );

        let corner = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 10.0, 0.0),
        ];
        let smoothed = chaikin_smooth(&corner);
        assert_eq!(smoothed.first().copied(), Some(corner[0]));
        assert_eq!(smoothed.last().copied(), Some(corner[2]));
        assert_eq!(smoothed.len(), 4);
        assert!((smoothed[1] - Vec3::new(7.5, 0.0, 0.0)).length() < 1e-4);
        assert!((smoothed[2] - Vec3::new(10.0, 2.5, 0.0)).length() < 1e-4);
    }

    #[test]
    fn camera_rig_zoom_orbit_follow_and_reset_without_mutating_game() {
        let mut app = test_app();
        app.add_plugins(bevy::input::InputPlugin);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ));
        let window_entity = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let cam_entity = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
            ))
            .id();
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].combat_points = 300.0;
            game.world.ships[0].pos = Vec3::new(25.0, 10.0, -15.0);
            game.world.ships[1].combat_points = 200.0;
            game.world.ships[1].pos = Vec3::new(-35.0, -8.0, 20.0);
            game.world.ships[2].combat_points = 100.0;
            game.world.ships[2].pos = Vec3::new(10.0, 40.0, 35.0);
        }
        app.update();

        let snapshot_before: Vec<(Vec3, f32)> = app
            .world()
            .resource::<Game<Nebula>>()
            .world
            .ships
            .iter()
            .map(|s| (s.pos, s.combat_points))
            .collect();
        let tick_before = app.world().resource::<Game<Nebula>>().world.tick;

        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: 3.0,
            window: window_entity,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
        app.update();
        let zoomed_in = app.world().resource::<CameraRig>().zoom;
        assert!((MIN_ZOOM..1.0).contains(&zoomed_in));

        app.world_mut().write_message(MouseWheel {
            unit: MouseScrollUnit::Pixel,
            x: 0.0,
            y: -480.0,
            window: window_entity,
            phase: bevy::input::touch::TouchPhase::Moved,
        });
        app.update();
        let zoomed_out = app.world().resource::<CameraRig>().zoom;
        assert!(zoomed_out > zoomed_in && zoomed_out <= MAX_ZOOM);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.world_mut().write_message(CursorMoved {
            window: window_entity,
            position: Vec2::new(400.0, 300.0),
            delta: Some(Vec2::new(80.0, 40.0)),
        });
        app.update();
        let rig_after_drag = *app.world().resource::<CameraRig>();
        assert!(rig_after_drag.yaw < 0.0);
        assert!(rig_after_drag.pitch > default_orbit_pitch() && rig_after_drag.pitch <= MAX_PITCH);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);

        let send_char = |app: &mut App, ch: &str| {
            app.world_mut().write_message(KeyboardInput {
                key_code: if ch == "f" {
                    KeyCode::KeyF
                } else {
                    KeyCode::KeyZ
                },
                logical_key: Key::Character(ch.into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window: window_entity,
            });
            app.update();
        };

        for expected in [Some(0), Some(1), Some(2), None] {
            send_char(&mut app, "f");
            assert_eq!(app.world().resource::<CameraRig>().follow_rank, expected);
        }

        send_char(&mut app, "f");
        assert_eq!(app.world().resource::<CameraRig>().follow_rank, Some(0));
        for _ in 0..25 {
            app.update();
        }
        let follow_cam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        let ship0_pos = app.world().resource::<Game<Nebula>>().world.ships[0].pos;
        let expected_follow_dist = FOLLOW_DISTANCE * app.world().resource::<CameraRig>().zoom;
        assert!(
            (follow_cam_tf.translation.distance(ship0_pos) - expected_follow_dist).abs() < 2.0,
            "expected follow distance ~{expected_follow_dist}, got {}",
            follow_cam_tf.translation.distance(ship0_pos)
        );

        send_char(&mut app, "z");
        let reset_rig = *app.world().resource::<CameraRig>();
        assert_eq!(reset_rig.zoom, 1.0);
        assert_eq!(reset_rig.yaw, 0.0);
        assert!((reset_rig.pitch - default_orbit_pitch()).abs() < 1e-5);
        assert_eq!(reset_rig.follow_rank, None);
        let reset_cam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        assert!((reset_cam_tf.translation - EYE).length() < 1e-2);

        let snapshot_after: Vec<(Vec3, f32)> = app
            .world()
            .resource::<Game<Nebula>>()
            .world
            .ships
            .iter()
            .map(|s| (s.pos, s.combat_points))
            .collect();
        assert_eq!(snapshot_before, snapshot_after);
        assert_eq!(
            app.world().resource::<Game<Nebula>>().world.tick,
            tick_before
        );
    }

    #[test]
    fn boundary_field_and_portal_vortex_sync_with_arena_radius_and_tick() {
        let mut app = test_app();
        app.update();

        let field_count = app
            .world_mut()
            .query::<&BoundaryField>()
            .iter(app.world())
            .count();
        let ring_count = app
            .world_mut()
            .query::<&BoundaryRing>()
            .iter(app.world())
            .count();
        assert_eq!(field_count, 1);
        assert_eq!(ring_count, 1);

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.current_radius = ARENA_START_RADIUS * 0.5;
            game.world.tick = 100;
        }
        app.update();

        let field_scale = app
            .world_mut()
            .query_filtered::<&Transform, With<BoundaryField>>()
            .single(app.world())
            .unwrap()
            .scale;
        let ring_scale = app
            .world_mut()
            .query_filtered::<&Transform, With<BoundaryRing>>()
            .single(app.world())
            .unwrap()
            .scale;
        assert!((field_scale - Vec3::splat(ARENA_START_RADIUS * 0.5)).length() < 1e-3);
        assert!((ring_scale - Vec3::splat(ARENA_START_RADIUS * 0.5)).length() < 1e-3);

        let art = app.world().resource::<Art>();
        let bf_mat = app
            .world()
            .resource::<Assets<BoundaryFieldMaterial>>()
            .get(&art.boundary_field_mat)
            .unwrap();
        assert!((bf_mat.params.x - 0.5).abs() < 1e-4);
        assert!((bf_mat.params.y - 4.0).abs() < 1e-4);

        let pv_mat = app
            .world()
            .resource::<Assets<PortalVortexMaterial>>()
            .get(&art.portal_vortex_mat)
            .unwrap();
        assert!((pv_mat.params.x - 3.5).abs() < 1e-4);
    }

    #[test]
    fn ship_trails_reset_on_teleport_bout_reset_and_death() {
        let mut app = test_app();
        app.update();

        for step in 1..=(TRAIL_POINTS as u32 + 2) {
            {
                let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
                game.world.tick = step;
                game.world.ships[0].pos = Vec3::new(step as f32 * 4.0, 0.0, 0.0);
            }
            app.update();
        }

        let len_after_flight = app.world().resource::<ShipTrails>().trails[0].points.len();
        assert_eq!(len_after_flight, TRAIL_POINTS);

        let teleport_tick = TRAIL_POINTS as u32 + 3;
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.tick = teleport_tick;
            game.world.ships[0].pos = Vec3::new(260.0, 40.0, -80.0);
        }
        app.update();
        let len_after_teleport = app.world().resource::<ShipTrails>().trails[0].points.len();
        assert_eq!(len_after_teleport, 1);

        for step in (teleport_tick + 1)..=(teleport_tick + 4) {
            {
                let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
                game.world.tick = step;
                game.world.ships[0].pos += Vec3::new(3.5, 0.0, 0.0);
            }
            app.update();
        }
        assert!(app.world().resource::<ShipTrails>().trails[0].points.len() >= 4);

        let break_tick = teleport_tick + 5;
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.bouts += 1;
            game.world.phase = Phase::Break { played: 0 };
            game.world.tick = break_tick;
        }
        app.update();
        assert!(
            app.world().resource::<ShipTrails>().trails[0]
                .points
                .is_empty()
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.phase = Phase::Bout {
                played: 0,
                length: 600,
            };
            game.world.tick = break_tick + 1;
            game.world.ships[0].pos += Vec3::new(5.0, 0.0, 0.0);
        }
        app.update();
        assert_eq!(
            app.world().resource::<ShipTrails>().trails[0].points.len(),
            1
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.tick = break_tick + 2;
            game.world.ships[0].pos += Vec3::new(3.5, 0.0, 0.0);
        }
        app.update();
        assert_eq!(
            app.world().resource::<ShipTrails>().trails[0].points.len(),
            2
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.tick = 1;
        }
        app.update();
        assert_eq!(
            app.world().resource::<ShipTrails>().trails[0].points.len(),
            1
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.tick = 2;
            game.world.ships[0].destroyed_at = Some(2);
        }
        app.update();
        assert!(
            app.world().resource::<ShipTrails>().trails[0]
                .points
                .is_empty()
        );
    }

    #[test]
    fn follow_ship_keeps_rank_when_leader_dies_and_event_attacker_checks_tick() {
        let mut app = test_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.world.ships[0].combat_points = 300.0;
            game.world.ships[1].combat_points = 200.0;
            game.world.ships[2].combat_points = 100.0;
            game.world.ships[0].destroyed_at = Some(10);
            game.world.ships[1].pos = Vec3::new(15.0, 2.0, -4.0);
            game.world.ships[2].pos = Vec3::new(-30.0, 5.0, 12.0);
            game.world.ships[1].last_attacker = Some((2, 40));
        }

        let game = app.world().resource::<Game<Nebula>>();
        let rig_silver = CameraRig {
            follow_rank: Some(1),
            ..CameraRig::default()
        };
        let silver_pos = rig_silver.follow_ship(game).unwrap().pos;
        assert_eq!(silver_pos, Vec3::new(15.0, 2.0, -4.0));

        let stale_ev = CombatEvent {
            id: 1,
            tick: 35,
            pos: Vec3::new(15.0, 2.0, -4.0),
            kind: EventKind::Core,
            victim_slot: 1,
        };
        assert!(event_attacker(&game.world, &stale_ev).is_none());

        let exact_ev = CombatEvent {
            tick: 40,
            ..stale_ev
        };
        assert_eq!(event_attacker(&game.world, &exact_ev).unwrap().0, 2);
    }

    #[test]
    fn observer_pan_and_free_fly_navigate_smoothly_and_suppress_app_hotkeys() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(100),
        ));
        app.init_resource::<Assets<Mesh>>();
        app.init_resource::<Assets<StandardMaterial>>();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.add_message::<KeyboardInput>();
        crate::app::plugin::<Nebula>(vec![DEFAULT_SHIPS], crate::world::WORLD_SIZE)(&mut app);
        plugin(&mut app);
        app.insert_resource(BenchView::Wide);

        let window_entity = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let cam_entity = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
            ))
            .id();
        app.update();
        app.update();

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Middle);
        app.world_mut().write_message(CursorMoved {
            window: window_entity,
            position: Vec2::new(300.0, 200.0),
            delta: Some(Vec2::new(100.0, -50.0)),
        });
        app.update();
        let panned_focus = app.world().resource::<CameraRig>().focus;
        assert!(
            panned_focus.distance(AIM) > 10.0,
            "middle-drag should pan focus away from default AIM"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Middle);

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyV,
            logical_key: Key::Character("v".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        let eye_before_fly = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        app.update();
        assert!(app.world().resource::<CameraRig>().is_flying());
        assert!(app.world().resource::<KeyCapture>().suppress_fly_keys);
        let eye_on_enter = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        assert!(
            eye_before_fly.distance(eye_on_enter) < 1e-2,
            "entering free-fly must not jump the camera"
        );

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ShiftLeft);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key: Key::Character("e".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyS,
            logical_key: Key::Character("s".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();

        assert_eq!(
            app.world().resource::<Game<Nebula>>().fast_forward,
            None,
            "E must not end round while free-flying"
        );
        let eye_after_fly = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        assert!(
            eye_after_fly.distance(eye_on_enter) > 30.0,
            "holding W+E+Shift should fly observer noticeably through the world"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyW);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyE);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::ShiftLeft);

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert!(!app.world().resource::<CameraRig>().is_flying());
        assert!(
            app.world().resource::<Messages<AppExit>>().is_empty(),
            "Esc while in toggled free-fly should exit free-fly without quitting the app"
        );
        let eye_after_exit = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        assert!(
            eye_after_exit.distance(eye_after_fly) < 1e-1,
            "exiting free-fly must keep the observer at the exact same position"
        );

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key: Key::Character("e".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert!(app.world().resource::<CameraRig>().is_flying());
        assert_eq!(
            app.world().resource::<Game<Nebula>>().fast_forward,
            None,
            "E must not end round while holding right-click free-fly"
        );

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key: Key::Character("f".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert!(
            app.world().resource::<CameraRig>().is_flying(),
            "Colemak physical KeyE producing logical 'f' must not exit free-fly"
        );
        assert_eq!(app.world().resource::<CameraRig>().follow_rank, None);

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert!(
            !app.world().resource::<CameraRig>().is_flying(),
            "Esc must exit right-click free-fly cleanly"
        );
        assert!(
            app.world().resource::<Messages<AppExit>>().is_empty(),
            "Esc during right-click free-fly must not quit the app"
        );
        app.update();
        assert!(
            !app.world().resource::<CameraRig>().is_flying(),
            "held right-click must not re-enter free-fly until released"
        );

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        app.update();
        assert!(!app.world().resource::<KeyCapture>().suppress_fly_keys);

        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        app.update();
        assert!(app.world().resource::<CameraRig>().is_flying());
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyF,
            logical_key: Key::Character("f".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert_eq!(app.world().resource::<CameraRig>().follow_rank, Some(0));
        app.update();
        assert_eq!(
            app.world().resource::<CameraRig>().follow_rank,
            Some(0),
            "F while holding right-click must remain in follow across frames"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        app.update();

        {
            let mut rig = app.world_mut().resource_mut::<CameraRig>();
            rig.reset();
            rig.focus = Vec3::new(1490.0, 0.0, 0.0);
            rig.zoom = MAX_ZOOM;
        }
        app.update();
        let far_eye = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        assert!(far_eye.length() > MAX_OBSERVER_RADIUS);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyV,
            logical_key: Key::Character("v".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        let far_fly_eye = app
            .world()
            .entity(cam_entity)
            .get::<Transform>()
            .unwrap()
            .translation;
        assert!(
            far_eye.distance(far_fly_eye) < 1e-2,
            "entering free-fly beyond MAX_OBSERVER_RADIUS must not jump inward"
        );

        app.world_mut().resource_mut::<Game<Nebula>>().fast_forward = Some(10);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        assert_eq!(app.world().resource::<Game<Nebula>>().fast_forward, None);
        assert!(
            app.world().resource::<CameraRig>().is_flying(),
            "Esc during fast-forward must cancel fast-forward before exiting free-fly"
        );

        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyV,
            logical_key: Key::Character("v".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: window_entity,
        });
        app.update();
        let far_focus = app.world().resource::<CameraRig>().focus;
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Middle);
        app.world_mut().write_message(CursorMoved {
            window: window_entity,
            position: Vec2::new(300.0, 200.0),
            delta: Some(Vec2::new(2.0, 0.0)),
        });
        app.update();
        let focus_after_small_pan = app.world().resource::<CameraRig>().focus;
        assert!(
            far_focus.distance(focus_after_small_pan) < 50.0,
            "first small pan after exiting free-fly far out must not snap inward"
        );
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Middle);
    }
}
