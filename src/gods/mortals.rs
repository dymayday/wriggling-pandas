use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use crate::game::Game;
use crate::gods::archipelago::{
    Archipelago, FruitOrigin, MORTAL_RADIUS, MORTAL_SPEED, SMITE_RADIUS, Terrain, surface_y,
    terrain_at,
};
use crate::gods::draw::{Art, faceted, facing, ground};

#[derive(Component)]
pub(crate) struct MortalSprite(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalBody(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalContactShadow(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalCanalRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalBlessRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalBlessHalo(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalIdleArms(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalIdleArm {
    pub(crate) mortal: usize,
    pub(crate) side: f32,
}

#[derive(Component)]
pub(crate) struct MortalHead(pub(crate) usize);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MortalExprKind {
    Cheerful,
    Blessed,
    Panic,
}

#[derive(Component)]
pub(crate) struct MortalFaceExpr {
    pub(crate) mortal: usize,
    pub(crate) kind: MortalExprKind,
}

#[derive(Component)]
pub(crate) struct MortalBoot {
    pub(crate) mortal: usize,
    pub(crate) side: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MortalGarmentPart {
    Hood,
    Mantle,
    Skirt,
    Sash,
}

#[derive(Component)]
pub(crate) struct MortalAllegianceSash {
    pub(crate) mortal: usize,
    pub(crate) part: MortalGarmentPart,
}

#[derive(Component)]
pub(crate) struct MortalCargoGlint(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalCargo(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalCargoFruit {
    pub(crate) mortal: usize,
    pub(crate) idx: usize,
}

#[derive(Component)]
pub(crate) struct MortalCargoLeaf {
    pub(crate) mortal: usize,
}

#[derive(Component)]
pub(crate) struct MortalCargoRing(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalCargoPip {
    pub(crate) mortal: usize,
    pub(crate) slot: usize,
}

#[derive(Component)]
pub(crate) struct MortalDashRig(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalPanicBadge(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalStunRig(pub(crate) usize);

#[derive(Component)]
pub(crate) struct MortalDizzyStar(pub(crate) usize);

pub(crate) struct MortalMeshes {
    pub(crate) robe_lower: Handle<Mesh>,
    pub(crate) robe_hem_dark: Handle<Mesh>,
    pub(crate) robe_upper: Handle<Mesh>,
    pub(crate) capelet: Handle<Mesh>,
    pub(crate) cowl_collar: Handle<Mesh>,
    pub(crate) sash: Handle<Mesh>,
    pub(crate) shoulder_sash: Handle<Mesh>,
    pub(crate) canal_outer_ring: Handle<Mesh>,
    pub(crate) hood: Handle<Mesh>,
    pub(crate) sleeve: Handle<Mesh>,
    pub(crate) basket_body: Handle<Mesh>,
    pub(crate) basket_rim: Handle<Mesh>,
    pub(crate) basket_hoop: Handle<Mesh>,
    pub(crate) basket_handle: Handle<Mesh>,
    pub(crate) glossy_fruit: Handle<Mesh>,
    pub(crate) bless_halo: Handle<Mesh>,
    pub(crate) dash_streak: Handle<Mesh>,
    pub(crate) panic_bar: Handle<Mesh>,
}

pub(crate) struct MortalMaterials {
    pub(crate) robe_tones: [Handle<StandardMaterial>; 4],
    pub(crate) unblessed_trims: [Handle<StandardMaterial>; 3],
    pub(crate) harvester_cloaks: [Handle<StandardMaterial>; 3],
    pub(crate) harvester_scarves: [Handle<StandardMaterial>; 3],
    pub(crate) hem_chestnut: Handle<StandardMaterial>,
    pub(crate) sash_taupe: Handle<StandardMaterial>,
    pub(crate) blessed_gold_mantle: Handle<StandardMaterial>,
    pub(crate) chibi_face_skin: Handle<StandardMaterial>,
    pub(crate) hood_brim_ivory: Handle<StandardMaterial>,
    pub(crate) eye_espresso: Handle<StandardMaterial>,
    pub(crate) cheek_blush: Handle<StandardMaterial>,
    pub(crate) happy_mouth_coral: Handle<StandardMaterial>,
    pub(crate) cowl_slate: Handle<StandardMaterial>,
    pub(crate) eye_catchlight: Handle<StandardMaterial>,
    pub(crate) basket_rim_wood: Handle<StandardMaterial>,
    pub(crate) wild_fruit_sun: Handle<StandardMaterial>,
    pub(crate) dash_wind_mat: Handle<StandardMaterial>,
    pub(crate) panic_red_mat: Handle<StandardMaterial>,
    pub(crate) panic_white_mat: Handle<StandardMaterial>,
    pub(crate) angel_halo_mat: Handle<StandardMaterial>,
    pub(crate) angel_star_mat: Handle<StandardMaterial>,
    pub(crate) canal_foam_mat: Handle<StandardMaterial>,
}

pub(crate) fn init_mortal_meshes(meshes: &mut Assets<Mesh>) -> MortalMeshes {
    MortalMeshes {
        robe_lower: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 3.72,
                radius_bottom: 5.16,
                height: 3.75,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        robe_hem_dark: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 4.72,
                radius_bottom: 5.08,
                height: 0.72,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        robe_upper: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.75,
                radius_bottom: 4.02,
                height: 4.95,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        capelet: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.88,
                radius_bottom: 5.62,
                height: 4.35,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        cowl_collar: meshes.add(faceted(
            Torus::new(2.75, 3.58)
                .mesh()
                .minor_resolution(6)
                .major_resolution(16)
                .build(),
        )),
        sash: meshes.add(faceted(
            Cylinder::new(3.66, 1.28).mesh().resolution(12).build(),
        )),
        shoulder_sash: meshes.add(faceted(
            Torus::new(3.10, 3.96)
                .mesh()
                .minor_resolution(6)
                .major_resolution(18)
                .build(),
        )),
        canal_outer_ring: meshes.add(Annulus::new(8.2, 10.1)),
        hood: meshes.add(sculpted_pilgrim_hood_mesh()),
        sleeve: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 0.92,
                radius_bottom: 1.32,
                height: 3.8,
            }
            .mesh()
            .resolution(8)
            .build(),
        )),
        basket_body: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 3.55,
                radius_bottom: 2.32,
                height: 3.20,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        basket_rim: meshes.add(faceted(
            Torus::new(2.96, 3.78)
                .mesh()
                .minor_resolution(6)
                .major_resolution(16)
                .build(),
        )),
        basket_hoop: meshes.add(faceted(
            Torus::new(2.58, 3.16)
                .mesh()
                .minor_resolution(6)
                .major_resolution(16)
                .build(),
        )),
        basket_handle: meshes.add(faceted(
            Torus::new(0.68, 1.16)
                .mesh()
                .minor_resolution(6)
                .major_resolution(12)
                .build(),
        )),
        glossy_fruit: meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap()),
        bless_halo: meshes.add(faceted(
            Torus::new(3.45, 4.95)
                .mesh()
                .minor_resolution(8)
                .major_resolution(22)
                .build(),
        )),
        dash_streak: meshes.add(faceted(Cone::new(0.68, 6.8).mesh().resolution(6).build())),
        panic_bar: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 1.05,
                radius_bottom: 0.48,
                height: 4.4,
            }
            .mesh()
            .resolution(8)
            .build(),
        )),
    }
}

pub(crate) fn init_mortal_materials(materials: &mut Assets<StandardMaterial>) -> MortalMaterials {
    MortalMaterials {
        robe_tones: [
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(240, 226, 200),
                perceptual_roughness: 0.72,
                reflectance: 0.24,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(216, 196, 166),
                perceptual_roughness: 0.76,
                reflectance: 0.22,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(208, 210, 206),
                perceptual_roughness: 0.74,
                reflectance: 0.22,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(228, 202, 162),
                perceptual_roughness: 0.75,
                reflectance: 0.23,
                ..default()
            }),
        ],
        unblessed_trims: [
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(56, 82, 128),
                perceptual_roughness: 0.74,
                reflectance: 0.22,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(136, 62, 36),
                perceptual_roughness: 0.74,
                reflectance: 0.22,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(62, 112, 56),
                perceptual_roughness: 0.74,
                reflectance: 0.22,
                ..default()
            }),
        ],
        harvester_cloaks: [
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(24, 146, 64),
                perceptual_roughness: 0.56,
                reflectance: 0.34,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(214, 138, 22),
                perceptual_roughness: 0.56,
                reflectance: 0.34,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(188, 68, 34),
                perceptual_roughness: 0.58,
                reflectance: 0.32,
                ..default()
            }),
        ],
        harvester_scarves: [
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(228, 158, 26),
                perceptual_roughness: 0.52,
                reflectance: 0.36,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(26, 148, 66),
                perceptual_roughness: 0.54,
                reflectance: 0.34,
                ..default()
            }),
            materials.add(StandardMaterial {
                base_color: Color::srgb_u8(78, 154, 52),
                perceptual_roughness: 0.56,
                reflectance: 0.32,
                ..default()
            }),
        ],
        hem_chestnut: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(54, 28, 16),
            perceptual_roughness: 0.84,
            reflectance: 0.16,
            ..default()
        }),
        sash_taupe: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(108, 60, 32),
            perceptual_roughness: 0.76,
            reflectance: 0.20,
            ..default()
        }),
        blessed_gold_mantle: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(238, 154, 14),
            emissive: LinearRgba::rgb(0.45, 0.24, 0.02),
            perceptual_roughness: 0.36,
            reflectance: 0.48,
            ..default()
        }),
        chibi_face_skin: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(244, 166, 114),
            emissive: LinearRgba::rgb(0.08, 0.025, 0.008),
            perceptual_roughness: 0.90,
            reflectance: 0.04,
            ..default()
        }),
        hood_brim_ivory: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(254, 248, 236),
            emissive: LinearRgba::rgb(0.18, 0.16, 0.13),
            perceptual_roughness: 0.56,
            reflectance: 0.28,
            ..default()
        }),
        eye_espresso: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(8, 3, 2),
            unlit: true,
            ..default()
        }),
        cheek_blush: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(246, 82, 96),
            emissive: LinearRgba::rgb(0.32, 0.036, 0.052),
            perceptual_roughness: 0.80,
            reflectance: 0.06,
            ..default()
        }),
        happy_mouth_coral: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(224, 54, 58),
            emissive: LinearRgba::rgb(0.26, 0.04, 0.03),
            perceptual_roughness: 0.46,
            ..default()
        }),
        cowl_slate: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(52, 34, 28),
            perceptual_roughness: 0.84,
            reflectance: 0.16,
            ..default()
        }),
        eye_catchlight: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(0.85, 0.85, 0.85),
            unlit: true,
            ..default()
        }),
        basket_rim_wood: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(42, 18, 8),
            perceptual_roughness: 0.68,
            reflectance: 0.26,
            ..default()
        }),
        wild_fruit_sun: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(116, 222, 32),
            emissive: LinearRgba::BLACK,
            perceptual_roughness: 0.14,
            reflectance: 0.84,
            ..default()
        }),
        dash_wind_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(255, 246, 196, 196),
            emissive: LinearRgba::rgb(3.6, 2.8, 1.05),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        panic_red_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 22, 34),
            emissive: LinearRgba::rgb(9.6, 0.22, 0.28),
            ..default()
        }),
        panic_white_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(9.4, 8.8, 7.6),
            ..default()
        }),
        angel_halo_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 208, 36),
            emissive: LinearRgba::rgb(14.5, 9.4, 0.85),
            perceptual_roughness: 0.16,
            ..default()
        }),
        angel_star_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(21.0, 15.5, 3.2),
            ..default()
        }),
        canal_foam_mat: materials.add(StandardMaterial {
            base_color: Color::srgba_u8(248, 254, 255, 242),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            double_sided: true,
            cull_mode: None,
            ..default()
        }),
    }
}

pub(crate) fn sculpted_pilgrim_hood_mesh() -> Mesh {
    let segs = 12_u32;
    let slices: [(f32, f32, f32, f32); 6] = [
        (0.0, 3.85, 3.65, 0.0),
        (1.4, 4.05, 3.85, 0.12),
        (3.0, 3.80, 3.70, 0.30),
        (4.3, 2.85, 2.95, 0.68),
        (5.4, 1.65, 1.75, 1.15),
        (6.1, 0.72, 0.78, 1.55),
    ];

    let stride = segs + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let bot_center = 0_u32;
    positions.push([0.0, -0.22, 0.0]);

    for &(y, rx, rz, z_off) in &slices {
        for seg in 0..=segs {
            let theta = TAU * seg as f32 / segs as f32;
            let (sin_a, cos_a) = ops::sin_cos(theta);
            let cowl_flare = if y <= 3.2 && sin_a < 0.0 {
                0.28 * (-sin_a)
            } else {
                0.0
            };
            let x = (rx + cowl_flare * 0.5) * cos_a;
            let z = (rz + cowl_flare) * sin_a + z_off;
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
    positions.push([0.0, 6.65, 1.88]);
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

pub(crate) fn spawn_mortal_slot(commands: &mut Commands, art: &Art, slot: usize) {
    let env_art = art.env.as_ref().expect("environment art initialized");
    let mm = art.mortal_meshes.as_ref().expect("mortal meshes");
    let mmat = art.mortal_mats.as_ref().expect("mortal materials");
    let ma = art.miracles.as_ref().expect("miracle assets initialized");
    let robe_mat = mmat.robe_tones[slot % mmat.robe_tones.len()].clone();
    let base_trim_mat = mmat.unblessed_trims[slot % mmat.unblessed_trims.len()].clone();

    commands
        .spawn((
            MortalSprite(slot),
            Transform::default(),
            Visibility::default(),
        ))
        .with_children(|mortal| {
            mortal.spawn((
                MortalContactShadow(slot),
                Mesh3d(env_art.contact_shadow.clone()),
                MeshMaterial3d(env_art.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.06, -0.35).with_scale(Vec3::splat(10.5)),
                NotShadowCaster,
            ));
            mortal
                .spawn((
                    MortalCanalRing(slot),
                    Mesh3d(art.mortal_canal_ring.clone()),
                    MeshMaterial3d(mmat.canal_foam_mat.clone()),
                    Transform::from_xyz(0.0, 0.24, 0.0)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .with_children(|splash| {
                    splash.spawn((
                        Mesh3d(mm.canal_outer_ring.clone()),
                        MeshMaterial3d(art.canal_ripple_mat.clone()),
                        Transform::from_xyz(0.0, 0.0, -0.03),
                        NotShadowCaster,
                    ));
                    for k in 0..6 {
                        let ang = k as f32 * TAU / 6.0 + 0.25;
                        let (s, c) = ops::sin_cos(ang);
                        splash.spawn((
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(mmat.canal_foam_mat.clone()),
                            Transform::from_xyz(6.3 * c, 6.3 * s, 0.42)
                                .with_scale(Vec3::new(0.85, 0.85, 0.55)),
                            NotShadowCaster,
                        ));
                    }
                });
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
                    MortalBlessHalo(slot),
                    Mesh3d(mm.bless_halo.clone()),
                    MeshMaterial3d(mmat.angel_halo_mat.clone()),
                    Transform::from_xyz(0.0, 17.5, 0.0),
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .with_children(|halo| {
                    for &(sx, sy, sz, sc) in &[
                        (-5.8_f32, 1.35_f32, 0.0_f32, 1.68_f32),
                        (5.8, 1.35, 0.0, 1.68),
                        (0.0, 3.35, -0.55, 1.95),
                    ] {
                        halo.spawn((
                            Mesh3d(ma.bless_star4_mesh.clone()),
                            MeshMaterial3d(mmat.angel_halo_mat.clone()),
                            Transform::from_xyz(sx, sy, sz).with_scale(Vec3::new(
                                sc,
                                sc * 1.12,
                                sc * 0.85,
                            )),
                            NotShadowCaster,
                        ))
                        .with_children(|star| {
                            star.spawn((
                                Mesh3d(ma.bless_star4_mesh.clone()),
                                MeshMaterial3d(mmat.angel_star_mat.clone()),
                                Transform::from_scale(Vec3::new(0.45, 0.45, 1.35)),
                                NotShadowCaster,
                            ));
                        });
                    }
                });

            mortal
                .spawn((
                    MortalDashRig(slot),
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .with_children(|dash| {
                    for &(dx, dy, dz, len_s) in &[
                        (-2.4_f32, 3.8_f32, 6.2_f32, 1.05_f32),
                        (2.4, 3.8, 6.2, 1.05),
                        (0.0, 7.2, 7.0, 1.20),
                    ] {
                        dash.spawn((
                            Mesh3d(mm.dash_streak.clone()),
                            MeshMaterial3d(mmat.dash_wind_mat.clone()),
                            Transform::from_xyz(dx, dy, dz)
                                .with_rotation(Quat::from_rotation_x(FRAC_PI_2 - 0.14))
                                .with_scale(Vec3::new(0.85, len_s, 0.55)),
                            NotShadowCaster,
                        ));
                    }
                    for side in [-1.0_f32, 1.0] {
                        dash.spawn((
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(mmat.dash_wind_mat.clone()),
                            Transform::from_xyz(side * 1.8, 1.1, 5.2)
                                .with_scale(Vec3::new(1.35, 0.95, 1.65)),
                            NotShadowCaster,
                        ));
                    }
                });

            mortal
                .spawn((
                    MortalPanicBadge(slot),
                    Transform::from_xyz(0.0, 18.4, 0.0),
                    Visibility::Hidden,
                ))
                .with_children(|panic| {
                    panic.spawn((
                        Mesh3d(mm.panic_bar.clone()),
                        MeshMaterial3d(mmat.panic_red_mat.clone()),
                        Transform::from_xyz(0.0, 2.1, 0.0),
                        NotShadowCaster,
                    ));
                    panic.spawn((
                        Mesh3d(mm.panic_bar.clone()),
                        MeshMaterial3d(mmat.panic_white_mat.clone()),
                        Transform::from_xyz(0.0, 2.2, 0.0).with_scale(Vec3::new(0.55, 0.82, 0.55)),
                        NotShadowCaster,
                    ));
                    panic.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(mmat.panic_red_mat.clone()),
                        Transform::from_xyz(0.0, -1.25, 0.0).with_scale(Vec3::splat(0.98)),
                        NotShadowCaster,
                    ));
                    panic.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(mmat.panic_white_mat.clone()),
                        Transform::from_xyz(0.0, -1.25, 0.0).with_scale(Vec3::splat(0.64)),
                        NotShadowCaster,
                    ));
                });

            mortal
                .spawn((
                    MortalStunRig(slot),
                    Transform::from_xyz(0.0, 16.4, 0.0),
                    Visibility::Hidden,
                ))
                .with_children(|stun| {
                    for star in 0..3 {
                        stun.spawn((
                            MortalDizzyStar(star),
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.stun_star_mat.clone()),
                            Transform::from_scale(Vec3::splat(1.35)),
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
                            MortalBoot { mortal: slot, side },
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.villager_boot.clone()),
                            Transform::from_xyz(side * 1.65, 0.72, -0.35)
                                .with_scale(Vec3::new(1.65, 1.45, 2.55)),
                        ));
                    }

                    body.spawn((
                        Mesh3d(mm.robe_hem_dark.clone()),
                        MeshMaterial3d(mmat.hem_chestnut.clone()),
                        Transform::from_xyz(0.0, 1.12, 0.0),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Skirt,
                        },
                        Mesh3d(mm.robe_lower.clone()),
                        MeshMaterial3d(base_trim_mat.clone()),
                        Transform::from_xyz(0.0, 3.00, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(mm.robe_upper.clone()),
                        MeshMaterial3d(robe_mat.clone()),
                        Transform::from_xyz(0.0, 6.05, 0.0),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Sash,
                        },
                        Mesh3d(mm.sash.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 5.05, 0.0),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Sash,
                        },
                        Mesh3d(mm.shoulder_sash.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 6.85, -0.1)
                            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.20, 0.0, 0.62))
                            .with_scale(Vec3::new(1.04, 1.38, 1.08)),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Sash,
                        },
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 3.25, -4.15)
                            .with_rotation(Quat::from_rotation_x(-0.18))
                            .with_scale(Vec3::new(2.35, 3.15, 0.44)),
                    ));
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 5.05, -3.82)
                            .with_scale(Vec3::new(1.48, 1.36, 0.54)),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Mantle,
                        },
                        Mesh3d(mm.capelet.clone()),
                        MeshMaterial3d(base_trim_mat.clone()),
                        Transform::from_xyz(0.0, 7.30, 0.12),
                    ));
                    body.spawn((
                        MortalAllegianceSash {
                            mortal: slot,
                            part: MortalGarmentPart::Mantle,
                        },
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(base_trim_mat.clone()),
                        Transform::from_xyz(0.0, 5.05, 4.35)
                            .with_rotation(Quat::from_rotation_x(0.24))
                            .with_scale(Vec3::new(5.85, 6.15, 0.68)),
                    ));
                    body.spawn((
                        Mesh3d(mm.cowl_collar.clone()),
                        MeshMaterial3d(mmat.cowl_slate.clone()),
                        Transform::from_xyz(0.0, 9.05, 0.12),
                    ));

                    body.spawn((
                        MortalHead(slot),
                        Transform::from_xyz(0.0, 9.12, 0.0)
                            .with_rotation(Quat::from_rotation_x(0.15)),
                        Visibility::default(),
                    ))
                    .with_children(|head| {
                        head.spawn((
                            MortalAllegianceSash {
                                mortal: slot,
                                part: MortalGarmentPart::Hood,
                            },
                            Mesh3d(mm.hood.clone()),
                            MeshMaterial3d(robe_mat.clone()),
                            Transform::from_xyz(0.0, -0.05, 0.68)
                                .with_scale(Vec3::new(1.14, 1.06, 1.04)),
                        ));
                        head.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(mmat.hood_brim_ivory.clone()),
                            Transform::from_xyz(0.0, 3.68, -3.48)
                                .with_rotation(Quat::from_rotation_x(0.10))
                                .with_scale(Vec3::new(4.92, 0.68, 1.24)),
                        ));
                        head.spawn((
                            MortalAllegianceSash {
                                mortal: slot,
                                part: MortalGarmentPart::Mantle,
                            },
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(base_trim_mat),
                            Transform::from_xyz(0.0, 4.10, -3.32)
                                .with_scale(Vec3::new(5.16, 0.40, 1.12)),
                        ));
                        for side in [-1.0_f32, 1.0] {
                            head.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.hood_brim_ivory.clone()),
                                Transform::from_xyz(side * 2.40, 1.72, -3.40)
                                    .with_rotation(Quat::from_rotation_z(side * 0.07))
                                    .with_scale(Vec3::new(0.64, 3.62, 1.22)),
                            ));
                            head.spawn((
                                Mesh3d(art.ico1.clone()),
                                MeshMaterial3d(mmat.chibi_face_skin.clone()),
                                Transform::from_xyz(side * 1.38, 1.36, -3.18)
                                    .with_scale(Vec3::new(0.92, 0.96, 0.84)),
                            ));
                        }
                        head.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(mmat.chibi_face_skin.clone()),
                            Transform::from_xyz(0.0, 1.72, -2.96)
                                .with_scale(Vec3::new(4.26, 3.52, 2.04)),
                        ));

                        for side in [-1.0_f32, 1.0] {
                            head.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.eye_espresso.clone()),
                                Transform::from_xyz(side * 1.18, 2.02, -4.08)
                                    .with_scale(Vec3::new(1.25, 1.56, 0.26)),
                                NotShadowCaster,
                            ));
                            head.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.eye_catchlight.clone()),
                                Transform::from_xyz(side * 1.38, 2.38, -4.22)
                                    .with_scale(Vec3::new(0.30, 0.30, 0.14)),
                                NotShadowCaster,
                            ));
                            head.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.cheek_blush.clone()),
                                Transform::from_xyz(side * 1.48, 0.95, -4.06)
                                    .with_scale(Vec3::new(1.20, 0.70, 0.24)),
                                NotShadowCaster,
                            ));
                        }

                        head.spawn((
                            MortalFaceExpr {
                                mortal: slot,
                                kind: MortalExprKind::Cheerful,
                            },
                            Transform::default(),
                            Visibility::Inherited,
                        ))
                        .with_children(|expr| {
                            expr.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.eye_espresso.clone()),
                                Transform::from_xyz(0.0, 0.70, -4.08)
                                    .with_scale(Vec3::new(1.14, 0.42, 0.24)),
                                NotShadowCaster,
                            ));
                            for side in [-1.0_f32, 1.0] {
                                expr.spawn((
                                    Mesh3d(art.block.clone()),
                                    MeshMaterial3d(mmat.eye_espresso.clone()),
                                    Transform::from_xyz(side * 0.68, 0.88, -4.08)
                                        .with_rotation(Quat::from_rotation_z(-side * 0.48))
                                        .with_scale(Vec3::new(0.58, 0.38, 0.24)),
                                    NotShadowCaster,
                                ));
                                expr.spawn((
                                    Mesh3d(art.block.clone()),
                                    MeshMaterial3d(mmat.hem_chestnut.clone()),
                                    Transform::from_xyz(side * 1.18, 3.06, -4.08)
                                        .with_rotation(Quat::from_rotation_z(-side * 0.10))
                                        .with_scale(Vec3::new(1.06, 0.28, 0.22)),
                                    NotShadowCaster,
                                ));
                            }
                        });

                        head.spawn((
                            MortalFaceExpr {
                                mortal: slot,
                                kind: MortalExprKind::Blessed,
                            },
                            Transform::default(),
                            Visibility::Hidden,
                        ))
                        .with_children(|expr| {
                            expr.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.eye_espresso.clone()),
                                Transform::from_xyz(0.0, 0.90, -4.08)
                                    .with_scale(Vec3::new(1.48, 0.40, 0.24)),
                                NotShadowCaster,
                            ));
                            expr.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.happy_mouth_coral.clone()),
                                Transform::from_xyz(0.0, 0.62, -4.07)
                                    .with_scale(Vec3::new(1.24, 0.56, 0.22)),
                                NotShadowCaster,
                            ));
                            for side in [-1.0_f32, 1.0] {
                                expr.spawn((
                                    Mesh3d(art.block.clone()),
                                    MeshMaterial3d(mmat.eye_espresso.clone()),
                                    Transform::from_xyz(side * 0.80, 1.04, -4.08)
                                        .with_rotation(Quat::from_rotation_z(-side * 0.48))
                                        .with_scale(Vec3::new(0.58, 0.36, 0.24)),
                                    NotShadowCaster,
                                ));
                                expr.spawn((
                                    Mesh3d(art.block.clone()),
                                    MeshMaterial3d(mmat.hem_chestnut.clone()),
                                    Transform::from_xyz(side * 1.18, 3.10, -4.08)
                                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                                        .with_scale(Vec3::new(1.10, 0.30, 0.22)),
                                    NotShadowCaster,
                                ));
                            }
                        });

                        head.spawn((
                            MortalFaceExpr {
                                mortal: slot,
                                kind: MortalExprKind::Panic,
                            },
                            Transform::default(),
                            Visibility::Hidden,
                        ))
                        .with_children(|expr| {
                            expr.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.eye_espresso.clone()),
                                Transform::from_xyz(0.0, 0.72, -4.08)
                                    .with_scale(Vec3::new(0.92, 1.06, 0.24)),
                                NotShadowCaster,
                            ));
                            expr.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.happy_mouth_coral.clone()),
                                Transform::from_xyz(0.0, 0.68, -4.14)
                                    .with_scale(Vec3::new(0.48, 0.52, 0.16)),
                                NotShadowCaster,
                            ));
                            for side in [-1.0_f32, 1.0] {
                                expr.spawn((
                                    Mesh3d(art.block.clone()),
                                    MeshMaterial3d(mmat.eye_espresso.clone()),
                                    Transform::from_xyz(side * 1.16, 3.10, -4.08)
                                        .with_rotation(Quat::from_rotation_z(-side * 0.34))
                                        .with_scale(Vec3::new(1.12, 0.32, 0.22)),
                                    NotShadowCaster,
                                ));
                            }
                        });
                    });

                    body.spawn((
                        MortalIdleArms(slot),
                        Transform::default(),
                        Visibility::Inherited,
                    ))
                    .with_children(|arms| {
                        for side in [-1.0_f32, 1.0] {
                            arms.spawn((
                                MortalIdleArm { mortal: slot, side },
                                Transform::from_xyz(side * 3.55, 7.65, -0.25),
                                Visibility::default(),
                            ))
                            .with_children(|arm| {
                                arm.spawn((
                                    Mesh3d(mm.sleeve.clone()),
                                    MeshMaterial3d(robe_mat.clone()),
                                    Transform::from_xyz(side * 0.15, -1.35, -0.20).with_rotation(
                                        Quat::from_euler(EulerRot::XYZ, -0.22, 0.0, side * 0.24),
                                    ),
                                ));
                                arm.spawn((
                                    Mesh3d(art.ico1.clone()),
                                    MeshMaterial3d(mmat.chibi_face_skin.clone()),
                                    Transform::from_xyz(side * 0.62, -3.25, -0.68)
                                        .with_scale(Vec3::splat(0.90)),
                                ));
                            });
                        }
                    });

                    body.spawn((
                        MortalCargo(slot),
                        Transform::from_xyz(0.0, 5.15, -4.65),
                        Visibility::Hidden,
                    ))
                    .with_children(|cargo| {
                        for side in [-1.0_f32, 1.0] {
                            cargo.spawn((
                                Mesh3d(mm.sleeve.clone()),
                                MeshMaterial3d(robe_mat.clone()),
                                Transform::from_xyz(side * 3.15, 1.45, 2.35).with_rotation(
                                    Quat::from_euler(EulerRot::XYZ, -1.22, 0.0, -side * 0.16),
                                ),
                            ));
                            cargo.spawn((
                                Mesh3d(art.ico1.clone()),
                                MeshMaterial3d(mmat.chibi_face_skin.clone()),
                                Transform::from_xyz(side * 3.42, 1.35, 0.25)
                                    .with_scale(Vec3::splat(0.92)),
                            ));
                            cargo.spawn((
                                Mesh3d(mm.basket_handle.clone()),
                                MeshMaterial3d(mmat.basket_rim_wood.clone()),
                                Transform::from_xyz(side * 3.48, 1.78, 0.0).with_rotation(
                                    Quat::from_euler(EulerRot::XYZ, FRAC_PI_2, 0.0, -side * 0.32),
                                ),
                            ));
                        }

                        cargo.spawn((
                            Mesh3d(mm.basket_body.clone()),
                            MeshMaterial3d(art.woven_basket.clone()),
                            Transform::default(),
                        ));
                        cargo.spawn((
                            Mesh3d(mm.basket_rim.clone()),
                            MeshMaterial3d(mmat.basket_rim_wood.clone()),
                            Transform::from_xyz(0.0, 1.62, 0.0),
                        ));
                        cargo.spawn((
                            Mesh3d(mm.basket_hoop.clone()),
                            MeshMaterial3d(mmat.basket_rim_wood.clone()),
                            Transform::from_xyz(0.0, 0.12, 0.0),
                        ));
                        for rib in 0..6 {
                            let ang = rib as f32 * TAU / 6.0 + 0.26;
                            let (sr, cr) = ops::sin_cos(ang);
                            cargo.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.basket_rim_wood.clone()),
                                Transform::from_xyz(2.96 * cr, 0.0, 2.96 * sr)
                                    .with_rotation(
                                        Quat::from_rotation_y(-ang) * Quat::from_rotation_z(-0.34),
                                    )
                                    .with_scale(Vec3::new(0.42, 3.12, 0.48)),
                            ));
                        }

                        let fruit_offsets: [(Vec3, f32); 3] = [
                            (Vec3::new(0.0, 2.08, -0.78), 1.44),
                            (Vec3::new(-1.28, 1.94, 0.68), 1.36),
                            (Vec3::new(1.28, 1.94, 0.68), 1.36),
                        ];
                        for (idx, (f_pos, f_rad)) in fruit_offsets.into_iter().enumerate() {
                            cargo.spawn((
                                MortalCargoFruit { mortal: slot, idx },
                                Mesh3d(mm.glossy_fruit.clone()),
                                MeshMaterial3d(art.wild_fruit.clone()),
                                Transform::from_translation(f_pos).with_scale(Vec3::new(
                                    f_rad,
                                    f_rad * 0.94,
                                    f_rad,
                                )),
                            ));
                        }
                        cargo.spawn((
                            MortalCargoGlint(slot),
                            Mesh3d(ma.bless_star4_mesh.clone()),
                            MeshMaterial3d(mmat.angel_star_mat.clone()),
                            Transform::from_xyz(0.0, 3.68, -0.25)
                                .with_scale(Vec3::new(0.88, 0.98, 0.72)),
                            Visibility::Hidden,
                            NotShadowCaster,
                        ));
                        cargo.spawn((
                            MortalCargoLeaf { mortal: slot },
                            Mesh3d(art.cone.clone()),
                            MeshMaterial3d(art.jade_leaf.clone()),
                            Transform::from_xyz(0.48, 3.22, -0.18)
                                .with_rotation(Quat::from_rotation_z(-0.58))
                                .with_scale(Vec3::new(0.68, 1.45, 0.52)),
                        ));

                        cargo
                            .spawn((
                                MortalCargoRing(slot),
                                Mesh3d(art.mortal_cargo_ring.clone()),
                                MeshMaterial3d(art.gold_unlit.clone()),
                                Transform::from_xyz(0.0, 1.58, 0.0)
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
                                        Transform::from_xyz(4.25 * c, 4.25 * s, 0.0)
                                            .with_scale(Vec3::splat(0.60)),
                                        Visibility::Hidden,
                                        NotShadowCaster,
                                    ));
                                }
                            });
                    });
                });
        });
}

pub(crate) fn sync_mortal_roots(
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

type MortalBodyOnly = (
    Without<MortalBoot>,
    Without<MortalHead>,
    Without<MortalIdleArm>,
);
type MortalBootOnly = (
    Without<MortalBody>,
    Without<MortalHead>,
    Without<MortalIdleArm>,
);
type MortalHeadOnly = (
    Without<MortalBody>,
    Without<MortalBoot>,
    Without<MortalIdleArm>,
);
type MortalArmOnly = (
    Without<MortalBody>,
    Without<MortalBoot>,
    Without<MortalHead>,
);

pub(crate) fn sync_mortal_bodies(
    game: Res<Game<Archipelago>>,
    mut bodies: Query<(&MortalBody, &mut Transform), MortalBodyOnly>,
    mut boots: Query<(&MortalBoot, &mut Transform), MortalBootOnly>,
    mut heads: Query<(&MortalHead, &mut Transform), MortalHeadOnly>,
    mut arms: Query<(&MortalIdleArm, &mut Transform), MortalArmOnly>,
) {
    let world = &game.world;
    let tick = world.tick;
    for (body, mut at) in &mut bodies {
        let Some(m) = world.mortals.get(body.0) else {
            continue;
        };
        let (sin_p, cos_p) = ops::sin_cos(tick as f32 * 0.42 + body.0 as f32 * 1.618);
        let amp = if m.stun_ticks > 0 {
            0.0
        } else {
            (m.speed / MORTAL_SPEED).clamp(0.0, 1.45)
        };
        let blessed = m.blessed_ticks > 0;
        let hop = sin_p.abs() * (if blessed { 1.72 } else { 1.48 }) * amp
            + if blessed && m.stun_ticks == 0 {
                0.36
            } else {
                0.0
            };
        let roll = cos_p * 0.135 * amp;
        let yaw_twist = sin_p * 0.095 * amp;
        let squash = 1.0 + 0.042 * (sin_p.abs() - 0.5) * amp;
        let next = if m.stun_ticks > 0 {
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 0.58, 0.0, 0.30))
        } else if m.dash_ticks > 0 {
            Transform::from_xyz(0.0, hop * 1.15, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, -0.62, yaw_twist, roll))
                .with_scale(Vec3::new(0.90, 0.92, 1.22))
        } else {
            let base_lean = if m.carrying.is_some() {
                -0.15
            } else if blessed {
                -0.11
            } else {
                -0.21
            };
            let lean = base_lean * amp + if blessed { 0.05 } else { 0.0 };
            Transform::from_xyz(0.0, hop, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw_twist, lean, roll))
                .with_scale(Vec3::new(1.0 / squash.sqrt(), squash, 1.0 / squash.sqrt()))
        };
        at.set_if_neq(next);
    }

    for (boot, mut at) in &mut boots {
        let Some(m) = world.mortals.get(boot.mortal) else {
            continue;
        };
        let (sin_p, _) = ops::sin_cos(tick as f32 * 0.42 + boot.mortal as f32 * 1.618);
        let amp = if m.stun_ticks > 0 {
            0.0
        } else {
            (m.speed / MORTAL_SPEED).clamp(0.0, 1.5)
        };
        let stride = boot.side * sin_p * amp;
        let z_off = -0.35 - 1.35 * stride;
        let y_off = 0.72 + 0.55 * stride.max(0.0);
        let pitch = -0.38 * stride;
        at.set_if_neq(
            Transform::from_xyz(boot.side * 1.65, y_off, z_off)
                .with_rotation(Quat::from_rotation_x(pitch))
                .with_scale(Vec3::new(1.65, 1.45, 2.55)),
        );
    }

    for (head, mut at) in &mut heads {
        let Some(m) = world.mortals.get(head.0) else {
            continue;
        };
        let (sin_p, cos_p) = ops::sin_cos(tick as f32 * 0.42 + head.0 as f32 * 1.618);
        let in_smite = m.stun_ticks == 0
            && world.smites.iter().any(|s| {
                s.telegraph_left > 0 && s.pos.distance(m.pos) <= SMITE_RADIUS + MORTAL_RADIUS
            });
        let next = if m.stun_ticks > 0 {
            Transform::from_xyz(0.0, 9.12, 0.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                0.18 * sin_p,
                -0.10,
                0.14,
            ))
        } else if in_smite {
            let (jit_s, jit_c) = ops::sin_cos(tick as f32 * 1.25 + head.0 as f32 * 2.1);
            Transform::from_xyz(0.0, 9.18, 0.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                0.24 * jit_s,
                0.22 + 0.06 * jit_c,
                0.10 * jit_c,
            ))
        } else {
            let amp = (m.speed / MORTAL_SPEED).clamp(0.0, 1.45);
            let look_yaw = 0.16 * cos_p * amp + 0.08 * ((head.0 % 3) as f32 - 1.0);
            let sun_tilt = if m.dash_ticks > 0 {
                0.38
            } else if m.blessed_ticks > 0 {
                0.22 + 0.04 * sin_p.abs()
            } else {
                0.16 + 0.05 * amp
            };
            Transform::from_xyz(0.0, 9.12, 0.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                look_yaw,
                sun_tilt,
                -0.06 * cos_p * amp,
            ))
        };
        at.set_if_neq(next);
    }

    for (arm, mut at) in &mut arms {
        let Some(m) = world.mortals.get(arm.mortal) else {
            continue;
        };
        let (sin_p, cos_p) = ops::sin_cos(tick as f32 * 0.42 + arm.mortal as f32 * 1.618);
        let in_smite = m.stun_ticks == 0
            && world.smites.iter().any(|s| {
                s.telegraph_left > 0 && s.pos.distance(m.pos) <= SMITE_RADIUS + MORTAL_RADIUS
            });
        let rot = if m.stun_ticks > 0 {
            Quat::from_euler(EulerRot::XYZ, 0.35, 0.0, arm.side * 0.48)
        } else if in_smite {
            let wave = ops::sin_cos(tick as f32 * 1.35 + arm.side * 1.2).0;
            Quat::from_euler(EulerRot::XYZ, 2.35 + 0.32 * wave, 0.0, arm.side * 0.45)
        } else if m.blessed_ticks > 0 && m.dash_ticks == 0 {
            let cheer = 0.24 * sin_p * arm.side + 0.14 * cos_p;
            Quat::from_euler(EulerRot::XYZ, 2.05 + cheer, 0.0, arm.side * 0.42)
        } else if m.dash_ticks > 0 {
            Quat::from_euler(EulerRot::XYZ, -0.88, 0.0, arm.side * 0.34)
        } else {
            let amp = (m.speed / MORTAL_SPEED).clamp(0.0, 1.45);
            let swing = -arm.side * sin_p * 0.72 * amp;
            Quat::from_euler(EulerRot::XYZ, swing, 0.0, arm.side * (0.14 + 0.08 * amp))
        };
        at.set_if_neq(Transform::from_xyz(arm.side * 3.55, 7.65, -0.25).with_rotation(rot));
    }
}

pub(crate) fn sync_mortal_contact_shadows(
    game: Res<Game<Archipelago>>,
    mut shadows: Query<(&MortalContactShadow, &mut Visibility)>,
) {
    let world = &game.world;
    let d_count = world.deities.len();
    for (shadow, mut shown) in &mut shadows {
        let on_land = world
            .mortals
            .get(shadow.0)
            .is_some_and(|m| terrain_at(m.pos, d_count) != Terrain::Canal);
        shown.set_if_neq(if on_land {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub(crate) fn sync_mortal_canal_rings(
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

pub(crate) fn sync_mortal_bless_rings(
    game: Res<Game<Archipelago>>,
    mut rings: Query<(&MortalBlessRing, &mut Visibility), Without<MortalBlessHalo>>,
    mut halos: Query<(&MortalBlessHalo, &mut Transform, &mut Visibility), Without<MortalBlessRing>>,
) {
    let world = &game.world;
    let tick = world.tick;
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
    for (halo, mut at, mut shown) in &mut halos {
        let blessed = world
            .mortals
            .get(halo.0)
            .is_some_and(|m| m.blessed_ticks > 0);
        if blessed {
            let (bob_s, _) = ops::sin_cos(tick as f32 * 0.16 + halo.0 as f32 * 0.9);
            let spin = tick as f32 * 0.045 + halo.0 as f32 * 0.7;
            at.set_if_neq(
                Transform::from_xyz(0.0, 17.5 + 0.55 * bob_s, 0.0)
                    .with_rotation(Quat::from_rotation_y(spin) * Quat::from_rotation_x(0.16)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

type MortalExprFilter = (Without<MortalDashRig>, Without<MortalPanicBadge>);

pub(crate) fn sync_mortal_dash_and_panic(
    game: Res<Game<Archipelago>>,
    mut dashes: Query<(&MortalDashRig, &mut Transform, &mut Visibility), Without<MortalPanicBadge>>,
    mut panics: Query<(&MortalPanicBadge, &mut Transform, &mut Visibility), Without<MortalDashRig>>,
    mut exprs: Query<(&MortalFaceExpr, &mut Visibility), MortalExprFilter>,
) {
    let world = &game.world;
    let tick = world.tick;

    for (dash, mut at, mut shown) in &mut dashes {
        let active = world.mortals.get(dash.0).is_some_and(|m| m.dash_ticks > 0);
        if active {
            let (flutter_s, _) = ops::sin_cos(tick as f32 * 0.85 + dash.0 as f32);
            at.set_if_neq(Transform::from_scale(Vec3::new(
                1.0,
                1.0,
                1.0 + 0.14 * flutter_s,
            )));
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }

    for (panic, mut at, mut shown) in &mut panics {
        let threatened = world.mortals.get(panic.0).and_then(|m| {
            if m.stun_ticks > 0 {
                return None;
            }
            let in_smite = world.smites.iter().any(|s| {
                s.telegraph_left > 0 && s.pos.distance(m.pos) <= SMITE_RADIUS + MORTAL_RADIUS
            });
            in_smite.then_some(m.heading)
        });
        match threatened {
            Some(heading) => {
                let (jit_s, _) = ops::sin_cos(tick as f32 * 0.65 + panic.0 as f32 * 1.3);
                at.set_if_neq(
                    Transform::from_xyz(0.0, 18.4 + 0.65 * jit_s.abs(), 0.0)
                        .with_rotation(Quat::from_rotation_y(heading)),
                );
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }

    for (expr, mut shown) in &mut exprs {
        let active_kind = match world.mortals.get(expr.mortal) {
            Some(m) => {
                let in_smite = m.stun_ticks > 0
                    || world.smites.iter().any(|s| {
                        s.telegraph_left > 0
                            && s.pos.distance(m.pos) <= SMITE_RADIUS + MORTAL_RADIUS
                    });
                if in_smite {
                    MortalExprKind::Panic
                } else if m.blessed_ticks > 0 {
                    MortalExprKind::Blessed
                } else {
                    MortalExprKind::Cheerful
                }
            }
            None => MortalExprKind::Cheerful,
        };
        shown.set_if_neq(if expr.kind == active_kind {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub(crate) fn sync_mortal_cargo_roots(
    game: Res<Game<Archipelago>>,
    mut cargos: Query<(&MortalCargo, &mut Visibility), Without<MortalIdleArms>>,
    mut idle_arms: Query<(&MortalIdleArms, &mut Visibility), Without<MortalCargo>>,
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
    for (arms, mut shown) in &mut idle_arms {
        let empty = world
            .mortals
            .get(arms.0)
            .is_some_and(|m| m.carrying.is_none());
        shown.set_if_neq(if empty {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub(crate) fn sync_mortal_cargo_fruits(
    game: Res<Game<Archipelago>>,
    art: Res<Art>,
    mut fruits: Query<(
        &MortalCargoFruit,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
    mut sashes: Query<
        (&MortalAllegianceSash, &mut MeshMaterial3d<StandardMaterial>),
        Without<MortalCargoFruit>,
    >,
    mut leaves: Query<(&MortalCargoLeaf, &mut Visibility), Without<MortalCargoGlint>>,
    mut glints: Query<(&MortalCargoGlint, &mut Visibility), Without<MortalCargoLeaf>>,
) {
    let world = &game.world;
    let base_offsets: [(Vec3, f32); 3] = [
        (Vec3::new(0.0, 2.08, -0.78), 1.44),
        (Vec3::new(-1.28, 1.94, 0.68), 1.36),
        (Vec3::new(1.28, 1.94, 0.68), 1.36),
    ];

    for (fruit, mut at, mut mat) in &mut fruits {
        let Some(m) = world.mortals.get(fruit.mortal) else {
            continue;
        };
        let (base_pos, base_r) = base_offsets[fruit.idx % 3];
        match m.carrying {
            Some(FruitOrigin::Wild) => {
                at.set_if_neq(Transform::from_translation(base_pos).with_scale(Vec3::new(
                    base_r,
                    base_r * 0.94,
                    base_r,
                )));
                let target = if fruit.idx == 1 {
                    art.mortal_mats
                        .as_ref()
                        .map_or(&art.wild_fruit, |mm| &mm.wild_fruit_sun)
                } else {
                    &art.wild_fruit
                };
                if mat.0 != *target {
                    mat.0 = target.clone();
                }
            }
            Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => {
                let r = base_r * 1.04;
                at.set_if_neq(
                    Transform::from_translation(base_pos + Vec3::Y * 0.08).with_scale(Vec3::new(
                        r,
                        r * 0.96,
                        r,
                    )),
                );
                let jewel = &art.palettes[d].blessed_fruit;
                if mat.0 != *jewel {
                    mat.0 = jewel.clone();
                }
            }
            _ => {}
        }
    }

    if let Some(mmat) = art.mortal_mats.as_ref() {
        for (sash, mut mat) in &mut sashes {
            let Some(m) = world.mortals.get(sash.mortal) else {
                continue;
            };
            let target = match m.carrying {
                Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => match sash.part {
                    MortalGarmentPart::Sash => &mmat.blessed_gold_mantle,
                    MortalGarmentPart::Hood
                    | MortalGarmentPart::Mantle
                    | MortalGarmentPart::Skirt => &art.palettes[d].shrine_inlay,
                },
                _ if m.blessed_ticks > 0 => {
                    let beam_deity = world
                        .blessings
                        .iter()
                        .min_by(|a, b| {
                            a.pos
                                .distance_squared(m.pos)
                                .total_cmp(&b.pos.distance_squared(m.pos))
                        })
                        .map(|b| b.deity)
                        .or_else(|| {
                            world
                                .totems
                                .iter()
                                .enumerate()
                                .min_by(|(_, a), (_, b)| {
                                    a.pos
                                        .distance_squared(m.pos)
                                        .total_cmp(&b.pos.distance_squared(m.pos))
                                })
                                .map(|(d, _)| d)
                        })
                        .filter(|&d| d < art.palettes.len());
                    match (beam_deity, sash.part) {
                        (Some(_), MortalGarmentPart::Sash) => &mmat.blessed_gold_mantle,
                        (Some(d), _) => &art.palettes[d].shrine_inlay,
                        (None, MortalGarmentPart::Sash) => &art.gold_metal,
                        (None, _) => &mmat.blessed_gold_mantle,
                    }
                }
                Some(FruitOrigin::Wild) => match sash.part {
                    MortalGarmentPart::Sash => {
                        &mmat.harvester_scarves[sash.mortal % mmat.harvester_scarves.len()]
                    }
                    MortalGarmentPart::Hood
                    | MortalGarmentPart::Mantle
                    | MortalGarmentPart::Skirt => {
                        &mmat.harvester_cloaks[sash.mortal % mmat.harvester_cloaks.len()]
                    }
                },
                _ => match sash.part {
                    MortalGarmentPart::Hood => {
                        &mmat.robe_tones[sash.mortal % mmat.robe_tones.len()]
                    }
                    MortalGarmentPart::Mantle | MortalGarmentPart::Skirt => {
                        &mmat.unblessed_trims[sash.mortal % mmat.unblessed_trims.len()]
                    }
                    MortalGarmentPart::Sash => &mmat.sash_taupe,
                },
            };
            if mat.0 != *target {
                mat.0 = target.clone();
            }
        }
    }

    for (leaf, mut shown) in &mut leaves {
        let is_wild = world
            .mortals
            .get(leaf.mortal)
            .is_some_and(|m| m.carrying == Some(FruitOrigin::Wild));
        shown.set_if_neq(if is_wild {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }

    for (glint, mut shown) in &mut glints {
        let is_blessed = world
            .mortals
            .get(glint.0)
            .is_some_and(|m| matches!(m.carrying, Some(FruitOrigin::Blessed(_))));
        shown.set_if_neq(if is_blessed {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

pub(crate) fn sync_mortal_cargo_rings(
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
                at.set_if_neq(Transform::from_xyz(0.0, 1.85, 0.0).with_rotation(
                    Quat::from_rotation_y(spin) * Quat::from_rotation_x(-FRAC_PI_2 + 0.24),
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

pub(crate) fn sync_mortal_cargo_pips(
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

pub(crate) fn sync_mortal_stun_rigs(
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

pub(crate) fn sync_mortal_dizzy_stars(
    game: Res<Game<Archipelago>>,
    mut stars: Query<(&MortalDizzyStar, &mut Transform)>,
) {
    let tick = game.world.tick;
    for (star, mut at) in &mut stars {
        let ang = tick as f32 * 0.34 + star.0 as f32 * TAU / 3.0;
        let (s, c) = ops::sin_cos(ang);
        at.set_if_neq(
            Transform::from_xyz(4.9 * c, 0.45 * s, 4.9 * s)
                .with_rotation(Quat::from_rotation_y(-ang))
                .with_scale(Vec3::splat(1.48)),
        );
    }
}
