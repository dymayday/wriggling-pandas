use bevy::asset::{Asset, load_internal_asset, uuid_handle};
use bevy::pbr::{Material, MaterialPlugin};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};

use super::scene::{FOG_COLOR_RGB, FOG_END, VORTEX_DIR};

pub const SKY_SHADER_HANDLE: Handle<Shader> = uuid_handle!("a74c19e2-8b3d-4f6a-912c-5e8d0f4a2b19");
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
            vortex_params: Vec4::new(VORTEX_DIR.x, VORTEX_DIR.y, VORTEX_DIR.z, 1.0),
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
    #[uniform(2)]
    pub vortex_params: Vec4,
    #[uniform(3)]
    pub fog_params: Vec4,
}

impl Default for OceanMaterial {
    fn default() -> Self {
        Self {
            ocean_params: Vec4::new(0.0, 0.75, 0.0, 0.0),
            wave_params: Vec4::new(1.0, 0.0, 0.4, 0.0),
            vortex_params: Vec4::new(VORTEX_DIR.x, VORTEX_DIR.y, VORTEX_DIR.z, 1.0),
            fog_params: Vec4::new(FOG_COLOR_RGB[0], FOG_COLOR_RGB[1], FOG_COLOR_RGB[2], FOG_END),
        }
    }
}

impl Material for OceanMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Handle(OCEAN_SHADER_HANDLE)
    }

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
    let bone = Color::srgb(0.96, 0.95, 0.92);
    let dark = Color::srgb(0.09, 0.11, 0.15);

    let rib_glow = [
        LinearRgba::rgb(0.145, 0.138, 0.124),
        LinearRgba::rgb(0.14, 0.11, 0.07),
        LinearRgba::rgb(0.45, 0.28, 0.09),
        LinearRgba::rgb(1.45, 0.52, 0.08),
        LinearRgba::rgb(3.10, 0.78, 0.12),
    ];
    let stress_ribs = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: bone,
            emissive: rib_glow[i],
            perceptual_roughness: 0.40,
            ..default()
        })
    });

    let floor_glow = [
        LinearRgba::rgb(0.48, 0.12, 1.38),
        LinearRgba::rgb(0.68, 0.20, 1.78),
        LinearRgba::rgb(0.92, 0.28, 2.15),
        LinearRgba::rgb(1.60, 0.52, 0.16),
        LinearRgba::rgb(2.90, 0.74, 0.12),
    ];
    let stress_floors = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(0.18, 0.10, 0.48, 0.36),
            emissive: floor_glow[i],
            alpha_mode: AlphaMode::Blend,
            metallic: 0.0,
            perceptual_roughness: 0.24,
            ..default()
        })
    });

    let rim_glow = [
        LinearRgba::rgb(0.35, 0.85, 1.30),
        LinearRgba::rgb(0.50, 1.10, 1.70),
        LinearRgba::rgb(0.70, 1.40, 2.10),
        LinearRgba::rgb(1.10, 1.70, 2.40),
        LinearRgba::rgb(3.40, 1.10, 0.30),
    ];
    let stress_rims = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: dark,
            emissive: rim_glow[i],
            metallic: 0.2,
            perceptual_roughness: 0.30,
            ..default()
        })
    });

    let truss_glow = [
        LinearRgba::rgb(0.0, 1.05, 1.45),
        LinearRgba::rgb(0.02, 1.65, 2.30),
        LinearRgba::rgb(0.05, 2.30, 3.15),
    ];
    let truss_tiers = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.08, 0.10, 0.13),
            emissive: truss_glow[i],
            metallic: 0.25,
            perceptual_roughness: 0.34,
            ..default()
        })
    });

    let piston_bone = materials.add(StandardMaterial {
        base_color: bone,
        emissive: rib_glow[0],
        perceptual_roughness: 0.40,
        ..default()
    });
    let piston_core = materials.add(StandardMaterial {
        base_color: dark,
        emissive: LinearRgba::rgb(0.45, 2.30, 3.10),
        perceptual_roughness: 0.24,
        ..default()
    });
    let louver = materials.add(StandardMaterial {
        base_color: Color::srgba(0.72, 0.86, 0.94, 0.55),
        emissive: LinearRgba::rgb(0.14, 0.26, 0.34),
        alpha_mode: AlphaMode::Blend,
        metallic: 0.0,
        perceptual_roughness: 0.62,
        ..default()
    });
    let damper_gold = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.68, 0.16),
        emissive: LinearRgba::rgb(0.28, 0.13, 0.01),
        metallic: 0.34,
        perceptual_roughness: 0.20,
        ..default()
    });
    let damper_tether = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.13, 0.16),
        emissive: LinearRgba::rgb(0.35, 1.95, 2.65),
        perceptual_roughness: 0.30,
        ..default()
    });

    let crown_specs = [
        (
            Color::srgb(0.98, 0.72, 0.18),
            LinearRgba::rgb(1.85, 0.98, 0.08),
        ),
        (
            Color::srgb(0.88, 0.94, 1.0),
            LinearRgba::rgb(0.95, 1.15, 1.55),
        ),
        (
            Color::srgb(0.86, 0.46, 0.20),
            LinearRgba::rgb(1.65, 0.65, 0.16),
        ),
    ];
    let crowns = std::array::from_fn(|i| {
        let (base, glow) = crown_specs[i];
        materials.add(StandardMaterial {
            base_color: base,
            emissive: glow,
            metallic: 0.45,
            perceptual_roughness: 0.22,
            ..default()
        })
    });

    let basalt_rock = materials.add(StandardMaterial {
        base_color: Color::srgb(0.68, 0.69, 0.72),
        metallic: 0.06,
        reflectance: 0.30,
        perceptual_roughness: 0.54,
        ..default()
    });
    let bridge_stone = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.22, 0.16),
        perceptual_roughness: 0.84,
        ..default()
    });
    let bridge_lantern = materials.add(StandardMaterial {
        base_color: Color::srgb(0.20, 0.14, 0.06),
        emissive: LinearRgba::rgb(3.6, 2.1, 0.55),
        perceptual_roughness: 0.40,
        ..default()
    });
    let foam = materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(1.85, 2.00, 2.15, 0.52)),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let waterfall = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.98, 1.0, 0.56),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let wind_ribbon = materials.add(StandardMaterial {
        base_color: Color::LinearRgba(LinearRgba::new(0.55, 1.18, 1.62, 0.42)),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        cull_mode: None,
        ..default()
    });
    let lightning = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.04, 0.08),
        emissive: LinearRgba::rgb(8.5, 6.2, 18.0),
        perceptual_roughness: 0.40,
        ..default()
    });
    let spark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.06, 0.02),
        emissive: LinearRgba::rgb(4.8, 2.2, 0.35),
        perceptual_roughness: 0.35,
        ..default()
    });
    let debris = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.12, 0.15),
        emissive: LinearRgba::rgb(0.10, 0.14, 0.30),
        perceptual_roughness: 0.50,
        ..default()
    });
    let splash = materials.add(StandardMaterial {
        base_color: Color::srgba(0.88, 0.95, 1.00, 0.80),
        emissive: LinearRgba::rgb(0.34, 0.40, 0.46),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.85,
        ..default()
    });

    TowerMaterialPalette {
        stress_ribs,
        stress_floors,
        stress_rims,
        truss_tiers,
        piston_bone,
        piston_core,
        louver,
        damper_gold,
        damper_tether,
        crowns,
        basalt_rock,
        bridge_stone,
        bridge_lantern,
        foam,
        waterfall,
        wind_ribbon,
        lightning,
        spark,
        debris,
        splash,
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