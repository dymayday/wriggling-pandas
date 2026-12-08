use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::Simulation;
use crate::game::Game;
use crate::rings::RING_COLORS;
use crate::sumo::platform::{BOT_RADIUS, BREAK_TICKS, Bot, DRAG, PLATFORM_RADIUS, Platform};
use crate::world::WORLD_SIZE;

const FALL_TICKS: u32 = 45;
const _: () = assert!(FALL_TICKS < BREAK_TICKS);
const FALL_GRAVITY: f32 = 0.1;
const TUMBLE_RATE: f32 = 0.1;
const FADE_TICKS: u32 = 12;
const BRACED_HEIGHT: f32 = 0.6;
const GOLDEN_ANGLE_DEG: f32 = 137.508;

const TILE_DEPTH: f32 = BOT_RADIUS;
const TILE_LENGTH: f32 = 15.0;
const TILE_THICKNESS: f32 = 14.0;
const TILE_DIP: f32 = 0.5;
const SINK_REACH: f32 = 1.5 * TILE_DEPTH;
const SINK_DEPTH: f32 = 240.0;
const ROCK_INSET: f32 = 1.0;
const ROCK_TOP: f32 = -1.5;
const ROCK_FOOT: f32 = 0.95;
const ROCK_DEPTH: f32 = 0.24;

const CLOUDS: usize = 26;
const CLOUD_PUFFS: usize = 5;
const CLOUD_DECK: f32 = -900.0;

const RING_LIFT: f32 = 0.6;

const EYE: Vec3 = Vec3::new(0.0, 467.0, 643.0);
const AIM: Vec3 = Vec3::new(0.0, -135.0, 0.0);
const FIELD_OF_VIEW: f32 = 36.0_f32.to_radians();
const FAR: f32 = 6000.0;
const LIGHT_WAY: Vec3 = Vec3::new(0.75, -0.65, -0.2);
const SHADOW_REACH: f32 = PLATFORM_RADIUS + 4.0 * BOT_RADIUS;

const SUNLIGHT: f32 = 5000.0;
const AMBIENT: f32 = 500.0;
const SKY: Color = Color::srgb_u8(96, 164, 232);

/// The sumo mode's look, in 3D: a stone platform in the sky, bumper bots, the falls and the
/// top-three rings. Everything it draws follows the rules' state alone, never the clock.
pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(SKY))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb_u8(214, 232, 255),
            brightness: AMBIENT,
            ..default()
        })
        .init_resource::<Art>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (sync_tiles, sync_bots, hunker, sync_rings)
                .chain()
                .after(Simulation),
        );
}

/// The camera over the platform, whose centre is the 3D origin: it frames the whole starting
/// platform and, under it, the falls.
pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
        Tonemapping::None,
        DebandDither::Disabled,
    ));
}

#[derive(Component)]
struct Tile {
    middle: f32,
    standing: Transform,
    haste: f32,
    lean: Vec3,
}

impl Tile {
    fn sunk(&self, sink: f32) -> Transform {
        let fallen = sink / SINK_DEPTH;
        Transform {
            translation: self.standing.translation - Vec3::Y * sink * self.haste,
            rotation: Quat::from_scaled_axis(self.lean * fallen) * self.standing.rotation,
            scale: self.standing.scale * (1.0 - fallen * fallen),
        }
    }
}

#[derive(Component)]
struct Rock;

#[derive(Component)]
struct Cloud;

#[derive(Component)]
struct BotSprite(usize);

#[derive(Component)]
struct Body(usize);

#[derive(Component)]
struct TopRing(usize);

#[derive(Clone, Default)]
struct Part {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    at: Transform,
}

impl Part {
    fn bundle(&self) -> (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform) {
        (
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            self.at,
        )
    }
}

#[derive(Resource, Default)]
struct Art {
    bumper: Part,
    shell: Part,
    face: Vec<Part>,
}

fn along(way: Vec2) -> Vec3 {
    Vec3::new(way.x, 0.0, -way.y)
}

fn ground(pos: Vec2) -> Vec3 {
    along(pos - WORLD_SIZE / 2.0)
}

fn facing(heading: f32) -> Quat {
    Quat::from_rotation_y(-heading)
}

fn tile_sink(middle: f32, radius: f32) -> Option<f32> {
    let passed = (middle - radius).max(0.0);
    (passed < SINK_REACH).then(|| SINK_DEPTH * (passed / SINK_REACH).powi(2))
}

fn tumble(since: u32, vel: Vec2) -> Option<(Vec3, f32)> {
    let ticks = since as f32;
    let glided = (1.0 - (1.0 - DRAG).powf(ticks)) / DRAG;
    (since < FALL_TICKS).then(|| {
        (
            along(vel) * glided - Vec3::Y * FALL_GRAVITY / 2.0 * ticks * ticks,
            TUMBLE_RATE * ticks,
        )
    })
}

fn pose(bot: &Bot, tick: u32) -> (Transform, Visibility) {
    let standing = Transform::from_translation(ground(bot.pos)).with_rotation(facing(bot.heading));
    let Some(fell_at) = bot.fell_at else {
        return (standing, Visibility::Inherited);
    };
    let since = tick.saturating_sub(fell_at);
    let Some((fallen, turned)) = tumble(since, bot.vel) else {
        return (standing, Visibility::Hidden);
    };
    let over = Dir3::new(Vec3::Y.cross(along(bot.vel))).unwrap_or(Dir3::X);
    let left = (FALL_TICKS - since) as f32 / FADE_TICKS as f32;
    (
        Transform {
            translation: standing.translation + fallen,
            rotation: Quat::from_axis_angle(*over, turned) * standing.rotation,
            scale: Vec3::splat(left.min(1.0)),
        },
        Visibility::Inherited,
    )
}

fn body_height(bot: &Bot) -> f32 {
    if bot.braced { BRACED_HEIGHT } else { 1.0 }
}

fn paint(slot: usize) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::hsl((slot as f32 * GOLDEN_ANGLE_DEG) % 360.0, 0.9, 0.5),
        perceptual_roughness: 0.4,
        ..default()
    }
}

fn setup(
    mut commands: Commands,
    mut art: ResMut<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut stone = |r: u8, g: u8, b: u8| {
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(r, g, b),
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            ..default()
        })
    };
    let floor = [
        stone(158, 136, 130),
        stone(170, 148, 137),
        stone(146, 126, 124),
        stone(178, 158, 144),
    ];
    let kerb = [stone(196, 180, 158), stone(184, 166, 146)];
    let band = [stone(128, 102, 100), stone(138, 110, 104)];
    let bedrock = stone(150, 126, 118);

    let seen_from = EYE.length();
    commands.spawn((
        DirectionalLight {
            illuminance: SUNLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(LIGHT_WAY, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: seen_from - SHADOW_REACH,
            first_cascade_far_bound: seen_from,
            maximum_distance: seen_from + SHADOW_REACH,
            ..default()
        }
        .build(),
    ));

    let block = meshes.add(Cuboid::from_length(1.0));
    let rings = (PLATFORM_RADIUS / TILE_DEPTH).round() as usize;
    let mut rng = StdRng::seed_from_u64(0);
    for ring in 0..rings {
        let middle = (ring as f32 + 0.5) * TILE_DEPTH;
        let count = ((TAU * middle / TILE_LENGTH).round() as usize).max(3);
        let tones: &[Handle<StandardMaterial>] = match ring {
            _ if ring + 2 >= rings => &kerb,
            _ if ring % 6 == 3 => &band,
            _ => &floor,
        };
        let first = rng.random_range(0.0..TAU);
        for slot in 0..count {
            let angle = first + slot as f32 * TAU / count as f32;
            let top = -rng.random_range(0.0..TILE_DIP);
            let standing = Transform {
                translation: Vec3::new(
                    middle * angle.cos(),
                    top - TILE_THICKNESS / 2.0,
                    middle * angle.sin(),
                ),
                rotation: Quat::from_rotation_y(FRAC_PI_2 - angle),
                scale: Vec3::new(TAU * middle / count as f32, TILE_THICKNESS, TILE_DEPTH),
            };
            let lean = Vec3::new(
                rng.random_range(-1.0..1.0),
                rng.random_range(-0.4..0.4),
                rng.random_range(-1.0..1.0),
            ) * 3.0;
            commands.spawn((
                Tile {
                    middle,
                    standing,
                    haste: rng.random_range(0.55..1.0),
                    lean,
                },
                Mesh3d(block.clone()),
                MeshMaterial3d(tones[rng.random_range(0..tones.len())].clone()),
                standing,
                Visibility::default(),
            ));
        }
    }
    commands.spawn((
        Rock,
        Mesh3d(meshes.add(ConicalFrustum {
            radius_top: 1.0,
            radius_bottom: ROCK_FOOT,
            height: ROCK_DEPTH,
        })),
        MeshMaterial3d(bedrock),
        Visibility::default(),
    ));

    let puff = meshes.add(Sphere::new(1.0));
    let mist = materials.add(StandardMaterial {
        base_color: Color::srgb_u8(236, 243, 255),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    });
    let mut clouds = 0;
    while clouds < CLOUDS {
        let size = rng.random_range(60.0..120.0);
        let heart = Vec3::new(
            rng.random_range(-1900.0..1900.0),
            CLOUD_DECK + rng.random_range(-200.0..200.0),
            rng.random_range(-2600.0..200.0),
        );
        let behind = EYE + (heart - EYE) * EYE.y / (EYE.y - heart.y);
        if behind.length() < PLATFORM_RADIUS + size {
            continue;
        }
        clouds += 1;
        for _ in 0..CLOUD_PUFFS {
            let aside = Vec3::new(
                rng.random_range(-1.6..1.6),
                rng.random_range(-0.15..0.15),
                rng.random_range(-0.8..0.8),
            );
            let girth = size * rng.random_range(0.5..1.0);
            commands.spawn((
                Cloud,
                Mesh3d(puff.clone()),
                MeshMaterial3d(mist.clone()),
                Transform::from_translation(heart + aside * size).with_scale(Vec3::new(
                    girth,
                    girth * 0.45,
                    girth,
                )),
                NotShadowCaster,
            ));
        }
    }

    let ring = meshes.add(Torus::new(1.7 * BOT_RADIUS, 2.1 * BOT_RADIUS));
    for (rank, (r, g, b)) in RING_COLORS.into_iter().enumerate() {
        commands.spawn((
            TopRing(rank),
            Mesh3d(ring.clone()),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                unlit: true,
                ..default()
            })),
            Transform::from_scale(Vec3::new(1.0, 0.3, 1.0)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }

    let mut tone = |r: u8, g: u8, b: u8, roughness: f32, unlit: bool| {
        materials.add(StandardMaterial {
            base_color: Color::srgb_u8(r, g, b),
            perceptual_roughness: roughness,
            unlit,
            ..default()
        })
    };
    let rubber = tone(40, 42, 54, 0.7, false);
    let glass = tone(20, 22, 30, 0.2, false);
    let glow = tone(255, 255, 246, 1.0, true);
    let ball = meshes.add(Sphere::new(1.0));
    let part = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, at: Transform| Part {
        mesh: mesh.clone(),
        material: material.clone(),
        at,
    };
    let bumper_radius = 2.4;
    art.bumper = part(
        &meshes.add(Torus::new(BOT_RADIUS - 2.0 * bumper_radius, BOT_RADIUS)),
        &rubber,
        Transform::from_xyz(0.0, bumper_radius, 0.0),
    );
    art.shell = part(
        &ball,
        &Handle::default(),
        Transform::from_xyz(0.0, 3.0, 0.0).with_scale(Vec3::new(8.4, 9.0, 8.4)),
    );
    let eye = |side: f32| {
        part(
            &ball,
            &glow,
            Transform::from_xyz(side * 2.9, 8.9, -8.3)
                .with_rotation(Quat::from_rotation_z(side * 0.4))
                .with_scale(Vec3::new(2.2, 1.3, 1.2)),
        )
    };
    art.face = vec![
        part(
            &ball,
            &glass,
            Transform::from_xyz(0.0, 7.4, -5.4).with_scale(Vec3::new(7.0, 3.7, 3.6)),
        ),
        eye(-1.0),
        eye(1.0),
        part(
            &meshes.add(Cylinder::new(1.7, 2.4)),
            &rubber,
            Transform::from_xyz(0.0, 12.0, 0.0),
        ),
    ];
}

fn sync_tiles(
    game: Res<Game<Platform>>,
    mut tiles: Query<(&Tile, &mut Transform, &mut Visibility), Without<Rock>>,
    mut rock: Query<(&mut Transform, &mut Visibility), With<Rock>>,
) {
    let radius = game.world.radius;
    let mut rim = 0.0_f32;
    for (tile, mut at, mut shown) in &mut tiles {
        let (now_at, now_shown) = match tile_sink(tile.middle, radius) {
            Some(sink) => (tile.sunk(sink), Visibility::Inherited),
            None => (tile.standing, Visibility::Hidden),
        };
        if radius >= tile.middle {
            rim = rim.max(tile.middle + TILE_DEPTH / 2.0);
        }
        at.set_if_neq(now_at);
        shown.set_if_neq(now_shown);
    }
    for (mut at, mut shown) in &mut rock {
        let across = (rim - ROCK_INSET).max(0.0);
        at.set_if_neq(
            Transform::from_xyz(0.0, ROCK_TOP - across * ROCK_DEPTH / 2.0, 0.0)
                .with_scale(Vec3::splat(across)),
        );
        shown.set_if_neq(if rim > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn sync_bots(
    game: Res<Game<Platform>>,
    art: Res<Art>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sprites: Query<(Entity, &BotSprite, &mut Transform, &mut Visibility)>,
) {
    let platform = &game.world;
    let mut drawn = vec![false; platform.bots.len()];
    for (entity, sprite, mut at, mut shown) in &mut sprites {
        match platform.bots.get(sprite.0) {
            Some(bot) => {
                drawn[sprite.0] = true;
                let (now_at, now_shown) = pose(bot, platform.tick);
                at.set_if_neq(now_at);
                shown.set_if_neq(now_shown);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (slot, bot) in platform.bots.iter().enumerate() {
        if drawn[slot] {
            continue;
        }
        let shell = Part {
            material: materials.add(paint(slot)),
            ..art.shell.clone()
        };
        commands
            .spawn((BotSprite(slot), pose(bot, platform.tick)))
            .with_children(|sprite| {
                sprite.spawn(art.bumper.bundle());
                sprite
                    .spawn((
                        Body(slot),
                        Transform::from_scale(Vec3::new(1.0, body_height(bot), 1.0)),
                        Visibility::default(),
                    ))
                    .with_children(|body| {
                        body.spawn(shell.bundle());
                        for part in &art.face {
                            body.spawn(part.bundle());
                        }
                    });
            });
    }
}

fn hunker(game: Res<Game<Platform>>, mut bodies: Query<(&Body, &mut Transform)>) {
    for (body, mut at) in &mut bodies {
        if let Some(bot) = game.world.bots.get(body.0) {
            let height = body_height(bot);
            if at.scale.y != height {
                at.scale.y = height;
            }
        }
    }
}

fn sync_rings(
    game: Res<Game<Platform>>,
    mut rings: Query<(&TopRing, &mut Transform, &mut Visibility)>,
) {
    let top = game.top(0, RING_COLORS.len());
    for (ring, mut at, mut shown) in &mut rings {
        let wearer = top
            .get(ring.0)
            .map(|&specimen| &game.world.bots[game.actor(0, specimen)])
            .filter(|bot| bot.fell_at.is_none());
        match wearer {
            Some(bot) => {
                let spot = ground(bot.pos) + Vec3::Y * RING_LIFT;
                if at.translation != spot {
                    at.translation = spot;
                }
                shown.set_if_neq(Visibility::Inherited);
            }
            None => {
                shown.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;
    use std::time::Duration;

    use bevy::camera::CameraProjection;
    use bevy::light::CascadeShadowConfig;
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::sumo::platform::{BOUT_TICKS, CONTROL_COUNT, Phase, SENSE_COUNT, TOP_SPEED};
    use crate::world::World as _;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(37),
        ));
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        app.insert_resource(Game::<Platform>::new(1));
        plugin(&mut app);
        app
    }

    fn sumo(app: &mut App) -> Mut<'_, Game<Platform>> {
        app.world_mut().resource_mut::<Game<Platform>>()
    }

    fn bot_sprites(app: &mut App) -> Vec<(Transform, Visibility)> {
        let mut q = app
            .world_mut()
            .query::<(&BotSprite, &Transform, &Visibility)>();
        let mut found: Vec<_> = q.iter(app.world()).map(|(s, t, v)| (s.0, *t, *v)).collect();
        found.sort_by_key(|f| f.0);
        assert!(found.iter().map(|f| f.0).eq(0..found.len()));
        found.into_iter().map(|f| (f.1, f.2)).collect()
    }

    fn body_heights(app: &mut App) -> Vec<f32> {
        let mut q = app.world_mut().query::<(&Body, &Transform)>();
        let mut found: Vec<_> = q.iter(app.world()).map(|(b, t)| (b.0, t.scale.y)).collect();
        found.sort_by_key(|f| f.0);
        found.into_iter().map(|f| f.1).collect()
    }

    struct DrawnTile {
        entity: Entity,
        middle: f32,
        sunk: f32,
        at: Transform,
        shown: bool,
    }

    fn tiles(app: &mut App) -> Vec<DrawnTile> {
        let mut q = app
            .world_mut()
            .query::<(Entity, &Tile, &Transform, &Visibility)>();
        q.iter(app.world())
            .map(|(entity, tile, t, v)| DrawnTile {
                entity,
                middle: tile.middle,
                sunk: tile.standing.translation.y - t.translation.y,
                at: *t,
                shown: *v != Visibility::Hidden,
            })
            .collect()
    }

    fn drawn_rim(app: &mut App, radius: f32) -> f32 {
        sumo(app).world.radius = radius;
        app.update();
        tiles(app)
            .iter()
            .filter(|t| t.shown && t.sunk == 0.0)
            .map(|t| t.middle + TILE_DEPTH / 2.0)
            .fold(0.0, f32::max)
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-3
    }

    #[test]
    fn bots_are_drawn_where_the_rules_put_them() {
        let centre = WORLD_SIZE / 2.0;
        assert_eq!(ground(centre), Vec3::ZERO);
        assert_eq!(
            ground(centre + Vec2::new(3.0, 7.0)),
            Vec3::new(3.0, 0.0, -7.0)
        );
        for heading in [0.0_f32, 1.0, 2.5, 4.0, 6.0] {
            let (sin, cos) = heading.sin_cos();
            let ahead = ground(centre + Vec2::new(sin, cos));
            assert!(close(facing(heading) * Vec3::NEG_Z, ahead), "{heading}");
        }

        let mut app = test_app();
        app.update();
        let assert_drawn = |app: &mut App, count: usize| {
            let bots = sumo(app).world.bots.clone();
            let sprites = bot_sprites(app);
            assert_eq!((bots.len(), sprites.len()), (count, count));
            for (bot, (t, shown)) in bots.iter().zip(sprites) {
                assert_eq!(t.translation, ground(bot.pos));
                assert_eq!(t.rotation, facing(bot.heading));
                assert_eq!(shown, Visibility::Inherited);
            }
        };
        assert_drawn(&mut app, Platform::SIDES[0].actors);

        let moved = &mut sumo(&mut app).world.bots[5];
        (moved.pos, moved.heading) = (centre + Vec2::new(-40.0, 90.0), 2.0);
        app.update();
        assert_drawn(&mut app, Platform::SIDES[0].actors);
        let (t, _) = bot_sprites(&mut app)[5];
        assert_eq!(t.translation, Vec3::new(-40.0, 0.0, -90.0));

        for count in [3, 60, 3] {
            sumo(&mut app)
                .adopt(vec![Population::new(count, SENSE_COUNT, CONTROL_COUNT)])
                .unwrap();
            app.update();
            assert_drawn(&mut app, count);
            assert_eq!(body_heights(&mut app).len(), count);
        }
    }

    #[test]
    fn the_drawn_rim_follows_the_rules() {
        let mut app = test_app();
        app.update();
        let mut sunk_before = std::collections::HashMap::new();
        for played in 0..=BOUT_TICKS {
            let radius = PLATFORM_RADIUS * (1.0 - played as f32 / BOUT_TICKS as f32);
            let rim = drawn_rim(&mut app, radius);
            assert!((rim - radius).abs() <= BOT_RADIUS, "{rim} for {radius}");
            for tile in tiles(&mut app).iter().filter(|t| t.shown) {
                let before = sunk_before.insert(tile.entity, tile.sunk).unwrap_or(0.0);
                assert!(tile.sunk == 0.0 || radius < tile.middle);
                assert!(tile.sunk > 0.0 || radius > tile.middle - 0.1);
                assert!(tile.sunk > before || tile.sunk == 0.0);
            }
        }

        assert_eq!(drawn_rim(&mut app, 0.0), 0.0);
        assert!(tiles(&mut app).iter().all(|t| !t.shown || t.sunk > 0.0));
        assert!(drawn_rim(&mut app, PLATFORM_RADIUS) >= PLATFORM_RADIUS - TILE_DEPTH / 2.0);
        let whole = tiles(&mut app);
        assert!(whole.iter().all(|t| t.shown && t.sunk == 0.0));

        let mut middles: Vec<f32> = whole.iter().map(|t| t.middle).collect();
        middles.sort_by(f32::total_cmp);
        middles.dedup();
        assert_eq!(middles[0], TILE_DEPTH / 2.0);
        assert!(middles.windows(2).all(|w| w[1] - w[0] == TILE_DEPTH));
        for &middle in &middles {
            let ring = whole.iter().filter(|t| t.middle == middle);
            let end_to_end: f32 = ring.clone().map(|t| t.at.scale.x).sum();
            assert!(
                (end_to_end - TAU * middle).abs() < 1e-2,
                "{end_to_end} round {middle}"
            );
            for tile in ring {
                let spot = tile.at.translation;
                assert!((Vec2::new(spot.x, spot.z).length() - middle).abs() < 1e-3);
                assert_eq!(tile.at.scale.z, TILE_DEPTH);
                assert!(spot.y + tile.at.scale.y / 2.0 <= 0.0);
            }
        }

        let middle = middles[middles.len() / 2];
        assert_eq!(tile_sink(middle, middle), Some(0.0));
        assert_eq!(tile_sink(middle, PLATFORM_RADIUS), Some(0.0));
        let sinks: Vec<f32> = (1..)
            .map_while(|passed| tile_sink(middle, middle - passed as f32))
            .collect();
        assert!(sinks.len() > 1 && sinks[0] > 0.0);
        assert!(sinks.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(tile_sink(middle, middle - sinks.len() as f32 - 1.0), None);
        assert_eq!(tile_sink(middle, 0.0), None);

        let passed = 2.0;
        let radius = middle - passed;
        assert_eq!(drawn_rim(&mut app, radius), middle - TILE_DEPTH / 2.0);
        let left_by_the_bout = tiles(&mut app);
        for tile in &left_by_the_bout {
            match tile_sink(tile.middle, radius) {
                Some(sink) => assert!(tile.shown && (tile.sunk > 0.0) == (sink > 0.0)),
                None => assert!(!tile.shown),
            }
        }
        let world = &mut sumo(&mut app).world;
        world.phase = Phase::Break { played: 30 };
        world.tick += 500;
        app.update();
        let in_the_break = tiles(&mut app);
        assert!(
            left_by_the_bout
                .iter()
                .zip(&in_the_break)
                .all(|(bout, rest)| (bout.entity, bout.at, bout.shown)
                    == (rest.entity, rest.at, rest.shown))
        );

        let mut blocks = app.world_mut().query_filtered::<&Mesh3d, With<Tile>>();
        let mut blocks = blocks.iter(app.world());
        let block = blocks.next().unwrap();
        assert!(blocks.all(|other| other == block));
        let cuboid = Mesh::from(Cuboid::from_length(1.0));
        let shared = app
            .world()
            .resource::<Assets<Mesh>>()
            .get(&block.0)
            .unwrap();
        assert_eq!(shared.count_vertices(), cuboid.count_vertices());
    }

    #[test]
    fn a_braced_bot_hunkers() {
        let mut app = test_app();
        sumo(&mut app).world.bots[2].braced = true;
        app.update();
        let heights = body_heights(&mut app);
        assert!(heights[2] < heights[3]);
        assert_eq!(heights[3], 1.0);

        sumo(&mut app).world.bots[2].braced = false;
        sumo(&mut app).world.bots[3].braced = true;
        app.update();
        let heights = body_heights(&mut app);
        assert!(heights[3] < heights[2]);
    }

    #[test]
    fn a_fallen_bot_tumbles_by_the_ticks() {
        let vel = Vec2::new(1.5, -0.8);
        let way = ground(WORLD_SIZE / 2.0 + vel);
        let falls: Vec<(Vec3, f32)> = [1, 10, 30]
            .into_iter()
            .map(|since| tumble(since, vel).unwrap())
            .collect();
        assert_eq!(tumble(0, vel), Some((Vec3::ZERO, 0.0)));
        let mut before = (Vec3::ZERO, 0.0);
        for &(offset, turned) in &falls {
            assert!(offset.y < before.0.y);
            assert!(turned > before.1);
            assert!(offset.x * way.x > before.0.x * way.x && way.x > 0.0);
            assert!(offset.z * way.z > before.0.z * way.z && way.z > 0.0);
            before = (offset, turned);
        }
        assert!(tumble(FALL_TICKS - 1, vel).is_some());
        assert_eq!(tumble(FALL_TICKS, vel), None);
        assert_eq!(tumble(BREAK_TICKS, vel), None);
        assert_eq!(tumble(u32::MAX, vel), None);

        let mut app = test_app();
        let now = 700;
        let fall = |app: &mut App, since: u32| {
            let world = &mut sumo(app).world;
            world.tick = now;
            world.bots[4].vel = vel;
            world.bots[4].fell_at = Some(now - since);
            let (spot, heading) = (ground(world.bots[4].pos), world.bots[4].heading);
            app.update();
            let (t, shown) = bot_sprites(app)[4];
            (spot, heading, t, shown)
        };
        for (since, &(offset, turned)) in [1, 10, 30].into_iter().zip(&falls) {
            let (spot, heading, t, shown) = fall(&mut app, since);
            assert_eq!(shown, Visibility::Inherited);
            assert!(close(t.translation, spot + offset));
            let upright = t.rotation * Vec3::Y;
            assert!((upright.y - turned.cos()).abs() < 1e-3);
            assert_ne!(t.rotation, facing(heading));
        }
        let (.., t, _) = fall(&mut app, 10);
        assert!((t.rotation * Vec3::Y).dot(way) > 0.0);

        for since in [FALL_TICKS, BREAK_TICKS, now] {
            let (.., shown) = fall(&mut app, since);
            assert_eq!(shown, Visibility::Hidden, "{since}");
        }

        let bot = &mut sumo(&mut app).world.bots[4];
        bot.fell_at = None;
        let (spot, heading) = (ground(bot.pos), bot.heading);
        app.update();
        let (t, shown) = bot_sprites(&mut app)[4];
        assert_eq!(shown, Visibility::Inherited);
        assert_eq!(
            t,
            Transform::from_translation(spot).with_rotation(facing(heading))
        );
    }

    #[test]
    fn nothing_moves_without_a_tick() {
        let mut app = test_app();
        app.update();
        {
            let world = &mut sumo(&mut app).world;
            let played = 400;
            world.tick = played;
            world.phase = Phase::Bout {
                played,
                length: BOUT_TICKS,
            };
            world.radius = PLATFORM_RADIUS * 0.6 - 3.0;
            for (slot, since) in [(0, 0), (1, 7), (2, 30), (3, FALL_TICKS + 1)] {
                world.bots[slot].vel = Vec2::new(-1.2, 0.7);
                world.bots[slot].fell_at = Some(played - since);
            }
            world.bots[6].braced = true;
            world.bots[7].knockouts = 2;
        }
        let picture = |app: &mut App| {
            app.update();
            let mut q = app.world_mut().query::<(Entity, &Transform, &Visibility)>();
            let mut found: Vec<_> = q.iter(app.world()).map(|(e, t, v)| (e, *t, *v)).collect();
            found.sort_by_key(|f| f.0);
            found
        };
        let first = picture(&mut app);
        let before = app.world().resource::<Time>().elapsed();
        let second = picture(&mut app);
        assert_eq!(
            app.world().resource::<Time>().elapsed() - before,
            Duration::from_millis(37)
        );
        assert!(first == second);

        let sinking = tiles(&mut app)
            .iter()
            .filter(|t| t.shown && t.sunk > 0.0)
            .count();
        let tumbling = bot_sprites(&mut app)[..4]
            .iter()
            .filter(|(t, shown)| *shown != Visibility::Hidden && t.translation.y < 0.0)
            .count();
        assert!(sinking > 0);
        assert_eq!(tumbling, 2);
    }

    #[test]
    fn rings_lie_on_the_top_three_standing() {
        let mut app = test_app();
        app.update();
        let rings = |app: &mut App| {
            app.update();
            let mut q = app.world_mut().query::<(
                &TopRing,
                &Transform,
                &Visibility,
                &MeshMaterial3d<StandardMaterial>,
            )>();
            let mut found: Vec<_> = q
                .iter(app.world())
                .map(|(ring, t, v, color)| (ring.0, t.translation, *v, color.0.clone()))
                .collect();
            found.sort_by_key(|f| f.0);
            found
        };
        let found = rings(&mut app);
        assert_eq!(found.len(), RING_COLORS.len());
        assert!(found.iter().all(|f| f.2 == Visibility::Hidden));
        let materials = app.world().resource::<Assets<StandardMaterial>>();
        for (ring, (r, g, b)) in found.iter().zip(RING_COLORS) {
            let material = materials.get(&ring.3).unwrap();
            assert_eq!(material.base_color, Color::srgb_u8(r, g, b));
        }

        let scorers = [3, 8, 20];
        for (slot, knockouts) in scorers.into_iter().zip([7, 2, 1]) {
            sumo(&mut app).world.bots[slot].knockouts = knockouts;
        }
        let spots = scorers.map(|slot| ground(sumo(&mut app).world.bots[slot].pos));
        let found = rings(&mut app);
        for (rank, spot) in spots.into_iter().enumerate() {
            let at = found[rank].1;
            assert_eq!(
                (found[rank].0, found[rank].2),
                (rank, Visibility::Inherited)
            );
            assert_eq!((at.x, at.z), (spot.x, spot.z));
            assert!(at.y >= 0.0 && at.y < BOT_RADIUS / 2.0);
        }

        sumo(&mut app).world.bots[3].fell_at = Some(0);
        let found = rings(&mut app);
        assert_eq!(found[0].2, Visibility::Hidden);
        for rank in [1, 2] {
            let at = found[rank].1;
            assert_eq!(found[rank].2, Visibility::Inherited);
            assert_eq!((at.x, at.z), (spots[rank].x, spots[rank].z));
        }

        sumo(&mut app).world.bots[20].knockouts = 0;
        let found = rings(&mut app);
        assert_eq!(found[1].2, Visibility::Inherited);
        assert_eq!(found[2].2, Visibility::Hidden);
    }

    fn lens(aspect_ratio: f32) -> (Mat4, PerspectiveProjection) {
        let mut world = bevy::ecs::world::World::new();
        let entity = world.spawn_empty().id();
        camera(&mut world.commands().entity(entity));
        world.flush();
        let view_from_world = world
            .get::<Transform>(entity)
            .unwrap()
            .to_matrix()
            .inverse();
        let Some(Projection::Perspective(lens)) = world.get::<Projection>(entity) else {
            panic!("the camera has no perspective");
        };
        let lens = PerspectiveProjection {
            aspect_ratio,
            ..lens.clone()
        };
        (view_from_world, lens)
    }

    fn starting_rim() -> Vec<(Vec2, Vec3)> {
        (0..360)
            .map(|deg| Vec2::from_angle((deg as f32).to_radians()))
            .map(|out| (out, ground(WORLD_SIZE / 2.0 + out * PLATFORM_RADIUS)))
            .collect()
    }

    #[test]
    fn the_camera_frames_the_start_and_the_falls() {
        let framed = |aspect_ratio: f32, spots: &[Vec3]| {
            let (view_from_world, lens) = lens(aspect_ratio);
            let clip_from_view = lens.get_clip_from_view();
            spots.iter().all(|&spot| {
                let seen = view_from_world.transform_point3(spot);
                let on_screen = clip_from_view.project_point3(seen);
                let depth = -seen.z;
                depth > lens.near
                    && depth < lens.far
                    && on_screen.x.abs() <= 1.0
                    && on_screen.y.abs() <= 1.0
            })
        };
        let rim: Vec<Vec3> = starting_rim().into_iter().map(|(_, spot)| spot).collect();
        let falls: Vec<Vec3> = starting_rim()
            .into_iter()
            .map(|(out, spot)| spot + tumble(FALL_TICKS - 1, out * TOP_SPEED).unwrap().0)
            .collect();
        assert!(framed(16.0 / 9.0, &rim));
        assert!(framed(16.0 / 9.0, &falls));
        assert!(framed(4.0 / 3.0, &rim));
        assert!(!framed(16.0 / 9.0, &[Vec3::new(0.0, 0.0, 1.0e6)]));

        let mut app = test_app();
        app.update();
        let clouds: Vec<Transform> = app
            .world_mut()
            .query_filtered::<&Transform, With<Cloud>>()
            .iter(app.world())
            .copied()
            .collect();
        assert!(!clouds.is_empty());
        for cloud in clouds {
            let reach = cloud.scale.max_element();
            assert!(EYE.distance(cloud.translation) + reach < FAR);
            assert!(cloud.translation.y + reach < -SINK_DEPTH);
            let sight = cloud.translation - EYE;
            let behind = EYE - sight * EYE.y / sight.y;
            assert!(behind.length() > PLATFORM_RADIUS + reach * EYE.y / -sight.y);
        }
    }

    #[test]
    fn the_light_casts_shadows_across_the_starting_platform() {
        let mut app = test_app();
        app.update();
        let lights: Vec<(DirectionalLight, CascadeShadowConfig)> = app
            .world_mut()
            .query::<(&DirectionalLight, &CascadeShadowConfig)>()
            .iter(app.world())
            .map(|(light, cascades)| (*light, cascades.clone()))
            .collect();
        assert_eq!(lights.len(), 1);
        let (light, cascades) = &lights[0];
        assert!(light.shadow_maps_enabled);
        let (view_from_world, _) = lens(16.0 / 9.0);
        let depths = starting_rim()
            .into_iter()
            .map(|(_, spot)| -view_from_world.transform_point3(spot).z);
        let nearest = depths.clone().fold(f32::INFINITY, f32::min);
        let farthest = depths.fold(0.0, f32::max);
        assert!(cascades.minimum_distance < nearest);
        assert!(cascades.minimum_distance > nearest / 2.0);
        assert!(*cascades.bounds.last().unwrap() > farthest);
        assert!(cascades.bounds.is_sorted());
    }
}
