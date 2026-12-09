use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use crate::app::Simulation;
use crate::game::Game;
use crate::gods::archipelago::{
    ARENA_RADIUS, Archipelago, BLESS_BEAM_TICKS, BLESS_RADIUS, FruitOrigin, MORTAL_RADIUS,
    OUTER_RING_INNER, PLAZA_RADIUS, SMITE_FLASH_TICKS, SMITE_RADIUS, SMITE_TELEGRAPH_TICKS,
    TOTEM_RADIUS, TOTEM_RING_RADIUS, bridge_arch_y, bridge_half_width, surface_y, totem_axes,
};
use crate::gods::environment::{
    EnvironmentArt, PANTHEON_ARC_BASE_Y, PANTHEON_ARC_RISE_Y, SharedEnvKit,
    arched_stone_bridge_mesh, init_environment_art, spawn_arched_stone_bridge,
    spawn_outer_ring_walkways_and_orchards, spawn_pantheon_sky_bridge,
    spawn_plaza_embankments_and_cliffs,
};
use crate::gods::mortals::{
    MortalMaterials, MortalMeshes, MortalSprite, init_mortal_materials, init_mortal_meshes,
    spawn_mortal_slot, sync_mortal_bless_rings, sync_mortal_bodies, sync_mortal_canal_rings,
    sync_mortal_cargo_fruits, sync_mortal_cargo_pips, sync_mortal_cargo_rings,
    sync_mortal_cargo_roots, sync_mortal_contact_shadows, sync_mortal_dash_and_panic,
    sync_mortal_dizzy_stars, sync_mortal_roots, sync_mortal_stun_rigs,
};
use crate::gods::pantheon::{
    PantheonMaterials, PantheonMeshes, init_pantheon_materials, init_pantheon_meshes,
    spawn_deity_throne, sync_deity_bless_auras, sync_deity_hands, sync_deity_heads,
    sync_deity_mana_gems, sync_deity_mandalas, sync_deity_smite_auras, sync_deity_thrones,
};
use crate::gods::shrines::{
    ShrineMeshes, init_shrine_meshes, spawn_totem_shrine, sync_totem_cores, sync_totem_poses,
    sync_totem_pulses,
};
use crate::gods::sky::{SkyDomeMaterial, register_sky, spawn_sky_clouds_and_citadel};
use crate::gods::water::{
    WaterSurfaceMaterial, WaterfallKit, WaterfallLipRoller, WaterfallMistPuff,
    canal_water_disc_mesh, register_water, spawn_cascading_waterfalls,
};
use crate::rings::RING_COLORS;
use crate::world::WORLD_SIZE;

const EYE: Vec3 = Vec3::new(0.0, 340.0, 1120.0);
const AIM: Vec3 = Vec3::new(0.0, 44.0, -32.0);
const FIELD_OF_VIEW: f32 = 20.6_f32.to_radians();
const FAR: f32 = 6800.0;

const SKY: Color = Color::srgb_u8(74, 148, 234);
const AMBIENT: f32 = 420.0;
const SUNLIGHT: f32 = 10400.0;
const SKY_BOUNCE_LIGHT: f32 = 3100.0;
const LIGHT_WAY: Vec3 = Vec3::new(0.58, -0.72, -0.38);
const FILL_LIGHT_WAY: Vec3 = Vec3::new(-0.62, -0.22, 0.75);

const SHADOW_MIN_DISTANCE: f32 = 620.0;
const SHADOW_FIRST_BOUND: f32 = 1180.0;
const SHADOW_MAX_DISTANCE: f32 = 1620.0;

const HALO_OUTER_RADIUS: f32 = 42.0;
pub(crate) const THRONE_BOB_AMP: f32 = 2.2;

const BRIDGE_KERB_HEIGHT: f32 = 0.35;
const _: () = assert!(BRIDGE_KERB_HEIGHT <= 0.50);

const RETICLE_MAX_VISIBLE_RADIUS: f32 = 11.2;
const BLESS_MAX_VISIBLE_RADIUS: f32 = BLESS_RADIUS;
const SMITE_OWNER_RING_RADIUS: f32 = 53.2;
const SMITE_MAX_VISIBLE_RADIUS: f32 = 60.0;
pub(crate) const SACRIFICE_PULSE_TICKS: u32 = 26;
const BLESS_CONE_HEIGHT: f32 = 168.0;
const BLESS_CONE_TOP_RADIUS: f32 = 6.5;
const BLESS_CONE_PEAK_ALPHA: f32 = 0.132;
const MORTAL_ANGEL_HALO_Y: f32 = 22.25;

const WATERFALL_DEGS: [f32; 5] = [196.0, 220.0, 246.0, 272.0, 294.0];
const BLESS_MOTES: usize = 16;

type Rgb = (u8, u8, u8);

const ARCHETYPES: [(Rgb, Rgb); 8] = [
    ((246, 184, 34), (255, 236, 112)),
    ((42, 188, 96), (132, 255, 164)),
    ((44, 126, 238), (122, 214, 255)),
    ((224, 48, 60), (255, 146, 74)),
    ((154, 68, 234), (222, 154, 255)),
    ((232, 226, 218), (255, 230, 148)),
    ((216, 62, 178), (255, 152, 232)),
    ((28, 198, 218), (138, 255, 255)),
];

pub fn plugin(app: &mut App) {
    register_sky(app);
    register_water(app);
    app.insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.56, 0.74, 1.0),
            brightness: AMBIENT,
            ..default()
        })
        .init_resource::<Art>()
        .init_resource::<SpawnedLayout>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                (
                    sync_layout,
                    sync_mortal_pool,
                    sync_vfx_pools,
                    sync_canal_water,
                    sync_water_materials,
                    sync_waterfall_foam,
                )
                    .chain(),
                (
                    sync_deity_thrones,
                    sync_deity_heads,
                    sync_deity_hands,
                    sync_deity_bless_auras,
                    sync_deity_smite_auras,
                    sync_deity_mandalas,
                    sync_deity_mana_gems,
                    sync_sector_cohort_pips,
                    sync_totem_poses,
                    sync_totem_cores,
                    sync_totem_pulses,
                    sync_cursor_reticles,
                    sync_cursor_compasses,
                )
                    .chain(),
                (
                    sync_mortal_roots,
                    sync_mortal_bodies,
                    sync_mortal_contact_shadows,
                    sync_mortal_canal_rings,
                    sync_mortal_bless_rings,
                    sync_mortal_dash_and_panic,
                    sync_mortal_cargo_roots,
                    sync_mortal_cargo_fruits,
                    sync_mortal_cargo_rings,
                    sync_mortal_cargo_pips,
                    sync_mortal_stun_rigs,
                    sync_mortal_dizzy_stars,
                )
                    .chain(),
                (
                    sync_fruit_roots,
                    sync_fruit_bodies,
                    sync_fruit_leaves,
                    sync_fruit_rings,
                    sync_fruit_pips,
                    sync_blessing_roots,
                    sync_blessing_cones,
                    sync_blessing_rings,
                    sync_blessing_motes,
                )
                    .chain(),
                (
                    sync_smite_roots,
                    sync_smite_telegraphs,
                    sync_smite_countdowns,
                    sync_smite_beacons,
                    sync_smite_flashes,
                    sync_smite_impacts,
                    sync_smite_bolts,
                    sync_mortal_leader_rings,
                    sync_deity_leader_halos,
                    sync_totem_leader_rings,
                )
                    .chain(),
            )
                .chain()
                .after(Simulation),
        );
}

pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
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
            low_frequency_boost: 0.55,
            low_frequency_boost_curvature: 0.85,
            high_pass_frequency: 1.0,
            prefilter: BloomPrefilter {
                threshold: 1.10,
                threshold_softness: 0.35,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        DistanceFog {
            color: Color::srgba(0.32, 0.62, 0.96, 0.86),
            directional_light_color: Color::srgba(1.0, 0.88, 0.62, 0.42),
            directional_light_exponent: 36.0,
            falloff: FogFalloff::Linear {
                start: 1650.0,
                end: 4800.0,
            },
        },
    ));
}

#[derive(Resource, Default)]
struct SpawnedLayout {
    initialized: bool,
    mortals: usize,
    deities: usize,
}

#[derive(Clone, Default)]
pub(crate) struct DeityPalette {
    pub(crate) primary: Handle<StandardMaterial>,
    pub(crate) primary_unlit: Handle<StandardMaterial>,
    pub(crate) glow_unlit: Handle<StandardMaterial>,
    pub(crate) eye_emissive: Handle<StandardMaterial>,
    pub(crate) trim: Handle<StandardMaterial>,
    pub(crate) reticle: Handle<StandardMaterial>,
    pub(crate) delivery_outer: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
pub(crate) struct Art {
    pub(crate) block: Handle<Mesh>,
    pub(crate) cylinder: Handle<Mesh>,
    pub(crate) cone: Handle<Mesh>,
    pub(crate) ico1: Handle<Mesh>,
    pub(crate) octahedron: Handle<Mesh>,
    pub(crate) crescent: Handle<Mesh>,
    unit_annulus: Handle<Mesh>,
    unit_shock_annulus: Handle<Mesh>,
    blessing_cone: Handle<Mesh>,
    blessing_inner_cone: Handle<Mesh>,
    bless_pool_disc: Handle<Mesh>,
    bless_outer_ring: Handle<Mesh>,
    bless_inner_ring: Handle<Mesh>,
    smite_outer_ring: Handle<Mesh>,
    smite_bullseye_ring: Handle<Mesh>,
    smite_wash_disc: Handle<Mesh>,
    smite_owner_ring: Handle<Mesh>,
    smite_beacon_bar: Handle<Mesh>,
    reticle_ring: Handle<Mesh>,
    pub(crate) totem_inner_ring: Handle<Mesh>,
    pub(crate) totem_pulse_torus: Handle<Mesh>,
    pub(crate) throne_spire: Handle<Mesh>,
    pub(crate) throne_deck: Handle<Mesh>,
    pub(crate) throne_trim: Handle<Mesh>,
    pub(crate) sea_ring: Handle<Mesh>,
    pub(crate) justice_halo: Handle<Mesh>,
    pub(crate) mortal_canal_ring: Handle<Mesh>,
    pub(crate) mortal_bless_ring: Handle<Mesh>,
    pub(crate) mortal_cargo_ring: Handle<Mesh>,
    fruit_ground_ring: Handle<Mesh>,
    bolt_core_cyl: Handle<Mesh>,
    bolt_plasma_cyl: Handle<Mesh>,
    bolt_sheath_cyl: Handle<Mesh>,

    pub(crate) temple_stone: Handle<StandardMaterial>,
    pub(crate) sandstone: Handle<StandardMaterial>,
    pub(crate) dark_obsidian: Handle<StandardMaterial>,
    pub(crate) cedar_wood: Handle<StandardMaterial>,
    pub(crate) woven_basket: Handle<StandardMaterial>,
    pub(crate) gold_metal: Handle<StandardMaterial>,
    pub(crate) gold_unlit: Handle<StandardMaterial>,
    pub(crate) bless_spark_mat: Handle<StandardMaterial>,
    pub(crate) silver_metal: Handle<StandardMaterial>,
    pub(crate) marble_stone: Handle<StandardMaterial>,
    pub(crate) jade_leaf: Handle<StandardMaterial>,
    pub(crate) villager_skin: Handle<StandardMaterial>,
    pub(crate) villager_boot: Handle<StandardMaterial>,
    pub(crate) eye_dark: Handle<StandardMaterial>,
    pub(crate) wild_fruit: Handle<StandardMaterial>,
    pub(crate) wild_leaf: Handle<StandardMaterial>,
    pub(crate) canal_ripple_mat: Handle<StandardMaterial>,
    bless_pool_mat: Handle<StandardMaterial>,
    bless_ring_mat: Handle<StandardMaterial>,
    pub(crate) mortal_bless_mat: Handle<StandardMaterial>,
    pub(crate) smite_danger_mat: Handle<StandardMaterial>,
    smite_wash_mat: Handle<StandardMaterial>,
    smite_countdown_mat: Handle<StandardMaterial>,
    smite_shockwave_mat: Handle<StandardMaterial>,
    smite_core_mat: Handle<StandardMaterial>,
    smite_plasma_mat: Handle<StandardMaterial>,
    smite_sheath_mat: Handle<StandardMaterial>,
    smite_impact_mat: Handle<StandardMaterial>,
    pub(crate) stun_star_mat: Handle<StandardMaterial>,
    pub(crate) pip_odd_mat: Handle<StandardMaterial>,
    pub(crate) pip_even_mat: Handle<StandardMaterial>,
    bless_outer_cone_mat: Handle<WaterSurfaceMaterial>,
    bless_inner_cone_mat: Handle<WaterSurfaceMaterial>,
    pub(crate) env: Option<EnvironmentArt>,
    pub(crate) pantheon_meshes: Option<PantheonMeshes>,
    pub(crate) pantheon_mats: Option<PantheonMaterials>,
    pub(crate) shrine_meshes: Option<ShrineMeshes>,
    pub(crate) mortal_meshes: Option<MortalMeshes>,
    pub(crate) mortal_mats: Option<MortalMaterials>,

    pub(crate) palettes: Vec<DeityPalette>,
}

impl Art {
    fn ensure_palettes(&mut self, count: usize, materials: &mut Assets<StandardMaterial>) {
        while self.palettes.len() < count {
            let d = self.palettes.len();
            let ((pr, pg, pb), (gr, gg, gb)) = ARCHETYPES[d % 8];
            let primary_color = Color::srgb_u8(pr, pg, pb);
            let glow_color = Color::srgb_u8(gr, gg, gb);
            let glow_lin = LinearRgba::from(glow_color);
            let trim_color = deity_trim_color(d);
            self.palettes.push(DeityPalette {
                primary: materials.add(StandardMaterial {
                    base_color: primary_color,
                    perceptual_roughness: 0.38,
                    reflectance: 0.46,
                    ..default()
                }),
                primary_unlit: materials.add(StandardMaterial {
                    base_color: primary_color,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                glow_unlit: materials.add(StandardMaterial {
                    base_color: glow_color,
                    emissive: LinearRgba::rgb(
                        glow_lin.red * 2.45,
                        glow_lin.green * 2.45,
                        glow_lin.blue * 2.45,
                    ),
                    perceptual_roughness: 0.24,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                eye_emissive: materials.add(StandardMaterial {
                    base_color: Color::WHITE,
                    emissive: LinearRgba::rgb(
                        glow_lin.red * 4.4 + 0.55,
                        glow_lin.green * 4.4 + 0.48,
                        glow_lin.blue * 4.4 + 0.38,
                    ),
                    perceptual_roughness: 0.16,
                    ..default()
                }),
                trim: materials.add(StandardMaterial {
                    base_color: trim_color,
                    perceptual_roughness: 0.42,
                    metallic: 0.16,
                    ..default()
                }),
                reticle: materials.add(StandardMaterial {
                    base_color: Color::srgba_u8(pr, pg, pb, 148),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
                delivery_outer: materials.add(StandardMaterial {
                    base_color: Color::srgba_u8(gr, gg, gb, 97),
                    alpha_mode: AlphaMode::Blend,
                    unlit: true,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                }),
            });
        }
    }

    pub(crate) fn cohort_pip_material(&self, deity: usize) -> Handle<StandardMaterial> {
        if (deity / 8) % 2 == 1 {
            self.pip_odd_mat.clone()
        } else {
            self.pip_even_mat.clone()
        }
    }

    fn shared_env_kit(&self) -> SharedEnvKit<'_> {
        let env = self.env.as_ref().expect("environment art initialized");
        SharedEnvKit {
            env,
            block: &self.block,
            cyl: &self.cylinder,
            cone: &self.cone,
            ico: &self.ico1,
            octa: &self.octahedron,
            sandstone: &self.sandstone,
            temple_stone: &self.temple_stone,
            marble: &self.marble_stone,
            wood: &self.cedar_wood,
            gold: &self.gold_metal,
            gold_glow: &self.gold_unlit,
        }
    }
}

#[derive(Component)]
struct CanalWater;

#[derive(Component)]
pub(crate) struct SectorEntity;

#[derive(Component)]
struct BridgeSprite {
    deity: usize,
    half_width: f32,
}

#[derive(Component)]
struct CursorReticle(usize);

#[derive(Component)]
struct CursorCompass(usize);

#[derive(Component)]
pub(crate) struct SectorCohortPip {
    pub(crate) deity: usize,
}

#[derive(Component)]
struct FruitSprite(usize);

#[derive(Component)]
struct FruitBody(usize);

#[derive(Component)]
struct FruitLeaf(usize);

#[derive(Component)]
struct FruitRing(usize);

#[derive(Component)]
struct FruitCohortPip {
    fruit: usize,
    slot: usize,
}

#[derive(Component)]
struct BlessingVfx(usize);

#[derive(Component)]
struct BlessingCone(usize);

#[derive(Component)]
struct BlessingGroundRings(usize);

#[derive(Component)]
struct BlessingInnerRing(usize);

#[derive(Component)]
struct BlessingMote {
    slot: usize,
    mote: usize,
}

#[derive(Component)]
struct SmiteVfx(usize);

#[derive(Component)]
struct SmiteTelegraph(usize);

#[derive(Component)]
struct SmiteOwnerRing(usize);

#[derive(Component)]
struct SmiteCountdownRing(usize);

#[derive(Component)]
struct SmiteBeacon(usize);

#[derive(Component)]
struct SmiteFlash(usize);

#[derive(Component)]
struct SmiteShockwave(usize);

#[derive(Component)]
struct SmiteImpactGlow(usize);

#[derive(Component)]
struct SmiteBoltSeg {
    slot: usize,
    seg: usize,
}

#[derive(Component)]
struct MortalTopRing(usize);

#[derive(Component)]
struct MortalTopAngelHalo;

#[derive(Component)]
struct DeityTopHalo(usize);

#[derive(Component)]
struct GoldHaloPip;

#[derive(Component)]
struct TotemTopRing(usize);

fn along(way: Vec2) -> Vec3 {
    Vec3::new(way.x, 0.0, -way.y)
}

pub(crate) fn ground(pos: Vec2) -> Vec3 {
    along(pos - WORLD_SIZE / 2.0)
}

pub(crate) fn facing(heading: f32) -> Quat {
    Quat::from_rotation_y(-heading)
}

pub(crate) fn faceted(mesh: Mesh) -> Mesh {
    let mut flat = mesh.with_duplicated_vertices();
    flat.compute_flat_normals();
    flat
}

fn octahedron_mesh() -> Mesh {
    let positions = vec![
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
    ];
    let indices = vec![
        0, 3, 2, 0, 2, 5, 0, 5, 4, 0, 4, 3, 1, 2, 3, 1, 5, 2, 1, 4, 5, 1, 3, 4,
    ];
    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

fn annular_prism_mesh(r_inner: f32, r_outer: f32, y_top: f32, y_bot: f32, segments: u32) -> Mesh {
    let ring = segments as usize + 1;
    let mut positions = Vec::with_capacity(ring * 4);
    let mut indices = Vec::with_capacity(segments as usize * 24);
    for i in 0..=segments {
        let (sin, cos) = ops::sin_cos(TAU * i as f32 / segments as f32);
        positions.push([r_inner * cos, y_top, r_inner * sin]);
        positions.push([r_outer * cos, y_top, r_outer * sin]);
        positions.push([r_inner * cos, y_bot, r_inner * sin]);
        positions.push([r_outer * cos, y_bot, r_outer * sin]);
    }
    for i in 0..segments {
        let a = i * 4;
        let b = a + 4;
        let (ti0, to0, bi0, bo0) = (a, a + 1, a + 2, a + 3);
        let (ti1, to1, bi1, bo1) = (b, b + 1, b + 2, b + 3);
        indices.extend_from_slice(&[
            ti0, ti1, to0, to0, ti1, to1, bi0, bo0, bi1, bo0, bo1, bi1, bo0, to0, bo1, bo1, to0,
            to1, bi0, bi1, ti0, bi1, ti1, ti0,
        ]);
    }
    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

fn smoothstep01(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn blessing_cone_alpha(v: f32) -> f32 {
    let ground_kiss = 0.55 + 0.45 * smoothstep01(v / 0.065);
    let sky_feather = (1.0 - v * v).max(0.0).powi(2);
    BLESS_CONE_PEAK_ALPHA * ground_kiss * sky_feather * smoothstep01(v / 0.022)
}

fn open_frustum_mesh(r_top: f32, r_bot: f32, height: f32, segments: u32, rings: u32) -> Mesh {
    let stride = segments + 1;
    let v_count = (stride * (rings + 1)) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);
    let mut colors = Vec::with_capacity(v_count);
    let mut indices = Vec::with_capacity((segments * rings * 6) as usize);
    let slope_y = (r_bot - r_top) / height;
    for ring in 0..=rings {
        let v = ring as f32 / rings as f32;
        let y = height * v;
        let r = r_bot + (r_top - r_bot) * ops::powf(v, 0.90);
        let alpha = blessing_cone_alpha(v);
        let color = [1.0, 0.92 + 0.08 * v, 0.72 + 0.28 * v, alpha];
        for i in 0..=segments {
            let u = i as f32 / segments as f32;
            let (sin, cos) = ops::sin_cos(TAU * u);
            let n = Vec3::new(cos, slope_y, sin).normalize_or_zero().to_array();
            positions.push([r * cos, y, r * sin]);
            normals.push(n);
            uvs.push([u, v]);
            colors.push(color);
        }
    }
    for ring in 0..rings {
        let row0 = ring * stride;
        let row1 = row0 + stride;
        for i in 0..segments {
            let b0 = row0 + i;
            let b1 = row1 + i;
            indices.extend_from_slice(&[b0, b1, b0 + 1, b0 + 1, b1, b1 + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn crescent_moon_mesh(
    major_r: f32,
    tube_r: f32,
    half_angle: f32,
    major_segs: u32,
    minor_segs: u32,
) -> Mesh {
    let ring = minor_segs as usize + 1;
    let mut positions = Vec::with_capacity((major_segs as usize + 1) * ring);
    let mut indices = Vec::with_capacity((major_segs * minor_segs * 6) as usize);
    for i in 0..=major_segs {
        let u = -1.0 + 2.0 * i as f32 / major_segs as f32;
        let theta = u * half_angle;
        let (sin_t, cos_t) = ops::sin_cos(theta);
        let center = Vec3::new(major_r * sin_t, -major_r * cos_t, 0.0);
        let radial = Vec3::new(sin_t, -cos_t, 0.0);
        let r_here = tube_r * (1.0 - u * u).max(0.0).sqrt().max(0.05);
        for j in 0..=minor_segs {
            let (sin_p, cos_p) = ops::sin_cos(TAU * j as f32 / minor_segs as f32);
            let pt = center + radial * (r_here * cos_p) + Vec3::Z * (r_here * sin_p);
            positions.push(pt.to_array());
        }
    }
    let stride = minor_segs + 1;
    for i in 0..major_segs {
        for j in 0..minor_segs {
            let a = i * stride + j;
            let b = a + stride;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

fn deity_trim_color(deity: usize) -> Color {
    let ((r, g, b), _) = ARCHETYPES[deity % 8];
    let base = Color::srgb_u8(r, g, b);
    let cohort = deity / 8;
    if cohort == 0 {
        return base;
    }
    let mut hsla = Hsla::from(base);
    hsla.hue = (hsla.hue + cohort as f32 * 12.0).rem_euclid(360.0);
    let shift = if cohort % 2 == 1 { 0.08 } else { -0.08 };
    hsla.lightness = (hsla.lightness + shift).clamp(0.16, 0.88);
    Color::from(hsla)
}

fn pantheon_slot_order(deity_count: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..deity_count).collect();
    order.sort_by_key(|&d| {
        let (_, radial, _) = totem_axes(d, deity_count);
        (
            (radial.x * 1000.0).round() as i32,
            (-radial.y * 1000.0).round() as i32,
            d,
        )
    });
    order
}

pub(crate) fn pantheon_ranks(deity_count: usize) -> Vec<usize> {
    let order = pantheon_slot_order(deity_count);
    let mut ranks = vec![0; deity_count];
    for (rank, deity) in order.into_iter().enumerate() {
        ranks[deity] = rank;
    }
    ranks
}

pub(crate) fn pantheon_throne_pose(rank: usize, deity_count: usize) -> (Vec3, Quat, f32) {
    let n = deity_count.max(1) as f32;
    let u = -1.0 + 2.0 * (rank as f32 + 0.5) / n;
    let half_span = (60.0 + (deity_count.saturating_sub(8) as f32) * 0.35)
        .min(68.0)
        .to_radians();
    let ang = u * half_span;
    let (sin_a, cos_a) = ops::sin_cos(ang);
    let x = 328.0 * sin_a;
    let z = -62.0 - 260.0 * cos_a;
    let y_base = PANTHEON_ARC_BASE_Y + PANTHEON_ARC_RISE_Y * ops::powf(cos_a.max(0.0), 1.35);
    let pod_scale = 8.0 / deity_count.max(8) as f32;
    let rot = Quat::from_rotation_y(-0.18 * ang);
    (Vec3::new(x, y_base, z), rot, pod_scale)
}

fn overlay_y(pos: Vec2, max_visible_radius: f32, deity_count: usize) -> f32 {
    let rel = pos - WORLD_SIZE / 2.0;
    let r = rel.length();
    let mut max_y = surface_y(pos, deity_count);
    if r - max_visible_radius <= PLAZA_RADIUS || r + max_visible_radius >= OUTER_RING_INNER {
        max_y = max_y.max(0.0);
    }
    let hw = bridge_half_width(deity_count);
    for d in 0..deity_count {
        let (_, radial, tangent) = totem_axes(d, deity_count);
        let along_r = rel.dot(radial);
        let across = rel.dot(tangent).abs();
        if across <= hw + max_visible_radius {
            let dr = (max_visible_radius * max_visible_radius - (across - hw).max(0.0).powi(2))
                .max(0.0)
                .sqrt();
            if along_r + dr > 0.0 {
                let seg_lo = (along_r - dr).max(0.0);
                let seg_hi = (along_r + dr).min(OUTER_RING_INNER);
                if seg_lo <= seg_hi {
                    let across_min = (across - max_visible_radius).max(0.0).min(hw);
                    let across_max = (across + max_visible_radius).min(hw);
                    let r_lo = seg_lo
                        .hypot(across_min)
                        .max(r - max_visible_radius)
                        .max(PLAZA_RADIUS);
                    let r_hi = seg_hi
                        .hypot(across_max)
                        .min(r + max_visible_radius)
                        .min(OUTER_RING_INNER);
                    if r_lo <= r_hi {
                        let peak_r = (0.5 * (PLAZA_RADIUS + OUTER_RING_INNER)).clamp(r_lo, r_hi);
                        max_y = max_y.max(bridge_arch_y(peak_r) + BRIDGE_KERB_HEIGHT);
                    }
                }
            }
        }
    }
    max_y + 0.55
}

fn meadow_color_at(x: f32, z: f32, r_inner: f32, r_outer: f32) -> [f32; 4] {
    let r = x.hypot(z);
    let span = (r_outer - r_inner).max(1.0);
    let radial_t = ((r - r_inner) / span).clamp(0.0, 1.0);
    let raw_theta = ops::atan2(z, x);
    let theta = if raw_theta < 0.0 {
        raw_theta + TAU
    } else {
        raw_theta
    };

    let patch_a = ops::sin_cos(x * 0.052 + z * 0.044).0 * ops::sin_cos(x * 0.036 - z * 0.062).1;
    let patch_b = ops::sin_cos(theta * 5.0 + 0.6).1 * 0.5 + 0.5;
    let patch_c = ops::sin_cos(x * 0.118 - z * 0.094 + 1.1).0;
    let dapple = ops::sin_cos(x * 0.22 + z * 0.19).0 * 0.5 + 0.5;
    let sunlit_mix = (0.46 + 0.54 * patch_a + 0.28 * patch_b + 0.22 * patch_c).clamp(0.0, 1.0);

    let edge_shade = 0.72 * smoothstep01((radial_t - 0.74) / 0.26)
        + (if r_inner > 1.0 {
            0.52 * smoothstep01((0.16 - radial_t) / 0.16)
        } else {
            0.0
        });

    let sector_8 = (theta / (TAU / 8.0) + 0.5).fract() - 0.5;
    let across_8 = r * (sector_8 * (TAU / 8.0)).abs();
    let shrine_dx = r - TOTEM_RING_RADIUS;
    let shrine_dist = shrine_dx.hypot(across_8);
    let path_wear = if r <= TOTEM_RING_RADIUS + 4.0 {
        (1.0 - smoothstep01(across_8 / 9.5)) * 0.52
    } else {
        0.0
    };
    let shrine_apron = (1.0 - smoothstep01((shrine_dist - 15.0) / 11.0)) * 0.68;
    let wear = path_wear.max(shrine_apron);

    let golden_meadow = Vec3::new(0.355, 0.685, 0.082);
    let rich_emerald = Vec3::new(0.048, 0.345, 0.064);
    let cool_clover = Vec3::new(0.026, 0.245, 0.082);
    let deep_moss = Vec3::new(0.020, 0.165, 0.046);
    let worn_earth = Vec3::new(0.385, 0.365, 0.165);

    let base = rich_emerald
        .lerp(cool_clover, 0.48 * (1.0 - dapple))
        .lerp(golden_meadow, sunlit_mix);
    let worn = base.lerp(worn_earth, wear);
    let shaded = worn.lerp(deep_moss, (edge_shade * 0.76).clamp(0.0, 0.82));
    [shaded.x, shaded.y, shaded.z, 1.0]
}

fn meadow_surface_mesh(
    r_inner: f32,
    r_outer: f32,
    y_top: f32,
    y_bot: f32,
    radial_rings: u32,
    segments: u32,
) -> Mesh {
    let stride = segments + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for ring in 0..=radial_rings {
        let rt = ring as f32 / radial_rings as f32;
        let r = r_inner + (r_outer - r_inner) * rt;
        for seg in 0..=segments {
            let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
            let x = r * cos_a;
            let z = r * sin_a;
            positions.push([x, y_top, z]);
            normals.push([0.0, 1.0, 0.0]);
            colors.push(meadow_color_at(x, z, r_inner, r_outer));
        }
    }
    for ring in 0..radial_rings {
        let row0 = ring * stride;
        let row1 = row0 + stride;
        for seg in 0..segments {
            let a = row0 + seg;
            let b = row1 + seg;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }

    let outer_base = positions.len() as u32;
    let rim_dark = [0.024, 0.165, 0.042, 1.0];
    for seg in 0..=segments {
        let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
        let x = r_outer * cos_a;
        let z = r_outer * sin_a;
        let top_col = meadow_color_at(x, z, r_inner, r_outer);
        positions.push([x, y_top, z]);
        normals.push([cos_a, 0.0, sin_a]);
        colors.push(top_col);
        positions.push([x, y_bot, z]);
        normals.push([cos_a, 0.0, sin_a]);
        colors.push(rim_dark);
    }
    for seg in 0..segments {
        let a = outer_base + seg * 2;
        let b = a + 2;
        indices.extend_from_slice(&[a + 1, a, b + 1, b + 1, a, b]);
    }

    if r_inner > 0.5 {
        let inner_base = positions.len() as u32;
        for seg in 0..=segments {
            let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
            let x = r_inner * cos_a;
            let z = r_inner * sin_a;
            let top_col = meadow_color_at(x, z, r_inner, r_outer);
            positions.push([x, y_top, z]);
            normals.push([-cos_a, 0.0, -sin_a]);
            colors.push(top_col);
            positions.push([x, y_bot, z]);
            normals.push([-cos_a, 0.0, -sin_a]);
            colors.push(rim_dark);
        }
        for seg in 0..segments {
            let a = inner_base + seg * 2;
            let b = a + 2;
            indices.extend_from_slice(&[a + 1, b + 1, a, b + 1, b, a]);
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn bolt_hash(a: u32, b: u32, c: u32, d: u32) -> f32 {
    let mut x = a
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(b.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(c.wrapping_mul(0xC2B2_AE35))
        .wrapping_add(d.wrapping_mul(0x27D4_EB2F));
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 32767.5 - 1.0
}

fn matte_material(
    materials: &mut Assets<StandardMaterial>,
    r: u8,
    g: u8,
    b: u8,
    roughness: f32,
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::srgb_u8(r, g, b),
        perceptual_roughness: roughness,
        reflectance: 0.22,
        ..default()
    })
}

fn setup(
    mut commands: Commands,
    mut art: ResMut<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sky_materials: ResMut<Assets<SkyDomeMaterial>>,
    mut water_materials: ResMut<Assets<WaterSurfaceMaterial>>,
) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.91, 0.73),
            illuminance: SUNLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(LIGHT_WAY, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: SHADOW_MIN_DISTANCE,
            first_cascade_far_bound: SHADOW_FIRST_BOUND,
            maximum_distance: SHADOW_MAX_DISTANCE,
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.42, 0.70, 1.0),
            illuminance: SKY_BOUNCE_LIGHT,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(FILL_LIGHT_WAY, Vec3::Y),
    ));

    art.block = meshes.add(faceted(Mesh::from(Cuboid::from_length(1.0))));
    art.cylinder = meshes.add(faceted(
        Cylinder::new(1.0, 1.0).mesh().resolution(12).build(),
    ));
    art.cone = meshes.add(faceted(Cone::new(1.0, 1.0).mesh().resolution(8).build()));
    art.ico1 = meshes.add(faceted(Sphere::new(1.0).mesh().ico(1).unwrap()));
    art.octahedron = meshes.add(octahedron_mesh());
    art.crescent = meshes.add(crescent_moon_mesh(7.8, 1.35, 2.05, 16, 6));
    art.unit_annulus = meshes.add(Annulus::new(0.915, 1.0));
    art.unit_shock_annulus = meshes.add(Annulus::new(0.895, 1.0));
    art.blessing_cone = meshes.add(open_frustum_mesh(
        BLESS_CONE_TOP_RADIUS,
        BLESS_RADIUS,
        BLESS_CONE_HEIGHT,
        28,
        18,
    ));
    art.blessing_inner_cone = meshes.add(open_frustum_mesh(
        BLESS_CONE_TOP_RADIUS * 0.52,
        BLESS_RADIUS * 0.56,
        BLESS_CONE_HEIGHT * 1.04,
        22,
        14,
    ));
    art.bless_pool_disc = meshes.add(Circle::new(BLESS_RADIUS * 0.96));
    art.bless_outer_ring = meshes.add(Annulus::new(BLESS_RADIUS - 2.3, BLESS_RADIUS));
    art.bless_inner_ring = meshes.add(Annulus::new(22.1, 24.0));
    art.smite_outer_ring = meshes.add(Annulus::new(47.2, SMITE_RADIUS));
    art.smite_bullseye_ring = meshes.add(Annulus::new(3.4, 5.0));
    art.smite_wash_disc = meshes.add(Circle::new(SMITE_RADIUS));
    art.smite_owner_ring = meshes.add(Annulus::new(
        SMITE_OWNER_RING_RADIUS - 1.8,
        SMITE_OWNER_RING_RADIUS,
    ));
    art.smite_beacon_bar = meshes.add(faceted(
        ConicalFrustum {
            radius_top: 2.5,
            radius_bottom: 1.05,
            height: 10.4,
        }
        .mesh()
        .resolution(8)
        .build(),
    ));
    art.reticle_ring = meshes.add(Annulus::new(9.6, RETICLE_MAX_VISIBLE_RADIUS));
    art.totem_inner_ring = meshes.add(Annulus::new(TOTEM_RADIUS - 1.45, TOTEM_RADIUS));
    art.totem_pulse_torus = meshes.add(faceted(
        Torus::new(0.90, 1.0)
            .mesh()
            .minor_resolution(6)
            .major_resolution(24)
            .build(),
    ));
    art.throne_spire = meshes.add(faceted(
        ConicalFrustum {
            radius_top: 15.0,
            radius_bottom: 4.8,
            height: 11.5,
        }
        .mesh()
        .resolution(8)
        .build(),
    ));
    art.throne_deck = meshes.add(faceted(
        Cylinder::new(18.2, 5.5).mesh().resolution(8).build(),
    ));
    art.throne_trim = meshes.add(faceted(
        Cylinder::new(19.0, 1.4).mesh().resolution(8).build(),
    ));
    art.sea_ring = meshes.add(faceted(
        Torus::new(9.6, 11.2)
            .mesh()
            .minor_resolution(6)
            .major_resolution(20)
            .build(),
    ));
    art.justice_halo = meshes.add(faceted(
        Torus::new(9.0, 10.8)
            .mesh()
            .minor_resolution(6)
            .major_resolution(20)
            .build(),
    ));
    art.mortal_canal_ring = meshes.add(Annulus::new(5.2, 6.8));
    art.mortal_bless_ring = meshes.add(Annulus::new(5.8, 7.6));
    art.mortal_cargo_ring = meshes.add(Annulus::new(4.15, 5.45));
    art.fruit_ground_ring = meshes.add(Annulus::new(5.7, 7.3));
    art.bolt_core_cyl = meshes.add(faceted(
        Cylinder::new(1.88, 1.07).mesh().resolution(8).build(),
    ));
    art.bolt_plasma_cyl = meshes.add(faceted(
        Cylinder::new(3.45, 1.05).mesh().resolution(8).build(),
    ));
    art.bolt_sheath_cyl = meshes.add(faceted(
        Cylinder::new(5.85, 1.03).mesh().resolution(8).build(),
    ));

    art.temple_stone = matte_material(&mut materials, 222, 210, 192, 0.84);
    art.sandstone = matte_material(&mut materials, 206, 184, 150, 0.84);
    art.dark_obsidian = matte_material(&mut materials, 68, 28, 42, 0.54);
    art.cedar_wood = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(168, 102, 52),
        perceptual_roughness: 0.72,
        reflectance: 0.28,
        ..default()
    });
    art.woven_basket = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(162, 100, 44),
        perceptual_roughness: 0.74,
        reflectance: 0.24,
        ..default()
    });
    art.gold_metal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(252, 202, 66),
        perceptual_roughness: 0.28,
        metallic: 0.78,
        ..default()
    });
    art.gold_unlit = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 226, 96),
        emissive: LinearRgba::rgb(2.45, 1.85, 0.45),
        perceptual_roughness: 0.26,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_spark_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(5.4, 4.3, 1.35),
        perceptual_roughness: 0.20,
        ..default()
    });
    art.silver_metal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(228, 236, 248),
        perceptual_roughness: 0.30,
        metallic: 0.76,
        ..default()
    });
    art.marble_stone = matte_material(&mut materials, 242, 236, 228, 0.50);
    art.jade_leaf = matte_material(&mut materials, 54, 198, 88, 0.58);
    art.villager_skin = matte_material(&mut materials, 228, 174, 134, 0.68);
    art.villager_boot = matte_material(&mut materials, 74, 42, 26, 0.82);
    art.eye_dark = matte_material(&mut materials, 28, 22, 24, 0.35);
    art.wild_fruit = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(168, 242, 58),
        perceptual_roughness: 0.28,
        reflectance: 0.58,
        ..default()
    });
    art.wild_leaf = matte_material(&mut materials, 250, 206, 54, 0.44);
    art.canal_ripple_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(224, 254, 255, 168),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_outer_cone_mat = water_materials.add(WaterSurfaceMaterial::blessing_cone(1.12));
    art.bless_inner_cone_mat = water_materials.add(WaterSurfaceMaterial::blessing_cone(0.84));
    art.bless_pool_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 224, 82, 32),
        emissive: LinearRgba::rgb(1.55, 1.08, 0.22),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 232, 98, 236),
        emissive: LinearRgba::rgb(3.4, 2.38, 0.54),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.mortal_bless_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 222, 76, 218),
        emissive: LinearRgba::rgb(2.5, 1.80, 0.40),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.smite_danger_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 22, 32),
        emissive: LinearRgba::rgb(4.2, 0.14, 0.18),
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.smite_wash_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(220, 14, 24, 62),
        emissive: LinearRgba::rgb(2.4, 0.10, 0.14),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.smite_countdown_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 242, 156),
        emissive: LinearRgba::rgb(3.8, 2.7, 0.85),
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.smite_shockwave_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 128, 96, 236),
        emissive: LinearRgba::rgb(6.2, 0.85, 0.65),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.smite_core_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(8.0, 5.4, 4.6),
        ..default()
    });
    art.smite_plasma_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 24, 32, 224),
        emissive: LinearRgba::rgb(6.8, 0.22, 0.26),
        alpha_mode: AlphaMode::Blend,
        cull_mode: Some(Face::Front),
        ..default()
    });
    art.smite_sheath_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(236, 12, 24, 96),
        emissive: LinearRgba::rgb(4.4, 0.10, 0.14),
        alpha_mode: AlphaMode::Blend,
        cull_mode: Some(Face::Front),
        ..default()
    });
    art.smite_impact_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(238, 18, 28, 72),
        emissive: LinearRgba::rgb(4.8, 0.18, 0.22),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.stun_star_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 224, 64),
        emissive: LinearRgba::rgb(3.0, 2.3, 0.45),
        ..default()
    });
    art.pip_odd_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(250, 250, 255),
        unlit: true,
        ..default()
    });
    art.pip_even_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 215, 70),
        unlit: true,
        ..default()
    });
    art.env = Some(init_environment_art(&mut meshes, &mut materials));
    art.pantheon_meshes = Some(init_pantheon_meshes(&mut meshes));
    art.pantheon_mats = Some(init_pantheon_materials(&mut materials));
    art.shrine_meshes = Some(init_shrine_meshes(&mut meshes, TOTEM_RADIUS));
    art.mortal_meshes = Some(init_mortal_meshes(&mut meshes));
    art.mortal_mats = Some(init_mortal_materials(&mut materials));

    spawn_static_archipelago(
        &mut commands,
        &art,
        &mut meshes,
        &mut materials,
        &mut water_materials,
    );
    spawn_waterfalls_and_clouds(
        &mut commands,
        &art,
        &mut meshes,
        &mut materials,
        &mut sky_materials,
        &mut water_materials,
    );
    spawn_leader_halos(&mut commands, &mut meshes, &mut materials);
}

fn spawn_static_archipelago(
    commands: &mut Commands,
    art: &Art,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    water_materials: &mut Assets<WaterSurfaceMaterial>,
) {
    let env_art = art.env.as_ref().expect("environment art initialized");

    spawn_plaza_embankments_and_cliffs(
        commands,
        art.shared_env_kit(),
        &WATERFALL_DEGS,
        annular_prism_mesh,
        meshes,
        materials,
    );

    let canal_mat = water_materials.add(WaterSurfaceMaterial::canal(8));
    commands.spawn((
        CanalWater,
        Mesh3d(meshes.add(canal_water_disc_mesh(
            PLAZA_RADIUS - 0.35,
            OUTER_RING_INNER + 0.35,
            16,
            96,
        ))),
        MeshMaterial3d(canal_mat),
        Transform::from_xyz(0.0, -1.5, 0.0),
        NotShadowCaster,
    ));

    let meadow_turf = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.86,
        reflectance: 0.22,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(meadow_surface_mesh(
            OUTER_RING_INNER,
            ARENA_RADIUS,
            0.0,
            -3.0,
            36,
            160,
        ))),
        MeshMaterial3d(meadow_turf),
    ));

    for wf in 0..48 {
        let deg = wf as f32 * 7.5 + 3.8;
        if (deg.rem_euclid(45.0) - 22.5).abs() > 15.5 {
            continue;
        }
        let (s, c) = ops::sin_cos(deg.to_radians());
        let r = 149.5 + (wf % 6) as f32 * 14.5;
        let flower_mat = match wf % 4 {
            0 => env_art.blossom_pink.clone(),
            1 => env_art.blossom_gold.clone(),
            2 => env_art.blossom_cyan.clone(),
            _ => env_art.blossom_ivory.clone(),
        };
        let cx = r * c;
        let cz = -r * s;
        commands.spawn((
            Mesh3d(art.ico1.clone()),
            MeshMaterial3d(env_art.sun_clover.clone()),
            Transform::from_xyz(cx, 0.10, cz).with_scale(Vec3::new(1.55, 0.25, 1.45)),
        ));
        for petal in 0..3 {
            let pa = petal as f32 * 2.09 + wf as f32 * 0.4;
            let (sp, cp) = ops::sin_cos(pa);
            commands.spawn((
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(flower_mat.clone()),
                Transform::from_xyz(cx + 0.65 * cp, 0.28, cz + 0.65 * sp)
                    .with_scale(Vec3::new(0.58, 0.36, 0.58)),
                NotShadowCaster,
            ));
        }
    }
}

fn spawn_waterfalls_and_clouds(
    commands: &mut Commands,
    art: &Art,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sky_materials: &mut Assets<SkyDomeMaterial>,
    water_materials: &mut Assets<WaterSurfaceMaterial>,
) {
    let env_art = art.env.as_ref().expect("environment art initialized");
    spawn_cascading_waterfalls(
        commands,
        &WATERFALL_DEGS,
        LIGHT_WAY,
        WaterfallKit {
            block_mesh: &art.block,
            ico_mesh: &art.ico1,
            stone_mat: &art.temple_stone,
            wet_stone_mat: &env_art.wet_masonry,
            moss_mat: &env_art.moss_turf,
        },
        meshes,
        materials,
        water_materials,
    );

    spawn_sky_clouds_and_citadel(
        commands,
        EYE,
        FAR,
        LIGHT_WAY,
        meshes,
        materials,
        sky_materials,
    );
}

fn spawn_leader_halos(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let mortal_ground_mesh = meshes.add(
        faceted(
            Torus::new(1.52 * MORTAL_RADIUS, 1.88 * MORTAL_RADIUS)
                .mesh()
                .minor_resolution(8)
                .major_resolution(24)
                .build(),
        )
        .scaled_by(Vec3::new(1.0, 0.36, 1.0)),
    );
    let mortal_angel_mesh = meshes.add(faceted(
        Torus::new(4.0, 5.15)
            .mesh()
            .minor_resolution(8)
            .major_resolution(20)
            .build(),
    ));
    let sky_halo_mesh = meshes.add(
        faceted(
            Torus::new(36.0, 38.3)
                .mesh()
                .minor_resolution(10)
                .major_resolution(44)
                .build(),
        )
        .rotated_by(Quat::from_rotation_x(FRAC_PI_2)),
    );
    let gold_pip_mesh = meshes.add(faceted(Cone::new(1.75, 5.5).mesh().resolution(6).build()));
    let silver_pip_mesh = meshes.add(faceted(Cone::new(1.45, 4.5).mesh().resolution(6).build()));
    let totem_ring_mesh = meshes.add(
        faceted(
            Torus::new(1.10 * TOTEM_RADIUS, 1.21 * TOTEM_RADIUS)
                .mesh()
                .minor_resolution(8)
                .major_resolution(32)
                .build(),
        )
        .scaled_by(Vec3::new(1.0, 0.34, 1.0)),
    );

    for (rank, (r, g, b)) in RING_COLORS.into_iter().enumerate() {
        let base_color = Color::srgb_u8(r, g, b);
        let lin = LinearRgba::from(base_color);
        let mat = materials.add(StandardMaterial {
            base_color,
            emissive: LinearRgba::rgb(lin.red * 2.05, lin.green * 2.05, lin.blue * 2.05),
            perceptual_roughness: 0.28,
            ..default()
        });
        commands
            .spawn((
                MortalTopRing(rank),
                Mesh3d(mortal_ground_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .with_children(|ring| {
                ring.spawn((
                    MortalTopAngelHalo,
                    Mesh3d(mortal_angel_mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(0.0, MORTAL_ANGEL_HALO_Y, 0.0),
                    NotShadowCaster,
                ));
            });

        commands
            .spawn((
                DeityTopHalo(rank),
                Mesh3d(sky_halo_mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .with_children(|halo| {
                let (pip_count, pip_mesh, center_r) = match rank {
                    0 => (8, Some(gold_pip_mesh.clone()), HALO_OUTER_RADIUS - 2.75),
                    1 => (4, Some(silver_pip_mesh.clone()), HALO_OUTER_RADIUS - 3.25),
                    _ => (0, None, 0.0),
                };
                if let Some(mesh) = pip_mesh {
                    for k in 0..pip_count {
                        let theta = k as f32 * TAU / pip_count as f32 + FRAC_PI_2;
                        let (sin_t, cos_t) = ops::sin_cos(theta);
                        let dir = Vec3::new(cos_t, sin_t, 0.0);
                        let tf = Transform::from_translation(dir * center_r)
                            .with_rotation(Quat::from_rotation_z(theta - FRAC_PI_2));
                        if rank == 0 {
                            halo.spawn((
                                GoldHaloPip,
                                Mesh3d(mesh.clone()),
                                MeshMaterial3d(mat.clone()),
                                tf,
                                NotShadowCaster,
                            ));
                        } else {
                            halo.spawn((
                                Mesh3d(mesh.clone()),
                                MeshMaterial3d(mat.clone()),
                                tf,
                                NotShadowCaster,
                            ));
                        }
                    }
                }
            });

        commands.spawn((
            TotemTopRing(rank),
            Mesh3d(totem_ring_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

fn sync_layout(
    (game, layout): (Res<Game<Archipelago>>, Res<SpawnedLayout>),
    mut art: ResMut<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    sectors: Query<Entity, With<SectorEntity>>,
    bridges: Query<&BridgeSprite>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    art.ensure_palettes(d_count, &mut materials);

    let expected_hw = bridge_half_width(d_count);
    let bridges_mismatch = bridges
        .iter()
        .any(|b| b.deity >= d_count || (b.half_width - expected_hw).abs() > 1e-5);
    let deities_changed = !layout.initialized || layout.deities != d_count || bridges_mismatch;

    if deities_changed {
        for entity in &sectors {
            commands.entity(entity).despawn();
        }
        let kit = art.shared_env_kit();
        let bridge_mesh = meshes.add(arched_stone_bridge_mesh(expected_hw));
        let ranks = pantheon_ranks(d_count);
        for d in 0..d_count {
            spawn_arched_stone_bridge(
                &mut commands,
                || SectorEntity,
                BridgeSprite {
                    deity: d,
                    half_width: expected_hw,
                },
                kit,
                (d, d_count),
                &bridge_mesh,
                &art.palettes[d].primary,
            );
            spawn_totem_shrine(&mut commands, &art, d, d_count, world.totems[d].pos);
            spawn_deity_throne(&mut commands, &art, d, ranks[d], d_count);
            spawn_cursor_reticle(&mut commands, &art, d);
        }
        spawn_outer_ring_walkways_and_orchards(&mut commands, || SectorEntity, kit, d_count);
        spawn_pantheon_sky_bridge(&mut commands, || SectorEntity, kit, d_count, &mut meshes);
    }
}

fn sync_mortal_pool(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut commands: Commands,
    mortals_q: Query<(Entity, &MortalSprite)>,
) {
    let m_count = game.world.mortals.len();
    let mut existing = 0;
    for (entity, sprite) in &mortals_q {
        if sprite.0 >= m_count {
            commands.entity(entity).despawn();
        } else {
            existing = existing.max(sprite.0 + 1);
        }
    }
    for slot in existing..m_count {
        spawn_mortal_slot(&mut commands, &art, slot);
    }
}

fn sync_vfx_pools(
    game: Res<Game<Archipelago>>,
    mut layout: ResMut<SpawnedLayout>,
    art: Res<Art>,
    mut commands: Commands,
    fruits_q: Query<(Entity, &FruitSprite)>,
    blessings_q: Query<(Entity, &BlessingVfx)>,
    smites_q: Query<(Entity, &SmiteVfx)>,
) {
    let world = &game.world;
    let m_count = world.mortals.len();
    let d_count = world.deities.len();
    let layout_changed =
        !layout.initialized || layout.mortals != m_count || layout.deities != d_count;

    let mut existing_fruits = 0;
    for (entity, sprite) in &fruits_q {
        if layout_changed && sprite.0 >= world.fruits.len() {
            commands.entity(entity).despawn();
        } else {
            existing_fruits = existing_fruits.max(sprite.0 + 1);
        }
    }
    for slot in existing_fruits..world.fruits.len() {
        spawn_fruit_slot(&mut commands, &art, slot);
    }

    let mut existing_blessings = 0;
    for (entity, vfx) in &blessings_q {
        if layout_changed && vfx.0 >= world.blessings.len() {
            commands.entity(entity).despawn();
        } else {
            existing_blessings = existing_blessings.max(vfx.0 + 1);
        }
    }
    for slot in existing_blessings..world.blessings.len() {
        spawn_blessing_slot(&mut commands, &art, slot);
    }

    let mut existing_smites = 0;
    for (entity, vfx) in &smites_q {
        if layout_changed && vfx.0 >= world.smites.len() {
            commands.entity(entity).despawn();
        } else {
            existing_smites = existing_smites.max(vfx.0 + 1);
        }
    }
    for slot in existing_smites..world.smites.len() {
        spawn_smite_slot(&mut commands, &art, slot);
    }

    layout.initialized = true;
    layout.mortals = m_count;
    layout.deities = d_count;
}

fn spawn_cursor_reticle(commands: &mut Commands, art: &Art, deity: usize) {
    let palette = &art.palettes[deity];
    let pips = (deity / 8).min(4);
    let pip_mat = art.cohort_pip_material(deity);

    commands
        .spawn((
            SectorEntity,
            CursorReticle(deity),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|reticle| {
            reticle.spawn((
                Mesh3d(art.reticle_ring.clone()),
                MeshMaterial3d(palette.reticle.clone()),
                Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                NotShadowCaster,
            ));
            reticle
                .spawn((
                    CursorCompass(deity),
                    Transform::default(),
                    Visibility::default(),
                ))
                .with_children(|compass| {
                    for k in 0..4 {
                        let ang = k as f32 * FRAC_PI_2;
                        let (s, c) = ops::sin_cos(ang);
                        compass.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.reticle.clone()),
                            Transform::from_xyz(9.6 * c, 0.03, 9.6 * s)
                                .with_rotation(Quat::from_rotation_y(-ang))
                                .with_scale(Vec3::new(3.2, 0.08, 1.1)),
                            NotShadowCaster,
                        ));
                    }
                    for k in 0..pips {
                        let ang = k as f32 * FRAC_PI_2 + FRAC_PI_4;
                        let (s, c) = ops::sin_cos(ang);
                        compass.spawn((
                            SectorCohortPip { deity },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(pip_mat.clone()),
                            Transform::from_xyz(10.4 * c, 0.25, 10.4 * s)
                                .with_scale(Vec3::splat(0.75)),
                            NotShadowCaster,
                        ));
                    }
                });
        });
}

fn spawn_fruit_slot(commands: &mut Commands, art: &Art, slot: usize) {
    let env_art = art.env.as_ref().expect("environment art initialized");
    commands
        .spawn((
            FruitSprite(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|fruit| {
            fruit.spawn((
                Mesh3d(env_art.contact_shadow.clone()),
                MeshMaterial3d(env_art.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::splat(4.8)),
                NotShadowCaster,
            ));
            fruit.spawn((
                FruitBody(slot),
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(art.wild_fruit.clone()),
                Transform::from_xyz(0.0, 4.4, 0.0).with_scale(Vec3::splat(4.2)),
            ));
            fruit.spawn((
                FruitLeaf(slot),
                Mesh3d(art.cone.clone()),
                MeshMaterial3d(art.wild_leaf.clone()),
                Transform::from_xyz(0.8, 8.2, 0.0)
                    .with_rotation(Quat::from_rotation_z(-0.55))
                    .with_scale(Vec3::new(1.1, 2.4, 0.8)),
            ));
            fruit
                .spawn((
                    FruitRing(slot),
                    Mesh3d(art.fruit_ground_ring.clone()),
                    MeshMaterial3d(art.gold_unlit.clone()),
                    Transform::from_xyz(0.0, 0.24, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .with_children(|ring| {
                    for k in 0..4 {
                        let ang = k as f32 * FRAC_PI_2;
                        let (s, c) = ops::sin_cos(ang);
                        ring.spawn((
                            FruitCohortPip {
                                fruit: slot,
                                slot: k,
                            },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.pip_odd_mat.clone()),
                            Transform::from_xyz(6.45 * c, 6.45 * s, 0.0)
                                .with_scale(Vec3::splat(0.82)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                    }
                });
        });
}

fn spawn_blessing_slot(commands: &mut Commands, art: &Art, slot: usize) {
    commands
        .spawn((
            BlessingVfx(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|vfx| {
            vfx.spawn((
                BlessingCone(slot),
                Mesh3d(art.blessing_cone.clone()),
                MeshMaterial3d(art.bless_outer_cone_mat.clone()),
                Transform::default(),
                NotShadowCaster,
            ))
            .with_children(|cone| {
                cone.spawn((
                    Mesh3d(art.blessing_inner_cone.clone()),
                    MeshMaterial3d(art.bless_inner_cone_mat.clone()),
                    Transform::default(),
                    NotShadowCaster,
                ));
            });
            vfx.spawn((
                BlessingGroundRings(slot),
                Transform::from_xyz(0.0, 0.55, 0.0),
                Visibility::default(),
            ))
            .with_children(|rings| {
                rings.spawn((
                    Mesh3d(art.bless_pool_disc.clone()),
                    MeshMaterial3d(art.bless_pool_mat.clone()),
                    Transform::from_xyz(0.0, -0.02, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                rings.spawn((
                    Mesh3d(art.bless_outer_ring.clone()),
                    MeshMaterial3d(art.bless_ring_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                rings.spawn((
                    BlessingInnerRing(slot),
                    Mesh3d(art.bless_inner_ring.clone()),
                    MeshMaterial3d(art.gold_unlit.clone()),
                    Transform::from_xyz(0.0, 0.03, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
            });
            for mote in 0..BLESS_MOTES {
                let mat = if mote % 2 == 0 {
                    art.bless_spark_mat.clone()
                } else {
                    art.gold_unlit.clone()
                };
                vfx.spawn((
                    BlessingMote { slot, mote },
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_scale(Vec3::new(1.35, 2.35, 1.35)),
                    NotShadowCaster,
                ));
            }
        });
}

fn spawn_smite_slot(commands: &mut Commands, art: &Art, slot: usize) {
    commands
        .spawn((SmiteVfx(slot), Transform::default(), Visibility::default()))
        .with_children(|vfx| {
            vfx.spawn((
                SmiteTelegraph(slot),
                Transform::from_xyz(0.0, 0.55, 0.0),
                Visibility::Hidden,
            ))
            .with_children(|tele| {
                tele.spawn((
                    Mesh3d(art.smite_outer_ring.clone()),
                    MeshMaterial3d(art.smite_danger_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(art.smite_wash_disc.clone()),
                    MeshMaterial3d(art.smite_wash_mat.clone()),
                    Transform::from_xyz(0.0, -0.04, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    SmiteOwnerRing(slot),
                    Mesh3d(art.smite_owner_ring.clone()),
                    MeshMaterial3d(art.smite_danger_mat.clone()),
                    Transform::from_xyz(0.0, 0.02, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(art.smite_bullseye_ring.clone()),
                    MeshMaterial3d(art.smite_countdown_mat.clone()),
                    Transform::from_xyz(0.0, 0.03, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                for k in 0..4 {
                    let ang = k as f32 * FRAC_PI_2;
                    let (s, c) = ops::sin_cos(ang);
                    tele.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.smite_danger_mat.clone()),
                        Transform::from_xyz(45.2 * c, 0.03, 45.2 * s)
                            .with_rotation(Quat::from_rotation_y(-ang))
                            .with_scale(Vec3::new(4.4, 0.08, 1.5)),
                        NotShadowCaster,
                    ));
                }
                tele.spawn((
                    SmiteCountdownRing(slot),
                    Mesh3d(art.unit_annulus.clone()),
                    MeshMaterial3d(art.smite_countdown_mat.clone()),
                    Transform::from_xyz(0.0, 0.05, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::new(SMITE_RADIUS, SMITE_RADIUS, 1.0)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    SmiteBeacon(slot),
                    Transform::from_xyz(0.0, 10.2, 0.0),
                    Visibility::default(),
                ))
                .with_children(|beacon| {
                    beacon.spawn((
                        Mesh3d(art.smite_beacon_bar.clone()),
                        MeshMaterial3d(art.smite_danger_mat.clone()),
                        Transform::from_xyz(0.0, 3.6, 0.0),
                        NotShadowCaster,
                    ));
                    beacon.spawn((
                        Mesh3d(art.smite_beacon_bar.clone()),
                        MeshMaterial3d(art.smite_countdown_mat.clone()),
                        Transform::from_xyz(0.0, 3.8, 0.0).with_scale(Vec3::new(0.54, 0.84, 0.54)),
                        NotShadowCaster,
                    ));
                    beacon.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(art.smite_countdown_mat.clone()),
                        Transform::from_xyz(0.0, -3.8, 0.0).with_scale(Vec3::splat(1.85)),
                        NotShadowCaster,
                    ));
                });
            });

            vfx.spawn((SmiteFlash(slot), Transform::default(), Visibility::Hidden))
                .with_children(|flash| {
                    flash.spawn((
                        SmiteShockwave(slot),
                        Mesh3d(art.unit_shock_annulus.clone()),
                        MeshMaterial3d(art.smite_shockwave_mat.clone()),
                        Transform::from_xyz(0.0, 0.55, 0.0)
                            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                            .with_scale(Vec3::new(20.0, 20.0, 1.0)),
                        NotShadowCaster,
                    ));
                    flash
                        .spawn((
                            SmiteImpactGlow(slot),
                            Mesh3d(art.smite_wash_disc.clone()),
                            MeshMaterial3d(art.smite_impact_mat.clone()),
                            Transform::from_xyz(0.0, 0.62, 0.0)
                                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                                .with_scale(Vec3::splat(0.45)),
                            NotShadowCaster,
                        ))
                        .with_children(|impact| {
                            impact.spawn((
                                Mesh3d(art.smite_wash_disc.clone()),
                                MeshMaterial3d(art.smite_core_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 0.04).with_scale(Vec3::splat(0.38)),
                                NotShadowCaster,
                            ));
                        });
                    for seg in 0..10 {
                        flash
                            .spawn((
                                SmiteBoltSeg { slot, seg },
                                Transform::default(),
                                Visibility::default(),
                            ))
                            .with_children(|bolt| {
                                bolt.spawn((
                                    Mesh3d(art.bolt_core_cyl.clone()),
                                    MeshMaterial3d(art.smite_core_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                                bolt.spawn((
                                    Mesh3d(art.bolt_plasma_cyl.clone()),
                                    MeshMaterial3d(art.smite_plasma_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                                bolt.spawn((
                                    Mesh3d(art.bolt_sheath_cyl.clone()),
                                    MeshMaterial3d(art.smite_sheath_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                            });
                    }
                });
        });
}

fn sync_canal_water(
    game: Res<Game<Archipelago>>,
    mut water: Query<&mut Transform, With<CanalWater>>,
) {
    let water_y = -1.5 + 0.14 * ops::sin_cos(game.world.tick as f32 * 0.065).0;
    for mut at in &mut water {
        if (at.translation.y - water_y).abs() > 1e-6 {
            at.translation.y = water_y;
        }
    }
}

fn sync_water_materials(
    game: Res<Game<Archipelago>>,
    mut water_materials: ResMut<Assets<WaterSurfaceMaterial>>,
) {
    let tick = game.world.tick as f32;
    let d_count = game.world.deities.len().max(1);
    let hw = bridge_half_width(d_count);
    let d_f = d_count as f32;
    for (_, mat) in water_materials.iter_mut() {
        mat.water_params.x = tick;
        if mat.water_params.y < 0.5 {
            mat.sun_and_bridge.x = d_f;
            mat.sun_and_bridge.y = hw;
        }
    }
}

fn sync_waterfall_foam(
    game: Res<Game<Archipelago>>,
    mut rollers: Query<(&WaterfallLipRoller, &mut Transform), Without<WaterfallMistPuff>>,
    mut mists: Query<(&WaterfallMistPuff, &mut Transform), Without<WaterfallLipRoller>>,
) {
    let tick_f = game.world.tick as f32;
    for (roller, mut at) in &mut rollers {
        let (s, c) = ops::sin_cos(tick_f * 0.24 + roller.phase);
        let next =
            Transform::from_translation(roller.base_pos + Vec3::new(0.0, 0.12 * s, 0.10 * c))
                .with_scale(roller.base_scale * Vec3::new(1.0 + 0.08 * c, 1.0 + 0.12 * s, 1.0));
        at.set_if_neq(next);
    }
    for (mist, mut at) in &mut mists {
        let (s, c) = ops::sin_cos(tick_f * 0.11 + mist.phase);
        let next =
            Transform::from_translation(mist.base_pos + Vec3::new(0.35 * c, 0.45 * s, 0.25 * s))
                .with_scale(mist.base_scale * (1.0 + 0.09 * c));
        at.set_if_neq(next);
    }
}

fn sync_sector_cohort_pips(
    art: Res<Art>,
    mut pips: Query<(&SectorCohortPip, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (pip, mut mat) in &mut pips {
        let target = art.cohort_pip_material(pip.deity);
        if mat.0 != target {
            mat.0 = target;
        }
    }
}

fn sync_cursor_reticles(
    game: Res<Game<Archipelago>>,
    mut reticles: Query<(&CursorReticle, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (reticle, mut at) in &mut reticles {
        if let Some(deity) = world.deities.get(reticle.0) {
            let g = ground(deity.cursor);
            let y = overlay_y(deity.cursor, RETICLE_MAX_VISIBLE_RADIUS, d_count);
            at.set_if_neq(Transform::from_xyz(g.x, y, g.z));
        }
    }
}

fn sync_cursor_compasses(
    game: Res<Game<Archipelago>>,
    mut compasses: Query<(&CursorCompass, &mut Transform)>,
) {
    let tick = game.world.tick;
    for (compass, mut at) in &mut compasses {
        at.rotation = Quat::from_rotation_y(tick as f32 * 0.03 + compass.0 as f32 * 0.4);
    }
}

fn sync_fruit_roots(
    game: Res<Game<Archipelago>>,
    mut sprites: Query<(&FruitSprite, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (sprite, mut at, mut shown) in &mut sprites {
        match world.fruits.get(sprite.0) {
            Some(f) => {
                let g = ground(f.pos);
                let y = surface_y(f.pos, d_count);
                at.set_if_neq(Transform::from_xyz(g.x, y, g.z));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_fruit_bodies(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut bodies: Query<(
        &FruitBody,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (body, mut at, mut mat) in &mut bodies {
        let Some(f) = world.fruits.get(body.0) else {
            continue;
        };
        let (bob_sin, _) =
            ops::sin_cos(tick as f32 * 0.08 + f.spawned_at as f32 * 0.7 + body.0 as f32 * 1.3);
        let age = tick.saturating_sub(f.spawned_at);
        let pop = if tick == 0 && f.spawned_at == 0 {
            1.0
        } else {
            ((age + 1) as f32 / 8.0).min(1.0)
        };
        let pulse = if f.expires_in.is_some_and(|ttl| ttl <= 45) {
            1.0 + 0.18 * ops::sin_cos(tick as f32 * 0.45).0
        } else {
            1.0
        };
        match f.origin {
            FruitOrigin::Wild => {
                at.set_if_neq(
                    Transform::from_xyz(0.0, 4.4 + 0.7 * bob_sin, 0.0)
                        .with_scale(Vec3::splat(4.2 * pop * pulse)),
                );
                if mat.0 != art.wild_fruit {
                    mat.0 = art.wild_fruit.clone();
                }
            }
            FruitOrigin::Blessed(d) if d < art.palettes.len() => {
                at.set_if_neq(
                    Transform::from_xyz(0.0, 5.6 + 0.9 * bob_sin, 0.0)
                        .with_rotation(Quat::from_rotation_y(tick as f32 * 0.06 + body.0 as f32))
                        .with_scale(Vec3::splat(5.1 * pop * pulse)),
                );
                let glow = &art.palettes[d].glow_unlit;
                if mat.0 != *glow {
                    mat.0 = glow.clone();
                }
            }
            _ => {}
        }
    }
}

fn sync_fruit_leaves(
    game: Res<Game<Archipelago>>,
    mut leaves: Query<(&FruitLeaf, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (leaf, mut at, mut shown) in &mut leaves {
        let Some(f) = world.fruits.get(leaf.0) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        if f.origin == FruitOrigin::Wild {
            let (bob_sin, _) =
                ops::sin_cos(tick as f32 * 0.08 + f.spawned_at as f32 * 0.7 + leaf.0 as f32 * 1.3);
            at.translation.y = 8.2 + 0.7 * bob_sin;
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

fn sync_fruit_rings(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut rings: Query<(
        &FruitRing,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (ring, mut at, mut shown, mut mat) in &mut rings {
        let owner = world.fruits.get(ring.0).and_then(|f| match f.origin {
            FruitOrigin::Blessed(d) if d < art.palettes.len() => Some(d),
            _ => None,
        });
        match owner {
            Some(d) => {
                at.set_if_neq(Transform::from_xyz(0.0, 0.24, 0.0).with_rotation(
                    Quat::from_rotation_y(tick as f32 * 0.09) * Quat::from_rotation_x(-FRAC_PI_2),
                ));
                let primary = &art.palettes[d].primary_unlit;
                if mat.0 != *primary {
                    mat.0 = primary.clone();
                }
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_fruit_pips(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut pips: Query<(
        &FruitCohortPip,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    for (pip, mut shown, mut mat) in &mut pips {
        let owner = world.fruits.get(pip.fruit).and_then(|f| match f.origin {
            FruitOrigin::Blessed(d) => Some(d),
            FruitOrigin::Wild => None,
        });
        match owner {
            Some(d) if pip.slot < (d / 8).min(4) => {
                let target = art.cohort_pip_material(d);
                if mat.0 != target {
                    mat.0 = target;
                }
                shown.set_if_neq(Visibility::Inherited);
            }
            _ => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_blessing_roots(
    game: Res<Game<Archipelago>>,
    mut vfxs: Query<(&BlessingVfx, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    for (vfx, mut at, mut shown) in &mut vfxs {
        match world.blessings.get(vfx.0) {
            Some(beam) => {
                at.set_if_neq(Transform::from_translation(ground(beam.pos)));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn blessing_beam_axis(beam_pos: Vec2, deity: usize, ranks: &[usize], deity_count: usize) -> Vec3 {
    if deity >= deity_count {
        return Vec3::Y;
    }
    let (throne_pos, throne_rot, pod_scale) = pantheon_throne_pose(ranks[deity], deity_count);
    let hands_pos = throne_pos + throne_rot * (Vec3::new(0.0, 0.8, 23.2) * pod_scale);
    let delta = hands_pos - ground(beam_pos);
    let horiz = (Vec2::new(delta.x, delta.z) / delta.y.max(60.0) * 0.068).clamp_length_max(0.155);
    Vec3::new(horiz.x, 1.0, horiz.y).normalize()
}

fn sync_blessing_cones(
    game: Res<Game<Archipelago>>,
    mut cones: Query<(&BlessingCone, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    for (cone, mut at) in &mut cones {
        let Some(beam) = world.blessings.get(cone.0) else {
            continue;
        };
        let dir = blessing_beam_axis(beam.pos, beam.deity, &ranks, d_count);
        let age = BLESS_BEAM_TICKS.saturating_sub(beam.remaining);
        let bloom_in = ((age + 1) as f32 / 3.0).clamp(0.72, 1.0);
        let fade_out = 0.62 + 0.38 * smoothstep01(beam.remaining as f32 / 10.0);
        let width = bloom_in * fade_out;
        at.set_if_neq(
            Transform::from_xyz(0.0, -5.8, 0.0)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                .with_scale(Vec3::new(width, 1.0, width)),
        );
    }
}

fn sync_blessing_rings(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut ground_rings: Query<(&BlessingGroundRings, &mut Transform)>,
    mut inner_rings: Query<(&BlessingInnerRing, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (rings, mut at) in &mut ground_rings {
        if let Some(beam) = world.blessings.get(rings.0) {
            let y = overlay_y(beam.pos, BLESS_MAX_VISIBLE_RADIUS, d_count);
            at.set_if_neq(Transform::from_xyz(0.0, y, 0.0));
        }
    }
    for (inner, mut mat) in &mut inner_rings {
        if let Some(beam) = world.blessings.get(inner.0)
            && beam.deity < art.palettes.len()
        {
            let target = &art.palettes[beam.deity].primary_unlit;
            if mat.0 != *target {
                mat.0 = target.clone();
            }
        }
    }
}

fn sync_blessing_motes(
    game: Res<Game<Archipelago>>,
    mut motes: Query<(&BlessingMote, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    for (mote, mut at) in &mut motes {
        let Some(beam) = world.blessings.get(mote.slot) else {
            continue;
        };
        let dir = blessing_beam_axis(beam.pos, beam.deity, &ranks, d_count);
        let tilt = Quat::from_rotation_arc(Vec3::Y, dir);
        let phase = (tick * 2 + mote.mote as u32 * 7 + mote.slot as u32 * 11) % 76;
        let t = phase as f32 / 76.0;
        let y = 3.5 + 124.0 * (1.0 - t);
        let ring_lane = 0.28 + 0.62 * ((mote.mote % 4) as f32 / 3.0);
        let r = (7.0 + 25.5 * t) * ring_lane;
        let ang = mote.mote as f32 * TAU / BLESS_MOTES as f32 + tick as f32 * 0.045;
        let (s, c) = ops::sin_cos(ang);
        let env = smoothstep01(t / 0.14) * smoothstep01((1.0 - t) / 0.14);
        let twinkle = 0.90 + 0.24 * ops::sin_cos(tick as f32 * 0.32 + mote.mote as f32 * 1.7).0;
        let sc = (0.42 + 1.08 * env) * twinkle;
        let local_pos = tilt * Vec3::new(r * c, y, r * s);
        at.set_if_neq(
            Transform::from_translation(local_pos)
                .with_rotation(tilt * Quat::from_rotation_y(ang))
                .with_scale(Vec3::new(1.32 * sc, 2.35 * sc, 1.32 * sc)),
        );
    }
}

fn sync_smite_roots(
    game: Res<Game<Archipelago>>,
    mut vfxs: Query<(&SmiteVfx, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    for (vfx, mut at, mut shown) in &mut vfxs {
        match world.smites.get(vfx.0) {
            Some(strike) => {
                at.set_if_neq(Transform::from_translation(ground(strike.pos)));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_smite_telegraphs(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut telegraphs: Query<(&SmiteTelegraph, &mut Transform, &mut Visibility)>,
    mut owner_rings: Query<(&SmiteOwnerRing, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (tele, mut at, mut shown) in &mut telegraphs {
        match world.smites.get(tele.0) {
            Some(strike) if strike.telegraph_left > 0 => {
                let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
                at.set_if_neq(Transform::from_xyz(0.0, y_ring, 0.0));
                shown.set_if_neq(Visibility::Inherited);
            }
            _ => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
    for (owner, mut mat) in &mut owner_rings {
        if let Some(strike) = world.smites.get(owner.0)
            && strike.deity < art.palettes.len()
        {
            let target = &art.palettes[strike.deity].primary_unlit;
            if mat.0 != *target {
                mat.0 = target.clone();
            }
        }
    }
}

fn sync_smite_countdowns(
    game: Res<Game<Archipelago>>,
    mut countdowns: Query<(&SmiteCountdownRing, &mut Transform)>,
) {
    let world = &game.world;
    for (ring, mut at) in &mut countdowns {
        if let Some(strike) = world.smites.get(ring.0)
            && strike.telegraph_left > 0
        {
            let r = 2.5 + 47.0 * (strike.telegraph_left as f32 / SMITE_TELEGRAPH_TICKS as f32);
            at.set_if_neq(
                Transform::from_xyz(0.0, 0.05, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(r, r, 1.0)),
            );
        }
    }
}

fn sync_smite_beacons(
    game: Res<Game<Archipelago>>,
    mut beacons: Query<(&SmiteBeacon, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (beacon, mut at) in &mut beacons {
        if world.smites.get(beacon.0).is_some() {
            let (bob_s, _) = ops::sin_cos(tick as f32 * 0.44 + beacon.0 as f32);
            at.set_if_neq(Transform::from_xyz(0.0, 10.2 + 1.35 * bob_s, 0.0));
        }
    }
}

fn sync_smite_flashes(
    game: Res<Game<Archipelago>>,
    mut flashes: Query<(&SmiteFlash, &mut Visibility)>,
    mut waves: Query<(&SmiteShockwave, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (flash, mut shown) in &mut flashes {
        let active = world
            .smites
            .get(flash.0)
            .is_some_and(|s| s.telegraph_left == 0 && s.flash_left > 0);
        shown.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (wave, mut at) in &mut waves {
        if let Some(strike) = world.smites.get(wave.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let progress =
                (1.0 - strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.0, 1.0);
            let r = 10.0 + 50.0 * progress;
            at.set_if_neq(
                Transform::from_xyz(0.0, y_ring, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(r, r, 1.0)),
            );
        }
    }
}

fn sync_smite_impacts(
    game: Res<Game<Archipelago>>,
    mut glows: Query<(&SmiteImpactGlow, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (glow, mut at) in &mut glows {
        if let Some(strike) = world.smites.get(glow.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let ratio = strike.flash_left as f32 / SMITE_FLASH_TICKS as f32;
            at.set_if_neq(
                Transform::from_xyz(0.0, y_ring + 0.06, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::splat(0.24 + 0.48 * ratio)),
            );
        }
    }
}

fn sync_smite_bolts(
    game: Res<Game<Archipelago>>,
    mut bolts: Query<(&SmiteBoltSeg, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    let tick = world.tick;
    for (bolt, mut at) in &mut bolts {
        let Some(strike) = world.smites.get(bolt.slot) else {
            continue;
        };
        if strike.telegraph_left > 0 || strike.flash_left == 0 {
            continue;
        }
        let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
        let mut start_knee = Vec3::new(0.0, 156.0, 0.0);
        if strike.deity < d_count {
            let (throne_pos, throne_rot, pod_scale) =
                pantheon_throne_pose(ranks[strike.deity], d_count);
            let bob =
                THRONE_BOB_AMP * ops::sin_cos(tick as f32 * 0.045 + strike.deity as f32 * 0.9).0;
            let claws_world =
                throne_pos + Vec3::Y * bob + throne_rot * (Vec3::new(0.0, 1.8, 23.8) * pod_scale);
            start_knee = claws_world - ground(strike.pos);
        }
        let epoch = tick / 2;
        let end_knee = Vec3::new(0.0, y_ring, 0.0);
        let span = end_knee - start_knee;
        let axis = span.normalize_or_zero();
        let mut perp_side = axis.cross(Vec3::Y).normalize_or_zero();
        if perp_side.length_squared() < 0.25 {
            perp_side = Vec3::X;
        }
        let perp_up = perp_side.cross(axis).normalize_or_zero();
        let mut knees = [Vec3::ZERO; 8];
        knees[0] = start_knee;
        knees[7] = end_knee;
        for (k, knee) in knees.iter_mut().enumerate().take(7).skip(1) {
            let frac = k as f32 / 7.0;
            let base = start_knee.lerp(end_knee, frac);
            let env = ops::sin_cos(PI * frac).0;
            let h1 = bolt_hash(bolt.slot as u32, strike.deity as u32, epoch, k as u32 * 2);
            let h2 = bolt_hash(
                bolt.slot as u32,
                strike.deity as u32,
                epoch,
                k as u32 * 2 + 1,
            );
            let alt = if k % 2 == 0 { 1.0 } else { -1.0 };
            let side_jag = (alt * (8.5 + 10.5 * h1.abs()) + 3.5 * h1) * env;
            let depth_jag = 8.0 * h2 * env;
            *knee = base + perp_side * side_jag + perp_up * depth_jag;
        }
        let fade = 0.48 + 0.62 * (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32);
        let (p0, p1, width) = if bolt.seg < 7 {
            (knees[bolt.seg], knees[bolt.seg + 1], fade)
        } else {
            let fork_idx = bolt.seg - 7;
            let anchor = knees[[2, 4, 5][fork_idx]];
            let fx = bolt_hash(bolt.slot as u32, epoch, fork_idx as u32, 91);
            let fz = bolt_hash(bolt.slot as u32, epoch, fork_idx as u32, 97);
            let side_sign = [-1.0_f32, 1.0, -0.85][fork_idx];
            let end = anchor
                + axis * 32.0
                + perp_side * (side_sign * (16.0 + 11.0 * fx.abs()))
                + perp_up * (7.5 * fz);
            (anchor, end, fade * 0.50)
        };
        let delta = p1 - p0;
        let len = delta.length().max(0.05);
        at.set_if_neq(
            Transform::from_translation(0.5 * (p0 + p1))
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta / len))
                .with_scale(Vec3::new(width, len, width)),
        );
    }
}

fn sync_mortal_leader_rings(
    game: Res<Game<Archipelago>>,
    mut rings: Query<(&MortalTopRing, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let top_mortals = game.top(0, RING_COLORS.len());
    for (ring, mut at, mut shown) in &mut rings {
        match top_mortals
            .get(ring.0)
            .and_then(|&spec| world.mortals.get(spec))
        {
            Some(m) => {
                let g = ground(m.pos);
                let y = surface_y(m.pos, d_count) + 0.55;
                at.set_if_neq(Transform::from_xyz(g.x, y, g.z));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_deity_leader_halos(
    game: Res<Game<Archipelago>>,
    mut halos: Query<(&DeityTopHalo, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    let top_deities = game.top(1, RING_COLORS.len());
    for (halo, mut at, mut shown) in &mut halos {
        match top_deities.get(halo.0).copied().filter(|&d| d < d_count) {
            Some(d) => {
                let (base_pos, _, pod_scale) = pantheon_throne_pose(ranks[d], d_count);
                let bob =
                    THRONE_BOB_AMP * ops::sin_cos(world.tick as f32 * 0.045 + d as f32 * 0.9).0;
                at.set_if_neq(
                    Transform::from_translation(base_pos + Vec3::Y * bob)
                        .with_scale(Vec3::splat(pod_scale)),
                );
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_totem_leader_rings(
    game: Res<Game<Archipelago>>,
    mut podiums: Query<(&TotemTopRing, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let top_deities = game.top(1, RING_COLORS.len());
    for (podium, mut at, mut shown) in &mut podiums {
        match top_deities.get(podium.0).and_then(|&d| world.totems.get(d)) {
            Some(totem) => {
                let g = ground(totem.pos);
                at.set_if_neq(Transform::from_xyz(g.x, 0.55, g.z));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant, SystemTime};

    use bevy::app::PluginsState;
    use bevy::camera::{CameraProjection, ImageRenderTarget, RenderTarget};
    use bevy::light::CascadeShadowConfig;
    use bevy::mesh::VertexAttributeValues;
    use bevy::render::render_resource::{TextureFormat, TextureUsages};
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
    use bevy::window::ExitCondition;
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::gods::archipelago::{
        BLESS_BEAM_TICKS, BLESS_COOLDOWN, BLESSED_TICKS, BlessingBeam, CONTROL_COUNT, DASH_TICKS,
        DEITY_SENSES, Fruit, MORTAL_SENSES, MORTAL_SPEED, SMITE_COOLDOWN, STUN_TICKS, SmiteStrike,
        TOTEM_RING_RADIUS, Terrain, terrain_at,
    };
    use crate::gods::mortals::{
        MortalBlessRing, MortalBody, MortalCanalRing, MortalCargo, MortalCargoPip, MortalCargoRing,
        MortalStunRig,
    };
    use crate::gods::pantheon::DeityThrone;
    use crate::gods::shrines::TotemSprite;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(37),
        ));
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        app.insert_resource(Game::<Archipelago>::new(7));
        plugin(&mut app);
        app
    }

    fn gods(app: &mut App) -> Mut<'_, Game<Archipelago>> {
        app.world_mut().resource_mut::<Game<Archipelago>>()
    }

    fn adopt_counts(app: &mut App, mortals: usize, deities: usize) {
        let pops = vec![
            Population::with_seed(mortals, MORTAL_SENSES, CONTROL_COUNT, 11),
            Population::with_seed(deities, DEITY_SENSES, CONTROL_COUNT, 17),
        ];
        gods(app).adopt(pops).unwrap();
    }

    fn lens(aspect_ratio: f32) -> (Mat4, PerspectiveProjection) {
        let mut world = bevy::ecs::world::World::new();
        let entity = world.spawn_empty().id();
        camera(&mut world.commands().entity(entity));
        world.flush();
        assert!(world.get::<Hdr>(entity).is_some());
        assert_eq!(
            world.get::<Tonemapping>(entity),
            Some(&Tonemapping::TonyMcMapface)
        );
        assert_eq!(
            world.get::<DebandDither>(entity),
            Some(&DebandDither::Enabled)
        );
        let bloom = world.get::<Bloom>(entity).expect("camera missing Bloom");
        assert!((1.05..=1.15).contains(&bloom.prefilter.threshold));
        assert!((0.30..=0.40).contains(&bloom.prefilter.threshold_softness));
        assert!((0.16..=0.24).contains(&bloom.intensity));
        assert_eq!(bloom.composite_mode, BloomCompositeMode::Additive);
        assert!(world.get::<DistanceFog>(entity).is_some());
        let view_from_world = world
            .get::<Transform>(entity)
            .unwrap()
            .to_matrix()
            .inverse();
        let Some(Projection::Perspective(lens)) = world.get::<Projection>(entity) else {
            panic!("camera has no perspective projection");
        };
        let lens = PerspectiveProjection {
            aspect_ratio,
            ..lens.clone()
        };
        (view_from_world, lens)
    }

    fn project_pixel(
        view_from_world: &Mat4,
        lens: &PerspectiveProjection,
        viewport: Vec2,
        spot: Vec3,
    ) -> (Vec3, Vec2, f32) {
        let clip_from_view = lens.get_clip_from_view();
        let seen = view_from_world.transform_point3(spot);
        let ndc = clip_from_view.project_point3(seen);
        let px = Vec2::new(
            (ndc.x + 1.0) * 0.5 * viewport.x,
            (1.0 - ndc.y) * 0.5 * viewport.y,
        );
        (ndc, px, -seen.z)
    }

    #[test]
    fn actors_and_sectors_follow_archipelago_and_resize_unbounded() {
        let centre = WORLD_SIZE / 2.0;
        assert_eq!(ground(centre), Vec3::ZERO);
        assert_eq!(
            ground(centre + Vec2::new(3.0, 7.0)),
            Vec3::new(3.0, 0.0, -7.0)
        );
        for heading in [0.0_f32, 1.0, 2.5, 4.0, 6.0] {
            let (sin, cos) = ops::sin_cos(heading);
            let ahead = ground(centre + Vec2::new(sin, cos));
            assert!((facing(heading) * Vec3::NEG_Z).distance(ahead) < 1e-3);
        }

        let mut app = test_app();
        {
            let world = &mut gods(&mut app).world;
            let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
            let (_, radial0, _) = totem_axes(0, 8);
            let (sin_c, cos_c) = ops::sin_cos(PI / 8.0);
            world.mortals[0].pos = centre;
            world.mortals[1].pos = centre + radial0 * mid_r;
            world.mortals[2].pos = centre + Vec2::new(cos_c, sin_c) * mid_r;
            world.mortals[3].pos = centre + radial0 * TOTEM_RING_RADIUS;
        }
        app.update();

        let mortal_y = |app: &mut App, idx: usize| -> f32 {
            app.world_mut()
                .query::<(&MortalSprite, &Transform)>()
                .iter(app.world())
                .find(|(m, _)| m.0 == idx)
                .map(|(_, t)| t.translation.y)
                .unwrap()
        };
        assert!((mortal_y(&mut app, 0) - 0.0).abs() < 1e-5);
        assert!((mortal_y(&mut app, 1) - 2.5).abs() < 1e-5);
        assert!((mortal_y(&mut app, 2) - (-1.5)).abs() < 1e-5);
        assert!((mortal_y(&mut app, 3) - 0.0).abs() < 1e-5);

        let mut baseline_entities_6_3 = None;
        for (m, d) in [
            (2, 2),
            (48, 8),
            (150, 24),
            (220, 40),
            (64, 224),
            (6, 3),
            (48, 8),
            (6, 3),
        ] {
            adopt_counts(&mut app, m, d);
            app.update();

            let mortal_count = app
                .world_mut()
                .query::<(&MortalSprite, &Visibility)>()
                .iter(app.world())
                .filter(|(_, v)| **v != Visibility::Hidden)
                .count();
            let total_mortal_entities = app
                .world_mut()
                .query::<&MortalSprite>()
                .iter(app.world())
                .count();
            let throne_scales: Vec<f32> = app
                .world_mut()
                .query::<(&DeityThrone, &Transform)>()
                .iter(app.world())
                .map(|(_, t)| t.scale.x)
                .collect();
            let totem_count = app
                .world_mut()
                .query::<&TotemSprite>()
                .iter(app.world())
                .count();
            let bridges: Vec<(usize, Vec3, f32)> = app
                .world_mut()
                .query::<(&BridgeSprite, &Transform)>()
                .iter(app.world())
                .map(|(b, t)| (b.deity, t.translation, b.half_width))
                .collect();
            let reticle_count = app
                .world_mut()
                .query::<&CursorReticle>()
                .iter(app.world())
                .count();

            assert_eq!(mortal_count, m);
            assert_eq!(total_mortal_entities, m);
            assert_eq!(throne_scales.len(), d);
            assert_eq!(totem_count, d);
            assert_eq!(bridges.len(), d);
            assert_eq!(reticle_count, d);

            let expected_pod_scale = 8.0 / d.max(8) as f32;
            for scale in throne_scales {
                assert!((scale - expected_pod_scale).abs() < 1e-6);
            }

            let expected_hw = bridge_half_width(d);
            let half_chord = PLAZA_RADIUS * ops::sin_cos(PI / d as f32).0;
            assert!(expected_hw < half_chord);
            for (deity, translation, hw) in &bridges {
                assert!((*hw - expected_hw).abs() < 1e-6);
                let (_, radial, _) = totem_axes(*deity, d);
                let expected_pos =
                    ground(centre + radial * (0.5 * (PLAZA_RADIUS + OUTER_RING_INNER)));
                assert!(translation.distance(expected_pos) < 1e-3);
            }

            if d == 3 {
                let opposite_of_0 =
                    ground(centre + Vec2::new(-0.5 * (PLAZA_RADIUS + OUTER_RING_INNER), 0.0));
                assert_eq!(
                    terrain_at(
                        centre + Vec2::new(-0.5 * (PLAZA_RADIUS + OUTER_RING_INNER), 0.0),
                        3
                    ),
                    Terrain::Canal
                );
                assert!(
                    bridges
                        .iter()
                        .all(|(_, pos, _)| pos.distance(opposite_of_0) > 100.0)
                );
            }

            if (m, d) == (6, 3) {
                let entity_total = app.world().entities().len();
                if let Some(first_6_3) = baseline_entities_6_3 {
                    assert_eq!(entity_total, first_6_3);
                } else {
                    baseline_entities_6_3 = Some(entity_total);
                }
            }
        }
    }

    #[test]
    fn nothing_moves_without_a_tick() {
        let mut app = test_app();
        let centre = WORLD_SIZE / 2.0;
        {
            let world = &mut gods(&mut app).world;
            world.tick = 320;
            let (sin_c, cos_c) = ops::sin_cos(PI / 8.0);
            world.mortals[0].speed = MORTAL_SPEED;
            world.mortals[1].blessed_ticks = BLESSED_TICKS;
            world.mortals[2].dash_ticks = DASH_TICKS;
            world.mortals[2].dash_cooldown = 40;
            world.mortals[3].stun_ticks = STUN_TICKS;
            world.mortals[4].pos = centre + Vec2::new(cos_c, sin_c) * 126.0;
            world.mortals[5].carrying = Some(FruitOrigin::Wild);
            world.mortals[6].carrying = Some(FruitOrigin::Blessed(3));
            world.mortals[0].score = 90;
            world.deities[0].score = 120;
            world.totems[0].last_sacrifice_at = Some(312);
            world.fruits.push(Fruit {
                pos: centre + Vec2::new(24.0, -18.0),
                origin: FruitOrigin::Blessed(2),
                spawned_at: 315,
                expires_in: Some(20),
            });
            world.blessings.push(BlessingBeam {
                pos: centre + Vec2::new(-40.0, 20.0),
                deity: 0,
                remaining: 22,
            });
            world.smites.push(SmiteStrike {
                pos: centre + Vec2::new(50.0, 0.0),
                deity: 3,
                telegraph_left: 11,
                flash_left: SMITE_FLASH_TICKS,
                initial_targets: vec![0],
            });
            world.smites.push(SmiteStrike {
                pos: centre + Vec2::new(-55.0, -30.0),
                deity: 3,
                telegraph_left: 0,
                flash_left: 8,
                initial_targets: vec![],
            });
        }

        let snapshot = |app: &mut App| {
            app.update();
            let mut q = app.world_mut().query::<(Entity, &Transform, &Visibility)>();
            let mut found: Vec<_> = q.iter(app.world()).map(|(e, t, v)| (e, *t, *v)).collect();
            found.sort_by_key(|f| f.0);
            found
        };

        let first = snapshot(&mut app);
        let before = app.world().resource::<Time>().elapsed();
        let second = snapshot(&mut app);
        assert_eq!(
            app.world().resource::<Time>().elapsed() - before,
            Duration::from_millis(37)
        );
        assert_eq!(first, second);

        gods(&mut app).world.tick += 1;
        let third = snapshot(&mut app);
        assert_ne!(second, third);
    }

    #[test]
    fn miracles_and_states_render_across_every_phase() {
        let frustum = open_frustum_mesh(
            BLESS_CONE_TOP_RADIUS,
            BLESS_RADIUS,
            BLESS_CONE_HEIGHT,
            28,
            18,
        );
        assert_eq!(frustum.count_vertices(), (28 + 1) * (18 + 1));
        assert_eq!(frustum.indices().unwrap().len(), 28 * 18 * 6);
        assert!(blessing_cone_alpha(1.0) == 0.0);
        assert!((0.08..=0.14).contains(&blessing_cone_alpha(0.10)));

        let mut app = test_app();
        adopt_counts(&mut app, 12, 8);
        let centre = WORLD_SIZE / 2.0;
        let (_, radial0, tangent0) = totem_axes(0, 8);
        let (sin_c, cos_c) = ops::sin_cos(PI / 8.0);
        let open_canal_pos = centre + Vec2::new(cos_c, sin_c) * 126.0;

        {
            let world = &mut gods(&mut app).world;
            world.tick = 48;
            world.deities[0].cursor = centre + radial0 * 99.0 + tangent0 * 15.99;
            world.deities[1].cursor = open_canal_pos;

            world.mortals[0].pos = open_canal_pos;
            world.mortals[1].pos = centre;
            world.mortals[1].carrying = None;
            world.mortals[2].pos = centre + Vec2::new(15.0, 0.0);
            world.mortals[2].carrying = Some(FruitOrigin::Wild);
            world.mortals[3].pos = centre + Vec2::new(-15.0, 0.0);
            world.mortals[3].carrying = Some(FruitOrigin::Blessed(3));
            world.mortals[4].blessed_ticks = 45;
            world.mortals[5].dash_ticks = 10;
            world.mortals[5].dash_cooldown = 50;
            world.mortals[5].speed = MORTAL_SPEED * 2.0;
            world.mortals[6].stun_ticks = 25;

            world.blessings = vec![BlessingBeam {
                pos: centre + radial0 * 98.0,
                deity: 0,
                remaining: 24,
            }];
            world.smites = vec![SmiteStrike {
                pos: centre + radial0 * 72.0,
                deity: 3,
                telegraph_left: 12,
                flash_left: SMITE_FLASH_TICKS,
                initial_targets: vec![1],
            }];
        }
        app.update();

        let reticle_y = |app: &mut App, d: usize| -> f32 {
            app.world_mut()
                .query::<(&CursorReticle, &Transform)>()
                .iter(app.world())
                .find(|(r, _)| r.0 == d)
                .map(|(_, t)| t.translation.y)
                .unwrap()
        };
        let off_axis_y = reticle_y(&mut app, 0);
        assert!(
            (off_axis_y - 1.31).abs() < 0.02 && off_axis_y > 0.76,
            "off_axis_y={off_axis_y}"
        );
        assert!((reticle_y(&mut app, 1) - (-0.95)).abs() < 1e-4);

        let bless_shown = app
            .world_mut()
            .query::<(&BlessingVfx, &Visibility)>()
            .iter(app.world())
            .find(|(b, _)| b.0 == 0)
            .map(|(_, v)| *v)
            .unwrap();
        assert_eq!(bless_shown, Visibility::Inherited);

        let (tele_y, tele_vis) = app
            .world_mut()
            .query::<(&SmiteTelegraph, &Transform, &Visibility)>()
            .iter(app.world())
            .find(|(s, _, _)| s.0 == 0)
            .map(|(_, t, v)| (t.translation.y, *v))
            .unwrap();
        let flash_vis = app
            .world_mut()
            .query::<(&SmiteFlash, &Visibility)>()
            .iter(app.world())
            .find(|(s, _)| s.0 == 0)
            .map(|(_, v)| *v)
            .unwrap();
        let countdown_r = app
            .world_mut()
            .query::<(&SmiteCountdownRing, &Transform)>()
            .iter(app.world())
            .find(|(s, _)| s.0 == 0)
            .map(|(_, t)| t.scale.x)
            .unwrap();
        assert_eq!(tele_vis, Visibility::Inherited);
        assert_eq!(flash_vis, Visibility::Hidden);
        assert!((tele_y - 3.40).abs() < 1e-3, "tele_y={tele_y}");
        let expected_cd = 2.5 + 47.0 * (12.0 / SMITE_TELEGRAPH_TICKS as f32);
        assert!((countdown_r - expected_cd).abs() < 1e-3);

        let canal_vis = |app: &mut App, i: usize| -> Visibility {
            app.world_mut()
                .query::<(&MortalCanalRing, &Visibility)>()
                .iter(app.world())
                .find(|(r, _)| r.0 == i)
                .map(|(_, v)| *v)
                .unwrap()
        };
        assert_eq!(canal_vis(&mut app, 0), Visibility::Inherited);
        assert_eq!(canal_vis(&mut app, 1), Visibility::Hidden);

        let cargo_vis = |app: &mut App, i: usize| -> Visibility {
            app.world_mut()
                .query::<(&MortalCargo, &Visibility)>()
                .iter(app.world())
                .find(|(c, _)| c.0 == i)
                .map(|(_, v)| *v)
                .unwrap()
        };
        let cargo_ring_vis = |app: &mut App, i: usize| -> Visibility {
            app.world_mut()
                .query::<(&MortalCargoRing, &Visibility)>()
                .iter(app.world())
                .find(|(c, _)| c.0 == i)
                .map(|(_, v)| *v)
                .unwrap()
        };
        assert_eq!(cargo_vis(&mut app, 1), Visibility::Hidden);
        assert_eq!(cargo_vis(&mut app, 2), Visibility::Inherited);
        assert_eq!(cargo_ring_vis(&mut app, 2), Visibility::Hidden);
        assert_eq!(cargo_vis(&mut app, 3), Visibility::Inherited);
        assert_eq!(cargo_ring_vis(&mut app, 3), Visibility::Inherited);

        let bless_ring_vis = |app: &mut App, i: usize| -> Visibility {
            app.world_mut()
                .query::<(&MortalBlessRing, &Visibility)>()
                .iter(app.world())
                .find(|(b, _)| b.0 == i)
                .map(|(_, v)| *v)
                .unwrap()
        };
        assert_eq!(bless_ring_vis(&mut app, 4), Visibility::Inherited);
        assert_eq!(bless_ring_vis(&mut app, 1), Visibility::Hidden);

        let body_tf = |app: &mut App, i: usize| -> Transform {
            app.world_mut()
                .query::<(&MortalBody, &Transform)>()
                .iter(app.world())
                .find(|(b, _)| b.0 == i)
                .map(|(_, t)| *t)
                .unwrap()
        };
        let dash_tf = body_tf(&mut app, 5);
        assert!(dash_tf.scale.z > 1.18 && (dash_tf.rotation * Vec3::Y).z < -0.45);
        let stun_tf = body_tf(&mut app, 6);
        assert!((stun_tf.rotation * Vec3::Y).z > 0.45);
        let stun_vis = app
            .world_mut()
            .query::<(&MortalStunRig, &Visibility)>()
            .iter(app.world())
            .find(|(s, _)| s.0 == 6)
            .map(|(_, v)| *v)
            .unwrap();
        assert_eq!(stun_vis, Visibility::Inherited);

        for flash_left in [7_u32, 1] {
            gods(&mut app).world.smites[0].telegraph_left = 0;
            gods(&mut app).world.smites[0].flash_left = flash_left;
            app.update();

            let tele_vis = app
                .world_mut()
                .query::<(&SmiteTelegraph, &Visibility)>()
                .iter(app.world())
                .find(|(s, _)| s.0 == 0)
                .map(|(_, v)| *v)
                .unwrap();
            let flash_vis = app
                .world_mut()
                .query::<(&SmiteFlash, &Visibility)>()
                .iter(app.world())
                .find(|(s, _)| s.0 == 0)
                .map(|(_, v)| *v)
                .unwrap();
            let (shock_y, shock_r) = app
                .world_mut()
                .query::<(&SmiteShockwave, &Transform)>()
                .iter(app.world())
                .find(|(s, _)| s.0 == 0)
                .map(|(_, t)| (t.translation.y, t.scale.x))
                .unwrap();
            assert_eq!(tele_vis, Visibility::Hidden);
            assert_eq!(flash_vis, Visibility::Inherited);
            assert!((shock_y - 3.40).abs() < 1e-3, "shock_y={shock_y}");
            let expected_r = 10.0 + 50.0 * (1.0 - flash_left as f32 / SMITE_FLASH_TICKS as f32);
            assert!((shock_r - expected_r).abs() < 1e-3);
            let seg_lengths: Vec<f32> = app
                .world_mut()
                .query::<(&SmiteBoltSeg, &Transform)>()
                .iter(app.world())
                .filter(|(b, _)| b.slot == 0)
                .map(|(_, t)| t.scale.y)
                .collect();
            assert_eq!(seg_lengths.len(), 10);
            assert!(seg_lengths.iter().all(|&l| l > 1.0 && l.is_finite()));
        }

        adopt_counts(&mut app, 6, 18);
        {
            let world = &mut gods(&mut app).world;
            world.mortals[0].carrying = Some(FruitOrigin::Blessed(1));
            world.mortals[1].carrying = Some(FruitOrigin::Blessed(9));
            world.mortals[2].carrying = Some(FruitOrigin::Blessed(17));
            world.fruits = vec![
                Fruit {
                    pos: centre + Vec2::new(-20.0, 0.0),
                    origin: FruitOrigin::Blessed(1),
                    spawned_at: 0,
                    expires_in: Some(200),
                },
                Fruit {
                    pos: centre,
                    origin: FruitOrigin::Blessed(9),
                    spawned_at: 0,
                    expires_in: Some(200),
                },
                Fruit {
                    pos: centre + Vec2::new(20.0, 0.0),
                    origin: FruitOrigin::Blessed(17),
                    spawned_at: 0,
                    expires_in: Some(200),
                },
            ];
        }
        app.update();

        let sector_pips_for = |app: &mut App, deity: usize| -> usize {
            app.world_mut()
                .query::<&SectorCohortPip>()
                .iter(app.world())
                .filter(|p| p.deity == deity)
                .count()
        };
        assert_eq!(sector_pips_for(&mut app, 1), 0);
        assert_eq!(sector_pips_for(&mut app, 9), 3);
        assert_eq!(sector_pips_for(&mut app, 17), 6);

        let cargo_pips_for = |app: &mut App, mortal: usize| -> usize {
            app.world_mut()
                .query::<(&MortalCargoPip, &Visibility)>()
                .iter(app.world())
                .filter(|(p, v)| p.mortal == mortal && **v == Visibility::Inherited)
                .count()
        };
        assert_eq!(cargo_pips_for(&mut app, 0), 0);
        assert_eq!(cargo_pips_for(&mut app, 1), 1);
        assert_eq!(cargo_pips_for(&mut app, 2), 2);

        let fruit_pips_for = |app: &mut App, slot: usize| -> usize {
            app.world_mut()
                .query::<(&FruitCohortPip, &Visibility)>()
                .iter(app.world())
                .filter(|(p, v)| p.fruit == slot && **v == Visibility::Inherited)
                .count()
        };
        assert_eq!(fruit_pips_for(&mut app, 0), 0);
        assert_eq!(fruit_pips_for(&mut app, 1), 1);
        assert_eq!(fruit_pips_for(&mut app, 2), 2);
    }

    #[test]
    fn halos_follow_the_top_three_mortals_and_deities() {
        let mut app = test_app();
        app.update();

        let mortal_halos = |app: &mut App| {
            let mut q = app.world_mut().query::<(
                &MortalTopRing,
                &Transform,
                &Visibility,
                &MeshMaterial3d<StandardMaterial>,
            )>();
            let mut v: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, vis, m)| (r.0, t.translation, *vis, m.0.clone()))
                .collect();
            v.sort_by_key(|x| x.0);
            v
        };
        let deity_halos = |app: &mut App| {
            let mut q = app.world_mut().query::<(
                &DeityTopHalo,
                &Transform,
                &Visibility,
                &MeshMaterial3d<StandardMaterial>,
            )>();
            let mut v: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, vis, m)| (r.0, *t, *vis, m.0.clone()))
                .collect();
            v.sort_by_key(|x| x.0);
            v
        };
        let totem_rings = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query::<(&TotemTopRing, &Transform, &Visibility)>();
            let mut v: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, vis)| (r.0, t.translation, *vis))
                .collect();
            v.sort_by_key(|x| x.0);
            v
        };

        let mh = mortal_halos(&mut app);
        let dh = deity_halos(&mut app);
        let tr = totem_rings(&mut app);
        assert_eq!((mh.len(), dh.len(), tr.len()), (3, 3, 3));
        assert!(mh.iter().all(|x| x.2 == Visibility::Hidden));
        assert!(dh.iter().all(|x| x.2 == Visibility::Hidden));
        assert!(tr.iter().all(|x| x.2 == Visibility::Hidden));

        {
            let mats = app.world().resource::<Assets<StandardMaterial>>();
            for (rank, (r, g, b)) in RING_COLORS.into_iter().enumerate() {
                assert_eq!(
                    mats.get(&mh[rank].3).unwrap().base_color,
                    Color::srgb_u8(r, g, b)
                );
                assert_eq!(
                    mats.get(&dh[rank].3).unwrap().base_color,
                    Color::srgb_u8(r, g, b)
                );
            }
        }

        let angel_heights: Vec<f32> = app
            .world_mut()
            .query::<(&MortalTopAngelHalo, &Transform)>()
            .iter(app.world())
            .map(|(_, t)| t.translation.y)
            .collect();
        assert_eq!(angel_heights, vec![MORTAL_ANGEL_HALO_Y; 3]);

        {
            let world = &mut gods(&mut app).world;
            for (idx, sc) in [(4, 80), (11, 55), (2, 15)] {
                world.mortals[idx].score = sc;
            }
            for (idx, sc) in [(6, 200), (0, 120), (3, 40)] {
                world.deities[idx].score = sc;
            }
        }
        app.update();

        let mh = mortal_halos(&mut app);
        let dh = deity_halos(&mut app);
        let tr = totem_rings(&mut app);
        for (rank, m_idx) in [4_usize, 11, 2].into_iter().enumerate() {
            let pos = gods(&mut app).world.mortals[m_idx].pos;
            let expected = ground(pos) + Vec3::Y * (surface_y(pos, 8) + 0.55);
            assert_eq!(mh[rank].2, Visibility::Inherited);
            assert!(mh[rank].1.distance(expected) < 1e-4);
        }
        for (rank, d_idx) in [6_usize, 0, 3].into_iter().enumerate() {
            let throne_tf = app
                .world_mut()
                .query::<(&DeityThrone, &Transform)>()
                .iter(app.world())
                .find(|(dt, _)| dt.0 == d_idx)
                .map(|(_, t)| *t)
                .unwrap();
            let totem_pos = ground(gods(&mut app).world.totems[d_idx].pos) + Vec3::Y * 0.55;
            assert_eq!(dh[rank].2, Visibility::Inherited);
            assert!(dh[rank].1.translation.distance(throne_tf.translation) < 1e-4);
            assert_eq!(tr[rank].2, Visibility::Inherited);
            assert!(tr[rank].1.distance(totem_pos) < 1e-4);
        }

        gods(&mut app).world.mortals[2].score = 0;
        gods(&mut app).world.deities[0].score = -10;
        gods(&mut app).world.deities[3].score = 0;
        app.update();
        let mh = mortal_halos(&mut app);
        let dh = deity_halos(&mut app);
        let tr = totem_rings(&mut app);
        assert_eq!(mh[0].2, Visibility::Inherited);
        assert_eq!(mh[1].2, Visibility::Inherited);
        assert_eq!(mh[2].2, Visibility::Hidden);
        assert_eq!(dh[0].2, Visibility::Inherited);
        assert_eq!(dh[1].2, Visibility::Hidden);
        assert_eq!(dh[2].2, Visibility::Hidden);
        assert_eq!(tr[0].2, Visibility::Inherited);
        assert_eq!(tr[1].2, Visibility::Hidden);
        assert_eq!(tr[2].2, Visibility::Hidden);
    }

    #[test]
    fn the_camera_frames_active_leader_halos_waterfalls_and_hud() {
        let centre = WORLD_SIZE / 2.0;
        let viewports = [
            (16.0 / 9.0, Vec2::new(1280.0, 720.0), true),
            (4.0 / 3.0, Vec2::new(960.0, 720.0), false),
            (4.0 / 3.0, Vec2::new(1280.0, 960.0), false),
        ];

        for &(aspect, vp, is_widescreen) in &viewports {
            let (view_from_world, persp) = lens(aspect);

            for deg in (0..360).step_by(5) {
                let (s, c) = ops::sin_cos((deg as f32).to_radians());
                let dir = Vec2::new(c, s);
                for y in [-56.0_f32, 0.0] {
                    let spot = ground(centre + dir * ARENA_RADIUS) + Vec3::Y * y;
                    let (ndc, _, depth) = project_pixel(&view_from_world, &persp, vp, spot);
                    assert!(depth > persp.near && depth < persp.far);
                    assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0);
                }
            }

            for deg in WATERFALL_DEGS {
                let (s, c) = ops::sin_cos(deg.to_radians());
                let dir = Vec2::new(c, s);
                let tang = Vec2::new(-s, c);
                for side in [-4.5_f32, 0.0, 4.5] {
                    for y in [-52.0_f32, -26.0, -1.8] {
                        let spot = ground(centre + dir * 240.2 + tang * side) + Vec3::Y * y;
                        let (ndc, px, _) = project_pixel(&view_from_world, &persp, vp, spot);
                        assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0);
                        if is_widescreen {
                            assert!(
                                !(px.x >= vp.x - 390.0 && px.y >= vp.y - 160.0),
                                "waterfall {deg} entered 16:9 controls box at {px:?}"
                            );
                        }
                    }
                }
            }
        }

        let mut app = test_app();
        app.update();
        let gold_pip_tips: Vec<Vec3> = app
            .world_mut()
            .query_filtered::<&Transform, With<GoldHaloPip>>()
            .iter(app.world())
            .map(|t| t.translation + (t.rotation * Vec3::Y) * 2.75)
            .collect();
        assert_eq!(gold_pip_tips.len(), 8);
        for tip in &gold_pip_tips {
            assert!((tip.length() - HALO_OUTER_RADIUS).abs() < 1e-4);
        }

        for n in [2_usize, 3, 8, 16, 32, 40, 224] {
            adopt_counts(&mut app, 4, n);
            app.update();

            let mut max_back_totem_top_py_720 = f32::INFINITY;
            for &(aspect, vp, is_widescreen) in &viewports {
                let (view_from_world, persp) = lens(aspect);
                for d in 0..n {
                    let (_, radial, _) = totem_axes(d, n);
                    let totem_center = centre + radial * TOTEM_RING_RADIUS;
                    let (_, top_px, _) = project_pixel(
                        &view_from_world,
                        &persp,
                        vp,
                        ground(totem_center) + Vec3::Y * 30.5,
                    );
                    if is_widescreen {
                        max_back_totem_top_py_720 = max_back_totem_top_py_720.min(top_px.y);
                    }
                    for ring_deg in (0..360).step_by(30) {
                        let (rs, rc) = ops::sin_cos((ring_deg as f32).to_radians());
                        let ring_pt = ground(
                            totem_center + Vec2::new(rc, rs) * (TOTEM_RADIUS + MORTAL_RADIUS),
                        );
                        let (ndc, px, _) = project_pixel(&view_from_world, &persp, vp, ring_pt);
                        assert!(ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0);
                        if is_widescreen {
                            assert!(
                                !(px.x >= vp.x - 390.0 && px.y >= vp.y - 160.0),
                                "totem ring n={n} d={d} entered 16:9 controls box at {px:?}"
                            );
                        }
                    }
                }
            }

            for slot in 0..n {
                {
                    let world = &mut gods(&mut app).world;
                    for d in &mut world.deities {
                        d.score = 0;
                    }
                    world.deities[slot].score = 100;
                    let phase_target = FRAC_PI_2 - slot as f32 * 0.9;
                    let tick_peak = ((phase_target.rem_euclid(TAU)) / 0.045).round() as u32;
                    world.tick = tick_peak;
                }
                app.update();

                let (halo_tf, halo_vis) = app
                    .world_mut()
                    .query::<(&DeityTopHalo, &Transform, &Visibility)>()
                    .iter(app.world())
                    .find(|(h, _, _)| h.0 == 0)
                    .map(|(_, t, v)| (*t, *v))
                    .unwrap();
                assert_eq!(halo_vis, Visibility::Inherited);

                let ranks = pantheon_ranks(n);
                let (base_pos, _, pod_scale) = pantheon_throne_pose(ranks[slot], n);
                let peak_center = base_pos + Vec3::Y * THRONE_BOB_AMP;

                for &(aspect, vp, is_widescreen) in &viewports {
                    let (view_from_world, persp) = lens(aspect);
                    for &local_tip in &gold_pip_tips {
                        for center in [halo_tf.translation, peak_center] {
                            let world_pt = center + local_tip * pod_scale;
                            let (ndc, px, _) =
                                project_pixel(&view_from_world, &persp, vp, world_pt);
                            assert!(
                                ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0,
                                "halo out of frame n={n} slot={slot}: ndc={ndc:?}"
                            );
                            assert!(
                                !(px.x < 360.0 && px.y < 102.0),
                                "halo entered top-left 6-line HUD n={n} slot={slot} vp={vp:?}: px={px:?}"
                            );
                        }
                    }
                    if is_widescreen {
                        let pod_bottom = base_pos + Vec3::Y * (-THRONE_BOB_AMP - 24.0 * pod_scale);
                        let (_, pod_px, _) =
                            project_pixel(&view_from_world, &persp, vp, pod_bottom);
                        assert!(
                            pod_px.y < max_back_totem_top_py_720,
                            "pod bottom {pod_px:?} overlapped back totem {max_back_totem_top_py_720}"
                        );
                    }
                }
            }
        }

        let sky_domes = app
            .world_mut()
            .query_filtered::<Entity, With<crate::gods::sky::SkyDome>>()
            .iter(app.world())
            .count();
        let citadels = app
            .world_mut()
            .query_filtered::<Entity, With<crate::gods::sky::CelestialCitadel>>()
            .iter(app.world())
            .count();
        assert_eq!(sky_domes, 1);
        assert_eq!(citadels, 1);

        let clouds: Vec<Transform> = app
            .world_mut()
            .query_filtered::<&Transform, With<crate::gods::sky::Cloud>>()
            .iter(app.world())
            .copied()
            .collect();
        assert!(clouds.len() >= 180);
        let mut sub_island_puffs = 0;
        let mut horizon_puffs = 0;
        for cloud in clouds {
            let reach = cloud.scale.max_element();
            assert!(EYE.distance(cloud.translation) + reach < FAR);
            assert!(crate::gods::sky::cloud_puff_is_sightline_safe(
                EYE,
                FAR,
                cloud.translation,
                reach
            ));
            if cloud.translation.y + reach < -150.0 {
                sub_island_puffs += 1;
            }
            if cloud.translation.z + reach < -620.0 {
                horizon_puffs += 1;
            }
        }
        assert!(sub_island_puffs >= 60);
        assert!(horizon_puffs >= 100);
    }

    #[test]
    fn the_light_casts_shadows_across_archipelago_and_pantheon() {
        let mut app = test_app();
        app.update();
        let all_lights: Vec<(DirectionalLight, CascadeShadowConfig)> = app
            .world_mut()
            .query::<(&DirectionalLight, &CascadeShadowConfig)>()
            .iter(app.world())
            .map(|(l, c)| (*l, c.clone()))
            .collect();
        let shadow_lights: Vec<_> = all_lights
            .iter()
            .filter(|(l, _)| l.shadow_maps_enabled)
            .collect();
        let fill_lights: Vec<_> = all_lights
            .iter()
            .filter(|(l, _)| !l.shadow_maps_enabled)
            .collect();
        assert_eq!(shadow_lights.len(), 1);
        assert_eq!(fill_lights.len(), 1);
        let (light, cascades) = shadow_lights[0];
        assert!(light.shadow_maps_enabled);
        assert_eq!(cascades.bounds.len(), 2);
        assert!(cascades.bounds.is_sorted());

        let (view_from_world, _) = lens(16.0 / 9.0);
        let centre = WORLD_SIZE / 2.0;
        let mut spots = Vec::new();
        for deg in (0..360).step_by(10) {
            let (s, c) = ops::sin_cos((deg as f32).to_radians());
            let rim = ground(centre + Vec2::new(c, s) * ARENA_RADIUS);
            spots.push(rim);
            spots.push(rim + Vec3::Y * -56.0);
        }
        for rank in 0..8 {
            let (pos, _, scale) = pantheon_throne_pose(rank, 8);
            spots.push(pos + Vec3::Y * (THRONE_BOB_AMP + HALO_OUTER_RADIUS * scale));
            spots.push(pos - Vec3::Y * (THRONE_BOB_AMP + HALO_OUTER_RADIUS * scale));
        }

        let depths: Vec<f32> = spots
            .into_iter()
            .map(|p| -view_from_world.transform_point3(p).z)
            .collect();
        let nearest = depths.iter().copied().fold(f32::INFINITY, f32::min);
        let farthest = depths.iter().copied().fold(0.0_f32, f32::max);
        assert!(cascades.minimum_distance < nearest);
        assert!(cascades.minimum_distance > nearest / 2.0);
        assert!(*cascades.bounds.last().unwrap() > farthest);
    }

    fn mesh_triangles(mesh: &Mesh) -> Vec<([Vec3; 3], [Vec3; 3])> {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("missing positions");
        };
        let Some(VertexAttributeValues::Float32x3(nrm)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("missing normals");
        };
        assert_eq!(pos.len(), nrm.len());
        let tri_indices: Vec<[usize; 3]> = match mesh.indices() {
            Some(indices) => {
                let flat: Vec<usize> = indices.iter().collect();
                let (tris, rem) = flat.as_chunks::<3>();
                assert!(rem.is_empty());
                tris.to_vec()
            }
            None => {
                let seq: Vec<usize> = (0..pos.len()).collect();
                let (tris, rem) = seq.as_chunks::<3>();
                assert!(rem.is_empty());
                tris.to_vec()
            }
        };
        tri_indices
            .into_iter()
            .map(|[i0, i1, i2]| {
                (
                    [
                        Vec3::from_array(pos[i0]),
                        Vec3::from_array(pos[i1]),
                        Vec3::from_array(pos[i2]),
                    ],
                    [
                        Vec3::from_array(nrm[i0]),
                        Vec3::from_array(nrm[i1]),
                        Vec3::from_array(nrm[i2]),
                    ],
                )
            })
            .collect()
    }

    #[test]
    fn procedural_meshes_wind_and_point_normals_outward() {
        let major_r = 7.8_f32;
        let crescent = crescent_moon_mesh(major_r, 1.35, 2.05, 16, 6);
        let crescent_tris = mesh_triangles(&crescent);
        assert_eq!(crescent_tris.len(), 16 * 6 * 2);
        let arc_center = |p: Vec3| -> Vec3 {
            let theta = ops::atan2(p.x, -p.y);
            let (sin_t, cos_t) = ops::sin_cos(theta);
            Vec3::new(major_r * sin_t, -major_r * cos_t, 0.0)
        };
        for (idx, (pts, nrms)) in crescent_tris.iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate crescent tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let outward = centroid - arc_center(centroid);
            assert!(
                geom_n.dot(outward) > 0.0,
                "crescent tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for (v, (&pt, &nrm)) in pts.iter().zip(nrms.iter()).enumerate() {
                let v_outward = pt - arc_center(pt);
                assert!(
                    nrm.dot(outward) > 0.0 && nrm.dot(v_outward) > 0.0,
                    "crescent tri {idx} vertex {v} inward normal: nrm={nrm:?}"
                );
                assert!(
                    geom_n.dot(nrm) > 0.0,
                    "crescent tri {idx} vertex {v} normal opposes winding"
                );
            }
        }

        let frustum = open_frustum_mesh(
            BLESS_CONE_TOP_RADIUS,
            BLESS_RADIUS,
            BLESS_CONE_HEIGHT,
            28,
            18,
        );
        let frustum_tris = mesh_triangles(&frustum);
        assert_eq!(frustum_tris.len(), 28 * 18 * 2);
        for (idx, (pts, nrms)) in frustum_tris.iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate frustum tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let radial = Vec3::new(centroid.x, 0.0, centroid.z);
            assert!(
                geom_n.dot(radial) > 0.0 && geom_n.y > 0.0,
                "frustum tri {idx} inward winding: geom_n={geom_n:?} radial={radial:?}"
            );
            for (v, (&pt, &nrm)) in pts.iter().zip(nrms.iter()).enumerate() {
                let v_radial = Vec3::new(pt.x, 0.0, pt.z);
                assert!(
                    nrm.dot(v_radial) > 0.0 && nrm.y > 0.0,
                    "frustum tri {idx} vertex {v} inward normal: nrm={nrm:?}"
                );
                assert!(
                    geom_n.dot(nrm) > 0.0,
                    "frustum tri {idx} vertex {v} normal opposes winding"
                );
            }
        }

        let octa = octahedron_mesh();
        let octa_tris = mesh_triangles(&octa);
        assert_eq!(octa_tris.len(), 8);
        for (pts, nrms) in &octa_tris {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            assert!(geom_n.dot(centroid) > 0.0);
            for nrm in nrms {
                assert!(nrm.dot(centroid) > 0.0 && geom_n.dot(*nrm) > 0.0);
            }
        }

        let prism = annular_prism_mesh(10.0, 14.0, 2.0, -1.0, 16);
        let prism_tris = mesh_triangles(&prism);
        assert_eq!(prism_tris.len(), 16 * 8);
        for (pts, nrms) in &prism_tris {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let dir = Vec2::new(centroid.x, centroid.z).normalize();
            let core = Vec3::new(12.0 * dir.x, 0.5, 12.0 * dir.y);
            let outward = centroid - core;
            assert!(geom_n.dot(outward) > 0.0);
            for nrm in nrms {
                assert!(nrm.dot(outward) > 0.0 && geom_n.dot(*nrm) > 0.0);
            }
        }

        let cliff = crate::gods::environment::sculpted_island_cliff_mesh(&WATERFALL_DEGS);
        for (idx, (pts, nrms)) in mesh_triangles(&cliff).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate cliff tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let spine = Vec3::new(0.0, centroid.y.clamp(-52.0, -1.0), 0.0);
            let outward = centroid - spine;
            assert!(
                geom_n.dot(outward) > 0.0,
                "cliff tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
            }
        }

        let islet = crate::gods::environment::sub_islet_crag_mesh(1.2);
        for (idx, (pts, nrms)) in mesh_triangles(&islet).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate islet tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let spine = Vec3::new(0.0, centroid.y.clamp(-5.2, 0.0), 0.0);
            let outward = centroid - spine;
            assert!(
                geom_n.dot(outward) > 0.0,
                "islet tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
            }
        }

        let bridge = arched_stone_bridge_mesh(16.0);
        for (idx, (pts, nrms)) in mesh_triangles(&bridge).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate bridge tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let mid_y = 0.5
                * (bridge_arch_y(126.0 + centroid.z)
                    + if centroid.z.abs() >= 13.4 {
                        -3.2
                    } else {
                        -1.55 + 3.05 * (1.0 - (centroid.z / 13.4).powi(2))
                    });
            let core = Vec3::new(0.0, mid_y, centroid.z.clamp(-16.0, 16.0));
            let outward = centroid - core;
            assert!(
                geom_n.dot(outward) > 0.0,
                "bridge tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0);
            }
        }

        let curtain = crate::gods::water::waterfall_curtain_mesh(9.4, 12.6, 50.5, 4.2, 16, 22);
        for (idx, (pts, nrms)) in mesh_triangles(&curtain).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate curtain tri {idx}");
            assert!(geom_n.z > 0.0, "curtain tri {idx} faces backward");
            for nrm in nrms {
                assert!(nrm.z > 0.0 && geom_n.dot(*nrm) > 0.0);
            }
        }

        let spray = crate::gods::water::waterfall_spray_sheet_mesh(20.5, 15.5, 3.6, 14, 10);
        for (idx, (pts, nrms)) in mesh_triangles(&spray).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate spray sheet tri {idx}");
            assert!(geom_n.z > 0.0, "spray sheet tri {idx} faces backward");
            for nrm in nrms {
                assert!(nrm.z > 0.0 && geom_n.dot(*nrm) > 0.0);
            }
        }

        for crystalline in [false, true] {
            let head = crate::gods::pantheon::sculpted_bust_head_mesh(crystalline);
            for (idx, (pts, nrms)) in mesh_triangles(&head).iter().enumerate() {
                let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
                assert!(geom_n.length() > 1e-6, "degenerate bust head tri {idx}");
                let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
                let spine = Vec3::new(0.0, centroid.y.clamp(-9.6, 10.9), 0.2);
                let outward = centroid - spine;
                assert!(
                    geom_n.dot(outward) > 0.0,
                    "bust head tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
                );
                for nrm in nrms {
                    assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
                }
            }
        }

        for side_sign in [-1.0_f32, 1.0] {
            let horn =
                crate::gods::pantheon::curved_horn_mesh(side_sign, 3.2, 0.35, 13.5, 13.2, 4.2);
            for (idx, (pts, nrms)) in mesh_triangles(&horn).iter().enumerate() {
                let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
                assert!(geom_n.length() > 1e-6, "degenerate horn tri {idx}");
                let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
                let mut best_spine = Vec3::ZERO;
                let mut best_d2 = f32::INFINITY;
                for s in 0..=40 {
                    let t = s as f32 / 40.0;
                    let sp = Vec3::new(
                        side_sign * (13.5 * (0.72 * t + 0.28 * t * t) - 2.4 * t.powi(3)),
                        13.2 * (0.35 * t + 0.85 * t * t - 0.20 * t.powi(3)),
                        4.2 * (t * (1.25 - 0.35 * t)),
                    );
                    let d2 = centroid.distance_squared(sp);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        best_spine = sp;
                    }
                }
                let outward = centroid - best_spine;
                assert!(
                    geom_n.dot(outward) > 0.0,
                    "horn tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
                );
                for nrm in nrms {
                    assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
                }
            }
        }

        let banner = crate::gods::pantheon::heraldic_banner_mesh(14.2, 13.2, 5.2, 1.35);
        for (idx, (pts, nrms)) in mesh_triangles(&banner).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate banner tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let core = Vec3::new(0.0, -7.5, 0.0);
            let outward = centroid - core;
            assert!(
                geom_n.dot(outward) > 0.0,
                "banner tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
            }
        }

        let hood = crate::gods::mortals::sculpted_pilgrim_hood_mesh();
        for (idx, (pts, nrms)) in mesh_triangles(&hood).iter().enumerate() {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-6, "degenerate hood tri {idx}");
            let centroid = (pts[0] + pts[1] + pts[2]) / 3.0;
            let yc = centroid.y.clamp(0.0, 6.1);
            let spine = Vec3::new(0.0, yc, 0.25 * yc);
            let outward = centroid - spine;
            assert!(
                geom_n.dot(outward) > 0.0,
                "hood tri {idx} inward winding: geom_n={geom_n:?} outward={outward:?}"
            );
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0 && nrm.dot(outward) > 0.0);
            }
        }

        let (viaduct_m, viaduct_g) = crate::gods::environment::pantheon_sky_bridge_meshes(8);
        for (idx, (pts, nrms)) in mesh_triangles(&viaduct_m)
            .iter()
            .chain(mesh_triangles(&viaduct_g).iter())
            .enumerate()
        {
            let geom_n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
            assert!(geom_n.length() > 1e-5, "degenerate viaduct tri {idx}");
            for nrm in nrms {
                assert!(geom_n.dot(*nrm) > 0.0);
            }
        }
    }

    fn written_since(path: &Path, start: SystemTime) -> bool {
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0 && m.modified().is_ok_and(|at| at >= start))
    }

    #[derive(Resource, Default)]
    struct ShowcaseCaptures(u32);

    fn mark_showcase_capture(_: On<ScreenshotCaptured>, mut count: ResMut<ShowcaseCaptures>) {
        count.0 += 1;
    }

    struct OffscreenRig {
        app: App,
        camera_id: Entity,
        default_transform: Transform,
        default_projection: PerspectiveProjection,
        target: RenderTarget,
    }

    fn offscreen_rig() -> OffscreenRig {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: "resources".into(),
                    ..default()
                })
                .disable::<bevy::winit::WinitPlugin>(),
        );
        app.insert_resource(Game::<Archipelago>::start(&[48, 8], WORLD_SIZE, 7));
        app.init_resource::<ShowcaseCaptures>();
        plugin(&mut app);

        while app.plugins_state() == PluginsState::Adding {
            std::thread::sleep(Duration::from_millis(5));
        }
        app.finish();
        app.cleanup();

        let target = {
            let mut image =
                Image::new_target_texture(2560, 1440, TextureFormat::Rgba8UnormSrgb, None);
            image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
            RenderTarget::Image(ImageRenderTarget {
                handle,
                scale_factor: 2.0,
            })
        };
        let camera_id = app.world_mut().spawn_empty().id();
        {
            let target_clone = target.clone();
            let mut cmds = app.world_mut().commands();
            let mut cam = cmds.entity(camera_id);
            camera(&mut cam);
            cam.insert(target_clone);
            app.world_mut().flush();
        }
        let default_transform = *app.world().get::<Transform>(camera_id).unwrap();
        let Some(Projection::Perspective(default_projection)) =
            app.world().get::<Projection>(camera_id).cloned()
        else {
            panic!("camera has no perspective projection");
        };

        OffscreenRig {
            app,
            camera_id,
            default_transform,
            default_projection,
            target,
        }
    }

    fn apply_rig_camera(rig: &mut OffscreenRig, custom_lens: Option<(Vec3, Vec3, f32)>) {
        let (transform, projection) = match custom_lens {
            Some((eye, aim, fov)) => (
                Transform::from_translation(eye).looking_at(aim, Vec3::Y),
                Projection::from(PerspectiveProjection {
                    fov,
                    ..rig.default_projection.clone()
                }),
            ),
            None => (
                rig.default_transform,
                Projection::from(rig.default_projection.clone()),
            ),
        };
        rig.app
            .world_mut()
            .entity_mut(rig.camera_id)
            .insert((transform, projection));
    }

    fn capture_rig_png(rig: &mut OffscreenRig, path: PathBuf) {
        for _ in 0..12 {
            rig.app.update();
        }

        let _ = std::fs::remove_file(&path);
        let started = SystemTime::now();
        let before_captures = rig.app.world().resource::<ShowcaseCaptures>().0;
        rig.app
            .world_mut()
            .commands()
            .spawn(Screenshot(rig.target.clone()))
            .observe(save_to_disk(path.clone()))
            .observe(mark_showcase_capture);
        rig.app.world_mut().flush();

        let deadline = Instant::now() + Duration::from_secs(15);
        let mut done = false;
        while Instant::now() < deadline {
            rig.app.update();
            let captured = rig.app.world().resource::<ShowcaseCaptures>().0 > before_captures;
            if captured && written_since(&path, started) {
                done = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(done, "timed out capturing {}", path.display());
    }

    fn heading_toward(from: Vec2, to: Vec2) -> f32 {
        let delta = to - from;
        ops::atan2(delta.x, delta.y)
    }

    fn stage_mortal(
        world: &mut Archipelago,
        idx: usize,
        pos: Vec2,
        toward: Vec2,
        speed: f32,
        carrying: Option<FruitOrigin>,
    ) {
        let m = &mut world.mortals[idx];
        m.pos = pos;
        m.heading = heading_toward(pos, toward);
        m.speed = speed;
        m.carrying = carrying;
        m.blessed_ticks = 0;
        m.dash_ticks = 0;
        m.dash_cooldown = 0;
        m.stun_ticks = 0;
    }

    fn polar_dir(deg: f32) -> Vec2 {
        let (s, c) = ops::sin_cos(deg.to_radians());
        Vec2::new(c, s)
    }

    #[test]
    #[ignore = "renders deterministic miracle showcase PNGs offscreen; run with --ignored"]
    fn gods_miracle_showcase_shots() {
        let mut rig = offscreen_rig();
        let dir = PathBuf::from("tmp/gods-showcase");
        std::fs::create_dir_all(&dir).unwrap();
        let centre = WORLD_SIZE / 2.0;
        let (_, radial0, tangent0) = totem_axes(0, 8);
        let (_, radial4, _) = totem_axes(4, 8);
        let (_, radial6, _) = totem_axes(6, 8);

        let scenes: [(&str, u32); 3] = [
            ("blessing.png", 140),
            ("smite-telegraph.png", 210),
            ("smite-bolt.png", 224),
        ];

        for (idx, (filename, frozen_tick)) in scenes.into_iter().enumerate() {
            {
                let world = &mut gods(&mut rig.app).world;
                world.tick = frozen_tick;
                world.deities[4].score = 260;
                world.deities[3].score = 190;
                world.deities[7].score = 140;
                world.mortals[0].score = 180;
                world.mortals[1].score = 130;
                world.mortals[2].score = 95;

                world.mortals[0].pos = centre + Vec2::new(-24.0, -34.0);
                world.mortals[0].heading = 1.1;
                world.mortals[0].carrying = Some(FruitOrigin::Blessed(4));
                world.mortals[0].blessed_ticks = 60;
                world.mortals[1].pos = centre + Vec2::new(14.0, -40.0);
                world.mortals[1].heading = 0.85;
                world.mortals[1].carrying = Some(FruitOrigin::Wild);
                world.mortals[2].pos = centre + radial0 * 126.0;
                world.mortals[2].heading = 1.57;
                world.mortals[2].carrying = Some(FruitOrigin::Blessed(0));
                world.totems[7].last_sacrifice_at = Some(frozen_tick - 8);
                world.deities[0].cursor = centre + radial0 * 99.0 + tangent0 * 15.99;

                match idx {
                    0 => {
                        world.blessings = vec![
                            BlessingBeam {
                                pos: centre + radial4 * 72.0,
                                deity: 4,
                                remaining: BLESS_BEAM_TICKS - 6,
                            },
                            BlessingBeam {
                                pos: centre + Vec2::new(34.0, 26.0),
                                deity: 0,
                                remaining: 24,
                            },
                        ];
                        world.fruits.push(Fruit {
                            pos: centre + radial4 * 72.0,
                            origin: FruitOrigin::Blessed(4),
                            spawned_at: frozen_tick - 6,
                            expires_in: Some(380),
                        });
                        world.fruits.push(Fruit {
                            pos: centre + Vec2::new(34.0, 26.0),
                            origin: FruitOrigin::Blessed(0),
                            spawned_at: frozen_tick - 12,
                            expires_in: Some(360),
                        });
                        world.smites.clear();
                    }
                    1 => {
                        world.blessings = vec![BlessingBeam {
                            pos: centre + radial4 * 78.0,
                            deity: 4,
                            remaining: 20,
                        }];
                        world.smites = vec![
                            SmiteStrike {
                                pos: centre + radial0 * 72.0,
                                deity: 3,
                                telegraph_left: 11,
                                flash_left: SMITE_FLASH_TICKS,
                                initial_targets: vec![0, 1],
                            },
                            SmiteStrike {
                                pos: centre + radial6 * 48.0,
                                deity: 3,
                                telegraph_left: 6,
                                flash_left: SMITE_FLASH_TICKS,
                                initial_targets: vec![0],
                            },
                        ];
                        for dash_idx in [0_usize, 1, 2] {
                            world.mortals[dash_idx].dash_ticks = 10;
                            world.mortals[dash_idx].dash_cooldown = 55;
                            world.mortals[dash_idx].stun_ticks = 0;
                        }
                    }
                    _ => {
                        world.blessings.clear();
                        world.smites = vec![
                            SmiteStrike {
                                pos: centre + radial0 * 72.0,
                                deity: 3,
                                telegraph_left: 0,
                                flash_left: 9,
                                initial_targets: vec![],
                            },
                            SmiteStrike {
                                pos: centre + radial6 * 42.0,
                                deity: 3,
                                telegraph_left: 0,
                                flash_left: 12,
                                initial_targets: vec![],
                            },
                        ];
                        for stun_idx in [3_usize, 4, 5] {
                            world.mortals[stun_idx].pos = centre
                                + radial6 * 42.0
                                + Vec2::new(stun_idx as f32 * 8.0 - 28.0, 8.0);
                            world.mortals[stun_idx].dash_ticks = 0;
                            world.mortals[stun_idx].stun_ticks = 28;
                        }
                    }
                }
            }

            let path = dir.join(filename);
            capture_rig_png(&mut rig, path);
        }
    }

    #[test]
    #[ignore = "renders deterministic 5-shot visual benchmark PNGs offscreen; run with --ignored"]
    fn gods_visual_benchmark() {
        let mut rig = offscreen_rig();
        let dir = std::env::var_os("GODS_BENCH_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("tmp/gods-bench"));
        std::fs::create_dir_all(&dir).unwrap();

        let centre = WORLD_SIZE / 2.0;
        let radials: [Vec2; 8] = std::array::from_fn(|d| totem_axes(d, 8).1);
        let tangents: [Vec2; 8] = std::array::from_fn(|d| totem_axes(d, 8).2);
        let pantheon_lens = Some((
            Vec3::new(0.0, 258.0, 580.0),
            Vec3::new(0.0, 96.0, -250.0),
            24.5_f32.to_radians(),
        ));
        let plaza_shrine_lens = Some((
            Vec3::new(-118.0, 236.0, 545.0),
            Vec3::new(4.0, -4.0, 74.0),
            26.5_f32.to_radians(),
        ));

        type BenchmarkShot = (&'static str, u32, Option<(Vec3, Vec3, f32)>);
        let shots: [BenchmarkShot; 5] = [
            ("01-hero-archipelago.png", 164, None),
            ("02-blessing-miracle.png", 140, None),
            ("03-smite-strike.png", 224, None),
            ("04-pantheon-closeup.png", 180, pantheon_lens),
            ("05-plaza-shrine-closeup.png", 196, plaza_shrine_lens),
        ];

        for (shot_idx, (filename, frozen_tick, lens_override)) in shots.into_iter().enumerate() {
            apply_rig_camera(&mut rig, lens_override);
            {
                let mut world = Archipelago::new(48, 8, 7);
                let totem_spots: [Vec2; 8] = std::array::from_fn(|d| world.totems[d].pos);
                world.tick = frozen_tick;
                for (d, mana) in [92.0, 68.0, 84.0, 58.0, 88.0, 74.0, 96.0, 64.0]
                    .into_iter()
                    .enumerate()
                {
                    world.deities[d].mana = mana;
                    world.deities[d].cursor = centre + radials[d] * 86.0 + tangents[d] * 14.0;
                }

                match shot_idx {
                    0 => {
                        world.deities[6].score = 320;
                        world.deities[3].score = 245;
                        world.deities[7].score = 185;
                        world.mortals[0].score = 210;
                        world.mortals[1].score = 160;
                        world.mortals[2].score = 120;

                        let beam_a = centre + Vec2::new(-52.0, 26.0);
                        let beam_b = centre + Vec2::new(8.0, 54.0);
                        let beam_c = centre + Vec2::new(56.0, -14.0);
                        world.blessings = vec![
                            BlessingBeam {
                                pos: beam_a,
                                deity: 4,
                                remaining: BLESS_BEAM_TICKS - 5,
                            },
                            BlessingBeam {
                                pos: beam_b,
                                deity: 2,
                                remaining: 25,
                            },
                            BlessingBeam {
                                pos: beam_c,
                                deity: 0,
                                remaining: 19,
                            },
                        ];
                        for (pos, deity, age) in [
                            (beam_a + Vec2::new(9.0, -7.0), 4, 5),
                            (beam_a + Vec2::new(-11.0, 8.0), 4, 12),
                            (beam_b + Vec2::new(-8.0, -9.0), 2, 9),
                            (beam_c + Vec2::new(-10.0, 7.0), 0, 14),
                            (centre + Vec2::new(-8.0, -34.0), 6, 18),
                            (centre + Vec2::new(28.0, -44.0), 7, 11),
                        ] {
                            world.fruits.push(Fruit {
                                pos,
                                origin: FruitOrigin::Blessed(deity),
                                spawned_at: frozen_tick - age,
                                expires_in: Some(360),
                            });
                        }

                        let smite_pos = centre + Vec2::new(-54.0, -52.0);
                        world.smites = vec![SmiteStrike {
                            pos: smite_pos,
                            deity: 3,
                            telegraph_left: 11,
                            flash_left: SMITE_FLASH_TICKS,
                            initial_targets: vec![3, 4, 5],
                        }];

                        stage_mortal(
                            &mut world,
                            0,
                            centre + radials[6] * 124.0,
                            totem_spots[6],
                            MORTAL_SPEED * 1.25,
                            Some(FruitOrigin::Blessed(6)),
                        );
                        world.mortals[0].blessed_ticks = 70;

                        stage_mortal(
                            &mut world,
                            1,
                            centre + Vec2::new(16.0, -24.0),
                            totem_spots[7],
                            MORTAL_SPEED * 1.25,
                            Some(FruitOrigin::Blessed(0)),
                        );
                        world.mortals[1].blessed_ticks = 55;

                        stage_mortal(
                            &mut world,
                            2,
                            centre + radials[4] * 126.0,
                            totem_spots[4],
                            MORTAL_SPEED,
                            Some(FruitOrigin::Wild),
                        );

                        for (idx, offset, carry) in [
                            (3, Vec2::new(-26.0, -18.0), Some(FruitOrigin::Blessed(4))),
                            (4, Vec2::new(24.0, -20.0), Some(FruitOrigin::Wild)),
                            (5, Vec2::new(16.0, 26.0), None),
                        ] {
                            let pos = smite_pos + offset;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                pos + offset,
                                MORTAL_SPEED * 2.25,
                                carry,
                            );
                            world.mortals[idx].dash_ticks = 11;
                            world.mortals[idx].dash_cooldown = 55;
                        }

                        for (idx, bridge_d, r, side_off, carry, blessed) in [
                            (6, 0, 125.0, -5.0, Some(FruitOrigin::Blessed(0)), 60),
                            (7, 0, 162.0, 4.0, Some(FruitOrigin::Wild), 0),
                            (8, 7, 122.0, 4.0, Some(FruitOrigin::Blessed(7)), 50),
                            (9, 7, 156.0, -4.0, Some(FruitOrigin::Blessed(0)), 40),
                            (10, 5, 128.0, -3.5, Some(FruitOrigin::Wild), 0),
                            (11, 2, 126.0, 3.0, Some(FruitOrigin::Blessed(2)), 45),
                            (12, 1, 124.0, -3.0, Some(FruitOrigin::Wild), 0),
                            (13, 6, 168.0, 6.0, Some(FruitOrigin::Blessed(6)), 35),
                        ] {
                            let pos =
                                centre + radials[bridge_d] * r + tangents[bridge_d] * side_off;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                totem_spots[bridge_d],
                                MORTAL_SPEED,
                                carry,
                            );
                            world.mortals[idx].blessed_ticks = blessed;
                        }

                        for (idx, deg, carry) in [
                            (14, 292.0, Some(FruitOrigin::Wild)),
                            (15, 22.5, Some(FruitOrigin::Blessed(1))),
                        ] {
                            let dir = polar_dir(deg);
                            let pos = centre + dir * 126.0;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                centre + dir * 180.0,
                                MORTAL_SPEED * 0.55,
                                carry,
                            );
                        }

                        world.totems[6].last_sacrifice_at = Some(frozen_tick - 7);
                        world.totems[0].last_sacrifice_at = Some(frozen_tick - 14);
                    }
                    1 => {
                        world.deities[0].score = 315;
                        world.deities[6].score = 265;
                        world.deities[4].score = 205;
                        world.mortals[0].score = 195;
                        world.mortals[1].score = 150;
                        world.mortals[2].score = 115;

                        let beam_left = centre + Vec2::new(-58.0, 14.0);
                        let beam_front = centre + Vec2::new(4.0, -40.0);
                        let beam_right = centre + Vec2::new(58.0, 18.0);
                        world.blessings = vec![
                            BlessingBeam {
                                pos: beam_left,
                                deity: 4,
                                remaining: BLESS_BEAM_TICKS - 4,
                            },
                            BlessingBeam {
                                pos: beam_front,
                                deity: 0,
                                remaining: BLESS_BEAM_TICKS - 3,
                            },
                            BlessingBeam {
                                pos: beam_right,
                                deity: 0,
                                remaining: BLESS_BEAM_TICKS - 5,
                            },
                        ];
                        for d in [0_usize, 4, 6] {
                            world.deities[d].bless_cd = BLESS_COOLDOWN - 3;
                        }
                        world.deities[4].cursor = beam_left;
                        world.deities[0].cursor = beam_front;
                        world.deities[6].cursor = beam_right;
                        world.smites.clear();

                        for (pos, deity, age) in [
                            (beam_left + Vec2::new(-10.0, -8.0), 4, 4),
                            (beam_left + Vec2::new(12.0, 9.0), 4, 9),
                            (beam_left + Vec2::new(4.0, -16.0), 4, 15),
                            (beam_front + Vec2::new(-12.0, -6.0), 0, 5),
                            (beam_front + Vec2::new(13.0, -8.0), 0, 10),
                            (beam_front + Vec2::new(0.0, 12.0), 0, 14),
                            (beam_right + Vec2::new(-11.0, -9.0), 0, 7),
                            (beam_right + Vec2::new(10.0, 11.0), 0, 12),
                            (beam_right + Vec2::new(14.0, -12.0), 6, 17),
                            (centre + Vec2::new(-18.0, 24.0), 1, 22),
                            (centre + Vec2::new(24.0, -28.0), 7, 17),
                        ] {
                            world.fruits.push(Fruit {
                                pos,
                                origin: FruitOrigin::Blessed(deity),
                                spawned_at: frozen_tick - age,
                                expires_in: Some(370),
                            });
                        }

                        let trail_specs = [
                            (0, beam_front.lerp(totem_spots[0], 0.34), 0, 0),
                            (1, beam_left.lerp(totem_spots[4], 0.38), 4, 4),
                            (2, beam_right.lerp(totem_spots[0], 0.36), 0, 0),
                            (3, beam_front.lerp(totem_spots[6], 0.56), 6, 0),
                            (4, beam_front.lerp(totem_spots[6], 0.78), 6, 6),
                            (5, beam_left.lerp(totem_spots[4], 0.62), 4, 4),
                            (6, beam_left.lerp(totem_spots[5], 0.52), 5, 4),
                            (7, beam_right.lerp(totem_spots[0], 0.60), 0, 0),
                            (8, beam_right.lerp(totem_spots[7], 0.50), 7, 0),
                            (9, centre + radials[7] * 126.0, 7, 7),
                            (10, centre + radials[5] * 126.0, 5, 6),
                            (11, centre + radials[1] * 124.0, 1, 1),
                        ];
                        for (idx, pos, goal_d, fruit_d) in trail_specs {
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                totem_spots[goal_d],
                                MORTAL_SPEED * 1.25,
                                Some(FruitOrigin::Blessed(fruit_d)),
                            );
                            world.mortals[idx].blessed_ticks = 78;
                        }

                        world.totems[0].last_sacrifice_at = Some(frozen_tick - 6);
                        world.totems[6].last_sacrifice_at = Some(frozen_tick - 12);
                    }
                    2 => {
                        world.deities[3].score = 330;
                        world.deities[6].score = 255;
                        world.deities[5].score = 175;
                        world.mortals[0].score = 185;
                        world.mortals[1].score = 145;
                        world.mortals[8].score = 110;

                        world.blessings.clear();
                        let bolt_pos = centre + Vec2::new(-16.0, -24.0);
                        let tele_pos = centre + Vec2::new(56.0, -20.0);
                        world.deities[3].cursor = bolt_pos;
                        world.deities[6].cursor = tele_pos;
                        world.deities[3].smite_cd = SMITE_COOLDOWN - 2;
                        world.deities[6].smite_cd = SMITE_COOLDOWN - 6;

                        world.smites = vec![
                            SmiteStrike {
                                pos: bolt_pos,
                                deity: 3,
                                telegraph_left: 0,
                                flash_left: SMITE_FLASH_TICKS - 1,
                                initial_targets: vec![],
                            },
                            SmiteStrike {
                                pos: tele_pos,
                                deity: 3,
                                telegraph_left: 11,
                                flash_left: SMITE_FLASH_TICKS,
                                initial_targets: vec![0, 1, 2, 3],
                            },
                        ];

                        for (idx, offset, carry) in [
                            (0, Vec2::new(-28.0, -18.0), Some(FruitOrigin::Blessed(4))),
                            (1, Vec2::new(26.0, -22.0), Some(FruitOrigin::Blessed(2))),
                            (2, Vec2::new(-22.0, 25.0), Some(FruitOrigin::Wild)),
                            (3, Vec2::new(22.0, 24.0), None),
                        ] {
                            let pos = tele_pos + offset;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                pos + offset,
                                MORTAL_SPEED * 2.25,
                                carry,
                            );
                            world.mortals[idx].dash_ticks = 11;
                            world.mortals[idx].dash_cooldown = 58;
                        }

                        for (idx, offset) in [
                            (4, Vec2::new(-18.0, -14.0)),
                            (5, Vec2::new(20.0, -12.0)),
                            (6, Vec2::new(-14.0, 18.0)),
                            (7, Vec2::new(16.0, 19.0)),
                        ] {
                            let pos = bolt_pos + offset;
                            stage_mortal(&mut world, idx, pos, pos + offset, 0.0, None);
                            world.mortals[idx].stun_ticks = 28;
                        }

                        stage_mortal(
                            &mut world,
                            8,
                            centre + radials[6] * 126.0,
                            totem_spots[6],
                            MORTAL_SPEED,
                            Some(FruitOrigin::Blessed(6)),
                        );
                        world.mortals[8].blessed_ticks = 50;
                    }
                    3 => {
                        world.deities[6].score = 340;
                        world.deities[3].score = 260;
                        world.deities[7].score = 195;
                        for (d, mana) in [100.0, 82.0, 66.0, 92.0, 52.0, 78.0, 100.0, 60.0]
                            .into_iter()
                            .enumerate()
                        {
                            world.deities[d].mana = mana;
                            let spread_x = (d as f32 - 3.5) * 28.0;
                            world.deities[d].cursor = centre + Vec2::new(spread_x, -210.0);
                        }
                        world.deities[2].bless_cd = BLESS_COOLDOWN - 4;
                        world.deities[5].smite_cd = SMITE_COOLDOWN - 4;
                        world.blessings.clear();
                        world.smites.clear();
                    }
                    _ => {
                        world.deities[6].score = 330;
                        world.deities[5].score = 250;
                        world.deities[7].score = 190;
                        world.mortals[0].score = 220;
                        world.mortals[1].score = 165;
                        world.mortals[2].score = 125;

                        let mosaic_beam = centre + Vec2::new(12.0, -18.0);
                        let fg_tele = centre + Vec2::new(-48.0, -56.0);
                        let fg_bolt = centre + Vec2::new(56.0, -44.0);
                        world.blessings = vec![BlessingBeam {
                            pos: mosaic_beam,
                            deity: 0,
                            remaining: 26,
                        }];
                        world.smites = vec![
                            SmiteStrike {
                                pos: fg_tele,
                                deity: 3,
                                telegraph_left: 10,
                                flash_left: SMITE_FLASH_TICKS,
                                initial_targets: vec![3, 4],
                            },
                            SmiteStrike {
                                pos: fg_bolt,
                                deity: 3,
                                telegraph_left: 0,
                                flash_left: SMITE_FLASH_TICKS - 1,
                                initial_targets: vec![],
                            },
                        ];

                        for (pos, deity, age) in [
                            (mosaic_beam + Vec2::new(-12.0, -10.0), 0, 7),
                            (mosaic_beam + Vec2::new(14.0, -8.0), 6, 11),
                            (centre + Vec2::new(-18.0, -82.0), 5, 14),
                            (centre + Vec2::new(22.0, -86.0), 7, 9),
                        ] {
                            world.fruits.push(Fruit {
                                pos,
                                origin: FruitOrigin::Blessed(deity),
                                spawned_at: frozen_tick - age,
                                expires_in: Some(360),
                            });
                        }

                        stage_mortal(
                            &mut world,
                            0,
                            centre + radials[6] * 125.0,
                            totem_spots[6],
                            MORTAL_SPEED * 1.25,
                            Some(FruitOrigin::Blessed(6)),
                        );
                        world.mortals[0].blessed_ticks = 72;

                        stage_mortal(
                            &mut world,
                            1,
                            centre + radials[5] * 126.0 + tangents[5] * 3.5,
                            totem_spots[5],
                            MORTAL_SPEED * 1.25,
                            Some(FruitOrigin::Blessed(0)),
                        );
                        world.mortals[1].blessed_ticks = 64;

                        stage_mortal(
                            &mut world,
                            2,
                            centre + Vec2::new(-6.0, -48.0),
                            totem_spots[6],
                            MORTAL_SPEED,
                            Some(FruitOrigin::Wild),
                        );

                        for (idx, offset, carry) in [
                            (3, Vec2::new(-24.0, -16.0), Some(FruitOrigin::Blessed(5))),
                            (4, Vec2::new(18.0, -24.0), Some(FruitOrigin::Wild)),
                            (5, Vec2::new(-16.0, 22.0), None),
                        ] {
                            let pos = fg_tele + offset;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                pos + offset,
                                MORTAL_SPEED * 2.25,
                                carry,
                            );
                            world.mortals[idx].dash_ticks = 11;
                            world.mortals[idx].dash_cooldown = 56;
                        }

                        for (idx, offset) in [
                            (6, Vec2::new(-16.0, -14.0)),
                            (7, Vec2::new(18.0, -12.0)),
                            (8, Vec2::new(6.0, 18.0)),
                        ] {
                            let pos = fg_bolt + offset;
                            stage_mortal(&mut world, idx, pos, pos + offset, 0.0, None);
                            world.mortals[idx].stun_ticks = 28;
                        }

                        for (idx, bridge_d, r, side_off, carry, blessed) in [
                            (9, 6, 162.0, -5.0, Some(FruitOrigin::Wild), 0),
                            (10, 6, 174.0, 7.0, Some(FruitOrigin::Blessed(6)), 55),
                            (11, 7, 124.0, -3.5, Some(FruitOrigin::Blessed(7)), 60),
                            (12, 7, 158.0, 4.5, Some(FruitOrigin::Wild), 0),
                            (13, 5, 160.0, -4.0, Some(FruitOrigin::Blessed(5)), 48),
                            (14, 4, 125.0, -3.0, Some(FruitOrigin::Wild), 0),
                        ] {
                            let pos =
                                centre + radials[bridge_d] * r + tangents[bridge_d] * side_off;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                totem_spots[bridge_d],
                                MORTAL_SPEED,
                                carry,
                            );
                            world.mortals[idx].blessed_ticks = blessed;
                        }

                        for (idx, deg, carry) in [
                            (15, 248.0, Some(FruitOrigin::Wild)),
                            (16, 292.0, Some(FruitOrigin::Blessed(7))),
                        ] {
                            let dir = polar_dir(deg);
                            let pos = centre + dir * 126.0;
                            stage_mortal(
                                &mut world,
                                idx,
                                pos,
                                centre + dir * 182.0,
                                MORTAL_SPEED * 0.55,
                                carry,
                            );
                        }

                        world.totems[6].last_sacrifice_at = Some(frozen_tick - 7);
                        world.totems[5].last_sacrifice_at = Some(frozen_tick - 15);
                    }
                }

                gods(&mut rig.app).world = world;
            }

            let path = dir.join(filename);
            capture_rig_png(&mut rig, path);
        }
    }
}
