use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use crate::game::Game;
use crate::gods::archipelago::{
    Archipelago, BLESS_BEAM_TICKS, BLESS_RADIUS, SMITE_FLASH_TICKS, SMITE_RADIUS,
    SMITE_TELEGRAPH_TICKS,
};
use crate::gods::draw::{
    Art, THRONE_BOB_AMP, faceted, ground, overlay_y, pantheon_ranks, pantheon_throne_pose,
};
use crate::gods::water::WaterSurfaceMaterial;

pub(crate) const BLESS_MAX_VISIBLE_RADIUS: f32 = BLESS_RADIUS;
pub(crate) const BLESS_CONE_HEIGHT: f32 = 168.0;
pub(crate) const BLESS_CONE_TOP_RADIUS: f32 = 9.8;
pub(crate) const BLESS_CONE_PEAK_ALPHA: f32 = 0.165;
pub(crate) const BLESS_MOTES: usize = 64;

const SMITE_OWNER_RING_RADIUS: f32 = 53.6;
pub(crate) const SMITE_MAX_VISIBLE_RADIUS: f32 = 60.0;
const SMITE_TRUNK_SEGS: usize = 14;
const SMITE_FORK_BRANCHES: usize = 4;
const SMITE_FORK_SUBSEGS: usize = 3;
const SMITE_SKY_ARC_SEGS: usize = 18;
const SMITE_CLAW_SEGS: usize = 8;
pub(crate) const SMITE_BOLT_SEGS: usize = SMITE_TRUNK_SEGS
    + SMITE_FORK_BRANCHES * SMITE_FORK_SUBSEGS
    + SMITE_SKY_ARC_SEGS
    + SMITE_CLAW_SEGS;
const SMITE_EMBER_COUNT: usize = 24;
const SMITE_PERIMETER_SPARKS: usize = 12;

#[derive(Component)]
pub(crate) struct BlessingVfx(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingCone(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingGroundRings(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingSunMandala(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingSplashRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingPointLight(pub(crate) usize);

#[derive(Component)]
pub(crate) struct BlessingMote {
    pub(crate) slot: usize,
    pub(crate) mote: usize,
}

#[derive(Component)]
pub(crate) struct SmiteVfx(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteTelegraph(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteOwnerRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteCountdownRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteBeacon(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteStormCrown(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmitePerimeterSpark {
    pub(crate) slot: usize,
    pub(crate) idx: usize,
}

#[derive(Component)]
pub(crate) struct SmiteFlash(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteFunnel(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteApexBurst(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteEntryFlare(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteShockwave(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteShockwaveSecondary(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteImpactGlow(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteScorchDecal(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteEmber {
    pub(crate) slot: usize,
    pub(crate) idx: usize,
}

#[derive(Component)]
pub(crate) struct SmitePointLight(pub(crate) usize);

#[derive(Component)]
pub(crate) struct SmiteBoltSeg {
    pub(crate) slot: usize,
    pub(crate) seg: usize,
}

pub(crate) struct MiracleAssets {
    pub(crate) unit_annulus: Handle<Mesh>,
    pub(crate) unit_shock_annulus: Handle<Mesh>,
    pub(crate) unit_shock_inner: Handle<Mesh>,
    pub(crate) blessing_cone: Handle<Mesh>,
    pub(crate) blessing_inner_cone: Handle<Mesh>,
    pub(crate) bless_raindrop_mesh: Handle<Mesh>,
    pub(crate) bless_star4_mesh: Handle<Mesh>,
    pub(crate) bless_pool_disc: Handle<Mesh>,
    pub(crate) bless_outer_ring: Handle<Mesh>,
    pub(crate) smite_funnel: Handle<Mesh>,
    pub(crate) smite_outer_ring: Handle<Mesh>,
    pub(crate) smite_outer_edge_ring: Handle<Mesh>,
    pub(crate) smite_bullseye_ring: Handle<Mesh>,
    pub(crate) smite_warning_disc: Handle<Mesh>,
    pub(crate) smite_telegraph_veins: Handle<Mesh>,
    pub(crate) smite_owner_ring: Handle<Mesh>,
    pub(crate) smite_storm_torus: Handle<Mesh>,
    pub(crate) smite_vortex_puff: Handle<Mesh>,
    pub(crate) warning_tri_frame: Handle<Mesh>,
    pub(crate) warning_tri_face: Handle<Mesh>,
    pub(crate) warning_bang_bar: Handle<Mesh>,
    pub(crate) warning_bang_dot: Handle<Mesh>,
    pub(crate) smite_scorch_disc: Handle<Mesh>,
    pub(crate) smite_obsidian_core_disc: Handle<Mesh>,
    pub(crate) smite_fissure_web: Handle<Mesh>,
    pub(crate) smite_fissure_core_web: Handle<Mesh>,
    pub(crate) smite_impact_disc: Handle<Mesh>,
    pub(crate) bolt_core_cyl: Handle<Mesh>,
    pub(crate) bolt_plasma_cyl: Handle<Mesh>,
    pub(crate) bolt_sheath_cyl: Handle<Mesh>,

    pub(crate) bless_outer_cone_mat: Handle<WaterSurfaceMaterial>,
    pub(crate) bless_inner_cone_mat: Handle<WaterSurfaceMaterial>,
    pub(crate) bless_pool_mat: Handle<StandardMaterial>,
    pub(crate) bless_ring_mat: Handle<StandardMaterial>,
    pub(crate) bless_splash_mat: Handle<StandardMaterial>,
    pub(crate) bless_streak_mat: Handle<StandardMaterial>,
    pub(crate) bless_star_core_mat: Handle<StandardMaterial>,
    pub(crate) smite_funnel_mat: Handle<WaterSurfaceMaterial>,
    pub(crate) smite_wash_mat: Handle<StandardMaterial>,
    pub(crate) smite_vein_mat: Handle<StandardMaterial>,
    pub(crate) smite_countdown_mat: Handle<StandardMaterial>,
    pub(crate) smite_storm_mat: Handle<StandardMaterial>,
    pub(crate) smite_vortex_cloud_mat: Handle<StandardMaterial>,
    pub(crate) warning_white_mat: Handle<StandardMaterial>,
    pub(crate) warning_red_mat: Handle<StandardMaterial>,
    pub(crate) smite_shockwave_mat: Handle<StandardMaterial>,
    pub(crate) smite_shockwave_hot_mat: Handle<StandardMaterial>,
    pub(crate) smite_core_mat: Handle<StandardMaterial>,
    pub(crate) smite_plasma_mat: Handle<StandardMaterial>,
    pub(crate) smite_sheath_mat: Handle<StandardMaterial>,
    pub(crate) smite_impact_mat: Handle<StandardMaterial>,
    pub(crate) smite_impact_flash_mat: Handle<StandardMaterial>,
    pub(crate) smite_scorch_mat: Handle<StandardMaterial>,
    pub(crate) smite_obsidian_core_mat: Handle<StandardMaterial>,
    pub(crate) smite_crater_slag_mat: Handle<StandardMaterial>,
    pub(crate) smite_fissure_mat: Handle<StandardMaterial>,
    pub(crate) smite_fissure_core_mat: Handle<StandardMaterial>,
    pub(crate) smite_ember_gold_mat: Handle<StandardMaterial>,
}

fn smoothstep01(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn smite_thunderhead_puff_mesh() -> Mesh {
    let base_sphere = Sphere::new(1.0)
        .mesh()
        .ico(3)
        .expect("subdivisions <= 80 is valid");
    let mut mesh = base_sphere;
    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            let v = Vec3::from_array(*p).normalize_or_zero();
            let crag_a = ops::sin_cos(v.x * 4.6 + v.z * 3.8 + v.y * 2.4).0;
            let crag_b = ops::sin_cos(v.z * 7.4 - v.x * 6.2 + 1.3).1;
            let crag_c = ops::sin_cos(v.x * 11.5 + v.y * 9.2 - v.z * 8.4).0;
            let disp = 1.0 + 0.16 * crag_a + 0.10 * crag_b + 0.055 * crag_c;
            p[0] = v.x * disp;
            p[1] = v.y * disp;
            p[2] = v.z * disp;
            if p[1] < -0.14 {
                let depth = (-0.14 - p[1]).clamp(0.0, 1.15);
                let flare = 1.0 + 0.16 * (depth / 1.15);
                p[0] *= flare;
                p[2] *= flare;
                p[1] = -0.14 - depth * 0.26 + 0.045 * crag_b;
            } else if p[1] > 0.42 {
                let anvil_top = ((p[1] - 0.42) / 0.85).clamp(0.0, 1.0);
                let spread = 1.0 + 0.14 * anvil_top;
                p[0] *= spread;
                p[2] *= spread;
                p[1] = 0.42 + (p[1] - 0.42) * 0.62;
            }
        }
    }
    let mut flat = mesh.with_duplicated_vertices();
    flat.compute_flat_normals();
    let sun = Vec3::new(-0.42, 0.82, 0.38).normalize();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    if let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
    ) = (
        flat.attribute(Mesh::ATTRIBUTE_POSITION),
        flat.attribute(Mesh::ATTRIBUTE_NORMAL),
    ) {
        colors.reserve(positions.len());
        for (pos, n) in positions.iter().zip(normals.iter()) {
            let nv = Vec3::from_array(*n).normalize_or_zero();
            let py = pos[1];
            let radial = (pos[0] * pos[0] + pos[2] * pos[2]).sqrt();
            let crown_t = smoothstep01((py + 0.08) / 0.82);
            let sun_rim = nv.dot(sun).max(0.0).powf(1.65);

            let abyss_crevice = Vec3::new(0.008, 0.005, 0.013);
            let charcoal_indigo = Vec3::new(0.019, 0.009, 0.024);
            let storm_slate_rim = Vec3::new(0.042, 0.024, 0.058);
            let upper = abyss_crevice
                .lerp(charcoal_indigo, 0.35 + 0.65 * crown_t)
                .lerp(storm_slate_rim, sun_rim * (0.28 + 0.62 * crown_t));

            let down_face = smoothstep01((0.18 - nv.y) / 0.78);
            let low_height = 1.0 - smoothstep01((py - 0.08) / 0.48);
            let belly_mask = (down_face * (0.44 + 0.56 * low_height)).clamp(0.0, 1.0);
            let core_focus = (1.0 - smoothstep01((radial - 0.22) / 0.96)) * down_face;

            let smolder_crimson = Vec3::new(1.55, 0.028, 0.0);
            let fiery_scarlet_orange = Vec3::new(4.85, 0.42, 0.008);
            let belly_glow = smolder_crimson.lerp(fiery_scarlet_orange, core_focus.powf(1.20));
            let col = upper.lerp(belly_glow, belly_mask.powf(1.30));
            colors.push([col.x, col.y, col.z, 1.0]);
        }
    }
    if !colors.is_empty() {
        flat.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
    flat
}

pub(crate) fn blessing_density(active_blessings: usize) -> f32 {
    (2.0 / active_blessings.max(1) as f32)
        .sqrt()
        .clamp(0.45, 1.0)
}

pub(crate) fn blessing_multi_attenuation(active_blessings: usize) -> f32 {
    if active_blessings <= 2 {
        1.0
    } else {
        let base = ops::powf(2.0 / active_blessings as f32, 0.95);
        if active_blessings == 3 {
            base
        } else {
            (base * ops::powf(3.0 / active_blessings as f32, 0.95)).clamp(0.11, base)
        }
    }
}

pub(crate) fn blessing_cone_alpha(v: f32) -> f32 {
    if v >= 1.0 {
        return 0.0;
    }
    let lower_soften = 0.75 + 0.25 * smoothstep01(v / 0.28);
    let ground_kiss = 0.68 + 0.32 * smoothstep01(v / 0.055);
    let sky_feather = (1.0 - ops::powf(v, 3.8)).max(0.0) * smoothstep01((1.0 - v) / 0.06);
    BLESS_CONE_PEAK_ALPHA * lower_soften * ground_kiss * sky_feather * smoothstep01(v / 0.020)
}

pub(crate) fn star4_sparkle_mesh(tip_r: f32, waist_r: f32, half_z: f32) -> Mesh {
    let mut ring = [Vec3::ZERO; 8];
    for (k, pt) in ring.iter_mut().enumerate() {
        let ang = k as f32 * PI * 0.25;
        let (s, c) = ops::sin_cos(ang);
        let r = if k % 2 == 0 { tip_r } else { waist_r };
        *pt = Vec3::new(r * c, r * s, 0.0);
    }
    let f_apex = Vec3::new(0.0, 0.0, half_z);
    let b_apex = Vec3::new(0.0, 0.0, -half_z);
    let mut positions = Vec::with_capacity(48);
    let mut indices = Vec::with_capacity(48);
    for k in 0..8 {
        let p0 = ring[k];
        let p1 = ring[(k + 1) % 8];
        let bf = positions.len() as u32;
        positions.extend_from_slice(&[f_apex.to_array(), p0.to_array(), p1.to_array()]);
        indices.extend_from_slice(&[bf, bf + 1, bf + 2]);
        let bb = positions.len() as u32;
        positions.extend_from_slice(&[b_apex.to_array(), p1.to_array(), p0.to_array()]);
        indices.extend_from_slice(&[bb, bb + 1, bb + 2]);
    }
    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

pub(crate) fn golden_raindrop_mesh() -> Mesh {
    let segs = 8_u32;
    let slices: [(f32, f32); 5] = [
        (-0.86, 0.19),
        (-0.62, 0.29),
        (-0.30, 0.22),
        (0.18, 0.12),
        (0.64, 0.052),
    ];
    let stride = segs + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let bot_center = 0_u32;
    positions.push([0.0, -1.0, 0.0]);
    for &(y, r) in &slices {
        for seg in 0..=segs {
            let theta = TAU * seg as f32 / segs as f32;
            let (s, c) = ops::sin_cos(theta);
            positions.push([r * c, y, r * s]);
        }
    }
    let first_ring = 1_u32;
    for seg in 0..segs {
        indices.extend_from_slice(&[bot_center, first_ring + seg, first_ring + seg + 1]);
    }
    for s in 0..(slices.len() as u32 - 1) {
        let row_lo = first_ring + s * stride;
        let row_hi = row_lo + stride;
        for seg in 0..segs {
            let bl = row_lo + seg;
            let br = bl + 1;
            let tl = row_hi + seg;
            let tr = tl + 1;
            indices.extend_from_slice(&[bl, tl, tr, bl, tr, br]);
        }
    }
    let top_center = positions.len() as u32;
    positions.push([0.0, 1.0, 0.0]);
    let last_ring = first_ring + (slices.len() as u32 - 1) * stride;
    for seg in 0..segs {
        indices.extend_from_slice(&[last_ring + seg, top_center, last_ring + seg + 1]);
    }
    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

pub(crate) fn open_frustum_mesh(
    r_top: f32,
    r_bot: f32,
    height: f32,
    segments: u32,
    rings: u32,
) -> Mesh {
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
        let color = [1.0, 0.82 + 0.14 * v, 0.28 + 0.38 * v, alpha];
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

pub(crate) fn smite_funnel_frustum_mesh(
    r_top: f32,
    r_bot: f32,
    height: f32,
    segments: u32,
    rings: u32,
) -> Mesh {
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
        let r = r_bot + (r_top - r_bot) * ops::powf(v, 0.78);
        let alpha = if v >= 1.0 {
            0.0
        } else {
            0.105 * smoothstep01(v / 0.04) * (1.0 - smoothstep01((v - 0.18) / 0.72))
        };
        let color = [1.0, 0.025 + 0.015 * v, 0.004, alpha];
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

pub(crate) fn chamfered_warning_triangle_mesh(
    circumradius: f32,
    chamfer: f32,
    thickness: f32,
) -> Mesh {
    let hz = 0.5 * thickness;
    let corners = [90.0_f32, 210.0, 330.0].map(|deg| {
        let (s, c) = ops::sin_cos(deg.to_radians());
        Vec2::new(circumradius * c, circumradius * s)
    });
    let mut poly = Vec::with_capacity(6);
    for i in 0..3 {
        let prev = corners[(i + 2) % 3];
        let curr = corners[i];
        let next = corners[(i + 1) % 3];
        poly.push(curr.lerp(prev, chamfer));
        poly.push(curr.lerp(next, chamfer));
    }

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let push_tri =
        |positions: &mut Vec<[f32; 3]>, indices: &mut Vec<u32>, p0: Vec3, p1: Vec3, p2: Vec3| {
            let base = positions.len() as u32;
            positions.extend_from_slice(&[p0.to_array(), p1.to_array(), p2.to_array()]);
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        };

    let n = poly.len();
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        push_tri(
            &mut positions,
            &mut indices,
            Vec3::new(0.0, 0.0, hz),
            Vec3::new(a.x, a.y, hz),
            Vec3::new(b.x, b.y, hz),
        );
        push_tri(
            &mut positions,
            &mut indices,
            Vec3::new(0.0, 0.0, -hz),
            Vec3::new(b.x, b.y, -hz),
            Vec3::new(a.x, a.y, -hz),
        );
        let fa = Vec3::new(a.x, a.y, hz);
        let fb = Vec3::new(b.x, b.y, hz);
        let bb = Vec3::new(b.x, b.y, -hz);
        let ba = Vec3::new(a.x, a.y, -hz);
        let base = positions.len() as u32;
        positions.extend_from_slice(&[fa.to_array(), ba.to_array(), bb.to_array(), fb.to_array()]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

fn radial_gradient_disc_mesh<F>(radius: f32, rings: u32, segments: u32, color_at: F) -> Mesh
where
    F: Fn(f32, f32) -> [f32; 4],
{
    let stride = segments + 1;
    let v_count = ((rings + 1) * stride) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut colors = Vec::with_capacity(v_count);
    let mut indices = Vec::with_capacity((rings * segments * 6) as usize);

    for ring in 0..=rings {
        let rt = ring as f32 / rings as f32;
        let r = radius * rt;
        for seg in 0..=segments {
            let theta = TAU * seg as f32 / segments as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            positions.push([r * cos_a, 0.0, r * sin_a]);
            normals.push([0.0, 1.0, 0.0]);
            colors.push(color_at(rt, theta));
        }
    }
    for ring in 0..rings {
        let row0 = ring * stride;
        let row1 = row0 + stride;
        for seg in 0..segments {
            let a = row0 + seg;
            let b = row1 + seg;
            indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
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

pub(crate) fn lightning_vein_web_mesh(
    radius: f32,
    vein_count: u32,
    base_half_w: f32,
    include_rune_arcs: bool,
) -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut push_flat_ribbon = |p0: Vec2, p1: Vec2, hw0: f32, hw1: f32| {
        let dir = (p1 - p0).normalize_or_zero();
        if dir.length_squared() < 0.25 {
            return;
        }
        let perp = Vec2::new(-dir.y, dir.x);
        let v0 = p0 + perp * hw0;
        let v1 = p0 - perp * hw0;
        let v2 = p1 - perp * hw1;
        let v3 = p1 + perp * hw1;
        let base = positions.len() as u32;
        positions.extend_from_slice(&[
            [v0.x, 0.0, v0.y],
            [v1.x, 0.0, v1.y],
            [v2.x, 0.0, v2.y],
            [v3.x, 0.0, v3.y],
        ]);
        normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    let steps = 7_u32;
    for b in 0..vein_count {
        let base_ang = b as f32 * TAU / vein_count as f32 + 0.18;
        let mut pts = [Vec2::ZERO; 8];
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let r = radius * (0.09 + 0.87 * t);
            let jag = if k == 0 || k == steps {
                0.0
            } else {
                0.15 * bolt_hash(b, k, 17, 43) * (1.0 - 0.35 * t)
            };
            let (s, c) = ops::sin_cos(base_ang + jag);
            pts[k as usize] = Vec2::new(r * c, r * s);
        }
        for k in 0..steps as usize {
            let t0 = k as f32 / steps as f32;
            let t1 = (k + 1) as f32 / steps as f32;
            let w0 = base_half_w * (1.18 - 0.72 * t0);
            let w1 = base_half_w * (1.18 - 0.72 * t1);
            push_flat_ribbon(pts[k], pts[k + 1], w0, w1);
        }

        let fork_start = pts[3];
        let side = if b % 2 == 0 { 1.0 } else { -1.0 };
        let fork_ang = base_ang + side * 0.42;
        let (fs1, fc1) = ops::sin_cos(fork_ang + 0.08 * bolt_hash(b, 81, 13, 7));
        let fork_mid = Vec2::new(radius * 0.68 * fc1, radius * 0.68 * fs1);
        let (fs2, fc2) = ops::sin_cos(fork_ang + side * 0.14);
        let fork_tip = Vec2::new(radius * 0.90 * fc2, radius * 0.90 * fs2);
        push_flat_ribbon(fork_start, fork_mid, base_half_w * 0.72, base_half_w * 0.46);
        push_flat_ribbon(fork_mid, fork_tip, base_half_w * 0.46, base_half_w * 0.18);
    }

    if include_rune_arcs {
        for &(r_frac, arc_count, segs) in &[(0.52_f32, 6_u32, 5_u32), (0.78_f32, 8_u32, 5_u32)] {
            let r_base = radius * r_frac;
            let sector = TAU / arc_count as f32;
            for a in 0..arc_count {
                let a0 = a as f32 * sector + 0.12 * sector;
                let a1 = (a + 1) as f32 * sector - 0.18 * sector;
                let mut prev = Vec2::ZERO;
                for s in 0..=segs {
                    let st = s as f32 / segs as f32;
                    let ang = a0 + (a1 - a0) * st;
                    let r_jag =
                        r_base + 1.45 * bolt_hash(a + 11, s + 5, (r_frac * 100.0) as u32, 31);
                    let (sn, cs) = ops::sin_cos(ang);
                    let curr = Vec2::new(r_jag * cs, r_jag * sn);
                    if s > 0 {
                        push_flat_ribbon(prev, curr, base_half_w * 0.68, base_half_w * 0.68);
                    }
                    prev = curr;
                }
            }
        }
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

pub(crate) fn init_miracle_assets(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    water_materials: &mut Assets<WaterSurfaceMaterial>,
) -> MiracleAssets {
    let bless_pool_disc = meshes.add(radial_gradient_disc_mesh(
        BLESS_RADIUS * 1.02,
        16,
        56,
        |rt, _| {
            let radial_pool = (1.0 - rt * rt).max(0.0).powf(1.38) * 0.23;
            let soft_edge_kiss = (1.0 - ((rt - 0.90).abs() / 0.10).min(1.0)).powi(2) * 0.09;
            let alpha = (radial_pool + soft_edge_kiss) * smoothstep01((1.0 - rt) / 0.12);
            [1.0, 0.74, 0.12, alpha]
        },
    ));

    let smite_warning_disc =
        meshes.add(radial_gradient_disc_mesh(SMITE_RADIUS, 16, 64, |rt, th| {
            let rim_glow = smoothstep01((rt - 0.64) / 0.34);
            let center_glow = (1.0 - (rt / 0.34).min(1.0)).powi(2);
            let pulse_rip = 0.5 + 0.5 * ops::sin_cos(rt * 18.0 + ops::sin_cos(th * 6.0).0).0;
            let alpha = (0.15 + 0.15 * rim_glow + 0.08 * center_glow + 0.03 * pulse_rip)
                .clamp(0.0, 0.34)
                * smoothstep01((1.01 - rt) / 0.03);
            [0.88, 0.015, 0.004, alpha]
        }));

    let smite_scorch_disc = meshes.add(radial_gradient_disc_mesh(52.0, 24, 72, |rt, th| {
        let jag = 0.068 * ops::sin_cos(th * 9.0).0
            + 0.050 * ops::sin_cos(th * 15.0 + 1.1).1
            + 0.034 * ops::sin_cos(th * 23.0 - 0.6).0;
        let eff_r = (rt + jag * rt).clamp(0.0, 1.0);
        let core_hold = 1.0 - smoothstep01((eff_r - 0.87) / 0.12);
        let rim_soot = smoothstep01((eff_r - 0.74) / 0.22);
        let col = Vec3::new(0.001, 0.001, 0.001).lerp(Vec3::new(0.012, 0.005, 0.004), rim_soot);
        let alpha = (0.996 * core_hold).clamp(0.0, 0.996) * smoothstep01((1.0 - eff_r) / 0.04);
        [col.x, col.y, col.z, alpha]
    }));

    let smite_obsidian_core_disc = meshes.add(radial_gradient_disc_mesh(45.2, 16, 72, |rt, th| {
        let jag = 0.075 * ops::sin_cos(th * 9.0).0
            + 0.055 * ops::sin_cos(th * 15.0 + 1.1).1
            + 0.038 * ops::sin_cos(th * 23.0 - 0.6).0;
        let eff_r = rt + jag * rt;
        let alpha = if eff_r <= 0.95 { 1.0 } else { 0.0 };
        [1.0, 1.0, 1.0, alpha]
    }));

    MiracleAssets {
        unit_annulus: meshes.add(Annulus::new(0.895, 1.0)),
        unit_shock_annulus: meshes.add(Annulus::new(0.885, 1.0)),
        unit_shock_inner: meshes.add(Annulus::new(0.85, 1.0)),
        blessing_cone: meshes.add(open_frustum_mesh(
            BLESS_CONE_TOP_RADIUS,
            BLESS_RADIUS * 0.92,
            BLESS_CONE_HEIGHT,
            32,
            20,
        )),
        blessing_inner_cone: meshes.add(open_frustum_mesh(
            BLESS_CONE_TOP_RADIUS * 0.58,
            BLESS_RADIUS * 0.54,
            BLESS_CONE_HEIGHT,
            24,
            18,
        )),
        bless_raindrop_mesh: meshes.add(golden_raindrop_mesh()),
        bless_star4_mesh: meshes.add(star4_sparkle_mesh(1.0, 0.19, 0.22)),
        bless_pool_disc,
        bless_outer_ring: meshes.add(Annulus::new(BLESS_RADIUS - 1.35, BLESS_RADIUS)),
        smite_funnel: meshes.add(smite_funnel_frustum_mesh(3.2, 11.4, 1.0, 24, 14)),
        smite_outer_ring: meshes.add(Annulus::new(45.8, SMITE_RADIUS)),
        smite_outer_edge_ring: meshes.add(Annulus::new(47.4, 48.5)),
        smite_bullseye_ring: meshes.add(Annulus::new(3.8, 5.8)),
        smite_warning_disc,
        smite_telegraph_veins: meshes.add(lightning_vein_web_mesh(SMITE_RADIUS, 8, 0.68, true)),
        smite_owner_ring: meshes.add(Annulus::new(
            SMITE_OWNER_RING_RADIUS - 2.1,
            SMITE_OWNER_RING_RADIUS,
        )),
        smite_storm_torus: meshes.add(faceted(
            Torus::new(21.0, 24.6)
                .mesh()
                .minor_resolution(8)
                .major_resolution(28)
                .build(),
        )),
        smite_vortex_puff: meshes.add(smite_thunderhead_puff_mesh()),
        warning_tri_frame: meshes.add(chamfered_warning_triangle_mesh(13.2, 0.11, 0.90)),
        warning_tri_face: meshes.add(chamfered_warning_triangle_mesh(10.0, 0.11, 1.34)),
        warning_bang_bar: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 1.38,
                radius_bottom: 0.72,
                height: 6.4,
            }
            .mesh()
            .resolution(8)
            .build(),
        )),
        warning_bang_dot: meshes.add(faceted(
            Cylinder::new(1.18, 1.85).mesh().resolution(10).build(),
        )),
        smite_scorch_disc,
        smite_obsidian_core_disc,
        smite_fissure_web: meshes.add(lightning_vein_web_mesh(46.2, 8, 1.34, false)),
        smite_fissure_core_web: meshes.add(lightning_vein_web_mesh(42.5, 8, 0.54, false)),
        smite_impact_disc: meshes.add(Circle::new(4.2)),
        bolt_core_cyl: meshes.add(faceted(
            Cylinder::new(0.46, 1.12).mesh().resolution(8).build(),
        )),
        bolt_plasma_cyl: meshes.add(faceted(
            Cylinder::new(1.64, 1.09).mesh().resolution(8).build(),
        )),
        bolt_sheath_cyl: meshes.add(faceted(
            Cylinder::new(2.98, 1.05).mesh().resolution(8).build(),
        )),

        bless_outer_cone_mat: water_materials.add(WaterSurfaceMaterial::blessing_cone(0.0, 1.0)),
        bless_inner_cone_mat: water_materials.add(WaterSurfaceMaterial::blessing_cone(2.15, 0.84)),
        bless_pool_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.85, 1.12, 0.14, 0.64)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        bless_ring_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(255, 198, 32, 178),
            emissive: LinearRgba::rgb(6.4, 4.0, 0.32),
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        bless_splash_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(255, 224, 88, 128),
            emissive: LinearRgba::rgb(5.8, 3.6, 0.34),
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        bless_streak_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(255, 174, 12, 244),
            emissive: LinearRgba::rgb(12.4, 6.8, 0.28),
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        bless_star_core_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 218, 96),
            emissive: LinearRgba::rgb(15.5, 9.6, 1.15),
            ..default()
        }),
        smite_funnel_mat: water_materials.add(WaterSurfaceMaterial::smite_funnel(0.0, 0.72)),
        smite_wash_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.65, 0.012, 0.0, 1.0)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_vein_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(2.35, 0.014, 0.0, 1.0)),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_countdown_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(3.6, 0.65, 0.08, 1.0)),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_storm_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(38, 12, 24, 188),
            emissive: LinearRgba::rgb(1.4, 0.010, 0.0),
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        smite_vortex_cloud_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            ..default()
        }),
        warning_white_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(3.6, 3.4, 3.0, 1.0)),
            unlit: true,
            ..default()
        }),
        warning_red_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.95, 0.010, 0.0, 1.0)),
            unlit: true,
            ..default()
        }),
        smite_shockwave_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(2.45, 0.014, 0.0, 0.96)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_shockwave_hot_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(4.2, 2.2, 0.45, 0.96)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_core_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(3.9, 3.55, 2.95, 1.0)),
            unlit: true,
            ..default()
        }),
        smite_plasma_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(2.48, 0.012, 0.0, 0.96)),
            alpha_mode: AlphaMode::Blend,
            cull_mode: Some(Face::Front),
            unlit: true,
            ..default()
        }),
        smite_sheath_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(1.48, 0.004, 0.0, 0.64)),
            alpha_mode: AlphaMode::Blend,
            cull_mode: Some(Face::Front),
            unlit: true,
            ..default()
        }),
        smite_impact_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(2.55, 0.015, 0.0, 0.84)),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_impact_flash_mat: materials.add(StandardMaterial {
            base_color: Color::LinearRgba(LinearRgba::new(4.8, 4.1, 3.1, 1.0)),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_scorch_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_obsidian_core_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(3, 2, 4),
            alpha_mode: AlphaMode::Mask(0.5),
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_crater_slag_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(10, 7, 10),
            perceptual_roughness: 0.96,
            reflectance: 0.04,
            ..default()
        }),
        smite_fissure_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(224, 10, 4),
            emissive: LinearRgba::rgb(7.4, 0.045, 0.006),
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_fissure_core_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 228, 142),
            emissive: LinearRgba::rgb(18.5, 7.6, 0.85),
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
        smite_ember_gold_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(24.0, 15.5, 2.6),
            ..default()
        }),
    }
}

pub(crate) fn spawn_blessing_slot(commands: &mut Commands, art: &Art, slot: usize) {
    let ma = art.miracles.as_ref().expect("miracle assets initialized");
    commands
        .spawn((
            BlessingVfx(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|vfx| {
            vfx.spawn((
                BlessingPointLight(slot),
                PointLight {
                    color: Color::srgb(1.0, 0.82, 0.28),
                    intensity: 0.0,
                    range: 96.0,
                    radius: 4.5,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 16.5, 0.0),
            ));

            vfx.spawn((
                BlessingCone(slot),
                Mesh3d(ma.blessing_cone.clone()),
                MeshMaterial3d(ma.bless_outer_cone_mat.clone()),
                Transform::default(),
                NotShadowCaster,
            ))
            .with_children(|cone| {
                cone.spawn((
                    Mesh3d(ma.blessing_inner_cone.clone()),
                    MeshMaterial3d(ma.bless_inner_cone_mat.clone()),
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
                    Mesh3d(ma.bless_pool_disc.clone()),
                    MeshMaterial3d(ma.bless_pool_mat.clone()),
                    Transform::from_xyz(0.0, -0.02, 0.0),
                    NotShadowCaster,
                ));
                rings.spawn((
                    Mesh3d(ma.bless_outer_ring.clone()),
                    MeshMaterial3d(ma.bless_ring_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                rings.spawn((
                    BlessingSplashRing(slot),
                    Mesh3d(ma.unit_shock_annulus.clone()),
                    MeshMaterial3d(ma.bless_splash_mat.clone()),
                    Transform::from_xyz(0.0, 0.03, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::new(20.0, 20.0, 1.0)),
                    NotShadowCaster,
                ));
                rings
                    .spawn((
                        BlessingSunMandala(slot),
                        Transform::from_xyz(0.0, 0.05, 0.0),
                        Visibility::default(),
                    ))
                    .with_children(|sun| {
                        for k in 0..8 {
                            let ang = k as f32 * TAU / 8.0;
                            let (s, c) = ops::sin_cos(ang);
                            let r = BLESS_RADIUS - 2.6;
                            sun.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.bless_splash_mat.clone()),
                                Transform::from_xyz(r * c, 0.0, r * s)
                                    .with_rotation(
                                        Quat::from_rotation_y(-ang)
                                            * Quat::from_rotation_x(-FRAC_PI_2),
                                    )
                                    .with_scale(Vec3::new(1.85, 3.1, 0.55)),
                                NotShadowCaster,
                            ));
                        }
                    });
            });

            for mote in 0..BLESS_MOTES {
                let is_star = mote % 3 == 0;
                if is_star {
                    vfx.spawn((
                        BlessingMote { slot, mote },
                        Mesh3d(ma.bless_star4_mesh.clone()),
                        MeshMaterial3d(ma.bless_streak_mat.clone()),
                        Transform::from_scale(Vec3::splat(2.4)),
                        NotShadowCaster,
                    ))
                    .with_children(|star| {
                        star.spawn((
                            Mesh3d(ma.bless_star4_mesh.clone()),
                            MeshMaterial3d(ma.bless_star_core_mat.clone()),
                            Transform::from_scale(Vec3::new(0.50, 0.50, 1.45)),
                            NotShadowCaster,
                        ));
                    });
                } else {
                    vfx.spawn((
                        BlessingMote { slot, mote },
                        Mesh3d(ma.bless_raindrop_mesh.clone()),
                        MeshMaterial3d(ma.bless_streak_mat.clone()),
                        Transform::from_scale(Vec3::new(1.15, 5.4, 1.15)),
                        NotShadowCaster,
                    ))
                    .with_children(|drop| {
                        drop.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(ma.bless_star_core_mat.clone()),
                            Transform::from_xyz(0.0, -0.58, 0.0)
                                .with_scale(Vec3::new(0.19, 0.34, 0.19)),
                            NotShadowCaster,
                        ));
                    });
                }
            }
        });
}

pub(crate) fn spawn_smite_slot(commands: &mut Commands, art: &Art, slot: usize) {
    let ma = art.miracles.as_ref().expect("miracle assets initialized");
    commands
        .spawn((SmiteVfx(slot), Transform::default(), Visibility::default()))
        .with_children(|vfx| {
            vfx.spawn((
                SmitePointLight(slot),
                PointLight {
                    color: Color::srgb(1.0, 0.07, 0.02),
                    intensity: 0.0,
                    range: 108.0,
                    radius: 5.0,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_xyz(0.0, 16.0, 0.0),
            ));

            vfx.spawn((
                SmiteTelegraph(slot),
                Transform::from_xyz(0.0, 0.55, 0.0),
                Visibility::Hidden,
            ))
            .with_children(|tele| {
                tele.spawn((
                    Mesh3d(ma.smite_warning_disc.clone()),
                    MeshMaterial3d(ma.smite_wash_mat.clone()),
                    Transform::from_xyz(0.0, -0.04, 0.0),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(ma.smite_telegraph_veins.clone()),
                    MeshMaterial3d(ma.smite_vein_mat.clone()),
                    Transform::from_xyz(0.0, 0.01, 0.0),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(ma.smite_outer_ring.clone()),
                    MeshMaterial3d(art.smite_danger_mat.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(ma.smite_outer_edge_ring.clone()),
                    MeshMaterial3d(ma.smite_countdown_mat.clone()),
                    Transform::from_xyz(0.0, 0.02, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    SmiteOwnerRing(slot),
                    Mesh3d(ma.smite_owner_ring.clone()),
                    MeshMaterial3d(art.smite_danger_mat.clone()),
                    Transform::from_xyz(0.0, 0.025, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                tele.spawn((
                    Mesh3d(ma.smite_bullseye_ring.clone()),
                    MeshMaterial3d(ma.smite_countdown_mat.clone()),
                    Transform::from_xyz(0.0, 0.035, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    NotShadowCaster,
                ));
                for k in 0..8 {
                    let ang = k as f32 * TAU / 8.0;
                    let (s, c) = ops::sin_cos(ang);
                    tele.spawn((
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(art.smite_danger_mat.clone()),
                        Transform::from_xyz(
                            (SMITE_RADIUS - 1.2) * c,
                            0.35,
                            (SMITE_RADIUS - 1.2) * s,
                        )
                        .with_rotation(Quat::from_rotation_y(-ang))
                        .with_scale(Vec3::new(2.4, 0.85, 1.15)),
                        NotShadowCaster,
                    ));
                }
                for idx in 0..SMITE_PERIMETER_SPARKS {
                    tele.spawn((
                        SmitePerimeterSpark { slot, idx },
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(if idx % 3 == 0 {
                            ma.smite_countdown_mat.clone()
                        } else {
                            art.smite_danger_mat.clone()
                        }),
                        Transform::from_scale(Vec3::splat(1.2)),
                        NotShadowCaster,
                    ));
                }
                tele.spawn((
                    SmiteCountdownRing(slot),
                    Mesh3d(ma.unit_annulus.clone()),
                    MeshMaterial3d(ma.smite_countdown_mat.clone()),
                    Transform::from_xyz(0.0, 0.055, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::new(SMITE_RADIUS, SMITE_RADIUS, 1.0)),
                    NotShadowCaster,
                ));

                tele.spawn((
                    SmiteStormCrown(slot),
                    Transform::from_xyz(0.0, 38.0, 0.0),
                    Visibility::default(),
                ))
                .with_children(|storm| {
                    storm.spawn((
                        Mesh3d(ma.smite_storm_torus.clone()),
                        MeshMaterial3d(ma.smite_storm_mat.clone()),
                        Transform::from_scale(Vec3::new(1.0, 0.42, 1.0)),
                        NotShadowCaster,
                    ));
                    for w in 0..6 {
                        let wa = w as f32 * TAU / 6.0;
                        let (ws, wc) = ops::sin_cos(wa);
                        storm.spawn((
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(ma.smite_storm_mat.clone()),
                            Transform::from_xyz(18.5 * wc, (w % 2) as f32 * 1.4 - 0.7, 18.5 * ws)
                                .with_scale(Vec3::new(6.8, 2.4, 5.4)),
                            NotShadowCaster,
                        ));
                        storm.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.smite_danger_mat.clone()),
                            Transform::from_xyz(22.5 * wc, -1.2, 22.5 * ws)
                                .with_rotation(Quat::from_rotation_z(0.55))
                                .with_scale(Vec3::new(0.75, 2.3, 0.75)),
                            NotShadowCaster,
                        ));
                    }
                });

                tele.spawn((
                    SmiteBeacon(slot),
                    Transform::from_xyz(0.0, 15.2, 4.5).with_rotation(Quat::from_rotation_x(-0.28)),
                    Visibility::default(),
                ))
                .with_children(|beacon| {
                    beacon.spawn((
                        Mesh3d(ma.warning_tri_frame.clone()),
                        MeshMaterial3d(ma.warning_white_mat.clone()),
                        Transform::default(),
                        NotShadowCaster,
                    ));
                    beacon.spawn((
                        Mesh3d(ma.warning_tri_face.clone()),
                        MeshMaterial3d(ma.warning_red_mat.clone()),
                        Transform::default(),
                        NotShadowCaster,
                    ));
                    beacon.spawn((
                        Mesh3d(ma.warning_bang_bar.clone()),
                        MeshMaterial3d(ma.warning_white_mat.clone()),
                        Transform::from_xyz(0.0, 1.85, 0.0).with_scale(Vec3::new(1.0, 1.0, 1.32)),
                        NotShadowCaster,
                    ));
                    beacon.spawn((
                        Mesh3d(ma.warning_bang_dot.clone()),
                        MeshMaterial3d(ma.warning_white_mat.clone()),
                        Transform::from_xyz(0.0, -2.95, 0.0)
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        NotShadowCaster,
                    ));
                });
            });

            vfx.spawn((SmiteFlash(slot), Transform::default(), Visibility::Hidden))
                .with_children(|flash| {
                    flash.spawn((
                        SmiteFunnel(slot),
                        Mesh3d(ma.smite_funnel.clone()),
                        MeshMaterial3d(ma.smite_funnel_mat.clone()),
                        Transform::default(),
                        NotShadowCaster,
                    ));

                    flash
                        .spawn((
                            SmiteApexBurst(slot),
                            Transform::from_xyz(0.0, 95.0, 0.0),
                            Visibility::default(),
                        ))
                        .with_children(|apex| {
                            const CLOUD_PUFFS: [(Vec3, Vec3, f32); 14] = [
                                (Vec3::new(0.0, 0.4, 0.8), Vec3::new(13.6, 5.2, 10.6), 0.0),
                                (Vec3::new(-10.8, 0.2, 2.4), Vec3::new(10.8, 4.6, 8.6), 0.45),
                                (Vec3::new(11.2, 0.1, 2.0), Vec3::new(10.6, 4.5, 8.4), -0.38),
                                (Vec3::new(0.4, 0.6, -6.2), Vec3::new(11.8, 4.8, 8.8), 0.82),
                                (Vec3::new(-7.4, 4.4, 1.4), Vec3::new(11.6, 6.2, 9.2), -0.55),
                                (Vec3::new(7.6, 4.6, 1.0), Vec3::new(11.8, 6.4, 9.4), 0.62),
                                (Vec3::new(-14.8, 4.2, -1.6), Vec3::new(9.6, 5.4, 8.0), 1.10),
                                (Vec3::new(15.0, 4.3, -1.2), Vec3::new(9.4, 5.2, 7.8), -0.95),
                                (Vec3::new(0.0, 8.6, 0.4), Vec3::new(16.8, 6.8, 12.2), 0.24),
                                (
                                    Vec3::new(-13.8, 8.2, 1.2),
                                    Vec3::new(13.8, 5.8, 10.2),
                                    -0.72,
                                ),
                                (Vec3::new(14.2, 8.4, 0.8), Vec3::new(13.6, 6.0, 10.0), 0.88),
                                (Vec3::new(-21.5, 8.0, -0.8), Vec3::new(10.2, 4.4, 8.2), 1.35),
                                (Vec3::new(21.8, 8.1, -0.6), Vec3::new(10.0, 4.3, 8.0), -1.25),
                                (
                                    Vec3::new(-2.4, 11.4, -0.6),
                                    Vec3::new(12.4, 5.6, 9.6),
                                    -0.32,
                                ),
                            ];
                            for (pos, sc_w, yaw) in CLOUD_PUFFS {
                                apex.spawn((
                                    Mesh3d(ma.smite_vortex_puff.clone()),
                                    MeshMaterial3d(ma.smite_vortex_cloud_mat.clone()),
                                    Transform::from_translation(pos)
                                        .with_rotation(Quat::from_rotation_y(yaw))
                                        .with_scale(sc_w),
                                    NotShadowCaster,
                                ));
                            }
                            for w in 0..6 {
                                let wa = w as f32 * TAU / 6.0 + 0.26;
                                let (ws, wc) = ops::sin_cos(wa);
                                let use_core = w % 2 == 0;
                                apex.spawn((
                                    Mesh3d(art.octahedron.clone()),
                                    MeshMaterial3d(if use_core {
                                        ma.smite_core_mat.clone()
                                    } else {
                                        ma.smite_plasma_mat.clone()
                                    }),
                                    Transform::from_xyz(12.8 * wc, -2.4, 9.4 * ws + 1.4)
                                        .with_rotation(Quat::from_euler(
                                            EulerRot::XYZ,
                                            0.42 * ws,
                                            wa,
                                            0.68 * wc,
                                        ))
                                        .with_scale(if use_core {
                                            Vec3::new(0.72, 4.0, 0.72)
                                        } else {
                                            Vec3::new(1.12, 5.0, 1.12)
                                        }),
                                    NotShadowCaster,
                                ));
                            }
                            apex.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_plasma_mat.clone()),
                                Transform::from_xyz(0.0, -2.6, 2.8)
                                    .with_scale(Vec3::new(11.2, 8.4, 3.2)),
                                NotShadowCaster,
                            ));
                            apex.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_core_mat.clone()),
                                Transform::from_xyz(0.0, -2.6, 3.2)
                                    .with_rotation(Quat::from_rotation_z(PI * 0.25))
                                    .with_scale(Vec3::new(5.8, 5.8, 2.8)),
                                NotShadowCaster,
                            ));
                        });

                    flash
                        .spawn((
                            SmiteEntryFlare(slot),
                            Transform::from_xyz(0.0, 76.0, 0.0),
                            Visibility::default(),
                        ))
                        .with_children(|flare| {
                            flare.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_plasma_mat.clone()),
                                Transform::from_xyz(0.0, 0.6, 2.4)
                                    .with_scale(Vec3::new(14.4, 12.6, 3.2)),
                                NotShadowCaster,
                            ));
                            flare.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(art.smite_danger_mat.clone()),
                                Transform::from_xyz(0.0, 0.6, 2.6)
                                    .with_rotation(Quat::from_rotation_z(PI * 0.25))
                                    .with_scale(Vec3::new(11.0, 11.0, 2.8)),
                                NotShadowCaster,
                            ));
                            flare.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_impact_flash_mat.clone()),
                                Transform::from_xyz(0.0, 0.8, 2.9)
                                    .with_scale(Vec3::new(8.6, 8.6, 3.4)),
                                NotShadowCaster,
                            ));
                            flare.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_core_mat.clone()),
                                Transform::from_xyz(0.0, 0.8, 3.1)
                                    .with_rotation(Quat::from_rotation_z(PI * 0.25))
                                    .with_scale(Vec3::new(6.2, 6.2, 3.6)),
                                NotShadowCaster,
                            ));
                            flare.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_impact_flash_mat.clone()),
                                Transform::from_xyz(0.0, 1.0, 1.2)
                                    .with_rotation(Quat::from_rotation_y(FRAC_PI_2))
                                    .with_scale(Vec3::new(9.2, 10.8, 2.8)),
                                NotShadowCaster,
                            ));
                            for sp in 0..8 {
                                let ang = sp as f32 * TAU / 8.0 + 0.22;
                                let (sa, ca) = ops::sin_cos(ang);
                                let is_hot = sp % 2 == 0;
                                flare.spawn((
                                    Mesh3d(art.octahedron.clone()),
                                    MeshMaterial3d(if is_hot {
                                        ma.smite_core_mat.clone()
                                    } else {
                                        art.smite_danger_mat.clone()
                                    }),
                                    Transform::from_xyz(
                                        6.4 * ca,
                                        2.2 + (sp % 3) as f32 * 0.9,
                                        5.2 * sa + 1.4,
                                    )
                                    .with_rotation(Quat::from_euler(
                                        EulerRot::XYZ,
                                        0.55 * sa,
                                        ang,
                                        -0.62 * ca,
                                    ))
                                    .with_scale(if is_hot {
                                        Vec3::new(0.82, 4.4, 0.82)
                                    } else {
                                        Vec3::new(1.08, 5.4, 1.08)
                                    }),
                                    NotShadowCaster,
                                ));
                            }
                        });

                    flash
                        .spawn((
                            SmiteScorchDecal(slot),
                            Transform::from_xyz(0.0, 0.52, 0.0),
                            Visibility::default(),
                        ))
                        .with_children(|decal| {
                            decal.spawn((
                                Mesh3d(ma.smite_scorch_disc.clone()),
                                MeshMaterial3d(ma.smite_scorch_mat.clone()),
                                Transform::default(),
                                NotShadowCaster,
                            ));
                            decal.spawn((
                                Mesh3d(ma.smite_obsidian_core_disc.clone()),
                                MeshMaterial3d(ma.smite_obsidian_core_mat.clone()),
                                Transform::from_xyz(0.0, 0.02, 0.0),
                                NotShadowCaster,
                            ));
                            decal.spawn((
                                Mesh3d(ma.smite_fissure_web.clone()),
                                MeshMaterial3d(ma.smite_fissure_mat.clone()),
                                Transform::from_xyz(0.0, 0.055, 0.0),
                                NotShadowCaster,
                            ));
                            decal.spawn((
                                Mesh3d(ma.smite_fissure_core_web.clone()),
                                MeshMaterial3d(ma.smite_fissure_core_mat.clone()),
                                Transform::from_xyz(0.0, 0.08, 0.0),
                                NotShadowCaster,
                            ));
                            for k in 0..14 {
                                let ang = k as f32 * TAU / 14.0 + 0.16;
                                let (sa, ca) = ops::sin_cos(ang);
                                let r_slag = 43.2 + (k % 3) as f32 * 1.9;
                                let w_slag = 4.2 + (k % 2) as f32 * 1.5;
                                decal.spawn((
                                    Mesh3d(art.ico1.clone()),
                                    MeshMaterial3d(ma.smite_crater_slag_mat.clone()),
                                    Transform::from_xyz(r_slag * ca, 0.64, r_slag * sa)
                                        .with_rotation(Quat::from_euler(
                                            EulerRot::YXZ,
                                            -ang,
                                            0.24,
                                            0.18,
                                        ))
                                        .with_scale(Vec3::new(w_slag * 0.82, 1.12, w_slag)),
                                    NotShadowCaster,
                                ));
                            }
                        });

                    flash.spawn((
                        SmiteShockwave(slot),
                        Mesh3d(ma.unit_shock_annulus.clone()),
                        MeshMaterial3d(ma.smite_shockwave_mat.clone()),
                        Transform::from_xyz(0.0, 0.55, 0.0)
                            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                            .with_scale(Vec3::new(20.0, 20.0, 1.0)),
                        NotShadowCaster,
                    ));
                    flash.spawn((
                        SmiteShockwaveSecondary(slot),
                        Mesh3d(ma.unit_shock_inner.clone()),
                        MeshMaterial3d(ma.smite_shockwave_hot_mat.clone()),
                        Transform::from_xyz(0.0, 0.62, 0.0)
                            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                            .with_scale(Vec3::new(14.0, 14.0, 1.0)),
                        NotShadowCaster,
                    ));

                    flash
                        .spawn((
                            SmiteImpactGlow(slot),
                            Mesh3d(ma.smite_impact_disc.clone()),
                            MeshMaterial3d(ma.smite_impact_mat.clone()),
                            Transform::from_xyz(0.0, 0.66, 0.0)
                                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                            NotShadowCaster,
                        ))
                        .with_children(|impact| {
                            impact.spawn((
                                Mesh3d(ma.smite_impact_disc.clone()),
                                MeshMaterial3d(ma.smite_impact_flash_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 0.05).with_scale(Vec3::splat(0.56)),
                                NotShadowCaster,
                            ));
                            impact.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_impact_flash_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 0.12)
                                    .with_scale(Vec3::new(8.8, 8.8, 2.2)),
                                NotShadowCaster,
                            ));
                            impact.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_core_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 0.18)
                                    .with_rotation(Quat::from_rotation_z(PI * 0.25))
                                    .with_scale(Vec3::new(6.4, 6.4, 3.0)),
                                NotShadowCaster,
                            ));
                            impact.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(ma.smite_impact_flash_mat.clone()),
                                Transform::from_xyz(0.0, 0.0, 4.2)
                                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
                                    .with_scale(Vec3::new(8.4, 11.2, 2.2)),
                                NotShadowCaster,
                            ));
                        });

                    for idx in 0..SMITE_EMBER_COUNT {
                        let mat = if idx % 2 == 0 {
                            ma.smite_ember_gold_mat.clone()
                        } else if idx % 4 == 1 {
                            art.smite_danger_mat.clone()
                        } else {
                            ma.smite_fissure_mat.clone()
                        };
                        flash.spawn((
                            SmiteEmber { slot, idx },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(mat),
                            Transform::from_scale(Vec3::new(0.8, 3.8, 0.8)),
                            NotShadowCaster,
                        ));
                    }

                    for seg in 0..SMITE_BOLT_SEGS {
                        flash
                            .spawn((
                                SmiteBoltSeg { slot, seg },
                                Transform::default(),
                                Visibility::default(),
                            ))
                            .with_children(|bolt| {
                                bolt.spawn((
                                    Mesh3d(ma.bolt_core_cyl.clone()),
                                    MeshMaterial3d(ma.smite_core_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                                bolt.spawn((
                                    Mesh3d(ma.bolt_plasma_cyl.clone()),
                                    MeshMaterial3d(ma.smite_plasma_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                                bolt.spawn((
                                    Mesh3d(ma.bolt_sheath_cyl.clone()),
                                    MeshMaterial3d(ma.smite_sheath_mat.clone()),
                                    Transform::default(),
                                    NotShadowCaster,
                                ));
                            });
                    }
                });
        });
}

fn blessing_beam_span(
    beam_pos: Vec2,
    deity: usize,
    tick: u32,
    ranks: &[usize],
    deity_count: usize,
) -> (Vec3, Vec3, f32) {
    let y_ground = overlay_y(beam_pos, BLESS_MAX_VISIBLE_RADIUS, deity_count);
    let origin = Vec3::new(0.0, y_ground - 1.2, 0.0);
    if deity >= deity_count {
        return (origin, Vec3::Y, BLESS_CONE_HEIGHT);
    }
    let (throne_pos, throne_rot, pod_scale) = pantheon_throne_pose(ranks[deity], deity_count);
    let bob = THRONE_BOB_AMP * ops::sin_cos(tick as f32 * 0.045 + deity as f32 * 0.9).0;
    let palms_world =
        throne_pos + Vec3::Y * bob + throne_rot * (Vec3::new(0.0, -4.2, 26.2) * pod_scale);
    let palms_local = palms_world - ground(beam_pos);
    let span = palms_local - origin;
    let len = span.length().max(60.0);
    (origin, span / len, len)
}

pub(crate) fn sync_blessing_roots(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut vfxs: Query<(&BlessingVfx, &mut Transform, &mut Visibility)>,
    mut lights: Query<(&BlessingPointLight, &mut PointLight)>,
) {
    let world = &game.world;
    let tick = world.tick;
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
    let active_count = world.blessings.len();
    let multi_atten = blessing_multi_attenuation(active_count);
    let ground_atten = if active_count <= 3 {
        multi_atten
    } else {
        (multi_atten * ops::powf(3.0 / active_count as f32, 0.90)).clamp(0.035, multi_atten)
    };
    let pool_alpha = (0.64 * ground_atten).clamp(0.018, 0.64);
    let pool_glow = if active_count <= 2 {
        1.0
    } else if active_count == 3 {
        0.92
    } else {
        (ground_atten * 1.45).clamp(0.16, 0.62)
    };
    let rim_scale = 0.82 * ground_atten;
    if let Some(ma) = art.miracles.as_ref() {
        if let Some(mut pool_mat) = materials.get_mut(&ma.bless_pool_mat) {
            let target_base = Color::LinearRgba(LinearRgba::new(
                1.85 * pool_glow,
                1.12 * pool_glow,
                0.14 * pool_glow,
                pool_alpha,
            ));
            if pool_mat.base_color != target_base {
                pool_mat.base_color = target_base;
            }
        }
        if let Some(mut ring_mat) = materials.get_mut(&ma.bless_ring_mat) {
            let target_base = Color::srgba(1.0, 0.80, 0.18, (0.72 * rim_scale).clamp(0.08, 0.72));
            let target_emissive =
                LinearRgba::rgb(6.8 * rim_scale, 4.2 * rim_scale, 0.34 * rim_scale);
            if ring_mat.base_color != target_base || ring_mat.emissive != target_emissive {
                ring_mat.base_color = target_base;
                ring_mat.emissive = target_emissive;
            }
        }
    }
    let stack_atten = ground_atten;
    for (pl, mut light) in &mut lights {
        let target_intensity = match world.blessings.get(pl.0) {
            Some(beam) => {
                let fade = 0.55 + 0.45 * smoothstep01(beam.remaining as f32 / 10.0);
                let shimmer = 0.92 + 0.08 * ops::sin_cos(tick as f32 * 0.22 + pl.0 as f32).0;
                28_000_000.0 * fade * shimmer * stack_atten
            }
            None => 0.0,
        };
        if (light.intensity - target_intensity).abs() > 1.0 {
            light.intensity = target_intensity;
        }
    }
}

pub(crate) fn sync_blessing_cones(
    game: Res<Game<Archipelago>>,
    mut cones: Query<(&BlessingCone, &mut Transform)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    let tick = world.tick;
    let density = blessing_density(world.blessings.len());
    let crowd_narrow = 0.74 + 0.26 * density;
    for (cone, mut at) in &mut cones {
        let Some(beam) = world.blessings.get(cone.0) else {
            continue;
        };
        let (origin, dir, len) = blessing_beam_span(beam.pos, beam.deity, tick, &ranks, d_count);
        let age = BLESS_BEAM_TICKS.saturating_sub(beam.remaining);
        let bloom_in = ((age + 1) as f32 / 3.0).clamp(0.80, 1.0);
        let fade_out = 0.70 + 0.30 * smoothstep01(beam.remaining as f32 / 10.0);
        let width = bloom_in * fade_out * crowd_narrow;
        at.set_if_neq(
            Transform::from_translation(origin)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                .with_scale(Vec3::new(width, len / BLESS_CONE_HEIGHT, width)),
        );
    }
}

type BlessGroundFilter = (Without<BlessingSunMandala>, Without<BlessingSplashRing>);
type BlessMandalaFilter = (Without<BlessingGroundRings>, Without<BlessingSplashRing>);
type BlessSplashFilter = (Without<BlessingGroundRings>, Without<BlessingSunMandala>);

pub(crate) fn sync_blessing_rings(
    game: Res<Game<Archipelago>>,
    mut ground_rings: Query<(&BlessingGroundRings, &mut Transform), BlessGroundFilter>,
    mut mandalas: Query<(&BlessingSunMandala, &mut Transform, &mut Visibility), BlessMandalaFilter>,
    mut splashes: Query<(&BlessingSplashRing, &mut Transform, &mut Visibility), BlessSplashFilter>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let tick = world.tick;
    let show_accents = world.blessings.len() <= 3;
    for (rings, mut at) in &mut ground_rings {
        if let Some(beam) = world.blessings.get(rings.0) {
            let y = overlay_y(beam.pos, BLESS_MAX_VISIBLE_RADIUS, d_count);
            at.set_if_neq(Transform::from_xyz(0.0, y, 0.0));
        }
    }
    for (mandala, mut at, mut shown) in &mut mandalas {
        if world.blessings.get(mandala.0).is_some() && show_accents {
            let spin = tick as f32 * 0.048 + mandala.0 as f32 * 1.1;
            at.set_if_neq(
                Transform::from_xyz(0.0, 0.05, 0.0).with_rotation(Quat::from_rotation_y(spin)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
    for (splash, mut at, mut shown) in &mut splashes {
        if world.blessings.get(splash.0).is_some() && show_accents {
            let rip = ((tick + splash.0 as u32 * 7) % 24) as f32 / 24.0;
            let r = BLESS_RADIUS * (0.34 + 0.64 * rip);
            at.set_if_neq(
                Transform::from_xyz(0.0, 0.03, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(r, r, 1.0)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

pub(crate) fn sync_blessing_motes(
    game: Res<Game<Archipelago>>,
    mut motes: Query<(&BlessingMote, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    let active_count = world.blessings.len();
    let density = blessing_density(active_count);
    let multi_atten = blessing_multi_attenuation(active_count);
    let crowd_mote_scale = if active_count <= 3 {
        0.72 + 0.28 * density
    } else {
        multi_atten.sqrt().clamp(0.24, 0.62) * 0.82
    };
    let max_active_motes = if active_count <= 3 {
        BLESS_MOTES
    } else {
        (84 / active_count).clamp(10, BLESS_MOTES)
    };
    for (mote, mut at) in &mut motes {
        let Some(beam) = world.blessings.get(mote.slot) else {
            continue;
        };
        if mote.mote >= max_active_motes {
            at.set_if_neq(Transform::from_scale(Vec3::ZERO));
            continue;
        }
        let (origin, dir, len) = blessing_beam_span(beam.pos, beam.deity, tick, &ranks, d_count);
        let tilt = Quat::from_rotation_arc(Vec3::Y, dir);
        let cycle = 88_u32;
        let phase = (tick * 2 + mote.mote as u32 * 13 + mote.slot as u32 * 19) % cycle;
        let u = phase as f32 / cycle as f32;
        let t = 1.0 - (1.0 - u).powf(1.62);
        let along_beam = (0.018 + 0.945 * (1.0 - t)) * len;
        let lane = 0.14 + 0.74 * (((mote.mote * 7) % 11) as f32 / 10.0);
        let r_cone = BLESS_CONE_TOP_RADIUS + (BLESS_RADIUS * 0.88 - BLESS_CONE_TOP_RADIUS) * t;
        let r = r_cone * lane;
        let ang = mote.mote as f32 * TAU / BLESS_MOTES as f32 + tick as f32 * 0.036 + t * 0.75;
        let (s, c) = ops::sin_cos(ang);
        let env = smoothstep01(u / 0.08) * smoothstep01((1.0 - u) / 0.10);
        let twinkle = 0.86 + 0.26 * ops::sin_cos(tick as f32 * 0.38 + mote.mote as f32 * 1.9).0;
        let lower_boost = if active_count <= 3 {
            (0.82 + 0.24 * smoothstep01((t - 0.26) / 0.48))
                * (1.0 - 0.28 * smoothstep01((t - 0.78) / 0.22))
        } else {
            1.0 - 0.82 * smoothstep01((t - 0.68) / 0.28)
        };
        let sc = (0.48 + 0.96 * env) * twinkle * lower_boost * crowd_mote_scale;
        let is_star = mote.mote % 3 == 0;
        let local_pos = origin + tilt * Vec3::new(r * c, along_beam, r * s);
        let (rot, scale) = if is_star {
            let roll = 0.18 * ops::sin_cos(tick as f32 * 0.14 + mote.mote as f32).0;
            (
                Quat::from_rotation_z(roll),
                Vec3::new(2.72 * sc, 3.04 * sc, 1.62 * sc),
            )
        } else {
            (tilt, Vec3::new(1.38 * sc, 6.25 * sc, 1.38 * sc))
        };
        at.set_if_neq(
            Transform::from_translation(local_pos)
                .with_rotation(rot)
                .with_scale(scale),
        );
    }
}

pub(crate) fn sync_smite_roots(
    game: Res<Game<Archipelago>>,
    mut vfxs: Query<(&SmiteVfx, &mut Transform, &mut Visibility)>,
    mut lights: Query<(&SmitePointLight, &mut PointLight, &mut Transform), Without<SmiteVfx>>,
) {
    let world = &game.world;
    let tick = world.tick;
    let d_count = world.deities.len();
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
    for (pl, mut light, mut at) in &mut lights {
        match world.smites.get(pl.0) {
            Some(strike) if strike.telegraph_left > 0 => {
                let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
                let pulse = 0.5 + 0.5 * ops::sin_cos(tick as f32 * 0.55 + pl.0 as f32).0;
                let urgency =
                    1.0 - (strike.telegraph_left as f32 / SMITE_TELEGRAPH_TICKS as f32) * 0.45;
                light.intensity = (18_000_000.0 + 14_000_000.0 * pulse) * urgency;
                light.range = 82.0;
                at.set_if_neq(Transform::from_xyz(0.0, y_ring + 13.0, 0.0));
            }
            Some(strike) if strike.flash_left > 0 => {
                let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
                let fade = (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.15, 1.0);
                light.intensity = 26_000_000.0 * fade;
                light.range = 92.0;
                at.set_if_neq(Transform::from_xyz(0.0, y_ring + 18.0, 0.0));
            }
            _ => {
                if light.intensity != 0.0 {
                    light.intensity = 0.0;
                }
            }
        }
    }
}

pub(crate) fn sync_smite_telegraphs(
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

pub(crate) fn sync_smite_storm_sparks(
    game: Res<Game<Archipelago>>,
    mut storms: Query<(&SmiteStormCrown, &mut Transform), Without<SmitePerimeterSpark>>,
    mut sparks: Query<(&SmitePerimeterSpark, &mut Transform), Without<SmiteStormCrown>>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (storm, mut at) in &mut storms {
        if let Some(strike) = world.smites.get(storm.0)
            && strike.telegraph_left > 0
        {
            let urgency = 1.0 - strike.telegraph_left as f32 / SMITE_TELEGRAPH_TICKS as f32;
            let spin = tick as f32 * 0.09 + storm.0 as f32;
            let sc = 0.88 + 0.24 * urgency;
            at.set_if_neq(
                Transform::from_xyz(0.0, 38.0 - 5.0 * urgency, 0.0)
                    .with_rotation(Quat::from_rotation_y(spin))
                    .with_scale(Vec3::splat(sc)),
            );
        }
    }
    for (spark, mut at) in &mut sparks {
        if let Some(strike) = world.smites.get(spark.slot)
            && strike.telegraph_left > 0
        {
            let base_a = spark.idx as f32 * TAU / SMITE_PERIMETER_SPARKS as f32;
            let ang = base_a + tick as f32 * 0.065;
            let (s, c) = ops::sin_cos(ang);
            let jit = bolt_hash(spark.slot as u32, spark.idx as u32, tick / 2, 61);
            let r = SMITE_RADIUS - 1.8 + 2.2 * jit;
            let y = 0.8 + 3.4 * jit.abs();
            let sc = 0.75 + 0.95 * jit.abs();
            at.set_if_neq(
                Transform::from_xyz(r * c, y, r * s)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, -ang, 0.45 * jit, 0.5))
                    .with_scale(Vec3::new(0.85 * sc, 2.6 * sc, 0.85 * sc)),
            );
        }
    }
}

pub(crate) fn sync_smite_countdowns(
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
                Transform::from_xyz(0.0, 0.055, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(r, r, 1.0)),
            );
        }
    }
}

pub(crate) fn sync_smite_beacons(
    game: Res<Game<Archipelago>>,
    mut beacons: Query<(&SmiteBeacon, &mut Transform)>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (beacon, mut at) in &mut beacons {
        if let Some(strike) = world.smites.get(beacon.0) {
            let (bob_s, pulse_c) = ops::sin_cos(tick as f32 * 0.42 + beacon.0 as f32);
            let urgency =
                1.0 - (strike.telegraph_left as f32 / SMITE_TELEGRAPH_TICKS as f32).clamp(0.0, 1.0);
            let sc = 1.02 + 0.14 * urgency + 0.06 * pulse_c.abs();
            at.set_if_neq(
                Transform::from_xyz(0.0, 15.2 + 1.45 * bob_s, 6.0)
                    .with_rotation(Quat::from_rotation_x(-0.28))
                    .with_scale(Vec3::splat(sc)),
            );
        }
    }
}

fn smite_casting_anchors(
    strike_pos: Vec2,
    deity: usize,
    tick: u32,
    ranks: &[usize],
    deity_count: usize,
) -> (Vec3, Option<(Vec3, Vec3)>) {
    if deity >= deity_count {
        return (Vec3::new(-48.0, 148.0, -48.0), None);
    }
    let (throne_pos, throne_rot, pod_scale) = pantheon_throne_pose(ranks[deity], deity_count);
    let bob = THRONE_BOB_AMP * ops::sin_cos(tick as f32 * 0.045 + deity as f32 * 0.9).0;
    let root = throne_pos + Vec3::Y * bob;
    let strike_ground = ground(strike_pos);
    let emblem_apex = root + throne_rot * (Vec3::new(0.0, -14.2, 24.8) * pod_scale) - strike_ground;
    let left_claw = root + throne_rot * (Vec3::new(-15.2, 3.6, 26.2) * pod_scale) - strike_ground;
    let right_claw = root + throne_rot * (Vec3::new(15.2, 3.6, 26.2) * pod_scale) - strike_ground;
    (emblem_apex, Some((left_claw, right_claw)))
}

fn smite_storm_apex(emblem_apex: Vec3, y_ring: f32) -> Vec3 {
    Vec3::new(
        (emblem_apex.x * 0.10).clamp(-14.0, 14.0),
        y_ring + 61.0,
        (emblem_apex.z * 0.05).clamp(-10.0, 10.0),
    )
}

fn smite_claw_nexus(emblem_apex: Vec3, hand_claws: Option<(Vec3, Vec3)>) -> Vec3 {
    match hand_claws {
        Some((l_claw, r_claw)) => 0.5 * (l_claw + r_claw) + Vec3::new(0.0, 2.8, 3.2),
        None => emblem_apex + Vec3::new(0.0, 17.5, 4.2),
    }
}

fn smite_cloud_entry(claw_nexus: Vec3, storm_apex: Vec3) -> Vec3 {
    let toward_caster = Vec3::new(
        claw_nexus.x - storm_apex.x,
        0.0,
        claw_nexus.z - storm_apex.z,
    );
    let nudge = toward_caster.clamp_length_max(14.0) * 0.30;
    storm_apex + Vec3::new(nudge.x, 13.8, nudge.z + 5.2)
}

fn smite_tether_base_point(claw_nexus: Vec3, cloud_entry: Vec3, f: f32) -> Vec3 {
    let horiz = Vec2::new(cloud_entry.x - claw_nexus.x, cloud_entry.z - claw_nexus.z).length();
    let arch_lift = (15.5 + horiz * 0.038).clamp(15.5, 25.5);
    let ctrl = claw_nexus.lerp(cloud_entry, 0.60) + Vec3::Y * arch_lift;
    let om = 1.0 - f;
    claw_nexus * (om * om) + ctrl * (2.0 * om * f) + cloud_entry * (f * f)
}

pub(crate) fn sync_smite_flashes(
    game: Res<Game<Archipelago>>,
    mut flashes: Query<(&SmiteFlash, &mut Visibility)>,
    mut waves: Query<(&SmiteShockwave, &mut Transform), Without<SmiteShockwaveSecondary>>,
    mut waves2: Query<(&SmiteShockwaveSecondary, &mut Transform), Without<SmiteShockwave>>,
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
    for (wave2, mut at) in &mut waves2 {
        if let Some(strike) = world.smites.get(wave2.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let progress =
                (1.0 - strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.0, 1.0);
            let delayed = ((progress - 0.14).max(0.0) / 0.86).clamp(0.0, 1.0);
            let r = 6.5 + 42.0 * delayed;
            at.set_if_neq(
                Transform::from_xyz(0.0, y_ring + 0.10, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::new(r, r, 1.0)),
            );
        }
    }
}

pub(crate) fn sync_smite_impacts(
    game: Res<Game<Archipelago>>,
    mut glows: Query<(&SmiteImpactGlow, &mut Transform), Without<SmiteScorchDecal>>,
    mut decals: Query<(&SmiteScorchDecal, &mut Transform), Without<SmiteImpactGlow>>,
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
                Transform::from_xyz(0.0, y_ring + 0.14, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                    .with_scale(Vec3::splat(0.62 + 0.54 * ratio)),
            );
        }
    }

    for (decal, mut at) in &mut decals {
        if let Some(strike) = world.smites.get(decal.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let ratio = (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.0, 1.0);
            let sc = 0.96 + 0.08 * (1.0 - ratio * 0.35);
            at.set_if_neq(
                Transform::from_xyz(0.0, y_ring - 0.01, 0.0)
                    .with_rotation(Quat::from_rotation_y(decal.0 as f32 * 0.7))
                    .with_scale(Vec3::new(sc, 1.0, sc)),
            );
        }
    }
}

type SmiteFunnelFilter = (
    Without<SmiteEmber>,
    Without<SmiteApexBurst>,
    Without<SmiteEntryFlare>,
);
type SmiteApexFilter = (
    Without<SmiteFunnel>,
    Without<SmiteEmber>,
    Without<SmiteEntryFlare>,
);
type SmiteEntryFilter = (
    Without<SmiteFunnel>,
    Without<SmiteApexBurst>,
    Without<SmiteEmber>,
);
type SmiteEmberFilter = (
    Without<SmiteFunnel>,
    Without<SmiteApexBurst>,
    Without<SmiteEntryFlare>,
);

pub(crate) fn sync_smite_funnels_and_embers(
    game: Res<Game<Archipelago>>,
    mut funnels: Query<(&SmiteFunnel, &mut Transform), SmiteFunnelFilter>,
    mut apex_bursts: Query<(&SmiteApexBurst, &mut Transform), SmiteApexFilter>,
    mut entry_flares: Query<(&SmiteEntryFlare, &mut Transform), SmiteEntryFilter>,
    mut embers: Query<(&SmiteEmber, &mut Transform), SmiteEmberFilter>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    let ranks = pantheon_ranks(d_count);
    let tick = world.tick;

    for (funnel, mut at) in &mut funnels {
        if let Some(strike) = world.smites.get(funnel.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let (emblem_apex, _) =
                smite_casting_anchors(strike.pos, strike.deity, tick, &ranks, d_count);
            let storm_apex = smite_storm_apex(emblem_apex, y_ring);
            let base = Vec3::new(0.0, y_ring - 0.4, 0.0);
            let dir = (storm_apex - base).normalize_or_zero();
            let fade = 0.65 + 0.35 * (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32);
            at.set_if_neq(
                Transform::from_translation(base)
                    .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                    .with_scale(Vec3::new(fade, 24.0, fade)),
            );
        }
    }

    for (apex, mut at) in &mut apex_bursts {
        if let Some(strike) = world.smites.get(apex.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let (emblem_apex, _) =
                smite_casting_anchors(strike.pos, strike.deity, tick, &ranks, d_count);
            let storm_apex = smite_storm_apex(emblem_apex, y_ring);
            let fade = 0.68 + 0.36 * (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32);
            at.set_if_neq(
                Transform::from_translation(storm_apex)
                    .with_rotation(Quat::from_rotation_y(apex.0 as f32 * 0.85))
                    .with_scale(Vec3::splat(fade)),
            );
        }
    }

    for (flare, mut at) in &mut entry_flares {
        if let Some(strike) = world.smites.get(flare.0)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let (emblem_apex, hand_claws) =
                smite_casting_anchors(strike.pos, strike.deity, tick, &ranks, d_count);
            let storm_apex = smite_storm_apex(emblem_apex, y_ring);
            let claw_nexus = smite_claw_nexus(emblem_apex, hand_claws);
            let cloud_entry = smite_cloud_entry(claw_nexus, storm_apex);
            let ratio = (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.0, 1.0);
            let crackle = 0.92 + 0.16 * ops::sin_cos(tick as f32 * 0.85 + flare.0 as f32).0.abs();
            let sc = (0.76 + 0.36 * ratio) * crackle;
            let roll = 0.22 * ops::sin_cos(tick as f32 * 0.55 + flare.0 as f32 * 1.3).0;
            at.set_if_neq(
                Transform::from_translation(cloud_entry)
                    .with_rotation(Quat::from_rotation_z(roll))
                    .with_scale(Vec3::splat(sc)),
            );
        }
    }

    for (ember, mut at) in &mut embers {
        if let Some(strike) = world.smites.get(ember.slot)
            && strike.telegraph_left == 0
            && strike.flash_left > 0
        {
            let y_ring = overlay_y(strike.pos, SMITE_MAX_VISIBLE_RADIUS, d_count);
            let progress =
                (1.0 - strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.05, 1.0);
            let fade = (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32).clamp(0.18, 1.0);
            let h_ang = bolt_hash(ember.slot as u32, ember.idx as u32, 37, 19);
            let h_spd = 0.76 + 0.52 * bolt_hash(ember.slot as u32, ember.idx as u32, 53, 29).abs();
            let ang = ember.idx as f32 * TAU / SMITE_EMBER_COUNT as f32 + 0.14 * h_ang;
            let (sa, ca) = ops::sin_cos(ang);
            let r = (6.2 + 48.0 * progress) * h_spd;
            let lift = 30.0 * h_spd;
            let y = y_ring + 1.6 + lift * progress * (1.0 - 0.62 * progress);
            let dr = 48.0 * h_spd;
            let dy = lift * (1.0 - 1.24 * progress);
            let vel = Vec3::new(dr * ca, dy, dr * sa).normalize_or_zero();
            let rot = if vel.length_squared() > 0.25 {
                Quat::from_rotation_arc(Vec3::Y, vel)
            } else {
                Quat::IDENTITY
            };
            let sc = (0.82 + 0.84 * fade) * (0.90 + 0.30 * (ember.idx % 3) as f32);
            at.set_if_neq(
                Transform::from_xyz(r * ca, y, r * sa)
                    .with_rotation(rot)
                    .with_scale(Vec3::new(0.94 * sc, 5.8 * sc, 0.94 * sc)),
            );
        }
    }
}

const TRUNK_FRACS: [f32; SMITE_TRUNK_SEGS + 1] = [
    0.0, 0.048, 0.165, 0.205, 0.340, 0.382, 0.520, 0.558, 0.695, 0.735, 0.778, 0.892, 0.932, 0.968,
    1.0,
];

const TRUNK_SWAY: [f32; SMITE_TRUNK_SEGS + 1] = [
    0.0, -0.46, 0.32, 0.88, -0.14, -0.82, -0.26, 0.76, 0.22, -0.68, -0.96, 0.38, 0.12, -0.32, 0.0,
];

pub(crate) fn sync_smite_bolts(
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
        let (emblem_apex, hand_claws) =
            smite_casting_anchors(strike.pos, strike.deity, tick, &ranks, d_count);
        let storm_apex = smite_storm_apex(emblem_apex, y_ring);
        let epoch = tick / 2;
        let end_knee = Vec3::new(0.0, y_ring, 0.0);
        let span = end_knee - storm_apex;
        let axis = span.normalize_or_zero();
        let mut perp_side = Vec3::X;
        let proj = perp_side - axis * perp_side.dot(axis);
        if proj.length_squared() > 0.1 {
            perp_side = proj.normalize();
        }
        let perp_depth = axis.cross(perp_side).normalize_or_zero();

        let flip = if (bolt.slot + strike.deity).is_multiple_of(2) {
            1.0_f32
        } else {
            -1.0_f32
        };

        let mut knees = [Vec3::ZERO; SMITE_TRUNK_SEGS + 1];
        knees[0] = storm_apex;
        knees[SMITE_TRUNK_SEGS] = end_knee;
        for (k, knee) in knees.iter_mut().enumerate().take(SMITE_TRUNK_SEGS).skip(1) {
            let frac = TRUNK_FRACS[k];
            let base = storm_apex.lerp(end_knee, frac);
            let env = ops::sin_cos(PI * frac).0.powf(0.56);
            let fine_h1 = bolt_hash(
                bolt.slot as u32,
                strike.deity as u32,
                epoch,
                k as u32 * 3 + 5,
            );
            let fine_h2 = bolt_hash(
                bolt.slot as u32,
                strike.deity as u32,
                epoch,
                k as u32 * 3 + 7,
            );
            let side_jag = (flip * 18.5 * TRUNK_SWAY[k] + 4.8 * fine_h1) * env;
            let depth_jag = 4.6 * fine_h2 * env;
            *knee = base + perp_side * side_jag + perp_depth * depth_jag;
        }

        let fade = 0.72 + 0.42 * (strike.flash_left as f32 / SMITE_FLASH_TICKS as f32);
        let fork_end = SMITE_TRUNK_SEGS + SMITE_FORK_BRANCHES * SMITE_FORK_SUBSEGS;
        let sky_arc_end = fork_end + SMITE_SKY_ARC_SEGS;

        let (p0, p1, width) = if bolt.seg < SMITE_TRUNK_SEGS {
            let frac = 0.5 * (TRUNK_FRACS[bolt.seg] + TRUNK_FRACS[bolt.seg + 1]);
            let taper =
                1.62 * (1.0 - frac).powf(0.54) + 0.62 + 0.24 * smoothstep01((frac - 0.86) / 0.14);
            (knees[bolt.seg], knees[bolt.seg + 1], fade * taper)
        } else if bolt.seg < fork_end {
            let rel = bolt.seg - SMITE_TRUNK_SEGS;
            let branch_idx = rel / SMITE_FORK_SUBSEGS;
            let sub_idx = rel % SMITE_FORK_SUBSEGS;
            let anchor_k = [2_usize, 5, 7, 10][branch_idx];
            let anchor = knees[anchor_k];
            let side_sign = flip * [1.0_f32, -1.0, 0.96, -0.94][branch_idx];
            let fork_fracs = [0.0_f32, 0.28, 0.66, 1.0];
            let fork_drop = [36.0_f32, 34.0, 30.0, 22.0][branch_idx];
            let fork_out = [30.0_f32, 32.0, 28.0, 24.0][branch_idx];
            let mut b_pts = [Vec3::ZERO; SMITE_FORK_SUBSEGS + 1];
            b_pts[0] = anchor;
            for (s, pt) in b_pts
                .iter_mut()
                .enumerate()
                .take(SMITE_FORK_SUBSEGS + 1)
                .skip(1)
            {
                let sf = fork_fracs[s];
                let hx = bolt_hash(bolt.slot as u32, epoch, (branch_idx * 8 + s) as u32, 91);
                let hz = bolt_hash(bolt.slot as u32, epoch, (branch_idx * 8 + s) as u32, 97);
                let kink = if s == 1 {
                    side_sign * 4.2 + 2.8 * hx
                } else if s == 2 {
                    -side_sign * 3.6 + 2.4 * hx
                } else {
                    2.2 * hx
                };
                *pt = anchor
                    + axis * (fork_drop * sf)
                    + perp_side * (side_sign * (fork_out * sf) + kink)
                    + perp_depth * (5.4 * hz * sf);
            }
            let sub_taper = [0.96_f32, 0.64, 0.36][sub_idx];
            (b_pts[sub_idx], b_pts[sub_idx + 1], fade * sub_taper)
        } else if bolt.seg < sky_arc_end {
            let arc_idx = bolt.seg - fork_end;
            let claw_nexus = smite_claw_nexus(emblem_apex, hand_claws);
            let cloud_entry = smite_cloud_entry(claw_nexus, storm_apex);
            let arc_span = cloud_entry - claw_nexus;
            let arc_axis = arc_span.normalize_or_zero();
            let mut arc_side = arc_axis.cross(Vec3::Y).normalize_or_zero();
            if arc_side.length_squared() < 0.25 {
                arc_side = Vec3::X;
            }
            let tether_sway: [f32; SMITE_SKY_ARC_SEGS + 1] = [
                0.0, -0.46, 0.34, 0.82, -0.30, -0.76, 0.38, 0.78, -0.42, -0.68, 0.48, -0.32, 0.68,
                -0.54, 0.38, -0.32, 0.24, -0.16, 0.0,
            ];
            let arc_point = |step: usize| -> Vec3 {
                if step == 0 {
                    return claw_nexus;
                }
                if step == SMITE_SKY_ARC_SEGS {
                    return cloud_entry;
                }
                let f = step as f32 / SMITE_SKY_ARC_SEGS as f32;
                let base_pt = smite_tether_base_point(claw_nexus, cloud_entry, f);
                let env = ops::sin_cos(PI * f).0.powf(0.72);
                let h1 = bolt_hash(bolt.slot as u32, epoch, step as u32 * 5 + 17, 149);
                let h2 = bolt_hash(bolt.slot as u32, epoch, step as u32 * 5 + 19, 157);
                base_pt
                    + Vec3::Y * (3.8 * h2 * env)
                    + arc_side * ((6.8 * tether_sway[step] + 2.8 * h1) * env)
            };
            let f_mid = (arc_idx as f32 + 0.5) / SMITE_SKY_ARC_SEGS as f32;
            let entry_flare_boost = 0.22 * smoothstep01((f_mid - 0.82) / 0.18);
            let w_arc = 0.94 * (1.0 - f_mid).powf(0.92) + 0.34 + entry_flare_boost;
            (arc_point(arc_idx), arc_point(arc_idx + 1), fade * w_arc)
        } else {
            let feeder_idx = bolt.seg - sky_arc_end;
            let claw_nexus = smite_claw_nexus(emblem_apex, hand_claws);
            let cloud_entry = smite_cloud_entry(claw_nexus, storm_apex);
            if feeder_idx < 6 {
                let is_right = feeder_idx >= 3;
                let sub = feeder_idx % 3;
                let hand_pt = match hand_claws {
                    Some((l_claw, r_claw)) => {
                        if is_right {
                            r_claw
                        } else {
                            l_claw
                        }
                    }
                    None => {
                        let s = if is_right { 14.0 } else { -14.0 };
                        emblem_apex + Vec3::new(s, 22.0, -4.0)
                    }
                };
                let s_dir = if is_right { 1.0 } else { -1.0 };
                let h_a = bolt_hash(bolt.slot as u32, epoch, feeder_idx as u32, 131);
                let h_b = bolt_hash(bolt.slot as u32, epoch, feeder_idx as u32, 139);
                let p_k1 = hand_pt.lerp(claw_nexus, 0.34)
                    + Vec3::new(s_dir * 3.4 + 1.8 * h_a, 1.4 + 1.4 * h_b, 1.8);
                let p_k2 = hand_pt.lerp(claw_nexus, 0.68)
                    + Vec3::new(-s_dir * 1.8 + 1.5 * h_b, 1.2 + 1.1 * h_a.abs(), 1.2);
                match sub {
                    0 => (hand_pt, p_k1, fade * 1.22),
                    1 => (p_k1, p_k2, fade * 1.10),
                    _ => (p_k2, claw_nexus, fade * 1.02),
                }
            } else {
                let br = feeder_idx - 6;
                let side_s = if br == 0 { -1.0_f32 } else { 1.0_f32 };
                let hb = bolt_hash(bolt.slot as u32, epoch, feeder_idx as u32, 173);
                let arc_span = cloud_entry - claw_nexus;
                let arc_axis = arc_span.normalize_or_zero();
                let mut arc_side = arc_axis.cross(Vec3::Y).normalize_or_zero();
                if arc_side.length_squared() < 0.25 {
                    arc_side = Vec3::X;
                }
                let f_split = 14.0 / SMITE_SKY_ARC_SEGS as f32;
                let env_s = ops::sin_cos(PI * f_split).0.powf(0.72);
                let h1_s = bolt_hash(bolt.slot as u32, epoch, 14 * 5 + 17, 149);
                let h2_s = bolt_hash(bolt.slot as u32, epoch, 14 * 5 + 19, 157);
                let split_pt = smite_tether_base_point(claw_nexus, cloud_entry, f_split)
                    + Vec3::Y * (3.8 * h2_s * env_s)
                    + arc_side * ((6.8 * 0.38 + 2.8 * h1_s) * env_s);
                let anvil_flank = cloud_entry
                    + Vec3::new(
                        side_s * (10.5 + 2.2 * hb.abs()),
                        -1.6 + 1.2 * hb,
                        2.4 * side_s,
                    );
                (split_pt, anvil_flank, fade * 0.32)
            }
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
