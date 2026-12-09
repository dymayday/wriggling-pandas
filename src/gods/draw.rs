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
    ARENA_RADIUS, Archipelago, BLESS_BEAM_TICKS, BLESS_COOLDOWN, BLESS_RADIUS, FruitOrigin,
    MAX_MANA, MORTAL_RADIUS, MORTAL_SPEED, OUTER_RING_INNER, PLAZA_RADIUS, SMITE_COOLDOWN,
    SMITE_FLASH_TICKS, SMITE_RADIUS, SMITE_TELEGRAPH_TICKS, TOTEM_RADIUS, Terrain, bridge_arch_y,
    bridge_half_width, surface_y, terrain_at, totem_axes,
};
use crate::gods::sky::{SkyDomeMaterial, register_sky, spawn_sky_clouds_and_citadel};
use crate::rings::RING_COLORS;
use crate::world::WORLD_SIZE;

const EYE: Vec3 = Vec3::new(0.0, 340.0, 1120.0);
const AIM: Vec3 = Vec3::new(0.0, 44.0, -32.0);
const FIELD_OF_VIEW: f32 = 20.6_f32.to_radians();
const FAR: f32 = 6800.0;

const SKY: Color = Color::srgb_u8(82, 156, 236);
const AMBIENT: f32 = 640.0;
const SUNLIGHT: f32 = 8800.0;
const SKY_BOUNCE_LIGHT: f32 = 2500.0;
const LIGHT_WAY: Vec3 = Vec3::new(0.58, -0.72, -0.38);
const FILL_LIGHT_WAY: Vec3 = Vec3::new(-0.62, -0.22, 0.75);

const SHADOW_MIN_DISTANCE: f32 = 620.0;
const SHADOW_FIRST_BOUND: f32 = 1180.0;
const SHADOW_MAX_DISTANCE: f32 = 1620.0;

const HALO_OUTER_RADIUS: f32 = 40.0;
const THRONE_BOB_AMP: f32 = 2.2;
const THRONE_PEDESTAL_BOTTOM: f32 = -23.5;

const RIM_KERB_TOP: f32 = 0.32;
const RIM_KERB_BOTTOM: f32 = -0.16;
const BRIDGE_KERB_HEIGHT: f32 = 0.35;
const _: () = assert!(RIM_KERB_TOP - RIM_KERB_BOTTOM <= 0.50);
const _: () = assert!(BRIDGE_KERB_HEIGHT <= 0.50);

const RETICLE_MAX_VISIBLE_RADIUS: f32 = 11.2;
const BLESS_MAX_VISIBLE_RADIUS: f32 = BLESS_RADIUS;
const SMITE_OWNER_RING_RADIUS: f32 = 53.2;
const SMITE_MAX_VISIBLE_RADIUS: f32 = 60.0;
const SACRIFICE_PULSE_TICKS: u32 = 26;
const BLESS_CONE_HEIGHT: f32 = 168.0;
const BLESS_CONE_TOP_RADIUS: f32 = 6.5;
const BLESS_CONE_PEAK_ALPHA: f32 = 0.195;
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
    app.insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.68, 0.80, 1.0),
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
                    sync_canal_ripples,
                    sync_waterfall_foam,
                )
                    .chain(),
                (
                    sync_deity_thrones,
                    sync_deity_heads,
                    sync_deity_hands,
                    sync_deity_bless_auras,
                    sync_deity_smite_auras,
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
                    sync_mortal_canal_rings,
                    sync_mortal_bless_rings,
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
            color: Color::srgba(0.36, 0.64, 0.96, 0.78),
            directional_light_color: Color::srgba(1.0, 0.88, 0.62, 0.42),
            directional_light_exponent: 36.0,
            falloff: FogFalloff::Linear {
                start: 2150.0,
                end: 5600.0,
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
struct DeityPalette {
    primary: Handle<StandardMaterial>,
    primary_unlit: Handle<StandardMaterial>,
    glow_unlit: Handle<StandardMaterial>,
    eye_emissive: Handle<StandardMaterial>,
    trim: Handle<StandardMaterial>,
    reticle: Handle<StandardMaterial>,
    delivery_outer: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct Art {
    block: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    ico1: Handle<Mesh>,
    octahedron: Handle<Mesh>,
    crescent: Handle<Mesh>,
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
    totem_inner_ring: Handle<Mesh>,
    totem_outer_ring: Handle<Mesh>,
    totem_plinth: Handle<Mesh>,
    totem_pulse_torus: Handle<Mesh>,
    throne_spire: Handle<Mesh>,
    throne_deck: Handle<Mesh>,
    throne_trim: Handle<Mesh>,
    mask_jaw: Handle<Mesh>,
    sea_ring: Handle<Mesh>,
    justice_halo: Handle<Mesh>,
    mortal_robe: Handle<Mesh>,
    mortal_hood: Handle<Mesh>,
    mortal_basket: Handle<Mesh>,
    mortal_canal_ring: Handle<Mesh>,
    mortal_bless_ring: Handle<Mesh>,
    mortal_cargo_ring: Handle<Mesh>,
    fruit_ground_ring: Handle<Mesh>,
    bolt_core_cyl: Handle<Mesh>,
    bolt_plasma_cyl: Handle<Mesh>,
    bolt_sheath_cyl: Handle<Mesh>,

    temple_stone: Handle<StandardMaterial>,
    sandstone: Handle<StandardMaterial>,
    dark_obsidian: Handle<StandardMaterial>,
    cedar_wood: Handle<StandardMaterial>,
    woven_basket: Handle<StandardMaterial>,
    gold_metal: Handle<StandardMaterial>,
    gold_unlit: Handle<StandardMaterial>,
    bless_spark_mat: Handle<StandardMaterial>,
    silver_metal: Handle<StandardMaterial>,
    marble_stone: Handle<StandardMaterial>,
    jade_leaf: Handle<StandardMaterial>,
    cream_robe: Handle<StandardMaterial>,
    villager_skin: Handle<StandardMaterial>,
    villager_boot: Handle<StandardMaterial>,
    eye_dark: Handle<StandardMaterial>,
    wild_fruit: Handle<StandardMaterial>,
    wild_leaf: Handle<StandardMaterial>,
    canal_ripple_mat: Handle<StandardMaterial>,
    bless_cone_mat: Handle<StandardMaterial>,
    bless_pool_mat: Handle<StandardMaterial>,
    bless_ring_mat: Handle<StandardMaterial>,
    bless_aura_mat: Handle<StandardMaterial>,
    mortal_bless_mat: Handle<StandardMaterial>,
    smite_danger_mat: Handle<StandardMaterial>,
    smite_wash_mat: Handle<StandardMaterial>,
    smite_countdown_mat: Handle<StandardMaterial>,
    smite_shockwave_mat: Handle<StandardMaterial>,
    smite_core_mat: Handle<StandardMaterial>,
    smite_plasma_mat: Handle<StandardMaterial>,
    smite_sheath_mat: Handle<StandardMaterial>,
    smite_impact_mat: Handle<StandardMaterial>,
    smite_wrath_aura: Handle<StandardMaterial>,
    stun_star_mat: Handle<StandardMaterial>,
    pip_odd_mat: Handle<StandardMaterial>,
    pip_even_mat: Handle<StandardMaterial>,

    palettes: Vec<DeityPalette>,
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

    fn cohort_pip_material(&self, deity: usize) -> Handle<StandardMaterial> {
        if (deity / 8) % 2 == 1 {
            self.pip_odd_mat.clone()
        } else {
            self.pip_even_mat.clone()
        }
    }
}

#[derive(Component)]
struct CanalWater;

#[derive(Component)]
struct CanalRipple(usize);

#[derive(Component)]
struct WaterfallFoam {
    phase: u32,
}

#[derive(Component)]
struct SectorEntity;

#[derive(Component)]
struct BridgeSprite {
    deity: usize,
    half_width: f32,
}

#[derive(Component)]
struct TotemSprite(usize);

#[derive(Component)]
struct TotemCore(usize);

#[derive(Component)]
struct TotemPulse(usize);

#[derive(Component)]
struct DeityThrone(usize);

#[derive(Component)]
struct DeityHead(usize);

#[derive(Component)]
struct DeityHand {
    deity: usize,
    side: i8,
}

#[derive(Component)]
struct DeityHandBlessAura {
    deity: usize,
}

#[derive(Component)]
struct DeityHandSmiteAura {
    deity: usize,
}

#[derive(Component)]
struct DeityManaGem {
    deity: usize,
    slot: usize,
    total: usize,
}

#[derive(Component)]
struct CursorReticle(usize);

#[derive(Component)]
struct CursorCompass(usize);

#[derive(Component)]
struct SectorCohortPip {
    deity: usize,
}

#[derive(Component)]
struct MortalSprite(usize);

#[derive(Component)]
struct MortalBody(usize);

#[derive(Component)]
struct MortalCanalRing(usize);

#[derive(Component)]
struct MortalBlessRing(usize);

#[derive(Component)]
struct MortalCargo(usize);

#[derive(Component)]
struct MortalCargoFruit(usize);

#[derive(Component)]
struct MortalCargoRing(usize);

#[derive(Component)]
struct MortalCargoPip {
    mortal: usize,
    slot: usize,
}

#[derive(Component)]
struct MortalStunRig(usize);

#[derive(Component)]
struct MortalDizzyStar(usize);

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

fn ground(pos: Vec2) -> Vec3 {
    along(pos - WORLD_SIZE / 2.0)
}

fn facing(heading: f32) -> Quat {
    Quat::from_rotation_y(-heading)
}

fn faceted(mesh: Mesh) -> Mesh {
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
            let (sin, cos) = ops::sin_cos(TAU * i as f32 / segments as f32);
            let n = Vec3::new(cos, slope_y, sin).normalize_or_zero().to_array();
            positions.push([r * cos, y, r * sin]);
            normals.push(n);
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

fn pantheon_ranks(deity_count: usize) -> Vec<usize> {
    let order = pantheon_slot_order(deity_count);
    let mut ranks = vec![0; deity_count];
    for (rank, deity) in order.into_iter().enumerate() {
        ranks[deity] = rank;
    }
    ranks
}

fn pantheon_throne_pose(rank: usize, deity_count: usize) -> (Vec3, Quat, f32) {
    let n = deity_count.max(1) as f32;
    let u = -1.0 + 2.0 * (rank as f32 + 0.5) / n;
    let half_span = (60.0 + (deity_count.saturating_sub(8) as f32) * 0.35)
        .min(68.0)
        .to_radians();
    let ang = u * half_span;
    let (sin_a, cos_a) = ops::sin_cos(ang);
    let x = 328.0 * sin_a;
    let z = -62.0 - 260.0 * cos_a;
    let y_base = 86.0 + 36.0 * ops::powf(cos_a.max(0.0), 1.35);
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
    let theta = ops::atan2(z, x);
    let patch_a = ops::sin_cos(x * 0.052 + z * 0.038).0 * ops::sin_cos(x * 0.031 - z * 0.056).1;
    let patch_b = ops::sin_cos(theta * 8.0).1 * 0.5 + 0.5;
    let patch_c = ops::sin_cos(x * 0.092 - z * 0.078 + 1.1).0;
    let sunlit_mix = (0.46 + 0.42 * patch_a + 0.20 * patch_b + 0.16 * patch_c).clamp(0.0, 1.0);
    let edge_shade = smoothstep01((radial_t - 0.64) / 0.36)
        + (if r_inner > 1.0 {
            0.65 * smoothstep01((0.22 - radial_t) / 0.22)
        } else {
            0.0
        });
    let warm_clover = Vec3::new(0.215, 0.555, 0.066);
    let rich_emerald = Vec3::new(0.058, 0.335, 0.054);
    let deep_moss = Vec3::new(0.022, 0.175, 0.046);
    let base = rich_emerald.lerp(warm_clover, sunlit_mix);
    let shaded = base.lerp(deep_moss, (edge_shade * 0.82).clamp(0.0, 0.88));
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
) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.94, 0.80),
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
            color: Color::srgb(0.50, 0.76, 1.0),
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
    art.totem_inner_ring = meshes.add(Annulus::new(16.8, TOTEM_RADIUS));
    art.totem_outer_ring = meshes.add(Annulus::new(
        TOTEM_RADIUS + MORTAL_RADIUS - 0.8,
        TOTEM_RADIUS + MORTAL_RADIUS,
    ));
    art.totem_plinth = meshes.add(faceted(
        Cylinder::new(10.8, 3.2).mesh().resolution(8).build(),
    ));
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
    art.mask_jaw = meshes.add(faceted(
        ConicalFrustum {
            radius_top: 8.2,
            radius_bottom: 4.8,
            height: 6.4,
        }
        .mesh()
        .resolution(6)
        .build(),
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
    art.mortal_robe = meshes.add(faceted(
        ConicalFrustum {
            radius_top: 2.3,
            radius_bottom: 4.2,
            height: 7.4,
        }
        .mesh()
        .resolution(10)
        .build(),
    ));
    art.mortal_hood = meshes.add(faceted(Cone::new(3.5, 5.4).mesh().resolution(8).build()));
    art.mortal_basket = meshes.add(faceted(
        ConicalFrustum {
            radius_top: 3.6,
            radius_bottom: 2.3,
            height: 2.8,
        }
        .mesh()
        .resolution(8)
        .build(),
    ));
    art.mortal_canal_ring = meshes.add(Annulus::new(5.2, 6.8));
    art.mortal_bless_ring = meshes.add(Annulus::new(5.8, 7.6));
    art.mortal_cargo_ring = meshes.add(Annulus::new(4.35, 5.65));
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
    art.cream_robe = matte_material(&mut materials, 246, 238, 224, 0.76);
    art.villager_skin = matte_material(&mut materials, 222, 170, 130, 0.70);
    art.villager_boot = matte_material(&mut materials, 108, 68, 42, 0.82);
    art.eye_dark = matte_material(&mut materials, 30, 24, 26, 0.35);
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
    art.bless_cone_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 226, 88, 255),
        emissive: LinearRgba::rgb(6.6, 4.6, 1.02),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_pool_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 220, 74, 64),
        emissive: LinearRgba::rgb(3.2, 2.15, 0.42),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 232, 98, 236),
        emissive: LinearRgba::rgb(3.4, 2.4, 0.56),
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    art.bless_aura_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 234, 108, 178),
        emissive: LinearRgba::rgb(3.4, 2.45, 0.65),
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
    art.smite_wrath_aura = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(255, 32, 38, 178),
        emissive: LinearRgba::rgb(4.2, 0.20, 0.24),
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

    spawn_static_archipelago(&mut commands, &art, &mut meshes, &mut materials);
    spawn_waterfalls_and_clouds(
        &mut commands,
        &art,
        &mut meshes,
        &mut materials,
        &mut sky_materials,
    );
    spawn_leader_halos(&mut commands, &mut meshes, &mut materials);
}

fn spawn_static_archipelago(
    commands: &mut Commands,
    art: &Art,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let meadow_turf = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.88,
        reflectance: 0.22,
        ..default()
    });
    let mosaic_gold = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(244, 198, 86),
        perceptual_roughness: 0.42,
        metallic: 0.42,
        ..default()
    });
    let mosaic_teal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(42, 178, 162),
        perceptual_roughness: 0.46,
        reflectance: 0.38,
        ..default()
    });
    let canal_deep_bed = matte_material(materials, 8, 92, 158, 0.84);
    let canal_shelf = matte_material(materials, 36, 194, 212, 0.84);
    let limestone = matte_material(materials, 196, 162, 122, 0.84);
    let slate_rock = matte_material(materials, 108, 108, 134, 0.84);
    let basalt_rock = matte_material(materials, 62, 70, 102, 0.84);

    commands.spawn((
        Mesh3d(meshes.add(meadow_surface_mesh(0.0, PLAZA_RADIUS, 0.0, -3.0, 18, 64))),
        MeshMaterial3d(meadow_turf.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism_mesh(
            PLAZA_RADIUS - 1.8,
            PLAZA_RADIUS,
            RIM_KERB_TOP,
            RIM_KERB_BOTTOM,
            48,
        ))),
        MeshMaterial3d(art.sandstone.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(22.5, 26.5))),
        MeshMaterial3d(mosaic_gold.clone()),
        Transform::from_xyz(0.0, 0.05, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(13.2, 16.4))),
        MeshMaterial3d(mosaic_teal),
        Transform::from_xyz(0.0, 0.06, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(7.5))),
        MeshMaterial3d(mosaic_gold.clone()),
        Transform::from_xyz(0.0, 0.07, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    for ray in 0..8 {
        let ang = ray as f32 * FRAC_PI_4;
        let (s, c) = ops::sin_cos(ang);
        commands.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(mosaic_gold.clone()),
            Transform::from_xyz(30.5 * c, 0.04, 30.5 * s)
                .with_rotation(Quat::from_rotation_y(-ang + FRAC_PI_4))
                .with_scale(Vec3::new(3.8, 0.08, 3.8)),
        ));
    }

    commands.spawn((
        Mesh3d(
            meshes.add(faceted(
                ConicalFrustum {
                    radius_top: 109.5,
                    radius_bottom: 82.0,
                    height: 15.0,
                }
                .mesh()
                .resolution(32)
                .build(),
            )),
        ),
        MeshMaterial3d(limestone.clone()),
        Transform::from_xyz(0.0, -10.5, 0.0),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(105.0, 147.0))),
        MeshMaterial3d(canal_shelf),
        Transform::from_xyz(0.0, -5.8, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(113.5, 138.5))),
        MeshMaterial3d(canal_deep_bed),
        Transform::from_xyz(0.0, -5.6, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    let water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(12, 176, 228, 218),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.14,
        reflectance: 0.65,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.spawn((
        CanalWater,
        Mesh3d(meshes.add(Annulus::new(109.5, 142.5))),
        MeshMaterial3d(water_mat),
        Transform::from_xyz(0.0, -1.5, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        NotShadowCaster,
    ));
    let ripple_mesh = meshes.add(Annulus::new(0.988, 1.0));
    for k in 0..2 {
        commands.spawn((
            CanalRipple(k),
            Mesh3d(ripple_mesh.clone()),
            MeshMaterial3d(art.canal_ripple_mat.clone()),
            Transform::from_xyz(0.0, -1.44, 0.0)
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                .with_scale(Vec3::new(122.0, 122.0, 1.0)),
            NotShadowCaster,
        ));
    }

    commands.spawn((
        Mesh3d(meshes.add(meadow_surface_mesh(
            OUTER_RING_INNER,
            ARENA_RADIUS,
            0.0,
            -3.5,
            16,
            72,
        ))),
        MeshMaterial3d(meadow_turf),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism_mesh(
            OUTER_RING_INNER,
            OUTER_RING_INNER + 1.8,
            RIM_KERB_TOP,
            RIM_KERB_BOTTOM,
            48,
        ))),
        MeshMaterial3d(art.sandstone.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism_mesh(
            ARENA_RADIUS - 2.0,
            ARENA_RADIUS,
            RIM_KERB_TOP,
            RIM_KERB_BOTTOM,
            48,
        ))),
        MeshMaterial3d(art.sandstone.clone()),
    ));

    commands.spawn((
        Mesh3d(meshes.add(annular_prism_mesh(138.0, 237.5, -3.5, -20.0, 36))),
        MeshMaterial3d(limestone.clone()),
    ));
    commands.spawn((
        Mesh3d(
            meshes.add(faceted(
                ConicalFrustum {
                    radius_top: 235.0,
                    radius_bottom: 204.0,
                    height: 18.0,
                }
                .mesh()
                .resolution(28)
                .build(),
            )),
        ),
        MeshMaterial3d(slate_rock.clone()),
        Transform::from_xyz(0.0, -29.0, 0.0),
    ));
    commands.spawn((
        Mesh3d(
            meshes.add(faceted(
                ConicalFrustum {
                    radius_top: 204.0,
                    radius_bottom: 146.0,
                    height: 14.0,
                }
                .mesh()
                .resolution(24)
                .build(),
            )),
        ),
        MeshMaterial3d(basalt_rock.clone()),
        Transform::from_xyz(0.0, -45.0, 0.0),
    ));
    commands.spawn((
        Mesh3d(
            meshes.add(faceted(
                ConicalFrustum {
                    radius_top: 146.0,
                    radius_bottom: 42.0,
                    height: 4.0,
                }
                .mesh()
                .resolution(20)
                .build(),
            )),
        ),
        MeshMaterial3d(basalt_rock.clone()),
        Transform::from_xyz(0.0, -54.0, 0.0),
    ));

    for k in 0..16 {
        let ang = k as f32 * TAU / 16.0 + 0.14;
        let (s, c) = ops::sin_cos(ang);
        commands.spawn((
            Mesh3d(art.ico1.clone()),
            MeshMaterial3d(if k % 2 == 0 {
                limestone.clone()
            } else {
                slate_rock.clone()
            }),
            Transform::from_xyz(223.0 * c, -17.5, 223.0 * s)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -ang, 0.38, 0.24))
                .with_scale(Vec3::new(14.0, 13.0, 12.5)),
        ));
    }
    for k in 0..10 {
        let ang = k as f32 * TAU / 10.0 + 0.31;
        let (s, c) = ops::sin_cos(ang);
        commands.spawn((
            Mesh3d(art.cone.clone()),
            MeshMaterial3d(basalt_rock.clone()),
            Transform::from_xyz(186.0 * c, -41.0, 186.0 * s)
                .with_rotation(Quat::from_rotation_x(PI))
                .with_scale(Vec3::new(13.0, 22.0, 12.0)),
        ));
    }
}

fn spawn_waterfalls_and_clouds(
    commands: &mut Commands,
    art: &Art,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sky_materials: &mut Assets<SkyDomeMaterial>,
) {
    let sheet_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(46, 196, 238, 214),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.14,
        reflectance: 0.65,
        ..default()
    });
    let foam_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(242, 254, 255, 236),
        emissive: LinearRgba::rgb(0.45, 0.52, 0.58),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.35,
        ..default()
    });
    let mist_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(232, 248, 255, 192),
        emissive: LinearRgba::rgb(0.32, 0.38, 0.46),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.50,
        ..default()
    });

    for (idx, deg) in WATERFALL_DEGS.into_iter().enumerate() {
        let (sin_d, cos_d) = ops::sin_cos(deg.to_radians());
        let dir2 = Vec2::new(cos_d, sin_d);
        let rim = ground(WORLD_SIZE / 2.0 + dir2 * 239.5);
        let yaw = ops::atan2(cos_d, -sin_d);
        commands
            .spawn((
                Transform::from_translation(rim).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .with_children(|wf| {
                wf.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(0.0, -2.0, -0.6).with_scale(Vec3::new(10.2, 3.6, 2.6)),
                ));
                wf.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(foam_mat.clone()),
                    Transform::from_xyz(0.0, -1.9, 0.35).with_scale(Vec3::new(8.8, 1.4, 1.8)),
                    NotShadowCaster,
                ));
                wf.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(sheet_mat.clone()),
                    Transform::from_xyz(0.0, -26.9, 0.4).with_scale(Vec3::new(8.6, 50.2, 1.3)),
                    NotShadowCaster,
                ));
                for bar in 0..3 {
                    wf.spawn((
                        WaterfallFoam {
                            phase: (idx as u32 * 11 + bar * 16) % 48,
                        },
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(foam_mat.clone()),
                        Transform::from_xyz(0.0, -10.0, 0.65).with_scale(Vec3::new(8.0, 1.7, 1.5)),
                        NotShadowCaster,
                    ));
                }
                for side in [-1.0_f32, 1.0] {
                    wf.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(mist_mat.clone()),
                        Transform::from_xyz(side * 2.8, -50.0, 1.2)
                            .with_scale(Vec3::new(3.4, 2.0, 2.8)),
                        NotShadowCaster,
                    ));
                }
            });
    }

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
            Torus::new(1.60 * MORTAL_RADIUS, 2.08 * MORTAL_RADIUS)
                .mesh()
                .minor_resolution(8)
                .major_resolution(24)
                .build(),
        )
        .scaled_by(Vec3::new(1.0, 0.38, 1.0)),
    );
    let mortal_angel_mesh = meshes.add(faceted(
        Torus::new(4.1, 5.45)
            .mesh()
            .minor_resolution(8)
            .major_resolution(20)
            .build(),
    ));
    let sky_halo_mesh = meshes.add(
        faceted(
            Torus::new(30.0, 34.5)
                .mesh()
                .minor_resolution(10)
                .major_resolution(36)
                .build(),
        )
        .rotated_by(Quat::from_rotation_x(FRAC_PI_2)),
    );
    let gold_pip_mesh = meshes.add(faceted(Cone::new(2.2, 5.5).mesh().resolution(6).build()));
    let silver_pip_mesh = meshes.add(faceted(Cone::new(1.8, 4.5).mesh().resolution(6).build()));
    let totem_ring_mesh = meshes.add(
        faceted(
            Torus::new(1.08 * TOTEM_RADIUS, 1.24 * TOTEM_RADIUS)
                .mesh()
                .minor_resolution(8)
                .major_resolution(28)
                .build(),
        )
        .scaled_by(Vec3::new(1.0, 0.36, 1.0)),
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
    game: Res<Game<Archipelago>>,
    layout: Res<SpawnedLayout>,
    mut art: ResMut<Art>,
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
        let ranks = pantheon_ranks(d_count);
        for d in 0..d_count {
            spawn_bridge(&mut commands, &art, d, d_count);
            spawn_totem_shrine(&mut commands, &art, d, d_count, world.totems[d].pos);
            spawn_deity_throne(&mut commands, &art, d, ranks[d], d_count);
            spawn_cursor_reticle(&mut commands, &art, d);
        }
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

fn spawn_bridge(commands: &mut Commands, art: &Art, deity: usize, deity_count: usize) {
    let (_, radial, _) = totem_axes(deity, deity_count);
    let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
    let root_pos = ground(WORLD_SIZE / 2.0 + radial * mid_r);
    let yaw = ops::atan2(radial.x, -radial.y);
    let hw = bridge_half_width(deity_count);
    let span = OUTER_RING_INNER - PLAZA_RADIUS;
    let kerb_w = (0.45_f32).min(hw * 0.20);
    let palette = &art.palettes[deity];

    commands
        .spawn((
            SectorEntity,
            BridgeSprite {
                deity,
                half_width: hw,
            },
            Transform::from_translation(root_pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .with_children(|bridge| {
            for z_lip in [-0.5 * span - 0.35, 0.5 * span + 0.35] {
                bridge.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.sandstone.clone()),
                    Transform::from_xyz(0.0, -0.95, z_lip).with_scale(Vec3::new(
                        2.0 * hw,
                        1.8,
                        0.85,
                    )),
                ));
            }

            let segs = 6;
            for seg in 0..segs {
                let r0 = PLAZA_RADIUS + span * (seg as f32 / segs as f32);
                let r1 = PLAZA_RADIUS + span * ((seg + 1) as f32 / segs as f32);
                let z0 = r0 - mid_r;
                let z1 = r1 - mid_r;
                let y0 = bridge_arch_y(r0);
                let y1 = bridge_arch_y(r1);
                let dz = z1 - z0;
                let dy = y1 - y0;
                let len = dz.hypot(dy);
                let pitch = -ops::atan2(dy, dz);
                let rot = Quat::from_rotation_x(pitch);
                let normal_up = rot * Vec3::Y;
                let top_mid = Vec3::new(0.0, 0.5 * (y0 + y1), 0.5 * (z0 + z1));

                let deck_thick = 0.52;
                bridge.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.cedar_wood.clone()),
                    Transform::from_translation(top_mid - normal_up * (0.5 * deck_thick))
                        .with_rotation(rot)
                        .with_scale(Vec3::new(2.0 * hw, deck_thick, len + 0.08)),
                ));

                let rib_thick = 0.72;
                bridge.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.temple_stone.clone()),
                    Transform::from_translation(
                        top_mid - normal_up * (deck_thick + 0.5 * rib_thick),
                    )
                    .with_rotation(rot)
                    .with_scale(Vec3::new(
                        (2.0 * hw - 0.2).max(0.2),
                        rib_thick,
                        len,
                    )),
                ));

                for side in [-1.0_f32, 1.0] {
                    bridge.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.sandstone.clone()),
                        Transform::from_translation(
                            top_mid
                                + Vec3::X * (side * (hw - 0.5 * kerb_w))
                                + normal_up * (0.5 * BRIDGE_KERB_HEIGHT),
                        )
                        .with_rotation(rot)
                        .with_scale(Vec3::new(
                            kerb_w,
                            BRIDGE_KERB_HEIGHT,
                            len + 0.06,
                        )),
                    ));
                }
            }

            if deity_count <= 16 {
                let post_z = 0.5 * span + 1.2;
                for side in [-1.0_f32, 1.0] {
                    let post_x = side * (hw + 1.1);
                    bridge.spawn((
                        Mesh3d(art.cylinder.clone()),
                        MeshMaterial3d(art.cedar_wood.clone()),
                        Transform::from_xyz(post_x, 4.6, post_z)
                            .with_scale(Vec3::new(0.42, 9.2, 0.42)),
                    ));
                    bridge.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(palette.primary.clone()),
                        Transform::from_xyz(post_x, 6.2, post_z + 0.35)
                            .with_scale(Vec3::new(2.8, 4.2, 0.35)),
                    ));
                    bridge.spawn((
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(palette.glow_unlit.clone()),
                        Transform::from_xyz(post_x, 9.5, post_z).with_scale(Vec3::splat(0.75)),
                        NotShadowCaster,
                    ));
                }
            }
        });
}

fn spawn_totem_shrine(
    commands: &mut Commands,
    art: &Art,
    deity: usize,
    deity_count: usize,
    pos2: Vec2,
) {
    let (_, radial, _) = totem_axes(deity, deity_count);
    let root_pos = ground(pos2);
    let inward_yaw = ops::atan2(-radial.x, radial.y);
    let h_scale = 16.0 / deity_count.max(16) as f32;
    let palette = &art.palettes[deity];
    let pips = (deity / 8).min(4);
    let pip_mat = art.cohort_pip_material(deity);

    commands
        .spawn((
            SectorEntity,
            TotemSprite(deity),
            Transform::from_translation(root_pos).with_rotation(Quat::from_rotation_y(inward_yaw)),
            Visibility::default(),
        ))
        .with_children(|totem| {
            totem.spawn((
                Mesh3d(art.totem_inner_ring.clone()),
                MeshMaterial3d(palette.primary_unlit.clone()),
                Transform::from_xyz(0.0, 0.22, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                NotShadowCaster,
            ));
            totem.spawn((
                Mesh3d(art.totem_outer_ring.clone()),
                MeshMaterial3d(palette.delivery_outer.clone()),
                Transform::from_xyz(0.0, 0.18, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                NotShadowCaster,
            ));
            totem.spawn((
                TotemPulse(deity),
                Mesh3d(art.totem_pulse_torus.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 1.5, 0.0).with_scale(Vec3::splat(12.0)),
                Visibility::Hidden,
                NotShadowCaster,
            ));

            totem
                .spawn((
                    Transform::from_scale(Vec3::new(h_scale, 1.0, h_scale)),
                    Visibility::default(),
                ))
                .with_children(|body| {
                    body.spawn((
                        Mesh3d(art.totem_plinth.clone()),
                        MeshMaterial3d(art.temple_stone.clone()),
                        Transform::from_xyz(0.0, 1.6, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(art.totem_plinth.clone()),
                        MeshMaterial3d(palette.trim.clone()),
                        Transform::from_xyz(0.0, 4.4, 0.0).with_scale(Vec3::new(0.76, 0.82, 0.76)),
                    ));
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.temple_stone.clone()),
                        Transform::from_xyz(0.0, 12.6, 0.0).with_scale(Vec3::new(6.4, 14.2, 6.4)),
                    ));
                    for z_side in [-3.35_f32, 3.35] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.glow_unlit.clone()),
                            Transform::from_xyz(0.0, 12.8, z_side)
                                .with_scale(Vec3::new(1.5, 11.2, 0.35)),
                            NotShadowCaster,
                        ));
                    }
                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.primary.clone()),
                            Transform::from_xyz(side * 7.2, 18.8, 0.0)
                                .with_rotation(Quat::from_rotation_z(side * 0.24))
                                .with_scale(Vec3::new(8.2, 3.0, 3.6)),
                        ));
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.glow_unlit.clone()),
                            Transform::from_xyz(side * 9.8, 20.6, 0.0)
                                .with_rotation(Quat::from_rotation_z(side * 0.38))
                                .with_scale(Vec3::new(3.6, 1.6, 2.0)),
                            NotShadowCaster,
                        ));
                    }

                    for k in 0..pips {
                        let ang = (k as f32 - (pips - 1) as f32 * 0.5) * 0.52;
                        let (s, c) = ops::sin_cos(ang);
                        body.spawn((
                            SectorCohortPip { deity },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(pip_mat.clone()),
                            Transform::from_xyz(5.2 * s, 18.6, 5.2 * c)
                                .with_scale(Vec3::splat(1.05)),
                            NotShadowCaster,
                        ));
                    }

                    body.spawn((
                        TotemCore(deity),
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(palette.glow_unlit.clone()),
                        Transform::from_xyz(0.0, 23.0, 0.0).with_scale(Vec3::new(2.6, 3.6, 2.6)),
                        NotShadowCaster,
                    ));

                    spawn_totem_finial(body, art, deity);

                    if deity_count <= 16 {
                        for side in [-1.0_f32, 1.0] {
                            body.spawn((
                                Mesh3d(art.cylinder.clone()),
                                MeshMaterial3d(art.cedar_wood.clone()),
                                Transform::from_xyz(side * 12.2, 5.4, 2.4)
                                    .with_scale(Vec3::new(0.46, 10.8, 0.46)),
                            ));
                            body.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(palette.primary.clone()),
                                Transform::from_xyz(side * 12.2, 7.2, 2.8)
                                    .with_scale(Vec3::new(3.2, 5.0, 0.38)),
                            ));
                        }
                    }
                });
        });
}

fn spawn_totem_finial(body: &mut ChildSpawnerCommands, art: &Art, deity: usize) {
    let palette = &art.palettes[deity];
    match deity % 8 {
        0 => {
            for rot_z in [0.0_f32, FRAC_PI_4] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(0.0, 28.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(rot_z))
                        .with_scale(Vec3::new(3.6, 3.6, 1.4)),
                ));
            }
        }
        1 => {
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.jade_leaf.clone()),
                    Transform::from_xyz(side * 2.0, 28.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.42))
                        .with_scale(Vec3::new(1.5, 4.2, 1.0)),
                ));
            }
        }
        2 => {
            for row in 0..3 {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(0.0, 26.8 + row as f32 * 1.2, 0.0).with_scale(Vec3::new(
                        5.2 - row as f32 * 0.8,
                        0.7,
                        1.2,
                    )),
                ));
            }
        }
        3 => {
            for prong in [-1, 0, 1] {
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(prong as f32 * 2.1, 28.4, 0.0)
                        .with_scale(Vec3::new(0.95, 4.2, 0.95)),
                ));
            }
        }
        4 => {
            body.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 28.2, 0.0)
                    .with_rotation(Quat::from_rotation_z(0.35))
                    .with_scale(Vec3::new(2.4, 2.8, 1.5)),
            ));
        }
        5 => {
            body.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 27.6, 0.0).with_scale(Vec3::new(1.0, 3.2, 1.0)),
            ));
            body.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 29.2, 0.0).with_scale(Vec3::new(6.6, 0.9, 1.0)),
            ));
        }
        6 => {
            body.spawn((
                Mesh3d(art.crescent.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 28.4, 0.0).with_scale(Vec3::splat(0.34)),
            ));
        }
        _ => {
            for (dx, dy) in [(0.0, 0.0), (-1.8, 0.0), (1.8, 0.0), (0.0, -1.8), (0.0, 1.8)] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(dx, 28.2 + dy, 0.0).with_scale(Vec3::splat(1.4)),
                    NotShadowCaster,
                ));
            }
        }
    }
}

fn spawn_deity_throne(
    commands: &mut Commands,
    art: &Art,
    deity: usize,
    rank: usize,
    deity_count: usize,
) {
    let (base_pos, rot, pod_scale) = pantheon_throne_pose(rank, deity_count);
    let palette = &art.palettes[deity];
    let pips = (deity / 8).min(4);
    let pip_mat = art.cohort_pip_material(deity);

    commands
        .spawn((
            SectorEntity,
            DeityThrone(deity),
            Transform::from_translation(base_pos)
                .with_rotation(rot)
                .with_scale(Vec3::splat(pod_scale)),
            Visibility::default(),
        ))
        .with_children(|throne| {
            throne.spawn((
                Mesh3d(art.throne_spire.clone()),
                MeshMaterial3d(art.temple_stone.clone()),
                Transform::from_xyz(0.0, THRONE_PEDESTAL_BOTTOM + 5.75, 6.5),
            ));
            throne.spawn((
                Mesh3d(art.throne_deck.clone()),
                MeshMaterial3d(art.marble_stone.clone()),
                Transform::from_xyz(0.0, -9.0, 6.5),
            ));
            throne.spawn((
                Mesh3d(art.throne_trim.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, -6.2, 6.5),
            ));
            throne.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.trim.clone()),
                Transform::from_xyz(0.0, 5.5, 2.2).with_scale(Vec3::new(22.0, 21.0, 2.4)),
            ));
            for side in [-1.0_f32, 1.0] {
                throne.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.temple_stone.clone()),
                    Transform::from_xyz(side * 14.2, -2.2, 8.2)
                        .with_scale(Vec3::new(4.2, 7.6, 8.2)),
                ));
                throne.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 14.2, 2.8, 11.0).with_scale(Vec3::splat(1.8)),
                ));
            }

            throne.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, -9.4, 24.4).with_scale(Vec3::new(9.8, 10.2, 1.6)),
            ));
            throne.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, -9.4, 25.5).with_scale(Vec3::new(2.8, 3.4, 1.2)),
                NotShadowCaster,
            ));

            throne
                .spawn((
                    DeityHead(deity),
                    Transform::from_xyz(0.0, 7.5, 8.8),
                    Visibility::default(),
                ))
                .with_children(|head| {
                    spawn_deity_mask_head(head, art, deity, pips, &pip_mat);
                });

            for side in [-1_i8, 1_i8] {
                let sx = side as f32;
                throne
                    .spawn((
                        DeityHand { deity, side },
                        Transform::from_xyz(sx * 13.5, -2.4, 20.5),
                        Visibility::default(),
                    ))
                    .with_children(|hand| {
                        hand.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.primary.clone()),
                            Transform::from_scale(Vec3::new(5.2, 2.6, 5.6)),
                        ));
                        for f in [-1, 0, 1] {
                            hand.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(palette.trim.clone()),
                                Transform::from_xyz(f as f32 * 1.55, -1.6, 3.2)
                                    .with_rotation(Quat::from_rotation_x(0.55))
                                    .with_scale(Vec3::new(1.2, 1.2, 3.8)),
                            ));
                        }
                        hand.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.trim.clone()),
                            Transform::from_xyz(-sx * 2.8, -0.8, 1.2)
                                .with_rotation(Quat::from_rotation_z(sx * 0.45))
                                .with_scale(Vec3::new(1.3, 1.3, 3.0)),
                        ));
                        hand.spawn((
                            DeityHandBlessAura { deity },
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(art.bless_aura_mat.clone()),
                            Transform::from_xyz(0.0, 0.2, 0.8).with_scale(Vec3::new(6.8, 4.6, 7.2)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                        hand.spawn((
                            DeityHandSmiteAura { deity },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.smite_wrath_aura.clone()),
                            Transform::from_xyz(0.0, 0.2, 1.0).with_scale(Vec3::new(7.0, 5.6, 7.6)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                    });
            }

            let gem_total = if deity_count <= 16 { 4 } else { 1 };
            for slot in 0..gem_total {
                throne.spawn((
                    DeityManaGem {
                        deity,
                        slot,
                        total: gem_total,
                    },
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(0.0, -3.2, 25.0).with_scale(Vec3::splat(2.4)),
                    NotShadowCaster,
                ));
            }
        });
}

fn spawn_deity_mask_head(
    head: &mut ChildSpawnerCommands,
    art: &Art,
    deity: usize,
    pips: usize,
    pip_mat: &Handle<StandardMaterial>,
) {
    let palette = &art.palettes[deity];
    let arch = deity % 8;
    let face_mat = match arch {
        5 => art.marble_stone.clone(),
        _ => palette.primary.clone(),
    };

    head.spawn((
        Mesh3d(art.ico1.clone()),
        MeshMaterial3d(face_mat.clone()),
        Transform::from_xyz(0.0, 1.5, 0.0).with_scale(Vec3::new(10.4, 10.0, 8.4)),
    ));
    head.spawn((
        Mesh3d(art.mask_jaw.clone()),
        MeshMaterial3d(face_mat),
        Transform::from_xyz(0.0, -4.4, 0.8),
    ));
    head.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(palette.trim.clone()),
        Transform::from_xyz(0.0, 0.6, 7.6)
            .with_rotation(Quat::from_rotation_x(-0.18))
            .with_scale(Vec3::new(2.3, 5.0, 3.0)),
    ));
    head.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(palette.trim.clone()),
        Transform::from_xyz(0.0, 4.4, 6.6).with_scale(Vec3::new(13.6, 2.1, 3.4)),
    ));

    for k in 0..pips {
        let x = (k as f32 - (pips - 1) as f32 * 0.5) * 2.8;
        head.spawn((
            SectorCohortPip { deity },
            Mesh3d(art.octahedron.clone()),
            MeshMaterial3d(pip_mat.clone()),
            Transform::from_xyz(x, 4.5, 8.7).with_scale(Vec3::splat(1.25)),
            NotShadowCaster,
        ));
    }

    if arch != 5 {
        for side in [-1.0_f32, 1.0] {
            let eye_rot = match arch {
                0 | 4 => Quat::from_rotation_z(-side * 0.24),
                3 => Quat::from_rotation_z(side * 0.34),
                _ => Quat::IDENTITY,
            };
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.eye_emissive.clone()),
                Transform::from_xyz(side * 4.1, 2.0, 7.6)
                    .with_rotation(eye_rot)
                    .with_scale(Vec3::new(3.35, 1.45, 1.6)),
                NotShadowCaster,
            ));
        }
    }

    match arch {
        0 => {
            for ray in 0..8 {
                let t = -1.95 + 3.90 * (ray as f32 / 7.0);
                let (s, c) = ops::sin_cos(t);
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(13.8 * s, 2.5 + 13.8 * c, -1.2)
                        .with_rotation(Quat::from_rotation_z(-t))
                        .with_scale(Vec3::new(2.7, 9.8, 2.2)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 7.2, 6.8).with_scale(Vec3::splat(2.4)),
                NotShadowCaster,
            ));
        }
        1 => {
            for leaf in 0..6 {
                let t = -1.35 + 2.70 * (leaf as f32 / 5.0);
                let (s, c) = ops::sin_cos(t);
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(art.jade_leaf.clone()),
                    Transform::from_xyz(10.6 * s, 2.2 + 9.8 * c, 1.2)
                        .with_scale(Vec3::new(3.8, 3.4, 3.4)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 8.6, 6.2).with_scale(Vec3::new(2.2, 3.6, 2.0)),
                NotShadowCaster,
            ));
        }
        2 => {
            for w in [-1_i32, 0, 1] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.marble_stone.clone()),
                    Transform::from_xyz(w as f32 * 3.0, -7.8, 4.2)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(2.1, 6.4 - w.unsigned_abs() as f32 * 1.1, 1.9)),
                ));
            }
            head.spawn((
                Mesh3d(art.sea_ring.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 9.0, 0.0).with_rotation(Quat::from_rotation_x(0.28)),
                NotShadowCaster,
            ));
            for prong in [-1_i32, 0, 1] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(prong as f32 * 3.4, 13.4, 3.8).with_scale(Vec3::new(
                        1.3,
                        6.4 - prong.unsigned_abs() as f32 * 1.2,
                        1.3,
                    )),
                ));
            }
        }
        3 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(side * 11.8, 9.2, 1.5)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.22, 0.0, -side * 0.72))
                        .with_scale(Vec3::new(3.1, 11.2, 3.1)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(side * 4.2, 3.8, 8.3)
                        .with_rotation(Quat::from_rotation_z(-side * 0.36))
                        .with_scale(Vec3::new(5.0, 1.35, 1.5)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(0.0, -3.4, 6.2).with_scale(Vec3::new(6.8, 2.4, 1.4)),
            ));
            for spike in [-1_i32, 0, 1] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(spike as f32 * 3.2, 13.8, 2.2).with_scale(Vec3::new(
                        1.95,
                        7.8 - spike.unsigned_abs() as f32 * 1.4,
                        1.95,
                    )),
                    NotShadowCaster,
                ));
            }
        }
        4 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(side * 9.6, 11.2, 1.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.78))
                        .with_scale(Vec3::new(3.4, 11.2, 3.4)),
                ));
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 14.8, 13.6, 1.2).with_scale(Vec3::splat(2.1)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_xyz(0.0, 8.4, 6.4).with_scale(Vec3::splat(2.2)),
                NotShadowCaster,
            ));
        }
        5 => {
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.silver_metal.clone()),
                Transform::from_xyz(0.0, 2.0, 6.2).with_scale(Vec3::new(15.2, 3.2, 4.4)),
            ));
            head.spawn((
                Mesh3d(art.justice_halo.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_xyz(0.0, 11.8, 0.0),
                NotShadowCaster,
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 13.6, 3.0).with_scale(Vec3::new(1.5, 5.6, 1.5)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 15.8, 3.0).with_scale(Vec3::new(11.6, 1.2, 1.4)),
            ));
        }
        6 => {
            head.spawn((
                Mesh3d(art.crescent.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 12.6, 2.2),
            ));
            head.spawn((
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 12.8, 2.6).with_scale(Vec3::splat(2.4)),
                NotShadowCaster,
            ));
        }
        _ => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.2, 2.0, 8.0).with_scale(Vec3::new(4.3, 1.2, 1.0)),
                    NotShadowCaster,
                ));
            }
            for gear in 0..5 {
                let t = -1.25 + 2.50 * (gear as f32 / 4.0);
                let (s, c) = ops::sin_cos(t);
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(12.2 * s, 3.6 + 11.6 * c, 1.6)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, 0.35, FRAC_PI_4))
                        .with_scale(Vec3::splat(3.4)),
                ));
            }
        }
    }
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

fn spawn_mortal_slot(commands: &mut Commands, art: &Art, slot: usize) {
    commands
        .spawn((
            MortalSprite(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|mortal| {
            mortal.spawn((
                MortalCanalRing(slot),
                Mesh3d(art.mortal_canal_ring.clone()),
                MeshMaterial3d(art.canal_ripple_mat.clone()),
                Transform::from_xyz(0.0, 0.24, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            mortal.spawn((
                MortalBlessRing(slot),
                Mesh3d(art.mortal_bless_ring.clone()),
                MeshMaterial3d(art.mortal_bless_mat.clone()),
                Transform::from_xyz(0.0, 0.42, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                Visibility::Hidden,
                NotShadowCaster,
            ));
            mortal
                .spawn((
                    MortalStunRig(slot),
                    Transform::from_xyz(0.0, 14.8, 0.0),
                    Visibility::Hidden,
                ))
                .with_children(|stun| {
                    for star in 0..3 {
                        stun.spawn((
                            MortalDizzyStar(star),
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.stun_star_mat.clone()),
                            Transform::from_scale(Vec3::splat(1.15)),
                            NotShadowCaster,
                        ));
                    }
                });

            mortal
                .spawn((
                    MortalBody(slot),
                    Transform::default(),
                    Visibility::default(),
                ))
                .with_children(|body| {
                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.villager_boot.clone()),
                            Transform::from_xyz(side * 1.45, 0.65, -0.25)
                                .with_scale(Vec3::new(1.5, 1.3, 2.2)),
                        ));
                    }
                    body.spawn((
                        Mesh3d(art.mortal_robe.clone()),
                        MeshMaterial3d(art.cream_robe.clone()),
                        Transform::from_xyz(0.0, 4.6, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(art.villager_skin.clone()),
                        Transform::from_xyz(0.0, 9.6, -0.45).with_scale(Vec3::new(2.7, 2.6, 2.5)),
                    ));
                    body.spawn((
                        Mesh3d(art.mortal_hood.clone()),
                        MeshMaterial3d(art.cream_robe.clone()),
                        Transform::from_xyz(0.0, 11.2, 0.35)
                            .with_rotation(Quat::from_rotation_x(0.18)),
                    ));
                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.eye_dark.clone()),
                            Transform::from_xyz(side * 1.05, 9.7, -2.75)
                                .with_scale(Vec3::new(0.55, 0.65, 0.35)),
                        ));
                    }

                    body.spawn((
                        MortalCargo(slot),
                        Transform::from_xyz(0.0, 14.6, -0.2),
                        Visibility::Hidden,
                    ))
                    .with_children(|cargo| {
                        cargo.spawn((
                            Mesh3d(art.mortal_basket.clone()),
                            MeshMaterial3d(art.woven_basket.clone()),
                            Transform::default(),
                        ));
                        cargo.spawn((
                            MortalCargoFruit(slot),
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(art.wild_fruit.clone()),
                            Transform::from_xyz(0.0, 2.2, 0.0).with_scale(Vec3::splat(2.8)),
                        ));
                        cargo
                            .spawn((
                                MortalCargoRing(slot),
                                Mesh3d(art.mortal_cargo_ring.clone()),
                                MeshMaterial3d(art.gold_unlit.clone()),
                                Transform::from_xyz(0.0, 2.2, 0.0)
                                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                                Visibility::Hidden,
                                NotShadowCaster,
                            ))
                            .with_children(|ring| {
                                for k in 0..4 {
                                    let ang = k as f32 * FRAC_PI_2;
                                    let (s, c) = ops::sin_cos(ang);
                                    ring.spawn((
                                        MortalCargoPip {
                                            mortal: slot,
                                            slot: k,
                                        },
                                        Mesh3d(art.octahedron.clone()),
                                        MeshMaterial3d(art.pip_odd_mat.clone()),
                                        Transform::from_xyz(4.85 * c, 4.85 * s, 0.0)
                                            .with_scale(Vec3::splat(0.65)),
                                        Visibility::Hidden,
                                        NotShadowCaster,
                                    ));
                                }
                            });
                    });
                });
        });
}

fn spawn_fruit_slot(commands: &mut Commands, art: &Art, slot: usize) {
    commands
        .spawn((
            FruitSprite(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|fruit| {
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
                MeshMaterial3d(art.bless_cone_mat.clone()),
                Transform::default(),
                NotShadowCaster,
            ))
            .with_children(|cone| {
                cone.spawn((
                    Mesh3d(art.blessing_inner_cone.clone()),
                    MeshMaterial3d(art.bless_cone_mat.clone()),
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
    let water_y = -1.5 + 0.18 * ops::sin_cos(game.world.tick as f32 * 0.065).0;
    for mut at in &mut water {
        at.translation.y = water_y;
    }
}

fn sync_canal_ripples(
    game: Res<Game<Archipelago>>,
    mut ripples: Query<(&CanalRipple, &mut Transform)>,
) {
    let tick = game.world.tick;
    let water_y = -1.5 + 0.18 * ops::sin_cos(tick as f32 * 0.065).0;
    for (ripple, mut at) in &mut ripples {
        let phase = (tick + ripple.0 as u32 * 45) % 90;
        let r = 114.0 + 24.0 * (phase as f32 / 90.0);
        at.translation.y = water_y + 0.06;
        at.scale = Vec3::new(r, r, 1.0);
    }
}

fn sync_waterfall_foam(
    game: Res<Game<Archipelago>>,
    mut foams: Query<(&WaterfallFoam, &mut Transform)>,
) {
    let tick = game.world.tick;
    for (foam, mut at) in &mut foams {
        let t = ((tick * 2 + foam.phase) % 48) as f32 / 48.0;
        at.translation.y = -2.6 - 48.0 * t;
        at.scale.x = 8.0 * (1.0 - 0.24 * t);
    }
}

fn sync_deity_thrones(
    game: Res<Game<Archipelago>>,
    mut thrones: Query<(&DeityThrone, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    if d_count == 0 {
        return;
    }
    let ranks = pantheon_ranks(d_count);
    for (throne, mut at) in &mut thrones {
        let d = throne.0;
        if d >= d_count {
            continue;
        }
        let (base_pos, rot, pod_scale) = pantheon_throne_pose(ranks[d], d_count);
        let bob = THRONE_BOB_AMP * ops::sin_cos(world.tick as f32 * 0.045 + d as f32 * 0.9).0;
        at.set_if_neq(
            Transform::from_translation(base_pos + Vec3::Y * bob)
                .with_rotation(rot)
                .with_scale(Vec3::splat(pod_scale)),
        );
    }
}

fn sync_deity_heads(game: Res<Game<Archipelago>>, mut heads: Query<(&DeityHead, &mut Transform)>) {
    let world = &game.world;
    let d_count = world.deities.len();
    if d_count == 0 {
        return;
    }
    let ranks = pantheon_ranks(d_count);
    for (head, mut at) in &mut heads {
        let d = head.0;
        let Some(deity) = world.deities.get(d) else {
            continue;
        };
        let (base_pos, rot, _) = pantheon_throne_pose(ranks[d], d_count);
        let local_target = rot.inverse() * (ground(deity.cursor) - base_pos);
        let horiz = Vec2::new(local_target.x, local_target.z).length().max(1.0);
        let yaw = ops::atan2(local_target.x, local_target.z).clamp(-0.42, 0.42);
        let pitch = ops::atan2(-local_target.y, horiz).clamp(0.15, 0.46);
        at.set_if_neq(
            Transform::from_xyz(0.0, 7.5, 8.8).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                pitch,
                0.0,
            )),
        );
    }
}

fn sync_deity_hands(game: Res<Game<Archipelago>>, mut hands: Query<(&DeityHand, &mut Transform)>) {
    let world = &game.world;
    let tick = world.tick;
    for (hand, mut at) in &mut hands {
        let d = hand.deity;
        let Some(deity) = world.deities.get(d) else {
            continue;
        };
        let sx = hand.side as f32;
        let blessing = world.blessings.iter().any(|b| b.deity == d)
            || deity.bless_cd > BLESS_COOLDOWN.saturating_sub(16);
        let smiting = world.smites.iter().any(|s| s.deity == d)
            || deity.smite_cd > SMITE_COOLDOWN.saturating_sub(20);
        let (idle_s, idle_c) = ops::sin_cos(tick as f32 * 0.08 + d as f32 + sx * 0.7);
        let next =
            if smiting {
                let (tr_s, tr_c) = ops::sin_cos(tick as f32 * 1.85 + sx * 1.4);
                Transform::from_xyz(sx * 14.8 + 0.55 * tr_s, -0.4 + 0.45 * tr_c, 22.0)
                    .with_rotation(Quat::from_euler(
                        EulerRot::XYZ,
                        0.48,
                        -sx * 0.22,
                        -sx * 0.28,
                    ))
                    .with_scale(Vec3::new(1.12, 1.15, 1.18))
            } else if blessing {
                let (sp_s, _) = ops::sin_cos(tick as f32 * 0.42 + sx);
                Transform::from_xyz(sx * 13.0, 0.6 + 0.5 * sp_s, 21.4)
                    .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.34, sx * 0.10, sx * 0.08))
            } else {
                Transform::from_xyz(sx * 13.5, -2.4 + 0.6 * idle_s, 20.5).with_rotation(
                    Quat::from_euler(EulerRot::XYZ, 0.18 + 0.05 * idle_c, 0.0, sx * 0.08),
                )
            };
        at.set_if_neq(next);
    }
}

fn sync_deity_bless_auras(
    game: Res<Game<Archipelago>>,
    mut auras: Query<(&DeityHandBlessAura, &mut Visibility)>,
) {
    let world = &game.world;
    for (aura, mut shown) in &mut auras {
        let d = aura.deity;
        let active = world.deities.get(d).is_some_and(|deity| {
            world.blessings.iter().any(|b| b.deity == d)
                || deity.bless_cd > BLESS_COOLDOWN.saturating_sub(16)
        });
        shown.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_deity_smite_auras(
    game: Res<Game<Archipelago>>,
    mut auras: Query<(&DeityHandSmiteAura, &mut Visibility)>,
) {
    let world = &game.world;
    for (aura, mut shown) in &mut auras {
        let d = aura.deity;
        let active = world.deities.get(d).is_some_and(|deity| {
            world.smites.iter().any(|s| s.deity == d)
                || deity.smite_cd > SMITE_COOLDOWN.saturating_sub(20)
        });
        shown.set_if_neq(if active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_deity_mana_gems(
    game: Res<Game<Archipelago>>,
    mut gems: Query<(&DeityManaGem, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (gem, mut at) in &mut gems {
        let Some(deity) = world.deities.get(gem.deity) else {
            continue;
        };
        let ratio = (deity.mana / MAX_MANA).clamp(0.0, 1.0);
        let spin = Quat::from_rotation_y(tick as f32 * 0.06 + gem.slot as f32);
        let next = if gem.total == 1 {
            let s = 0.7 + 2.1 * ratio;
            Transform::from_xyz(0.0, -3.2, 25.4)
                .with_rotation(spin)
                .with_scale(Vec3::splat(s))
        } else {
            let slot_fill = ((ratio * 4.0) - gem.slot as f32).clamp(0.0, 1.0);
            let s = 0.45 + 1.85 * slot_fill;
            let ang = tick as f32 * 0.035 + gem.slot as f32 * FRAC_PI_2;
            let (sin_g, cos_g) = ops::sin_cos(ang);
            Transform::from_xyz(21.5 * cos_g, -5.5 + 1.4 * sin_g, 6.5 + 14.5 * sin_g)
                .with_rotation(spin)
                .with_scale(Vec3::splat(s))
        };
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

fn sync_totem_poses(
    game: Res<Game<Archipelago>>,
    mut totems: Query<(&TotemSprite, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (totem, mut at) in &mut totems {
        if let Some(t) = world.totems.get(totem.0) {
            let (_, radial, _) = totem_axes(totem.0, d_count);
            let inward_yaw = ops::atan2(-radial.x, radial.y);
            at.set_if_neq(
                Transform::from_translation(ground(t.pos))
                    .with_rotation(Quat::from_rotation_y(inward_yaw)),
            );
        }
    }
}

fn sync_totem_cores(game: Res<Game<Archipelago>>, mut cores: Query<(&TotemCore, &mut Transform)>) {
    let tick = game.world.tick;
    for (core, mut at) in &mut cores {
        let d = core.0;
        let (bob_s, _) = ops::sin_cos(tick as f32 * 0.07 + d as f32 * 0.8);
        at.set_if_neq(
            Transform::from_xyz(0.0, 23.0 + 0.9 * bob_s, 0.0)
                .with_rotation(Quat::from_rotation_y(tick as f32 * 0.05 + d as f32))
                .with_scale(Vec3::new(2.6, 3.6, 2.6)),
        );
    }
}

fn sync_totem_pulses(
    game: Res<Game<Archipelago>>,
    mut pulses: Query<(&TotemPulse, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (pulse, mut at, mut shown) in &mut pulses {
        let active = world
            .totems
            .get(pulse.0)
            .and_then(|t| t.last_sacrifice_at)
            .and_then(|sac| {
                let age = tick.saturating_sub(sac);
                (age < SACRIFICE_PULSE_TICKS).then_some(age)
            });
        match active {
            Some(age) => {
                let p = age as f32 / SACRIFICE_PULSE_TICKS as f32;
                let r = 12.0 + 22.0 * p;
                let y = 1.5 + 17.5 * p;
                let thick = (1.0 - p).max(0.08);
                at.set_if_neq(Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::new(
                    r,
                    r * thick,
                    r,
                )));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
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

fn sync_mortal_roots(
    game: Res<Game<Archipelago>>,
    mut sprites: Query<(&MortalSprite, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (sprite, mut at, mut shown) in &mut sprites {
        match world.mortals.get(sprite.0) {
            Some(m) => {
                let g = ground(m.pos);
                let y = surface_y(m.pos, d_count);
                at.set_if_neq(Transform::from_xyz(g.x, y, g.z).with_rotation(facing(m.heading)));
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

fn sync_mortal_bodies(
    game: Res<Game<Archipelago>>,
    mut bodies: Query<(&MortalBody, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (body, mut at) in &mut bodies {
        let Some(m) = world.mortals.get(body.0) else {
            continue;
        };
        let (sin_p, cos_p) = ops::sin_cos(tick as f32 * 0.40 + body.0 as f32 * 1.618);
        let amp = if m.stun_ticks > 0 {
            0.0
        } else {
            (m.speed / MORTAL_SPEED).clamp(0.0, 1.4)
        };
        let hop = sin_p.abs() * 1.3 * amp;
        let roll = cos_p * 0.09 * amp;
        let next = if m.stun_ticks > 0 {
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 0.58, 0.0, 0.30))
        } else if m.dash_ticks > 0 {
            Transform::from_xyz(0.0, hop, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, -0.62, 0.0, roll))
                .with_scale(Vec3::new(0.90, 0.92, 1.22))
        } else {
            Transform::from_xyz(0.0, hop, 0.0).with_rotation(Quat::from_rotation_z(roll))
        };
        at.set_if_neq(next);
    }
}

fn sync_mortal_canal_rings(
    game: Res<Game<Archipelago>>,
    mut rings: Query<(&MortalCanalRing, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let tick = world.tick;
    let water_bob = 0.18 * ops::sin_cos(tick as f32 * 0.065).0;
    for (ring, mut at, mut shown) in &mut rings {
        let in_canal = world
            .mortals
            .get(ring.0)
            .is_some_and(|m| terrain_at(m.pos, d_count) == Terrain::Canal);
        if in_canal {
            let (s, _) = ops::sin_cos(tick as f32 * 0.22 + ring.0 as f32);
            let sc = 1.0 + 0.08 * s;
            at.set_if_neq(
                Transform::from_xyz(0.0, 0.22 + water_bob, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(sc, sc, 1.0)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

fn sync_mortal_bless_rings(
    game: Res<Game<Archipelago>>,
    mut rings: Query<(&MortalBlessRing, &mut Visibility)>,
) {
    let world = &game.world;
    for (ring, mut shown) in &mut rings {
        let blessed = world
            .mortals
            .get(ring.0)
            .is_some_and(|m| m.blessed_ticks > 0);
        shown.set_if_neq(if blessed {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_mortal_cargo_roots(
    game: Res<Game<Archipelago>>,
    mut cargos: Query<(&MortalCargo, &mut Visibility)>,
) {
    let world = &game.world;
    for (cargo, mut shown) in &mut cargos {
        let carrying = world
            .mortals
            .get(cargo.0)
            .is_some_and(|m| m.carrying.is_some());
        shown.set_if_neq(if carrying {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_mortal_cargo_fruits(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut fruits: Query<(
        &MortalCargoFruit,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    for (fruit, mut at, mut mat) in &mut fruits {
        let Some(m) = world.mortals.get(fruit.0) else {
            continue;
        };
        match m.carrying {
            Some(FruitOrigin::Wild) => {
                at.set_if_neq(Transform::from_xyz(0.0, 2.2, 0.0).with_scale(Vec3::splat(2.8)));
                if mat.0 != art.wild_fruit {
                    mat.0 = art.wild_fruit.clone();
                }
            }
            Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => {
                at.set_if_neq(
                    Transform::from_xyz(0.0, 2.5, 0.0).with_scale(Vec3::splat(2.8 * 1.28)),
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

fn sync_mortal_cargo_rings(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut rings: Query<(
        &MortalCargoRing,
        &mut Transform,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (ring, mut at, mut shown, mut mat) in &mut rings {
        let blessed_owner = world.mortals.get(ring.0).and_then(|m| match m.carrying {
            Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => Some(d),
            _ => None,
        });
        match blessed_owner {
            Some(d) => {
                let spin = tick as f32 * 0.14 + ring.0 as f32;
                at.set_if_neq(Transform::from_xyz(0.0, 2.5, 0.0).with_rotation(
                    Quat::from_rotation_y(spin) * Quat::from_rotation_x(-FRAC_PI_2 + 0.32),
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

fn sync_mortal_cargo_pips(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut pips: Query<(
        &MortalCargoPip,
        &mut Visibility,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let world = &game.world;
    for (pip, mut shown, mut mat) in &mut pips {
        let owner = world
            .mortals
            .get(pip.mortal)
            .and_then(|m| match m.carrying {
                Some(FruitOrigin::Blessed(d)) => Some(d),
                _ => None,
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

fn sync_mortal_stun_rigs(
    game: Res<Game<Archipelago>>,
    mut stuns: Query<(&MortalStunRig, &mut Visibility)>,
) {
    let world = &game.world;
    for (stun, mut shown) in &mut stuns {
        let stunned = world.mortals.get(stun.0).is_some_and(|m| m.stun_ticks > 0);
        shown.set_if_neq(if stunned {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_mortal_dizzy_stars(
    game: Res<Game<Archipelago>>,
    mut stars: Query<(&MortalDizzyStar, &mut Transform)>,
) {
    let tick = game.world.tick;
    for (star, mut at) in &mut stars {
        let ang = tick as f32 * 0.34 + star.0 as f32 * TAU / 3.0;
        let (s, c) = ops::sin_cos(ang);
        at.set_if_neq(
            Transform::from_xyz(4.8 * c, 0.4 * s, 4.8 * s)
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::splat(1.42)),
        );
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
    let hands_pos = throne_pos + throne_rot * (Vec3::new(0.0, 0.6, 21.4) * pod_scale);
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
                throne_pos + Vec3::Y * bob + throne_rot * (Vec3::new(0.0, -1.2, 22.0) * pod_scale);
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
        BLESS_BEAM_TICKS, BLESSED_TICKS, BlessingBeam, CONTROL_COUNT, DASH_TICKS, DEITY_SENSES,
        Fruit, MORTAL_SENSES, STUN_TICKS, SmiteStrike, TOTEM_RING_RADIUS,
    };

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
        assert!((0.15..=0.22).contains(&blessing_cone_alpha(0.10)));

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
            Vec3::new(0.0, 224.0, 560.0),
            Vec3::new(0.0, 102.0, -255.0),
            24.0_f32.to_radians(),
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
