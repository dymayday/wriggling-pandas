use bevy::asset::{Asset, load_internal_asset, uuid_handle};
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

pub const SKY_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("a74c19e2-8b3d-4f6a-912c-5e8d0f4a2b19");
pub const OCEAN_SHADER_HANDLE: Handle<Shader> =
    uuid_handle!("c39e51d4-2f7a-4b8e-a401-6d9c3e7f8a21");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyDomeMaterial {
    #[uniform(0)]
    pub storm_params: Vec4,
    #[uniform(1)]
    pub vortex_params: Vec4,
}

impl Default for SkyDomeMaterial {
    fn default() -> Self {
        Self {
            storm_params: Vec4::new(0.0, 0.75, 0.0, 0.0),
            vortex_params: Vec4::new(0.58, 0.34, -0.74, 1.0),
        }
    }
}

impl Material for SkyDomeMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(SKY_SHADER_HANDLE)
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OceanMaterial {
    #[uniform(0)]
    pub ocean_params: Vec4,
    #[uniform(1)]
    pub wave_params: Vec4,
}

impl Default for OceanMaterial {
    fn default() -> Self {
        Self {
            ocean_params: Vec4::new(0.0, 0.75, 0.0, 0.0),
            wave_params: Vec4::new(1.0, 0.0, 0.4, 0.0),
        }
    }
}

impl Material for OceanMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Handle(OCEAN_SHADER_HANDLE)
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Resource, Default, Clone)]
pub struct TowerMaterialPalette {
    pub stress_ribs: [Handle<StandardMaterial>; 5],
    pub stress_floors: [Handle<StandardMaterial>; 5],
    pub stress_rims: [Handle<StandardMaterial>; 5],
    pub truss_tiers: [Handle<StandardMaterial>; 3],
    pub piston_bone: Handle<StandardMaterial>,
    pub piston_core: Handle<StandardMaterial>,
    pub louver: Handle<StandardMaterial>,
    pub damper_gold: Handle<StandardMaterial>,
    pub damper_tether: Handle<StandardMaterial>,
    pub crowns: [Handle<StandardMaterial>; 3],
    pub basalt_rock: Handle<StandardMaterial>,
    pub bridge_stone: Handle<StandardMaterial>,
    pub bridge_lantern: Handle<StandardMaterial>,
    pub foam: Handle<StandardMaterial>,
    pub waterfall: Handle<StandardMaterial>,
    pub wind_ribbon: Handle<StandardMaterial>,
    pub lightning: Handle<StandardMaterial>,
    pub spark: Handle<StandardMaterial>,
    pub debris: Handle<StandardMaterial>,
    pub splash: Handle<StandardMaterial>,
}

pub fn stress_bucket(stress: f32) -> usize {
    if stress >= 0.98 {
        4
    } else if stress >= 0.82 {
        3
    } else if stress >= 0.65 {
        2
    } else if stress >= 0.42 {
        1
    } else {
        0
    }
}

pub fn truss_bucket(strength: f32, stress: f32) -> usize {
    let level = strength * 0.6 + stress * 0.6;
    if level >= 0.85 {
        2
    } else if level >= 0.40 {
        1
    } else {
        0
    }
}

pub fn build_palette(materials: &mut Assets<StandardMaterial>) -> TowerMaterialPalette {
    let default_mat = materials.add(StandardMaterial::default());
    TowerMaterialPalette {
        stress_ribs: std::array::from_fn(|_| default_mat.clone()),
        stress_floors: std::array::from_fn(|_| default_mat.clone()),
        stress_rims: std::array::from_fn(|_| default_mat.clone()),
        truss_tiers: std::array::from_fn(|_| default_mat.clone()),
        piston_bone: default_mat.clone(),
        piston_core: default_mat.clone(),
        louver: default_mat.clone(),
        damper_gold: default_mat.clone(),
        damper_tether: default_mat.clone(),
        crowns: std::array::from_fn(|_| default_mat.clone()),
        basalt_rock: default_mat.clone(),
        bridge_stone: default_mat.clone(),
        bridge_lantern: default_mat.clone(),
        foam: default_mat.clone(),
        waterfall: default_mat.clone(),
        wind_ribbon: default_mat.clone(),
        lightning: default_mat.clone(),
        spark: default_mat.clone(),
        debris: default_mat.clone(),
        splash: default_mat,
    }
}

pub fn register_materials(app: &mut App) {
    if app.world().contains_resource::<Assets<Shader>>() {
        load_internal_asset!(
            app,
            SKY_SHADER_HANDLE,
            "shaders/sky.wgsl",
            Shader::from_wesl
        );
        load_internal_asset!(
            app,
            OCEAN_SHADER_HANDLE,
            "shaders/ocean.wgsl",
            Shader::from_wesl
        );
        app.add_plugins((
            MaterialPlugin::<SkyDomeMaterial>::default(),
            MaterialPlugin::<OceanMaterial>::default(),
        ));
    } else {
        app.init_resource::<Assets<SkyDomeMaterial>>()
            .init_resource::<Assets<OceanMaterial>>();
    }
    app.init_resource::<TowerMaterialPalette>();
}
