use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::prelude::*;

use crate::game::Game;
use crate::gods::archipelago::{Archipelago, totem_axes};
use crate::gods::draw::{
    Art, SACRIFICE_PULSE_TICKS, SectorCohortPip, SectorEntity, faceted, ground,
};
use crate::gods::pantheon::spawn_domain_sigil;

#[derive(Component)]
pub(crate) struct TotemSprite(pub(crate) usize);

#[derive(Component)]
pub(crate) struct TotemCore(pub(crate) usize);

#[derive(Component)]
pub(crate) struct TotemPulse(pub(crate) usize);

pub(crate) struct ShrineMeshes {
    pub(crate) sun_wheel_ring: Handle<Mesh>,
    pub(crate) plinth_lower: Handle<Mesh>,
    pub(crate) plinth_upper: Handle<Mesh>,
    pub(crate) brazier_bowl: Handle<Mesh>,
    pub(crate) ground_glow_disc: Handle<Mesh>,
}

pub(crate) fn init_shrine_meshes(meshes: &mut Assets<Mesh>, totem_radius: f32) -> ShrineMeshes {
    ShrineMeshes {
        sun_wheel_ring: meshes.add(faceted(
            Torus::new(4.8, 6.1)
                .mesh()
                .minor_resolution(8)
                .major_resolution(24)
                .build(),
        )),
        plinth_lower: meshes.add(faceted(
            Cylinder::new(12.2, 2.4).mesh().resolution(8).build(),
        )),
        plinth_upper: meshes.add(faceted(
            Cylinder::new(9.2, 2.6).mesh().resolution(8).build(),
        )),
        brazier_bowl: meshes.add(faceted(
            ConicalFrustum {
                radius_top: 2.4,
                radius_bottom: 1.2,
                height: 1.8,
            }
            .mesh()
            .resolution(8)
            .build(),
        )),
        ground_glow_disc: meshes.add(Circle::new(totem_radius * 0.94)),
    }
}

pub(crate) fn spawn_totem_shrine(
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
    let env_art = art.env.as_ref().expect("environment art initialized");
    let sm = art.shrine_meshes.as_ref().expect("shrine meshes");
    let pm = art.pantheon_meshes.as_ref().expect("pantheon meshes");

    commands
        .spawn((
            SectorEntity,
            TotemSprite(deity),
            Transform::from_translation(root_pos).with_rotation(Quat::from_rotation_y(inward_yaw)),
            Visibility::default(),
        ))
        .with_children(|totem| {
            totem.spawn((
                Mesh3d(env_art.contact_shadow.clone()),
                MeshMaterial3d(env_art.contact_shadow_mat.clone()),
                Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::splat(17.8 * h_scale)),
                NotShadowCaster,
            ));
            totem.spawn((
                Mesh3d(sm.ground_glow_disc.clone()),
                MeshMaterial3d(palette.delivery_outer.clone()),
                Transform::from_xyz(0.0, 0.14, 0.0)
                    .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
                NotShadowCaster,
            ));
            totem.spawn((
                Mesh3d(art.totem_inner_ring.clone()),
                MeshMaterial3d(palette.primary_unlit.clone()),
                Transform::from_xyz(0.0, 0.22, 0.0)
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
                        Mesh3d(sm.plinth_lower.clone()),
                        MeshMaterial3d(art.temple_stone.clone()),
                        Transform::from_xyz(0.0, 1.2, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(sm.plinth_lower.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 2.45, 0.0).with_scale(Vec3::new(1.03, 0.18, 1.03)),
                    ));
                    body.spawn((
                        Mesh3d(sm.plinth_upper.clone()),
                        MeshMaterial3d(art.marble_stone.clone()),
                        Transform::from_xyz(0.0, 3.8, 0.0),
                    ));
                    body.spawn((
                        Mesh3d(sm.plinth_upper.clone()),
                        MeshMaterial3d(palette.trim.clone()),
                        Transform::from_xyz(0.0, 5.25, 0.0).with_scale(Vec3::new(1.05, 0.25, 1.05)),
                    ));

                    for step in 0..3 {
                        let sy = 0.65 + step as f32 * 1.35;
                        let sz = 11.8 - step as f32 * 1.45;
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.marble_stone.clone()),
                            Transform::from_xyz(0.0, sy, sz).with_scale(Vec3::new(
                                6.8 - step as f32 * 0.5,
                                1.3,
                                2.2,
                            )),
                        ));
                    }

                    body.spawn((
                        Mesh3d(art.cylinder.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 3.3, 9.6).with_scale(Vec3::new(1.05, 2.2, 1.05)),
                    ));
                    body.spawn((
                        Mesh3d(sm.brazier_bowl.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 4.7, 9.6),
                    ));
                    body.spawn((
                        Mesh3d(art.ico1.clone()),
                        MeshMaterial3d(env_art.lantern_glow.clone()),
                        Transform::from_xyz(0.0, 5.85, 9.6).with_scale(Vec3::new(2.05, 1.72, 2.05)),
                        NotShadowCaster,
                    ));
                    body.spawn((
                        Mesh3d(art.cone.clone()),
                        MeshMaterial3d(env_art.lantern_glow.clone()),
                        Transform::from_xyz(0.0, 7.25, 9.6).with_scale(Vec3::new(1.35, 2.65, 1.35)),
                        NotShadowCaster,
                    ));
                    body.spawn((
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(palette.glow_unlit.clone()),
                        Transform::from_xyz(0.0, 8.2, 9.6).with_scale(Vec3::new(1.15, 1.85, 1.15)),
                        NotShadowCaster,
                    ));

                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.temple_stone.clone()),
                            Transform::from_xyz(side * 6.8, 6.1, -6.2)
                                .with_scale(Vec3::new(1.8, 1.8, 1.8)),
                        ));
                        body.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(env_art.lantern_glow.clone()),
                            Transform::from_xyz(side * 6.8, 7.5, -6.2)
                                .with_scale(Vec3::new(0.85, 1.25, 0.85)),
                            NotShadowCaster,
                        ));
                    }

                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.temple_stone.clone()),
                        Transform::from_xyz(0.0, 12.4, 0.0).with_scale(Vec3::new(7.4, 13.8, 7.4)),
                    ));
                    for cx in [-3.55_f32, 3.55] {
                        for cz in [-3.55_f32, 3.55] {
                            body.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(art.marble_stone.clone()),
                                Transform::from_xyz(cx, 12.4, cz)
                                    .with_scale(Vec3::new(1.15, 13.6, 1.15)),
                            ));
                        }
                    }
                    body.spawn((
                        Mesh3d(art.block.clone()),
                        MeshMaterial3d(art.gold_metal.clone()),
                        Transform::from_xyz(0.0, 19.3, 0.0).with_scale(Vec3::new(9.2, 1.35, 9.2)),
                    ));

                    for face in 0..4 {
                        let ang = face as f32 * FRAC_PI_2;
                        let (s, c) = ops::sin_cos(ang);
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.glow_unlit.clone()),
                            Transform::from_xyz(3.82 * s, 12.4, 3.82 * c)
                                .with_rotation(Quat::from_rotation_y(ang))
                                .with_scale(Vec3::new(1.65, 10.6, 0.36)),
                            NotShadowCaster,
                        ));
                        for bar_y in [9.4_f32, 12.4, 15.4] {
                            body.spawn((
                                Mesh3d(art.block.clone()),
                                MeshMaterial3d(art.temple_stone.clone()),
                                Transform::from_xyz(3.92 * s, bar_y, 3.92 * c)
                                    .with_rotation(Quat::from_rotation_y(ang))
                                    .with_scale(Vec3::new(2.1, 0.55, 0.32)),
                            ));
                        }
                    }

                    for side in [-1.0_f32, 1.0] {
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(art.temple_stone.clone()),
                            Transform::from_xyz(side * 5.8, 9.6, 0.0)
                                .with_scale(Vec3::new(3.8, 8.4, 5.2)),
                        ));
                        body.spawn((
                            Mesh3d(art.block.clone()),
                            MeshMaterial3d(palette.primary.clone()),
                            Transform::from_xyz(side * 5.6, 14.4, 0.0)
                                .with_rotation(Quat::from_rotation_z(-side * 0.22))
                                .with_scale(Vec3::new(3.6, 2.2, 4.8)),
                        ));
                        body.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.gold_metal.clone()),
                            Transform::from_xyz(side * 6.4, 16.0, 0.0)
                                .with_scale(Vec3::new(1.15, 1.75, 1.15)),
                        ));
                    }

                    for k in 0..pips {
                        let ang = (k as f32 - (pips - 1) as f32 * 0.5) * 0.52;
                        let (s, c) = ops::sin_cos(ang);
                        body.spawn((
                            SectorCohortPip { deity },
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(pip_mat.clone()),
                            Transform::from_xyz(5.8 * s, 18.8, 5.8 * c)
                                .with_scale(Vec3::splat(1.15)),
                            NotShadowCaster,
                        ));
                    }

                    body.spawn((
                        TotemCore(deity),
                        Mesh3d(art.octahedron.clone()),
                        MeshMaterial3d(palette.glow_unlit.clone()),
                        Transform::from_xyz(0.0, 24.4, 0.0).with_scale(Vec3::new(3.15, 4.35, 3.15)),
                        NotShadowCaster,
                    ))
                    .with_children(|core| {
                        core.spawn((
                            Mesh3d(art.octahedron.clone()),
                            MeshMaterial3d(art.bless_spark_mat.clone()),
                            Transform::from_scale(Vec3::splat(0.54)),
                            NotShadowCaster,
                        ));
                    });

                    body.spawn((
                        Transform::from_xyz(0.0, 20.0, 0.0).with_scale(Vec3::splat(1.16)),
                        Visibility::default(),
                    ))
                    .with_children(|crown| {
                        spawn_tier3_emblem_crown(crown, art, sm, pm, deity);
                    });

                    if deity_count <= 16 {
                        let pmat = art.pantheon_mats.as_ref().expect("pantheon materials");
                        for side in [-1.0_f32, 1.0] {
                            let px = side * 13.4;
                            let pz = 3.4;
                            body.spawn((
                                Mesh3d(art.cylinder.clone()),
                                MeshMaterial3d(art.cedar_wood.clone()),
                                Transform::from_xyz(px, 8.2, pz)
                                    .with_scale(Vec3::new(0.54, 16.4, 0.54)),
                            ));
                            body.spawn((
                                Mesh3d(art.octahedron.clone()),
                                MeshMaterial3d(art.gold_metal.clone()),
                                Transform::from_xyz(px, 17.0, pz)
                                    .with_scale(Vec3::new(0.98, 1.56, 0.98)),
                            ));
                            body.spawn((
                                Mesh3d(art.cylinder.clone()),
                                MeshMaterial3d(art.gold_metal.clone()),
                                Transform::from_xyz(px, 15.2, pz + 0.42)
                                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                                    .with_scale(Vec3::new(0.38, 6.4, 0.38)),
                            ));
                            body.spawn((
                                Mesh3d(pm.banner_frame.clone()),
                                MeshMaterial3d(art.gold_metal.clone()),
                                Transform::from_xyz(px, 15.1, pz + 0.42)
                                    .with_scale(Vec3::new(0.31, 0.44, 0.38)),
                            ));
                            let field_mat = match deity % 8 {
                                0 => pmat.amber_cloth.clone(),
                                5 => pmat.blindfold_silk.clone(),
                                7 => pmat.golem_crystal_dark.clone(),
                                _ => palette.primary.clone(),
                            };
                            body.spawn((
                                Mesh3d(pm.banner_cloth.clone()),
                                MeshMaterial3d(field_mat),
                                Transform::from_xyz(px, 14.8, pz + 0.42)
                                    .with_scale(Vec3::new(0.30, 0.43, 0.52)),
                            ));
                            for (z_off, yaw) in [(0.50_f32, 0.0_f32), (-0.50_f32, PI)] {
                                body.spawn((
                                    Transform::from_xyz(px, 11.4, pz + 0.42 + z_off)
                                        .with_rotation(Quat::from_rotation_y(yaw)),
                                    Visibility::default(),
                                ))
                                .with_children(|sig| {
                                    spawn_domain_sigil(sig, art, deity, 0.42);
                                });
                            }
                        }
                    }
                });
        });
}

fn spawn_tier3_emblem_crown(
    crown_parent: &mut ChildSpawnerCommands,
    art: &Art,
    sm: &ShrineMeshes,
    pm: &crate::gods::pantheon::PantheonMeshes,
    deity: usize,
) {
    crown_parent
        .spawn((Transform::from_xyz(0.0, -20.0, 0.0), Visibility::default()))
        .with_children(|body| {
            spawn_tier3_emblem_crown_inner(body, art, sm, pm, deity);
        });
}

fn spawn_tier3_emblem_crown_inner(
    body: &mut ChildSpawnerCommands,
    art: &Art,
    sm: &ShrineMeshes,
    pm: &crate::gods::pantheon::PantheonMeshes,
    deity: usize,
) {
    let palette = &art.palettes[deity];
    match deity % 8 {
        0 => {
            body.spawn((
                Mesh3d(sm.sun_wheel_ring.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 23.8, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            ));
            for ray in 0..8 {
                let ang = ray as f32 * FRAC_PI_4;
                let (s, c) = ops::sin_cos(ang);
                let is_cardinal = ray % 2 == 0;
                let r = 7.3;
                let len = if is_cardinal { 4.2 } else { 3.0 };
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(if is_cardinal {
                        art.gold_metal.clone()
                    } else {
                        palette.primary.clone()
                    }),
                    Transform::from_xyz(r * s, 23.8 + r * c, 0.0)
                        .with_rotation(Quat::from_rotation_z(-ang))
                        .with_scale(Vec3::new(1.35, len, 1.35)),
                ));
            }
        }
        1 => {
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.jade_leaf.clone()),
                    Transform::from_xyz(side * 5.6, 23.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(side * 0.38))
                        .with_scale(Vec3::new(1.9, 8.6, 1.8)),
                ));
                body.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.jade_leaf.clone()),
                    Transform::from_xyz(side * 3.8, 27.6, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.72))
                        .with_scale(Vec3::new(2.0, 4.2, 1.6)),
                ));
            }
            body.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 29.4, 0.0).with_scale(Vec3::new(1.8, 2.8, 1.8)),
                NotShadowCaster,
            ));
        }
        2 => {
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(side * 4.4, 21.8, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.42))
                        .with_scale(Vec3::new(5.6, 1.6, 2.4)),
                ));
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.silver_metal.clone()),
                    Transform::from_xyz(side * 5.8, 26.2, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.10))
                        .with_scale(Vec3::new(1.25, 6.8, 1.25)),
                ));
            }
            body.spawn((
                Mesh3d(art.cone.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 28.0, 0.0).with_scale(Vec3::new(1.5, 5.2, 1.5)),
            ));
        }
        3 => {
            body.spawn((
                Mesh3d(pm.demon_horn_left.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(-3.8, 20.0, 0.0).with_scale(Vec3::splat(0.56)),
            ));
            body.spawn((
                Mesh3d(pm.demon_horn_right.clone()),
                MeshMaterial3d(art.dark_obsidian.clone()),
                Transform::from_xyz(3.8, 20.0, 0.0).with_scale(Vec3::splat(0.56)),
            ));
            for prong in [-1_i32, 0, 1] {
                let h = if prong == 0 { 5.8 } else { 4.4 };
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(prong as f32 * 2.6, 27.2, 0.0)
                        .with_scale(Vec3::new(1.15, h, 1.15)),
                ));
            }
        }
        4 => {
            body.spawn((
                Mesh3d(pm.jester_horn_left.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(-2.6, 20.4, 0.0).with_scale(Vec3::splat(0.54)),
            ));
            body.spawn((
                Mesh3d(pm.jester_horn_right.clone()),
                MeshMaterial3d(palette.trim.clone()),
                Transform::from_xyz(2.6, 20.4, 0.0).with_scale(Vec3::splat(0.54)),
            ));
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.ico1.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 9.6, 24.2, 0.9).with_scale(Vec3::splat(1.85)),
                ));
            }
            body.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(art.gold_unlit.clone()),
                Transform::from_xyz(0.0, 28.8, 0.0).with_scale(Vec3::new(1.8, 2.5, 1.5)),
                NotShadowCaster,
            ));
        }
        5 => {
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(art.marble_stone.clone()),
                    Transform::from_xyz(side * 3.2, 21.0, 0.0)
                        .with_rotation(Quat::from_rotation_z(-side * 0.36))
                        .with_scale(Vec3::new(7.4, 1.35, 3.4)),
                ));
            }
            body.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 26.2, 0.0).with_scale(Vec3::new(1.3, 7.6, 1.3)),
            ));
            body.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(art.gold_metal.clone()),
                Transform::from_xyz(0.0, 28.4, 0.0).with_scale(Vec3::new(13.2, 1.15, 1.3)),
            ));
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.cylinder.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 5.8, 26.0, 0.0)
                        .with_scale(Vec3::new(0.24, 4.4, 0.24)),
                ));
                body.spawn((
                    Mesh3d(art.cone.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 5.8, 23.4, 0.0)
                        .with_rotation(Quat::from_rotation_x(PI))
                        .with_scale(Vec3::new(2.1, 1.6, 2.1)),
                ));
            }
        }
        6 => {
            body.spawn((
                Mesh3d(art.crescent.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 24.8, 0.0).with_scale(Vec3::splat(0.84)),
            ));
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.octahedron.clone()),
                    MeshMaterial3d(art.gold_metal.clone()),
                    Transform::from_xyz(side * 6.8, 21.6, 0.0).with_scale(Vec3::new(1.1, 2.4, 1.1)),
                ));
            }
            body.spawn((
                Mesh3d(art.octahedron.clone()),
                MeshMaterial3d(palette.glow_unlit.clone()),
                Transform::from_xyz(0.0, 29.0, 0.0).with_scale(Vec3::new(1.5, 2.2, 1.5)),
                NotShadowCaster,
            ));
        }
        _ => {
            for side in [-1.0_f32, 1.0] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.primary.clone()),
                    Transform::from_xyz(side * 6.8, 23.6, 0.0)
                        .with_rotation(Quat::from_rotation_z(side * 0.16))
                        .with_scale(Vec3::new(7.4, 3.6, 3.6)),
                ));
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(side * 8.2, 24.2, 0.0).with_scale(Vec3::new(2.0, 2.0, 4.0)),
                    NotShadowCaster,
                ));
            }
            for (dx, dy) in [(0.0, 0.0), (-2.1, 0.0), (2.1, 0.0), (0.0, -2.1), (0.0, 2.1)] {
                body.spawn((
                    Mesh3d(art.block.clone()),
                    MeshMaterial3d(palette.glow_unlit.clone()),
                    Transform::from_xyz(dx, 24.0 + dy, 0.0).with_scale(Vec3::new(1.55, 1.55, 4.2)),
                    NotShadowCaster,
                ));
            }
            body.spawn((
                Mesh3d(art.block.clone()),
                MeshMaterial3d(palette.primary.clone()),
                Transform::from_xyz(0.0, 28.8, 0.0)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, 0.35, FRAC_PI_4))
                    .with_scale(Vec3::splat(2.6)),
            ));
        }
    }
}

pub(crate) fn sync_totem_poses(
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

pub(crate) fn sync_totem_cores(
    game: Res<Game<Archipelago>>,
    mut cores: Query<(&TotemCore, &mut Transform)>,
) {
    let tick = game.world.tick;
    for (core, mut at) in &mut cores {
        let d = core.0;
        let (bob_s, _) = ops::sin_cos(tick as f32 * 0.07 + d as f32 * 0.8);
        at.set_if_neq(
            Transform::from_xyz(0.0, 24.4 + 0.85 * bob_s, 0.0)
                .with_rotation(Quat::from_rotation_y(tick as f32 * 0.05 + d as f32))
                .with_scale(Vec3::new(3.15, 4.35, 3.15)),
        );
    }
}

pub(crate) fn sync_totem_pulses(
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
