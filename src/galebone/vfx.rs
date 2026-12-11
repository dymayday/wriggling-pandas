use std::f32::consts::TAU;

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::Simulation;
use crate::game::Game;
use crate::galebone::materials::TowerMaterialPalette;
use crate::galebone::meshes::GaleboneMeshes;
use crate::galebone::storm::{DT, StormArena};

const WIND_RIBBONS: usize = 24;
const LIGHTNING_BOLTS: usize = 6;
const SPARK_POOL: usize = 96;
const DEBRIS_POOL: usize = 48;
const SPLASH_POOL: usize = 24;
const SPARKS_PER_EVENT: usize = 12;
const DEBRIS_PER_EVENT: usize = 5;
const SPARK_TTL: f32 = 0.48;
const SPLASH_TTL: f32 = 0.55;
const GRAVITY: f32 = -26.0;
const WIND_ACCEL: f32 = 14.0;
const EVENT_SEED_MUL: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Component)]
struct WindRibbon {
    slot: usize,
    height_frac: f32,
    orbit_mul: f32,
    bank_angle: f32,
    phase: f32,
    speed_mul: f32,
}

#[derive(Component)]
struct LightningBolt {
    slot: usize,
}

#[derive(Component)]
struct Spark {
    vel: Vec3,
    ttl: f32,
    size: f32,
}

#[derive(Component)]
struct Debris {
    vel: Vec3,
    spin: Vec3,
    age: f32,
}

#[derive(Component)]
struct Splash {
    ttl: f32,
}

#[derive(Resource, Default)]
struct VfxPool {
    ready: bool,
    ribbons: Vec<Entity>,
    bolts: Vec<Entity>,
    sparks: Vec<Entity>,
    debris: Vec<Entity>,
    splashes: Vec<Entity>,
    spark_cursor: usize,
    debris_cursor: usize,
    splash_cursor: usize,
    last_event_id: u64,
    last_tick: u32,
    last_round: u64,
    last_adopted: u64,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<VfxPool>()
        .add_systems(Update, sync_vfx.after(Simulation));
}

fn spawn_pool(
    commands: &mut Commands,
    meshes: &GaleboneMeshes,
    palette: &TowerMaterialPalette,
    pool: &mut VfxPool,
) {
    let mut rng = StdRng::seed_from_u64(0x09E3_779B_97F4_A7C1);
    for i in 0..WIND_RIBBONS {
        let phase = rng.random::<f32>();
        let speed_mul = 0.85 + 0.5 * rng.random::<f32>();
        let ribbon = commands
            .spawn((
                Mesh3d(meshes.wind_ribbon.clone()),
                MeshMaterial3d(palette.wind_ribbon.clone()),
                WindRibbon {
                    slot: i % 6,
                    height_frac: rng.random::<f32>(),
                    orbit_mul: 1.22 + 0.43 * rng.random::<f32>(),
                    bank_angle: rng.random::<f32>() * 0.8 - 0.4,
                    phase,
                    speed_mul,
                },
                Visibility::Hidden,
                NotShadowCaster,
                Transform::default(),
            ))
            .id();
        pool.ribbons.push(ribbon);
    }
    for slot in 0..LIGHTNING_BOLTS {
        let (x, z) = bolt_placement(slot);
        let bolt = commands
            .spawn((
                Mesh3d(meshes.lightning_bolts[slot % 3].clone()),
                MeshMaterial3d(palette.lightning.clone()),
                LightningBolt { slot },
                Visibility::Hidden,
                NotShadowCaster,
                Transform {
                    translation: Vec3::new(x, 0.0, z),
                    scale: Vec3::new(42.0, 270.0, 42.0),
                    ..default()
                },
            ))
            .id();
        pool.bolts.push(bolt);
    }
    for _ in 0..SPARK_POOL {
        let spark = commands
            .spawn((
                Mesh3d(meshes.spark.clone()),
                MeshMaterial3d(palette.spark.clone()),
                Spark {
                    vel: Vec3::ZERO,
                    ttl: 0.0,
                    size: 1.0,
                },
                Visibility::Hidden,
                NotShadowCaster,
                Transform::default(),
            ))
            .id();
        pool.sparks.push(spark);
    }
    for _ in 0..DEBRIS_POOL {
        let chunk = commands
            .spawn((
                Mesh3d(meshes.debris_chunk.clone()),
                MeshMaterial3d(palette.debris.clone()),
                Debris {
                    vel: Vec3::ZERO,
                    spin: Vec3::ZERO,
                    age: 0.0,
                },
                Visibility::Hidden,
                NotShadowCaster,
                Transform::default(),
            ))
            .id();
        pool.debris.push(chunk);
    }
    for _ in 0..SPLASH_POOL {
        let splash = commands
            .spawn((
                Mesh3d(meshes.splash_puff.clone()),
                MeshMaterial3d(palette.splash.clone()),
                Splash { ttl: 0.0 },
                Visibility::Hidden,
                NotShadowCaster,
                Transform::default(),
            ))
            .id();
        pool.splashes.push(splash);
    }
}

fn bolt_placement(slot: usize) -> (f32, f32) {
    const SLOTS: [(f32, f32); LIGHTNING_BOLTS] = [
        (-178.0, -340.0),
        (-136.0, -370.0),
        (-92.0, -355.0),
        (-162.0, -315.0),
        (-114.0, -385.0),
        (-74.0, -330.0),
    ];
    SLOTS[slot % LIGHTNING_BOLTS]
}

type VfxQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Visibility,
        Option<&'static WindRibbon>,
        Option<&'static LightningBolt>,
        Option<&'static mut Spark>,
        Option<&'static mut Debris>,
        Option<&'static mut Splash>,
    ),
>;

fn sync_vfx(
    mut commands: Commands,
    mut pool: ResMut<VfxPool>,
    meshes: Res<GaleboneMeshes>,
    palette: Res<TowerMaterialPalette>,
    game: Res<Game<StormArena>>,
    mut pools: VfxQuery,
) {
    if !pool.ready {
        spawn_pool(&mut commands, &meshes, &palette, &mut pool);
        pool.ready = true;
        return;
    }
    let storm = &game.world.storm;
    let tick = game.world.tick;
    let round = game.world.round_index;
    let adopted = game.adopted;
    let sim_time = tick as f32 * DT;
    let wind_dir = storm.wind_vec.normalize_or(Vec2::X);
    let wind3 = Vec3::new(wind_dir.x, 0.0, wind_dir.y);
    let wind_push = wind3 * (storm.wind_speed * WIND_ACCEL);
    let stack_count = game.world.stacks.len();

    for (mut transform, mut visibility, ribbon, bolt, ..) in &mut pools {
        if let Some(ribbon) = ribbon {
            if ribbon.slot >= stack_count {
                if *visibility != Visibility::Hidden {
                    *visibility = Visibility::Hidden;
                }
                continue;
            }
            let stack = game.world.stacks[ribbon.slot];
            let tower = game.world.towers.get(ribbon.slot);
            let tower_h = tower.map_or(28.0, |t| t.intact_height().max(16.0));
            let tower_r = tower.map_or(5.0, |t| t.blueprint.base_radius.max(4.5));
            let span_h = (tower_h - 10.0).max(10.0);
            let y = stack.plinth_y + 10.0
                + (ribbon.height_frac * span_h + sim_time * 3.8 * ribbon.speed_mul)
                    .rem_euclid(span_h);
            let spin_angle = sim_time * (0.95 + 1.45 * storm.wind_speed) * ribbon.speed_mul
                + ribbon.phase * TAU;
            let tilt = Quat::from_rotation_x(ribbon.bank_angle * 0.35);
            let rotation = Quat::from_rotation_y(spin_angle) * tilt;
            let offset = wind3 * (tower_r * 0.28);
            let orbit_r = tower_r * ribbon.orbit_mul * (1.0 + 0.08 * storm.gust_factor);
            let arc_h = (tower_h * 0.34).clamp(10.0, 26.0);
            let new_t = Transform {
                translation: Vec3::new(stack.pos.x, y, stack.pos.y) + offset,
                rotation,
                scale: Vec3::new(orbit_r, arc_h, orbit_r),
            };
            if *transform != new_t {
                *transform = new_t;
            }
            if *visibility != Visibility::Visible {
                *visibility = Visibility::Visible;
            }
        } else if let Some(bolt) = bolt {
            let show =
                storm.lightning_flash > 0.08 && (tick / 5 + bolt.slot as u32).is_multiple_of(6);
            let target = if show {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
            if *visibility != target {
                *visibility = target;
            }
        }
    }

    let epoch_changed = round != pool.last_round || adopted != pool.last_adopted;
    if !epoch_changed && tick == pool.last_tick {
        return;
    }

    if epoch_changed || tick < pool.last_tick || tick.saturating_sub(pool.last_tick) > 60 {
        pool.last_event_id = game.world.events.back().map_or(pool.last_event_id, |ev| ev.id);
        for (_, mut visibility, _, _, spark, chunk, splash) in &mut pools {
            if (spark.is_some() || chunk.is_some() || splash.is_some())
                && *visibility != Visibility::Hidden
            {
                *visibility = Visibility::Hidden;
            }
        }
        pool.last_tick = tick;
        pool.last_round = round;
        pool.last_adopted = adopted;
        return;
    }

    let dt = tick.saturating_sub(pool.last_tick).clamp(1, 4) as f32 * DT;

    let last_event_id = pool.last_event_id;
    let mut max_event_id = last_event_id;
    for ev in game
        .world
        .events
        .iter()
        .filter(|ev| ev.id > last_event_id)
    {
        max_event_id = max_event_id.max(ev.id);
        let mut rng = StdRng::seed_from_u64(ev.id.wrapping_mul(EVENT_SEED_MUL));
        let outward = Vec3::new(ev.world_pos.x, 0.0, ev.world_pos.z).normalize_or(Vec3::Z);
        for _ in 0..SPARKS_PER_EVENT {
            let idx = pool.spark_cursor;
            pool.spark_cursor = (idx + 1) % SPARK_POOL;
            if let Ok((mut transform, mut visibility, _, _, Some(mut spark), _, _)) =
                pools.get_mut(pool.sparks[idx])
            {
                *spark = Spark {
                    vel: outward * (7.0 + 9.0 * rng.random::<f32>())
                        + wind3 * (5.0 + 9.0 * storm.wind_speed)
                        + Vec3::Y * (3.0 + 6.0 * rng.random::<f32>()),
                    ttl: SPARK_TTL,
                    size: 0.35 + 0.35 * rng.random::<f32>(),
                };
                *visibility = Visibility::Visible;
                *transform = Transform::from_translation(ev.world_pos);
            }
        }
        for _ in 0..DEBRIS_PER_EVENT {
            let idx = pool.debris_cursor;
            pool.debris_cursor = (idx + 1) % DEBRIS_POOL;
            if let Ok((mut transform, mut visibility, _, _, _, Some(mut chunk), _)) =
                pools.get_mut(pool.debris[idx])
            {
                *chunk = Debris {
                    vel: ev.launch_vel
                        + Vec3::new(
                            rng.random::<f32>() * 6.0 - 3.0,
                            rng.random::<f32>() * 4.0,
                            rng.random::<f32>() * 6.0 - 3.0,
                        ),
                    spin: Vec3::new(
                        rng.random::<f32>() * 18.0 - 9.0,
                        rng.random::<f32>() * 18.0 - 9.0,
                        rng.random::<f32>() * 18.0 - 9.0,
                    ),
                    age: 0.0,
                };
                *visibility = Visibility::Visible;
                *transform = Transform {
                    translation: ev.world_pos,
                    rotation: Quat::from_euler(
                        EulerRot::XYZ,
                        rng.random::<f32>() * TAU,
                        rng.random::<f32>() * TAU,
                        rng.random::<f32>() * TAU,
                    ),
                    ..default()
                };
            }
        }
    }
    pool.last_event_id = max_event_id;

    let fall = Vec3::Y * GRAVITY + wind_push;
    let mut splash_hits: [(f32, f32); DEBRIS_POOL] = [(0.0, 0.0); DEBRIS_POOL];
    let mut splash_count = 0usize;
    for (mut transform, mut visibility, _, _, spark, chunk, splash) in &mut pools {
        if *visibility != Visibility::Visible {
            continue;
        }
        if let Some(mut spark) = spark {
            spark.ttl -= dt;
            if spark.ttl <= 0.0 {
                *visibility = Visibility::Hidden;
                continue;
            }
            spark.vel += fall * dt;
            transform.translation += spark.vel * dt;
            transform.scale = Vec3::splat(spark.size * (spark.ttl / SPARK_TTL).max(0.2));
        } else if let Some(mut chunk) = chunk {
            chunk.age += dt;
            chunk.vel += fall * dt;
            transform.translation += chunk.vel * dt;
            transform.rotation = Quat::from_euler(
                EulerRot::XYZ,
                chunk.spin.x * chunk.age,
                chunk.spin.y * chunk.age,
                chunk.spin.z * chunk.age,
            );
            if transform.translation.y <= 0.2 {
                *visibility = Visibility::Hidden;
                splash_hits[splash_count] = (transform.translation.x, transform.translation.z);
                splash_count += 1;
            }
        } else if let Some(mut splash) = splash {
            splash.ttl -= dt;
            if splash.ttl <= 0.0 {
                *visibility = Visibility::Hidden;
                continue;
            }
            let grow = 0.7 + 2.6 * (1.0 - splash.ttl / SPLASH_TTL);
            transform.scale = Vec3::new(grow, grow * 0.62, grow);
        }
    }
    for &(hit_x, hit_z) in splash_hits.iter().take(splash_count) {
        let idx = pool.splash_cursor;
        pool.splash_cursor = (idx + 1) % SPLASH_POOL;
        if let Ok((mut transform, mut visibility, _, _, _, _, Some(mut splash))) =
            pools.get_mut(pool.splashes[idx])
        {
            *splash = Splash { ttl: SPLASH_TTL };
            *visibility = Visibility::Visible;
            *transform = Transform {
                translation: Vec3::new(hit_x, 0.5, hit_z),
                scale: Vec3::new(0.7, 0.7 * 0.62, 0.7),
                ..default()
            };
        }
    }

    pool.last_tick = tick;
    pool.last_round = round;
    pool.last_adopted = adopted;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galebone::storm::FractureEvent;

    fn vfx_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<GaleboneMeshes>();
        app.init_resource::<TowerMaterialPalette>();
        app.init_resource::<VfxPool>();
        app.insert_resource(Game::<StormArena>::new(7));
        app.add_systems(Update, sync_vfx);
        app
    }

    fn fracture_event(id: u64, tick: u32, world_pos: Vec3, launch_vel: Vec3) -> FractureEvent {
        FractureEvent {
            id,
            tick,
            tower: 0,
            tier: 0,
            severed_tiers: 1,
            world_pos,
            launch_vel,
        }
    }

    fn visible_count(app: &App, entities: &[Entity]) -> usize {
        entities
            .iter()
            .filter(|entity| {
                app.world()
                    .get::<Visibility>(**entity)
                    .is_some_and(|vis| *vis == Visibility::Visible)
            })
            .count()
    }

    #[test]
    fn fast_forward_guard_resyncs_without_bursting() {
        let mut app = vfx_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world
                .events
                .push_back(fracture_event(77, 4_000, Vec3::new(0.0, 24.0, 0.0), Vec3::new(2.0, 5.0, -1.0)));
            game.world.tick = 4_000;
        }
        app.update();
        {
            let pool = app.world().resource::<VfxPool>();
            assert_eq!(pool.last_event_id, 77);
            assert_eq!(pool.last_tick, 4_000);
            assert_eq!(visible_count(&app, &pool.sparks), 0);
            assert_eq!(visible_count(&app, &pool.debris), 0);
            assert_eq!(visible_count(&app, &pool.splashes), 0);
        }
        app.world_mut().resource_mut::<Game<StormArena>>().world.tick = 4_001;
        app.update();
        {
            let pool = app.world().resource::<VfxPool>();
            assert_eq!(visible_count(&app, &pool.sparks), 0);
            assert_eq!(visible_count(&app, &pool.debris), 0);
        }
    }

    #[test]
    fn fracture_burst_spawns_sparks_debris_then_splashes() {
        let mut app = vfx_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.events.push_back(fracture_event(
                5,
                1,
                Vec3::new(0.0, 9.0, 0.0),
                Vec3::new(1.0, 3.0, 0.5),
            ));
            game.world.tick = 1;
        }
        app.update();
        {
            let pool = app.world().resource::<VfxPool>();
            assert_eq!(pool.last_event_id, 5);
            assert_eq!(visible_count(&app, &pool.sparks), SPARKS_PER_EVENT);
            assert_eq!(visible_count(&app, &pool.debris), DEBRIS_PER_EVENT);
        }
        let mut splashed = false;
        for _ in 0..120 {
            app.world_mut().resource_mut::<Game<StormArena>>().world.tick += 3;
            app.update();
            let pool = app.world().resource::<VfxPool>();
            if visible_count(&app, &pool.splashes) > 0 {
                splashed = true;
            }
            if visible_count(&app, &pool.debris) == 0 {
                break;
            }
        }
        assert!(splashed);
        {
            let pool = app.world().resource::<VfxPool>();
            assert_eq!(visible_count(&app, &pool.debris), 0);
            assert_eq!(visible_count(&app, &pool.sparks), 0);
        }
    }

    #[test]
    fn pause_holds_active_sparks_and_debris() {
        let mut app = vfx_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.events.push_back(fracture_event(
                11,
                1,
                Vec3::new(0.0, 14.0, 0.0),
                Vec3::new(1.5, 4.0, 0.5),
            ));
            game.world.tick = 1;
        }
        app.update();
        let spark_pos = {
            let pool = app.world().resource::<VfxPool>();
            app.world().get::<Transform>(pool.sparks[0]).unwrap().translation
        };
        let debris_pos = {
            let pool = app.world().resource::<VfxPool>();
            app.world().get::<Transform>(pool.debris[0]).unwrap().translation
        };
        app.update();
        app.update();
        {
            let pool = app.world().resource::<VfxPool>();
            assert_eq!(visible_count(&app, &pool.sparks), SPARKS_PER_EVENT);
            assert_eq!(visible_count(&app, &pool.debris), DEBRIS_PER_EVENT);
            let world = app.world();
            assert_eq!(
                world.get::<Transform>(pool.sparks[0]).unwrap().translation,
                spark_pos
            );
            assert_eq!(
                world.get::<Transform>(pool.debris[0]).unwrap().translation,
                debris_pos
            );
        }
    }
}