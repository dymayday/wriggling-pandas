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
pub(crate) struct MortalBoot {
    pub(crate) mortal: usize,
    pub(crate) side: f32,
}

#[derive(Component)]
pub(crate) struct MortalAllegianceSash(pub(crate) usize);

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
    pub(crate) robe_upper: Handle<Mesh>,
    pub(crate) capelet: Handle<Mesh>,
    pub(crate) sash: Handle<Mesh>,
    pub(crate) shoulder_sash: Handle<Mesh>,
    pub(crate) canal_outer_ring: Handle<Mesh>,
    pub(crate) hood: Handle<Mesh>,
    pub(crate) sleeve: Handle<Mesh>,
    pub(crate) basket_body: Handle<Mesh>,
    pub(crate) basket_rim: Handle<Mesh>,
    pub(crate) bless_halo: Handle<Mesh>,
    pub(crate) dash_streak: Handle<Mesh>,
    pub(crate) panic_bar: Handle<Mesh>,
}

pub(crate) struct MortalMaterials {
    pub(crate) robe_ivory: Handle<StandardMaterial>,
    pub(crate) hem_chestnut: Handle<StandardMaterial>,
    pub(crate) sash_taupe: Handle<StandardMaterial>,
    pub(crate) hood_shadow: Handle<StandardMaterial>,
    pub(crate) eye_catchlight: Handle<StandardMaterial>,
    pub(crate) basket_rim_wood: Handle<StandardMaterial>,
    pub(crate) dash_wind_mat: Handle<StandardMaterial>,
    pub(crate) panic_red_mat: Handle<StandardMaterial>,
    pub(crate) panic_white_mat: Handle<StandardMaterial>,
    pub(crate) bless_heart_mat: Handle<StandardMaterial>,
    pub(crate) canal_foam_mat: Handle<StandardMaterial>,
}

pub(crate) fn init_mortal_meshes(meshes: &mut Assets<Mesh>) -> MortalMeshes {
    MortalMeshes {
        robe_lower: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 3.95,
                radius_bottom: 4.75,
                height: 2.3,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        robe_upper: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.75,
                radius_bottom: 4.05,
                height: 5.5,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        capelet: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.65,
                radius_bottom: 4.25,
                height: 2.5,
            }
            .mesh()
            .resolution(12)
            .build(),
        )),
        sash: meshes.add(faceted(
            Cylinder::new(3.58, 1.15).mesh().resolution(12).build(),
        )),
        shoulder_sash: meshes.add(faceted(
            Torus::new(3.05, 3.85)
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
                radius_top: 3.82,
                radius_bottom: 2.64,
                height: 3.30,
            }
            .mesh()
            .resolution(10)
            .build(),
        )),
        basket_rim: meshes.add(faceted(
            Torus::new(3.32, 3.98)
                .mesh()
                .minor_resolution(6)
                .major_resolution(14)
                .build(),
        )),
        bless_halo: meshes.add(faceted(
            Torus::new(2.75, 3.72)
                .mesh()
                .minor_resolution(8)
                .major_resolution(20)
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
        robe_ivory: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(253, 250, 244),
            perceptual_roughness: 0.68,
            reflectance: 0.28,
            ..default()
        }),
        hem_chestnut: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(76, 40, 22),
            perceptual_roughness: 0.82,
            reflectance: 0.18,
            ..default()
        }),
        sash_taupe: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(126, 74, 42),
            perceptual_roughness: 0.76,
            reflectance: 0.22,
            ..default()
        }),
        hood_shadow: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(18, 9, 8),
            perceptual_roughness: 0.95,
            reflectance: 0.05,
            ..default()
        }),
        eye_catchlight: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(0.65, 0.65, 0.65),
            unlit: true,
            ..default()
        }),
        basket_rim_wood: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(98, 54, 22),
            perceptual_roughness: 0.76,
            reflectance: 0.22,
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
            emissive: LinearRgba::rgb(6.4, 0.22, 0.28),
            ..default()
        }),
        panic_white_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(5.4, 5.0, 4.2),
            ..default()
        }),
        bless_heart_mat: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(255, 92, 138),
            emissive: LinearRgba::rgb(6.2, 1.25, 2.35),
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
                Transform::from_xyz(0.0, 0.06, -0.35).with_scale(Vec3::splat(8.5)),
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
                    MeshMaterial3d(art.bless_spark_mat.clone()),
                    Transform::from_xyz(0.0, 16.8, 0.0),
                    Visibility::Hidden,
                    NotShadowCaster,
                ))
                .with_children(|halo| {
                    for side in [-1.0_f32, 1.0] {
                        halo.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.bless_spark_mat.clone()),
                            Transform::from_xyz(side * 4.5, 0.85, 0.0)
                                .with_scale(Vec3::new(0.68, 1.15, 0.68)),
                            NotShadowCaster,
                        ));
                    }
                    for side in [-1.0_f32, 1.0] {
                        halo.spawn((
                            Mesh3d(art.ico1.clone()),
                            MeshMaterial3d(mmat.bless_heart_mat.clone()),
                            Transform::from_xyz(side * 0.48, 2.25, -0.8)
                                .with_scale(Vec3::new(0.62, 0.68, 0.45)),
                            NotShadowCaster,
                        ));
                    }
                    halo.spawn((
                        Mesh3d(art.cone.clone()),
                        MeshMaterial3d(mmat.bless_heart_mat.clone()),
                        Transform::from_xyz(0.0, 1.65, -0.8)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                            .with_scale(Vec3::new(0.88, 1.10, 0.44)),
                        NotShadowCaster,
                    ));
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
                        Mesh3d(mm.robe_lower.clone()),
                        MeshMaterial3d(mmat.hem_chestnut.clone()),
                        Transform::from_xyz(0.0, 2.1, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(mm.robe_upper.clone()),
                        MeshMaterial3d(mmat.robe_ivory.clone()),
                        Transform::from_xyz(0.0, 5.75, 0.0),
                    ));
                    body.spawn((
                        MortalAllegianceSash(slot),
                        Mesh3d(mm.sash.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 5.15, 0.0),
                    ));
                    body.spawn((
                        MortalAllegianceSash(slot),
                        Mesh3d(mm.shoulder_sash.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 7.1, -0.1)
                            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.20, 0.0, 0.62))
                            .with_scale(Vec3::new(1.02, 1.35, 1.06)),
                    ));
                    body.spawn((
                        MortalAllegianceSash(slot),
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(mmat.sash_taupe.clone()),
                        Transform::from_xyz(0.0, 3.25, -3.95)
                            .with_rotation(Quat::from_rotation_x(-0.18))
                            .with_scale(Vec3::new(1.95, 2.85, 0.36)),
                    ));
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 5.15, -3.65)
                            .with_scale(Vec3::new(1.32, 1.24, 0.48)),
                    ));
                    body.spawn((
                        Mesh3d(mm.capelet.clone()),
                        MeshMaterial3d(mmat.robe_ivory.clone()),
                        Transform::from_xyz(0.0, 8.2, 0.05),
                    ));

                    body.spawn((
                        Mesh3d(mm.hood.clone()),
                        MeshMaterial3d(mmat.robe_ivory.clone()),
                        Transform::from_xyz(0.0, 9.0, 0.15),
                    ));
                    body.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(mmat.hood_shadow.clone()),
                        Transform::from_xyz(0.0, 10.75, -1.78)
                            .with_scale(Vec3::new(3.45, 3.15, 2.45)),
                    ));
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.villager_skin.clone()),
                        Transform::from_xyz(0.0, 10.65, -2.55)
                            .with_scale(Vec3::new(3.85, 3.45, 2.15)),
                    ));

                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.eye_dark.clone()),
                            Transform::from_xyz(side * 1.05, 10.85, -3.66)
                                .with_scale(Vec3::new(0.68, 0.86, 0.28)),
                        ));
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(mmat.eye_catchlight.clone()),
                            Transform::from_xyz(side * 1.18, 11.08, -3.76)
                                .with_scale(Vec3::new(0.24, 0.24, 0.16)),
                            NotShadowCaster,
                        ));
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(mmat.hem_chestnut.clone()),
                            Transform::from_xyz(side * 1.08, 11.66, -3.68)
                                .with_rotation(Quat::from_rotation_z(-side * 0.12))
                                .with_scale(Vec3::new(0.98, 0.28, 0.26)),
                        ));
                    }
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(mmat.hem_chestnut.clone()),
                        Transform::from_xyz(0.0, 9.85, -3.66)
                            .with_scale(Vec3::new(0.95, 0.34, 0.26)),
                    ));

                    body.spawn((
                        MortalIdleArms(slot),
                        Transform::default(),
                        Visibility::Inherited,
                    ))
                    .with_children(|arms| {
                        for side in [-1.0_f32, 1.0] {
                            arms.spawn((
                                Mesh3d(mm.sleeve.clone()),
                                MeshMaterial3d(mmat.robe_ivory.clone()),
                                Transform::from_xyz(side * 3.65, 6.4, -0.45).with_rotation(
                                    Quat::from_euler(EulerRot::XYZ, -0.24, 0.0, side * 0.26),
                                ),
                            ));
                            arms.spawn((
                                Mesh3d(art.ico1.clone()),
                                MeshMaterial3d(art.villager_skin.clone()),
                                Transform::from_xyz(side * 4.15, 4.45, -0.95)
                                    .with_scale(Vec3::splat(0.88)),
                            ));
                        }
                    });

                    body.spawn((
                        MortalCargo(slot),
                        Transform::from_xyz(0.0, 5.4, -4.35),
                        Visibility::Hidden,
                    ))
                    .with_children(|cargo| {
                        for side in [-1.0_f32, 1.0] {
                            cargo.spawn((
                                Mesh3d(mm.sleeve.clone()),
                                MeshMaterial3d(mmat.robe_ivory.clone()),
                                Transform::from_xyz(side * 3.05, 1.35, 2.25).with_rotation(
                                    Quat::from_euler(EulerRot::XYZ, -1.24, 0.0, -side * 0.18),
                                ),
                            ));
                            cargo.spawn((
                                Mesh3d(art.ico1.clone()),
                                MeshMaterial3d(art.villager_skin.clone()),
                                Transform::from_xyz(side * 2.95, 0.55, 0.35)
                                    .with_scale(Vec3::splat(0.95)),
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
                        for rib in 0..4 {
                            let ang = rib as f32 * FRAC_PI_2 + 0.38;
                            let (sr, cr) = ops::sin_cos(ang);
                            cargo.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(mmat.basket_rim_wood.clone()),
                                Transform::from_xyz(3.22 * cr, 0.0, 3.22 * sr)
                                    .with_rotation(Quat::from_rotation_y(-ang))
                                    .with_scale(Vec3::new(0.42, 3.15, 0.50)),
                            ));
                        }

                        let fruit_offsets: [(Vec3, f32); 7] = [
                            (Vec3::new(0.0, 2.95, -0.05), 1.82),
                            (Vec3::new(-1.62, 2.22, -1.02), 1.56),
                            (Vec3::new(1.62, 2.22, -0.96), 1.56),
                            (Vec3::new(-1.45, 2.25, 1.10), 1.52),
                            (Vec3::new(1.48, 2.25, 1.05), 1.52),
                            (Vec3::new(0.0, 2.28, -1.55), 1.48),
                            (Vec3::new(0.05, 2.30, 1.48), 1.48),
                        ];
                        for (idx, (f_pos, f_rad)) in fruit_offsets.into_iter().enumerate() {
                            cargo.spawn((
                                MortalCargoFruit { mortal: slot, idx },
                                Mesh3d(art.ico1.clone()),
                                MeshMaterial3d(art.wild_fruit.clone()),
                                Transform::from_translation(f_pos).with_scale(Vec3::splat(f_rad)),
                            ));
                        }
                        cargo.spawn((
                            MortalCargoLeaf { mortal: slot },
                            Mesh3d(art.cone.clone()),
                            MeshMaterial3d(art.jade_leaf.clone()),
                            Transform::from_xyz(0.55, 4.35, -0.25)
                                .with_rotation(Quat::from_rotation_z(-0.55))
                                .with_scale(Vec3::new(0.85, 1.85, 0.62)),
                        ));

                        cargo
                            .spawn((
                                MortalCargoRing(slot),
                                Mesh3d(art.mortal_cargo_ring.clone()),
                                MeshMaterial3d(art.gold_unlit.clone()),
                                Transform::from_xyz(0.0, 1.65, 0.0)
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
                                            .with_scale(Vec3::splat(0.68)),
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

pub(crate) fn sync_mortal_bodies(
    game: Res<Game<Archipelago>>,
    mut bodies: Query<(&MortalBody, &mut Transform)>,
    mut boots: Query<(&MortalBoot, &mut Transform), Without<MortalBody>>,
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
        let hop = sin_p.abs() * 1.35 * amp;
        let roll = cos_p * 0.10 * amp;
        let squash = 1.0 + 0.035 * (sin_p.abs() - 0.5) * amp;
        let next = if m.stun_ticks > 0 {
            Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, 0.58, 0.0, 0.30))
        } else if m.dash_ticks > 0 {
            Transform::from_xyz(0.0, hop * 1.15, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, -0.62, 0.0, roll))
                .with_scale(Vec3::new(0.90, 0.92, 1.22))
        } else {
            let lean = -0.08 * amp;
            Transform::from_xyz(0.0, hop, 0.0)
                .with_rotation(Quat::from_euler(EulerRot::XYZ, lean, 0.0, roll))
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
        let z_off = -0.35 - 1.15 * stride;
        let y_off = 0.72 + 0.45 * stride.max(0.0);
        let pitch = -0.32 * stride;
        at.set_if_neq(
            Transform::from_xyz(boot.side * 1.65, y_off, z_off)
                .with_rotation(Quat::from_rotation_x(pitch))
                .with_scale(Vec3::new(1.65, 1.45, 2.55)),
        );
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
                Transform::from_xyz(0.0, 16.8 + 0.50 * bob_s, 0.0)
                    .with_rotation(Quat::from_rotation_y(spin)),
            );
            shown.set_if_neq(Visibility::Inherited);
        } else {
            shown.set_if_neq(Visibility::Hidden);
        }
    }
}

pub(crate) fn sync_mortal_dash_and_panic(
    game: Res<Game<Archipelago>>,
    mut dashes: Query<(&MortalDashRig, &mut Transform, &mut Visibility), Without<MortalPanicBadge>>,
    mut panics: Query<(&MortalPanicBadge, &mut Transform, &mut Visibility), Without<MortalDashRig>>,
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
    mut leaves: Query<(&MortalCargoLeaf, &mut Visibility)>,
) {
    let world = &game.world;
    let base_offsets: [(Vec3, f32); 7] = [
        (Vec3::new(0.0, 2.95, -0.05), 1.82),
        (Vec3::new(-1.62, 2.22, -1.02), 1.56),
        (Vec3::new(1.62, 2.22, -0.96), 1.56),
        (Vec3::new(-1.45, 2.25, 1.10), 1.52),
        (Vec3::new(1.48, 2.25, 1.05), 1.52),
        (Vec3::new(0.0, 2.28, -1.55), 1.48),
        (Vec3::new(0.05, 2.30, 1.48), 1.48),
    ];

    for (fruit, mut at, mut mat) in &mut fruits {
        let Some(m) = world.mortals.get(fruit.mortal) else {
            continue;
        };
        let (base_pos, base_r) = base_offsets[fruit.idx % 7];
        match m.carrying {
            Some(FruitOrigin::Wild) => {
                at.set_if_neq(
                    Transform::from_translation(base_pos).with_scale(Vec3::splat(base_r)),
                );
                let target = if fruit.idx == 2 || fruit.idx == 5 {
                    &art.wild_leaf
                } else {
                    &art.wild_fruit
                };
                if mat.0 != *target {
                    mat.0 = target.clone();
                }
            }
            Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => {
                at.set_if_neq(
                    Transform::from_translation(base_pos + Vec3::Y * 0.26)
                        .with_scale(Vec3::splat(base_r * 1.24)),
                );
                let glow = &art.palettes[d].glow_unlit;
                if mat.0 != *glow {
                    mat.0 = glow.clone();
                }
            }
            _ => {}
        }
    }

    if let (Some(mmat), Some(pmat)) = (art.mortal_mats.as_ref(), art.pantheon_mats.as_ref()) {
        for (sash, mut mat) in &mut sashes {
            let target = match world.mortals.get(sash.0).and_then(|m| m.carrying) {
                Some(FruitOrigin::Blessed(d)) if d < art.palettes.len() => {
                    if d % 8 == 5 {
                        &pmat.royal_blue
                    } else {
                        &art.palettes[d].primary
                    }
                }
                _ => &mmat.sash_taupe,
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
