use std::f32::consts::{GOLDEN_RATIO, PI};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{Hdr, ShadowLodOrigin};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::system::SystemParam;
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

use crate::app::Simulation;
use crate::game::Game;
use crate::galebone::materials::{
    OceanMaterial, SkyDomeMaterial, TowerMaterialPalette, build_palette, register_materials,
};
use crate::galebone::meshes::{GaleboneMeshes, build_meshes};
use crate::galebone::scene::{
    AIM, EYE, FAR, FIELD_OF_VIEW, FOG_COLOR_RGB, FOG_END, FOG_START, VORTEX_DIR, OceanSurface,
    SkyDome,
};
use crate::galebone::storm::{DT, SeaStackPose, StormArena, sea_stack_pose};

const CLEAR_SKY: Color = Color::srgb_u8(10, 16, 30);
const WATERFALL_SLOTS: usize = 6;
const BRIDGE_LANTERNS: usize = 5;
const LAMP_SLOTS: usize = 3;

#[derive(Component)]
struct LightningLight;

#[derive(Resource)]
struct EnvironmentPool {
    stacks: Vec<StackEntry>,
    last_tick: u32,
}

impl Default for EnvironmentPool {
    fn default() -> Self {
        Self {
            stacks: Vec::new(),
            last_tick: u32::MAX,
        }
    }
}

struct StackEntry {
    rock: Entity,
    foam: Entity,
    waterfall: Option<Entity>,
}

impl StackEntry {
    fn entities(&self) -> impl Iterator<Item = Entity> + '_ {
        std::iter::once(self.rock)
            .chain(std::iter::once(self.foam))
            .chain(self.waterfall)
    }
}

pub fn plugin(app: &mut App) {
    register_materials(app);
    app.insert_resource(ClearColor(CLEAR_SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb_u8(96, 114, 144),
            brightness: 120.0,
            ..default()
        })
        .init_resource::<GaleboneMeshes>()
        .init_resource::<EnvironmentPool>()
        .add_plugins((
            crate::galebone::towers::plugin,
            crate::galebone::vfx::plugin,
            crate::galebone::observer::plugin,
            crate::galebone::hud::plugin,
        ))
        .add_systems(Startup, (setup_assets, setup_scene).chain())
        .add_systems(Update, (reconcile_stacks, sync_environment).chain().after(Simulation));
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

fn setup_scene(
    mut commands: Commands,
    meshes: Res<GaleboneMeshes>,
    palette: Res<TowerMaterialPalette>,
    mut sky_assets: ResMut<Assets<SkyDomeMaterial>>,
    mut ocean_assets: ResMut<Assets<OceanMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.sky_dome.clone()),
        MeshMaterial3d(sky_assets.add(SkyDomeMaterial::default())),
        SkyDome,
        NoFrustumCulling,
        NotShadowCaster,
        Transform::default(),
    ));
    commands.spawn((
        Mesh3d(meshes.ocean_disc.clone()),
        MeshMaterial3d(ocean_assets.add(OceanMaterial::default())),
        OceanSurface,
        NoFrustumCulling,
        NotShadowCaster,
        Transform::from_translation(Vec3::ZERO),
    ));
    let sun_dir = Vec3::new(0.72, 0.42, -0.55).normalize();
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.92, 0.78),
            illuminance: 7_400.0,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            maximum_distance: 420.0,
            ..default()
        }
        .build(),
        Transform::from_rotation(Quat::from_rotation_arc(Vec3::Z, sun_dir)),
    ));
    let rim_dir = Vec3::new(-0.52, 0.65, 0.55).normalize();
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(0.92, 0.90, 0.85),
            illuminance: 3_800.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_rotation_arc(Vec3::Z, rim_dir)),
    ));
    commands.spawn((
        LightningLight,
        DirectionalLight {
            color: Color::srgb(0.78, 0.82, 1.0),
            illuminance: 0.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_rotation_arc(Vec3::Z, Vec3::Y)),
    ));
    for slot in 0..LAMP_SLOTS {
        let stack = sea_stack_pose(slot);
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.72, 0.34),
                intensity: 240_000.0,
                range: 65.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(Vec3::new(
                stack.pos.x,
                stack.plinth_y + 6.0,
                stack.pos.y,
            )),
        ));
    }
    spawn_bridge(&mut commands, &meshes, &palette, sea_stack_pose(0), sea_stack_pose(1));
    spawn_bridge(&mut commands, &meshes, &palette, sea_stack_pose(0), sea_stack_pose(2));
    spawn_bridge(&mut commands, &meshes, &palette, sea_stack_pose(1), sea_stack_pose(4));
    spawn_bridge(&mut commands, &meshes, &palette, sea_stack_pose(2), sea_stack_pose(5));
}

fn spawn_bridge(
    commands: &mut Commands,
    meshes: &GaleboneMeshes,
    palette: &TowerMaterialPalette,
    from: SeaStackPose,
    to: SeaStackPose,
) {
    let horiz = Vec3::new(to.pos.x - from.pos.x, 0.0, to.pos.y - from.pos.y)
        .normalize_or(Vec3::Z);
    let rim_a = Vec3::new(from.pos.x, from.plinth_y - 0.4, from.pos.y)
        + horiz * (from.rock_radius * 0.92);
    let rim_b = Vec3::new(to.pos.x, to.plinth_y - 0.4, to.pos.y)
        - horiz * (to.rock_radius * 0.92);
    let span_vec = rim_b - rim_a;
    let span_len = span_vec.length().max(4.0);
    let span_dir = span_vec / span_len;
    let arch_rise = 0.18 * 3.4;
    commands.spawn((
        Mesh3d(meshes.bridge_span.clone()),
        MeshMaterial3d(palette.bridge_stone.clone()),
        Transform {
            translation: (rim_a + rim_b) * 0.5,
            rotation: Transform::IDENTITY.looking_to(-span_dir, Vec3::Y).rotation,
            scale: Vec3::new(3.4, 3.4, span_len),
        },
    ));
    for k in 0..BRIDGE_LANTERNS {
        let t = (k as f32 + 1.0) / (BRIDGE_LANTERNS as f32 + 1.0);
        commands.spawn((
            Mesh3d(meshes.lantern.clone()),
            MeshMaterial3d(palette.bridge_lantern.clone()),
            Transform {
                translation: rim_a.lerp(rim_b, t)
                    + Vec3::Y * (arch_rise * (PI * t).sin() + 0.55),
                scale: Vec3::splat(0.9),
                ..default()
            },
            NotShadowCaster,
        ));
    }
}

fn spawn_stack_entry(
    commands: &mut Commands,
    meshes: &GaleboneMeshes,
    palette: &TowerMaterialPalette,
    slot: usize,
    stack: SeaStackPose,
) -> StackEntry {
    let outward =
        Vec3::new(EYE.x - stack.pos.x, 0.0, EYE.z - stack.pos.y).normalize_or(Vec3::Z);
    let rock = commands
        .spawn((
            Mesh3d(meshes.sea_stacks[stack.variant % 4].clone()),
            MeshMaterial3d(palette.basalt_rock.clone()),
            Transform {
                translation: Vec3::new(stack.pos.x, stack.plinth_y, stack.pos.y),
                rotation: Quat::from_rotation_y(slot as f32 * GOLDEN_RATIO),
                scale: Vec3::new(
                    stack.rock_radius,
                    stack.plinth_y * 0.65,
                    stack.rock_radius,
                ),
            },
            Visibility::Visible,
        ))
        .id();
    let foam = commands
        .spawn((
            Mesh3d(meshes.foam_collar.clone()),
            MeshMaterial3d(palette.foam.clone()),
            Transform {
                translation: Vec3::new(stack.pos.x, 0.16, stack.pos.y),
                rotation: Quat::default(),
                scale: Vec3::new(stack.rock_radius * 1.18, 1.2, stack.rock_radius * 1.18),
            },
            Visibility::Visible,
            NotShadowCaster,
        ))
        .id();
    let yaw_off = ((slot as f32 * 2.17).sin()) * 0.58;
    let wf_dir = Quat::from_rotation_y(yaw_off) * outward;
    let waterfall = (slot < WATERFALL_SLOTS).then(|| {
        commands
            .spawn((
                Mesh3d(meshes.waterfall.clone()),
                MeshMaterial3d(palette.waterfall.clone()),
                Transform {
                    translation: Vec3::new(stack.pos.x, stack.plinth_y - 0.35, stack.pos.y)
                        + wf_dir * (stack.rock_radius * 1.12),
                    rotation: Quat::from_rotation_arc(Vec3::Z, wf_dir),
                    scale: Vec3::new(
                        stack.rock_radius * 0.34,
                        stack.plinth_y + 1.4,
                        stack.rock_radius * 0.50,
                    ),
                },
                Visibility::Visible,
                NotShadowCaster,
            ))
            .id()
    });
    StackEntry {
        rock,
        foam,
        waterfall,
    }
}

fn reconcile_stacks(
    mut commands: Commands,
    mut pool: ResMut<EnvironmentPool>,
    meshes: Res<GaleboneMeshes>,
    palette: Res<TowerMaterialPalette>,
    game: Res<Game<StormArena>>,
    mut parts: Query<&mut Visibility>,
) {
    for (slot, &stack) in game
        .world
        .stacks
        .iter()
        .enumerate()
        .skip(pool.stacks.len())
    {
        pool.stacks.push(spawn_stack_entry(&mut commands, &meshes, &palette, slot, stack));
    }
    let want = game.world.stacks.len();
    for (i, entry) in pool.stacks.iter().enumerate() {
        let visible = i < want;
        for entity in entry.entities() {
            if let Ok(mut vis) = parts.get_mut(entity) {
                let target = if visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
                if *vis != target {
                    *vis = target;
                }
            }
        }
    }
}

#[derive(SystemParam)]
struct StormMaterials<'w, 's> {
    sky_assets: ResMut<'w, Assets<SkyDomeMaterial>>,
    ocean_assets: ResMut<'w, Assets<OceanMaterial>>,
    skies: Query<'w, 's, &'static MeshMaterial3d<SkyDomeMaterial>, With<SkyDome>>,
    oceans: Query<'w, 's, &'static MeshMaterial3d<OceanMaterial>, With<OceanSurface>>,
}

fn sync_environment(
    game: Res<Game<StormArena>>,
    mut pool: ResMut<EnvironmentPool>,
    mut mats: StormMaterials,
    mut lightning: Query<&mut DirectionalLight, With<LightningLight>>,
    mut transforms: Query<&mut Transform>,
) {
    let tick = game.world.tick;
    if tick == pool.last_tick {
        return;
    }
    pool.last_tick = tick;
    let storm = &game.world.storm;
    let sim_time = tick as f32 * DT;
    let storm_params =
        Vec4::new(sim_time, storm.wind_speed, storm.gust_factor, storm.lightning_flash);
    let wind_dir = storm.wind_vec.normalize_or(Vec2::X);
    for mat in &mats.skies {
        if let Some(mut mat) = mats.sky_assets.get_mut(&mat.0) {
            mat.storm_params = storm_params;
            mat.vortex_params =
                Vec4::new(VORTEX_DIR.x, VORTEX_DIR.y, VORTEX_DIR.z, storm.vortex_intensity);
        }
    }
    for mat in &mats.oceans {
        if let Some(mut mat) = mats.ocean_assets.get_mut(&mat.0) {
            mat.ocean_params = storm_params;
            mat.wave_params = Vec4::new(wind_dir.x, wind_dir.y, storm.vortex_intensity, 0.0);
            mat.vortex_params =
                Vec4::new(VORTEX_DIR.x, VORTEX_DIR.y, VORTEX_DIR.z, storm.vortex_intensity);
        }
    }
    for mut light in &mut lightning {
        light.illuminance = storm.lightning_flash * 8_500.0;
    }
    let wave_h = (0.30 + 0.85 * storm.wind_speed) * (1.0 + 0.45 * storm.gust_factor) * 2.23;
    let foam_y = 0.14 + wave_h * 0.18;
    let foam_sy = (1.05 + wave_h * 0.28).clamp(1.05, 2.2);
    let want = game.world.stacks.len();
    for (i, entry) in pool.stacks.iter().enumerate().take(want) {
        let Some(stack) = game.world.stacks.get(i) else {
            continue;
        };
        let Ok(mut transform) = transforms.get_mut(entry.foam) else {
            continue;
        };
        let pulse = 1.0 + 0.055
            * (sim_time * (1.1 + 1.7 * storm.wind_speed) + i as f32 * 1.9).sin();
        let r = stack.rock_radius * 1.18 * pulse;
        *transform = Transform {
            translation: Vec3::new(stack.pos.x, foam_y, stack.pos.y),
            rotation: Quat::from_rotation_y(
                sim_time * (0.04 + 0.11 * storm.wind_speed) + i as f32 * 0.7,
            ),
            scale: Vec3::new(r, foam_sy, r),
        };
    }
}

pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        ShadowLodOrigin,
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
        Hdr,
        Tonemapping::AgX,
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 1.18,
                ..default()
            },
            shadows: ColorGradingSection {
                contrast: 1.08,
                lift: 0.0,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.06,
                ..default()
            },
            highlights: ColorGradingSection {
                saturation: 1.12,
                ..default()
            },
        },
        DebandDither::Enabled,
        Bloom {
            intensity: 0.20,
            low_frequency_boost: 0.28,
            low_frequency_boost_curvature: 0.88,
            high_pass_frequency: 1.0,
            prefilter: BloomPrefilter {
                threshold: 1.10,
                threshold_softness: 0.32,
            },
            composite_mode: BloomCompositeMode::EnergyConserving,
            ..Bloom::NATURAL
        },
        DistanceFog {
            color: Color::linear_rgb(FOG_COLOR_RGB[0], FOG_COLOR_RGB[1], FOG_COLOR_RGB[2]),
            falloff: FogFalloff::Linear {
                start: FOG_START,
                end: FOG_END,
            },
            ..default()
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<GaleboneMeshes>();
        app.init_resource::<TowerMaterialPalette>();
        app.init_resource::<EnvironmentPool>();
        app.insert_resource(Game::<StormArena>::new(7));
        app.add_systems(Update, reconcile_stacks);
        app
    }

    fn vis(app: &App, entity: Entity) -> Visibility {
        *app.world().get::<Visibility>(entity).unwrap()
    }

    #[test]
    fn reconciles_stack_pool_with_arena() {
        let mut app = draw_app();
        app.update();
        app.update();
        {
            let pool = app.world().resource::<EnvironmentPool>();
            assert_eq!(pool.stacks.len(), 24);
            assert!(pool.stacks[..WATERFALL_SLOTS]
                .iter()
                .all(|entry| entry.waterfall.is_some()));
            assert!(pool.stacks[WATERFALL_SLOTS..]
                .iter()
                .all(|entry| entry.waterfall.is_none()));
            assert!(pool
                .stacks
                .iter()
                .all(|entry| entry.entities().all(|e| vis(&app, e) == Visibility::Visible)));
        }
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.stacks.truncate(6);
        }
        app.update();
        {
            let pool = app.world().resource::<EnvironmentPool>();
            assert_eq!(pool.stacks.len(), 24);
            assert!(pool.stacks[..6]
                .iter()
                .all(|entry| entry.entities().all(|e| vis(&app, e) == Visibility::Visible)));
            assert!(pool.stacks[6..]
                .iter()
                .all(|entry| entry.entities().all(|e| vis(&app, e) == Visibility::Hidden)));
        }
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.stacks.extend((6..12).map(sea_stack_pose));
        }
        app.update();
        {
            let pool = app.world().resource::<EnvironmentPool>();
            assert!(pool.stacks[6..12]
                .iter()
                .all(|entry| entry.entities().all(|e| vis(&app, e) == Visibility::Visible)));
            assert!(pool.stacks[12..]
                .iter()
                .all(|entry| entry.entities().all(|e| vis(&app, e) == Visibility::Hidden)));
        }
    }
}