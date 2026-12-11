use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;

use crate::galebone::materials::{TowerMaterialPalette, build_palette, register_materials};
use crate::galebone::meshes::{GaleboneMeshes, build_meshes};
use crate::galebone::scene::{AIM, EYE, FAR, FIELD_OF_VIEW};

const CLEAR_SKY: Color = Color::srgb_u8(12, 20, 36);

pub fn plugin(app: &mut App) {
    register_materials(app);
    app.insert_resource(ClearColor(CLEAR_SKY))
        .init_resource::<GaleboneMeshes>()
        .add_plugins((
            crate::galebone::towers::plugin,
            crate::galebone::vfx::plugin,
            crate::galebone::observer::plugin,
            crate::galebone::hud::plugin,
        ))
        .add_systems(Startup, setup_assets);
}

fn setup_assets(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mesh_store: ResMut<GaleboneMeshes>,
    mut palette: ResMut<TowerMaterialPalette>,
) {
    *mesh_store = build_meshes(&mut meshes);
    *palette = build_palette(&mut materials);
}

pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
        Hdr,
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        Bloom {
            intensity: 0.22,
            low_frequency_boost: 0.65,
            low_frequency_boost_curvature: 0.88,
            high_pass_frequency: 1.0,
            prefilter: BloomPrefilter {
                threshold: 1.15,
                threshold_softness: 0.30,
            },
            composite_mode: BloomCompositeMode::Additive,
            ..Bloom::NATURAL
        },
        DistanceFog {
            color: Color::srgba(0.055, 0.095, 0.165, 1.0),
            falloff: FogFalloff::Linear {
                start: 260.0,
                end: 1450.0,
            },
            ..default()
        },
    ));
}
