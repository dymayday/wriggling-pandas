use std::f32::consts::{PI, TAU};

use bevy::asset::{Asset, RenderAssetUsages, load_internal_asset, uuid_handle};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::math::ops;
use bevy::mesh::VertexAttributeValues;
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

const SKY_SHADER_HANDLE: Handle<Shader> = uuid_handle!("9b74c5e2-3d18-4f8a-9c61-7e42a1b08d53");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct SkyDomeMaterial {
    #[uniform(0)]
    pub(crate) sun_params: Vec4,
}

impl Default for SkyDomeMaterial {
    fn default() -> Self {
        Self {
            sun_params: Vec4::new(0.0, -0.1130, -0.9936, 1.0),
        }
    }
}

impl Material for SkyDomeMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SKY_SHADER_HANDLE)
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
pub(crate) struct Cloud;

#[derive(Component)]
pub(crate) struct SkyDome;

#[derive(Component)]
pub(crate) struct CelestialCitadel;

pub(crate) fn register_sky(app: &mut App) {
    if app.world().contains_resource::<Assets<Shader>>() {
        load_internal_asset!(app, SKY_SHADER_HANDLE, "sky.wgsl", Shader::from_wesl);
        app.add_plugins(MaterialPlugin::<SkyDomeMaterial>::default());
    } else {
        app.init_resource::<Assets<SkyDomeMaterial>>();
    }
}

fn ray_point_distance(ray_start: Vec3, ray_end: Vec3, target: Vec3) -> f32 {
    let seg = ray_end - ray_start;
    let len2 = seg.length_squared();
    if len2 <= 1e-6 {
        return ray_start.distance(target);
    }
    let t = ((target - ray_start).dot(seg) / len2).clamp(0.0, 1.0);
    (ray_start + seg * t).distance(target)
}

pub(crate) fn cloud_puff_is_sightline_safe(eye: Vec3, far: f32, pos: Vec3, reach: f32) -> bool {
    if eye.distance(pos) + reach >= far - 120.0 {
        return false;
    }
    let sub_island = pos.y + reach < -152.0;
    let behind_scene = pos.z + reach < -620.0;
    if !sub_island && !behind_scene {
        return false;
    }
    if eye.z - pos.z > 50.0 {
        let t_z0 = eye.z / (eye.z - pos.z);
        let hit_z0 = eye + (pos - eye) * t_z0;
        let reach_z0 = reach * t_z0;
        if hit_z0.x.abs() <= 274.0 + reach_z0 && hit_z0.y <= -12.0 + reach_z0 {
            return false;
        }
    }
    if !behind_scene {
        if pos.z + reach >= -265.0 {
            if ray_point_distance(eye, pos, Vec3::new(0.0, -24.0, 0.0)) <= 292.0 + reach {
                return false;
            }
            let dy = eye.y - pos.y;
            if dy <= 1.0 {
                return false;
            }
            let t_keel = (eye.y + 56.0) / dy;
            if (0.0..=1.0).contains(&t_keel) {
                let hit_keel = eye + (pos - eye) * t_keel;
                if Vec2::new(hit_keel.x, hit_keel.z).length() <= 284.0 + reach {
                    return false;
                }
            }
        }
    } else if pos.y + reach >= -172.0 {
        let seg = pos - eye;
        let len2 = seg.length_squared().max(1e-6);
        for sample in -9..=9 {
            let ang = (sample as f32 * 7.8).to_radians();
            let (s, c) = ops::sin_cos(ang);
            let arc_pt = Vec3::new(
                290.0 * s,
                54.0 + 23.0 * ops::powf(c.max(0.0), 1.35),
                -50.0 - 246.0 * c,
            );
            let deity_crown = arc_pt + Vec3::Y * 14.0;
            let t = ((deity_crown - eye).dot(seg) / len2).clamp(0.0, 1.0);
            let closest = eye + seg * t;
            let clearance = if closest.y >= arc_pt.y - 12.0 {
                58.0
            } else {
                24.0
            };
            if closest.distance(deity_crown) <= clearance + reach {
                return false;
            }
        }
        if ray_point_distance(eye, pos, Vec3::new(0.0, -10.0, -1620.0)) <= 136.0 + reach {
            return false;
        }
    }
    true
}

fn inverted_sky_sphere_mesh(radius: f32) -> Mesh {
    let mut mesh = Sphere::new(radius).mesh().uv(64, 36);
    mesh.asset_usage = RenderAssetUsages::default();
    if let Some(bevy::mesh::Indices::U32(indices)) = mesh.indices_mut() {
        for tri in indices.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    } else if let Some(bevy::mesh::Indices::U16(indices)) = mesh.indices_mut() {
        for tri in indices.as_chunks_mut::<3>().0 {
            tri.swap(1, 2);
        }
    }
    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    {
        for n in normals.iter_mut() {
            n[0] = -n[0];
            n[1] = -n[1];
            n[2] = -n[2];
        }
    }
    mesh
}

fn cumulus_puff_mesh(sun_dir: Vec3) -> Mesh {
    let mut mesh = Sphere::new(1.0).mesh().ico(3).unwrap();
    mesh.asset_usage = RenderAssetUsages::default();
    let sun = sun_dir.normalize_or_zero();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            let orig_y = p[1];
            if orig_y < -0.16 {
                let depth = (-0.16 - orig_y).clamp(0.0, 0.84);
                let flare = 1.0 + 0.08 * (depth / 0.84);
                p[0] *= flare;
                p[2] *= flare;
                p[1] = -0.16 - depth * 0.22;
            } else {
                let dome = ((orig_y + 0.16) / 1.16).clamp(0.0, 1.0);
                let crown_taper = 1.0 - 0.05 * dome * dome;
                p[0] *= crown_taper;
                p[2] *= crown_taper;
            }
            let len = Vec3::from_array(*p).length();
            if len > 1.0 {
                p[0] /= len;
                p[1] /= len;
                p[2] /= len;
            }
        }
    }

    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    {
        for n in normals.iter_mut() {
            let mut nv = Vec3::from_array(*n).normalize_or_zero();
            if nv.y < -0.16 {
                let flat_t = ((-0.16 - nv.y) / 0.72).clamp(0.0, 1.0);
                nv = nv.lerp(Vec3::NEG_Y, flat_t * 0.74).normalize_or_zero();
                *n = nv.to_array();
            }
        }
    }

    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(normals)) => normals
            .iter()
            .map(|&n| {
                let nv = Vec3::from_array(n).normalize_or_zero();
                let up_t = ((nv.y + 0.34) / 1.28).clamp(0.0, 1.0);
                let up_smooth = up_t * up_t * (3.0 - 2.0 * up_t);
                let sun_kiss = nv.dot(sun).max(0.0);
                let sun_rim = sun_kiss.powf(1.38);
                let base_lavender = Vec3::new(0.30, 0.43, 0.86);
                let mid_periwinkle = Vec3::new(0.60, 0.74, 0.99);
                let top_warm_ivory = Vec3::new(1.06, 1.01, 0.93);
                let rim_golden = Vec3::new(1.36, 0.98, 0.56);
                let body = base_lavender
                    .lerp(mid_periwinkle, (up_smooth * 1.20).min(1.0))
                    .lerp(top_warm_ivory, up_smooth.powf(1.75));
                let lit = body.lerp(
                    rim_golden,
                    (0.72 * sun_rim * (0.18 + 0.82 * up_smooth)).min(0.94),
                );
                [lit.x, lit.y, lit.z, 1.0]
            })
            .collect(),
        _ => Vec::new(),
    };
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

pub(crate) fn spawn_sky_clouds_and_citadel(
    commands: &mut Commands,
    eye: Vec3,
    far: f32,
    light_way: Vec3,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sky_materials: &mut Assets<SkyDomeMaterial>,
) {
    let sky_mesh = meshes.add(inverted_sky_sphere_mesh(far * 0.90));
    let sky_mat = sky_materials.add(SkyDomeMaterial::default());
    commands.spawn((
        SkyDome,
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::from_translation(Vec3::ZERO),
        NotShadowCaster,
        NoFrustumCulling,
    ));

    let puff_mesh = meshes.add(cumulus_puff_mesh(-light_way));
    let near_cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.98, 0.99, 1.0),
        emissive: LinearRgba::rgb(0.06, 0.09, 0.22),
        perceptual_roughness: 0.86,
        reflectance: 0.16,
        ..default()
    });
    let mid_cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.87, 1.0),
        emissive: LinearRgba::rgb(0.07, 0.11, 0.26),
        perceptual_roughness: 0.90,
        reflectance: 0.12,
        ..default()
    });
    let far_lavender_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.60, 0.70, 0.98),
        emissive: LinearRgba::rgb(0.09, 0.13, 0.31),
        perceptual_roughness: 0.93,
        reflectance: 0.08,
        ..default()
    });
    let horizon_fog_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.59, 0.95, 0.88),
        emissive: LinearRgba::rgb(0.11, 0.16, 0.35),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.95,
        reflectance: 0.06,
        ..default()
    });

    spawn_cumulus_cloud_sea(
        commands,
        eye,
        far,
        &puff_mesh,
        CloudMaterials {
            near: &near_cloud_mat,
            mid: &mid_cloud_mat,
            far: &far_lavender_mat,
            horizon_fog: &horizon_fog_mat,
        },
    );
    spawn_celestial_citadel(commands, &puff_mesh, &mid_cloud_mat, meshes, materials);
}

fn try_spawn_cluster(
    commands: &mut Commands,
    eye: Vec3,
    far: f32,
    puff_mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    puffs: &[(Vec3, Quat, Vec3)],
) -> bool {
    if !puffs
        .iter()
        .all(|&(pos, _, scale)| cloud_puff_is_sightline_safe(eye, far, pos, scale.max_element()))
    {
        return false;
    }
    for &(pos, rot, scale) in puffs {
        commands.spawn((
            Cloud,
            Mesh3d(puff_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(rot)
                .with_scale(scale),
            NotShadowCaster,
        ));
    }
    true
}

fn build_cumulus_cluster(
    rng: &mut StdRng,
    heart: Vec3,
    size: f32,
    tallness: f32,
) -> Vec<(Vec3, Quat, Vec3)> {
    let mut puffs = Vec::with_capacity(9);
    let base_yaw = rng.random_range(-0.42..0.42);
    let stretch_x = rng.random_range(1.02..1.38);
    let turret_bias = rng.random_range(-0.32..0.28);
    let base_y = heart.y - 0.30 * size * tallness;

    let main_sy = size * 0.96 * tallness;
    puffs.push((
        Vec3::new(
            heart.x + turret_bias * size * 0.36,
            base_y + 0.345 * main_sy,
            heart.z,
        ),
        Quat::from_rotation_y(base_yaw),
        Vec3::new(size * 1.06 * stretch_x, main_sy, size * 0.90),
    ));

    for side in [-1.0_f32, 1.0] {
        let shoulder = size * rng.random_range(0.70..0.98);
        let sh_sy = shoulder * rng.random_range(0.68..0.86) * tallness;
        puffs.push((
            Vec3::new(
                heart.x + side * size * rng.random_range(0.66..1.04) * stretch_x,
                base_y + 0.345 * sh_sy,
                heart.z + rng.random_range(-0.28..0.28) * size,
            ),
            Quat::from_rotation_y(base_yaw + side * rng.random_range(0.12..0.34)),
            Vec3::new(
                shoulder * rng.random_range(1.04..1.30),
                sh_sy,
                shoulder * rng.random_range(0.82..0.96),
            ),
        ));

        let flank = size * rng.random_range(0.52..0.80);
        let fl_sy = flank * rng.random_range(0.42..0.58) * tallness;
        puffs.push((
            Vec3::new(
                heart.x + side * size * rng.random_range(1.26..1.76) * stretch_x,
                base_y + 0.345 * fl_sy,
                heart.z + rng.random_range(-0.30..0.30) * size,
            ),
            Quat::from_rotation_y(base_yaw - side * rng.random_range(0.10..0.30)),
            Vec3::new(flank * rng.random_range(1.22..1.52), fl_sy, flank * 0.86),
        ));
    }

    for k in 0..4 {
        let ang = k as f32 * 1.57 + rng.random_range(-0.48..0.48);
        let (s, c) = ops::sin_cos(ang);
        let turret = size * rng.random_range(0.52..0.86);
        let height_mul = if k == 0 {
            rng.random_range(1.02..1.26)
        } else if k == 1 {
            rng.random_range(0.84..1.08)
        } else {
            rng.random_range(0.52..0.76)
        };
        let t_sy = turret * height_mul * tallness;
        puffs.push((
            Vec3::new(
                heart.x + c * size * rng.random_range(0.28..0.92),
                base_y + 0.345 * t_sy,
                heart.z + s * size * rng.random_range(0.18..0.56),
            ),
            Quat::from_rotation_y(ang * 0.38),
            Vec3::new(turret * rng.random_range(0.94..1.22), t_sy, turret * 0.90),
        ));
    }
    puffs
}

struct CloudMaterials<'a> {
    near: &'a Handle<StandardMaterial>,
    mid: &'a Handle<StandardMaterial>,
    far: &'a Handle<StandardMaterial>,
    horizon_fog: &'a Handle<StandardMaterial>,
}

fn spawn_cumulus_cloud_sea(
    commands: &mut Commands,
    eye: Vec3,
    far: f32,
    puff_mesh: &Handle<Mesh>,
    mats: CloudMaterials<'_>,
) {
    let mut rng = StdRng::seed_from_u64(23);

    for idx in 0..16 {
        let u = (idx as f32 / 15.0) * 2.0 - 1.0;
        let center_dip = (1.0 - (u.abs() / 0.72).min(1.0)) * 54.0;
        let z = -720.0 - (1.0 - u * u) * 320.0 - (idx % 3) as f32 * 82.0;
        let x = u * 920.0 + rng.random_range(-28.0..28.0);
        let y = -172.0 - center_dip - (idx % 2) as f32 * 18.0;
        let size = rng.random_range(64.0..88.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.74);
        try_spawn_cluster(commands, eye, far, puff_mesh, mats.mid, &puffs);
    }

    for gap_idx in 0..14 {
        let u = (gap_idx as f32 / 13.0) * 2.0 - 1.0;
        let z = -980.0 - (1.0 - u * u * 0.6) * 360.0 - (gap_idx % 2) as f32 * 110.0;
        let x = u * 780.0 + rng.random_range(-26.0..26.0);
        let y = -148.0 - (1.0 - u.abs()) * 32.0 - (gap_idx % 3) as f32 * 14.0;
        let size = rng.random_range(68.0..94.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.70);
        let mat = if gap_idx % 2 == 0 { mats.mid } else { mats.far };
        try_spawn_cluster(commands, eye, far, puff_mesh, mat, &puffs);
    }

    let mut under_sea = 0;
    let mut tries = 0;
    while under_sea < 22 && tries < 3600 {
        tries += 1;
        let z: f32 = rng.random_range(-1750.0..-320.0);
        let depth_factor = ((-z) / 880.0).clamp(0.75, 1.95);
        let min_flank = 0.30 * (eye.z - z) + 96.0;
        let spread = (760.0 * depth_factor).max(min_flank + 240.0);
        let x = rng.random_range(-spread..spread);
        if x.abs() < min_flank {
            continue;
        }
        let heart = Vec3::new(x, rng.random_range(-475.0..-278.0), z);
        let size = rng.random_range(56.0..92.0) * depth_factor.sqrt();
        let puffs = build_cumulus_cluster(&mut rng, heart, size, 0.80);
        let mat = if z < -1150.0 { mats.mid } else { mats.near };
        if try_spawn_cluster(commands, eye, far, puff_mesh, mat, &puffs) {
            under_sea += 1;
        }
    }

    for side in [-1.0_f32, 1.0] {
        for slot in 0..4 {
            let z = 110.0 - slot as f32 * 135.0;
            let x = side * (418.0 + slot as f32 * 40.0);
            let y = -284.0 - slot as f32 * 18.0;
            let size = 58.0 + slot as f32 * 6.0;
            let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.78);
            try_spawn_cluster(commands, eye, far, puff_mesh, mats.near, &puffs);
        }
    }

    for band in 0..18 {
        let u = (band as f32 / 17.0) * 2.0 - 1.0;
        let center_dip = (1.0 - (u.abs() / 0.72).min(1.0)) * 135.0;
        let z = -1580.0 - (1.0 - u * u * 0.5) * 520.0 - (band % 3) as f32 * 145.0;
        let x = u * (-z) * 0.70;
        let y = -255.0 - center_dip + u.abs() * 32.0 - (band % 2) as f32 * 22.0;
        let size = rng.random_range(96.0..132.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.72);
        try_spawn_cluster(commands, eye, far, puff_mesh, mats.far, &puffs);
    }

    for side in [-1.0_f32, 1.0] {
        let mut flank = 0;
        let mut f_tries = 0;
        while flank < 8 && f_tries < 2400 {
            f_tries += 1;
            let z: f32 = rng.random_range(-3450.0..-1750.0);
            let min_x = (-z) * 0.36 + 220.0;
            let max_x = (-z) * 0.74 + 270.0;
            let heart = Vec3::new(
                side * rng.random_range(min_x..max_x),
                rng.random_range(-295.0..-128.0),
                z,
            );
            let size = rng.random_range(96.0..168.0);
            let tall = rng.random_range(0.68..0.92);
            let puffs = build_cumulus_cluster(&mut rng, heart, size, tall);
            let mat = if z < -2450.0 {
                mats.horizon_fog
            } else {
                mats.far
            };
            if try_spawn_cluster(commands, eye, far, puff_mesh, mat, &puffs) {
                flank += 1;
            }
        }
    }

    for shelf in 0..16 {
        let u = (shelf as f32 / 15.0) * 2.0 - 1.0;
        let center_dip = (1.0 - (u.abs() / 0.76).min(1.0)) * 270.0;
        let z = -2480.0 - (1.0 - u * u * 0.45) * 640.0 - (shelf % 3) as f32 * 165.0;
        let x = u * (-z) * 0.72;
        let y = -395.0 - center_dip + u.abs() * 52.0 - (shelf % 2) as f32 * 28.0;
        let size = rng.random_range(128.0..186.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.64);
        try_spawn_cluster(commands, eye, far, puff_mesh, mats.horizon_fog, &puffs);
    }
}

fn faceted_sky_mesh(mesh: Mesh) -> Mesh {
    let mut flat = mesh.with_duplicated_vertices();
    flat.compute_flat_normals();
    flat
}

fn spawn_celestial_citadel(
    commands: &mut Commands,
    puff_mesh: &Handle<Mesh>,
    cloud_mat: &Handle<StandardMaterial>,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let crag_mat = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(126, 152, 208),
        perceptual_roughness: 0.84,
        reflectance: 0.22,
        ..default()
    });
    let ivory_palace = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(252, 246, 236),
        perceptual_roughness: 0.44,
        reflectance: 0.42,
        ..default()
    });
    let palace_gold = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 208, 72),
        emissive: LinearRgba::rgb(0.65, 0.42, 0.08),
        metallic: 0.86,
        perceptual_roughness: 0.22,
        ..default()
    });
    let halo_glow = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 224, 92),
        emissive: LinearRgba::rgb(13.5, 9.4, 1.8),
        perceptual_roughness: 0.16,
        ..default()
    });
    let spire_beacon = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(24.0, 19.0, 5.8),
        perceptual_roughness: 0.12,
        ..default()
    });
    let golden_window = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 232, 118),
        emissive: LinearRgba::rgb(12.5, 8.8, 1.9),
        perceptual_roughness: 0.16,
        ..default()
    });

    let cyl12 = meshes.add(faceted_sky_mesh(
        Cylinder::new(1.0, 1.0).mesh().resolution(12).build(),
    ));
    let cone12 = meshes.add(faceted_sky_mesh(
        Cone::new(1.0, 1.0).mesh().resolution(12).build(),
    ));
    let block = meshes.add(faceted_sky_mesh(Mesh::from(Cuboid::from_length(1.0))));
    let crag_upper = meshes.add(faceted_sky_mesh(
        ConicalFrustum {
            radius_top: 94.0,
            radius_bottom: 54.0,
            height: 20.0,
        }
        .mesh()
        .resolution(14)
        .build(),
    ));
    let crag_lower = meshes.add(faceted_sky_mesh(
        Cone::new(54.0, 22.0).mesh().resolution(12).build(),
    ));
    let main_halo = meshes.add(faceted_sky_mesh(
        Torus::new(106.0, 110.4)
            .mesh()
            .minor_resolution(8)
            .major_resolution(48)
            .build(),
    ));
    let inner_halo = meshes.add(faceted_sky_mesh(
        Torus::new(78.0, 80.8)
            .mesh()
            .minor_resolution(8)
            .major_resolution(44)
            .build(),
    ));

    let origin = Vec3::new(0.0, -32.0, -1620.0);
    commands
        .spawn((
            CelestialCitadel,
            Transform::from_translation(origin).with_scale(Vec3::splat(0.46)),
            Visibility::default(),
        ))
        .with_children(|cit| {
            cit.spawn((
                Mesh3d(crag_upper),
                MeshMaterial3d(crag_mat.clone()),
                Transform::from_xyz(0.0, -10.0, 0.0),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(crag_lower),
                MeshMaterial3d(crag_mat),
                Transform::from_xyz(0.0, -31.0, 0.0).with_rotation(Quat::from_rotation_x(PI)),
                NotShadowCaster,
            ));

            for k in 0..9 {
                let t = (k as f32 / 8.0) * 2.0 - 1.0;
                let x = t * 138.0;
                let z = 24.0 - t.abs() * 32.0;
                let y = -12.0 - (k % 2) as f32 * 5.0;
                let w = 36.0 - t.abs() * 10.0;
                cit.spawn((
                    Mesh3d(puff_mesh.clone()),
                    MeshMaterial3d(cloud_mat.clone()),
                    Transform::from_xyz(x, y, z).with_scale(Vec3::new(w * 1.28, w * 0.56, w)),
                    NotShadowCaster,
                ));
            }

            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 8.0, 0.0).with_scale(Vec3::new(76.0, 16.0, 76.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 17.2, 0.0).with_scale(Vec3::new(78.5, 2.5, 78.5)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 29.0, 0.0).with_scale(Vec3::new(48.0, 22.0, 48.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 41.0, 0.0).with_scale(Vec3::new(50.5, 2.5, 50.5)),
                NotShadowCaster,
            ));

            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 66.0, 0.0).with_scale(Vec3::new(18.0, 50.0, 18.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cone12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 111.0, 0.0).with_scale(Vec3::new(21.0, 42.0, 21.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(spire_beacon),
                Transform::from_xyz(0.0, 136.0, 0.0)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, 0.78, 0.78))
                    .with_scale(Vec3::splat(10.5)),
                NotShadowCaster,
            ));

            for k in 0..5 {
                let ang = (k as f32 / 4.0 - 0.5) * 1.4;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(golden_window.clone()),
                    Transform::from_xyz(47.8 * s, 29.0, 47.8 * c)
                        .with_rotation(Quat::from_rotation_y(ang))
                        .with_scale(Vec3::new(3.8, 11.5, 1.6)),
                    NotShadowCaster,
                ));
            }
            for k in 0..3 {
                let ang = (k as f32 - 1.0) * 0.55;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(golden_window.clone()),
                    Transform::from_xyz(17.9 * s, 68.0, 17.9 * c)
                        .with_rotation(Quat::from_rotation_y(ang))
                        .with_scale(Vec3::new(3.2, 16.0, 1.6)),
                    NotShadowCaster,
                ));
            }

            for &(x, z, h, r, roof_h) in &[
                (-27.0_f32, 16.0_f32, 60.0_f32, 7.8_f32, 30.0_f32),
                (27.0, 16.0, 60.0, 7.8, 30.0),
                (-50.0, 10.0, 44.0, 8.6, 25.0),
                (50.0, 10.0, 44.0, 8.6, 25.0),
                (-68.0, -4.0, 30.0, 7.4, 20.0),
                (68.0, -4.0, 30.0, 7.4, 20.0),
            ] {
                cit.spawn((
                    Mesh3d(cyl12.clone()),
                    MeshMaterial3d(ivory_palace.clone()),
                    Transform::from_xyz(x, 16.0 + 0.5 * h, z).with_scale(Vec3::new(r, h, r)),
                    NotShadowCaster,
                ));
                cit.spawn((
                    Mesh3d(cone12.clone()),
                    MeshMaterial3d(palace_gold.clone()),
                    Transform::from_xyz(x, 16.0 + h + 0.5 * roof_h, z).with_scale(Vec3::new(
                        r * 1.24,
                        roof_h,
                        r * 1.24,
                    )),
                    NotShadowCaster,
                ));
            }

            let halo_rot = Quat::from_rotation_x(0.20);
            cit.spawn((
                Mesh3d(main_halo),
                MeshMaterial3d(halo_glow.clone()),
                Transform::from_xyz(0.0, 100.0, -6.0)
                    .with_rotation(halo_rot)
                    .with_scale(Vec3::new(1.44, 1.0, 0.60)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(inner_halo),
                MeshMaterial3d(halo_glow.clone()),
                Transform::from_xyz(0.0, 100.0, -6.0)
                    .with_rotation(halo_rot)
                    .with_scale(Vec3::new(1.44, 1.0, 0.60)),
                NotShadowCaster,
            ));
            for k in 0..8 {
                let ang = k as f32 * TAU / 8.0;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(halo_glow.clone()),
                    Transform::from_xyz(154.0 * c, 100.0 - 13.0 * s, -6.0 + 65.0 * s)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, ang, 0.78, 0.78))
                        .with_scale(Vec3::splat(if k % 2 == 0 { 4.4 } else { 3.0 })),
                    NotShadowCaster,
                ));
            }
        });
}
