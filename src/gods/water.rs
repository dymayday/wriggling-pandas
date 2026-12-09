use std::f32::consts::TAU;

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

    pub(crate) fn blessing_cone(opacity: f32) -> Self {
        Self {
            water_params: Vec4::new(0.0, 2.0, 0.0, 0.0),
            sun_and_bridge: Vec4::new(0.0, 0.0, 0.0, opacity),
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

fn mist_puff_mesh(sun_dir: Vec3) -> Mesh {
    let mut mesh = Sphere::new(1.0).mesh().ico(2).unwrap();
    mesh.asset_usage = RenderAssetUsages::default();
    let sun = sun_dir.normalize_or_zero();
    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(bevy::mesh::VertexAttributeValues::Float32x3(normals)) => normals
            .iter()
            .map(|&n| {
                let nv = Vec3::from_array(n).normalize_or_zero();
                let up_t = ((nv.y + 0.55) / 1.45).clamp(0.0, 1.0);
                let sun_t = nv.dot(sun).max(0.0);
                let shadow_col = Vec3::new(0.32, 0.64, 0.94);
                let bright_col = Vec3::new(0.98, 1.00, 1.02);
                let c = shadow_col.lerp(bright_col, (up_t * 0.80 + sun_t * 0.25).clamp(0.0, 1.0));
                [c.x, c.y, c.z, 0.84]
            })
            .collect(),
        _ => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

pub(crate) struct WaterfallKit<'a> {
    pub(crate) block_mesh: &'a Handle<Mesh>,
    pub(crate) ico_mesh: &'a Handle<Mesh>,
    pub(crate) stone_mat: &'a Handle<StandardMaterial>,
    pub(crate) wet_stone_mat: &'a Handle<StandardMaterial>,
    pub(crate) moss_mat: &'a Handle<StandardMaterial>,
}

pub(crate) fn spawn_cascading_waterfalls(
    commands: &mut Commands,
    waterfall_degs: &[f32],
    light_way: Vec3,
    kit: WaterfallKit<'_>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    water_materials: &mut Assets<WaterSurfaceMaterial>,
) {
    let main_curtain = meshes.add(waterfall_curtain_mesh(11.4, 15.6, 51.0, 4.6, 16, 22));
    let inner_curtain = meshes.add(waterfall_curtain_mesh(7.8, 11.2, 48.5, 5.4, 12, 18));
    let mist_mesh = meshes.add(mist_puff_mesh(-light_way));

    let sluice_water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(22, 174, 220, 232),
        emissive: LinearRgba::rgb(0.04, 0.22, 0.34),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.14,
        reflectance: 0.68,
        ..default()
    });
    let crest_foam_mat = materials.add(StandardMaterial {
        base_color: Color::srgba_u8(246, 254, 255, 240),
        emissive: LinearRgba::rgb(0.38, 0.46, 0.54),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.36,
        ..default()
    });
    let mist_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(0.24, 0.34, 0.48),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.72,
        ..default()
    });

    for (idx, &deg) in waterfall_degs.iter().enumerate() {
        let (sin_d, cos_d) = ops::sin_cos(deg.to_radians());
        let dir2 = Vec2::new(cos_d, sin_d);
        let center_offset = WORLD_SIZE / 2.0 + dir2 * 239.2;
        let rel = center_offset - WORLD_SIZE / 2.0;
        let rim = Vec3::new(rel.x, 0.0, -rel.y);
        let yaw = ops::atan2(cos_d, -sin_d);

        let phase_base = idx as f32 * 1.73;
        let outer_wf_mat = water_materials.add(WaterSurfaceMaterial::waterfall(phase_base, 0.94));
        let inner_wf_mat =
            water_materials.add(WaterSurfaceMaterial::waterfall(phase_base + 2.4, 0.72));

        commands
            .spawn((
                Transform::from_translation(rim).with_rotation(Quat::from_rotation_y(yaw)),
                Visibility::default(),
            ))
            .with_children(|wf| {
                wf.spawn((
                    Mesh3d(kit.block_mesh.clone()),
                    MeshMaterial3d(kit.wet_stone_mat.clone()),
                    Transform::from_xyz(0.0, -2.3, -2.2).with_scale(Vec3::new(10.8, 2.8, 6.2)),
                ));
                wf.spawn((
                    Mesh3d(kit.block_mesh.clone()),
                    MeshMaterial3d(sluice_water_mat.clone()),
                    Transform::from_xyz(0.0, -1.05, -2.0).with_scale(Vec3::new(9.0, 0.65, 5.8)),
                    NotShadowCaster,
                ));

                for side in [-1.0_f32, 1.0] {
                    wf.spawn((
                        Mesh3d(kit.block_mesh.clone()),
                        MeshMaterial3d(kit.stone_mat.clone()),
                        Transform::from_xyz(side * 6.0, -0.85, -1.6)
                            .with_rotation(Quat::from_rotation_y(side * 0.12))
                            .with_scale(Vec3::new(2.8, 3.1, 6.4)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.block_mesh.clone()),
                        MeshMaterial3d(kit.wet_stone_mat.clone()),
                        Transform::from_xyz(side * 5.4, -3.4, 0.2)
                            .with_rotation(Quat::from_rotation_z(-side * 0.18))
                            .with_scale(Vec3::new(2.6, 4.2, 3.2)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.moss_mat.clone()),
                        Transform::from_xyz(side * 6.2, 0.85, -1.2)
                            .with_scale(Vec3::new(2.5, 1.35, 2.8)),
                    ));
                    wf.spawn((
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(kit.moss_mat.clone()),
                        Transform::from_xyz(side * 5.2, -0.8, 1.1)
                            .with_scale(Vec3::new(1.7, 1.2, 1.6)),
                    ));
                }

                for k in 0..5 {
                    let u = (k as f32 / 4.0) * 2.0 - 1.0;
                    let base_pos =
                        Vec3::new(u * 3.6, -1.05 - 0.15 * u.abs(), 0.75 + (1.0 - u * u) * 0.45);
                    let base_scale = Vec3::new(1.55 - 0.25 * u.abs(), 1.05, 1.25);
                    wf.spawn((
                        WaterfallLipRoller {
                            phase: phase_base + k as f32 * 1.15,
                            base_pos,
                            base_scale,
                        },
                        Mesh3d(kit.ico_mesh.clone()),
                        MeshMaterial3d(crest_foam_mat.clone()),
                        Transform::from_translation(base_pos).with_scale(base_scale),
                        NotShadowCaster,
                    ));
                }

                wf.spawn((
                    Mesh3d(main_curtain.clone()),
                    MeshMaterial3d(outer_wf_mat),
                    Transform::from_xyz(0.0, -1.1, 0.55),
                    NotShadowCaster,
                ));
                wf.spawn((
                    Mesh3d(inner_curtain.clone()),
                    MeshMaterial3d(inner_wf_mat),
                    Transform::from_xyz(0.0, -1.4, 0.95),
                    NotShadowCaster,
                ));

                let mist_specs: [(Vec3, Vec3); 9] = [
                    (Vec3::new(0.0, -49.2, 5.0), Vec3::new(7.4, 4.8, 5.8)),
                    (Vec3::new(-5.2, -48.6, 4.6), Vec3::new(5.8, 3.9, 4.6)),
                    (Vec3::new(5.2, -48.8, 4.6), Vec3::new(5.8, 3.9, 4.6)),
                    (Vec3::new(-3.0, -45.6, 5.6), Vec3::new(4.8, 3.6, 4.2)),
                    (Vec3::new(3.1, -45.4, 5.5), Vec3::new(4.8, 3.6, 4.2)),
                    (Vec3::new(0.0, -43.2, 5.8), Vec3::new(4.2, 3.2, 3.8)),
                    (Vec3::new(-8.2, -50.6, 4.0), Vec3::new(4.4, 2.9, 3.6)),
                    (Vec3::new(8.2, -50.4, 4.0), Vec3::new(4.4, 2.9, 3.6)),
                    (Vec3::new(0.0, -52.2, 4.4), Vec3::new(5.2, 3.0, 4.2)),
                ];
                for (m_idx, (base_pos, base_scale)) in mist_specs.into_iter().enumerate() {
                    wf.spawn((
                        WaterfallMistPuff {
                            phase: phase_base + m_idx as f32 * 0.92,
                            base_pos,
                            base_scale,
                        },
                        Mesh3d(mist_mesh.clone()),
                        MeshMaterial3d(mist_mat.clone()),
                        Transform::from_translation(base_pos).with_scale(base_scale),
                        NotShadowCaster,
                    ));
                }
            });
    }
}
