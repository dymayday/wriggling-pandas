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
            sun_params: Vec4::new(0.0, -0.098, -0.9952, 1.0),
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
    if !behind_scene {
        if pos.z + reach >= -265.0 {
            if ray_point_distance(eye, pos, Vec3::new(0.0, -24.0, 0.0)) <= 278.0 + reach {
                return false;
            }
            let dy = eye.y - pos.y;
            if dy <= 1.0 {
                return false;
            }
            let t_keel = (eye.y + 56.0) / dy;
            if (0.0..=1.0).contains(&t_keel) {
                let hit_keel = eye + (pos - eye) * t_keel;
                if Vec2::new(hit_keel.x, hit_keel.z).length() <= 268.0 + reach {
                    return false;
                }
            }
        }
    } else if pos.y + reach >= -138.0 {
        for sample in -8..=8 {
            let ang = (sample as f32 * 8.5).to_radians();
            let (s, c) = ops::sin_cos(ang);
            let arc_pt = Vec3::new(
                328.0 * s,
                86.0 + 36.0 * ops::powf(c.max(0.0), 1.35),
                -62.0 - 260.0 * c,
            );
            if ray_point_distance(eye, pos, arc_pt) <= 104.0 + reach {
                return false;
            }
        }
        if ray_point_distance(eye, pos, Vec3::new(0.0, 56.0, -1720.0)) <= 165.0 + reach {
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
    let colors: Vec<[f32; 4]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(normals)) => normals
            .iter()
            .map(|&n| {
                let nv = Vec3::from_array(n).normalize_or_zero();
                let up_t = ((nv.y + 0.52) / 1.42).clamp(0.0, 1.0);
                let up_smooth = up_t * up_t * (3.0 - 2.0 * up_t);
                let sun_kiss = nv.dot(sun).max(0.0);
                let base_periwinkle = Vec3::new(0.32, 0.53, 0.88);
                let mid_azure_pearl = Vec3::new(0.76, 0.86, 0.99);
                let top_warm_ivory = Vec3::new(1.04, 1.00, 0.93);
                let rim_golden = Vec3::new(1.06, 0.95, 0.78);
                let body = base_periwinkle
                    .lerp(mid_azure_pearl, (up_smooth * 1.32).min(1.0))
                    .lerp(top_warm_ivory, up_smooth.powi(2));
                let lit = body.lerp(rim_golden, 0.30 * sun_kiss * up_smooth);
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
        base_color: Color::WHITE,
        emissive: LinearRgba::rgb(0.13, 0.22, 0.40),
        perceptual_roughness: 0.90,
        reflectance: 0.14,
        ..default()
    });
    let far_cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.98, 1.0),
        emissive: LinearRgba::rgb(0.15, 0.25, 0.44),
        perceptual_roughness: 0.92,
        reflectance: 0.10,
        ..default()
    });

    spawn_cumulus_cloud_sea(
        commands,
        eye,
        far,
        &puff_mesh,
        &near_cloud_mat,
        &far_cloud_mat,
    );
    spawn_celestial_citadel(commands, &puff_mesh, &far_cloud_mat, meshes, materials);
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
    let base_yaw = rng.random_range(-0.35..0.35);
    puffs.push((
        heart + Vec3::new(0.0, 0.22 * size * tallness, 0.0),
        Quat::from_rotation_y(base_yaw),
        Vec3::new(size * 0.96, size * 0.86 * tallness, size * 0.90),
    ));
    for side in [-1.0_f32, 1.0] {
        let shoulder = size * rng.random_range(0.72..0.94);
        puffs.push((
            heart
                + Vec3::new(
                    side * size * rng.random_range(0.62..0.90),
                    0.02 * size * tallness,
                    rng.random_range(-0.26..0.26) * size,
                ),
            Quat::from_euler(EulerRot::YXZ, base_yaw + side * 0.2, 0.0, -side * 0.08),
            Vec3::new(shoulder * 0.98, shoulder * 0.78 * tallness, shoulder * 0.88),
        ));
        let flank = size * rng.random_range(0.52..0.72);
        puffs.push((
            heart
                + Vec3::new(
                    side * size * rng.random_range(1.16..1.52),
                    -0.16 * size * tallness,
                    rng.random_range(-0.30..0.30) * size,
                ),
            Quat::from_rotation_y(base_yaw - side * 0.18),
            Vec3::new(flank * 1.02, flank * 0.66 * tallness, flank * 0.86),
        ));
    }
    for k in 0..4 {
        let ang = k as f32 * 1.57 + rng.random_range(-0.4..0.4);
        let (s, c) = ops::sin_cos(ang);
        let turret = size * rng.random_range(0.50..0.76);
        let lift = if k < 2 {
            rng.random_range(0.34..0.58)
        } else {
            rng.random_range(-0.12..0.22)
        };
        puffs.push((
            heart
                + Vec3::new(
                    c * size * rng.random_range(0.30..0.78),
                    lift * size * tallness,
                    s * size * rng.random_range(0.22..0.56),
                ),
            Quat::from_rotation_y(ang * 0.35),
            Vec3::new(turret * 0.95, turret * 0.88 * tallness, turret * 0.90),
        ));
    }
    puffs
}

fn spawn_cumulus_cloud_sea(
    commands: &mut Commands,
    eye: Vec3,
    far: f32,
    puff_mesh: &Handle<Mesh>,
    near_mat: &Handle<StandardMaterial>,
    far_mat: &Handle<StandardMaterial>,
) {
    let mut rng = StdRng::seed_from_u64(23);

    for idx in 0..16 {
        let u = (idx as f32 / 15.0) * 2.0 - 1.0;
        let center_dip = (1.0 - (u.abs() / 0.55).min(1.0)) * 78.0;
        let z = -640.0 - (1.0 - u * u) * 320.0 - (idx % 3) as f32 * 85.0;
        let x = u * 920.0 + rng.random_range(-35.0..35.0);
        let y = -258.0 - center_dip - (idx % 2) as f32 * 24.0;
        let size = rng.random_range(70.0..98.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.84);
        try_spawn_cluster(commands, eye, far, puff_mesh, near_mat, &puffs);
    }

    let mut under_sea = 0;
    let mut tries = 0;
    while under_sea < 20 && tries < 3000 {
        tries += 1;
        let z: f32 = rng.random_range(-1700.0..-285.0);
        let depth_factor = ((-z) / 880.0).clamp(0.75, 1.90);
        let spread = 660.0 * depth_factor;
        let heart = Vec3::new(
            rng.random_range(-spread..spread),
            rng.random_range(-440.0..-240.0),
            z,
        );
        let size = rng.random_range(58.0..96.0) * depth_factor.sqrt();
        let puffs = build_cumulus_cluster(&mut rng, heart, size, 0.84);
        if try_spawn_cluster(commands, eye, far, puff_mesh, near_mat, &puffs) {
            under_sea += 1;
        }
    }

    for side in [-1.0_f32, 1.0] {
        for slot in 0..4 {
            let z = 145.0 - slot as f32 * 130.0;
            let x = side * (358.0 + slot as f32 * 40.0);
            let y = -242.0 - slot as f32 * 16.0;
            let size = 64.0 + slot as f32 * 6.0;
            let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.88);
            try_spawn_cluster(commands, eye, far, puff_mesh, near_mat, &puffs);
        }
    }

    for band in 0..18 {
        let u = (band as f32 / 17.0) * 2.0 - 1.0;
        let center_dip = (1.0 - (u.abs() / 0.44).min(1.0)) * 175.0;
        let z = -1480.0 - (1.0 - u * u * 0.5) * 480.0 - (band % 3) as f32 * 140.0;
        let x = u * (-z) * 0.68;
        let y = -255.0 - center_dip + u.abs() * 48.0 - (band % 2) as f32 * 22.0;
        let size = rng.random_range(105.0..145.0);
        let puffs = build_cumulus_cluster(&mut rng, Vec3::new(x, y, z), size, 0.90);
        try_spawn_cluster(commands, eye, far, puff_mesh, far_mat, &puffs);
    }

    for side in [-1.0_f32, 1.0] {
        let mut flank = 0;
        let mut f_tries = 0;
        while flank < 8 && f_tries < 2000 {
            f_tries += 1;
            let z: f32 = rng.random_range(-3400.0..-1600.0);
            let min_x = (-z) * 0.30 + 190.0;
            let max_x = (-z) * 0.72 + 260.0;
            let heart = Vec3::new(
                side * rng.random_range(min_x..max_x),
                rng.random_range(-145.0..56.0),
                z,
            );
            let size = rng.random_range(112.0..176.0);
            let puffs = build_cumulus_cluster(&mut rng, heart, size, 0.98);
            if try_spawn_cluster(commands, eye, far, puff_mesh, far_mat, &puffs) {
                flank += 1;
            }
        }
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
        base_color: Color::srgb_u8(126, 144, 192),
        emissive: LinearRgba::rgb(0.05, 0.09, 0.18),
        perceptual_roughness: 0.84,
        reflectance: 0.22,
        ..default()
    });
    let ivory_palace = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(250, 244, 232),
        emissive: LinearRgba::rgb(0.18, 0.16, 0.11),
        perceptual_roughness: 0.48,
        reflectance: 0.38,
        ..default()
    });
    let palace_gold = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 206, 76),
        emissive: LinearRgba::rgb(0.42, 0.28, 0.06),
        metallic: 0.80,
        perceptual_roughness: 0.26,
        ..default()
    });
    let halo_glow = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 228, 116),
        emissive: LinearRgba::rgb(1.75, 1.28, 0.42),
        perceptual_roughness: 0.26,
        ..default()
    });
    let golden_window = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(255, 234, 148),
        emissive: LinearRgba::rgb(2.10, 1.55, 0.48),
        perceptual_roughness: 0.22,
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
            radius_top: 92.0,
            radius_bottom: 58.0,
            height: 32.0,
        }
        .mesh()
        .resolution(14)
        .build(),
    ));
    let crag_lower = meshes.add(faceted_sky_mesh(
        Cone::new(58.0, 52.0).mesh().resolution(12).build(),
    ));
    let main_halo = meshes.add(faceted_sky_mesh(
        Torus::new(104.0, 108.2)
            .mesh()
            .minor_resolution(8)
            .major_resolution(48)
            .build(),
    ));
    let inner_halo = meshes.add(faceted_sky_mesh(
        Torus::new(76.0, 78.6)
            .mesh()
            .minor_resolution(8)
            .major_resolution(44)
            .build(),
    ));

    let origin = Vec3::new(0.0, -34.0, -1720.0);
    commands
        .spawn((
            CelestialCitadel,
            Transform::from_translation(origin).with_scale(Vec3::splat(0.92)),
            Visibility::default(),
        ))
        .with_children(|cit| {
            cit.spawn((
                Mesh3d(crag_upper),
                MeshMaterial3d(crag_mat.clone()),
                Transform::from_xyz(0.0, -16.0, 0.0),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(crag_lower),
                MeshMaterial3d(crag_mat),
                Transform::from_xyz(0.0, -58.0, 0.0).with_rotation(Quat::from_rotation_x(PI)),
                NotShadowCaster,
            ));

            for k in 0..9 {
                let t = (k as f32 / 8.0) * 2.0 - 1.0;
                let x = t * 136.0;
                let z = 26.0 - t.abs() * 34.0;
                let y = -22.0 - (k % 2) as f32 * 9.0;
                let w = 48.0 - t.abs() * 14.0;
                cit.spawn((
                    Mesh3d(puff_mesh.clone()),
                    MeshMaterial3d(cloud_mat.clone()),
                    Transform::from_xyz(x, y, z).with_scale(Vec3::new(w * 1.15, w * 0.84, w)),
                    NotShadowCaster,
                ));
            }

            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 8.0, 0.0).with_scale(Vec3::new(74.0, 16.0, 74.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 17.2, 0.0).with_scale(Vec3::new(76.5, 2.5, 76.5)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 30.0, 0.0).with_scale(Vec3::new(46.0, 24.0, 46.0)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 43.0, 0.0).with_scale(Vec3::new(48.5, 2.5, 48.5)),
                NotShadowCaster,
            ));

            cit.spawn((
                Mesh3d(cyl12.clone()),
                MeshMaterial3d(ivory_palace.clone()),
                Transform::from_xyz(0.0, 72.0, 0.0).with_scale(Vec3::new(17.5, 58.0, 17.5)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(cone12.clone()),
                MeshMaterial3d(palace_gold.clone()),
                Transform::from_xyz(0.0, 126.0, 0.0).with_scale(Vec3::new(20.5, 52.0, 20.5)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(halo_glow.clone()),
                Transform::from_xyz(0.0, 156.0, 0.0)
                    .with_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, 0.78, 0.78))
                    .with_scale(Vec3::splat(7.8)),
                NotShadowCaster,
            ));

            for k in 0..5 {
                let ang = (k as f32 / 4.0 - 0.5) * 1.4;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(golden_window.clone()),
                    Transform::from_xyz(45.8 * s, 30.0, 45.8 * c)
                        .with_rotation(Quat::from_rotation_y(ang))
                        .with_scale(Vec3::new(3.8, 12.0, 1.6)),
                    NotShadowCaster,
                ));
            }
            for k in 0..3 {
                let ang = (k as f32 - 1.0) * 0.55;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(golden_window.clone()),
                    Transform::from_xyz(17.4 * s, 74.0, 17.4 * c)
                        .with_rotation(Quat::from_rotation_y(ang))
                        .with_scale(Vec3::new(3.2, 18.0, 1.6)),
                    NotShadowCaster,
                ));
            }

            for &(x, z, h, r, roof_h) in &[
                (-26.0_f32, 16.0_f32, 68.0_f32, 7.6_f32, 34.0_f32),
                (26.0, 16.0, 68.0, 7.6, 34.0),
                (-48.0, 10.0, 48.0, 8.4, 28.0),
                (48.0, 10.0, 48.0, 8.4, 28.0),
                (-66.0, -4.0, 32.0, 7.2, 22.0),
                (66.0, -4.0, 32.0, 7.2, 22.0),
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
                        r * 1.22,
                        roof_h,
                        r * 1.22,
                    )),
                    NotShadowCaster,
                ));
            }

            let halo_rot = Quat::from_rotation_x(0.22);
            cit.spawn((
                Mesh3d(main_halo),
                MeshMaterial3d(halo_glow.clone()),
                Transform::from_xyz(0.0, 114.0, -6.0)
                    .with_rotation(halo_rot)
                    .with_scale(Vec3::new(1.36, 1.0, 0.62)),
                NotShadowCaster,
            ));
            cit.spawn((
                Mesh3d(inner_halo),
                MeshMaterial3d(halo_glow.clone()),
                Transform::from_xyz(0.0, 114.0, -6.0)
                    .with_rotation(halo_rot)
                    .with_scale(Vec3::new(1.36, 1.0, 0.62)),
                NotShadowCaster,
            ));
            for k in 0..8 {
                let ang = k as f32 * TAU / 8.0;
                let (s, c) = ops::sin_cos(ang);
                cit.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(halo_glow.clone()),
                    Transform::from_xyz(144.0 * c, 114.0 - 14.0 * s, -6.0 + 66.0 * s)
                        .with_rotation(Quat::from_euler(EulerRot::YXZ, ang, 0.78, 0.78))
                        .with_scale(Vec3::splat(if k % 2 == 0 { 4.2 } else { 2.8 })),
                    NotShadowCaster,
                ));
            }
        });
}
