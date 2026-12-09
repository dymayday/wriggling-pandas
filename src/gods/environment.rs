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

pub(crate) const PANTHEON_ARC_BASE_Y: f32 = 54.0;
pub(crate) const PANTHEON_ARC_RISE_Y: f32 = 23.0;
pub(crate) const PANTHEON_ARC_X_RADIUS: f32 = 290.0;
pub(crate) const PANTHEON_ARC_Z_CENTER: f32 = -50.0;
pub(crate) const PANTHEON_ARC_Z_RADIUS: f32 = 246.0;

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
    pub(crate) blossom_cyan: Handle<StandardMaterial>,
    pub(crate) blossom_ivory: Handle<StandardMaterial>,
    pub(crate) awning_cream: Handle<StandardMaterial>,
    pub(crate) awning_terracotta: Handle<StandardMaterial>,
    pub(crate) lantern_glow: Handle<StandardMaterial>,
    pub(crate) wet_masonry: Handle<StandardMaterial>,
    pub(crate) ashlar_dark: Handle<StandardMaterial>,
    pub(crate) white_vertex_lit: Handle<StandardMaterial>,
    pub(crate) cliff_granite_lit: Handle<StandardMaterial>,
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
    let radii = [0.0_f32, 0.60, 1.0];
    let alphas = [0.90_f32, 0.62, 0.0];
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
            colors.push([0.005, 0.007, 0.024, a]);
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

    if r < 24.4 {
        let inner_t = (r / 24.4).clamp(0.0, 1.0);
        let warm_center = Vec3::new(0.42, 0.24, 0.12);
        let light_sand = Vec3::new(0.74, 0.52, 0.28);
        let spoke = (ops::sin_cos(theta * 16.0).1 * 0.5 + 0.5).powi(3);
        let c = warm_center
            .lerp(light_sand, inner_t)
            .lerp(Vec3::new(0.18, 0.10, 0.06), 0.48 * spoke);
        return [c.x, c.y, c.z, 1.0];
    }

    let ring_pitch = 6.0;
    let ring_f = r / ring_pitch;
    let ring_idx = ring_f.floor() as i32;
    let ring_frac = ring_f - ring_f.floor();
    let radial_seam = (1.0 - smooth01((ring_frac.min(1.0 - ring_frac)) / 0.23)).max(0.0);

    let blocks = ((TAU * (ring_idx as f32 * ring_pitch).max(18.0)) / 7.4)
        .round()
        .max(12.0);
    let stagger = if ring_idx % 2 == 0 { 0.0 } else { 0.5 };
    let blk_f = theta / TAU * blocks + stagger;
    let blk_idx = blk_f.floor() as i32;
    let blk_frac = blk_f - blk_f.floor();
    let ang_seam = (1.0 - smooth01((blk_frac.min(1.0 - blk_frac)) / 0.21)).max(0.0);
    let seam = radial_seam.max(ang_seam).powf(0.72);

    let wrapped_blk = blk_idx.rem_euclid(blocks as i32);
    let h = stone_hash(ring_idx, wrapped_blk);
    let h2 = stone_hash(ring_idx + 37, wrapped_blk + 19);
    let h3 = stone_hash(ring_idx + 71, wrapped_blk + 53);

    let warm_sandstone = Vec3::new(0.84, 0.63, 0.37);
    let sunlit_ochre = Vec3::new(0.76, 0.49, 0.21);
    let muted_terracotta = Vec3::new(0.47, 0.22, 0.12);
    let cool_slate_sand = Vec3::new(0.42, 0.33, 0.25);
    let trim_slate_umber = Vec3::new(0.20, 0.12, 0.08);

    let base_tile = if h < 0.36 {
        warm_sandstone
    } else if h < 0.68 {
        sunlit_ochre
    } else if h < 0.88 {
        muted_terracotta
    } else {
        cool_slate_sand
    };
    let mut stone = base_tile * (0.86 + 0.24 * h2) + Vec3::new(0.04, 0.02, -0.01) * (h3 - 0.5);

    let sector_8 = (theta / (TAU / 8.0) + 0.5).fract() - 0.5;
    let spoke_dist = r * (sector_8 * (TAU / 8.0)).abs();
    if spoke_dist < 2.6 {
        let spoke_t = 1.0 - smooth01(spoke_dist / 2.6);
        stone = stone.lerp(trim_slate_umber, 0.72 * spoke_t);
    }

    let is_trim_band =
        (43.8..=48.4).contains(&r) || (75.2..=80.0).contains(&r) || (103.0..=108.8).contains(&r);
    if is_trim_band {
        stone = stone.lerp(trim_slate_umber, 0.78);
    }

    let bevel_shade = 1.0 - 0.30 * seam;
    let sun_wash = 0.93 + 0.10 * ops::sin_cos(x * 0.035 - z * 0.028).0;
    stone *= sun_wash * bevel_shade;

    let moss_creep = smooth01((r - 90.0) / 18.0) * (0.35 + 0.55 * h2);
    let mortar_grout = Vec3::new(0.034, 0.022, 0.020);
    let mortar_moss = Vec3::new(0.035, 0.16, 0.042);
    let mortar = mortar_grout.lerp(mortar_moss, moss_creep);

    let final_col = stone.lerp(mortar, (seam * 0.98).clamp(0.0, 1.0));
    [final_col.x, final_col.y, final_col.z, 1.0]
}

pub(crate) fn plaza_cobblestone_mesh() -> Mesh {
    let radial_rings = 136_u32;
    let segments = 360_u32;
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
    let wall_col = [0.38, 0.30, 0.21, 1.0];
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

fn rim_promontory_wave(theta: f32) -> f32 {
    let p5 = ops::sin_cos(theta * 5.0 + 0.35).0;
    let p9 = ops::sin_cos(theta * 9.0 - 0.85).1;
    let p14 = ops::sin_cos(theta * 14.0 + 1.40).0;
    let p23 = ops::sin_cos(theta * 23.0 - 0.50).1;
    (0.45 * p5 + 0.38 * p9 + 0.25 * p14 + 0.14 * p23).clamp(-1.1, 1.25)
}

fn cliff_crag_offset(theta: f32, depth_t: f32) -> f32 {
    let buttress_5 = ops::sin_cos(theta * 5.0 + 0.35).0;
    let buttress_9 = ops::sin_cos(theta * 9.0 - 0.85 + depth_t * 1.4).1;
    let buttress_13 = ops::sin_cos(theta * 13.0 + 0.65 - depth_t * 1.8).0;
    let facet_19 = ops::sin_cos(theta * 19.0 + depth_t * 2.8).0;
    let facet_31 = ops::sin_cos(theta * 31.0 - depth_t * 3.8).1;
    let env = smooth01(depth_t / 0.10) * (1.0 - 0.16 * depth_t);
    (7.2 * buttress_5 + 5.8 * buttress_9 + 4.2 * buttress_13 + 3.2 * facet_19 + 1.8 * facet_31)
        * env
}

pub(crate) fn sculpted_island_cliff_mesh(waterfall_degs: &[f32]) -> Mesh {
    let segments = 160_u32;
    let strata: [(f32, f32); 16] = [
        (-0.04, 238.8),
        (-1.45, 242.3),
        (-3.05, 242.8),
        (-4.45, 235.2),
        (-5.55, 238.6),
        (-11.10, 241.4),
        (-12.40, 234.8),
        (-18.60, 239.6),
        (-20.35, 230.6),
        (-28.60, 233.2),
        (-30.60, 225.4),
        (-40.20, 222.4),
        (-49.60, 194.0),
        (-58.20, 141.0),
        (-64.50, 76.0),
        (-67.60, 26.0),
    ];

    let stride = segments + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for (s_idx, &(y_base, r_base)) in strata.iter().enumerate() {
        let depth_t = ((-y_base) / 68.0).clamp(0.0, 1.0);
        for seg in 0..=segments {
            let theta = TAU * seg as f32 / segments as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            let notch = waterfall_notch_factor(theta, waterfall_degs);
            let prom = rim_promontory_wave(theta);
            let rock_exposed = prom > 0.34;

            let course_shift = if s_idx == 6 || s_idx == 7 || s_idx >= 10 {
                0.5
            } else {
                0.0
            };
            let block_count = if s_idx >= 8 { 32.0 } else { 40.0 };
            let block_f = theta / TAU * block_count + course_shift;
            let block_idx = (block_f.floor() as i32).rem_euclid(block_count as i32);
            let block_frac = block_f - block_f.floor();
            let vert_seam = 1.0 - smooth01(block_frac.min(1.0 - block_frac) / 0.15);
            let block_hash = stone_hash(s_idx as i32 * 7 + 3, block_idx);
            let facet_tilt = (block_frac - 0.5) * (if block_idx % 2 == 0 { 2.8 } else { -2.8 });
            let block_jut = ((block_hash - 0.44) * 3.6 + facet_tilt) * (1.0 - 0.82 * vert_seam);

            let (r, y, relief) = if s_idx == 0 {
                (r_base - 1.6 * notch, y_base, 0.0)
            } else if s_idx == 1 {
                let jut = (2.8 * prom + 1.4).max(0.4) * (1.0 - notch);
                let r_lip = r_base + jut - 2.6 * notch;
                let y_lip = y_base - 0.22 * prom.abs() * (1.0 - notch);
                (r_lip, y_lip, prom * 2.2)
            } else if s_idx == 2 {
                let jut = (4.4 * prom + 1.7).max(-0.5) * (1.0 - notch);
                let r_lip = r_base + jut - 3.8 * notch;
                let y_lip = y_base - 0.24 * ops::sin_cos(theta * 11.0 + 0.7).0 * (1.0 - notch);
                (r_lip, y_lip, jut)
            } else if s_idx == 3 {
                let jut = (2.6 * prom + 0.5) * (1.0 - notch);
                (r_base + jut - 3.6 * notch, y_base - 0.16 * prom, jut)
            } else {
                let crag = cliff_crag_offset(theta, depth_t) * 0.94;
                let spire_wave = if s_idx >= 11 {
                    11.4 * (0.65 * ops::sin_cos(theta * 7.0 + 0.6).0
                        + 0.45 * ops::sin_cos(theta * 12.0 - 1.1).1)
                        * smooth01((depth_t - 0.42) / 0.52)
                } else {
                    0.0
                };
                let chiseled = if (4..=12).contains(&s_idx) {
                    block_jut - 2.15 * vert_seam
                } else {
                    0.55 * block_jut
                };
                let notch_cut = notch * (1.0 - smooth01(depth_t / 0.34)) * 4.0;
                let y_jag = if (11..=14).contains(&s_idx) {
                    0.62 * ops::sin_cos(theta * 7.0 + 0.6).0
                } else if s_idx == 15 {
                    0.0
                } else {
                    0.15 * ops::sin_cos(theta * 13.0 + s_idx as f32).1
                };
                (
                    (r_base + crag + spire_wave + chiseled - notch_cut).max(10.0),
                    (y_base - y_jag).clamp(-67.9, -0.5),
                    crag + spire_wave + chiseled,
                )
            };

            let col = if s_idx <= 1 {
                if rock_exposed && s_idx == 1 {
                    let stone_c = Vec3::new(0.62, 0.35, 0.18).lerp(
                        Vec3::new(0.78, 0.48, 0.23),
                        (0.5 + 0.25 * relief).clamp(0.0, 1.0),
                    );
                    [stone_c.x, stone_c.y, stone_c.z, 1.0]
                } else {
                    let c = Vec3::new(0.055, 0.30, 0.048).lerp(
                        Vec3::new(0.15, 0.48, 0.072),
                        (0.45 + 0.30 * relief).clamp(0.0, 1.0),
                    );
                    [c.x, c.y, c.z, 1.0]
                }
            } else if s_idx == 2 {
                let moss_overhang = Vec3::new(0.012, 0.118, 0.026);
                let damp_earth = Vec3::new(0.022, 0.040, 0.018);
                let c = moss_overhang.lerp(damp_earth, 0.22);
                [c.x, c.y, c.z, 1.0]
            } else if s_idx == 3 {
                [0.009, 0.018, 0.015, 1.0]
            } else if s_idx <= 7 {
                let ochre_limestone = Vec3::new(0.90, 0.52, 0.21);
                let terracotta_block = Vec3::new(0.70, 0.29, 0.125);
                let amber_sandstone = Vec3::new(0.82, 0.43, 0.165);
                let crevice_shadow = Vec3::new(0.055, 0.020, 0.016);
                let block_tone = if block_hash < 0.38 {
                    ochre_limestone
                } else if block_hash < 0.74 {
                    terracotta_block
                } else {
                    amber_sandstone
                };
                let horiz_crevice = if s_idx == 6 {
                    0.86
                } else if s_idx == 4 {
                    0.34
                } else {
                    0.0
                };
                let seam_dark = (vert_seam * 0.82).max(horiz_crevice);
                let ao = (1.0 + relief * 0.022).clamp(0.74, 1.16);
                let c = (block_tone * ao).lerp(crevice_shadow, seam_dark);
                [c.x, c.y, c.z, 1.0]
            } else if s_idx == 8 {
                [0.006, 0.010, 0.026, 1.0]
            } else {
                let lower_t = ((s_idx - 9) as f32 / 6.0).clamp(0.0, 1.0);
                let sun_slate_granite = Vec3::new(0.092, 0.138, 0.295);
                let mid_storm_indigo = Vec3::new(0.058, 0.090, 0.205);
                let deep_indigo_crag = Vec3::new(0.026, 0.042, 0.108);
                let slate_crevice = Vec3::new(0.007, 0.011, 0.028);
                let block_var = 0.86 + 0.28 * block_hash;
                let strata_base = if s_idx == 9 {
                    sun_slate_granite * block_var
                } else if s_idx <= 11 {
                    sun_slate_granite.lerp(mid_storm_indigo, 0.44) * block_var
                } else {
                    mid_storm_indigo.lerp(deep_indigo_crag, smooth01((lower_t - 0.22) / 0.78))
                        * block_var
                };
                let shelf_shadow = if s_idx == 10 { 0.88 } else { 0.0 };
                let seam_dark =
                    (vert_seam * if s_idx <= 12 { 0.78 } else { 0.50 }).max(shelf_shadow);
                let crevice_ao = (1.0 + relief * 0.030).clamp(0.66, 1.18);
                let c = (strata_base * crevice_ao).lerp(slate_crevice, seam_dark);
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
    positions.push([0.0, -68.6, 0.0]);
    colors.push([0.022, 0.036, 0.092, 1.0]);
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
    let mut flat = faceted_colored(base);

    let sun_key = Vec3::new(-0.54, 0.68, 0.49).normalize();
    let azure_fill = Vec3::new(0.56, 0.26, 0.78).normalize();
    let azure_front = Vec3::new(-0.18, 0.22, 0.95).normalize();
    let mut lit_colors: Vec<[f32; 4]> = Vec::new();
    if let (
        Some(VertexAttributeValues::Float32x3(f_pos)),
        Some(VertexAttributeValues::Float32x3(f_nrm)),
        Some(VertexAttributeValues::Float32x4(f_col)),
    ) = (
        flat.attribute(Mesh::ATTRIBUTE_POSITION),
        flat.attribute(Mesh::ATTRIBUTE_NORMAL),
        flat.attribute(Mesh::ATTRIBUTE_COLOR),
    ) {
        lit_colors.reserve(f_pos.len());
        for ((p, n), c) in f_pos.iter().zip(f_nrm.iter()).zip(f_col.iter()) {
            let py = p[1];
            let nv = Vec3::from_array(*n).normalize_or_zero();
            let base_c = Vec3::new(c[0], c[1], c[2]);
            let key_hit = nv.dot(sun_key).clamp(0.0, 1.0);
            let az_hit = nv.dot(azure_fill).clamp(0.0, 1.0);
            let front_az = nv.dot(azure_front).clamp(0.0, 1.0);
            let out = if py > -4.3 {
                base_c * (0.86 + 0.28 * key_hit)
            } else if py >= -19.2 {
                base_c * (0.82 + 0.44 * key_hit)
                    + Vec3::new(0.12, 0.062, 0.016) * key_hit.powf(1.35)
                    + Vec3::new(0.028, 0.034, 0.058) * az_hit
            } else {
                let down_shadow = ((-nv.y - 0.24) / 0.68).clamp(0.0, 1.0);
                let ambient_comp = 1.0 + 1.45 * down_shadow * (0.45 + 0.55 * front_az.max(az_hit));
                let facet_shade = 0.82 + 0.24 * key_hit + 0.26 * az_hit + 0.22 * front_az;
                (base_c * facet_shade * ambient_comp).min(Vec3::new(0.148, 0.218, 0.445))
            };
            lit_colors.push([out.x, out.y, out.z, c[3]]);
        }
    }
    if !lit_colors.is_empty() {
        flat.insert_attribute(Mesh::ATTRIBUTE_COLOR, lit_colors);
    }
    flat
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
            let col = if r_idx == 0 {
                [0.16, 0.52, 0.08, 1.0]
            } else if r_idx == 1 {
                [0.032, 0.17, 0.038, 1.0]
            } else if r_idx == 2 {
                [0.68, 0.34, 0.15, 1.0]
            } else if r_idx == 3 {
                [0.068, 0.106, 0.235, 1.0]
            } else {
                [0.032, 0.052, 0.135, 1.0]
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
    colors.push([0.022, 0.036, 0.098, 1.0]);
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
    let mut mesh = Sphere::new(1.0).mesh().ico(3).unwrap();
    mesh.asset_usage = RenderAssetUsages::default();
    let sun = Vec3::new(-0.58, 0.72, 0.38).normalize();
    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            if p[1] < -0.16 {
                let depth = (-0.16 - p[1]).clamp(0.0, 0.84);
                p[1] = -0.16 - depth * 0.22;
                let skirt = 1.0 + 0.08 * (depth / 0.84);
                p[0] = (p[0] * skirt).clamp(-0.99, 0.99);
                p[2] = (p[2] * skirt).clamp(-0.99, 0.99);
            }
        }
    }
    let mut colors: Vec<[f32; 4]> = Vec::new();
    if let (
        Some(VertexAttributeValues::Float32x3(positions)),
        Some(VertexAttributeValues::Float32x3(normals)),
    ) = (
        mesh.attribute(Mesh::ATTRIBUTE_POSITION),
        mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
    ) {
        colors.reserve(positions.len());
        for (pos, n) in positions.iter().zip(normals.iter()) {
            let py = pos[1];
            let base_blend = smooth01((-0.10 - py) / 0.24);
            let nv = Vec3::from_array(*n)
                .lerp(Vec3::NEG_Y, base_blend * 0.72)
                .normalize_or_zero();
            let up_t = ((py + 0.34) / 1.28).clamp(0.0, 1.0);
            let up_smooth = up_t * up_t * (3.0 - 2.0 * up_t);
            let sun_kiss = nv.dot(sun).max(0.0);
            let sun_rim = sun_kiss.powf(1.42);
            let base_lavender = Vec3::new(0.32, 0.44, 0.86);
            let mid_lavender_blue = Vec3::new(0.62, 0.75, 0.99);
            let top_ivory = Vec3::new(1.06, 1.01, 0.93);
            let rim_gold = Vec3::new(1.32, 0.98, 0.58);
            let body = base_lavender
                .lerp(mid_lavender_blue, (up_smooth * 1.22).min(1.0))
                .lerp(top_ivory, up_smooth.powi(2));
            let lit = body.lerp(
                rim_gold,
                (0.68 * sun_rim * (0.18 + 0.82 * up_smooth)).min(0.92),
            );
            colors.push([lit.x, lit.y, lit.z, 1.0]);
        }
    }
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
            base_color: Color::srgb_u8(44, 134, 42),
            perceptual_roughness: 0.82,
            reflectance: 0.20,
            ..default()
        }),
        sun_clover: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(112, 196, 52),
            perceptual_roughness: 0.74,
            reflectance: 0.24,
            ..default()
        }),
        shade_canopy: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(22, 102, 38),
            perceptual_roughness: 0.82,
            reflectance: 0.18,
            ..default()
        }),
        orchard_bark: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(116, 68, 38),
            perceptual_roughness: 0.86,
            reflectance: 0.18,
            ..default()
        }),
        orchard_peach: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 178, 32),
            emissive: LinearRgba::rgb(0.08, 0.04, 0.01),
            perceptual_roughness: 0.22,
            ..default()
        }),
        orchard_berry: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(246, 48, 138),
            emissive: LinearRgba::rgb(0.08, 0.01, 0.04),
            perceptual_roughness: 0.22,
            ..default()
        }),
        blossom_pink: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 58, 158),
            emissive: LinearRgba::rgb(0.36, 0.04, 0.18),
            perceptual_roughness: 0.36,
            ..default()
        }),
        blossom_gold: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 194, 18),
            emissive: LinearRgba::rgb(0.38, 0.24, 0.02),
            perceptual_roughness: 0.36,
            ..default()
        }),
        blossom_cyan: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(24, 218, 255),
            emissive: LinearRgba::rgb(0.03, 0.28, 0.38),
            perceptual_roughness: 0.36,
            ..default()
        }),
        blossom_ivory: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(178, 92, 255),
            emissive: LinearRgba::rgb(0.20, 0.06, 0.38),
            perceptual_roughness: 0.38,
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
            emissive: LinearRgba::rgb(6.4, 4.3, 1.05),
            perceptual_roughness: 0.18,
            ..default()
        }),
        wet_masonry: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(78, 94, 122),
            perceptual_roughness: 0.56,
            reflectance: 0.34,
            ..default()
        }),
        ashlar_dark: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(112, 102, 106),
            perceptual_roughness: 0.76,
            reflectance: 0.24,
            ..default()
        }),
        white_vertex_lit: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.80,
            reflectance: 0.24,
            ..default()
        }),
        cliff_granite_lit: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.94,
            reflectance: 0.06,
            ..default()
        }),
        cloud_wisp_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.97, 0.98, 1.0),
            emissive: LinearRgba::rgb(0.08, 0.11, 0.25),
            perceptual_roughness: 0.88,
            reflectance: 0.14,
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
        base_color: Color::srgb_u8(30, 162, 154),
        perceptual_roughness: 0.42,
        reflectance: 0.42,
        ..default()
    });
    let medallion_bronze = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(184, 126, 48),
        metallic: 0.64,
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

    for &(r_in, r_out) in &[(45.0_f32, 47.2_f32), (76.2, 78.4), (103.6, 106.2)] {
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
                .with_scale(Vec3::new(0.95, 1.45, 2.3)),
        ));
        commands.spawn((
            Mesh3d(block_mesh.clone()),
            MeshMaterial3d(sandstone_mat.clone()),
            Transform::from_xyz(141.75 * c, -0.42, 141.75 * s)
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::new(0.95, 1.45, 2.5)),
        ));
    }

    let canal_sand_bed = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(26, 232, 222),
        perceptual_roughness: 0.80,
        ..default()
    });
    let canal_deep_trench = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(3, 18, 86),
        perceptual_roughness: 0.90,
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
        MeshMaterial3d(env_art.cliff_granite_lit.clone()),
    ));

    let cliff_stone = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(66, 86, 130),
        emissive: LinearRgba::rgb(0.008, 0.014, 0.036),
        perceptual_roughness: 0.94,
        reflectance: 0.06,
        ..default()
    });
    let warm_cliff_rock = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(216, 118, 56),
        emissive: LinearRgba::rgb(0.045, 0.018, 0.006),
        perceptual_roughness: 0.88,
        reflectance: 0.10,
        ..default()
    });
    let deep_crag = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(34, 46, 78),
        emissive: LinearRgba::rgb(0.005, 0.009, 0.024),
        perceptual_roughness: 0.94,
        reflectance: 0.06,
        ..default()
    });

    spawn_irregular_rim_outcrops_and_vines(
        commands,
        kit,
        waterfall_degs,
        &cliff_stone,
        &warm_cliff_rock,
        meshes,
    );
    spawn_organic_underside_stalactites(commands, cone_mesh, &deep_crag, &cliff_stone);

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

fn spawn_irregular_rim_outcrops_and_vines(
    commands: &mut Commands,
    kit: SharedEnvKit<'_>,
    waterfall_degs: &[f32],
    cliff_stone: &Handle<StandardMaterial>,
    warm_cliff_rock: &Handle<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
) {
    let env_art = kit.env;
    let block_mesh = kit.block;
    let cone_mesh = kit.cone;
    let ico_mesh = kit.ico;

    let outcrop_specs: [(f32, f32, f32, f32, f32, u32); 13] = [
        (164.0, 244.8, -1.8, 12.5, 7.6, 3),
        (181.5, 246.2, -1.4, 14.8, 8.8, 4),
        (208.0, 245.5, -1.6, 13.6, 8.2, 3),
        (233.0, 247.0, -1.3, 15.8, 9.4, 4),
        (259.0, 246.4, -1.5, 14.4, 8.6, 3),
        (283.0, 245.6, -1.7, 13.2, 7.8, 3),
        (308.5, 246.8, -1.3, 15.4, 9.2, 4),
        (328.0, 245.2, -1.6, 12.8, 7.4, 3),
        (346.0, 244.6, -1.9, 11.8, 6.8, 2),
        (8.0, 245.4, -1.6, 13.4, 7.8, 3),
        (46.0, 244.5, -2.0, 12.2, 7.0, 2),
        (94.0, 244.2, -2.1, 11.6, 6.6, 2),
        (136.0, 245.0, -1.8, 13.0, 7.5, 3),
    ];

    for (idx, (deg, r, y, width, depth, vine_count)) in outcrop_specs.into_iter().enumerate() {
        if waterfall_degs.iter().any(|&w| {
            let mut d = (deg - w).rem_euclid(360.0);
            if d > 180.0 {
                d = 360.0 - d;
            }
            d < 9.5
        }) {
            continue;
        }
        let crag_mesh = meshes.add(sub_islet_crag_mesh(idx as f32 * 2.3 + 1.1));
        let (s, c) = ops::sin_cos(deg.to_radians());
        let pos = Vec3::new(r * c, y, -r * s);
        let yaw = ops::atan2(c, -s);

        commands
            .spawn((
                Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .with_children(|outcrop| {
                outcrop.spawn((
                    Mesh3d(crag_mesh),
                    MeshMaterial3d(env_art.cliff_granite_lit.clone()),
                    Transform::from_xyz(0.0, -1.1, 1.2).with_scale(Vec3::new(
                        width * 0.62,
                        2.3 + (idx % 3) as f32 * 0.45,
                        depth * 0.64,
                    )),
                ));

                for slab in [-1.0_f32, 1.0] {
                    let slab_mat = if (idx + (slab > 0.0) as usize).is_multiple_of(2) {
                        cliff_stone.clone()
                    } else {
                        warm_cliff_rock.clone()
                    };
                    outcrop.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(slab_mat),
                        Transform::from_xyz(slab * width * 0.34, -2.6 - (slab.max(0.0)) * 1.1, 1.8)
                            .with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                slab * 0.28,
                                0.14,
                                -slab * 0.22,
                            ))
                            .with_scale(Vec3::new(width * 0.44, 3.6, depth * 0.56)),
                    ));
                }

                outcrop.spawn((
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(env_art.moss_turf.clone()),
                    Transform::from_xyz(-width * 0.16, 0.95, 0.6).with_scale(Vec3::new(
                        width * 0.46,
                        1.35,
                        depth * 0.44,
                    )),
                ));
                outcrop.spawn((
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(env_art.sun_clover.clone()),
                    Transform::from_xyz(width * 0.20, 1.08, 0.9).with_scale(Vec3::new(
                        width * 0.36,
                        1.15,
                        depth * 0.38,
                    )),
                ));

                for v in 0..vine_count {
                    let u = if vine_count <= 1 {
                        0.0
                    } else {
                        (v as f32 / (vine_count - 1) as f32) * 2.0 - 1.0
                    };
                    let vx = u * width * 0.38;
                    let vz = depth * 0.46 + (1.0 - u * u) * 1.4;
                    let vine_len = 8.5 + ((idx + v as usize * 2) % 4) as f32 * 2.8;
                    let is_root = v % 3 == 2;
                    let strand_mat = if is_root {
                        env_art.orchard_bark.clone()
                    } else if v % 2 == 0 {
                        env_art.shade_canopy.clone()
                    } else {
                        env_art.moss_turf.clone()
                    };
                    outcrop.spawn((
                        Mesh3d(cone_mesh.clone()),
                        MeshMaterial3d(strand_mat.clone()),
                        Transform::from_xyz(vx, -1.8 - 0.5 * vine_len, vz)
                            .with_rotation(Quat::from_euler(
                                EulerRot::XYZ,
                                PI - 0.10,
                                0.0,
                                u * 0.14,
                            ))
                            .with_scale(Vec3::new(0.75, vine_len, 0.75)),
                    ));
                    if !is_root {
                        for leaf_k in 0..3 {
                            let ly = -2.4 - vine_len * (0.25 + leaf_k as f32 * 0.28);
                            outcrop.spawn((
                                Mesh3d(ico_mesh.clone()),
                                MeshMaterial3d(if leaf_k % 2 == 0 {
                                    env_art.sun_clover.clone()
                                } else {
                                    env_art.moss_turf.clone()
                                }),
                                Transform::from_xyz(
                                    vx + (if leaf_k % 2 == 0 { 0.45 } else { -0.45 }),
                                    ly,
                                    vz + 0.35,
                                )
                                .with_scale(Vec3::new(1.15, 0.85, 0.95)),
                            ));
                        }
                    }
                }
            });
    }

    let sub_ledge_mesh = meshes.add(sub_islet_crag_mesh(4.3));
    let mid_cliff_degs: [f32; 14] = [
        171.0, 184.0, 206.5, 212.0, 232.0, 238.5, 258.0, 263.5, 282.5, 303.0, 315.0, 329.0, 343.0,
        15.0,
    ];
    for (k, deg) in mid_cliff_degs.into_iter().enumerate() {
        if waterfall_degs.iter().any(|&w| {
            let mut d = (deg - w).rem_euclid(360.0);
            if d > 180.0 {
                d = 360.0 - d;
            }
            d < 7.5
        }) {
            continue;
        }
        let (s, c) = ops::sin_cos(deg.to_radians());
        let is_lower_shelf = k % 2 == 1;
        let r = if is_lower_shelf { 233.2 } else { 238.4 };
        let y = if is_lower_shelf {
            -24.2 - (k % 3) as f32 * 3.8
        } else {
            -11.2 - (k % 3) as f32 * 2.4
        };
        let pos = Vec3::new(r * c, y, -r * s);
        let yaw = ops::atan2(c, -s);
        let w = 9.8 + (k % 3) as f32 * 3.2;
        commands
            .spawn((
                Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .with_children(|shelf| {
                shelf.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(if is_lower_shelf {
                        cliff_stone.clone()
                    } else {
                        warm_cliff_rock.clone()
                    }),
                    Transform::from_xyz(0.0, 0.0, 1.4)
                        .with_rotation(Quat::from_rotation_y((k % 3) as f32 * 0.12 - 0.12))
                        .with_scale(Vec3::new(w * 1.15, 3.2, 5.2)),
                ));
                shelf.spawn((
                    Mesh3d(sub_ledge_mesh.clone()),
                    MeshMaterial3d(env_art.cliff_granite_lit.clone()),
                    Transform::from_xyz(0.0, -1.2, 0.8)
                        .with_rotation(Quat::from_rotation_y(k as f32 * 0.35))
                        .with_scale(Vec3::new(w * 0.65, 2.2, 4.2)),
                ));
                for v in [-1.0_f32, 1.0] {
                    let v_len = 8.2 + ((k + (v > 0.0) as usize) % 3) as f32 * 3.2;
                    shelf.spawn((
                        Mesh3d(cone_mesh.clone()),
                        MeshMaterial3d(if v < 0.0 {
                            env_art.moss_turf.clone()
                        } else {
                            env_art.shade_canopy.clone()
                        }),
                        Transform::from_xyz(v * w * 0.34, -1.2 - 0.5 * v_len, 3.4)
                            .with_rotation(Quat::from_euler(
                                EulerRot::XYZ,
                                PI - 0.08,
                                0.0,
                                v * 0.10,
                            ))
                            .with_scale(Vec3::new(0.82, v_len, 0.82)),
                    ));
                    for lk in 0..2 {
                        shelf.spawn((
                            Mesh3d(ico_mesh.clone()),
                            MeshMaterial3d(env_art.sun_clover.clone()),
                            Transform::from_xyz(
                                v * w * 0.34 + (lk as f32 - 0.5) * 0.7,
                                -2.2 - v_len * (0.30 + lk as f32 * 0.34),
                                3.7,
                            )
                            .with_scale(Vec3::new(1.25, 0.92, 0.95)),
                        ));
                    }
                }
            });
    }

    for k in 0..64 {
        let h1 = stone_hash(k, 13);
        let h2 = stone_hash(k, 29);
        let h3 = stone_hash(k, 47);
        let deg = (k as f32 + 0.18 + 0.64 * h1) * (360.0 / 64.0);
        if waterfall_degs.iter().any(|&w| {
            let mut d = (deg - w).rem_euclid(360.0);
            if d > 180.0 {
                d = 360.0 - d;
            }
            d < 7.8
        }) {
            continue;
        }
        let (s, c) = ops::sin_cos(deg.to_radians());
        let yaw = ops::atan2(c, -s);
        let r_turf = 239.4 + 3.4 * h2;
        let turf_w = 8.4 + 5.6 * h3;
        let turf_d = 4.0 + 2.8 * h1;
        let turf_mat = match k % 3 {
            0 => env_art.moss_turf.clone(),
            1 => env_art.shade_canopy.clone(),
            _ => env_art.sun_clover.clone(),
        };
        commands.spawn((
            Mesh3d(ico_mesh.clone()),
            MeshMaterial3d(turf_mat),
            Transform::from_xyz(r_turf * c, 0.08 + 0.20 * h2, -r_turf * s)
                .with_rotation(Quat::from_rotation_y(yaw + 0.18 * (h1 - 0.5)))
                .with_scale(Vec3::new(turf_w, 0.74 + 0.36 * h3, turf_d)),
        ));

        if k % 3 != 2 {
            let r_stone = 237.8 + 3.0 * h3;
            let stone_w = 3.4 + 3.2 * h1;
            let stone_h = 1.45 + 1.65 * h2;
            let stone_d = 2.6 + 2.2 * h3;
            let rock_mat = match (k / 2) % 3 {
                0 => cliff_stone.clone(),
                1 => warm_cliff_rock.clone(),
                _ => env_art.ashlar_dark.clone(),
            };
            let pos = Vec3::new(r_stone * c, 0.35 * stone_h, -r_stone * s);
            commands
                .spawn((
                    Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
                    Visibility::default(),
                ))
                .with_children(|curb| {
                    curb.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(rock_mat.clone()),
                        Transform::from_rotation(Quat::from_euler(
                            EulerRot::YXZ,
                            0.45 * (h1 - 0.5),
                            0.18 * (h2 - 0.5),
                            0.24 * (h3 - 0.5),
                        ))
                        .with_scale(Vec3::new(stone_w, stone_h, stone_d)),
                    ));
                    curb.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(env_art.moss_turf.clone()),
                        Transform::from_xyz(0.15 * stone_w, 0.56 * stone_h, -0.10 * stone_d)
                            .with_scale(Vec3::new(stone_w * 0.72, 0.38, stone_d * 0.68)),
                    ));
                    if k % 2 == 0 {
                        curb.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(kit.sandstone.clone()),
                            Transform::from_xyz(-stone_w * 0.72, -0.10 * stone_h, -0.25)
                                .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.25, 0.12, -0.16))
                                .with_scale(Vec3::new(
                                    stone_w * 0.85,
                                    stone_h * 0.78,
                                    stone_d * 0.92,
                                )),
                        ));
                    }
                    for blade in 0..3 {
                        let bx = (blade as f32 - 1.0) * 0.95;
                        curb.spawn((
                            Mesh3d(cone_mesh.clone()),
                            MeshMaterial3d(if blade == 1 {
                                env_art.sun_clover.clone()
                            } else {
                                env_art.shade_canopy.clone()
                            }),
                            Transform::from_xyz(stone_w * 0.62 + bx, 0.75, -0.65)
                                .with_rotation(Quat::from_euler(
                                    EulerRot::XYZ,
                                    -0.16,
                                    0.0,
                                    (blade as f32 - 1.0) * -0.24,
                                ))
                                .with_scale(Vec3::new(0.46, 2.25 + 0.55 * h2, 0.46)),
                        ));
                    }
                });
        }
    }
}

fn spawn_organic_underside_stalactites(
    commands: &mut Commands,
    cone_mesh: &Handle<Mesh>,
    deep_crag: &Handle<StandardMaterial>,
    cliff_stone: &Handle<StandardMaterial>,
) {
    let stalactites: [(f32, f32, f32, f32, f32, f32, bool); 17] = [
        (176.0, 188.0, -45.5, 11.4, 22.5, 0.08, true),
        (191.5, 156.0, -53.5, 8.8, 17.5, -0.10, false),
        (206.0, 198.0, -42.5, 13.2, 25.5, 0.06, true),
        (213.0, 174.0, -49.5, 8.2, 16.5, -0.12, false),
        (231.0, 184.0, -46.5, 12.0, 24.0, -0.07, true),
        (239.0, 136.0, -57.0, 9.8, 18.5, 0.09, false),
        (257.5, 194.0, -44.0, 13.8, 26.5, 0.05, true),
        (264.5, 168.0, -51.0, 8.4, 17.0, -0.11, false),
        (282.0, 182.0, -47.5, 11.6, 22.5, 0.08, true),
        (304.0, 194.0, -44.5, 12.6, 24.5, -0.06, false),
        (312.0, 162.0, -52.5, 8.0, 16.0, 0.10, true),
        (329.0, 184.0, -46.5, 10.4, 20.5, -0.08, false),
        (348.0, 176.0, -49.5, 9.2, 18.0, 0.07, false),
        (25.0, 168.0, -51.5, 10.4, 19.0, -0.06, true),
        (74.0, 154.0, -54.0, 9.8, 17.5, 0.08, true),
        (122.0, 162.0, -52.5, 10.6, 18.5, -0.07, false),
        (155.0, 180.0, -48.0, 9.6, 19.5, 0.09, false),
    ];

    for (deg, r, y_center, rad, h, tilt, dark) in stalactites {
        let (s, c) = ops::sin_cos(deg.to_radians());
        let mat = if dark {
            deep_crag.clone()
        } else {
            cliff_stone.clone()
        };
        commands.spawn((
            Mesh3d(cone_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(r * c, y_center, -r * s)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, PI + tilt * 0.5, deg, tilt))
                .with_scale(Vec3::new(rad, h, rad * 0.88)),
        ));
    }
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
        (168.0, 271.0, 4.5, 13.0, false),
        (183.5, 275.0, 1.5, 13.8, true),
        (352.0, 268.0, 1.8, 12.4, false),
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
                    MeshMaterial3d(env_art.cliff_granite_lit.clone()),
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
                    Transform::from_xyz(rad * 0.44, rad * 0.20 + 0.75, -rad * 0.22)
                        .with_scale(Vec3::new(2.7, 1.8, 2.2)),
                ));
                islet.spawn((
                    Mesh3d(cone_mesh.clone()),
                    MeshMaterial3d(env_art.shade_canopy.clone()),
                    Transform::from_xyz(rad * 0.72, -3.8, rad * 0.25)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(0.75, 6.8, 0.75)),
                ));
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
                Vec3::new(0.36, 0.34, 0.38)
            } else if iz % 2 == 0 {
                Vec3::new(0.55, 0.37, 0.21).lerp(Vec3::new(0.68, 0.49, 0.29), h)
            } else {
                Vec3::new(0.48, 0.31, 0.17).lerp(Vec3::new(0.61, 0.43, 0.25), h)
            };
            push_quad(
                Vec3::new(x0, y_top0, z0),
                Vec3::new(x0, y_top1, z1),
                Vec3::new(x1, y_top1, z1),
                Vec3::new(x1, y_top0, z0),
                [cobble.x, cobble.y, cobble.z, 1.0],
            );

            let vault_shade = if (0.5 * (z0 + z1)).abs() < 13.4 {
                Vec3::new(0.11, 0.14, 0.22)
            } else {
                Vec3::new(0.08, 0.11, 0.18)
            };
            push_quad(
                Vec3::new(x0, y_bot0, z0),
                Vec3::new(x1, y_bot0, z0),
                Vec3::new(x1, y_bot1, z1),
                Vec3::new(x0, y_bot1, z1),
                [vault_shade.x, vault_shade.y, vault_shade.z, 1.0],
            );
        }

        let is_keystone = iz == 8 || iz == 9;
        let spandrel = if is_keystone {
            [0.86, 0.78, 0.62, 1.0]
        } else if iz % 2 == 0 {
            [0.64, 0.58, 0.52, 1.0]
        } else {
            [0.36, 0.34, 0.40, 1.0]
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

    let end_col = [0.56, 0.49, 0.42, 1.0];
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
    let marble_mat = kit.marble;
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

            let rail_w = (0.82_f32).min(hw * 0.26);
            let rail_x = hw + 0.36;

            for side in [-1.0_f32, 1.0] {
                bridge.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(marble_mat.clone()),
                    Transform::from_xyz(side * (rail_x + 0.34), 1.55, 0.0)
                        .with_scale(Vec3::new(0.82, 2.55, 3.3)),
                ));
                bridge.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(gold_mat.clone()),
                    Transform::from_xyz(side * (rail_x + 0.48), 1.72, 0.0)
                        .with_scale(Vec3::new(0.64, 2.15, 2.2)),
                ));

                if deity_count <= 24 {
                    for v_idx in 0..9 {
                        if v_idx == 4 {
                            continue;
                        }
                        let z_v = -12.0 + 24.0 * (v_idx as f32 / 8.0);
                        let y_v = bridge_vault_y(z_v) + 0.42;
                        let slope = -2.0 * 3.05 * z_v / (13.4 * 13.4);
                        let pitch = -ops::atan2(slope, 1.0);
                        let v_mat = if v_idx % 2 == 0 {
                            marble_mat.clone()
                        } else {
                            env_art.ashlar_dark.clone()
                        };
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(v_mat),
                            Transform::from_xyz(side * (rail_x + 0.20), y_v, z_v)
                                .with_rotation(Quat::from_rotation_x(pitch))
                                .with_scale(Vec3::new(0.62, 0.92, 2.65)),
                        ));
                    }

                    for abut_z in [-14.2_f32, 14.2] {
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(env_art.wet_masonry.clone()),
                            Transform::from_xyz(side * (rail_x + 0.24), -1.45, abut_z)
                                .with_scale(Vec3::new(1.25, 3.6, 3.2)),
                        ));
                    }
                }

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
                        MeshMaterial3d(stone_mat.clone()),
                        Transform::from_translation(mid_pt + up_n * 1.48)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(rail_w * 1.18, 0.36, len + 0.10)),
                    ));
                    bridge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(gold_mat.clone()),
                        Transform::from_translation(mid_pt + up_n * 1.72)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(rail_w * 0.92, 0.16, len + 0.08)),
                    ));
                    bridge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(env_art.ashlar_dark.clone()),
                        Transform::from_translation(mid_pt + up_n * 0.20)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(rail_w * 1.04, 0.40, len + 0.06)),
                    ));
                }

                if deity_count <= 32 {
                    for post in 0..=8 {
                        let z_p = -0.47 * span + 0.94 * span * (post as f32 / 8.0);
                        let y_p = bridge_arch_y(mid_r + z_p);
                        let is_major = post % 4 == 0;
                        let p_w = if is_major {
                            rail_w * 1.24
                        } else {
                            rail_w * 0.88
                        };
                        let p_h = if is_major { 1.78 } else { 1.32 };
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(if is_major {
                                marble_mat.clone()
                            } else {
                                stone_mat.clone()
                            }),
                            Transform::from_xyz(side * rail_x, y_p + 0.5 * p_h + 0.2, z_p)
                                .with_scale(Vec3::new(p_w, p_h, p_w)),
                        ));
                        if is_major {
                            bridge.spawn((
                                Mesh3d(octa_mesh.clone()),
                                MeshMaterial3d(gold_mat.clone()),
                                Transform::from_xyz(side * rail_x, y_p + p_h + 0.55, z_p)
                                    .with_scale(Vec3::splat(p_w * 0.62)),
                            ));
                        }
                    }
                }
            }

            if deity_count <= 20 {
                for &(end_z, lantern_h, with_pennant) in &[
                    (-0.5 * span - 0.9, 5.6_f32, true),
                    (0.5 * span + 0.9, 7.0_f32, true),
                ] {
                    for side in [-1.0_f32, 1.0] {
                        let post_x = side * (hw + 1.08);
                        bridge.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(stone_mat.clone()),
                            Transform::from_xyz(post_x, 1.15, end_z)
                                .with_scale(Vec3::new(1.42, 2.3, 1.42)),
                        ));
                        bridge.spawn((
                            Mesh3d(cyl_mesh.clone()),
                            MeshMaterial3d(gold_mat.clone()),
                            Transform::from_xyz(post_x, 2.2 + 0.5 * lantern_h, end_z)
                                .with_scale(Vec3::new(0.34, lantern_h, 0.34)),
                        ));
                        bridge.spawn((
                            Mesh3d(octa_mesh.clone()),
                            MeshMaterial3d(env_art.lantern_glow.clone()),
                            Transform::from_xyz(post_x, 2.55 + lantern_h, end_z)
                                .with_scale(Vec3::new(0.84, 1.12, 0.84)),
                            NotShadowCaster,
                        ));
                        if with_pennant {
                            bridge.spawn((
                                Mesh3d(block_mesh.clone()),
                                MeshMaterial3d(deity_primary.clone()),
                                Transform::from_xyz(
                                    post_x + side * 1.22,
                                    1.3 + lantern_h * 0.72,
                                    end_z,
                                )
                                .with_scale(Vec3::new(2.25, 3.2, 0.30)),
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
        let step_w = (bridge_half_width(deity_count) * 0.76).clamp(2.4, 9.4);
        for d in 0..deity_count {
            let (_, radial, tangent) = totem_axes(d, deity_count);
            let yaw = ops::atan2(radial.x, -radial.y);
            let steps = 7;
            for s in 0..steps {
                let r = 145.0
                    + (TOTEM_RING_RADIUS - TOTEM_RADIUS - 147.0) * (s as f32 / (steps - 1) as f32);
                let jitter = if s % 2 == 0 { 0.42 } else { -0.42 };
                let p = ground_pt(centre + radial * r + tangent * jitter);
                commands.spawn((
                    sector_marker(),
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(if s % 2 == 0 {
                        sandstone_mat.clone()
                    } else {
                        temple_stone_mat.clone()
                    }),
                    Transform::from_xyz(p.x, 0.038, p.z)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(step_w, 0.08, 4.1)),
                ));
            }

            if deity_count <= 16 {
                let shrine_center = centre + radial * TOTEM_RING_RADIUS;
                for k in 0..10 {
                    let ang = k as f32 * TAU / 10.0 + 0.18;
                    let (sa, ca) = ops::sin_cos(ang);
                    let r_apron = TOTEM_RADIUS + 2.4 + (k % 2) as f32 * 1.1;
                    let offset = radial * (r_apron * ca) + tangent * (r_apron * sa);
                    let ap = ground_pt(shrine_center + offset);
                    commands.spawn((
                        sector_marker(),
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(if k % 2 == 0 {
                            sandstone_mat.clone()
                        } else {
                            env_art.ashlar_dark.clone()
                        }),
                        Transform::from_xyz(ap.x, 0.035, ap.z)
                            .with_rotation(Quat::from_rotation_y(yaw - ang))
                            .with_scale(Vec3::new(4.8, 0.07, 3.2)),
                    ));
                }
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
    let sector_span = TAU / deity_count as f32;
    let prom_steps = if deity_count <= 10 { 19 } else { 11 };

    for d in 0..deity_count {
        let theta0 = d as f32 * sector_span;
        let apron_margin = (21.5 / (TOTEM_RING_RADIUS * sector_span)).clamp(0.11, 0.28);
        for step in 0..prom_steps {
            let u = apron_margin
                + (1.0 - 2.0 * apron_margin) * (step as f32 / (prom_steps - 1).max(1) as f32);
            let theta_p = theta0 + u * sector_span;
            let (sin_p, cos_p) = ops::sin_cos(theta_p);
            let r_p = TOTEM_RING_RADIUS - 24.0 * ops::sin_cos(PI * u).0;
            let dr_du = -24.0 * PI * ops::sin_cos(PI * u).1;
            let dir_p = Vec2::new(cos_p, sin_p);
            let tang_p = Vec2::new(-sin_p, cos_p);
            let curve_tan = (tang_p * (r_p * sector_span) + dir_p * dr_du).normalize_or_zero();
            let stone_yaw = ops::atan2(curve_tan.x, -curve_tan.y);
            let wobble = if step % 2 == 0 { 0.48 } else { -0.48 };
            let pt = ground_pt(centre + dir_p * (r_p + wobble));
            let p_mat = match (step + d) % 3 {
                0 => sandstone_mat.clone(),
                1 => temple_stone_mat.clone(),
                _ => kit.marble.clone(),
            };
            commands.spawn((
                sector_marker(),
                Mesh3d(block_mesh.clone()),
                MeshMaterial3d(p_mat),
                Transform::from_xyz(pt.x, 0.048, pt.z)
                    .with_rotation(Quat::from_rotation_y(
                        stone_yaw + (step % 3) as f32 * 0.04 - 0.04,
                    ))
                    .with_scale(Vec3::new(5.4 * wedge_scale, 0.14, 6.0 * wedge_scale)),
            ));
            if step % 3 == 1 {
                let curb_side = if step % 2 == 0 { 3.1 } else { -3.1 } * wedge_scale;
                let curb_pt = ground_pt(centre + dir_p * (r_p + curb_side));
                commands.spawn((
                    sector_marker(),
                    Mesh3d(ico_mesh.clone()),
                    MeshMaterial3d(env_art.moss_turf.clone()),
                    Transform::from_xyz(curb_pt.x, 0.16, curb_pt.z)
                        .with_scale(Vec3::new(1.55, 0.34, 1.35)),
                ));
            }
        }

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
                    Vec3::new(-16.0 * wedge_scale, 0.0, -14.5),
                    tree_h,
                    peach_primary,
                );
                spawn_mini_orchard_tree(
                    wedge,
                    env_art,
                    cone_mesh,
                    ico_mesh,
                    Vec3::new(16.5 * wedge_scale, 0.0, -11.0),
                    tree_h * 0.90,
                    !peach_primary,
                );
                if deity_count <= 10 {
                    spawn_mini_orchard_tree(
                        wedge,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(2.0 * wedge_scale, 0.0, 12.5),
                        tree_h * 0.78,
                        peach_primary,
                    );
                    spawn_mini_orchard_tree(
                        wedge,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(-31.5 * wedge_scale, 0.0, 6.5),
                        tree_h * 0.68,
                        !peach_primary,
                    );
                    spawn_mini_orchard_tree(
                        wedge,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(32.0 * wedge_scale, 0.0, 8.5),
                        tree_h * 0.66,
                        peach_primary,
                    );
                }

                for spur in 0..4 {
                    let sz = 22.0 - spur as f32 * 6.8;
                    let sx = if spur % 2 == 0 { 0.45 } else { -0.45 } * wedge_scale;
                    wedge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(if spur % 2 == 0 {
                            sandstone_mat.clone()
                        } else {
                            temple_stone_mat.clone()
                        }),
                        Transform::from_xyz(sx, 0.04, sz)
                            .with_rotation(Quat::from_rotation_y(spur as f32 * 0.06 - 0.08))
                            .with_scale(Vec3::new(3.8 * wedge_scale, 0.10, 3.4)),
                    ));
                }

                for seg in -1..=1 {
                    let x_w = seg as f32 * 7.4 * wedge_scale;
                    wedge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(sandstone_mat.clone()),
                        Transform::from_xyz(x_w, 1.05, -24.0)
                            .with_rotation(Quat::from_rotation_y(seg as f32 * 0.08))
                            .with_scale(Vec3::new(7.0 * wedge_scale, 2.1, 1.5)),
                    ));
                    wedge.spawn((
                        Mesh3d(block_mesh.clone()),
                        MeshMaterial3d(env_art.moss_turf.clone()),
                        Transform::from_xyz(x_w, 2.22, -24.0)
                            .with_rotation(Quat::from_rotation_y(seg as f32 * 0.08))
                            .with_scale(Vec3::new(7.3 * wedge_scale, 0.35, 1.8)),
                    ));
                }

                if deity_count <= 12 {
                    for &(fx, fz, fyaw, flen) in &[
                        (-20.5 * wedge_scale, 31.5_f32, 0.22_f32, 13.5 * wedge_scale),
                        (20.5 * wedge_scale, 31.5_f32, -0.22_f32, 13.5 * wedge_scale),
                        (
                            -26.5 * wedge_scale,
                            -19.5_f32,
                            -0.18_f32,
                            12.0 * wedge_scale,
                        ),
                        (26.5 * wedge_scale, -19.5_f32, 0.18_f32, 12.0 * wedge_scale),
                    ] {
                        spawn_rustic_wooden_fence(wedge, kit, Vec3::new(fx, 0.0, fz), fyaw, flen);
                    }

                    for &(rx, rz, rscale, rflip) in &[
                        (-34.0 * wedge_scale, 24.5_f32, 1.05_f32, false),
                        (33.5 * wedge_scale, 22.5_f32, 0.96_f32, true),
                        (-29.5 * wedge_scale, -11.5_f32, 0.92_f32, true),
                        (30.5 * wedge_scale, -10.5_f32, 1.00_f32, false),
                        (-11.5 * wedge_scale, 41.0_f32, 0.84_f32, false),
                        (12.5 * wedge_scale, 40.0_f32, 0.82_f32, true),
                    ] {
                        spawn_mossy_rock_outcrop(
                            wedge,
                            kit,
                            Vec3::new(rx, 0.0, rz),
                            rscale * wedge_scale,
                            rflip,
                        );
                    }
                }

                for &(gx, gz, gsc) in &[
                    (-26.0 * wedge_scale, 38.0_f32, 1.05_f32),
                    (25.5 * wedge_scale, 37.0_f32, 1.00),
                    (-6.5 * wedge_scale, 44.5_f32, 0.95),
                    (7.5 * wedge_scale, 43.5_f32, 0.92),
                    (-38.0 * wedge_scale, 15.0_f32, 1.12),
                    (37.5 * wedge_scale, 16.0_f32, 1.08),
                    (-15.5 * wedge_scale, 28.5_f32, 0.94),
                    (16.0 * wedge_scale, 28.0_f32, 0.96),
                    (-35.0 * wedge_scale, -4.0_f32, 1.10),
                    (34.5 * wedge_scale, -3.5_f32, 1.06),
                    (-22.0 * wedge_scale, -25.0_f32, 1.15),
                    (22.5 * wedge_scale, -24.5_f32, 1.12),
                    (-8.0 * wedge_scale, -29.0_f32, 1.04),
                    (8.5 * wedge_scale, -28.5_f32, 1.02),
                ] {
                    spawn_tall_grass_tuft(
                        wedge,
                        env_art,
                        cone_mesh,
                        ico_mesh,
                        Vec3::new(gx, 0.0, gz),
                        gsc,
                    );
                }

                for &(hx, hz, blossom_kind) in &[
                    (-9.5 * wedge_scale, 18.0_f32, 0_u8),
                    (10.5 * wedge_scale, 16.5_f32, 1),
                    (-20.0 * wedge_scale, 3.5_f32, 2),
                    (19.5 * wedge_scale, 5.0_f32, 3),
                    (-31.0 * wedge_scale, 33.0_f32, 1),
                    (30.5 * wedge_scale, 32.0_f32, 0),
                ] {
                    wedge.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(env_art.moss_turf.clone()),
                        Transform::from_xyz(hx, 1.35, hz).with_scale(Vec3::new(3.6, 2.0, 3.1)),
                    ));
                    let b_mat = match (blossom_kind as usize + d) % 4 {
                        0 => env_art.blossom_pink.clone(),
                        1 => env_art.blossom_gold.clone(),
                        2 => env_art.blossom_cyan.clone(),
                        _ => env_art.blossom_ivory.clone(),
                    };
                    for b in 0..5 {
                        let ba = b as f32 * (TAU / 5.0) + 0.35;
                        let (sb, cb) = ops::sin_cos(ba);
                        wedge.spawn((
                            Mesh3d(ico_mesh.clone()),
                            MeshMaterial3d(b_mat.clone()),
                            Transform::from_xyz(hx + 1.72 * cb, 2.34, hz + 1.48 * sb)
                                .with_scale(Vec3::splat(0.78)),
                            NotShadowCaster,
                        ));
                    }
                }

                for &(fx, fz, f_kind) in &[
                    (-23.0 * wedge_scale, 19.5_f32, 0_usize),
                    (22.5 * wedge_scale, 20.5_f32, 1),
                    (-11.5 * wedge_scale, 35.5_f32, 2),
                    (12.5 * wedge_scale, 34.5_f32, 3),
                    (0.0, 42.5_f32, 0),
                    (-38.5 * wedge_scale, 26.5_f32, 2),
                    (38.0 * wedge_scale, 25.5_f32, 3),
                    (-15.0 * wedge_scale, -21.0_f32, 1),
                    (15.5 * wedge_scale, -20.5_f32, 0),
                ] {
                    wedge.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(env_art.sun_clover.clone()),
                        Transform::from_xyz(fx, 0.16, fz).with_scale(Vec3::new(2.85, 0.38, 2.45)),
                    ));
                    let fl_mat = match (f_kind + d) % 4 {
                        0 => env_art.blossom_pink.clone(),
                        1 => env_art.blossom_gold.clone(),
                        2 => env_art.blossom_cyan.clone(),
                        _ => env_art.blossom_ivory.clone(),
                    };
                    for p in 0..5 {
                        let pa = p as f32 * (TAU / 5.0) + d as f32 * 0.5;
                        let (sp, cp) = ops::sin_cos(pa);
                        wedge.spawn((
                            Mesh3d(ico_mesh.clone()),
                            MeshMaterial3d(fl_mat.clone()),
                            Transform::from_xyz(fx + 1.28 * cp, 0.48, fz + 1.15 * sp)
                                .with_scale(Vec3::new(0.74, 0.48, 0.74)),
                            NotShadowCaster,
                        ));
                    }
                    wedge.spawn((
                        Mesh3d(ico_mesh.clone()),
                        MeshMaterial3d(env_art.blossom_gold.clone()),
                        Transform::from_xyz(fx, 0.56, fz).with_scale(Vec3::new(0.64, 0.46, 0.64)),
                        NotShadowCaster,
                    ));
                }

                if deity_count <= 12 {
                    let _ = tangent;
                    if d % 2 == 1 {
                        spawn_market_stall(wedge, kit, Vec3::new(0.0, 0.0, -6.5), wedge_scale);
                    } else {
                        spawn_market_stall(
                            wedge,
                            kit,
                            Vec3::new(0.0, 0.0, -6.5),
                            wedge_scale * 0.88,
                        );
                    }
                    spawn_fruit_crate(
                        wedge,
                        env_art,
                        block_mesh,
                        ico_mesh,
                        wood_mat,
                        Vec3::new(-9.8 * wedge_scale, 0.0, 2.5),
                        peach_primary,
                    );
                    spawn_fruit_crate(
                        wedge,
                        env_art,
                        block_mesh,
                        ico_mesh,
                        wood_mat,
                        Vec3::new(9.6 * wedge_scale, 0.0, 3.2),
                        !peach_primary,
                    );
                }
            });
    }
}

fn spawn_rustic_wooden_fence(
    parent: &mut ChildSpawnerCommands,
    kit: SharedEnvKit<'_>,
    pos: Vec3,
    yaw: f32,
    length: f32,
) {
    parent
        .spawn((
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
        ))
        .with_children(|fence| {
            for post in -1_i32..=1 {
                let px = post as f32 * 0.48 * length;
                fence.spawn((
                    Mesh3d(kit.cyl.clone()),
                    MeshMaterial3d(kit.env.orchard_bark.clone()),
                    Transform::from_xyz(px, 1.35, 0.0)
                        .with_rotation(Quat::from_rotation_z(post as f32 * 0.04))
                        .with_scale(Vec3::new(0.46, 2.7, 0.46)),
                ));
            }
            for &ry in &[0.95_f32, 1.95] {
                fence.spawn((
                    Mesh3d(kit.block.clone()),
                    MeshMaterial3d(kit.wood.clone()),
                    Transform::from_xyz(0.0, ry, 0.0).with_scale(Vec3::new(length, 0.34, 0.32)),
                ));
            }
        });
}

fn spawn_mossy_rock_outcrop(
    parent: &mut ChildSpawnerCommands,
    kit: SharedEnvKit<'_>,
    pos: Vec3,
    scale: f32,
    flip: bool,
) {
    let sx = if flip { -1.0_f32 } else { 1.0_f32 };
    parent
        .spawn((
            Transform::from_translation(pos).with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|rock| {
            rock.spawn((
                Mesh3d(kit.env.contact_shadow.clone()),
                MeshMaterial3d(kit.env.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::splat(4.8)),
                NotShadowCaster,
            ));
            rock.spawn((
                Mesh3d(kit.ico.clone()),
                MeshMaterial3d(kit.env.ashlar_dark.clone()),
                Transform::from_xyz(-0.7 * sx, 1.35, 0.0)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.35 * sx, 0.18, -0.22 * sx))
                    .with_scale(Vec3::new(3.1, 2.2, 2.5)),
            ));
            rock.spawn((
                Mesh3d(kit.ico.clone()),
                MeshMaterial3d(kit.sandstone.clone()),
                Transform::from_xyz(1.8 * sx, 0.92, 0.65)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, -0.4 * sx, -0.15, 0.25 * sx))
                    .with_scale(Vec3::new(2.2, 1.5, 1.9)),
            ));
            rock.spawn((
                Mesh3d(kit.ico.clone()),
                MeshMaterial3d(kit.env.moss_turf.clone()),
                Transform::from_xyz(-0.5 * sx, 2.35, 0.1).with_scale(Vec3::new(2.3, 0.68, 1.85)),
            ));
            for b in 0..3 {
                let bx = (b as f32 - 1.0) * 0.85;
                rock.spawn((
                    Mesh3d(kit.cone.clone()),
                    MeshMaterial3d(kit.env.shade_canopy.clone()),
                    Transform::from_xyz(1.2 * sx + bx, 1.35, -1.25)
                        .with_rotation(Quat::from_rotation_z((b as f32 - 1.0) * -0.25))
                        .with_scale(Vec3::new(0.45, 2.7, 0.45)),
                ));
            }
        });
}

fn spawn_tall_grass_tuft(
    parent: &mut ChildSpawnerCommands,
    env_art: &EnvironmentArt,
    cone_mesh: &Handle<Mesh>,
    ico_mesh: &Handle<Mesh>,
    pos: Vec3,
    scale: f32,
) {
    parent
        .spawn((
            Transform::from_translation(pos).with_scale(Vec3::splat(scale)),
            Visibility::default(),
        ))
        .with_children(|tuft| {
            tuft.spawn((
                Mesh3d(ico_mesh.clone()),
                MeshMaterial3d(env_art.shade_canopy.clone()),
                Transform::from_xyz(0.0, 0.18, 0.0).with_scale(Vec3::new(1.85, 0.42, 1.75)),
            ));
            for blade in 0..5 {
                let ang = blade as f32 * (TAU / 5.0) + 0.25;
                let (sb, cb) = ops::sin_cos(ang);
                let h = if blade % 2 == 0 { 3.35 } else { 2.55 };
                let mat = match blade % 3 {
                    0 => env_art.shade_canopy.clone(),
                    1 => env_art.moss_turf.clone(),
                    _ => env_art.sun_clover.clone(),
                };
                tuft.spawn((
                    Mesh3d(cone_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(0.55 * cb, 0.48 * h, 0.55 * sb)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, -ang, 0.0, -0.28))
                        .with_scale(Vec3::new(0.48, h, 0.42)),
                ));
            }
        });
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
    let x = PANTHEON_ARC_X_RADIUS * sin_a;
    let z = (PANTHEON_ARC_Z_CENTER - 4.0) - PANTHEON_ARC_Z_RADIUS * cos_a;
    let y = PANTHEON_ARC_BASE_Y + PANTHEON_ARC_RISE_Y * ops::powf(cos_a.max(0.0), 1.35)
        - 13.4 * pod_scale;
    let dx = PANTHEON_ARC_X_RADIUS * cos_a;
    let dz = PANTHEON_ARC_Z_RADIUS * sin_a;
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
    let half_span = ((60.0 + (deity_count.saturating_sub(8) as f32) * 0.35).min(68.0) + 2.2)
        .min(69.5)
        .to_radians();
    let pod_scale = 8.0 / deity_count.max(8) as f32;
    let vault_bays = (deity_count.clamp(6, 16) * 2) as u32;
    let segs_per_bay = 6_u32;
    let total_segs = vault_bays * segs_per_bay;
    let half_w = 13.4 * pod_scale.clamp(0.46, 1.0);
    let rail_h = 3.2 * pod_scale.clamp(0.52, 1.0);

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
    let ivory_side = [0.89, 0.87, 0.84, 1.0];
    let cornice_stone = [0.94, 0.91, 0.86, 1.0];
    let vault_bot = [0.54, 0.64, 0.86, 1.0];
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
        let y_bot0 = -15.4 + 7.8 * arch0;
        let y_bot1 = -15.4 + 7.8 * arch1;

        push_swept_beam(
            false,
            (c0, f0, y_bot0, 0.0),
            (c1, f1, y_bot1, 0.0),
            (-half_w, half_w),
            (ivory_top, ivory_side, vault_bot),
        );

        push_swept_beam(
            false,
            (c0, f0, -3.4, -0.4),
            (c1, f1, -3.4, -0.4),
            (-half_w - 1.2, half_w + 1.4),
            (cornice_stone, ivory_side, vault_bot),
        );

        for side in [-1.0_f32, 1.0] {
            let d_mid = side * (half_w - 0.85);
            push_swept_beam(
                false,
                (c0, f0, 0.0, rail_h),
                (c1, f1, 0.0, rail_h),
                (d_mid - 0.82, d_mid + 0.82),
                (ivory_top, ivory_side, ivory_side),
            );

            push_swept_beam(
                true,
                (c0, f0, rail_h, rail_h + 0.86),
                (c1, f1, rail_h, rail_h + 0.86),
                (d_mid - 1.04, d_mid + 1.04),
                (gold_col, gold_col, gold_col),
            );
        }

        push_swept_beam(
            true,
            (c0, f0, -2.2, -0.45),
            (c1, f1, -2.2, -0.45),
            (half_w + 0.8, half_w + 1.9),
            (gold_col, gold_col, gold_col),
        );
    }

    for &(u_end, is_right) in &[(-1.0_f32, false), (1.0_f32, true)] {
        let (ce, fe) = sky_bridge_curve_point(u_end, half_span, pod_scale);
        let t_b = ce - fe * half_w + Vec3::Y * rail_h;
        let t_f = ce + fe * half_w + Vec3::Y * rail_h;
        let b_b = ce - fe * half_w + Vec3::Y * -15.4;
        let b_f = ce + fe * half_w + Vec3::Y * -15.4;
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

fn spawn_pillar_cumulus_bank(
    sky: &mut ChildSpawnerCommands,
    env_art: &EnvironmentArt,
    heart: Vec3,
    breadth: f32,
    variant: usize,
) {
    let flip = if variant.is_multiple_of(2) {
        1.0_f32
    } else {
        -1.0_f32
    };
    let lean = ((variant * 37 % 11) as f32 - 5.0) * 0.06;
    let tower_shift = flip * (0.20 + (variant % 3) as f32 * 0.14);
    let tail_stretch = 1.24 + (variant % 4) as f32 * 0.14;
    let base_y = heart.y - breadth * 0.24;

    let puffs: [(f32, f32, f32, f32, f32); 13] = [
        (0.0, 3.2, 1.38, 0.36, 0.96),
        (-flip * 0.96, 2.4, 1.12, 0.34, 0.84),
        (flip * 0.94, 2.8, 1.08, 0.32, 0.80),
        (-flip * 1.72 * tail_stretch, 1.4, 0.82, 0.26, 0.64),
        (flip * 1.62, 1.8, 0.78, 0.26, 0.62),
        (tower_shift * 0.55, 3.8, 0.94, 0.78, 0.84),
        (tower_shift, 4.4, 0.68, 0.98, 0.66),
        (-flip * 0.56, 4.6, 0.70, 0.66, 0.64),
        (flip * 0.58, 3.6, 0.66, 0.60, 0.60),
        (-flip * 1.18, 3.8, 0.56, 0.48, 0.52),
        (flip * 1.14, 3.4, 0.54, 0.44, 0.50),
        (-flip * 2.15 * tail_stretch, 0.8, 0.52, 0.22, 0.46),
        (flip * 2.04, 1.2, 0.50, 0.22, 0.44),
    ];

    for (k, (ox, oz, sx, sy, sz)) in puffs.into_iter().enumerate() {
        let yaw = lean + (k as f32 - 6.0) * 0.12 * flip;
        let py = base_y + 0.35 * breadth * sy;
        sky.spawn((
            Mesh3d(env_art.cloud_wisp_mesh.clone()),
            MeshMaterial3d(env_art.cloud_wisp_mat.clone()),
            Transform::from_xyz(heart.x + ox * breadth, py, heart.z + oz)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(breadth * sx, breadth * sy, breadth * sz)),
            NotShadowCaster,
        ));
    }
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
    let stone_mat = kit.temple_stone;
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
            radius_top: 6.6,
            radius_bottom: 3.4,
            height: 32.0,
        }
        .mesh()
        .resolution(10)
        .build(),
    ));
    let wing_pier_mesh = meshes.add(faceted_colored(
        ConicalFrustum {
            radius_top: 7.2,
            radius_bottom: 3.8,
            height: 52.0,
        }
        .mesh()
        .resolution(10)
        .build(),
    ));

    let half_span = ((60.0 + (deity_count.saturating_sub(8) as f32) * 0.35).min(68.0) + 2.2)
        .min(69.5)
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
                    let x = PANTHEON_ARC_X_RADIUS * sin_a;
                    let z = PANTHEON_ARC_Z_CENTER - PANTHEON_ARC_Z_RADIUS * cos_a;
                    let y_throne =
                        PANTHEON_ARC_BASE_Y + PANTHEON_ARC_RISE_Y * ops::powf(cos_a.max(0.0), 1.35);
                    let rot = Quat::from_rotation_y(-0.18 * ang);

                    sky.spawn((
                        Mesh3d(cyl_mesh.clone()),
                        MeshMaterial3d(marble_mat.clone()),
                        Transform::from_xyz(x, y_throne - 16.2 * pod_scale, z + 3.2 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                20.6 * pod_scale,
                                4.4 * pod_scale,
                                16.2 * pod_scale,
                            )),
                    ));
                    sky.spawn((
                        Mesh3d(cyl_mesh.clone()),
                        MeshMaterial3d(gold_mat.clone()),
                        Transform::from_xyz(x, y_throne - 13.6 * pod_scale, z + 3.2 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                21.8 * pod_scale,
                                1.6 * pod_scale,
                                17.2 * pod_scale,
                            )),
                    ));

                    for corbel in [-1.0_f32, 1.0] {
                        let c_off =
                            rot * Vec3::new(corbel * 12.2 * pod_scale, 0.0, 13.6 * pod_scale);
                        sky.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(stone_mat.clone()),
                            Transform::from_translation(
                                Vec3::new(x, y_throne - 19.6 * pod_scale, z) + c_off,
                            )
                            .with_rotation(rot * Quat::from_rotation_x(0.28))
                            .with_scale(Vec3::new(
                                3.6 * pod_scale,
                                6.8 * pod_scale,
                                7.2 * pod_scale,
                            )),
                        ));
                        sky.spawn((
                            Mesh3d(block_mesh.clone()),
                            MeshMaterial3d(gold_mat.clone()),
                            Transform::from_translation(
                                Vec3::new(x, y_throne - 17.4 * pod_scale, z)
                                    + rot
                                        * Vec3::new(
                                            corbel * 12.2 * pod_scale,
                                            0.0,
                                            17.2 * pod_scale,
                                        ),
                            )
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                4.2 * pod_scale,
                                2.2 * pod_scale,
                                2.0 * pod_scale,
                            )),
                        ));
                    }

                    sky.spawn((
                        Mesh3d(octa_mesh.clone()),
                        MeshMaterial3d(gold_glow_mat.clone()),
                        Transform::from_xyz(x, y_throne - 22.8 * pod_scale, z + 13.6 * pod_scale)
                            .with_rotation(rot)
                            .with_scale(Vec3::new(
                                2.2 * pod_scale,
                                3.2 * pod_scale,
                                2.0 * pod_scale,
                            )),
                        NotShadowCaster,
                    ));
                }
            }

            for (p_idx, &(u_col, is_wing)) in [
                (-0.98_f32, true),
                (-0.68, false),
                (-0.36, false),
                (0.0, false),
                (0.36, false),
                (0.68, false),
                (0.98, true),
            ]
            .iter()
            .enumerate()
            {
                let (c_pt, front) = sky_bridge_curve_point(u_col, half_span, pod_scale);
                let col_top_y = c_pt.y - 14.2;
                let yaw = ops::atan2(front.x, front.z);
                let pier_h = if is_wing { 52.0 } else { 32.0 };
                let p_mesh = if is_wing {
                    wing_pier_mesh.clone()
                } else {
                    inner_pier_mesh.clone()
                };

                sky.spawn((
                    Mesh3d(block_mesh.clone()),
                    MeshMaterial3d(marble_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 1.4, c_pt.z)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(16.8, 3.8, 16.8)),
                ));
                sky.spawn((
                    Mesh3d(cyl_mesh.clone()),
                    MeshMaterial3d(gold_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 4.0, c_pt.z)
                        .with_scale(Vec3::new(8.4, 2.0, 8.4)),
                ));
                sky.spawn((
                    Mesh3d(p_mesh),
                    MeshMaterial3d(marble_mat.clone()),
                    Transform::from_xyz(c_pt.x, col_top_y - 4.8 - 0.5 * pier_h, c_pt.z),
                ));

                let cloud_y = col_top_y - pier_h - 1.5 + ((p_idx * 5 % 3) as f32 - 1.0) * 3.8;
                let breadth = if is_wing {
                    29.5
                } else {
                    21.5 + (p_idx % 3) as f32 * 2.4
                };
                spawn_pillar_cumulus_bank(
                    sky,
                    env_art,
                    Vec3::new(c_pt.x, cloud_y, c_pt.z),
                    breadth,
                    p_idx,
                );
            }

            for (t_idx, &u_tip) in [-1.02_f32, 1.02].iter().enumerate() {
                let (tip_pt, _) = sky_bridge_curve_point(u_tip, half_span, pod_scale);
                spawn_pillar_cumulus_bank(
                    sky,
                    env_art,
                    Vec3::new(tip_pt.x, tip_pt.y - 8.5, tip_pt.z + 2.0),
                    26.5,
                    t_idx + 7,
                );
            }
        });
}
