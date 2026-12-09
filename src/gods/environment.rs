use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::gods::archipelago::{
    OUTER_RING_INNER, PLAZA_RADIUS, TOTEM_RADIUS, TOTEM_RING_RADIUS, bridge_arch_y,
    bridge_half_width, totem_axes,
};
use crate::world::WORLD_SIZE;

#[derive(Clone, Copy)]
pub(crate) struct SharedEnvKit<'a> {
    pub(crate) env: &'a EnvironmentArt,
    pub(crate) block: &'a Handle<Mesh>,
    pub(crate) cyl: &'a Handle<Mesh>,
    pub(crate) cone: &'a Handle<Mesh>,
    pub(crate) ico: &'a Handle<Mesh>,
    pub(crate) octa: &'a Handle<Mesh>,
    pub(crate) sandstone: &'a Handle<StandardMaterial>,
    pub(crate) temple_stone: &'a Handle<StandardMaterial>,
    pub(crate) marble: &'a Handle<StandardMaterial>,
    pub(crate) wood: &'a Handle<StandardMaterial>,
    pub(crate) gold: &'a Handle<StandardMaterial>,
    pub(crate) gold_glow: &'a Handle<StandardMaterial>,
}

pub(crate) struct EnvironmentArt {
    pub(crate) contact_shadow: Handle<Mesh>,
    pub(crate) contact_shadow_mat: Handle<StandardMaterial>,
    pub(crate) moss_turf: Handle<StandardMaterial>,
    pub(crate) sun_clover: Handle<StandardMaterial>,
    pub(crate) shade_canopy: Handle<StandardMaterial>,
    pub(crate) orchard_bark: Handle<StandardMaterial>,
    pub(crate) orchard_peach: Handle<StandardMaterial>,
    pub(crate) orchard_berry: Handle<StandardMaterial>,
    pub(crate) blossom_pink: Handle<StandardMaterial>,
    pub(crate) blossom_gold: Handle<StandardMaterial>,
    pub(crate) awning_cream: Handle<StandardMaterial>,
    pub(crate) awning_terracotta: Handle<StandardMaterial>,
    pub(crate) lantern_glow: Handle<StandardMaterial>,
    pub(crate) wet_masonry: Handle<StandardMaterial>,
    pub(crate) white_vertex_lit: Handle<StandardMaterial>,
    pub(crate) cloud_wisp_mat: Handle<StandardMaterial>,
    pub(crate) cloud_wisp_mesh: Handle<Mesh>,
}

fn ground_pt(pos: Vec2) -> Vec3 {
    let rel = pos - WORLD_SIZE / 2.0;
    Vec3::new(rel.x, 0.0, -rel.y)
}

fn smooth01(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn faceted_colored(mesh: Mesh) -> Mesh {
    let mut flat = mesh.with_duplicated_vertices();
    flat.compute_flat_normals();
    flat
}

pub(crate) fn contact_shadow_disc_mesh() -> Mesh {
    let segments = 20_u32;
    let radii = [0.0_f32, 0.54, 1.0];
    let alphas = [0.42_f32, 0.21, 0.0];
    let stride = segments + 1;
    let mut positions = Vec::with_capacity((3 * stride) as usize);
    let mut normals = Vec::with_capacity((3 * stride) as usize);
    let mut colors = Vec::with_capacity((3 * stride) as usize);
    let mut indices = Vec::with_capacity((2 * segments * 6) as usize);

    for (r_idx, &r) in radii.iter().enumerate() {
        let a = alphas[r_idx];
        for seg in 0..=segments {
            let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
            positions.push([r * cos_a, 0.0, r * sin_a]);
            normals.push([0.0, 1.0, 0.0]);
            colors.push([0.025, 0.035, 0.085, a]);
        }
    }
    for ring in 0..2_u32 {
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

fn stone_hash(ring_idx: i32, block_idx: i32) -> f32 {
    let mut n = (ring_idx as u32)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add((block_idx as u32).wrapping_mul(0x85EB_CA6B));
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    (n & 0xFFFF) as f32 / 65535.0
}

fn plaza_cobble_color_at(x: f32, z: f32) -> [f32; 4] {
    let r = x.hypot(z);
    let raw_theta = ops::atan2(z, x);
    let theta = if raw_theta < 0.0 {
        raw_theta + TAU
    } else {
        raw_theta
    };

    if r < 24.2 {
        let inner_t = (r / 24.2).clamp(0.0, 1.0);
        let warm_center = Vec3::new(0.76, 0.58, 0.34);
        let light_sand = Vec3::new(0.86, 0.72, 0.48);
        let c = warm_center.lerp(light_sand, inner_t);
        return [c.x, c.y, c.z, 1.0];
    }

    let ring_pitch = 5.4;
    let ring_f = r / ring_pitch;
    let ring_idx = ring_f.floor() as i32;
    let ring_frac = ring_f - ring_f.floor();
    let radial_seam = (1.0 - smooth01((ring_frac.min(1.0 - ring_frac)) / 0.16)).max(0.0);

    let blocks = ((TAU * (ring_idx as f32 * ring_pitch).max(16.0)) / 6.4)
        .round()
        .max(12.0);
    let stagger = if ring_idx % 2 == 0 { 0.0 } else { 0.5 };
    let blk_f = theta / TAU * blocks + stagger;
    let blk_idx = blk_f.floor() as i32;
    let blk_frac = blk_f - blk_f.floor();
    let ang_seam = (1.0 - smooth01((blk_frac.min(1.0 - blk_frac)) / 0.14)).max(0.0);
    let seam = radial_seam.max(ang_seam);

    let h = stone_hash(ring_idx, blk_idx.rem_euclid(blocks as i32));
    let h2 = stone_hash(ring_idx + 37, blk_idx.rem_euclid(blocks as i32) + 19);

    let honey_stone = Vec3::new(0.85, 0.68, 0.42);
    let cream_limestone = Vec3::new(0.93, 0.81, 0.59);
    let warm_terracotta = Vec3::new(0.75, 0.54, 0.34);
    let trim_amber = Vec3::new(0.64, 0.44, 0.25);

    let mut stone = honey_stone
        .lerp(cream_limestone, h)
        .lerp(warm_terracotta, 0.38 * h2);

    let is_trim_band =
        (44.0..=48.2).contains(&r) || (75.5..=79.8).contains(&r) || (103.2..=108.4).contains(&r);
    if is_trim_band {
        stone = stone.lerp(trim_amber, 0.68);
    }

    let sun_wash = 0.94 + 0.09 * ops::sin_cos(x * 0.035 - z * 0.028).0;
    stone *= sun_wash;

    let moss_creep = smooth01((r - 89.0) / 19.0) * (0.48 + 0.52 * h2);
    let mortar_dry = Vec3::new(0.35, 0.25, 0.17);
    let mortar_moss = Vec3::new(0.13, 0.36, 0.10);
    let mortar = mortar_dry.lerp(mortar_moss, moss_creep);

    let final_col = stone.lerp(mortar, seam * 0.84);
    [final_col.x, final_col.y, final_col.z, 1.0]
}

pub(crate) fn plaza_cobblestone_mesh() -> Mesh {
    let radial_rings = 48_u32;
    let segments = 144_u32;
    let stride = segments + 1;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();

    for ring in 0..=radial_rings {
        let r = PLAZA_RADIUS * (ring as f32 / radial_rings as f32);
        for seg in 0..=segments {
            let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
            let x = r * cos_a;
            let z = r * sin_a;
            positions.push([x, 0.0, z]);
            normals.push([0.0, 1.0, 0.0]);
            colors.push(plaza_cobble_color_at(x, z));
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
    let wall_col = [0.44, 0.35, 0.25, 1.0];
    for seg in 0..=segments {
        let (sin_a, cos_a) = ops::sin_cos(TAU * seg as f32 / segments as f32);
        let x = PLAZA_RADIUS * cos_a;
        let z = PLAZA_RADIUS * sin_a;
        positions.push([x, 0.0, z]);
        normals.push([cos_a, 0.0, sin_a]);
        colors.push(plaza_cobble_color_at(x, z));
        positions.push([x, -2.4, z]);
        normals.push([cos_a, 0.0, sin_a]);
        colors.push(wall_col);
    }
    for seg in 0..segments {
        let a = outer_base + seg * 2;
        let b = a + 2;
        indices.extend_from_slice(&[a + 1, a, b + 1, b + 1, a, b]);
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

fn waterfall_notch_factor(theta: f32, waterfall_degs: &[f32]) -> f32 {
    let mut notch: f32 = 0.0;
    for &deg in waterfall_degs {
        let wf_theta = TAU - deg.to_radians();
        let mut diff = (theta - wf_theta).rem_euclid(TAU);
        if diff > PI {
            diff = TAU - diff;
        }
        let n = 1.0 - smooth01(diff / 0.085);
        notch = notch.max(n);
    }
    notch
}

fn cliff_crag_offset(theta: f32, depth_t: f32) -> f32 {
    let buttress_6 = ops::sin_cos(theta * 6.0 + 0.42).0;
    let buttress_11 = ops::sin_cos(theta * 11.0 - 1.15 + depth_t * 1.9).1;
    let facet_19 = ops::sin_cos(theta * 19.0 + depth_t * 3.6).0;
    let facet_31 = ops::sin_cos(theta * 31.0 - depth_t * 4.4).1;
    let env = smooth01(depth_t / 0.14) * (1.0 - 0.24 * depth_t);
    (5.2 * buttress_6 + 4.4 * buttress_11 + 2.8 * facet_19 + 1.5 * facet_31) * env
}

pub(crate) fn sculpted_island_cliff_mesh(waterfall_degs: &[f32]) -> Mesh {
    let segments = 96_u32;
    let strata: [(f32, f32); 12] = [
        (0.01, 238.4),
        (-0.95, 241.8),
        (-3.1, 240.3),
        (-7.4, 238.6),
        (-13.8, 236.2),
        (-21.5, 231.0),
        (-29.5, 221.5),
        (-37.5, 204.0),
        (-44.5, 174.0),
        (-49.8, 126.0),
        (-52.8, 68.0),
        (-54.4, 24.0),
    ];

    let stride = segments + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for (s_idx, &(y_base, r_base)) in strata.iter().enumerate() {
        let depth_t = ((-y_base) / 54.5).clamp(0.0, 1.0);
        for seg in 0..=segments {
            let theta = TAU * seg as f32 / segments as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            let notch = waterfall_notch_factor(theta, waterfall_degs);

            let (r, y, relief) = if s_idx == 0 {
                (r_base - 1.8 * notch, y_base, 0.0)
            } else if s_idx <= 2 {
                let scallop =
                    1.25 * ops::sin_cos(theta * 14.0).0 + 0.70 * ops::sin_cos(theta * 23.0).1;
                let r_lip = r_base + scallop * (1.0 - notch) - 4.2 * notch;
                let y_lip = y_base - 0.30 * ops::sin_cos(theta * 11.0 + 0.7).0 * (1.0 - notch);
                (r_lip, y_lip, scallop)
            } else {
                let crag = cliff_crag_offset(theta, depth_t);
                let spire_wave = if s_idx >= 7 {
                    6.8 * ops::sin_cos(theta * 9.0 + 0.8).0 * smooth01((depth_t - 0.55) / 0.45)
                } else {
                    0.0
                };
                let notch_cut = notch * (1.0 - smooth01(depth_t / 0.35)) * 3.8;
                let y_jag = if (7..=9).contains(&s_idx) {
                    0.95 * ops::sin_cos(theta * 9.0 + 0.8).0
                } else {
                    0.42 * ops::sin_cos(theta * 13.0 + s_idx as f32).1
                };
                (
                    (r_base + crag + spire_wave - notch_cut).max(8.0),
                    (y_base - y_jag).clamp(-55.0, 0.02),
                    crag + spire_wave,
                )
            };

            let col = if s_idx <= 1 {
                let c = Vec3::new(0.18, 0.53, 0.08).lerp(
                    Vec3::new(0.27, 0.64, 0.10),
                    (0.5 + 0.35 * relief).clamp(0.0, 1.0),
                );
                [c.x, c.y, c.z, 1.0]
            } else if s_idx == 2 {
                [0.045, 0.225, 0.048, 1.0]
            } else if s_idx <= 4 {
                let earth_t = if s_idx == 3 { 0.25 } else { 0.82 };
                let ochre = Vec3::new(0.68, 0.40, 0.18);
                let terracotta = Vec3::new(0.47, 0.24, 0.12);
                let ao = (1.0 + relief * 0.032).clamp(0.62, 1.18);
                let c = ochre.lerp(terracotta, earth_t) * ao;
                [c.x, c.y, c.z, 1.0]
            } else {
                let rock_t = ((depth_t - 0.26) / 0.74).clamp(0.0, 1.0);
                let warm_granite = Vec3::new(0.41, 0.33, 0.28);
                let dark_slate = Vec3::new(0.21, 0.18, 0.21);
                let abyss_basalt = Vec3::new(0.08, 0.08, 0.13);
                let base_rock = warm_granite
                    .lerp(dark_slate, smooth01(rock_t * 1.35))
                    .lerp(abyss_basalt, smooth01((rock_t - 0.38) / 0.62));
                let crevice_ao = (1.0 + relief * 0.042).clamp(0.48, 1.22);
                let c = base_rock * crevice_ao;
                [c.x, c.y, c.z, 1.0]
            };

            positions.push([r * cos_a, y, r * sin_a]);
            colors.push(col);
        }
    }

    let ring0 = 0_u32;
    let ring1 = stride;
    for seg in 0..segments {
        let a = ring0 + seg;
        let b = ring1 + seg;
        indices.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
    }

    for s in 1..(strata.len() as u32 - 1) {
        let row_hi = s * stride;
        let row_lo = (s + 1) * stride;
        for seg in 0..segments {
            let tl = row_hi + seg;
            let tr = tl + 1;
            let bl = row_lo + seg;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, tr, bl, tr, br, bl]);
        }
    }

    let apex_idx = positions.len() as u32;
    positions.push([0.0, -55.5, 0.0]);
    colors.push([0.06, 0.06, 0.11, 1.0]);
    let last_row = (strata.len() as u32 - 1) * stride;
    for seg in 0..segments {
        let v0 = last_row + seg;
        let v1 = v0 + 1;
        indices.extend_from_slice(&[v0, v1, apex_idx]);
    }

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    faceted_colored(base)
}

pub(crate) fn sub_islet_crag_mesh(seed: f32) -> Mesh {
    let segments = 14_u32;
    let rings: [(f32, f32); 6] = [
        (0.45, 0.94),
        (-0.15, 1.06),
        (-0.95, 0.96),
        (-2.20, 0.78),
        (-3.80, 0.48),
        (-5.20, 0.20),
    ];
    let stride = segments + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let top_center = 0_u32;
    positions.push([0.0, 0.62, 0.0]);
    colors.push([0.24, 0.60, 0.10, 1.0]);

    for (r_idx, &(y_b, r_b)) in rings.iter().enumerate() {
        for seg in 0..=segments {
            let theta = TAU * seg as f32 / segments as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            let wob = 1.0
                + 0.16 * ops::sin_cos(theta * 3.0 + seed).0
                + 0.11 * ops::sin_cos(theta * 5.0 - seed * 1.7 + r_idx as f32).1;
            let r = r_b * wob;
            let y = y_b + 0.08 * ops::sin_cos(theta * 4.0 + seed).0;
            let col = if r_idx <= 1 {
                [0.16, 0.50, 0.08, 1.0]
            } else if r_idx == 2 {
                [0.60, 0.36, 0.19, 1.0]
            } else if r_idx == 3 {
                [0.36, 0.38, 0.52, 1.0]
            } else {
                [0.18, 0.23, 0.42, 1.0]
            };
            positions.push([r * cos_a, y, r * sin_a]);
            colors.push(col);
        }
    }

    let first_ring = 1_u32;
    for seg in 0..segments {
        indices.extend_from_slice(&[top_center, first_ring + seg + 1, first_ring + seg]);
    }

    for r_idx in 0..(rings.len() as u32 - 1) {
        let row_hi = first_ring + r_idx * stride;
        let row_lo = row_hi + stride;
        for seg in 0..segments {
            let tl = row_hi + seg;
            let tr = tl + 1;
            let bl = row_lo + seg;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, tr, bl, tr, br, bl]);
        }
    }

    let apex = positions.len() as u32;
    positions.push([0.0, -6.35, 0.0]);
    colors.push([0.13, 0.17, 0.34, 1.0]);
    let last_ring = first_ring + (rings.len() as u32 - 1) * stride;
    for seg in 0..segments {
        indices.extend_from_slice(&[last_ring + seg, last_ring + seg + 1, apex]);
    }

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    faceted_colored(base)
}

fn cloud_collar_puff_mesh() -> Mesh {
    let mut mesh = Sphere::new(1.0).mesh().ico(2).unwrap();
    mesh.asset_usage = RenderAssetUsages::default();
    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(normals)) => normals
            .iter()
            .map(|&n| {
                let nv = Vec3::from_array(n).normalize_or_zero();
                let up_t = ((nv.y + 0.5) / 1.4).clamp(0.0, 1.0);
                let c = Vec3::new(0.32, 0.56, 0.90).lerp(Vec3::new(0.95, 0.98, 1.0), up_t);
                [c.x, c.y, c.z, 0.85]
            })
            .collect(),
        _ => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

pub(crate) fn init_environment_art(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> EnvironmentArt {
    EnvironmentArt {
        contact_shadow: meshes.add(contact_shadow_disc_mesh()),
        contact_shadow_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        moss_turf: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(58, 158, 44),
            perceptual_roughness: 0.82,
            reflectance: 0.22,
            ..default()
        }),
        sun_clover: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(102, 198, 48),
            perceptual_roughness: 0.74,
            reflectance: 0.26,
            ..default()
        }),
        shade_canopy: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(28, 122, 46),
            perceptual_roughness: 0.80,
            reflectance: 0.20,
            ..default()
        }),
        orchard_bark: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(116, 68, 38),
            perceptual_roughness: 0.86,
            reflectance: 0.18,
            ..default()
        }),
        orchard_peach: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 190, 42),
            emissive: LinearRgba::rgb(1.45, 0.82, 0.10),
            perceptual_roughness: 0.24,
            ..default()
        }),
        orchard_berry: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(252, 64, 150),
            emissive: LinearRgba::rgb(1.42, 0.22, 0.68),
            perceptual_roughness: 0.24,
            ..default()
        }),
        blossom_pink: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 134, 194),
            emissive: LinearRgba::rgb(0.32, 0.08, 0.18),
            perceptual_roughness: 0.45,
            ..default()
        }),
        blossom_gold: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 220, 78),
            emissive: LinearRgba::rgb(0.35, 0.24, 0.05),
            perceptual_roughness: 0.45,
            ..default()
        }),
        awning_cream: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(248, 236, 208),
            perceptual_roughness: 0.78,
            ..default()
        }),
        awning_terracotta: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(216, 94, 52),
            perceptual_roughness: 0.76,
            ..default()
        }),
        lantern_glow: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 236, 146),
            emissive: LinearRgba::rgb(3.8, 2.75, 0.78),
            perceptual_roughness: 0.20,
            ..default()
        }),
        wet_masonry: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(92, 108, 136),
            perceptual_roughness: 0.54,
            reflectance: 0.36,
            ..default()
        }),
        white_vertex_lit: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.80,
            reflectance: 0.24,
            ..default()
        }),
        cloud_wisp_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(0.14, 0.24, 0.44),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.88,
            ..default()
        }),
        cloud_wisp_mesh: meshes.add(cloud_collar_puff_mesh()),
    }
}

pub(crate) fn spawn_plaza_embankments_and_cliffs<F>(
    commands: &mut Commands,
    kit: SharedEnvKit<'_>,
    waterfall_degs: &[f32],
    annular_prism: F,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) where
    F: Fn(f32, f32, f32, f32, u32) -> Mesh,
{
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cone_mesh = kit.cone;
    let ico_mesh = kit.ico;
    let octa_mesh = kit.octa;
    let sandstone_mat = kit.sandstone;
    let temple_stone_mat = kit.temple_stone;
    let gold_mat = kit.gold;
    commands.spawn((
        Mesh3d(meshes.add(plaza_cobblestone_mesh())),
        MeshMaterial3d(env_art.white_vertex_lit.clone()),
    ));

    let medallion_teal = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(36, 174, 164),
        perceptual_roughness: 0.42,
        reflectance: 0.42,
        ..default()
    });
    let medallion_bronze = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(212, 152, 62),
        metallic: 0.62,
        perceptual_roughness: 0.36,
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(21.4, 24.4))),
        MeshMaterial3d(medallion_bronze.clone()),
        Transform::from_xyz(0.0, 0.025, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(13.0, 15.8))),
        MeshMaterial3d(medallion_teal.clone()),
        Transform::from_xyz(0.0, 0.032, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(7.4, 9.6))),
        MeshMaterial3d(gold_mat.clone()),
        Transform::from_xyz(0.0, 0.04, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(5.6))),
        MeshMaterial3d(gold_mat.clone()),
        Transform::from_xyz(0.0, 0.048, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    for ray in 0..16 {
        let ang = ray as f32 * TAU / 16.0;
        let (s, c) = ops::sin_cos(ang);
        let is_major = ray % 2 == 0;
        let r_mid = if is_major { 18.4 } else { 17.8 };
        let len = if is_major { 5.4 } else { 3.6 };
        let mat = if is_major {
            gold_mat.clone()
        } else {
            medallion_teal.clone()
        };
        commands.spawn((
            Mesh3d(block_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(r_mid * c, 0.028, r_mid * s)
                .with_rotation(Quat::from_rotation_y(-ang + FRAC_PI_4))
                .with_scale(Vec3::new(len * 0.52, 0.04, len * 0.52)),
        ));
    }

    for &(r_in, r_out) in &[(45.2_f32, 47.0_f32), (76.4, 78.2), (103.8, 106.0)] {
        commands.spawn((
            Mesh3d(meshes.add(Annulus::new(r_in, r_out))),
            MeshMaterial3d(medallion_bronze.clone()),
            Transform::from_xyz(0.0, 0.016, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        ));
    }

    for tuft in 0..24 {
        let deg = tuft as f32 * 15.0 + 7.5;
        if (deg.rem_euclid(45.0) - 22.5).abs() > 11.0 {
            continue;
        }
        let (s, c) = ops::sin_cos(deg.to_radians());
        let r = 105.8 + (tuft % 3) as f32 * 0.6;
        commands.spawn((
            Mesh3d(ico_mesh.clone()),
            MeshMaterial3d(if tuft % 2 == 0 {
                env_art.moss_turf.clone()
            } else {
                env_art.sun_clover.clone()
            }),
            Transform::from_xyz(r * c, 0.14, -r * s).with_scale(Vec3::new(1.8, 0.34, 1.4)),
        ));
    }

    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            PLAZA_RADIUS - 2.4,
            PLAZA_RADIUS + 0.2,
            0.30,
            -0.14,
            64,
        ))),
        MeshMaterial3d(sandstone_mat.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            PLAZA_RADIUS - 0.6,
            PLAZA_RADIUS + 0.45,
            -0.12,
            -1.05,
            64,
        ))),
        MeshMaterial3d(temple_stone_mat.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            PLAZA_RADIUS - 0.2,
            PLAZA_RADIUS + 1.25,
            -1.02,
            -1.78,
            64,
        ))),
        MeshMaterial3d(env_art.moss_turf.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            PLAZA_RADIUS + 0.1,
            PLAZA_RADIUS + 1.55,
            -1.75,
            -5.8,
            64,
        ))),
        MeshMaterial3d(env_art.wet_masonry.clone()),
    ));

    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            OUTER_RING_INNER - 0.2,
            OUTER_RING_INNER + 2.4,
            0.30,
            -0.14,
            72,
        ))),
        MeshMaterial3d(sandstone_mat.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            OUTER_RING_INNER - 0.45,
            OUTER_RING_INNER + 0.6,
            -0.12,
            -1.05,
            72,
        ))),
        MeshMaterial3d(temple_stone_mat.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            OUTER_RING_INNER - 1.25,
            OUTER_RING_INNER + 0.2,
            -1.02,
            -1.78,
            72,
        ))),
        MeshMaterial3d(env_art.moss_turf.clone()),
    ));
    commands.spawn((
        Mesh3d(meshes.add(annular_prism(
            OUTER_RING_INNER - 1.55,
            OUTER_RING_INNER - 0.1,
            -1.75,
            -5.8,
            72,
        ))),
        MeshMaterial3d(env_art.wet_masonry.clone()),
    ));

    for k in 0..48 {
        let ang = k as f32 * TAU / 48.0;
        let (s, c) = ops::sin_cos(ang);
        commands.spawn((
            Mesh3d(block_mesh.clone()),
            MeshMaterial3d(sandstone_mat.clone()),
            Transform::from_xyz(110.25 * c, -0.42, 110.25 * s)
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::new(0.85, 1.35, 2.2)),
        ));
        commands.spawn((
            Mesh3d(block_mesh.clone()),
            MeshMaterial3d(sandstone_mat.clone()),
            Transform::from_xyz(141.75 * c, -0.42, 141.75 * s)
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::new(0.85, 1.35, 2.4)),
        ));
    }

    let canal_sand_bed = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(28, 152, 188),
        perceptual_roughness: 0.86,
        ..default()
    });
    let canal_deep_trench = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(12, 86, 152),
        perceptual_roughness: 0.88,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(108.0, 144.0))),
        MeshMaterial3d(canal_sand_bed),
        Transform::from_xyz(0.0, -5.85, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(114.5, 137.5))),
        MeshMaterial3d(canal_deep_trench),
        Transform::from_xyz(0.0, -5.70, 0.0).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));

    commands.spawn((
        Mesh3d(meshes.add(sculpted_island_cliff_mesh(waterfall_degs))),
        MeshMaterial3d(env_art.white_vertex_lit.clone()),
    ));

    let cliff_stone = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(112, 92, 82),
        perceptual_roughness: 0.86,
        ..default()
    });
    let deep_crag = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(38, 34, 48),
        perceptual_roughness: 0.90,
        ..default()
    });
    let ledge_crag_mesh = meshes.add(sub_islet_crag_mesh(2.7));

    for k in 0..16 {
        let deg = 172.0 + k as f32 * 12.2;
        if waterfall_degs.iter().any(|&w| (deg - w).abs() < 9.5) {
            continue;
        }
        let (s, c) = ops::sin_cos(deg.to_radians());
        let r = 236.8 - (k % 3) as f32 * 2.4;
        let y = -5.5 - (k % 3) as f32 * 4.5;
        let pos = Vec3::new(r * c, y, -r * s);
        let yaw = ops::atan2(c, -s);
        let w = 6.2 + (k % 2) as f32 * 2.0;
        commands.spawn((
            Mesh3d(ledge_crag_mesh.clone()),
            MeshMaterial3d(env_art.white_vertex_lit.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw + k as f32 * 0.4))
                .with_scale(Vec3::new(w, 2.2, 4.8)),
        ));
    }

    for k in 0..14 {
        let deg = 180.0 + k as f32 * 13.5;
        let (s, c) = ops::sin_cos(deg.to_radians());
        let r = 196.0 + (k % 3) as f32 * 11.0;
        let h = 15.0 + (k % 2) as f32 * 4.0;
        commands.spawn((
            Mesh3d(cone_mesh.clone()),
            MeshMaterial3d(deep_crag.clone()),
            Transform::from_xyz(r * c, -41.0, -r * s)
                .with_rotation(Quat::from_rotation_x(PI))
                .with_scale(Vec3::new(8.8, h, 8.4)),
        ));
    }

    spawn_detached_sub_islets(
        commands,
        env_art,
        cone_mesh,
        ico_mesh,
        octa_mesh,
        &cliff_stone,
        meshes,
    );
}

fn spawn_detached_sub_islets(
    commands: &mut Commands,
    env_art: &EnvironmentArt,
    cone_mesh: &Handle<Mesh>,
    ico_mesh: &Handle<Mesh>,
    octa_mesh: &Handle<Mesh>,
    cliff_stone: &Handle<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
) {
    let specs: [(f32, f32, f32, f32, bool); 8] = [
        (14.0, 270.0, 3.5, 13.5, true),
        (34.0, 280.0, 9.5, 15.0, false),
        (68.0, 276.0, 13.0, 14.5, true),
        (112.0, 278.0, 12.0, 14.5, false),
        (148.0, 280.0, 8.0, 15.2, true),
        (170.0, 269.0, 2.0, 13.2, false),
        (207.5, 265.0, -5.5, 13.8, true),
        (352.0, 267.0, 1.5, 12.2, false),
    ];

    for (idx, (deg, r, y, rad, peach_tree)) in specs.into_iter().enumerate() {
        let crag_mesh = meshes.add(sub_islet_crag_mesh(idx as f32 * 1.9 + 0.5));
        let (s, c) = ops::sin_cos(deg.to_radians());
        let pos = Vec3::new(r * c, y, -r * s);

        commands
            .spawn((
                Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(idx as f32)),
                Visibility::default(),
            ))
            .with_children(|islet| {
                islet.spawn((
                    Mesh3d(crag_mesh),
                    MeshMaterial3d(env_art.white_vertex_lit.clone()),
                    Transform::from_scale(Vec3::new(rad, rad * 0.36, rad * 0.92)),
                ));

                if idx % 2 == 0 {
                    spawn_mini_orchard_tree(
                        islet,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(-1.2, rad * 0.20, 0.8),
                        0.58,
                        peach_tree,
                    );
                } else {
                    let crystal_mat = if peach_tree {
                        env_art.orchard_peach.clone()
                    } else {
                        env_art.orchard_berry.clone()
                    };
                    for k in 0..3 {
                        let a = k as f32 * 2.1;
                        let (sa, ca) = ops::sin_cos(a);
                        islet.spawn((
                            Mesh3d(octa_mesh.clone()),
                            MeshMaterial3d(crystal_mat.clone()),
                            Transform::from_xyz(2.6 * ca, rad * 0.22 + 2.2, 2.6 * sa)
                                .with_rotation(Quat::from_euler(
                                    EulerRot::YXZ,
                                    a,
                                    0.25 * (k as f32 - 1.0),
                                    0.18,
                                ))
                                .with_scale(Vec3::new(1.5, 3.4 - k as f32 * 0.5, 1.5)),
                            NotShadowCaster,
                        ));
                    }
                }

                islet.spawn((
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(cliff_stone.clone()),
                    Transform::from_xyz(rad * 0.42, rad * 0.20 + 0.8, -rad * 0.24)
                        .with_scale(Vec3::new(2.6, 1.8, 2.2)),
                ));

                for rub in 0..3 {
                    let a = rub as f32 * 2.2 + 0.6;
                    let (sa, ca) = ops::sin_cos(a);
                    islet.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(cliff_stone.clone()),
                        Transform::from_xyz(
                            (rad * 0.85 + 3.5) * ca,
                            -rad * 1.45 - rub as f32 * 3.8,
                            (rad * 0.85 + 3.5) * sa,
                        )
                        .with_rotation(Quat::from_rotation_z(a))
                        .with_scale(Vec3::new(2.1, 1.6, 1.9)),
                    ));
                }
            });
    }
}

fn spawn_mini_orchard_tree(
    parent: &mut ChildSpawnerCommands,
    env_art: &EnvironmentArt,
    cone_mesh: &Handle<Mesh>,
    ico_mesh: &Handle<Mesh>,
    offset: Vec3,
    scale: f32,
    peach_fruits: bool,
) {
    let fruit_mat = if peach_fruits {
        env_art.orchard_peach.clone()
    } else {
        env_art.orchard_berry.clone()
    };

    parent
        .spawn((
            Transform::from_translation(offset).with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|tree| {
            tree.spawn((
                Mesh3d(env_art.contact_shadow.clone()),
                MeshMaterial3d(env_art.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.06, 0.0).with_scale(Vec3::splat(9.5)),
                NotShadowCaster,
            ));
            tree.spawn((
                Mesh3d(cone_mesh.clone()),
                MeshMaterial3d(env_art.orchard_bark.clone()),
                Transform::from_xyz(0.0, 4.8, 0.0)
                    .with_rotation(Quat::from_rotation_z(0.08))
                    .with_scale(Vec3::new(2.4, 9.8, 2.3)),
            ));
            for side in [-1.0_f32, 1.0] {
                tree.spawn((
                    Mesh3d(cone_mesh.clone()),
                    MeshMaterial3d(env_art.orchard_bark.clone()),
                    Transform::from_xyz(side * 2.1, 8.6, side * 0.4)
                        .with_rotation(Quat::from_rotation_z(-side * 0.58))
                        .with_scale(Vec3::new(1.15, 5.2, 1.15)),
                ));
            }

            tree.spawn((
                Mesh3d(ico_mesh.clone()),
                MeshMaterial3d(env_art.shade_canopy.clone()),
                Transform::from_xyz(0.0, 11.4, 0.0).with_scale(Vec3::new(8.8, 5.8, 8.6)),
            ));
            tree.spawn((
                Mesh3d(ico_mesh.clone()),
                MeshMaterial3d(env_art.moss_turf.clone()),
                Transform::from_xyz(-3.0, 12.8, 1.5).with_scale(Vec3::new(6.2, 4.9, 6.0)),
            ));
            tree.spawn((
                Mesh3d(ico_mesh.clone()),
                MeshMaterial3d(env_art.moss_turf.clone()),
                Transform::from_xyz(3.1, 12.6, -1.3).with_scale(Vec3::new(6.0, 4.8, 5.9)),
            ));
            tree.spawn((
                Mesh3d(ico_mesh.clone()),
                MeshMaterial3d(env_art.sun_clover.clone()),
                Transform::from_xyz(0.2, 15.2, 0.4).with_scale(Vec3::new(6.6, 4.8, 6.4)),
            ));

            for f in 0..8 {
                let ang = f as f32 * TAU / 8.0 + 0.30;
                let (sf, cf) = ops::sin_cos(ang);
                let r_f = if f % 2 == 0 { 7.8 } else { 6.2 };
                let y_f = if f % 2 == 0 { 11.8 } else { 14.4 };
                tree.spawn((
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(fruit_mat.clone()),
                    Transform::from_xyz(r_f * cf, y_f, r_f * sf).with_scale(Vec3::splat(2.12)),
                    NotShadowCaster,
                ));
            }
        });
}

fn bridge_vault_y(z: f32) -> f32 {
    let abs_z = z.abs();
    if abs_z >= 13.4 {
        -3.2
    } else {
        let u = abs_z / 13.4;
        -1.55 + 3.05 * (1.0 - u * u)
    }
}

pub(crate) fn arched_stone_bridge_mesh(hw: f32) -> Mesh {
    let z_steps = 18_u32;
    let x_steps = 6_u32;
    let span = OUTER_RING_INNER - PLAZA_RADIUS;
    let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
    let half_z = 0.5 * span + 0.45;
    let outer_x = hw + 0.36;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut push_quad = |p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, col: [f32; 4]| {
        let base = positions.len() as u32;
        positions.extend_from_slice(&[p0.to_array(), p1.to_array(), p2.to_array(), p3.to_array()]);
        colors.extend_from_slice(&[col, col, col, col]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    for iz in 0..z_steps {
        let tz0 = iz as f32 / z_steps as f32;
        let tz1 = (iz + 1) as f32 / z_steps as f32;
        let z0 = -half_z + 2.0 * half_z * tz0;
        let z1 = -half_z + 2.0 * half_z * tz1;
        let y_top0 = bridge_arch_y(mid_r + z0);
        let y_top1 = bridge_arch_y(mid_r + z1);
        let y_bot0 = bridge_vault_y(z0);
        let y_bot1 = bridge_vault_y(z1);

        for ix in 0..x_steps {
            let tx0 = ix as f32 / x_steps as f32;
            let tx1 = (ix + 1) as f32 / x_steps as f32;
            let x0 = -outer_x + 2.0 * outer_x * tx0;
            let x1 = -outer_x + 2.0 * outer_x * tx1;

            let is_edge = ix == 0 || ix + 1 == x_steps;
            let h = stone_hash(iz as i32, ix as i32);
            let cobble = if is_edge {
                Vec3::new(0.55, 0.52, 0.55)
            } else {
                Vec3::new(0.76, 0.60, 0.38).lerp(Vec3::new(0.86, 0.72, 0.48), h)
            };
            push_quad(
                Vec3::new(x0, y_top0, z0),
                Vec3::new(x0, y_top1, z1),
                Vec3::new(x1, y_top1, z1),
                Vec3::new(x1, y_top0, z0),
                [cobble.x, cobble.y, cobble.z, 1.0],
            );

            let vault_shade = if (0.5 * (z0 + z1)).abs() < 13.4 {
                Vec3::new(0.22, 0.24, 0.32)
            } else {
                Vec3::new(0.18, 0.20, 0.28)
            };
            push_quad(
                Vec3::new(x0, y_bot0, z0),
                Vec3::new(x1, y_bot0, z0),
                Vec3::new(x1, y_bot1, z1),
                Vec3::new(x0, y_bot1, z1),
                [vault_shade.x, vault_shade.y, vault_shade.z, 1.0],
            );
        }

        let spandrel = if iz % 2 == 0 {
            [0.54, 0.51, 0.54, 1.0]
        } else {
            [0.46, 0.44, 0.48, 1.0]
        };
        push_quad(
            Vec3::new(outer_x, y_top0, z0),
            Vec3::new(outer_x, y_top1, z1),
            Vec3::new(outer_x, y_bot1, z1),
            Vec3::new(outer_x, y_bot0, z0),
            spandrel,
        );
        push_quad(
            Vec3::new(-outer_x, y_top1, z1),
            Vec3::new(-outer_x, y_top0, z0),
            Vec3::new(-outer_x, y_bot0, z0),
            Vec3::new(-outer_x, y_bot1, z1),
            spandrel,
        );
    }

    let end_col = [0.64, 0.57, 0.49, 1.0];
    let y_top_neg = bridge_arch_y(mid_r - half_z);
    let y_bot_neg = bridge_vault_y(-half_z);
    push_quad(
        Vec3::new(-outer_x, y_top_neg, -half_z),
        Vec3::new(outer_x, y_top_neg, -half_z),
        Vec3::new(outer_x, y_bot_neg, -half_z),
        Vec3::new(-outer_x, y_bot_neg, -half_z),
        end_col,
    );
    let y_top_pos = bridge_arch_y(mid_r + half_z);
    let y_bot_pos = bridge_vault_y(half_z);
    push_quad(
        Vec3::new(outer_x, y_top_pos, half_z),
        Vec3::new(-outer_x, y_top_pos, half_z),
        Vec3::new(-outer_x, y_bot_pos, half_z),
        Vec3::new(outer_x, y_bot_pos, half_z),
        end_col,
    );

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    faceted_colored(base)
}

pub(crate) fn spawn_arched_stone_bridge<S, B>(
    commands: &mut Commands,
    sector_marker: fn() -> S,
    bridge_marker: B,
    kit: SharedEnvKit<'_>,
    (deity, deity_count): (usize, usize),
    bridge_mesh: &Handle<Mesh>,
    deity_primary: &Handle<StandardMaterial>,
) where
    S: Component,
    B: Component,
{
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cyl_mesh = kit.cyl;
    let octa_mesh = kit.octa;
    let stone_mat = kit.temple_stone;
    let gold_mat = kit.gold;
    let (_, radial, _) = totem_axes(deity, deity_count);
    let mid_r = 0.5 * (PLAZA_RADIUS + OUTER_RING_INNER);
    let root_pos = ground_pt(WORLD_SIZE / 2.0 + radial * mid_r);
    let yaw = ops::atan2(radial.x, -radial.y);
    let hw = bridge_half_width(deity_count);
    let span = OUTER_RING_INNER - PLAZA_RADIUS;

    commands
        .spawn((
            sector_marker(),
            bridge_marker,
            Transform::from_translation(root_pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .with_children(|bridge| {
            bridge.spawn((
                Mesh3d(bridge_mesh.clone()),
                MeshMaterial3d(env_art.white_vertex_lit.clone()),
                Transform::default(),
            ));

            let rail_w = (0.68_f32).min(hw * 0.24);
            let rail_x = hw + 0.34;

            for side in [-1.0_f32, 1.0] {
                bridge.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(gold_mat.clone()),
                    Transform::from_xyz(side * (rail_x + 0.25), 2.08, 0.0)
                        .with_scale(Vec3::new(0.62, 1.65, 3.0)),
                ));

                let rail_segs = 6;
                for seg in 0..rail_segs {
                    let z0 = -0.5 * span + span * (seg as f32 / rail_segs as f32);
                    let z1 = -0.5 * span + span * ((seg + 1) as f32 / rail_segs as f32);
                    let y0 = bridge_arch_y(mid_r + z0);
                    let y1 = bridge_arch_y(mid_r + z1);
                    let dz = z1 - z0;
                    let dy = y1 - y0;
                    let len = dz.hypot(dy);
                    let pitch = -ops::atan2(dy, dz);
                    let rot = Quat::from_rotation_x(pitch);
                    let up_n = rot * Vec3::Y;
                    let mid_pt = Vec3::new(side * rail_x, 0.5 * (y0 + y1), 0.5 * (z0 + z1));

                    bridge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(gold_mat.clone()),
                        Transform::from_translation(mid_pt + up_n * 1.24)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(rail_w * 1.08, 0.32, len + 0.08)),
                    ));
                    bridge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(env_art.wet_masonry.clone()),
                        Transform::from_translation(mid_pt + up_n * 0.16)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(rail_w * 0.96, 0.32, len + 0.05)),
                    ));
                }

                if deity_count <= 32 {
                    for post in 0..=6 {
                        let z_p = -0.46 * span + 0.92 * span * (post as f32 / 6.0);
                        let y_p = bridge_arch_y(mid_r + z_p);
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(stone_mat.clone()),
                            Transform::from_xyz(side * rail_x, y_p + 0.72, z_p)
                                .with_scale(Vec3::new(rail_w * 0.85, 1.15, rail_w * 0.85)),
                        ));
                    }
                }
            }

            if deity_count <= 20 {
                for &(end_z, lantern_h, with_pennant) in &[
                    (-0.5 * span - 0.9, 5.4_f32, true),
                    (0.5 * span + 0.9, 6.8_f32, true),
                ] {
                    for side in [-1.0_f32, 1.0] {
                        let post_x = side * (hw + 1.05);
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(stone_mat.clone()),
                            Transform::from_xyz(post_x, 1.0, end_z)
                                .with_scale(Vec3::new(1.25, 2.0, 1.25)),
                        ));
                        bridge.spawn((
                            Mesh3d(cyl_mesh.clone()),
                            MeshMaterial3d(gold_mat.clone()),
                            Transform::from_xyz(post_x, 2.0 + 0.5 * lantern_h, end_z)
                                .with_scale(Vec3::new(0.32, lantern_h, 0.32)),
                        ));
                        bridge.spawn((
                            Mesh3d(octa_mesh.clone()),
                            MeshMaterial3d(env_art.lantern_glow.clone()),
                            Transform::from_xyz(post_x, 2.35 + lantern_h, end_z)
                                .with_scale(Vec3::new(0.78, 1.05, 0.78)),
                            NotShadowCaster,
                        ));
                        if with_pennant {
                            bridge.spawn((
                                Mesh3d(block_mesh.clone()),
                                MeshMaterial3d(deity_primary.clone()),
                                Transform::from_xyz(
                                    post_x + side * 1.15,
                                    1.2 + lantern_h * 0.72,
                                    end_z,
                                )
                                .with_scale(Vec3::new(2.1, 3.0, 0.28)),
                            ));
                        }
                    }
                }
            }
        });
}

pub(crate) fn spawn_outer_ring_walkways_and_orchards<S>(
    commands: &mut Commands,
    sector_marker: fn() -> S,
    kit: SharedEnvKit<'_>,
    deity_count: usize,
) where
    S: Component,
{
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cyl_mesh = kit.cyl;
    let cone_mesh = kit.cone;
    let ico_mesh = kit.ico;
    let sandstone_mat = kit.sandstone;
    let temple_stone_mat = kit.temple_stone;
    let wood_mat = kit.wood;
    let gold_mat = kit.gold;
    let centre = WORLD_SIZE / 2.0;

    if deity_count <= 32 {
        let step_w = (bridge_half_width(deity_count) * 0.72).clamp(2.2, 8.8);
        for d in 0..deity_count {
            let (_, radial, tangent) = totem_axes(d, deity_count);
            let yaw = ops::atan2(radial.x, -radial.y);
            let steps = 6;
            for s in 0..steps {
                let r = 145.5
                    + (TOTEM_RING_RADIUS - TOTEM_RADIUS - 148.5) * (s as f32 / (steps - 1) as f32);
                let jitter = if s % 2 == 0 { 0.45 } else { -0.45 };
                let p = ground_pt(centre + radial * r + tangent * jitter);
                commands.spawn((
                    sector_marker(),
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(if s % 2 == 0 {
                        sandstone_mat.clone()
                    } else {
                        temple_stone_mat.clone()
                    }),
                    Transform::from_xyz(p.x, 0.035, p.z)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(step_w, 0.07, 4.4)),
                ));
            }

            if deity_count <= 20 {
                let mid_theta = TAU * (d as f32 + 0.5) / deity_count as f32;
                let (sin_m, cos_m) = ops::sin_cos(mid_theta);
                let mid_dir = Vec2::new(cos_m, sin_m);
                for &bank_r in &[PLAZA_RADIUS - 1.2, OUTER_RING_INNER + 1.2] {
                    let bp = ground_pt(centre + mid_dir * bank_r);
                    commands
                        .spawn((
                            sector_marker(),
                            Mesh3d(cyl_mesh.clone()),
                            MeshMaterial3d(temple_stone_mat.clone()),
                            Transform::from_xyz(bp.x, 0.85, bp.z)
                                .with_scale(Vec3::new(0.75, 1.5, 0.75)),
                        ))
                        .with_children(|bol| {
                            bol.spawn((
                                Mesh3d(ico_mesh.clone()),
                                MeshMaterial3d(gold_mat.clone()),
                                Transform::from_xyz(0.0, 0.62, 0.0)
                                    .with_scale(Vec3::new(1.05, 0.45, 1.05)),
                            ));
                        });
                }
            }
        }
    }

    if !(2..=16).contains(&deity_count) {
        return;
    }

    let wedge_scale = (8.0 / deity_count.max(8) as f32).clamp(0.52, 1.0);

    for d in 0..deity_count {
        let mid_theta = TAU * (d as f32 + 0.5) / deity_count as f32;
        let (sin_m, cos_m) = ops::sin_cos(mid_theta);
        let radial = Vec2::new(cos_m, sin_m);
        let tangent = Vec2::new(-sin_m, cos_m);
        let root = ground_pt(centre + radial * 198.0);
        let inward_yaw = ops::atan2(-radial.x, radial.y);
        let is_back_wedge = sin_m > 0.35;
        let tree_h = if is_back_wedge { 0.82 } else { 0.96 } * wedge_scale;
        let peach_primary = d % 2 == 0;

        commands
            .spawn((
                sector_marker(),
                Transform::from_translation(root).with_rotation(Quat::from_rotation_y(inward_yaw)),
                Visibility::default(),
            ))
            .with_children(|wedge| {
                spawn_mini_orchard_tree(
                    wedge,
                    env_art,
                    cone_mesh,
                    ico_mesh,
                    Vec3::new(-14.5 * wedge_scale, 0.0, -14.0),
                    tree_h,
                    peach_primary,
                );
                spawn_mini_orchard_tree(
                    wedge,
                    env_art,
                    cone_mesh,
                    ico_mesh,
                    Vec3::new(15.0 * wedge_scale, 0.0, -10.5),
                    tree_h * 0.90,
                    !peach_primary,
                );
                if deity_count <= 10 {
                    spawn_mini_orchard_tree(
                        wedge,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(1.5 * wedge_scale, 0.0, 14.5),
                        tree_h * 0.78,
                        peach_primary,
                    );
                }

                for seg in -1..=1 {
                    let x_w = seg as f32 * 7.2 * wedge_scale;
                    wedge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(sandstone_mat.clone()),
                        Transform::from_xyz(x_w, 1.05, -22.5)
                            .with_rotation(Quat::from_rotation_y(seg as f32 * 0.08))
                            .with_scale(Vec3::new(6.8 * wedge_scale, 2.1, 1.5)),
                    ));
                    wedge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(env_art.moss_turf.clone()),
                        Transform::from_xyz(x_w, 2.22, -22.5)
                            .with_rotation(Quat::from_rotation_y(seg as f32 * 0.08))
                            .with_scale(Vec3::new(7.1 * wedge_scale, 0.35, 1.8)),
                    ));
                }

                for &(hx, hz, blossom_is_pink) in &[
                    (-8.5 * wedge_scale, 18.0_f32, true),
                    (9.5 * wedge_scale, 16.5_f32, false),
                    (-18.0 * wedge_scale, 4.0_f32, false),
                ] {
                    wedge.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(env_art.moss_turf.clone()),
                        Transform::from_xyz(hx, 1.4, hz).with_scale(Vec3::new(3.4, 2.0, 2.8)),
                    ));
                    let b_mat = if blossom_is_pink {
                        env_art.blossom_pink.clone()
                    } else {
                        env_art.blossom_gold.clone()
                    };
                    for b in 0..3 {
                        let ba = b as f32 * 2.1;
                        let (sb, cb) = ops::sin_cos(ba);
                        wedge.spawn((
                            Mesh3d(ico_mesh.clone()),
                            MeshMaterial3d(b_mat.clone()),
                            Transform::from_xyz(hx + 1.6 * cb, 2.35, hz + 1.4 * sb)
                                .with_scale(Vec3::splat(0.68)),
                            NotShadowCaster,
                        ));
                    }
                }

                if d % 2 == 1 && deity_count <= 12 {
                    spawn_market_stall(wedge, kit, Vec3::new(0.0, 0.0, -8.5), wedge_scale);
                } else {
                    let _ = tangent;
                    spawn_fruit_crate(
                        wedge,
                        env_art,
                        block_mesh,
                        ico_mesh,
                        wood_mat,
                        Vec3::new(-3.2 * wedge_scale, 0.0, -7.5),
                        true,
                    );
                    spawn_fruit_crate(
                        wedge,
                        env_art,
                        block_mesh,
                        ico_mesh,
                        wood_mat,
                        Vec3::new(3.0 * wedge_scale, 0.0, -6.2),
                        false,
                    );
                }
            });
    }
}

fn spawn_market_stall(
    parent: &mut ChildSpawnerCommands,
    kit: SharedEnvKit<'_>,
    offset: Vec3,
    scale: f32,
) {
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cyl_mesh = kit.cyl;
    let ico_mesh = kit.ico;
    let wood_mat = kit.wood;
    parent
        .spawn((
            Transform::from_translation(offset).with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|stall| {
            stall.spawn((
                Mesh3d(env_art.contact_shadow.clone()),
                MeshMaterial3d(env_art.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.06, 0.0).with_scale(Vec3::splat(8.2)),
                NotShadowCaster,
            ));
            stall.spawn((
                Mesh3d(block_mesh.clone()),
                MeshMaterial3d(wood_mat.clone()),
                Transform::from_xyz(0.0, 2.2, 1.4).with_scale(Vec3::new(8.8, 2.8, 3.2)),
            ));
            for sx in [-4.0_f32, 4.0] {
                for sz in [-2.4_f32, 2.6] {
                    stall.spawn((
                        Mesh3d(cyl_mesh.clone()),
                        MeshMaterial3d(wood_mat.clone()),
                        Transform::from_xyz(sx, 4.4, sz).with_scale(Vec3::new(0.36, 8.8, 0.36)),
                    ));
                }
            }
            for stripe in -2..=2 {
                let mat = if stripe % 2 == 0 {
                    env_art.awning_terracotta.clone()
                } else {
                    env_art.awning_cream.clone()
                };
                stall.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(stripe as f32 * 1.95, 8.9, 0.2)
                        .with_rotation(Quat::from_rotation_x(0.16))
                        .with_scale(Vec3::new(2.02, 0.45, 6.8)),
                ));
            }
            spawn_fruit_crate(
                stall,
                env_art,
                block_mesh,
                ico_mesh,
                wood_mat,
                Vec3::new(-5.8, 0.0, 1.8),
                true,
            );
            spawn_fruit_crate(
                stall,
                env_art,
                block_mesh,
                ico_mesh,
                wood_mat,
                Vec3::new(5.8, 0.0, 1.4),
                false,
            );
        });
}

fn spawn_fruit_crate(
    parent: &mut ChildSpawnerCommands,
    env_art: &EnvironmentArt,
    block_mesh: &Handle<Mesh>,
    ico_mesh: &Handle<Mesh>,
    wood_mat: &Handle<StandardMaterial>,
    pos: Vec3,
    peach: bool,
) {
    let f_mat = if peach {
        env_art.orchard_peach.clone()
    } else {
        env_art.orchard_berry.clone()
    };
    parent
        .spawn((Transform::from_translation(pos), Visibility::default()))
        .with_children(|cr| {
            cr.spawn((
                Mesh3d(block_mesh.clone()),
                MeshMaterial3d(wood_mat.clone()),
                Transform::from_xyz(0.0, 1.15, 0.0).with_scale(Vec3::new(3.4, 2.3, 2.8)),
            ));
            for (dx, dz) in [
                (-0.8, -0.5),
                (0.8, -0.4),
                (0.0, 0.6),
                (-0.7, 0.5),
                (0.8, 0.5),
            ] {
                cr.spawn((
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(f_mat.clone()),
                    Transform::from_xyz(dx, 2.55, dz).with_scale(Vec3::splat(0.85)),
                    NotShadowCaster,
                ));
            }
        });
}

fn sky_bridge_curve_point(u: f32, half_span: f32, pod_scale: f32) -> (Vec3, Vec3) {
    let ang = u * half_span;
    let (sin_a, cos_a) = ops::sin_cos(ang);
    let x = 328.0 * sin_a;
    let z = -66.0 - 260.0 * cos_a;
    let y = 86.0 + 36.0 * ops::powf(cos_a.max(0.0), 1.35) - 13.8 * pod_scale;
    let dx = 328.0 * cos_a;
    let dz = 260.0 * sin_a;
    let tangent = Vec3::new(dx, 0.0, dz).normalize_or_zero();
    let outward_front = Vec3::new(-tangent.z, 0.0, tangent.x).normalize_or_zero();
    let front = if outward_front.z >= 0.0 {
        outward_front
    } else {
        -outward_front
    };
    (Vec3::new(x, y, z), front)
}

pub(crate) fn pantheon_sky_bridge_meshes(deity_count: usize) -> (Mesh, Mesh) {
    let half_span = ((60.0 + (deity_count.saturating_sub(8) as f32) * 0.35).min(68.0) + 1.8)
        .min(69.2)
        .to_radians();
    let pod_scale = 8.0 / deity_count.max(8) as f32;
    let vault_bays = (deity_count.clamp(6, 16) * 2) as u32;
    let segs_per_bay = 6_u32;
    let total_segs = vault_bays * segs_per_bay;
    let half_w = 8.8 * pod_scale.clamp(0.45, 1.0);
    let rail_h = 2.4 * pod_scale.clamp(0.50, 1.0);

    let mut m_pos: Vec<[f32; 3]> = Vec::new();
    let mut m_col: Vec<[f32; 4]> = Vec::new();
    let mut m_idx: Vec<u32> = Vec::new();

    let mut g_pos: Vec<[f32; 3]> = Vec::new();
    let mut g_col: Vec<[f32; 4]> = Vec::new();
    let mut g_idx: Vec<u32> = Vec::new();

    let push_quad_into = |positions: &mut Vec<[f32; 3]>,
                          colors: &mut Vec<[f32; 4]>,
                          indices: &mut Vec<u32>,
                          p0: Vec3,
                          p1: Vec3,
                          p2: Vec3,
                          p3: Vec3,
                          col: [f32; 4]| {
        let base = positions.len() as u32;
        positions.extend_from_slice(&[p0.to_array(), p1.to_array(), p2.to_array(), p3.to_array()]);
        colors.extend_from_slice(&[col, col, col, col]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    let mut push_swept_beam =
        |is_gold: bool,
         (c0, f0, y_lo0, y_hi0): (Vec3, Vec3, f32, f32),
         (c1, f1, y_lo1, y_hi1): (Vec3, Vec3, f32, f32),
         (d_lo, d_hi): (f32, f32),
         (top_col, front_col, bot_col): ([f32; 4], [f32; 4], [f32; 4])| {
            let (positions, colors, indices) = if is_gold {
                (&mut g_pos, &mut g_col, &mut g_idx)
            } else {
                (&mut m_pos, &mut m_col, &mut m_idx)
            };
            let t_b0 = c0 + f0 * d_lo + Vec3::Y * y_hi0;
            let t_f0 = c0 + f0 * d_hi + Vec3::Y * y_hi0;
            let b_b0 = c0 + f0 * d_lo + Vec3::Y * y_lo0;
            let b_f0 = c0 + f0 * d_hi + Vec3::Y * y_lo0;

            let t_b1 = c1 + f1 * d_lo + Vec3::Y * y_hi1;
            let t_f1 = c1 + f1 * d_hi + Vec3::Y * y_hi1;
            let b_b1 = c1 + f1 * d_lo + Vec3::Y * y_lo1;
            let b_f1 = c1 + f1 * d_hi + Vec3::Y * y_lo1;

            push_quad_into(positions, colors, indices, t_b0, t_f0, t_f1, t_b1, top_col);
            push_quad_into(positions, colors, indices, b_b0, b_b1, b_f1, b_f0, bot_col);
            push_quad_into(
                positions, colors, indices, t_f0, b_f0, b_f1, t_f1, front_col,
            );
            push_quad_into(
                positions, colors, indices, t_b1, b_b1, b_b0, t_b0, front_col,
            );
        };

    let ivory_top = [0.97, 0.95, 0.90, 1.0];
    let ivory_side = [0.91, 0.89, 0.86, 1.0];
    let vault_bot = [0.62, 0.70, 0.88, 1.0];
    let gold_col = [1.0, 1.0, 1.0, 1.0];

    for seg in 0..total_segs {
        let t0 = seg as f32 / total_segs as f32;
        let t1 = (seg + 1) as f32 / total_segs as f32;
        let u0 = -1.0 + 2.0 * t0;
        let u1 = -1.0 + 2.0 * t1;
        let (c0, f0) = sky_bridge_curve_point(u0, half_span, pod_scale);
        let (c1, f1) = sky_bridge_curve_point(u1, half_span, pod_scale);

        let bay_phase0 = (t0 * vault_bays as f32).fract();
        let bay_phase1 = ((t1 * vault_bays as f32) - 1e-5).fract();
        let arch0 = ops::sin_cos(PI * bay_phase0).0;
        let arch1 = ops::sin_cos(PI * bay_phase1).0;
        let y_bot0 = -11.2 + 6.4 * arch0;
        let y_bot1 = -11.2 + 6.4 * arch1;

        push_swept_beam(
            false,
            (c0, f0, y_bot0, 0.0),
            (c1, f1, y_bot1, 0.0),
            (-half_w, half_w),
            (ivory_top, ivory_side, vault_bot),
        );

        for side in [-1.0_f32, 1.0] {
            let d_mid = side * (half_w - 0.65);
            push_swept_beam(
                false,
                (c0, f0, 0.0, rail_h),
                (c1, f1, 0.0, rail_h),
                (d_mid - 0.55, d_mid + 0.55),
                (ivory_top, ivory_side, ivory_side),
            );

            push_swept_beam(
                true,
                (c0, f0, rail_h, rail_h + 0.68),
                (c1, f1, rail_h, rail_h + 0.68),
                (d_mid - 0.72, d_mid + 0.72),
                (gold_col, gold_col, gold_col),
            );
        }

        push_swept_beam(
            true,
            (c0, f0, -1.6, -0.35),
            (c1, f1, -1.6, -0.35),
            (half_w - 0.25, half_w + 0.75),
            (gold_col, gold_col, gold_col),
        );
    }

    for &(u_end, is_right) in &[(-1.0_f32, false), (1.0_f32, true)] {
        let (ce, fe) = sky_bridge_curve_point(u_end, half_span, pod_scale);
        let t_b = ce - fe * half_w + Vec3::Y * rail_h;
        let t_f = ce + fe * half_w + Vec3::Y * rail_h;
        let b_b = ce - fe * half_w + Vec3::Y * -11.2;
        let b_f = ce + fe * half_w + Vec3::Y * -11.2;
        if is_right {
            push_quad_into(
                &mut m_pos, &mut m_col, &mut m_idx, t_b, t_f, b_f, b_b, ivory_side,
            );
        } else {
            push_quad_into(
                &mut m_pos, &mut m_col, &mut m_idx, t_f, t_b, b_b, b_f, ivory_side,
            );
        }
    }

    let marble_base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m_pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m_col)
    .with_inserted_indices(Indices::U32(m_idx));

    let gold_base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g_pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, g_col)
    .with_inserted_indices(Indices::U32(g_idx));

    (faceted_colored(marble_base), faceted_colored(gold_base))
}

pub(crate) fn spawn_pantheon_sky_bridge<S>(
    commands: &mut Commands,
    sector_marker: fn() -> S,
    kit: SharedEnvKit<'_>,
    deity_count: usize,
    meshes: &mut Assets<Mesh>,
) where
    S: Component,
{
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cyl_mesh = kit.cyl;
    let octa_mesh = kit.octa;
    let marble_mat = kit.marble;
    let gold_mat = kit.gold;
    let gold_glow_mat = kit.gold_glow;
    if deity_count == 0 {
        return;
    }

    let (viaduct_marble, viaduct_gold) = pantheon_sky_bridge_meshes(deity_count);
    let viaduct_marble_h = meshes.add(viaduct_marble);
    let viaduct_gold_h = meshes.add(viaduct_gold);

    let inner_pier_mesh = meshes.add(faceted_colored(
        ConicalFrustum {
            radius_top: 5.0,
            radius_bottom: 1.6,
            height: 36.0,
        }
        .mesh()
        .resolution(10)
        .build(),
    ));
    let wing_pier_mesh = meshes.add(faceted_colored(
        ConicalFrustum {
            radius_top: 5.4,
            radius_bottom: 2.0,
            height: 62.0,
        }
        .mesh()
        .resolution(10)
        .build(),
    ));

    let half_span = ((60.0 + (deity_count.saturating_sub(8) as f32) * 0.35).min(68.0) + 1.8)
        .min(69.2)
        .to_radians();
    let throne_half_span = (60.0 + (deity_count.saturating_sub(8) as f32) * 0.35)
        .min(68.0)
        .to_radians();
    let pod_scale = 8.0 / deity_count.max(8) as f32;

    commands
        .spawn((sector_marker(), Transform::default(), Visibility::default()))
        .with_children(|sky| {
            sky.spawn((
                Mesh3d(viaduct_marble_h),
                MeshMaterial3d(env_art.white_vertex_lit.clone()),
                Transform::default(),
            ));
            sky.spawn((
                Mesh3d(viaduct_gold_h),
                MeshMaterial3d(gold_mat.clone()),
                Transform::default(),
            ));

            if deity_count <= 32 {
                for rank in 0..deity_count {
                    let u = -1.0 + 2.0 * (rank as f32 + 0.5) / deity_count as f32;
                    let ang = u * throne_half_span;
                    let (sin_a, cos_a) = ops::sin_cos(ang);
                    let x = 328.0 * sin_a;
                    let z = -62.0 - 260.0 * cos_a;
                    let y_throne = 86.0 + 36.0 * ops::powf(cos_a.max(0.0), 1.35);
                    let rot = Quat::from_rotation_y(-0.18 * ang);

                    sky.spawn((
                        Mesh3d(cyl_mesh.clone()),
                        MeshMaterial3d(marble_mat.clone()),
                        Transform::from_xyz(x, y_throne - 15.8 * pod_scale, z + 5.2 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                15.2 * pod_scale,
                                3.2 * pod_scale,
                                15.2 * pod_scale,
                            )),
                    ));
                    sky.spawn((
                        Mesh3d(cyl_mesh.clone()),
                        MeshMaterial3d(gold_mat.clone()),
                        Transform::from_xyz(x, y_throne - 13.8 * pod_scale, z + 5.2 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                16.4 * pod_scale,
                                1.3 * pod_scale,
                                16.4 * pod_scale,
                            )),
                    ));
                    sky.spawn((
                        Mesh3d(octa_mesh.clone()),
                        MeshMaterial3d(gold_glow_mat.clone()),
                        Transform::from_xyz(x, y_throne - 19.5 * pod_scale, z + 15.6 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                2.2 * pod_scale,
                                3.4 * pod_scale,
                                1.8 * pod_scale,
                            )),
                        NotShadowCaster,
                    ));
                }
            }

            for &(u_col, is_wing) in &[
                (-0.98_f32, true),
                (-0.68, false),
                (-0.36, false),
                (0.0, false),
                (0.36, false),
                (0.68, false),
                (0.98, true),
            ] {
                let (c_pt, front) = sky_bridge_curve_point(u_col, half_span, pod_scale);
                let col_top_y = c_pt.y - 10.6;
                let yaw = ops::atan2(front.x, front.z);
                let pier_h = if is_wing { 62.0 } else { 36.0 };
                let p_mesh = if is_wing {
                    wing_pier_mesh.clone()
                } else {
                    inner_pier_mesh.clone()
                };

                sky.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(marble_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 1.2, c_pt.z)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(12.2, 2.8, 12.2)),
                ));
                sky.spawn((
                    Mesh3d(cyl_mesh.clone()),
                    MeshMaterial3d(gold_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 3.2, c_pt.z)
                        .with_scale(Vec3::new(6.2, 1.6, 6.2)),
                ));
                sky.spawn((
                    Mesh3d(p_mesh),
                    MeshMaterial3d(marble_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 3.8 - 0.5 * pier_h, c_pt.z),
                ));

                let cloud_y = col_top_y - pier_h + 1.0;
                for &(dx, dy, dz, sx, sy) in &[
                    (0.0_f32, 0.0_f32, 3.5_f32, 14.5_f32, 6.4_f32),
                    (-9.5, -2.2, 2.0, 11.2, 5.2),
                    (9.5, -2.0, 2.0, 11.2, 5.2),
                    (-4.8, 2.5, 4.5, 9.2, 4.8),
                    (4.8, 2.4, 4.5, 9.2, 4.8),
                ] {
                    sky.spawn((
                        Mesh3d(env_art.cloud_wisp_mesh.clone()),
                        MeshMaterial3d(env_art.cloud_wisp_mat.clone()),
                        Transform::from_xyz(c_pt.x + dx, cloud_y + dy, c_pt.z + dz)
                            .with_scale(Vec3::new(sx, sy, sx * 0.85)),
                        NotShadowCaster,
                    ));
                }
            }

            for &u_tip in &[-1.02_f32, 1.02] {
                let (tip_pt, _) = sky_bridge_curve_point(u_tip, half_span, pod_scale);
                for &(dx, dy, dz, sx, sy) in &[
                    (0.0_f32, -3.5_f32, 4.0_f32, 16.5_f32, 7.8_f32),
                    (u_tip.signum() * 10.5, -5.0, 2.0, 13.5, 6.4),
                    (-u_tip.signum() * 6.5, -6.5, 5.0, 11.0, 5.4),
                ] {
                    sky.spawn((
                        Mesh3d(env_art.cloud_wisp_mesh.clone()),
                        MeshMaterial3d(env_art.cloud_wisp_mat.clone()),
                        Transform::from_xyz(tip_pt.x + dx, tip_pt.y + dy, tip_pt.z + dz)
                            .with_scale(Vec3::new(sx, sy, sx * 0.85)),
                        NotShadowCaster,
                    ));
                }
            }
        });
}
