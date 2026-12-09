use std::f32::consts::{PI, TAU};

use bevy::asset::{Asset, RenderAssetUsages, load_internal_asset, uuid_handle};
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

use crate::gods::archipelago::{OUTER_RING_INNER, PLAZA_RADIUS, bridge_half_width};
use crate::world::WORLD_SIZE;

const WATER_SHADER_HANDLE: Handle<Shader> = uuid_handle!("4e82a9d1-7c35-4b19-8a54-2f91d6c4e8b7");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct WaterSurfaceMaterial {
    #[uniform(0)]
    pub(crate) water_params: Vec4,
    #[uniform(1)]
    pub(crate) sun_and_bridge: Vec4,
}

impl WaterSurfaceMaterial {
    pub(crate) fn canal(deity_count: usize) -> Self {
        Self {
            water_params: Vec4::new(0.0, 0.0, PLAZA_RADIUS, OUTER_RING_INNER),
            sun_and_bridge: Vec4::new(
                deity_count.max(1) as f32,
                bridge_half_width(deity_count),
                0.0,
                1.0,
            ),
        }
    }

    pub(crate) fn waterfall(phase_offset: f32, opacity: f32) -> Self {
        Self {
            water_params: Vec4::new(0.0, 1.0, 0.0, 0.0),
            sun_and_bridge: Vec4::new(0.0, 0.0, phase_offset, opacity),
        }
    }

    pub(crate) fn blessing_cone(phase_offset: f32, opacity: f32) -> Self {
        Self {
            water_params: Vec4::new(0.0, 2.0, 0.0, 0.0),
            sun_and_bridge: Vec4::new(0.0, opacity, phase_offset, opacity),
        }
    }

    pub(crate) fn waterfall_mist(phase_offset: f32, opacity: f32) -> Self {
        Self {
            water_params: Vec4::new(0.0, 3.0, 0.0, 0.0),
            sun_and_bridge: Vec4::new(0.0, 0.0, phase_offset, opacity),
        }
    }

    pub(crate) fn smite_funnel(phase_offset: f32, opacity: f32) -> Self {
        Self {
            water_params: Vec4::new(0.0, 4.0, 0.0, 0.0),
            sun_and_bridge: Vec4::new(0.0, 0.0, phase_offset, opacity),
        }
    }
}

impl Material for WaterSurfaceMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(WATER_SHADER_HANDLE)
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
pub(crate) struct WaterfallMistPuff {
    pub(crate) phase: f32,
    pub(crate) base_pos: Vec3,
    pub(crate) base_scale: Vec3,
}

#[derive(Component)]
pub(crate) struct WaterfallLipRoller {
    pub(crate) phase: f32,
    pub(crate) base_pos: Vec3,
    pub(crate) base_scale: Vec3,
}

pub(crate) fn register_water(app: &mut App) {
    if app.world().contains_resource::<Assets<Shader>>() {
        load_internal_asset!(app, WATER_SHADER_HANDLE, "water.wgsl", Shader::from_wesl);
        app.add_plugins(MaterialPlugin::<WaterSurfaceMaterial>::default());
    } else {
        app.init_resource::<Assets<WaterSurfaceMaterial>>();
    }
}

pub(crate) fn canal_water_disc_mesh(
    r_inner: f32,
    r_outer: f32,
    radial_rings: u32,
    segments: u32,
) -> Mesh {
    let stride = segments + 1;
    let v_count = ((radial_rings + 1) * stride) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);
    let mut colors = Vec::with_capacity(v_count);
    let mut indices = Vec::with_capacity((radial_rings * segments * 6) as usize);

    for ring in 0..=radial_rings {
        let rt = ring as f32 / radial_rings as f32;
        let r = r_inner + (r_outer - r_inner) * rt;
        for seg in 0..=segments {
            let st = seg as f32 / segments as f32;
            let (sin_a, cos_a) = ops::sin_cos(TAU * st);
            positions.push([r * cos_a, 0.0, r * sin_a]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([st, rt]);
            colors.push([1.0, 1.0, 1.0, 1.0]);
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

pub(crate) fn waterfall_curtain_mesh(
    top_width: f32,
    bottom_width: f32,
    drop_height: f32,
    outward_bow: f32,
    cols: u32,
    rows: u32,
) -> Mesh {
    let stride = cols + 1;
    let v_count = ((rows + 1) * stride) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);
    let mut colors = Vec::with_capacity(v_count);
    let mut indices = Vec::with_capacity((cols * rows * 6) as usize);

    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        let y = -drop_height * (0.04 * v + 0.96 * ops::powf(v, 1.18));
        let z_arc = outward_bow * ops::sin_cos(v * 1.38).0;
        let dy_dv = -drop_height * (0.04 + 0.96 * 1.18 * ops::powf(v.max(1e-3), 0.18));
        let dz_dv = outward_bow * 1.38 * ops::sin_cos(v * 1.38).1;
        let width = top_width + (bottom_width - top_width) * ops::powf(v, 0.85);

        for col in 0..=cols {
            let u = col as f32 / cols as f32;
            let s = u * 2.0 - 1.0;
            let x = 0.5 * width * s;
            let z_cup = 0.65 * (1.0 - s * s);
            let dz_dx = if width > 1e-3 { -2.6 * s / width } else { 0.0 };
            let tang_u = Vec3::new(1.0, 0.0, dz_dx);
            let tang_v = Vec3::new(0.0, dy_dv, dz_dv);
            let nrm = tang_u.cross(tang_v).normalize_or_zero();
            let outward_nrm = if nrm.z >= 0.0 { nrm } else { -nrm };

            positions.push([x, y, z_arc + z_cup]);
            normals.push(outward_nrm.to_array());
            uvs.push([u, v]);
            colors.push([1.0, 1.0, 1.0, 1.0]);
        }
    }

    for row in 0..rows {
        let row0 = row * stride;
        let row1 = row0 + stride;
        for col in 0..cols {
            let tl = row0 + col;
            let tr = tl + 1;
            let bl = row1 + col;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, bl, tr, tr, bl, br]);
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

pub(crate) fn waterfall_spray_sheet_mesh(
    width: f32,
    height: f32,
    bow: f32,
    cols: u32,
    rows: u32,
) -> Mesh {
    let stride = cols + 1;
    let v_count = ((rows + 1) * stride) as usize;
    let mut positions = Vec::with_capacity(v_count);
    let mut normals = Vec::with_capacity(v_count);
    let mut uvs = Vec::with_capacity(v_count);
    let mut colors = Vec::with_capacity(v_count);
    let mut indices = Vec::with_capacity((cols * rows * 6) as usize);

    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        let y = 0.5 * height * (1.0 - 2.0 * v);
        let flare = 1.0 + 0.34 * v;
        let z_v = 1.15 * ops::sin_cos(PI * v).0;
        let dz_dv = 1.15 * PI * ops::sin_cos(PI * v).1;
        let dy_dv = -height;

        for col in 0..=cols {
            let u = col as f32 / cols as f32;
            let s = u * 2.0 - 1.0;
            let w_here = width * flare;
            let x = 0.5 * w_here * s;
            let z_u = bow * (1.0 - s * s);
            let dz_dx = if w_here > 1e-3 {
                -4.0 * bow * s / w_here
            } else {
                0.0
            };
            let tang_u = Vec3::new(1.0, 0.0, dz_dx);
            let tang_v = Vec3::new(0.0, dy_dv, dz_dv);
            let nrm = tang_u.cross(tang_v).normalize_or_zero();
            let outward_nrm = if nrm.z >= 0.0 { nrm } else { -nrm };

            positions.push([x, y, z_u + z_v]);
            normals.push(outward_nrm.to_array());
            uvs.push([u, v]);
            colors.push([1.0, 1.0, 1.0, 1.0]);
        }
    }

    for row in 0..rows {
        let row0 = row * stride;
        let row1 = row0 + stride;
        for col in 0..cols {
            let tl = row0 + col;
            let tr = tl + 1;
            let bl = row1 + col;
            let br = bl + 1;
            indices.extend_from_slice(&[tl, bl, tr, tr, bl, br]);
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

pub(crate) struct WaterfallKit<'a> {
    pub(crate) ico_mesh: &'a Handle<Mesh>,
    pub(crate) wet_stone_mat: &'a Handle<StandardMaterial>,
    pub(crate) moss_mat: &'a Handle<StandardMaterial>,
    pub(crate) clover_mat: &'a Handle<StandardMaterial>,
}

pub(crate) fn spawn_cascading_waterfalls(
    commands: &mut Commands,
    waterfall_degs: &[f32],
    _light_way: Vec3,
    kit: WaterfallKit<'_>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    water_materials: &mut Assets<WaterSurfaceMaterial>,
) {
    let main_curtain = meshes.add(waterfall_curtain_mesh(11.0, 15.2, 52.5, 4.7, 16, 24));
    let inner_curtain = meshes.add(waterfall_curtain_mesh(7.4, 10.8, 49.5, 5.5, 12, 18));
    let spray_sheet = meshes.add(waterfall_spray_sheet_mesh(20.5, 15.5, 3.6, 14, 10));
    let mist_orb = meshes.add(Sphere::new(1.0).mesh().uv(20, 14));

    let sluice_water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(16, 178, 228, 224),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.14,
        reflectance: 0.72,
        ..default()
    });
    let crest_foam_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(238, 248, 255, 178),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.46,
        reflectance: 0.28,
        ..default()
    });
    let droplet_glint_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(224, 246, 255, 54),
        emissive: LinearRgba::rgb(0.18, 0.28, 0.38),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });

    let width_scales = [0.88_f32, 1.12, 0.96, 1.16, 0.91];

    for (idx, &deg) in waterfall_degs.iter().enumerate() {
        let w_scale = width_scales[idx % width_scales.len()];
        let (sin_d, cos_d) = ops::sin_cos(deg.to_radians());
        let dir2 = Vec2::new(cos_d, sin_d);
        let center_offset = WORLD_SIZE / 2.0 + dir2 * 239.2;
        let rel = center_offset - WORLD_SIZE / 2.0;
        let rim = Vec3::new(rel.x, 0.0, -rel.y);
        let yaw = ops::atan2(cos_d, -sin_d);

        let phase_base = idx as f32 * 1.73;
        let outer_wf_mat = water_materials.add(WaterSurfaceMaterial::waterfall(phase_base, 0.94));
        let inner_wf_mat =
            water_materials.add(WaterSurfaceMaterial::waterfall(phase_base + 2.4, 0.74));
        let sheet_mist_mat =
            water_materials.add(WaterSurfaceMaterial::waterfall_mist(phase_base + 0.6, 0.72));
        let plume_mist_mat =
            water_materials.add(WaterSurfaceMaterial::waterfall_mist(phase_base + 1.9, 0.54));
        let lip_mist_mat =
            water_materials.add(WaterSurfaceMaterial::waterfall_mist(phase_base + 3.1, 0.46));

        commands
            .spawn((
                Transform::from_translation(rim).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .with_children(|wf| {
                wf.spawn((
                    Mesh3d(kit.ico_mesh.clone()),
                    MeshMaterial3d(kit.wet_stone_mat.clone()),
                    Transform::from_xyz(0.0, -2.15, -1.55).with_scale(Vec3::new(
                        5.8 * w_scale,
                        1.45,
                        3.4,
                    )),
                ));
                wf.spawn((
                    Mesh3d(kit.ico_mesh.clone()),
                    MeshMaterial3d(sluice_water_mat.clone()),
                    Transform::from_xyz(0.0, -0.92, -1.15)
                        .with_rotation(Quat::from_rotation_x(0.24))
                        .with_scale(Vec3::new(4.8 * w_scale, 0.46, 3.1)),
                    NotShadowCaster,
                ));

                for side in [-1.0_f32, 1.0] {
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.wet_stone_mat.clone()),
                        Transform::from_xyz(side * 5.6 * w_scale, -1.35, -0.9)
                            .with_rotation(Quat::from_euler(
                                EulerRot::YXZ,
                                side * 0.26,
                                0.12,
                                -side * 0.18,
                            ))
                            .with_scale(Vec3::new(2.3, 1.85, 2.8)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.wet_stone_mat.clone()),
                        Transform::from_xyz(side * 4.9 * w_scale, -3.2, 0.55)
                            .with_rotation(Quat::from_rotation_z(-side * 0.24))
                            .with_scale(Vec3::new(1.95, 2.65, 2.1)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.moss_mat.clone()),
                        Transform::from_xyz(side * 5.9 * w_scale, 0.18, -1.15)
                            .with_scale(Vec3::new(2.55, 0.92, 2.45)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.clover_mat.clone()),
                        Transform::from_xyz(side * 4.8 * w_scale, -0.45, 0.65)
                            .with_scale(Vec3::new(1.65, 0.85, 1.55)),
                    ));
                }

                for k in 0..9 {
                    let u = (k as f32 / 8.0) * 2.0 - 1.0;
                    let arch_drop = (1.0 - u * u) * 0.95 + (k % 2) as f32 * 0.24;
                    let base_pos = Vec3::new(
                        u * 4.2 * w_scale,
                        -0.95 - arch_drop,
                        0.68 + (1.0 - u * u) * 0.92,
                    );
                    let feather = 0.68 + 0.34 * (1.0 - u.abs());
                    let base_scale =
                        Vec3::new(0.86 * feather * w_scale, 0.58 * feather, 1.18 * feather);
                    wf.spawn((
                        WaterfallLipRoller {
                            phase: phase_base + k as f32 * 0.85,
                            base_pos,
                            base_scale,
                        },
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(crest_foam_mat.clone()),
                        Transform::from_translation(base_pos)
                            .with_rotation(Quat::from_rotation_x(0.58))
                            .with_scale(base_scale),
                        NotShadowCaster,
                    ));
                }

                wf.spawn((
                    Mesh3d(mist_orb.clone()),
                    MeshMaterial3d(lip_mist_mat),
                    Transform::from_xyz(0.0, -1.6, 1.5).with_scale(Vec3::new(
                        5.8 * w_scale,
                        2.2,
                        2.8,
                    )),
                    NotShadowCaster,
                ));

                wf.spawn((
                    Mesh3d(main_curtain.clone()),
                    MeshMaterial3d(outer_wf_mat),
                    Transform::from_xyz(0.0, -1.05, 0.55).with_scale(Vec3::new(w_scale, 1.0, 1.0)),
                    NotShadowCaster,
                ));
                wf.spawn((
                    Mesh3d(inner_curtain.clone()),
                    MeshMaterial3d(inner_wf_mat),
                    Transform::from_xyz(0.0, -1.35, 0.95).with_scale(Vec3::new(w_scale, 1.0, 1.0)),
                    NotShadowCaster,
                ));

                wf.spawn((
                    WaterfallMistPuff {
                        phase: phase_base + 0.3,
                        base_pos: Vec3::new(0.0, -47.5, 5.6),
                        base_scale: Vec3::new(w_scale, 1.0, 1.0),
                    },
                    Mesh3d(spray_sheet.clone()),
                    MeshMaterial3d(sheet_mist_mat.clone()),
                    Transform::from_xyz(0.0, -47.5, 5.6).with_scale(Vec3::new(w_scale, 1.0, 1.0)),
                    NotShadowCaster,
                ));
                wf.spawn((
                    WaterfallMistPuff {
                        phase: phase_base + 1.8,
                        base_pos: Vec3::new(0.0, -51.5, 7.0),
                        base_scale: Vec3::new(1.18 * w_scale, 0.78, 1.05),
                    },
                    Mesh3d(spray_sheet.clone()),
                    MeshMaterial3d(sheet_mist_mat),
                    Transform::from_xyz(0.0, -51.5, 7.0)
                        .with_rotation(Quat::from_rotation_x(-0.28))
                        .with_scale(Vec3::new(1.18 * w_scale, 0.78, 1.05)),
                    NotShadowCaster,
                ));

                let wisp_specs: [(Vec3, Vec3); 5] = [
                    (
                        Vec3::new(0.0, -48.0, 5.2),
                        Vec3::new(9.2 * w_scale, 4.6, 5.8),
                    ),
                    (
                        Vec3::new(-6.2 * w_scale, -49.8, 4.8),
                        Vec3::new(6.8 * w_scale, 3.6, 4.6),
                    ),
                    (
                        Vec3::new(6.2 * w_scale, -49.6, 4.8),
                        Vec3::new(6.8 * w_scale, 3.6, 4.6),
                    ),
                    (
                        Vec3::new(-3.2 * w_scale, -43.5, 5.8),
                        Vec3::new(5.2 * w_scale, 4.2, 4.2),
                    ),
                    (
                        Vec3::new(3.4 * w_scale, -44.0, 5.8),
                        Vec3::new(5.2 * w_scale, 4.2, 4.2),
                    ),
                ];
                for (m_idx, (base_pos, base_scale)) in wisp_specs.into_iter().enumerate() {
                    wf.spawn((
                        WaterfallMistPuff {
                            phase: phase_base + m_idx as f32 * 1.15,
                            base_pos,
                            base_scale,
                        },
                        Mesh3d(mist_orb.clone()),
                        MeshMaterial3d(plume_mist_mat.clone()),
                        Transform::from_translation(base_pos).with_scale(base_scale),
                        NotShadowCaster,
                    ));
                }

                for d_idx in 0..4 {
                    let u = (d_idx as f32 / 3.0) * 2.0 - 1.0;
                    let base_pos = Vec3::new(
                        u * 5.0 * w_scale,
                        -41.5 - (d_idx % 2) as f32 * 3.2,
                        6.2 + (1.0 - u * u) * 0.8,
                    );
                    let base_scale = Vec3::new(2.2 * w_scale, 3.0, 1.8);
                    wf.spawn((
                        WaterfallMistPuff {
                            phase: phase_base + 4.1 + d_idx as f32 * 0.85,
                            base_pos,
                            base_scale,
                        },
                        Mesh3d(mist_orb.clone()),
                        MeshMaterial3d(droplet_glint_mat.clone()),
                        Transform::from_translation(base_pos).with_scale(base_scale),
                        NotShadowCaster,
                    ));
                }
            });
    }
}
