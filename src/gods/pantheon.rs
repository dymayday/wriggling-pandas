use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::game::Game;
use crate::gods::archipelago::{Archipelago, BLESS_COOLDOWN, MAX_MANA, SMITE_COOLDOWN};
use crate::gods::draw::{
    Art, SectorCohortPip, SectorEntity, THRONE_BOB_AMP, faceted, ground, pantheon_ranks,
    pantheon_throne_pose,
};
use crate::rings::RING_COLORS;

#[derive(Component)]
pub(crate) struct DeityThrone(pub(crate) usize);

#[derive(Component)]
pub(crate) struct DeityHead(pub(crate) usize);

#[derive(Component)]
pub(crate) struct DeityHand {
    pub(crate) deity: usize,
    pub(crate) side: i8,
}

#[derive(Component)]
pub(crate) struct DeityHandBlessAura {
    pub(crate) deity: usize,
}

#[derive(Component)]
pub(crate) struct DeityHandSmiteAura {
    pub(crate) deity: usize,
}

#[derive(Component)]
pub(crate) struct DeityManaGem {
    pub(crate) deity: usize,
    pub(crate) slot: usize,
    pub(crate) total: usize,
}

#[derive(Component)]
pub(crate) struct DeityMandala(pub(crate) usize);

pub(crate) struct PantheonMeshes {
    pub(crate) mythic_head: Handle<Mesh>,
    pub(crate) golem_head: Handle<Mesh>,
    pub(crate) demon_horn_left: Handle<Mesh>,
    pub(crate) demon_horn_right: Handle<Mesh>,
    pub(crate) jester_horn_left: Handle<Mesh>,
    pub(crate) jester_horn_right: Handle<Mesh>,
    pub(crate) banner_frame: Handle<Mesh>,
    pub(crate) banner_cloth: Handle<Mesh>,
    pub(crate) forearm: Handle<Mesh>,
    pub(crate) mandala_outer: Handle<Mesh>,
    pub(crate) mandala_inner: Handle<Mesh>,
    pub(crate) palm_halo: Handle<Mesh>,
}

pub(crate) struct PantheonMaterials {
    pub(crate) flora_skin: Handle<StandardMaterial>,
    pub(crate) flora_hair: Handle<StandardMaterial>,
    pub(crate) flora_cheek: Handle<StandardMaterial>,
    pub(crate) demon_crimson: Handle<StandardMaterial>,
    pub(crate) demon_brow: Handle<StandardMaterial>,
    pub(crate) fang_ivory: Handle<StandardMaterial>,
    pub(crate) maw_dark: Handle<StandardMaterial>,
    pub(crate) lunar_skin: Handle<StandardMaterial>,
    pub(crate) lunar_hair: Handle<StandardMaterial>,
    pub(crate) lunar_highlight: Handle<StandardMaterial>,
    pub(crate) royal_blue: Handle<StandardMaterial>,
    pub(crate) beard_pearl: Handle<StandardMaterial>,
    pub(crate) blindfold_silk: Handle<StandardMaterial>,
    pub(crate) justice_scale_glow: Handle<StandardMaterial>,
    pub(crate) marble_shadow: Handle<StandardMaterial>,
    pub(crate) marble_lip_rose: Handle<StandardMaterial>,
    pub(crate) amber_cloth: Handle<StandardMaterial>,
    pub(crate) golem_crystal_dark: Handle<StandardMaterial>,
}

pub(crate) fn init_pantheon_meshes(meshes: &mut Assets<Mesh>) -> PantheonMeshes {
    PantheonMeshes {
        mythic_head: meshes.add(sculpted_bust_head_mesh(false)),
        golem_head: meshes.add(sculpted_bust_head_mesh(true)),
        demon_horn_left: meshes.add(curved_horn_mesh(-1.0, 3.2, 0.35, 13.5, 13.2, 4.2)),
        demon_horn_right: meshes.add(curved_horn_mesh(1.0, 3.2, 0.35, 13.5, 13.2, 4.2)),
        jester_horn_left: meshes.add(curved_horn_mesh(-1.0, 3.9, 0.55, 14.8, 7.6, 1.8)),
        jester_horn_right: meshes.add(curved_horn_mesh(1.0, 3.9, 0.55, 14.8, 7.6, 1.8)),
        banner_frame: meshes.add(heraldic_banner_mesh(19.2, 14.8, 6.4, 1.45)),
        banner_cloth: meshes.add(heraldic_banner_mesh(16.4, 13.5, 5.5, 1.82)),
        forearm: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.65,
                radius_bottom: 3.55,
                height: 12.5,
            }
            .mesh()
            .resolution(10)
            .build(),
        )),
        mandala_outer: meshes.add(faceted(
            Torus::new(16.8, 17.7)
                .mesh()
                .minor_resolution(8)
                .major_resolution(36)
                .build(),
        )),
        mandala_inner: meshes.add(faceted(
            Torus::new(12.8, 13.5)
                .mesh()
                .minor_resolution(8)
                .major_resolution(32)
                .build(),
        )),
        palm_halo: meshes.add(faceted(
            Torus::new(5.2, 6.3)
                .mesh()
                .minor_resolution(6)
                .major_resolution(20)
                .build(),
        )),
    }
}

pub(crate) fn init_pantheon_materials(
    materials: &mut Assets<StandardMaterial>,
) -> PantheonMaterials {
    PantheonMaterials {
        flora_skin: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(118, 228, 196),
            perceptual_roughness: 0.42,
            reflectance: 0.38,
            ..default()
        }),
        flora_hair: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(16, 128, 72),
            perceptual_roughness: 0.54,
            reflectance: 0.28,
            ..default()
        }),
        flora_cheek: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(154, 242, 198),
            perceptual_roughness: 0.38,
            reflectance: 0.42,
            ..default()
        }),
        demon_crimson: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(228, 32, 48),
            perceptual_roughness: 0.36,
            reflectance: 0.48,
            ..default()
        }),
        demon_brow: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(78, 10, 22),
            perceptual_roughness: 0.48,
            reflectance: 0.32,
            ..default()
        }),
        fang_ivory: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 252, 242),
            emissive: LinearRgba::rgb(0.32, 0.29, 0.24),
            perceptual_roughness: 0.24,
            reflectance: 0.48,
            ..default()
        }),
        maw_dark: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(24, 6, 14),
            perceptual_roughness: 0.88,
            ..default()
        }),
        lunar_skin: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(236, 130, 214),
            perceptual_roughness: 0.40,
            reflectance: 0.40,
            ..default()
        }),
        lunar_hair: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(72, 16, 84),
            perceptual_roughness: 0.48,
            reflectance: 0.34,
            ..default()
        }),
        lunar_highlight: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(250, 172, 236),
            perceptual_roughness: 0.34,
            reflectance: 0.46,
            ..default()
        }),
        royal_blue: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(34, 68, 182),
            perceptual_roughness: 0.48,
            reflectance: 0.34,
            ..default()
        }),
        beard_pearl: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(238, 246, 255),
            perceptual_roughness: 0.44,
            reflectance: 0.36,
            ..default()
        }),
        blindfold_silk: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(20, 28, 110),
            perceptual_roughness: 0.52,
            reflectance: 0.24,
            ..default()
        }),
        justice_scale_glow: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 214, 48),
            emissive: LinearRgba::rgb(13.8, 9.2, 1.05),
            perceptual_roughness: 0.16,
            ..default()
        }),
        marble_shadow: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(126, 114, 122),
            perceptual_roughness: 0.68,
            reflectance: 0.20,
            ..default()
        }),
        marble_lip_rose: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(138, 82, 96),
            perceptual_roughness: 0.50,
            reflectance: 0.30,
            ..default()
        }),
        amber_cloth: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(146, 78, 16),
            perceptual_roughness: 0.56,
            reflectance: 0.28,
            ..default()
        }),
        golem_crystal_dark: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(12, 102, 136),
            perceptual_roughness: 0.22,
            reflectance: 0.68,
            ..default()
        }),
    }
}

pub(crate) fn sculpted_bust_head_mesh(crystalline: bool) -> Mesh {
    let segs = if crystalline { 10_u32 } else { 20_u32 };
    let slices: [(f32, f32, f32, f32); 10] = [
        (-9.6, 5.2, 5.0, -0.4),
        (-7.4, 5.6, 5.4, -0.2),
        (-5.6, 7.6, 7.8, 1.1),
        (-3.2, 9.8, 9.2, 0.9),
        (-0.4, 11.4, 9.8, 0.7),
        (2.4, 11.8, 10.0, 0.6),
        (5.0, 11.2, 9.8, 0.8),
        (7.6, 10.2, 9.2, 0.3),
        (9.6, 8.0, 7.4, 0.0),
        (10.9, 4.6, 4.3, -0.1),
    ];

    let stride = segs + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let bot_center = 0_u32;
    positions.push([0.0, -10.4, -0.4]);

    for (s_idx, &(y, rx, rz, z_off)) in slices.iter().enumerate() {
        for seg in 0..=segs {
            let theta = TAU * seg as f32 / segs as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            let front_t = sin_a.max(0.0);
            let cheek_sculpt = if (3..=5).contains(&s_idx) {
                0.75 * (1.0 - sin_a.abs())
            } else {
                0.0
            };
            let chin_taper = if s_idx == 2 {
                1.05 * front_t.powi(3)
            } else {
                0.0
            };
            let brow_jut = if s_idx == 6 {
                0.85 * front_t.powi(2)
            } else {
                0.0
            };
            let crystal_facet = if crystalline {
                0.45 * ops::sin_cos(theta * 5.0 + s_idx as f32 * 0.7).0
            } else {
                0.0
            };
            let x = (rx + cheek_sculpt + crystal_facet) * cos_a;
            let z = (rz + chin_taper + brow_jut + crystal_facet) * sin_a + z_off;
            positions.push([x, y, z]);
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
    positions.push([0.0, 11.7, -0.1]);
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

pub(crate) fn curved_horn_mesh(
    side_sign: f32,
    base_r: f32,
    tip_r: f32,
    sweep_x: f32,
    rise_y: f32,
    forward_z: f32,
) -> Mesh {
    let rings = 9_u32;
    let minor = 10_u32;
    let stride = minor + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let spine_pt = |t: f32| -> Vec3 {
        let sx = side_sign * (sweep_x * (0.72 * t + 0.28 * t * t) - 2.4 * t.powi(3));
        let sy = rise_y * (0.35 * t + 0.85 * t * t - 0.20 * t.powi(3));
        let sz = forward_z * (t * (1.25 - 0.35 * t));
        Vec3::new(sx, sy, sz)
    };

    let base_cap = 0_u32;
    let start_tang = (spine_pt(0.02) - spine_pt(-0.02)).normalize();
    positions.push((spine_pt(0.0) - start_tang * (base_r * 0.45)).to_array());

    for r_idx in 0..=rings {
        let t = r_idx as f32 / rings as f32;
        let c = spine_pt(t);
        let dt = 0.02_f32;
        let tang = (spine_pt((t + dt).min(1.04)) - spine_pt((t - dt).max(-0.04))).normalize();
        let ref_up = if tang.dot(Vec3::Z).abs() > 0.9 {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let nrm_a = tang.cross(ref_up).normalize();
        let nrm_b = tang.cross(nrm_a).normalize();
        let rad = base_r * (1.0 - t) + tip_r * t;

        for m in 0..=minor {
            let phi = TAU * m as f32 / minor as f32;
            let (sp, cp) = ops::sin_cos(phi);
            let pt = c + (nrm_a * cp + nrm_b * sp) * rad;
            positions.push(pt.to_array());
        }
    }

    let first_ring = 1_u32;
    for m in 0..minor {
        indices.extend_from_slice(&[base_cap, first_ring + m + 1, first_ring + m]);
    }

    for r_idx in 0..rings {
        let row0 = first_ring + r_idx * stride;
        let row1 = row0 + stride;
        for m in 0..minor {
            let a0 = row0 + m;
            let a1 = a0 + 1;
            let b0 = row1 + m;
            let b1 = b0 + 1;
            indices.extend_from_slice(&[a0, a1, b1, a0, b1, b0]);
        }
    }

    let tip_idx = positions.len() as u32;
    let end_tang = (spine_pt(1.02) - spine_pt(0.96)).normalize();
    positions.push((spine_pt(1.0) + end_tang * (tip_r * 1.6 + 0.5)).to_array());
    let last_ring = first_ring + rings * stride;
    for m in 0..minor {
        indices.extend_from_slice(&[last_ring + m, last_ring + m + 1, tip_idx]);
    }

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

pub(crate) fn heraldic_banner_mesh(
    width: f32,
    height: f32,
    point_drop: f32,
    thickness: f32,
) -> Mesh {
    let hw = 0.5 * width;
    let hz = 0.5 * thickness;
    let y_top = 0.0;
    let y_mid = -height;
    let y_tip = -(height + point_drop);

    let f0 = Vec3::new(-hw, y_top, hz);
    let f1 = Vec3::new(hw, y_top, hz);
    let f2 = Vec3::new(hw, y_mid, hz);
    let f3 = Vec3::new(0.0, y_tip, hz);
    let f4 = Vec3::new(-hw, y_mid, hz);

    let b0 = Vec3::new(-hw, y_top, -hz);
    let b1 = Vec3::new(hw, y_top, -hz);
    let b2 = Vec3::new(hw, y_mid, -hz);
    let b3 = Vec3::new(0.0, y_tip, -hz);
    let b4 = Vec3::new(-hw, y_mid, -hz);

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    fn push_tri(
        positions: &mut Vec<[f32; 3]>,
        indices: &mut Vec<u32>,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
    ) {
        let base = positions.len() as u32;
        positions.extend_from_slice(&[p0.to_array(), p1.to_array(), p2.to_array()]);
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
    fn push_quad(
        positions: &mut Vec<[f32; 3]>,
        indices: &mut Vec<u32>,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
    ) {
        let base = positions.len() as u32;
        positions.extend_from_slice(&[p0.to_array(), p1.to_array(), p2.to_array(), p3.to_array()]);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    push_quad(&mut positions, &mut indices, f0, f4, f2, f1);
    push_tri(&mut positions, &mut indices, f4, f3, f2);

    push_quad(&mut positions, &mut indices, b1, b2, b4, b0);
    push_tri(&mut positions, &mut indices, b2, b3, b4);

    push_quad(&mut positions, &mut indices, b0, f0, f1, b1);
    push_quad(&mut positions, &mut indices, f1, f2, b2, b1);
    push_quad(&mut positions, &mut indices, f2, f3, b3, b2);
    push_quad(&mut positions, &mut indices, f3, f4, b4, b3);
    push_quad(&mut positions, &mut indices, f4, f0, b0, b4);

    let base = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices));
    faceted(base)
}

pub(crate) fn spawn_deity_throne(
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
    let pm = art.pantheon_meshes.as_ref().expect("pantheon meshes");
    let pmat = art.pantheon_mats.as_ref().expect("pantheon materials");
    let crowd = if deity_count <= 10 {
        1.0
    } else {
        (10.0 / deity_count as f32).sqrt().clamp(0.74, 1.0)
    };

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
            throne
                .spawn((
                    Transform::from_scale(Vec3::new(crowd, 1.0, crowd)),
                    Visibility::default(),
                ))
                .with_children(|rig| {
                    spawn_throne_balcony_and_shoulders(rig, art, pm, pmat, deity);
                    spawn_hanging_heraldic_banner(rig, art, pm, pmat, deity);
                    spawn_sacred_mandala_ring(rig, art, pm, pmat, deity);

                    rig.spawn((
                        DeityHead(deity),
                        Transform::from_xyz(0.0, 9.2, 8.8),
                        Visibility::default(),
                    ))
                    .with_children(|head| {
                        spawn_sculpted_pantheon_head(head, art, pm, pmat, deity, pips, &pip_mat);
                    });

                    for side in [-1_i8, 1_i8] {
                        spawn_sculpted_deity_arm_and_hand(rig, art, pm, pmat, deity, side);
                    }
                });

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
                    Transform::from_xyz(0.0, -4.0, 26.5).with_scale(Vec3::splat(2.6)),
                    NotShadowCaster,
                ));
            }
        });
}

fn spawn_throne_balcony_and_shoulders(
    rig: &mut ChildSpawnerCommands,
    art: &Art,
    pm: &PantheonMeshes,
    pmat: &PantheonMaterials,
    deity: usize,
) {
    let palette = &art.palettes[deity];
    let arch = deity % 8;

    rig.spawn((
        Mesh3d(art.throne_spire.clone()),
        MeshMaterial3d(art.temple_stone.clone()),
        Transform::from_xyz(0.0, -17.6, 2.2).with_scale(Vec3::new(1.32, 1.08, 0.96)),
    ));
    rig.spawn((
        Mesh3d(art.throne_deck.clone()),
        MeshMaterial3d(art.marble_stone.clone()),
        Transform::from_xyz(0.0, -9.8, 2.4).with_scale(Vec3::new(1.34, 1.12, 0.96)),
    ));
    rig.spawn((
        Mesh3d(art.throne_trim.clone()),
        MeshMaterial3d(art.gold_metal.clone()),
        Transform::from_xyz(0.0, -6.6, 2.4).with_scale(Vec3::new(1.36, 1.15, 0.96)),
    ));

    rig.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(art.temple_stone.clone()),
        Transform::from_xyz(0.0, -8.2, 18.8).with_scale(Vec3::new(28.5, 6.8, 5.2)),
    ));
    rig.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(art.gold_metal.clone()),
        Transform::from_xyz(0.0, -4.5, 19.2).with_scale(Vec3::new(30.2, 1.4, 6.0)),
    ));

    rig.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(art.temple_stone.clone()),
        Transform::from_xyz(0.0, 6.8, -0.4).with_scale(Vec3::new(31.5, 27.5, 3.6)),
    ));
    rig.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(if arch == 5 {
            pmat.blindfold_silk.clone()
        } else {
            palette.trim.clone()
        }),
        Transform::from_xyz(0.0, 7.2, 1.5).with_scale(Vec3::new(25.5, 23.5, 1.8)),
    ));
    rig.spawn((
        Mesh3d(art.block.clone()),
        MeshMaterial3d(art.gold_metal.clone()),
        Transform::from_xyz(0.0, 21.2, 0.2).with_scale(Vec3::new(33.6, 2.2, 4.4)),
    ));

    for side in [-1.0_f32, 1.0] {
        rig.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(art.marble_stone.clone()),
            Transform::from_xyz(side * 15.8, 7.6, 1.4)
                .with_rotation(Quat::from_rotation_z(-side * 0.06))
                .with_scale(Vec3::new(4.8, 28.5, 5.2)),
        ));
        rig.spawn((
            Mesh3d(art.octahedron.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(side * 16.8, 23.4, 1.8).with_scale(Vec3::new(2.4, 3.4, 2.4)),
        ));
        rig.spawn((
            Mesh3d(art.octahedron.clone()),
            MeshMaterial3d(palette.glow_unlit.clone()),
            Transform::from_xyz(side * 15.8, 15.6, 4.3).with_scale(Vec3::new(1.5, 2.4, 1.2)),
            NotShadowCaster,
        ));

        rig.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(art.temple_stone.clone()),
            Transform::from_xyz(side * 17.6, -5.2, 11.8).with_scale(Vec3::new(6.0, 8.8, 15.4)),
        ));
        rig.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(side * 17.6, -0.4, 12.2).with_scale(Vec3::new(6.6, 1.3, 16.0)),
        ));
        rig.spawn((
            Mesh3d(art.octahedron.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(side * 17.6, 1.6, 18.5).with_scale(Vec3::splat(2.1)),
        ));
    }

    let torso_mat = match arch {
        0 => pmat.royal_blue.clone(),
        1 => pmat.flora_hair.clone(),
        2 => palette.primary.clone(),
        3 => pmat.demon_crimson.clone(),
        4 => palette.primary.clone(),
        5 => pmat.blindfold_silk.clone(),
        6 => pmat.lunar_hair.clone(),
        _ => pmat.golem_crystal_dark.clone(),
    };
    let pauldron_mat = match arch {
        0 | 5 => art.gold_metal.clone(),
        1 => art.jade_leaf.clone(),
        2 => art.silver_metal.clone(),
        3 => art.dark_obsidian.clone(),
        4 => palette.trim.clone(),
        6 => palette.primary.clone(),
        _ => palette.primary.clone(),
    };

    rig.spawn((
        Mesh3d(art.cylinder.clone()),
        MeshMaterial3d(torso_mat.clone()),
        Transform::from_xyz(0.0, -2.6, 8.2).with_scale(Vec3::new(12.2, 8.6, 7.6)),
    ));
    rig.spawn((
        Mesh3d(art.cylinder.clone()),
        MeshMaterial3d(art.gold_metal.clone()),
        Transform::from_xyz(0.0, 0.8, 8.8)
            .with_rotation(Quat::from_rotation_x(0.22))
            .with_scale(Vec3::new(9.6, 2.2, 7.2)),
    ));

    for side in [-1.0_f32, 1.0] {
        rig.spawn((
            Mesh3d(art.ico1.clone()),
            MeshMaterial3d(pauldron_mat.clone()),
            Transform::from_xyz(side * 12.8, -0.6, 8.6)
                .with_rotation(Quat::from_rotation_z(-side * 0.28))
                .with_scale(Vec3::new(5.8, 4.6, 5.4)),
        ));
        rig.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(side * 12.6, -2.4, 9.8)
                .with_rotation(Quat::from_rotation_z(-side * 0.32))
                .with_scale(Vec3::new(7.4, 1.2, 6.2)),
        ));

        if arch == 3 {
            for sp in 0..2 {
                rig.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(
                        side * (13.2 + sp as f32 * 2.4),
                        3.4 - sp as f32 * 1.0,
                        8.8,
                    )
                    .with_rotation(Quat::from_rotation_z(-side * (0.45 + sp as f32 * 0.25)))
                    .with_scale(Vec3::new(1.4, 4.8, 1.4)),
                ));
            }
        } else if arch == 4 {
            for pt in -1..=1 {
                rig.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 9.8, -1.2, 9.6 + pt as f32 * 2.2)
                        .with_rotation(Quat::from_euler(
                            EulerRot::XYZ,
                            0.35 * pt as f32,
                            0.0,
                            -side * 1.25,
                        ))
                        .with_scale(Vec3::new(1.5, 4.2, 1.5)),
                ));
            }
        } else if arch == 6 {
            rig.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(side * 9.2, 4.2, 6.0)
                    .with_rotation(Quat::from_euler(
                        EulerRot::YXZ,
                        -side * 0.35,
                        -0.15,
                        -side * 0.38,
                    ))
                    .with_scale(Vec3::new(4.2, 8.6, 1.4)),
            ));
        } else if arch == 7 {
            rig.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(side * 13.8, 2.2, 9.6).with_scale(Vec3::new(1.8, 2.8, 1.8)),
                NotShadowCaster,
            ));
        }
    }
    let _ = pm;
}

fn spawn_hanging_heraldic_banner(
    rig: &mut ChildSpawnerCommands,
    art: &Art,
    pm: &PantheonMeshes,
    pmat: &PantheonMaterials,
    deity: usize,
) {
    let palette = &art.palettes[deity];
    let banner_y = -4.0;
    let banner_z = 23.6;

    rig.spawn((
        Transform::from_xyz(0.0, banner_y, banner_z).with_rotation(Quat::from_rotation_x(-0.04)),
        Visibility::default(),
    ))
    .with_children(|banner| {
        banner.spawn((
            Mesh3d(art.cylinder.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(0.0, 0.4, 0.0)
                .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                .with_scale(Vec3::new(0.85, 23.2, 0.85)),
        ));
        for side in [-1.0_f32, 1.0] {
            banner.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(side * 12.2, 0.4, 0.0).with_scale(Vec3::splat(1.75)),
            ));
            banner.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(side * 8.2, 0.2, -2.2).with_scale(Vec3::new(1.3, 1.4, 4.4)),
            ));
        }

        banner.spawn((
            Mesh3d(pm.banner_frame.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(0.0, 0.0, -0.14),
        ));
        let field_mat = match deity % 8 {
            0 => pmat.amber_cloth.clone(),
            5 => pmat.blindfold_silk.clone(),
            7 => pmat.golem_crystal_dark.clone(),
            _ => palette.primary.clone(),
        };
        banner.spawn((
            Mesh3d(pm.banner_cloth.clone()),
            MeshMaterial3d(field_mat),
            Transform::from_xyz(0.0, -0.75, 0.10),
        ));

        banner
            .spawn((Transform::from_xyz(0.0, -8.4, 1.22), Visibility::default()))
            .with_children(|sigil| {
                spawn_domain_sigil(sigil, art, deity, 1.44);
            });

        if deity % 8 == 5 {
            banner
                .spawn((Transform::from_xyz(0.0, 3.2, 1.05), Visibility::default()))
                .with_children(|crest| {
                    crest.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(pmat.justice_scale_glow.clone()),
                        Transform::from_xyz(0.0, 1.1, 0.0).with_scale(Vec3::new(1.1, 4.2, 0.85)),
                        NotShadowCaster,
                    ));
                    crest.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(pmat.justice_scale_glow.clone()),
                        Transform::from_xyz(0.0, 2.7, 0.0).with_scale(Vec3::new(16.8, 1.05, 0.85)),
                        NotShadowCaster,
                    ));
                    for side in [-1.0_f32, 1.0] {
                        crest.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(pmat.justice_scale_glow.clone()),
                            Transform::from_xyz(side * 7.6, 1.25, 0.0)
                                .with_scale(Vec3::new(0.45, 2.7, 0.55)),
                            NotShadowCaster,
                        ));
                        crest.spawn((
                            Mesh3d(art.cone.clone()),
                            MeshMaterial3d(pmat.justice_scale_glow.clone()),
                            Transform::from_xyz(side * 7.6, -0.35, 0.0)
                                .with_rotation(Quat::from_rotation_x(PI))
                                .with_scale(Vec3::new(3.35, 1.55, 1.65)),
                            NotShadowCaster,
                        ));
                    }
                });
        }
    });
}

pub(crate) fn spawn_domain_sigil(
    sigil: &mut ChildSpawnerCommands,
    art: &Art,
    deity: usize,
    scale: f32,
) {
    let palette = &art.palettes[deity];
    let glow = if deity.is_multiple_of(8) || deity % 8 == 5 {
        art.bless_spark_mat.clone()
    } else {
        palette.crown_glow.clone()
    };

    match deity % 8 {
        0 => {
            sigil.spawn((
                Mesh3d(art.cylinder.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .with_scale(Vec3::new(2.1, 0.45, 2.1) * scale),
                NotShadowCaster,
            ));
            for ray in 0..8 {
                let ang = ray as f32 * FRAC_PI_4;
                let (s, c) = ops::sin_cos(ang);
                sigil.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(3.1 * s * scale, 3.1 * c * scale, 0.0)
                        .with_rotation(Quat::from_rotation_z(-ang))
                        .with_scale(Vec3::new(0.68, 1.85, 0.42) * scale),
                    NotShadowCaster,
                ));
            }
        }
        1 => {
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, -1.6 * scale, 0.0)
                    .with_scale(Vec3::new(0.62, 4.4, 0.42) * scale),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                sigil.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(side * 1.85 * scale, 0.35 * scale, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.62))
                        .with_scale(Vec3::new(1.15, 2.35, 0.45) * scale),
                    NotShadowCaster,
                ));
            }
            sigil.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(glow),
                Transform::from_xyz(0.0, 2.35 * scale, 0.0)
                    .with_scale(Vec3::new(0.95, 1.55, 0.45) * scale),
                NotShadowCaster,
            ));
        }
        2 => {
            for row in [-1_i32, 0, 1] {
                let y = row as f32 * 2.05 * scale;
                for side in [-1.0_f32, 1.0] {
                    sigil.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(glow.clone()),
                        Transform::from_xyz(side * 1.45 * scale, y, 0.0)
                            .with_rotation(Quat::from_rotation_z(-side * 0.38))
                            .with_scale(Vec3::new(3.2, 0.72, 0.42) * scale),
                        NotShadowCaster,
                    ));
                }
            }
        }
        3 => {
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, -0.4 * scale, 0.0)
                    .with_scale(Vec3::new(0.76, 6.2, 0.45) * scale),
                NotShadowCaster,
            ));
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, 0.2 * scale, 0.0)
                    .with_scale(Vec3::new(4.8, 0.76, 0.45) * scale),
                NotShadowCaster,
            ));
            for prong in [-1_i32, 0, 1] {
                sigil.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(prong as f32 * 2.1 * scale, 2.4 * scale, 0.0)
                        .with_scale(Vec3::new(0.68, 2.35, 0.45) * scale),
                    NotShadowCaster,
                ));
            }
        }
        4 => {
            sigil.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, 0.1 * scale, 0.0)
                    .with_scale(Vec3::new(3.1, 3.6, 0.40) * scale),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                sigil.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(side * 1.15 * scale, 0.95 * scale, 0.28 * scale)
                        .with_rotation(Quat::from_rotation_z(-side * 0.28))
                        .with_scale(Vec3::new(1.25, 0.52, 0.30) * scale),
                ));
            }
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(0.0, -1.05 * scale, 0.28 * scale)
                    .with_scale(Vec3::new(2.3, 0.75, 0.30) * scale),
            ));
        }
        5 => {
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, 0.1 * scale, 0.0)
                    .with_scale(Vec3::new(0.95, 7.2, 0.52) * scale),
                NotShadowCaster,
            ));
            sigil.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, 2.6 * scale, 0.0)
                    .with_scale(Vec3::new(7.8, 0.98, 0.52) * scale),
                NotShadowCaster,
            ));
            sigil.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(0.0, 3.8 * scale, 0.0)
                    .with_scale(Vec3::new(1.15, 1.55, 0.55) * scale),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                sigil.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(side * 3.3 * scale, 1.15 * scale, 0.0)
                        .with_scale(Vec3::new(0.54, 2.75, 0.46) * scale),
                    NotShadowCaster,
                ));
                sigil.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(glow.clone()),
                    Transform::from_xyz(side * 3.3 * scale, -0.75 * scale, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(2.35, 1.65, 0.72) * scale),
                    NotShadowCaster,
                ));
            }
        }
        6 => {
            sigil.spawn((
                Mesh3d(art.crescent.clone()),
                MeshMaterial3d(glow.clone()),
                Transform::from_xyz(-0.35 * scale, 0.1 * scale, 0.0)
                    .with_rotation(Quat::from_rotation_z(-1.15))
                    .with_scale(Vec3::splat(0.36 * scale)),
                NotShadowCaster,
            ));
            sigil.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(glow),
                Transform::from_xyz(1.55 * scale, 0.75 * scale, 0.0)
                    .with_scale(Vec3::new(0.95, 1.25, 0.45) * scale),
                NotShadowCaster,
            ));
        }
        _ => {
            for gx in -1_i32..=1 {
                for gy in -1_i32..=1 {
                    if gx.abs() + gy.abs() == 2 && gy == 1 {
                        continue;
                    }
                    sigil.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(glow.clone()),
                        Transform::from_xyz(
                            gx as f32 * 1.65 * scale,
                            gy as f32 * 1.65 * scale,
                            0.0,
                        )
                        .with_scale(Vec3::new(1.18, 1.18, 0.45) * scale),
                        NotShadowCaster,
                    ));
                }
            }
        }
    }
}

fn spawn_sacred_mandala_ring(
    rig: &mut ChildSpawnerCommands,
    art: &Art,
    pm: &PantheonMeshes,
    pmat: &PantheonMaterials,
    deity: usize,
) {
    let palette = &art.palettes[deity];
    let outer_mat = if deity % 8 == 5 {
        pmat.justice_scale_glow.clone()
    } else if deity.is_multiple_of(8) {
        art.gold_unlit.clone()
    } else {
        palette.glow_unlit.clone()
    };
    let inner_mat = if deity % 8 == 5 {
        pmat.blindfold_silk.clone()
    } else {
        palette.primary_unlit.clone()
    };

    rig.spawn((
        DeityMandala(deity),
        Transform::from_xyz(0.0, 21.8, 0.8),
        Visibility::Hidden,
    ))
    .with_children(|mandala| {
        mandala.spawn((
            Mesh3d(pm.mandala_outer.clone()),
            MeshMaterial3d(outer_mat.clone()),
            Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            NotShadowCaster,
        ));
        mandala.spawn((
            Mesh3d(pm.mandala_inner.clone()),
            MeshMaterial3d(inner_mat.clone()),
            Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            NotShadowCaster,
        ));
        for k in 0..8 {
            let ang = k as f32 * FRAC_PI_4;
            let (s, c) = ops::sin_cos(ang);
            mandala.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(outer_mat.clone()),
                Transform::from_xyz(15.2 * s, 15.2 * c, 0.0)
                    .with_rotation(Quat::from_rotation_z(-ang))
                    .with_scale(Vec3::new(0.62, 3.3, 0.34)),
                NotShadowCaster,
            ));
            mandala.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(outer_mat.clone()),
                Transform::from_xyz(18.7 * s, 18.7 * c, 0.0)
                    .with_rotation(Quat::from_rotation_z(-ang))
                    .with_scale(Vec3::new(0.95, 1.50, 0.60)),
                NotShadowCaster,
            ));
        }
    });
}

fn spawn_sculpted_pantheon_head(
    head: &mut ChildSpawnerCommands,
    art: &Art,
    pm: &PantheonMeshes,
    pmat: &PantheonMaterials,
    deity: usize,
    pips: usize,
    pip_mat: &Handle<StandardMaterial>,
) {
    let palette = &art.palettes[deity];
    let arch = deity % 8;

    let (head_mesh, face_mat) = match arch {
        0 => (pm.mythic_head.clone(), art.gold_metal.clone()),
        1 => (pm.mythic_head.clone(), pmat.flora_skin.clone()),
        2 => (pm.mythic_head.clone(), palette.primary.clone()),
        3 => (pm.mythic_head.clone(), pmat.demon_crimson.clone()),
        4 => (pm.mythic_head.clone(), palette.primary.clone()),
        5 => (pm.mythic_head.clone(), art.marble_stone.clone()),
        6 => (pm.mythic_head.clone(), pmat.lunar_skin.clone()),
        _ => (pm.golem_head.clone(), palette.primary.clone()),
    };

    head.spawn((
        Mesh3d(head_mesh),
        MeshMaterial3d(face_mat.clone()),
        Transform::from_scale(Vec3::new(1.16, 1.15, 1.10)),
    ));

    let nose_mat = match arch {
        0 => art.gold_metal.clone(),
        1 => pmat.flora_skin.clone(),
        3 => pmat.demon_crimson.clone(),
        5 => art.marble_stone.clone(),
        6 => pmat.lunar_skin.clone(),
        _ => palette.trim.clone(),
    };
    head.spawn((
        Mesh3d(art.cone.clone()),
        MeshMaterial3d(nose_mat.clone()),
        Transform::from_xyz(0.0, 1.0, 12.15)
            .with_rotation(Quat::from_rotation_x(0.32))
            .with_scale(Vec3::new(2.2, 5.2, 2.8)),
    ));

    if arch != 5 && arch != 7 {
        for side in [-1.0_f32, 1.0] {
            head.spawn((
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(face_mat.clone()),
                Transform::from_xyz(side * 13.0, 1.2, 0.8).with_scale(Vec3::new(1.5, 3.2, 2.2)),
            ));
        }
    }

    for k in 0..pips {
        let x = (k as f32 - (pips - 1) as f32 * 0.5) * 3.4;
        head.spawn((
            SectorCohortPip { deity },
            Mesh3d(art.octahedron.clone()),
            MeshMaterial3d(pip_mat.clone()),
            Transform::from_xyz(x, 7.6, 11.8).with_scale(Vec3::splat(1.4)),
            NotShadowCaster,
        ));
    }

    match arch {
        0 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.maw_dark.clone()),
                    Transform::from_xyz(side * 4.8, 3.5, 11.55)
                        .with_rotation(Quat::from_rotation_z(-side * 0.22))
                        .with_scale(Vec3::new(4.6, 1.55, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.8, 3.35, 11.95)
                        .with_rotation(Quat::from_rotation_z(-side * 0.22))
                        .with_scale(Vec3::new(4.1, 1.65, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.amber_cloth.clone()),
                    Transform::from_xyz(side * 3.6, 6.25, 12.55)
                        .with_rotation(Quat::from_rotation_z(side * 0.18))
                        .with_scale(Vec3::new(3.8, 1.65, 1.9)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.amber_cloth.clone()),
                    Transform::from_xyz(side * 6.8, 6.05, 12.15)
                        .with_rotation(Quat::from_rotation_z(-side * 0.34))
                        .with_scale(Vec3::new(3.6, 1.45, 1.7)),
                ));
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 6.4, -0.1, 11.45)
                        .with_scale(Vec3::new(2.4, 1.8, 1.4)),
                ));
            }

            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(0.0, -3.5, 11.65).with_scale(Vec3::new(9.8, 4.8, 1.8)),
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.maw_dark.clone()),
                    Transform::from_xyz(side * 5.2, -2.3, 11.35)
                        .with_rotation(Quat::from_rotation_z(side * 0.42))
                        .with_scale(Vec3::new(3.2, 2.8, 1.6)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.fang_ivory.clone()),
                    Transform::from_xyz(side * 3.8, -1.55, 12.18)
                        .with_rotation(Quat::from_rotation_z(side * 0.24))
                        .with_scale(Vec3::new(3.2, 1.45, 1.1)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.fang_ivory.clone()),
                Transform::from_xyz(0.0, -1.85, 12.32).with_scale(Vec3::new(5.4, 1.55, 1.15)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.fang_ivory.clone()),
                Transform::from_xyz(0.0, -4.65, 12.02).with_scale(Vec3::new(6.2, 1.15, 1.05)),
            ));

            for ray in 0..11 {
                let t = -2.25 + 4.50 * (ray as f32 / 10.0);
                let (s, c) = ops::sin_cos(t);
                let is_major = ray % 2 == 0;
                let r = if is_major { 17.8 } else { 15.6 };
                let len = if is_major { 13.6 } else { 9.8 };
                let w = if is_major { 3.9 } else { 2.9 };
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(if is_major {
                        art.gold_metal.clone()
                    } else {
                        palette.primary.clone()
                    }),
                    Transform::from_xyz(r * s, 2.4 + r * c, -1.2)
                        .with_rotation(Quat::from_rotation_z(-t))
                        .with_scale(Vec3::new(w, len, 2.8)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_xyz(0.0, 9.8, 10.4).with_scale(Vec3::new(2.4, 3.4, 2.0)),
                NotShadowCaster,
            ));
        }
        1 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.flora_hair.clone()),
                    Transform::from_xyz(side * 4.8, 3.45, 11.65)
                        .with_rotation(Quat::from_rotation_z(side * 0.14))
                        .with_scale(Vec3::new(4.8, 1.15, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.7, 2.85, 11.90)
                        .with_rotation(Quat::from_rotation_z(side * 0.12))
                        .with_scale(Vec3::new(3.8, 1.25, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.flora_hair.clone()),
                    Transform::from_xyz(side * 3.4, 5.95, 12.45)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(3.2, 1.15, 1.5)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.flora_hair.clone()),
                    Transform::from_xyz(side * 6.3, 5.80, 12.15)
                        .with_rotation(Quat::from_rotation_z(-side * 0.24))
                        .with_scale(Vec3::new(3.2, 1.05, 1.4)),
                ));
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(pmat.flora_cheek.clone()),
                    Transform::from_xyz(side * 6.0, -0.15, 11.45)
                        .with_scale(Vec3::new(2.35, 1.75, 1.35)),
                ));
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.flora_hair.clone()),
                    Transform::from_xyz(side * 11.8, -3.2, 2.6)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.15, 0.0, PI - side * 0.25))
                        .with_scale(Vec3::new(3.8, 13.5, 4.2)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.flora_hair.clone()),
                Transform::from_xyz(0.0, -3.25, 12.05).with_scale(Vec3::new(5.2, 1.25, 1.15)),
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.flora_hair.clone()),
                    Transform::from_xyz(side * 3.4, -2.55, 11.85)
                        .with_rotation(Quat::from_rotation_z(side * 0.44))
                        .with_scale(Vec3::new(2.6, 1.10, 1.10)),
                ));
            }

            for leaf in 0..9 {
                let t = -1.65 + 3.30 * (leaf as f32 / 8.0);
                let (s, c) = ops::sin_cos(t);
                head.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(if leaf % 2 == 0 {
                        art.jade_leaf.clone()
                    } else {
                        pmat.flora_hair.clone()
                    }),
                    Transform::from_xyz(13.4 * s, 3.0 + 11.8 * c, 3.6 + 2.4 * c)
                        .with_rotation(Quat::from_rotation_z(-t * 0.85))
                        .with_scale(Vec3::new(3.1, 4.8, 2.2)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 12.6, 8.8).with_scale(Vec3::new(3.2, 5.6, 2.4)),
                NotShadowCaster,
            ));
        }
        2 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.maw_dark.clone()),
                    Transform::from_xyz(side * 4.7, 3.35, 11.55)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(4.4, 1.85, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.7, 3.3, 11.95)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(3.9, 1.55, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.beard_pearl.clone()),
                    Transform::from_xyz(side * 3.5, 5.45, 12.80)
                        .with_rotation(Quat::from_rotation_z(side * 0.30))
                        .with_scale(Vec3::new(4.8, 1.95, 2.2)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.beard_pearl.clone()),
                    Transform::from_xyz(side * 7.2, 6.15, 12.25)
                        .with_rotation(Quat::from_rotation_z(side * 0.10))
                        .with_scale(Vec3::new(3.8, 1.65, 1.9)),
                ));
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.beard_pearl.clone()),
                    Transform::from_xyz(side * 3.8, -1.35, 12.55)
                        .with_rotation(Quat::from_rotation_z(side * 1.24))
                        .with_scale(Vec3::new(2.2, 7.6, 2.1)),
                ));
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.beard_pearl.clone()),
                    Transform::from_xyz(side * 8.2, -1.65, 11.95)
                        .with_rotation(Quat::from_rotation_z(side * 0.72))
                        .with_scale(Vec3::new(1.5, 4.4, 1.5)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(0.0, -2.95, 12.05).with_scale(Vec3::new(5.8, 1.15, 1.1)),
            ));
            for strand in -3_i32..=3 {
                let sx = strand as f32 * 2.4;
                let drop = 12.6 - strand.unsigned_abs() as f32 * 1.45;
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.beard_pearl.clone()),
                    Transform::from_xyz(sx, -8.0, 11.2 - strand.unsigned_abs() as f32 * 0.5)
                        .with_rotation(Quat::from_euler(
                            EulerRot::XYZ,
                            PI - 0.18,
                            0.0,
                            strand as f32 * 0.08,
                        ))
                        .with_scale(Vec3::new(2.6, drop, 2.5)),
                ));
            }

            head.spawn((
                Mesh3d(art.sea_ring.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 11.4, 0.5)
                    .with_rotation(Quat::from_rotation_x(0.24))
                    .with_scale(Vec3::splat(1.42)),
                NotShadowCaster,
            ));
            for prong in -2_i32..=2 {
                let h = 11.2 - prong.unsigned_abs() as f32 * 2.4;
                let mat = if prong == 0 {
                    palette.glow_unlit.clone()
                } else {
                    art.silver_metal.clone()
                };
                head.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(mat),
                    Transform::from_xyz(prong as f32 * 3.3, 14.5 + h * 0.25, 5.2)
                        .with_rotation(Quat::from_rotation_z(-prong as f32 * 0.16))
                        .with_scale(Vec3::new(1.75, h * 0.58, 1.4)),
                    NotShadowCaster,
                ));
            }
        }
        3 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.maw_dark.clone()),
                    Transform::from_xyz(side * 4.8, 3.4, 11.60)
                        .with_rotation(Quat::from_rotation_z(side * 0.34))
                        .with_scale(Vec3::new(5.0, 2.0, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.8, 3.3, 12.00)
                        .with_rotation(Quat::from_rotation_z(side * 0.34))
                        .with_scale(Vec3::new(4.4, 1.55, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.demon_brow.clone()),
                    Transform::from_xyz(side * 5.0, 5.5, 12.80)
                        .with_rotation(Quat::from_rotation_z(side * 0.42))
                        .with_scale(Vec3::new(7.2, 2.05, 2.4)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.demon_crimson.clone()),
                    Transform::from_xyz(side * 5.8, -4.3, 11.65)
                        .with_scale(Vec3::new(2.2, 5.2, 2.0)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.demon_brow.clone()),
                Transform::from_xyz(0.0, 4.4, 12.85).with_scale(Vec3::new(3.2, 1.6, 2.0)),
            ));

            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(0.0, -4.2, 11.55).with_scale(Vec3::new(11.4, 6.8, 2.4)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.demon_crimson.clone()),
                Transform::from_xyz(0.0, -7.2, 11.85).with_scale(Vec3::new(10.8, 2.1, 2.4)),
            ));
            head.spawn((
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, -4.9, 11.75).with_scale(Vec3::new(3.8, 1.8, 1.6)),
                NotShadowCaster,
            ));
            for fang_x in [-4.0_f32, -1.6, 1.6, 4.0] {
                let fh = if fang_x.abs() > 2.5 { 3.1 } else { 1.9 };
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.fang_ivory.clone()),
                    Transform::from_xyz(fang_x, -2.05, 12.35)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(0.88, fh, 0.88)),
                ));
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.fang_ivory.clone()),
                    Transform::from_xyz(fang_x * 0.92, -5.85, 12.30).with_scale(Vec3::new(
                        0.84,
                        fh * 0.94,
                        0.84,
                    )),
                ));
            }

            head.spawn((
                Mesh3d(pm.demon_horn_left.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(-9.8, 7.2, 2.2),
            ));
            head.spawn((
                Mesh3d(pm.demon_horn_right.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(9.8, 7.2, 2.2),
            ));

            for spike in -2_i32..=2 {
                let h = 11.0 - spike.unsigned_abs() as f32 * 2.1;
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(spike as f32 * 2.8, 14.2, 2.8)
                        .with_rotation(Quat::from_rotation_z(-spike as f32 * 0.14))
                        .with_scale(Vec3::new(2.2, h, 2.2)),
                    NotShadowCaster,
                ));
            }
        }
        4 => {
            for side in [-1.0_f32, 1.0] {
                let brow_tilt = if side < 0.0 { 0.36 } else { -0.26 };
                let brow_y = if side < 0.0 { 5.35 } else { 6.65 };
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.maw_dark.clone()),
                    Transform::from_xyz(side * 4.5, 3.5, 11.55)
                        .with_rotation(Quat::from_rotation_z(-side * 0.24))
                        .with_scale(Vec3::new(4.4, 1.45, 0.9)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.5, 3.35, 11.95)
                        .with_rotation(Quat::from_rotation_z(-side * 0.24))
                        .with_scale(Vec3::new(3.8, 1.35, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.dark_obsidian.clone()),
                    Transform::from_xyz(side * 4.7, brow_y, 12.55)
                        .with_rotation(Quat::from_rotation_z(brow_tilt))
                        .with_scale(Vec3::new(5.6, 1.45, 1.8)),
                ));
            }
            head.spawn((
                Mesh3d(art.ico1.clone()),
                MeshMaterial3d(palette.trim.clone()),
                Transform::from_xyz(6.3, 0.15, 11.55).with_scale(Vec3::new(2.2, 1.7, 1.4)),
            ));

            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(0.4, -2.85, 11.75)
                    .with_rotation(Quat::from_rotation_z(0.18))
                    .with_scale(Vec3::new(10.6, 3.6, 1.8)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(5.8, -1.45, 11.45)
                    .with_rotation(Quat::from_rotation_z(0.52))
                    .with_scale(Vec3::new(3.2, 2.4, 1.5)),
            ));
            for tooth in -2_i32..=2 {
                let tx = 0.35 + tooth as f32 * 2.05;
                let ty = -2.85 + tooth as f32 * 0.36;
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.fang_ivory.clone()),
                    Transform::from_xyz(tx, ty, 12.30)
                        .with_rotation(Quat::from_rotation_z(0.18))
                        .with_scale(Vec3::new(1.45, 2.25, 1.05)),
                ));
            }

            head.spawn((
                Mesh3d(pm.jester_horn_left.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(-6.2, 9.2, 1.5),
            ));
            head.spawn((
                Mesh3d(pm.jester_horn_right.clone()),
                MeshMaterial3d(palette.trim.clone()),
                Transform::from_xyz(6.2, 9.2, 1.5),
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 18.8, 16.2, 5.2).with_scale(Vec3::splat(2.85)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_xyz(0.0, 10.6, 9.6).with_scale(Vec3::new(2.4, 3.4, 1.8)),
                NotShadowCaster,
            ));
        }
        5 => {
            head.spawn((
                Mesh3d(art.cylinder.clone()),
                MeshMaterial3d(pmat.blindfold_silk.clone()),
                Transform::from_xyz(0.0, 3.45, 1.72).with_scale(Vec3::new(14.35, 4.85, 12.95)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.blindfold_silk.clone()),
                Transform::from_xyz(0.0, 3.45, 12.25)
                    .with_rotation(Quat::from_rotation_z(0.05))
                    .with_scale(Vec3::new(14.6, 4.65, 1.55)),
            ));
            for &edge_y in &[-2.48_f32, 2.48] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(0.0, 3.45 + edge_y, 12.50)
                        .with_scale(Vec3::new(15.2, 0.72, 1.62)),
                ));
                head.spawn((
                    Mesh3d(art.cylinder.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(0.0, 3.45 + edge_y, 1.72)
                        .with_scale(Vec3::new(14.55, 0.68, 13.15)),
                ));
            }
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.marble_shadow.clone()),
                    Transform::from_xyz(side * 4.8, 6.75, 12.45)
                        .with_rotation(Quat::from_rotation_z(-side * 0.12))
                        .with_scale(Vec3::new(4.8, 1.05, 1.5)),
                ));
            }
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(pmat.justice_scale_glow.clone()),
                Transform::from_xyz(0.0, 6.2, 12.95).with_scale(Vec3::new(1.35, 1.85, 0.95)),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.blindfold_silk.clone()),
                    Transform::from_xyz(side * 15.2, 1.0, 2.2)
                        .with_rotation(Quat::from_rotation_z(-side * 0.42))
                        .with_scale(Vec3::new(2.8, 8.6, 1.35)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 16.8, -2.8, 2.3)
                        .with_rotation(Quat::from_rotation_z(-side * 0.42))
                        .with_scale(Vec3::new(2.9, 1.25, 1.45)),
                ));
            }

            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.marble_lip_rose.clone()),
                    Transform::from_xyz(side * 1.65, -2.75, 12.05)
                        .with_rotation(Quat::from_rotation_z(-side * 0.18))
                        .with_scale(Vec3::new(3.4, 1.05, 1.25)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.maw_dark.clone()),
                Transform::from_xyz(0.0, -3.32, 12.15).with_scale(Vec3::new(6.4, 0.58, 1.15)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.marble_lip_rose.clone()),
                Transform::from_xyz(0.0, -3.95, 12.08).with_scale(Vec3::new(5.4, 1.15, 1.25)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.marble_shadow.clone()),
                Transform::from_xyz(0.0, -5.35, 11.45).with_scale(Vec3::new(3.8, 0.90, 1.2)),
            ));

            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.silver_metal.clone()),
                    Transform::from_xyz(side * 12.2, -1.8, 3.2)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.12, 0.0, PI - side * 0.18))
                        .with_scale(Vec3::new(3.6, 15.2, 4.4)),
                ));
            }

            head.spawn((
                Mesh3d(art.justice_halo.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 11.4, 0.6).with_scale(Vec3::splat(1.08)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 19.6, 3.8).with_scale(Vec3::new(2.5, 14.8, 2.3)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.justice_scale_glow.clone()),
                Transform::from_xyz(0.0, 19.8, 4.95).with_scale(Vec3::new(1.35, 13.6, 0.65)),
                NotShadowCaster,
            ));
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.bless_spark_mat.clone()),
                Transform::from_xyz(0.0, 28.4, 4.0).with_scale(Vec3::new(2.5, 3.6, 2.2)),
                NotShadowCaster,
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 25.4, 3.8).with_scale(Vec3::new(28.6, 1.95, 2.1)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.justice_scale_glow.clone()),
                Transform::from_xyz(0.0, 25.4, 4.95).with_scale(Vec3::new(27.8, 1.18, 0.72)),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(pmat.justice_scale_glow.clone()),
                    Transform::from_xyz(side * 14.4, 25.4, 4.2)
                        .with_scale(Vec3::new(1.55, 2.25, 1.45)),
                    NotShadowCaster,
                ));
                for ch in [-1.25_f32, 1.25] {
                    head.spawn((
                        Mesh3d(art.cylinder.clone()),
                        MeshMaterial3d(pmat.justice_scale_glow.clone()),
                        Transform::from_xyz(side * 13.2 + ch * 0.45, 21.1, 3.8 + ch * 0.35)
                            .with_rotation(Quat::from_rotation_z(-ch * 0.14))
                            .with_scale(Vec3::new(0.48, 7.6, 0.48)),
                        NotShadowCaster,
                    ));
                }
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 13.2, 16.4, 3.8)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(5.9, 2.8, 5.9)),
                ));
                head.spawn((
                    Mesh3d(art.cylinder.clone()),
                    MeshMaterial3d(pmat.justice_scale_glow.clone()),
                    Transform::from_xyz(side * 13.2, 17.8, 3.8)
                        .with_scale(Vec3::new(6.1, 0.82, 6.1)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.bless_spark_mat.clone()),
                    Transform::from_xyz(side * 13.2, 19.2, 4.2)
                        .with_scale(Vec3::new(1.55, 2.15, 1.55)),
                    NotShadowCaster,
                ));
            }
        }
        6 => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 5.0, 3.5, 11.60)
                        .with_rotation(Quat::from_rotation_z(-side * 0.20))
                        .with_scale(Vec3::new(5.2, 1.55, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.8, 3.3, 11.95)
                        .with_rotation(Quat::from_rotation_z(-side * 0.18))
                        .with_scale(Vec3::new(4.1, 1.38, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 3.6, 6.15, 12.48)
                        .with_rotation(Quat::from_rotation_z(side * 0.20))
                        .with_scale(Vec3::new(3.4, 1.30, 1.6)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 6.5, 5.95, 12.15)
                        .with_rotation(Quat::from_rotation_z(-side * 0.28))
                        .with_scale(Vec3::new(3.4, 1.15, 1.5)),
                ));
                head.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(pmat.lunar_highlight.clone()),
                    Transform::from_xyz(side * 6.6, 0.65, 11.55)
                        .with_rotation(Quat::from_rotation_z(-side * 0.26))
                        .with_scale(Vec3::new(2.7, 1.65, 1.55)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 5.8, -1.25, 11.15)
                        .with_rotation(Quat::from_rotation_z(-side * 0.34))
                        .with_scale(Vec3::new(2.8, 0.85, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 12.0, -2.0, 2.4)
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.10, 0.0, PI - side * 0.20))
                        .with_scale(Vec3::new(3.8, 14.8, 4.6)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.lunar_hair.clone()),
                Transform::from_xyz(0.0, -3.35, 12.10).with_scale(Vec3::new(4.8, 1.25, 1.25)),
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.lunar_hair.clone()),
                    Transform::from_xyz(side * 3.3, -2.60, 11.92)
                        .with_rotation(Quat::from_rotation_z(side * 0.48))
                        .with_scale(Vec3::new(2.6, 1.05, 1.15)),
                ));
            }
            head.spawn((
                Mesh3d(art.cylinder.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 8.2, 1.2).with_scale(Vec3::new(12.6, 1.6, 11.2)),
            ));
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 8.6, 12.25).with_scale(Vec3::new(1.8, 2.8, 1.4)),
                NotShadowCaster,
            ));

            head.spawn((
                Mesh3d(art.crescent.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 16.4, 1.8).with_scale(Vec3::splat(1.38)),
            ));
            head.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 16.8, 2.4).with_scale(Vec3::new(2.4, 3.4, 1.8)),
                NotShadowCaster,
            ));
        }
        _ => {
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.golem_crystal_dark.clone()),
                    Transform::from_xyz(side * 4.9, 3.4, 11.55)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(5.6, 2.15, 1.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.eye_emissive.clone()),
                    Transform::from_xyz(side * 4.9, 3.4, 11.98)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(5.0, 1.55, 0.9)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.golem_crystal_dark.clone()),
                    Transform::from_xyz(side * 5.1, 5.75, 12.55)
                        .with_rotation(Quat::from_rotation_z(side * 0.24))
                        .with_scale(Vec3::new(6.2, 1.85, 2.0)),
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(pmat.golem_crystal_dark.clone()),
                    Transform::from_xyz(side * 5.8, -4.1, 11.65)
                        .with_rotation(Quat::from_rotation_z(-side * 0.18))
                        .with_scale(Vec3::new(3.2, 5.2, 2.2)),
                ));
            }
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(pmat.golem_crystal_dark.clone()),
                Transform::from_xyz(0.0, -4.2, 11.85).with_scale(Vec3::new(11.4, 5.2, 2.2)),
            ));
            head.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 7.6, 12.10).with_scale(Vec3::new(1.4, 6.4, 0.9)),
                NotShadowCaster,
            ));
            for side in [-1.0_f32, 1.0] {
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(side * 2.5, -2.35, 12.42)
                        .with_rotation(Quat::from_rotation_z(-side * 0.26))
                        .with_scale(Vec3::new(5.4, 0.95, 0.85)),
                    NotShadowCaster,
                ));
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(side * 2.5, -5.85, 12.36)
                        .with_rotation(Quat::from_rotation_z(side * 0.22))
                        .with_scale(Vec3::new(5.0, 0.80, 0.80)),
                    NotShadowCaster,
                ));
            }
            for vent in [-4.0_f32, -2.0, 0.0, 2.0, 4.0] {
                let vh = if vent.abs() < 0.5 { 3.4 } else { 2.6 };
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(vent, -4.15, 12.46).with_scale(Vec3::new(1.25, vh, 0.88)),
                    NotShadowCaster,
                ));
            }
            for shard in 0..5 {
                let t = -1.35 + 2.70 * (shard as f32 / 4.0);
                let (s, c) = ops::sin_cos(t);
                let is_center = shard == 2;
                head.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(if shard % 2 == 0 {
                        palette.primary.clone()
                    } else {
                        pmat.golem_crystal_dark.clone()
                    }),
                    Transform::from_xyz(15.6 * s, 4.2 + 14.8 * c, 1.8)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.38, 0.32, FRAC_PI_4))
                        .with_scale(Vec3::splat(if is_center { 4.8 } else { 3.9 })),
                ));
                head.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(15.6 * s, 4.2 + 14.8 * c, 4.2)
                        .with_scale(Vec3::splat(1.35)),
                    NotShadowCaster,
                ));
            }
        }
    }
}

fn spawn_sculpted_deity_arm_and_hand(
    rig: &mut ChildSpawnerCommands,
    art: &Art,
    pm: &PantheonMeshes,
    pmat: &PantheonMaterials,
    deity: usize,
    side: i8,
) {
    let sx = side as f32;
    let palette = &art.palettes[deity];
    let arch = deity % 8;

    let skin_mat = match arch {
        0 => art.villager_skin.clone(),
        1 => pmat.flora_skin.clone(),
        2 => palette.primary.clone(),
        3 => pmat.demon_crimson.clone(),
        4 => palette.primary.clone(),
        5 => art.marble_stone.clone(),
        6 => pmat.lunar_skin.clone(),
        _ => palette.primary.clone(),
    };
    let sleeve_mat = match arch {
        0 => pmat.royal_blue.clone(),
        1 => art.jade_leaf.clone(),
        3 => art.dark_obsidian.clone(),
        5 => pmat.blindfold_silk.clone(),
        6 => pmat.lunar_hair.clone(),
        _ => palette.shrine_inlay.clone(),
    };
    let claw_mat = if arch == 3 {
        art.dark_obsidian.clone()
    } else {
        skin_mat.clone()
    };

    rig.spawn((
        DeityHand { deity, side },
        Transform::from_xyz(sx * 16.5, -2.0, 20.8),
        Visibility::default(),
    ))
    .with_children(|hand| {
        hand.spawn((
            Mesh3d(pm.forearm.clone()),
            MeshMaterial3d(sleeve_mat),
            Transform::from_xyz(-sx * 1.4, 1.6, -6.8).with_rotation(Quat::from_euler(
                EulerRot::XYZ,
                1.36,
                0.0,
                sx * 0.22,
            )),
        ));
        hand.spawn((
            Mesh3d(art.cylinder.clone()),
            MeshMaterial3d(art.gold_metal.clone()),
            Transform::from_xyz(-sx * 0.3, 0.4, -1.6)
                .with_rotation(Quat::from_rotation_x(1.36))
                .with_scale(Vec3::new(3.05, 1.8, 2.75)),
        ));

        hand.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(skin_mat.clone()),
            Transform::from_xyz(0.0, 0.0, 1.8).with_scale(Vec3::new(6.2, 2.5, 5.6)),
        ));

        for (idx, fx) in [-2.15_f32, -0.72, 0.72, 2.15].into_iter().enumerate() {
            let f_len = if idx == 1 || idx == 2 { 3.6 } else { 3.1 };
            hand.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(skin_mat.clone()),
                Transform::from_xyz(fx, -0.45, 5.4)
                    .with_rotation(Quat::from_rotation_x(0.38))
                    .with_scale(Vec3::new(1.18, 1.15, f_len)),
            ));
            hand.spawn((
                Mesh3d(art.cone.clone()),
                MeshMaterial3d(claw_mat.clone()),
                Transform::from_xyz(fx, -1.85, 7.3)
                    .with_rotation(Quat::from_rotation_x(2.35))
                    .with_scale(Vec3::new(0.68, 2.4, 0.68)),
            ));
        }

        hand.spawn((
            Mesh3d(art.block.clone()),
            MeshMaterial3d(skin_mat),
            Transform::from_xyz(-sx * 3.5, -0.4, 2.6)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, -sx * 0.48, 0.35, sx * 0.38))
                .with_scale(Vec3::new(1.35, 1.25, 3.6)),
        ));

        hand.spawn((
            DeityHandBlessAura { deity },
            Transform::from_xyz(0.0, -1.4, 4.2),
            Visibility::Hidden,
        ))
        .with_children(|bless| {
            bless.spawn((
                Mesh3d(pm.palm_halo.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_rotation(Quat::from_rotation_x(0.32)).with_scale(Vec3::splat(1.06)),
                NotShadowCaster,
            ));
            bless.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.bless_spark_mat.clone()),
                Transform::from_xyz(0.0, -0.4, 0.8).with_scale(Vec3::new(2.4, 3.2, 2.4)),
                NotShadowCaster,
            ));
            for m in 0..6 {
                let a = m as f32 * TAU / 6.0;
                let (sa, ca) = ops::sin_cos(a);
                bless.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.bless_spark_mat.clone()),
                    Transform::from_xyz(5.6 * ca, -1.6, 5.6 * sa)
                        .with_scale(Vec3::new(1.25, 2.45, 1.25)),
                    NotShadowCaster,
                ));
            }
        });

        hand.spawn((
            DeityHandSmiteAura { deity },
            Transform::from_xyz(0.0, 0.6, 4.4),
            Visibility::Hidden,
        ))
        .with_children(|smite| {
            for shard in [-2_i32, -1, 0, 1, 2] {
                smite.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.smite_danger_mat.clone()),
                    Transform::from_xyz(
                        shard as f32 * 2.1,
                        1.6 + (2 - shard.abs()) as f32 * 0.55,
                        1.6,
                    )
                    .with_rotation(Quat::from_rotation_z(-shard as f32 * 0.42))
                    .with_scale(Vec3::new(0.76, 3.4, 0.76)),
                    NotShadowCaster,
                ));
            }
        });
    });
}

pub(crate) fn sync_deity_thrones(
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

pub(crate) fn sync_deity_heads(
    game: Res<Game<Archipelago>>,
    mut heads: Query<(&DeityHead, &mut Transform)>,
) {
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
        let yaw = ops::atan2(local_target.x, local_target.z).clamp(-0.38, 0.38);
        let pitch = ops::atan2(-local_target.y, horiz).clamp(0.12, 0.40);
        at.set_if_neq(
            Transform::from_xyz(0.0, 9.2, 8.8).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                pitch,
                0.0,
            )),
        );
    }
}

pub(crate) fn sync_deity_hands(
    game: Res<Game<Archipelago>>,
    mut hands: Query<(&DeityHand, &mut Transform)>,
) {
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
        let next = if smiting {
            let (tr_s, tr_c) = ops::sin_cos(tick as f32 * 1.85 + sx * 1.4);
            Transform::from_xyz(sx * 15.2 + 0.60 * tr_s, 3.6 + 0.50 * tr_c, 26.2)
                .with_rotation(Quat::from_euler(
                    EulerRot::XYZ,
                    0.76,
                    -sx * 0.28,
                    -sx * 0.38,
                ))
                .with_scale(Vec3::new(1.26, 1.28, 1.30))
        } else if blessing {
            let (sp_s, _) = ops::sin_cos(tick as f32 * 0.42 + sx);
            Transform::from_xyz(sx * 12.6, -4.2 + 0.55 * sp_s, 26.2)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.72, -sx * 0.22, sx * 0.16))
                .with_scale(Vec3::splat(1.22))
        } else {
            Transform::from_xyz(sx * 16.5, -2.0 + 0.5 * idle_s, 20.8).with_rotation(
                Quat::from_euler(EulerRot::XYZ, 0.24 + 0.05 * idle_c, -sx * 0.08, sx * 0.10),
            )
        };
        at.set_if_neq(next);
    }
}

pub(crate) fn sync_deity_bless_auras(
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

pub(crate) fn sync_deity_smite_auras(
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

pub(crate) fn sync_deity_mandalas(
    game: Res<Game<Archipelago>>,
    mut mandalas: Query<(&DeityMandala, &mut Transform, &mut Visibility)>,
) {
    let world = &game.world;
    let tick = world.tick;
    let top_deities = game.top(1, RING_COLORS.len());
    for (mandala, mut at, mut shown) in &mut mandalas {
        let d = mandala.0;
        let active = world.deities.get(d).is_some_and(|deity| {
            top_deities.contains(&d)
                || world.blessings.iter().any(|b| b.deity == d)
                || world.smites.iter().any(|s| s.deity == d)
                || deity.bless_cd > BLESS_COOLDOWN.saturating_sub(16)
                || deity.smite_cd > SMITE_COOLDOWN.saturating_sub(20)
        });
        if active {
            let spin = tick as f32 * 0.022 + d as f32 * 0.75;
            at.set_if_neq(
                Transform::from_xyz(0.0, 21.8, 0.8).with_rotation(Quat::from_rotation_z(spin)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

pub(crate) fn sync_deity_mana_gems(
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
            let s = 0.8 + 2.2 * ratio;
            Transform::from_xyz(0.0, -4.0, 26.8)
                .with_rotation(spin)
                .with_scale(Vec3::splat(s))
        } else {
            let slot_fill = ((ratio * 4.0) - gem.slot as f32).clamp(0.0, 1.0);
            let s = 0.5 + 1.95 * slot_fill;
            let ang = tick as f32 * 0.035 + gem.slot as f32 * FRAC_PI_2;
            let (sin_g, cos_g) = ops::sin_cos(ang);
            Transform::from_xyz(25.0 * cos_g, -5.8 + 1.6 * sin_g, 7.5 + 17.5 * sin_g)
                .with_rotation(spin)
                .with_scale(Vec3::splat(s))
        };
        at.set_if_neq(next);
    }
}
