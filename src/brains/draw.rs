use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{Hdr, ShadowLodOrigin};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::Simulation;
use crate::brains::arena::{
    ARENA_START_RADIUS, BOLT_RADIUS, BOLT_TTL, BREAK_TICKS, CombatEvent, EventKind, FIRE_COOLDOWN,
    Nebula, Ship,
};
use crate::brains::materials::{
    BoundaryFieldMaterial, CrystalMaterial, GlassDomeMaterial, NebulaSkyMaterial,
    PortalVortexMaterial, register_materials,
};
use crate::brains::meshes::{
    cannon_barrel_mesh, crystal_pod_mesh, crystal_rock_base_mesh, crystal_shard_mesh,
    geodesic_dome_mesh, gimbal_ring_mesh, parabolic_dish_mesh, portal_ring_mesh,
    thruster_nozzle_mesh,
};
use crate::brains::topology::{
    BrainHull, CONTROL_COUNT, CORE_RADIUS, DISH_COUNT, DISH_POSITIONS, Endpoint, HIDDEN_RADIUS,
    MUZZLE_LOCAL, OUTPUT_POSITIONS, OUTPUT_RADIUS, SourcePod, unit_or_zero, vec_len,
};
use crate::game::Game;
use crate::rings::RING_COLORS;

pub const EYE: Vec3 = Vec3::new(0.0, 290.0, 580.0);
pub const AIM: Vec3 = Vec3::ZERO;
pub const FIELD_OF_VIEW: f32 = 48.0_f32.to_radians();
pub const FAR: f32 = 6000.0;

const SHARD_LIFETIME: u32 = 24;
const DESTROY_LIFETIME: u32 = 40;
const FLASH_LIFETIME: u32 = 8;
const _: () = assert!(SHARD_LIFETIME < BREAK_TICKS);
const _: () = assert!(DESTROY_LIFETIME < BREAK_TICKS);

const DUST_MOTE_COUNT: usize = 80;
const PORTAL_PYLONS: usize = 16;
const MAX_VFX_BURSTS: usize = 48;
const SHARDS_PER_BURST: usize = 6;

const SKY: Color = Color::srgb_u8(4, 5, 16);
const AMBIENT_BRIGHTNESS: f32 = 140.0;
const KEY_LIGHT: f32 = 6500.0;
const RIM_LIGHT: f32 = 4200.0;
const CYAN_VORTEX_LIGHT_INTENSITY: f32 = 2_800_000_000.0;
const VIOLET_ACCENT_LIGHT_INTENSITY: f32 = 900_000_000.0;

pub fn plugin(app: &mut App) {
    register_materials(app);
    app.insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb_u8(85, 100, 185),
            brightness: AMBIENT_BRIGHTNESS,
            ..default()
        })
        .insert_resource(BenchView::from_env())
        .init_resource::<Art>()
        .add_systems(Startup, setup)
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
                    sync_thrusters,
                    sync_leader_trim,
                ),
                sync_bolts,
                sync_vfx,
                sync_bench_camera,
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
            intensity: 0.17,
            low_frequency_boost: 0.65,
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
            color: Color::srgba(0.032, 0.022, 0.11, 1.0),
            falloff: FogFalloff::Linear {
                start: 680.0,
                end: 2350.0,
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
}

#[derive(Component)]
struct BoltVisual(usize);

#[derive(Component)]
struct BurstFlash(usize);

#[derive(Component)]
struct BurstShard {
    burst: usize,
    shard: usize,
}

#[derive(Component)]
struct TopRing(usize);

#[derive(Resource, Default)]
struct Art {
    sphere: Handle<Mesh>,
    cone: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    gyro_torus: Handle<Mesh>,
    bolt_capsule: Handle<Mesh>,
    ring_torus: Handle<Mesh>,
    shard_mesh: Handle<Mesh>,
    geodesic_dome: Handle<Mesh>,
    parabolic_dish: Handle<Mesh>,
    crystal_pod: Handle<Mesh>,
    thruster_nozzle: Handle<Mesh>,
    cannon_barrel: Handle<Mesh>,
    gimbal_ring: Handle<Mesh>,
    collar_ring: Handle<Mesh>,

    brass_metal: Handle<StandardMaterial>,
    steel_metal: Handle<StandardMaterial>,
    leader_gold_trim: Handle<StandardMaterial>,
    leader_silver_trim: Handle<StandardMaterial>,
    leader_bronze_trim: Handle<StandardMaterial>,
    muzzle_glow: Handle<StandardMaterial>,
    core_intact: Handle<StandardMaterial>,
    core_damaged: Handle<StandardMaterial>,
    dish_core_idle: Handle<StandardMaterial>,
    dish_core_excited: Handle<StandardMaterial>,
    pod_idle: Handle<StandardMaterial>,
    pod_cyan: Handle<StandardMaterial>,
    pod_magenta: Handle<StandardMaterial>,
    pod_shocked: Handle<StandardMaterial>,
    strut_pos: Handle<StandardMaterial>,
    strut_neg: Handle<StandardMaterial>,
    strut_forward: Handle<StandardMaterial>,
    gyro_gold: Handle<StandardMaterial>,
    thruster_glow: Handle<StandardMaterial>,
    thruster_core: Handle<StandardMaterial>,
    bolt_mat: Handle<StandardMaterial>,
    flash_absorb: Handle<StandardMaterial>,
    flash_vital: Handle<StandardMaterial>,
    flash_core: Handle<StandardMaterial>,
    shard_absorb: Handle<StandardMaterial>,
    shard_vital: Handle<StandardMaterial>,
    shard_core: Handle<StandardMaterial>,
    glass_starter: Handle<GlassDomeMaterial>,
    glass_evolved: Handle<GlassDomeMaterial>,
    glass_elite: Handle<GlassDomeMaterial>,
    dish_crystal: Handle<GlassDomeMaterial>,
    dish_crystal_excited: Handle<GlassDomeMaterial>,
    portal_vortex_mat: Handle<PortalVortexMaterial>,
    boundary_field_mat: Handle<BoundaryFieldMaterial>,

    bolt_pool_size: usize,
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

#[derive(SystemParam)]
struct SceneAssets<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    sky_materials: ResMut<'w, Assets<NebulaSkyMaterial>>,
    crystal_materials: ResMut<'w, Assets<CrystalMaterial>>,
    vortex_materials: ResMut<'w, Assets<PortalVortexMaterial>>,
    boundary_materials: ResMut<'w, Assets<BoundaryFieldMaterial>>,
    glass_materials: ResMut<'w, Assets<GlassDomeMaterial>>,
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

fn setup(mut commands: Commands, mut art: ResMut<Art>, assets: SceneAssets) {
    let SceneAssets {
        mut meshes,
        mut materials,
        mut sky_materials,
        mut crystal_materials,
        mut vortex_materials,
        mut boundary_materials,
        mut glass_materials,
    } = assets;
    art.sphere = meshes.add(Sphere::new(1.0).mesh().uv(24, 16));
    art.cone = meshes.add(Cone::new(1.0, 2.0));
    art.cylinder = meshes.add(Cylinder::new(1.0, 1.0));
    art.gyro_torus = meshes.add(
        Torus::new(0.88, 1.0)
            .mesh()
            .minor_resolution(18)
            .major_resolution(48),
    );
    art.bolt_capsule = meshes.add(Capsule3d::new(BOLT_RADIUS * 0.9, 9.0));
    art.ring_torus = meshes.add(
        Torus::new(0.968, 1.0)
            .mesh()
            .minor_resolution(20)
            .major_resolution(72),
    );
    art.shard_mesh = meshes.add(Sphere::new(1.0).mesh().ico(0).unwrap());
    art.geodesic_dome = meshes.add(geodesic_dome_mesh());
    art.parabolic_dish = meshes.add(parabolic_dish_mesh());
    art.crystal_pod = meshes.add(crystal_pod_mesh());
    art.thruster_nozzle = meshes.add(thruster_nozzle_mesh());
    art.cannon_barrel = meshes.add(cannon_barrel_mesh());
    art.gimbal_ring = meshes.add(gimbal_ring_mesh(0.915, 1.0, 32));
    art.collar_ring = meshes.add(gimbal_ring_mesh(0.74, 1.0, 16));

    art.brass_metal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(232, 186, 98),
        emissive: LinearRgba::rgb(0.22, 0.14, 0.025),
        metallic: 0.88,
        perceptual_roughness: 0.20,
        ..default()
    });
    art.steel_metal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(78, 92, 128),
        emissive: LinearRgba::rgb(0.02, 0.04, 0.08),
        metallic: 0.86,
        perceptual_roughness: 0.28,
        ..default()
    });
    art.leader_gold_trim = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 212, 98),
        LinearRgba::rgb(1.45, 0.96, 0.16),
        0.92,
        0.18,
    );
    art.leader_silver_trim = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(215, 232, 255),
        LinearRgba::rgb(0.78, 1.02, 1.38),
        0.92,
        0.16,
    );
    art.leader_bronze_trim = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(236, 138, 82),
        LinearRgba::rgb(1.05, 0.42, 0.12),
        0.90,
        0.22,
    );
    art.muzzle_glow = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(248, 125, 255),
        LinearRgba::rgb(3.6, 0.85, 4.4),
        0.2,
        0.14,
    );
    art.core_intact = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(105, 240, 255),
        LinearRgba::rgb(0.55, 3.8, 5.4),
        0.2,
        0.14,
    );
    art.core_damaged = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 128, 60),
        LinearRgba::rgb(6.5, 1.3, 0.18),
        0.2,
        0.2,
    );
    art.dish_core_idle = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(96, 218, 255),
        LinearRgba::rgb(0.18, 0.72, 1.15),
        0.25,
        0.16,
    );
    art.dish_core_excited = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(185, 252, 255),
        LinearRgba::rgb(1.1, 4.6, 6.2),
        0.18,
        0.12,
    );
    art.pod_idle = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(62, 165, 255),
        LinearRgba::rgb(0.18, 0.72, 1.55),
        0.35,
        0.12,
    );
    art.pod_cyan = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(120, 248, 255),
        LinearRgba::rgb(0.68, 4.6, 6.4),
        0.22,
        0.12,
    );
    art.pod_magenta = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 112, 245),
        LinearRgba::rgb(5.0, 0.72, 5.2),
        0.22,
        0.12,
    );
    art.pod_shocked = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 224, 108),
        LinearRgba::rgb(6.5, 4.2, 0.5),
        0.25,
        0.12,
    );
    art.strut_pos = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(86, 232, 255),
        LinearRgba::rgb(0.35, 2.8, 4.0),
        0.25,
        0.18,
    );
    art.strut_neg = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(176, 98, 255),
        LinearRgba::rgb(1.9, 0.45, 4.4),
        0.25,
        0.18,
    );
    art.strut_forward = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 218, 92),
        LinearRgba::rgb(4.8, 3.0, 0.4),
        0.3,
        0.16,
    );
    art.gyro_gold = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 214, 88),
        LinearRgba::rgb(4.2, 2.6, 0.35),
        0.85,
        0.18,
    );
    art.thruster_glow = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(85, 224, 255, 210),
        LinearRgba::rgb(0.65, 4.2, 7.2),
    );
    art.thruster_core = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(215, 252, 255, 240),
        LinearRgba::rgb(2.4, 7.6, 10.2),
    );
    art.glass_starter = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.08, 0.46, 1.02),
        rim_color: LinearRgba::rgb(0.26, 0.88, 1.42),
        edge_color: LinearRgba::rgb(0.32, 0.82, 1.24),
        params: Vec4::new(2.55, 0.032, 0.055, 1.08),
    });
    art.glass_evolved = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.22, 0.36, 1.12),
        rim_color: LinearRgba::rgb(0.46, 0.86, 1.58),
        edge_color: LinearRgba::rgb(0.72, 0.88, 1.32),
        params: Vec4::new(2.35, 0.036, 0.062, 1.32),
    });
    art.glass_elite = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.28, 0.48, 1.10),
        rim_color: LinearRgba::rgb(1.22, 0.92, 0.42),
        edge_color: LinearRgba::rgb(1.26, 0.96, 0.38),
        params: Vec4::new(2.25, 0.038, 0.065, 1.38),
    });
    art.dish_crystal = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.14, 0.68, 1.22),
        rim_color: LinearRgba::rgb(0.48, 1.08, 1.56),
        edge_color: LinearRgba::rgb(0.62, 1.04, 1.38),
        params: Vec4::new(2.1, 0.052, 0.11, 1.22),
    });
    art.dish_crystal_excited = glass_materials.add(GlassDomeMaterial {
        tint_color: LinearRgba::rgb(0.32, 0.96, 1.44),
        rim_color: LinearRgba::rgb(0.92, 1.56, 1.92),
        edge_color: LinearRgba::rgb(1.12, 1.64, 1.88),
        params: Vec4::new(1.9, 0.056, 0.18, 1.52),
    });
    art.bolt_mat = hdr_emissive_mat(
        &mut materials,
        Color::srgb(1.0, 0.72, 0.96),
        LinearRgba::rgb(12.0, 1.4, 8.5),
        0.0,
        0.12,
    );
    art.flash_absorb = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(110, 242, 255, 235),
        LinearRgba::rgb(1.4, 7.6, 11.2),
    );
    art.flash_vital = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 110, 225, 240),
        LinearRgba::rgb(13.5, 1.6, 9.0),
    );
    art.flash_core = hdr_add_mat(
        &mut materials,
        Color::srgba_u8(255, 220, 110, 245),
        LinearRgba::rgb(15.5, 8.8, 1.4),
    );
    art.shard_absorb = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(115, 245, 255),
        LinearRgba::rgb(0.5, 3.6, 5.2),
        0.2,
        0.18,
    );
    art.shard_vital = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 108, 230),
        LinearRgba::rgb(5.5, 0.8, 4.2),
        0.2,
        0.18,
    );
    art.shard_core = hdr_emissive_mat(
        &mut materials,
        Color::srgb_u8(255, 218, 96),
        LinearRgba::rgb(6.5, 3.6, 0.5),
        0.2,
        0.18,
    );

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
            range: 1500.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, -165.0, -425.0),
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
    let crystal_mats = [
        crystal_materials.add(CrystalMaterial {
            base_color: LinearRgba::rgb(0.032, 0.014, 0.145),
            tip_color: LinearRgba::rgb(0.46, 0.15, 0.88),
            rim_color: LinearRgba::rgb(0.44, 0.42, 1.05),
            params: Vec4::new(2.5, 0.72, 0.34, 0.68),
        }),
        crystal_materials.add(CrystalMaterial {
            base_color: LinearRgba::rgb(0.012, 0.044, 0.135),
            tip_color: LinearRgba::rgb(0.08, 0.72, 0.96),
            rim_color: LinearRgba::rgb(0.28, 0.92, 1.12),
            params: Vec4::new(2.4, 0.76, 0.38, 0.72),
        }),
        crystal_materials.add(CrystalMaterial {
            base_color: LinearRgba::rgb(0.018, 0.022, 0.155),
            tip_color: LinearRgba::rgb(0.20, 0.34, 0.94),
            rim_color: LinearRgba::rgb(0.24, 0.70, 1.08),
            params: Vec4::new(2.6, 0.70, 0.32, 0.66),
        }),
        crystal_materials.add(CrystalMaterial {
            base_color: LinearRgba::rgb(0.052, 0.012, 0.132),
            tip_color: LinearRgba::rgb(0.68, 0.15, 0.78),
            rim_color: LinearRgba::rgb(0.84, 0.36, 1.02),
            params: Vec4::new(2.5, 0.70, 0.34, 0.65),
        }),
    ];
    let rock_mat = crystal_materials.add(CrystalMaterial {
        base_color: LinearRgba::rgb(0.022, 0.016, 0.064),
        tip_color: LinearRgba::rgb(0.075, 0.048, 0.175),
        rim_color: LinearRgba::rgb(0.24, 0.26, 0.62),
        params: Vec4::new(3.0, 0.46, 0.08, 0.38),
    });

    let palette = CrystalPalette {
        shard_mesh: &crystal_shard,
        rock_mesh: &crystal_rock,
        crystal_mats: &crystal_mats,
        rock_mat: &rock_mat,
    };

    let cam_fwd = (AIM - EYE).normalize();
    let cam_right = Vec3::X;
    let cam_up = cam_right.cross(cam_fwd).normalize();
    let cam_point =
        |cx: f32, cy: f32, depth: f32| EYE + cam_right * cx + cam_up * cy + cam_fwd * depth;

    let foreground_clusters = [
        CrystalClusterSpec {
            origin: cam_point(-254.0, -152.0, 325.0),
            up_dir: cam_right * 0.42 + cam_up * 0.88 - cam_fwd * 0.10,
            scale: 60.0,
            shard_count: 5,
            primary_mat: 0,
        },
        CrystalClusterSpec {
            origin: cam_point(286.0, -166.0, 345.0),
            up_dir: -cam_right * 0.46 + cam_up * 0.85 - cam_fwd * 0.10,
            scale: 46.0,
            shard_count: 4,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: cam_point(-278.0, 108.0, 340.0),
            up_dir: cam_right * 0.56 - cam_up * 0.80 - cam_fwd * 0.10,
            scale: 46.0,
            shard_count: 4,
            primary_mat: 2,
        },
        CrystalClusterSpec {
            origin: cam_point(256.0, 150.0, 330.0),
            up_dir: -cam_right * 0.44 - cam_up * 0.88 - cam_fwd * 0.10,
            scale: 56.0,
            shard_count: 5,
            primary_mat: 3,
        },
        CrystalClusterSpec {
            origin: cam_point(-215.0, -118.0, 440.0),
            up_dir: cam_right * 0.30 + cam_up * 0.94 - cam_fwd * 0.08,
            scale: 74.0,
            shard_count: 6,
            primary_mat: 1,
        },
        CrystalClusterSpec {
            origin: cam_point(235.0, -78.0, 455.0),
            up_dir: -cam_right * 0.32 + cam_up * 0.93 - cam_fwd * 0.08,
            scale: 72.0,
            shard_count: 6,
            primary_mat: 0,
        },
    ];
    for spec in foreground_clusters {
        spawn_crystal_cluster(&mut commands, &palette, spec, &mut rng);
    }

    for side_idx in 0..2 {
        let side = if side_idx == 0 { -1.0_f32 } else { 1.0 };
        for step in 0..8 {
            let t = step as f32 / 7.0;
            let azimuth_deg = 32.0 + t * 116.0 + rng.random_range(-4.5..4.5);
            let azimuth = azimuth_deg.to_radians();
            let ring_r = rng.random_range(405.0..565.0);
            let x = side * azimuth.sin() * ring_r;
            let z = -azimuth.cos() * ring_r;
            let y = -195.0 + t * 215.0 + rng.random_range(-34.0..34.0);
            let origin = Vec3::new(x, y, z);
            let inward = Vec3::new(-x, 0.0, -z).normalize_or_zero();
            let up_dir = (Vec3::Y + inward * rng.random_range(0.14..0.34)).normalize();
            let scale = rng.random_range(64.0..98.0);
            let shard_count = rng.random_range(4..=6);
            spawn_crystal_cluster(
                &mut commands,
                &palette,
                CrystalClusterSpec {
                    origin,
                    up_dir,
                    scale,
                    shard_count,
                    primary_mat: (step + side_idx * 2) % crystal_mats.len(),
                },
                &mut rng,
            );
        }
    }

    for side_idx in 0..2 {
        let side = if side_idx == 0 { -1.0_f32 } else { 1.0 };
        for i in 0..6 {
            let t = i as f32 / 5.0;
            let x = side * (230.0 + t * 560.0 + rng.random_range(-28.0..28.0));
            let z = -690.0 - rng.random_range(0.0..290.0);
            let y = -155.0 + t * 195.0 + rng.random_range(-35.0..45.0);
            let origin = Vec3::new(x, y, z);
            let up_dir = Vec3::new(-side * rng.random_range(0.04..0.15), 1.0, 0.05).normalize();
            let scale = rng.random_range(165.0..255.0);
            let shard_count = rng.random_range(3..=4);
            spawn_crystal_cluster(
                &mut commands,
                &palette,
                CrystalClusterSpec {
                    origin,
                    up_dir,
                    scale,
                    shard_count,
                    primary_mat: (i + side_idx) % crystal_mats.len(),
                },
                &mut rng,
            );
        }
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
            Transform::from_xyz(0.0, -182.0, -442.0).with_rotation(Quat::from_rotation_x(0.24)),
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
                let crystal_mat = crystal_mats[if i % 2 == 0 { 1 } else { 0 }].clone();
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
        Color::srgba(0.18, 0.88, 1.0, 0.14),
        LinearRgba::rgb(0.05, 0.28, 0.42),
    );
    commands.spawn((
        BoundaryRing,
        Mesh3d(boundary_mesh),
        MeshMaterial3d(boundary_mat),
        Transform::from_scale(Vec3::splat(ARENA_START_RADIUS)),
        NotShadowCaster,
    ));

    let halo_emissives = [
        LinearRgba::rgb(3.8, 2.4, 0.35),
        LinearRgba::rgb(2.0, 2.7, 3.6),
        LinearRgba::rgb(2.6, 1.0, 0.26),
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
            Mesh3d(art.sphere.clone()),
            MeshMaterial3d(art.flash_vital.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        for shard in 0..SHARDS_PER_BURST {
            commands.spawn((
                BurstShard { burst, shard },
                Mesh3d(art.shard_mesh.clone()),
                MeshMaterial3d(art.shard_vital.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

fn ensure_bolt_pool(commands: &mut Commands, art: &mut Art, needed: usize) {
    while art.bolt_pool_size < needed {
        let idx = art.bolt_pool_size;
        commands.spawn((
            BoltVisual(idx),
            Mesh3d(art.bolt_capsule.clone()),
            MeshMaterial3d(art.bolt_mat.clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NotShadowCaster,
        ));
        art.bolt_pool_size += 1;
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

fn hull_complexity(hull: &BrainHull) -> usize {
    hull.hidden_pods.len()
        + hull.gyros.len() * 2
        + hull.forward_links.len() * 2
        + hull.gene_count.saturating_sub(52) / 6
}

fn spawn_ship_entity(commands: &mut Commands, art: &Art, slot: usize, ship: &Ship) {
    let hull = &ship.hull;
    let is_evolved =
        !hull.hidden_pods.is_empty() || !hull.gyros.is_empty() || !hull.forward_links.is_empty();
    let complexity = hull_complexity(hull);
    let glass = if !is_evolved {
        art.glass_starter.clone()
    } else if complexity >= 8 {
        art.glass_elite.clone()
    } else {
        art.glass_evolved.clone()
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
        .with_children(|root| {
            let spine_radius = if is_evolved { 1.32 } else { 0.96 };
            let spine_length = if is_evolved { 23.5 } else { 22.0 };
            root.spawn((
                Mesh3d(art.cylinder.clone()),
                MeshMaterial3d(frame_mat.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(
                    spine_radius,
                    spine_length,
                    spine_radius,
                )),
                NotShadowCaster,
            ));

            root.spawn((
                CoreMesh(slot),
                Mesh3d(art.crystal_pod.clone()),
                MeshMaterial3d(art.core_intact.clone()),
                Transform::from_scale(Vec3::splat(CORE_RADIUS)),
                NotShadowCaster,
            ));

            root.spawn((
                Mesh3d(art.collar_ring.clone()),
                MeshMaterial3d(frame_mat.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::splat(CORE_RADIUS * 1.24)),
                NotShadowCaster,
            ));

            if is_evolved {
                let dome_r = 7.6 + (hull.hidden_pods.len().min(6) as f32) * 0.35;
                let gimbal_r = dome_r * 1.035;

                root.spawn((
                    Mesh3d(art.gimbal_ring.clone()),
                    MeshMaterial3d(art.brass_metal.clone()),
                    Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 0.28, 0.0, 0.22))
                        .with_scale(Vec3::splat(CORE_RADIUS * 1.48)),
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
                    let lobe_center = Vec3::new(side * 4.4, 0.5, 0.0);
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
                            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.30, 0.0, side * 0.24))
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
                                FRAC_PI_2 - 0.18,
                                side * 0.42,
                                0.0,
                            ))
                            .with_scale(Vec3::splat(gimbal_r * 0.99)),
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

                for side in [-1.0_f32, 1.0] {
                    let nozzle_pos = Vec3::new(side * 3.15, -0.35, OUTPUT_POSITIONS[2].z + 0.85);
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

                    let plume_base = nozzle_pos + Vec3::Z * 0.72;
                    root.spawn((
                        ThrusterMesh {
                            slot,
                            base_offset: plume_base,
                            width_scale: 1.48,
                            length_scale: 1.15,
                        },
                        Mesh3d(art.cone.clone()),
                        MeshMaterial3d(art.thruster_glow.clone()),
                        Transform::from_translation(plume_base + Vec3::Z * 2.5)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::new(1.48, 2.5, 1.48)),
                        Visibility::Inherited,
                        NotShadowCaster,
                    ));
                    root.spawn((
                        ThrusterMesh {
                            slot,
                            base_offset: plume_base,
                            width_scale: 0.78,
                            length_scale: 0.76,
                        },
                        Mesh3d(art.cone.clone()),
                        MeshMaterial3d(art.thruster_core.clone()),
                        Transform::from_translation(plume_base + Vec3::Z * 1.7)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                            .with_scale(Vec3::new(0.78, 1.7, 0.78)),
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
                    MeshMaterial3d(art.steel_metal.clone()),
                    Transform::from_xyz(0.0, -0.5, barrel_breech_z)
                        .with_scale(Vec3::new(0.84, 0.84, barrel_len)),
                    NotShadowCaster,
                ));

                let nozzle_pos = Vec3::new(0.0, 0.0, OUTPUT_POSITIONS[2].z + OUTPUT_RADIUS + 0.55);
                root.spawn((
                    Mesh3d(art.thruster_nozzle.clone()),
                    MeshMaterial3d(art.steel_metal.clone()),
                    Transform::from_translation(nozzle_pos).with_scale(Vec3::splat(1.58)),
                    NotShadowCaster,
                ));

                let plume_base = nozzle_pos + Vec3::Z * 0.65;
                root.spawn((
                    ThrusterMesh {
                        slot,
                        base_offset: plume_base,
                        width_scale: 1.24,
                        length_scale: 0.92,
                    },
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.thruster_glow.clone()),
                    Transform::from_translation(plume_base + Vec3::Z * 2.2)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                        .with_scale(Vec3::new(1.24, 2.2, 1.24)),
                    Visibility::Inherited,
                    NotShadowCaster,
                ));
                root.spawn((
                    ThrusterMesh {
                        slot,
                        base_offset: plume_base,
                        width_scale: 0.64,
                        length_scale: 0.62,
                    },
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.thruster_core.clone()),
                    Transform::from_translation(plume_base + Vec3::Z * 1.5)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                        .with_scale(Vec3::new(0.64, 1.5, 0.64)),
                    Visibility::Inherited,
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
                    Transform::from_translation(DISH_POSITIONS[dish]).with_scale(Vec3::splat(r)),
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
                        Mesh3d(art.crystal_pod.clone()),
                        MeshMaterial3d(art.dish_core_idle.clone()),
                        Transform::from_xyz(0.0, 0.0, -0.10).with_scale(Vec3::splat(0.24)),
                        NotShadowCaster,
                    ));
                });
            }

            for (output, &pos) in OUTPUT_POSITIONS.iter().enumerate() {
                let mut pod_cmd = root.spawn((
                    OutputMesh { slot, output },
                    Mesh3d(art.crystal_pod.clone()),
                    MeshMaterial3d(art.pod_idle.clone()),
                    Transform::from_translation(pos).with_scale(Vec3::splat(OUTPUT_RADIUS)),
                    Visibility::Inherited,
                    NotShadowCaster,
                ));
                if is_evolved {
                    pod_cmd.with_children(|pod_node| {
                        pod_node.spawn((
                            Mesh3d(art.collar_ring.clone()),
                            MeshMaterial3d(art.brass_metal.clone()),
                            Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                .with_scale(Vec3::splat(1.16)),
                            NotShadowCaster,
                        ));
                    });
                }
            }

            for (hidden, pod) in hull.hidden_pods.iter().enumerate() {
                root.spawn((
                    HiddenPodMesh { slot, hidden },
                    Mesh3d(art.crystal_pod.clone()),
                    MeshMaterial3d(art.pod_idle.clone()),
                    Transform::from_translation(pod.local_pos)
                        .with_scale(Vec3::splat(HIDDEN_RADIUS)),
                    Visibility::Inherited,
                    NotShadowCaster,
                ));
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
                let radius = (0.24 + 0.18 * strut.weight.abs().min(1.5)).min(0.52);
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
}

type BoundaryFilter = Or<(With<BoundaryRing>, With<BoundaryField>)>;

fn sync_boundary(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut boundaries: Query<&mut Transform, BoundaryFilter>,
    mut boundary_materials: ResMut<Assets<BoundaryFieldMaterial>>,
    mut vortex_materials: ResMut<Assets<PortalVortexMaterial>>,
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

type BurstQuery<'w, 's, C, F> = Query<
    'w,
    's,
    (
        &'static C,
        &'static mut Transform,
        &'static mut Visibility,
        &'static mut MeshMaterial3d<StandardMaterial>,
    ),
    F,
>;

fn sync_cores(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut cores: Query<(&CoreMesh, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let nebula = &game.world;
    for (core, mut mat) in &mut cores {
        let Some(ship) = nebula.ships.get(core.0) else {
            continue;
        };
        let want = if ship.core_hits > 0 {
            &art.core_damaged
        } else {
            &art.core_intact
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
    mut trims: Query<(&LeaderTrimMesh, &mut MeshMaterial3d<StandardMaterial>)>,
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
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (out, mut vis, mut mat) in &mut outputs {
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
            let val = ship.last_controls[out.output];
            let want = if ship.shock_ticks > 0 {
                &art.pod_shocked
            } else if val > 0.25 {
                &art.pod_cyan
            } else if val < -0.25 {
                &art.pod_magenta
            } else {
                &art.pod_idle
            };
            if mat.0 != *want {
                mat.0 = want.clone();
            }
        }
    }
}

fn sync_hiddens(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut hiddens: Query<(
        &HiddenPodMesh,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let nebula = &game.world;
    for (hid, mut vis, mut mat) in &mut hiddens {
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
            let ctrl = ship.last_controls[hid.hidden % CONTROL_COUNT];
            let want = if ship.shock_ticks > 0 {
                &art.pod_shocked
            } else if ctrl > 0.3 {
                &art.pod_cyan
            } else if ctrl < -0.3 {
                &art.pod_magenta
            } else {
                &art.pod_idle
            };
            if mat.0 != *want {
                mat.0 = want.clone();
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
            let radius = (0.24 + 0.18 * edge.weight.abs().min(1.5)).min(0.52);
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

fn sync_thrusters(
    game: Res<Game<Nebula>>,
    mut thrusters: Query<(&ThrusterMesh, &mut Transform, &mut Visibility)>,
) {
    let nebula = &game.world;
    for (thruster, mut tf, mut vis) in &mut thrusters {
        let Some(ship) = nebula.ships.get(thruster.slot) else {
            continue;
        };
        let thrust = ship.last_controls[2].max(0.0);
        let active = ship.is_alive() && thrust > 0.05;
        vis.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if active {
            let mult = if ship.output_alive[2] { 1.0 } else { 0.45 };
            let len = (2.0 + 5.2 * thrust) * mult * thruster.length_scale;
            let width = thruster.width_scale * mult;
            tf.scale = Vec3::new(width, len, width);
            tf.translation = thruster.base_offset + Vec3::new(0.0, 0.0, len);
        }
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

    for (visual, mut tf, mut vis) in &mut visuals {
        match bolts.get(visual.0) {
            Some(bolt) => {
                let dir = unit_or_zero(bolt.vel);
                let rot = if dir.length_squared() > 1e-6 {
                    Quat::from_rotation_arc(Vec3::Y, dir)
                } else {
                    Quat::IDENTITY
                };
                tf.set_if_neq(Transform::from_translation(bolt.pos).with_rotation(rot));
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn shard_direction(event_id: u64, shard: usize) -> Vec3 {
    let idx = (event_id as usize).wrapping_mul(17).wrapping_add(shard);
    let y = 1.0 - 2.0 * ((shard as f32 + 0.5) / SHARDS_PER_BURST as f32);
    let r = (1.0 - y * y).max(0.0).sqrt();
    let theta = idx as f32 * 2.399_963_1;
    Vec3::new(theta.cos() * r, y, theta.sin() * r)
}

fn sync_vfx(
    game: Res<Game<Nebula>>,
    art: Res<Art>,
    mut flashes: BurstQuery<BurstFlash, Without<BurstShard>>,
    mut shards: BurstQuery<BurstShard, Without<BurstFlash>>,
) {
    let nebula = &game.world;
    let recent: Vec<&CombatEvent> = nebula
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
        .collect();

    for (flash, mut tf, mut vis, mut mat) in &mut flashes {
        let Some(&ev) = recent.get(flash.0) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let age = nebula.tick.saturating_sub(ev.tick);
        let flash_cap = if ev.kind == EventKind::Destroy {
            FLASH_LIFETIME + 6
        } else {
            FLASH_LIFETIME
        };
        if age >= flash_cap {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let frac = 1.0 - age as f32 / flash_cap as f32;
        let max_r = match ev.kind {
            EventKind::Absorb => 5.2,
            EventKind::Vital => 6.8,
            EventKind::Core => 8.0,
            EventKind::Destroy => 13.5,
        };
        let radius = max_r * (0.35 + 0.65 * (1.0 - frac * frac));
        tf.set_if_neq(Transform::from_translation(ev.pos).with_scale(Vec3::splat(radius * frac)));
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
        let dir = shard_direction(ev.id, shard.shard);
        let speed = if ev.kind == EventKind::Destroy {
            1.65
        } else {
            1.05
        };
        let pos = ev.pos + dir * (age as f32 * speed);
        let size = (1.0 - progress)
            * if ev.kind == EventKind::Destroy {
                2.8
            } else {
                1.8
            };
        let rot = Quat::from_euler(EulerRot::XYZ, age as f32 * 0.2, age as f32 * 0.15, 0.0);
        tf.set_if_neq(
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(Vec3::splat(size.max(0.05))),
        );
        let want = match ev.kind {
            EventKind::Absorb => &art.shard_absorb,
            EventKind::Vital => &art.shard_vital,
            EventKind::Core | EventKind::Destroy => &art.shard_core,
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

fn sync_bench_camera(
    game: Res<Game<Nebula>>,
    view: Res<BenchView>,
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
            let target_ship = game
                .top(0, 3)
                .into_iter()
                .map(|specimen| &nebula.ships[game.actor(0, specimen)])
                .find(|ship| ship.is_alive())
                .or_else(|| {
                    nebula
                        .ships
                        .iter()
                        .filter(|ship| ship.is_alive())
                        .max_by_key(|ship| {
                            ship.hull.hidden_pods.len()
                                + ship.hull.gyros.len() * 2
                                + ship.hull.forward_links.len()
                        })
                });
            if let Some(ship) = target_ship {
                let basis = ship.basis();
                let eye = ship.pos + basis.right * 24.0 + basis.up * 18.0 - basis.forward * 48.0;
                let target = Transform::from_translation(eye).looking_at(ship.pos, Vec3::Y);
                cam_tf.set_if_neq(target);
            }
        }
        BenchView::Impact => {
            let focus = nebula
                .events
                .iter()
                .filter(|ev| nebula.tick.saturating_sub(ev.tick) <= 8)
                .max_by_key(|ev| (event_priority(ev.kind), ev.tick, ev.id))
                .map(|ev| ev.pos)
                .or_else(|| closest_alive_pair_centroid(&nebula.ships));
            if let Some(pos) = focus {
                let eye = pos + Vec3::new(0.0, 42.0, 96.0);
                let target = Transform::from_translation(eye).looking_at(pos, Vec3::Y);
                cam_tf.set_if_neq(target);
            }
        }
    }
}

fn sync_rings(
    game: Res<Game<Nebula>>,
    cameras: Query<&Transform, (With<Camera3d>, Without<TopRing>)>,
    mut rings: Query<(&TopRing, &mut Transform, &mut Visibility)>,
) {
    let eye = cameras.iter().next().map_or(EYE, |tf| tf.translation);
    let top = game.top(0, RING_COLORS.len());
    for (ring, mut tf, mut vis) in &mut rings {
        let wearer = top
            .get(ring.0)
            .map(|&specimen| &game.world.ships[game.actor(0, specimen)])
            .filter(|ship| ship.is_alive());
        match wearer {
            Some(ship) => {
                let target =
                    billboard_ring_transform_from(ship.pos, ship.hull.bounding_radius * 1.22, eye);
                tf.set_if_neq(target);
                vis.set_if_neq(Visibility::Inherited);
            }
            None => {
                vis.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::CameraProjection;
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

        let ship0_pos = app.world().resource::<Game<Nebula>>().world.ships[0].pos;
        let ship0_basis = app.world().resource::<Game<Nebula>>().world.ships[0].basis();
        let expected_hero_eye = ship0_pos + ship0_basis.right * 24.0 + ship0_basis.up * 18.0
            - ship0_basis.forward * 48.0;
        let cam_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        assert!((cam_tf.translation - expected_hero_eye).length() < 1e-3);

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

        app.insert_resource(BenchView::Impact);
        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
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

        let impact_tf = *app.world().entity(cam_entity).get::<Transform>().unwrap();
        let expected_impact_eye = Vec3::new(-30.0, 15.0, 25.0) + Vec3::new(0.0, 42.0, 96.0);
        assert!((impact_tf.translation - expected_impact_eye).length() < 1e-3);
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
}
