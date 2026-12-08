use std::f32::consts::TAU;

use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::bees::garden::{
    BEE_RADIUS, FLOWER_RADIUS, HIVE, HIVE_RADIUS, POND_RADIUS, TRAP_RADIUS, WORLD_HEIGHT,
    WORLD_WIDTH,
};
use crate::game::Game;

const BLOOM_SECONDS: f32 = 0.3;
/// Wing beats per second of a bee that is not dry.
const WING_BEATS: f32 = 12.0;
/// Seconds between the wing beats of bee `i` and bee `i + 1`.
const WING_OFFSET: f32 = 0.029;
/// Seconds for a pond's ripple to spread out.
const RIPPLE_SECONDS: f32 = 3.0;
/// Seconds for one pulse of a trap.
const PULSE_SECONDS: f32 = 1.6;
/// Where a bee's shadow falls, from the bee's centre.
const SHADOW_OFFSET: Vec2 = Vec2::new(0.29 * BEE_RADIUS, -0.34 * BEE_RADIUS);

// Layers, back to front.
const GROUND_Z: f32 = 0.0;
const POND_Z: f32 = 1.0;
const TRAP_Z: f32 = 2.0;
const FLOWER_Z: f32 = 3.0;
const HIVE_Z: f32 = 4.0;
const SHADOW_Z: f32 = 5.0;
const BEE_Z: f32 = 6.0;
const RING_Z: f32 = 7.0;

const LETTERBOX: Color = Color::srgb_u8(38, 64, 34);
const BEE_DARK: Color = Color::srgb_u8(48, 30, 14);
const BEE_DARK_DRY: Color = Color::srgb_u8(128, 116, 100);

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(LETTERBOX))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                sync_bees,
                sync_flowers,
                sync_ponds_and_traps,
                sync_rings,
                flutter,
                ripple_and_pulse,
            )
                .chain()
                .after(crate::app::Simulation),
        );
}

#[derive(Component)]
struct BeeSprite(usize); // the bee in slot i; its meshes are children
#[derive(Component)]
struct BeeShadow(usize); // its shadow, a separate entity
#[derive(Component)]
struct Wing; // a wing, child of a BeeSprite
#[derive(Component)]
struct FlowerSprite(usize); // the flower in slot i
#[derive(Component)]
struct Wilt; // a taken flower shrinking away
#[derive(Component)]
struct PondSprite(usize); // pond i
#[derive(Component)]
struct TrapSprite(usize); // trap i
#[derive(Component)]
struct TopRing(usize); // the ring around the bee ranked i this round
/// A bee's yellow load, shown while it carries.
#[derive(Component)]
struct Load;
/// A part of a bee that swaps to its faded material while the bee is dry.
#[derive(Component)]
struct Faded {
    fresh: Handle<ColorMaterial>,
    dry: Handle<ColorMaterial>,
}
/// When a flower (or a wilting one) appeared, in `Time::elapsed_secs()`.
#[derive(Component)]
struct Born(f32);
/// A pond's ripple ring; the value offsets its phase so the ponds do not ripple in step.
#[derive(Component)]
struct Ripple(f32);

/// One mesh in one material, placed relative to its parent.
#[derive(Clone, Default)]
struct Shape {
    mesh: Handle<Mesh>,
    color: Handle<ColorMaterial>,
    at: Transform,
}

impl Shape {
    fn bundle(&self) -> (Mesh2d, MeshMaterial2d<ColorMaterial>, Transform) {
        (
            Mesh2d(self.mesh.clone()),
            MeshMaterial2d(self.color.clone()),
            self.at,
        )
    }
}

/// Every mesh and material handle, including the faded ones a dry bee swaps to.
/// `Default` gives empty handles, so the sync systems can run in a test without asset
/// storage: they take `Res<Art>` and never `Assets<_>` or `AssetServer`.
#[derive(Resource, Default)]
struct Art {
    /// Body, stripes and head, each with its faded material.
    bee: Vec<(Shape, Handle<ColorMaterial>)>,
    wings: [Shape; 2],
    wing_dry: Handle<ColorMaterial>,
    load: Shape,
    shadow: Vec<Shape>,
    /// One flower per petal colour; slot `i` uses `flowers[i % 3]`.
    flowers: [Vec<Shape>; 3],
    pond: Vec<Shape>,
    ripple: Shape,
    trap: Vec<Shape>,
    /// Gold, silver, bronze.
    rings: [Shape; 3],
}

/// A visible root entity made of `root`, with `parts` as its children.
fn spawn_parts<'a>(
    commands: &'a mut Commands,
    root: impl Bundle,
    parts: &[Shape],
) -> EntityCommands<'a> {
    let mut e = commands.spawn((root, Visibility::default()));
    e.with_children(|p| {
        for s in parts {
            p.spawn(s.bundle());
        }
    });
    e
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let mut mesh = |m: Mesh| meshes.add(m);
    let mut tone = |c: Color| materials.add(c);
    let at = |x: f32, y: f32, z: f32, angle: f32| {
        Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_z(angle))
    };

    // Meadow: ground, soft patches, speckles and tufts, all inside the world.
    commands.spawn((
        Mesh2d(mesh(Rectangle::new(WORLD_WIDTH, WORLD_HEIGHT).into())),
        MeshMaterial2d(tone(Color::srgb_u8(126, 176, 92))),
        Transform::from_xyz(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0, GROUND_Z),
    ));
    let mut rng = StdRng::seed_from_u64(0);
    let spot = |rng: &mut StdRng, margin: f32| {
        Vec2::new(
            rng.random_range(margin..WORLD_WIDTH - margin),
            rng.random_range(margin..WORLD_HEIGHT - margin),
        )
    };
    let disc = mesh(Circle::new(1.0).into());
    let patches = [
        tone(Color::srgba_u8(90, 140, 66, 70)),
        tone(Color::srgba_u8(170, 206, 116, 70)),
    ];
    for i in 0..30 {
        let r = rng.random_range(20.0..45.0);
        let p = spot(&mut rng, r);
        commands.spawn((
            Mesh2d(disc.clone()),
            MeshMaterial2d(patches[i % 2].clone()),
            Transform::from_translation(p.extend(GROUND_Z + 0.01 * (1 + i % 2) as f32))
                .with_scale(Vec3::new(r, r * rng.random_range(0.4..0.8), 1.0)),
        ));
    }
    let speckles = [
        tone(Color::srgb_u8(100, 150, 72)),
        tone(Color::srgb_u8(162, 202, 112)),
        tone(Color::srgb_u8(200, 214, 118)),
    ];
    for i in 0..260 {
        let r = rng.random_range(0.8..2.2);
        commands.spawn((
            Mesh2d(disc.clone()),
            MeshMaterial2d(speckles[i % 3].clone()),
            Transform::from_translation(spot(&mut rng, 3.0).extend(GROUND_Z + 0.05))
                .with_scale(Vec3::new(r, r, 1.0)),
        ));
    }
    let blade = mesh(
        Triangle2d::new(
            Vec2::new(-1.2, 0.0),
            Vec2::new(1.2, 0.0),
            Vec2::new(0.0, 7.0),
        )
        .into(),
    );
    let blades = [
        tone(Color::srgb_u8(80, 130, 58)),
        tone(Color::srgb_u8(146, 192, 100)),
    ];
    for i in 0..140 {
        let p = spot(&mut rng, 10.0);
        let size = rng.random_range(0.7..1.3);
        for k in [-1.0, 0.0, 1.0] {
            let lean = k * 0.45 + rng.random_range(-0.15..0.15);
            commands.spawn((
                Mesh2d(blade.clone()),
                MeshMaterial2d(blades[i % 2].clone()),
                Transform::from_translation(p.extend(GROUND_Z + 0.1))
                    .with_rotation(Quat::from_rotation_z(lean))
                    .with_scale(Vec3::splat(size)),
            ));
        }
    }

    // Hive: a honeycomb in a darker rim, with a dark entrance at the bottom.
    let mut hive = vec![
        Shape {
            mesh: mesh(RegularPolygon::new(HIVE_RADIUS, 6).into()),
            color: tone(Color::srgb_u8(168, 101, 26)),
            at: Transform::default(),
        },
        Shape {
            mesh: mesh(RegularPolygon::new(HIVE_RADIUS - 3.0, 6).into()),
            color: tone(Color::srgb_u8(240, 178, 64)),
            at: at(0.0, 0.0, 0.01, 0.0),
        },
    ];
    let cell = mesh(RegularPolygon::new(5.6, 6).into());
    let wax = tone(Color::srgb_u8(196, 120, 28));
    hive.push(Shape {
        mesh: cell.clone(),
        color: wax.clone(),
        at: at(0.0, 0.0, 0.02, 0.0),
    });
    for k in 0..6 {
        let d = Vec2::from_angle(k as f32 * TAU / 6.0) * 11.0;
        hive.push(Shape {
            mesh: cell.clone(),
            color: wax.clone(),
            at: at(d.x, d.y, 0.02, 0.0),
        });
    }
    hive.push(Shape {
        mesh: mesh(Ellipse::new(7.0, 3.5).into()),
        color: tone(Color::srgb_u8(58, 32, 8)),
        at: at(0.0, -21.0, 0.03, 0.0),
    });
    spawn_parts(
        &mut commands,
        Transform::from_translation(HIVE.extend(HIVE_Z)),
        &hive,
    );

    // Bee, modelled facing +y: body and head span -BEE_RADIUS..=BEE_RADIUS, wings stay
    // within it, only the load sticks out past the nose.
    let r = BEE_RADIUS;
    let bee = vec![
        (
            Shape {
                mesh: mesh(Ellipse::new(0.48 * r, 0.8 * r).into()),
                color: tone(Color::srgb_u8(232, 163, 32)),
                at: at(0.0, -0.2 * r, 0.0, 0.0),
            },
            tone(Color::srgb_u8(200, 182, 146)),
        ),
        (
            Shape {
                mesh: mesh(Rectangle::new(0.94 * r, 0.19 * r).into()),
                color: tone(BEE_DARK),
                at: at(0.0, -0.26 * r, 0.01, 0.0),
            },
            tone(BEE_DARK_DRY),
        ),
        (
            Shape {
                mesh: mesh(Rectangle::new(0.78 * r, 0.19 * r).into()),
                color: tone(BEE_DARK),
                at: at(0.0, -0.63 * r, 0.01, 0.0),
            },
            tone(BEE_DARK_DRY),
        ),
        (
            Shape {
                mesh: mesh(Circle::new(0.34 * r).into()),
                color: tone(BEE_DARK),
                at: at(0.0, 0.66 * r, 0.01, 0.0),
            },
            tone(BEE_DARK_DRY),
        ),
    ];
    let wing = mesh(Ellipse::new(0.29 * r, 0.55 * r).into());
    let wing_color = tone(Color::srgba_u8(232, 242, 255, 150));
    let wings = [(-0.48 * r, -0.5), (0.48 * r, 0.5)].map(|(x, angle)| Shape {
        mesh: wing.clone(),
        color: wing_color.clone(),
        at: at(x, -0.14 * r, 0.03, angle),
    });
    let shadow = vec![
        Shape {
            mesh: mesh(Circle::new(0.86 * r).into()),
            color: tone(Color::srgba(0.0, 0.0, 0.0, 0.18)),
            at: Transform::default(),
        },
        Shape {
            mesh: mesh(Circle::new(0.63 * r).into()),
            color: tone(Color::srgba(0.0, 0.0, 0.0, 0.22)),
            at: at(0.0, 0.0, 0.01, 0.0),
        },
    ];
    let load = Shape {
        mesh: mesh(Circle::new(0.3 * r).into()),
        color: tone(Color::srgb_u8(255, 228, 50)),
        at: at(0.0, 0.9 * r, -0.01, 0.0),
    };

    // Flowers: five petals around a yellow centre, drawn out to the touch radius.
    let petal = mesh(Ellipse::new(2.8, FLOWER_RADIUS / 2.0).into());
    let centre = Shape {
        mesh: mesh(Circle::new(2.8).into()),
        color: tone(Color::srgb_u8(250, 206, 50)),
        at: at(0.0, 0.0, 0.01, 0.0),
    };
    let flowers = [
        Color::srgb_u8(240, 120, 170),
        Color::srgb_u8(248, 244, 252),
        Color::srgb_u8(172, 122, 232),
    ]
    .map(|c| {
        let color = tone(c);
        let mut parts: Vec<Shape> = (0..5)
            .map(|k| {
                let angle = k as f32 * TAU / 5.0;
                let d = Vec2::from_angle(angle).rotate(Vec2::Y * FLOWER_RADIUS / 2.0);
                Shape {
                    mesh: petal.clone(),
                    color: color.clone(),
                    at: at(d.x, d.y, 0.0, angle),
                }
            })
            .collect();
        parts.push(centre.clone());
        parts
    });

    // Ponds: a soft edge, blue water and a lighter inner shape; the ripple is animated.
    let pond = vec![
        Shape {
            mesh: mesh(Circle::new(POND_RADIUS).into()),
            color: tone(Color::srgba_u8(130, 180, 196, 150)),
            at: Transform::default(),
        },
        Shape {
            mesh: mesh(Circle::new(POND_RADIUS - 4.0).into()),
            color: tone(Color::srgb_u8(52, 112, 178)),
            at: at(0.0, 0.0, 0.01, 0.0),
        },
        Shape {
            mesh: mesh(Ellipse::new(15.0, 9.0).into()),
            color: tone(Color::srgb_u8(108, 168, 222)),
            at: at(-7.0, 8.0, 0.02, 0.3),
        },
    ];
    let ripple = Shape {
        mesh: mesh(Annulus::new(0.92, 1.0).into()),
        color: tone(Color::srgba(1.0, 1.0, 1.0, 0.35)),
        at: at(0.0, 0.0, 0.03, 0.0),
    };

    // Trap: a spiky dark purple-red plant, a red lip and a dark mouth ringed with teeth.
    let mut trap = Vec::new();
    let spike = mesh(
        Triangle2d::new(
            Vec2::new(-5.0, 12.0),
            Vec2::new(5.0, 12.0),
            Vec2::new(0.0, TRAP_RADIUS),
        )
        .into(),
    );
    let spike_color = tone(Color::srgb_u8(118, 20, 48));
    let tooth = mesh(
        Triangle2d::new(
            Vec2::new(-1.7, 10.5),
            Vec2::new(0.0, 5.5),
            Vec2::new(1.7, 10.5),
        )
        .into(),
    );
    let tooth_color = tone(Color::srgb_u8(240, 230, 200));
    for k in 0..10 {
        let angle = k as f32 * TAU / 10.0;
        trap.push(Shape {
            mesh: spike.clone(),
            color: spike_color.clone(),
            at: at(0.0, 0.0, 0.0, angle + TAU / 20.0),
        });
        trap.push(Shape {
            mesh: tooth.clone(),
            color: tooth_color.clone(),
            at: at(0.0, 0.0, 0.04, angle),
        });
    }
    for (radius, color, z) in [
        (15.0, Color::srgb_u8(88, 16, 50), 0.01),
        (11.0, Color::srgb_u8(176, 40, 70), 0.02),
        (8.5, Color::srgb_u8(30, 4, 16), 0.03),
    ] {
        trap.push(Shape {
            mesh: mesh(Circle::new(radius).into()),
            color: tone(color),
            at: at(0.0, 0.0, z, 0.0),
        });
    }

    let ring = mesh(Annulus::new(1.7 * BEE_RADIUS, 2.1 * BEE_RADIUS).into());
    let rings = [(255, 205, 40), (236, 238, 245), (214, 130, 60)].map(|(r, g, b)| Shape {
        mesh: ring.clone(),
        color: tone(Color::srgb_u8(r, g, b)),
        at: Transform::default(),
    });

    commands.insert_resource(Art {
        bee,
        wings,
        wing_dry: tone(Color::srgba_u8(232, 242, 255, 70)),
        load,
        shadow,
        flowers,
        pond,
        ripple,
        trap,
        rings,
    });
}

fn bee_transform(pos: Vec2, heading: f32) -> Transform {
    Transform::from_translation(pos.extend(BEE_Z)).with_rotation(Quat::from_rotation_z(-heading))
}

fn shadow_transform(pos: Vec2) -> Transform {
    Transform::from_translation((pos + SHADOW_OFFSET).extend(SHADOW_Z))
}

fn sync_bees(
    game: Res<Game>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &BeeSprite, &mut Transform), Without<BeeShadow>>,
    mut shadows: Query<(Entity, &BeeShadow, &mut Transform), Without<BeeSprite>>,
    mut parts: Query<(&Faded, &ChildOf, &mut MeshMaterial2d<ColorMaterial>)>,
    mut loads: Query<(&ChildOf, &mut Visibility), With<Load>>,
) {
    let bees = &game.garden.bees;
    let mut have_sprite = vec![false; bees.len()];
    for (e, s, mut t) in &mut sprites {
        match bees.get(s.0) {
            Some(b) => {
                have_sprite[s.0] = true;
                *t = bee_transform(b.pos, b.heading);
            }
            None => commands.entity(e).despawn(),
        }
    }
    let mut have_shadow = vec![false; bees.len()];
    for (e, s, mut t) in &mut shadows {
        match bees.get(s.0) {
            Some(b) => {
                have_shadow[s.0] = true;
                t.translation = shadow_transform(b.pos).translation;
            }
            None => commands.entity(e).despawn(),
        }
    }
    for (i, b) in bees.iter().enumerate() {
        if !have_sprite[i] {
            commands
                .spawn((
                    BeeSprite(i),
                    bee_transform(b.pos, b.heading),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    for (s, dry) in &art.bee {
                        p.spawn((
                            s.bundle(),
                            Faded {
                                fresh: s.color.clone(),
                                dry: dry.clone(),
                            },
                        ));
                    }
                    for w in &art.wings {
                        p.spawn((
                            w.bundle(),
                            Wing,
                            Faded {
                                fresh: w.color.clone(),
                                dry: art.wing_dry.clone(),
                            },
                        ));
                    }
                    p.spawn((art.load.bundle(), Load, Visibility::Hidden));
                });
        }
        if !have_shadow[i] {
            spawn_parts(
                &mut commands,
                (BeeShadow(i), shadow_transform(b.pos)),
                &art.shadow,
            );
        }
    }

    let bee_of = |parent: Entity| {
        let (_, s, _) = sprites.get(parent).ok()?;
        bees.get(s.0)
    };
    for (f, child_of, mut m) in &mut parts {
        if let Some(b) = bee_of(child_of.parent()) {
            let want = if b.is_dry() { &f.dry } else { &f.fresh };
            if m.0 != *want {
                m.0 = want.clone();
            }
        }
    }
    for (child_of, mut v) in &mut loads {
        if let Some(b) = bee_of(child_of.parent()) {
            v.set_if_neq(if b.carrying {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

fn spawn_flower<'a>(
    commands: &'a mut Commands,
    art: &Art,
    slot: usize,
    root: impl Bundle,
) -> EntityCommands<'a> {
    spawn_parts(commands, root, &art.flowers[slot % art.flowers.len()])
}

fn sync_flowers(
    game: Res<Game>,
    art: Res<Art>,
    time: Res<Time>,
    mut commands: Commands,
    mut flowers: Query<(Entity, &FlowerSprite, &mut Transform, &mut Born), Without<Wilt>>,
    mut wilts: Query<(Entity, &mut Transform, &Born), With<Wilt>>,
) {
    let now = time.elapsed_secs();
    // While fast-forwarding a flower is full-grown at once: born long ago.
    let born = if game.fast_forward.is_some() {
        f32::NEG_INFINITY
    } else {
        now
    };
    let spots = &game.garden.flowers;
    let mut have = vec![false; spots.len()];
    for (e, f, mut t, mut b) in &mut flowers {
        let Some(&at) = spots.get(f.0) else {
            commands.entity(e).despawn();
            continue;
        };
        have[f.0] = true;
        if t.translation.truncate() != at {
            if game.fast_forward.is_none() {
                spawn_flower(&mut commands, &art, f.0, (Wilt, Born(now), *t));
            }
            t.translation = at.extend(FLOWER_Z);
            b.0 = born;
        }
        let s = bloom_scale(now - b.0);
        t.scale = Vec3::new(s, s, 1.0);
    }
    for (i, &at) in spots.iter().enumerate() {
        if !have[i] {
            let s = bloom_scale(now - born);
            let t =
                Transform::from_translation(at.extend(FLOWER_Z)).with_scale(Vec3::new(s, s, 1.0));
            spawn_flower(&mut commands, &art, i, (FlowerSprite(i), Born(born), t));
        }
    }
    for (e, mut t, b) in &mut wilts {
        let age = now - b.0;
        if age >= BLOOM_SECONDS {
            commands.entity(e).despawn();
        } else {
            let s = 1.0 - bloom_scale(age);
            t.scale = Vec3::new(s, s, 1.0);
        }
    }
}

fn sync_ponds_and_traps(
    game: Res<Game>,
    art: Res<Art>,
    mut commands: Commands,
    mut ponds: Query<(&PondSprite, &mut Transform), Without<TrapSprite>>,
    mut traps: Query<(&TrapSprite, &mut Transform), Without<PondSprite>>,
) {
    let garden = &game.garden;
    if ponds.is_empty() {
        for (i, p) in garden.ponds.iter().enumerate() {
            spawn_parts(
                &mut commands,
                (PondSprite(i), Transform::from_translation(p.extend(POND_Z))),
                &art.pond,
            )
            .with_child((art.ripple.bundle(), Ripple(i as f32 * 0.5)));
        }
    }
    for (p, mut t) in &mut ponds {
        t.translation = garden.ponds[p.0].extend(POND_Z);
    }
    if traps.is_empty() {
        for (i, p) in garden.traps.iter().enumerate() {
            spawn_parts(
                &mut commands,
                (TrapSprite(i), Transform::from_translation(p.extend(TRAP_Z))),
                &art.trap,
            );
        }
    }
    for (p, mut t) in &mut traps {
        t.translation = garden.traps[p.0].extend(TRAP_Z);
    }
}

/// Rings the round's three best-scoring bees; a rank nobody holds yet shows no ring.
fn sync_rings(
    game: Res<Game>,
    art: Res<Art>,
    mut commands: Commands,
    mut rings: Query<(&TopRing, &mut Transform, &mut Visibility)>,
) {
    let top = game.top(art.rings.len());
    let place = |rank: usize| match top.get(rank) {
        Some(&slot) => (
            Transform::from_translation(game.garden.bees[slot].pos.extend(RING_Z)),
            Visibility::Inherited,
        ),
        None => (Transform::default(), Visibility::Hidden),
    };
    if rings.is_empty() {
        for (rank, ring) in art.rings.iter().enumerate() {
            let (at, shown) = place(rank);
            commands.spawn((
                TopRing(rank),
                Mesh2d(ring.mesh.clone()),
                MeshMaterial2d(ring.color.clone()),
                at,
                shown,
            ));
        }
    }
    for (ring, mut t, mut v) in &mut rings {
        let (at, shown) = place(ring.0);
        *t = at;
        v.set_if_neq(shown);
    }
}

/// Sets every wing's `Transform.scale.x` from `wing_scale` at `Time::elapsed_secs()`.
fn flutter(
    game: Res<Game>,
    time: Res<Time>,
    sprites: Query<&BeeSprite>,
    mut wings: Query<(&ChildOf, &mut Transform), With<Wing>>,
) {
    let now = time.elapsed_secs();
    for (child_of, mut t) in &mut wings {
        if let Ok(s) = sprites.get(child_of.parent())
            && let Some(b) = game.garden.bees.get(s.0)
        {
            t.scale.x = wing_scale(now + s.0 as f32 * WING_OFFSET, b.is_dry());
        }
    }
}

/// Spreads each pond's ripple ring and makes each trap breathe, within its touch radius.
fn ripple_and_pulse(
    time: Res<Time>,
    mut ripples: Query<(&Ripple, &mut Transform), Without<TrapSprite>>,
    mut traps: Query<(&TrapSprite, &mut Transform)>,
) {
    let now = time.elapsed_secs();
    for (r, mut t) in &mut ripples {
        let radius = POND_RADIUS * (0.2 + 0.65 * (now / RIPPLE_SECONDS + r.0).fract());
        t.scale = Vec3::new(radius, radius, 1.0);
    }
    for (trap, mut t) in &mut traps {
        // Half a pulse apart, as the ponds ripple half a ripple apart.
        let phase = now / PULSE_SECONDS + trap.0 as f32 * 0.5;
        let s = 0.96 + 0.04 * (phase * TAU).sin();
        t.scale = Vec3::new(s, s, 1.0);
    }
}

/// A flower's size `age` seconds after it appeared: 0 at 0, rising to 1 at BLOOM_SECONDS.
fn bloom_scale(age: f32) -> f32 {
    let t = (age / BLOOM_SECONDS).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How wide a wing is drawn at `seconds`: swings across 0.6 within 0.2..=1.0, several
/// times a second; a dry bee's wings beat half as often.
fn wing_scale(seconds: f32, dry: bool) -> f32 {
    let beats = if dry { WING_BEATS / 2.0 } else { WING_BEATS };
    0.6 + 0.4 * (TAU * beats * seconds).sin()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::bees::garden::{CONTROL_COUNT, FLOWER_COUNT, SENSE_COUNT};
    use crate::game::{BEE_COUNT, Game};

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // After the first update, every update moves the app's clock by 37 ms.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(37),
        ));
        app.insert_resource(Game::new(1));
        app.init_resource::<Art>();
        app.add_systems(
            Update,
            (
                sync_bees,
                sync_flowers,
                sync_ponds_and_traps,
                sync_rings,
                flutter,
            )
                .chain(),
        );
        app
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    #[test]
    fn bee_sprites_follow_the_bees() {
        let mut app = test_app();
        app.update();
        assert_eq!(
            (count::<BeeSprite>(&mut app), count::<BeeShadow>(&mut app)),
            (BEE_COUNT, BEE_COUNT)
        );
        for bees in [16, 64, 24] {
            let saved = Population::new(bees, SENSE_COUNT, CONTROL_COUNT);
            app.world_mut().resource_mut::<Game>().adopt(saved).unwrap();
            app.update();
            assert_eq!(
                (count::<BeeSprite>(&mut app), count::<BeeShadow>(&mut app)),
                (bees, bees)
            );
        }

        // A sprite sits on its bee and faces the way the bee faces.
        let pos = Vec2::new(123.0, 45.0);
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.garden.bees[3].pos = pos;
            game.garden.bees[3].heading = 1.0;
        }
        app.update();
        let mut sprites = app.world_mut().query::<(&BeeSprite, &Transform)>();
        let (_, t) = sprites.iter(app.world()).find(|(s, _)| s.0 == 3).unwrap();
        assert!(t.translation.truncate().distance(pos) < 1e-4);
        // Its +y (the nose) points along the bee's forward vector (sin h, cos h).
        assert!(
            (t.rotation * Vec3::Y)
                .truncate()
                .distance(Vec2::new(1.0_f32.sin(), 1.0_f32.cos()))
                < 1e-4
        );
    }

    #[test]
    fn flowers_follow_their_slots() {
        let mut app = test_app();
        app.update();
        assert_eq!(count::<FlowerSprite>(&mut app), FLOWER_COUNT);
        let slot = |app: &mut App| {
            let mut q = app.world_mut().query::<(&FlowerSprite, &Transform)>();
            let (_, t) = q.iter(app.world()).find(|(f, _)| f.0 == 0).unwrap();
            (t.translation.truncate(), t.scale.x)
        };

        // While fast-forwarding: snap, full size, no wilting flower left behind.
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.fast_forward = Some(9);
            game.garden.flowers[0] = Vec2::new(200.0, 100.0);
        }
        app.update();
        assert_eq!(slot(&mut app), (Vec2::new(200.0, 100.0), 1.0));
        assert_eq!(count::<Wilt>(&mut app), 0);

        // At watching speed: the old flower wilts and the new one starts small.
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.fast_forward = None;
            game.garden.flowers[0] = Vec2::new(400.0, 300.0);
        }
        app.update();
        let (pos, scale) = slot(&mut app);
        assert!(pos == Vec2::new(400.0, 300.0) && scale < 1.0);
        assert_eq!(count::<Wilt>(&mut app), 1);
    }

    #[test]
    fn rings_follow_the_top_three() {
        let mut app = test_app();
        app.update();
        let rings = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query::<(&TopRing, &Transform, &Visibility)>();
            let mut found: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, v)| (r.0, t.translation.truncate(), *v))
                .collect();
            found.sort_by_key(|f| f.0);
            found
        };
        // Nobody has scored: three rings, none shown.
        let found = rings(&mut app);
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|f| f.2 == Visibility::Hidden));

        let spots = [
            Vec2::new(50.0, 60.0),
            Vec2::new(700.0, 80.0),
            Vec2::new(300.0, 400.0),
        ];
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            for (slot, score, pos) in [(8, 20, spots[1]), (3, 70, spots[0]), (20, 10, spots[2])] {
                game.garden.bees[slot].score = score;
                game.garden.bees[slot].pos = pos;
            }
        }
        app.update();
        let found = rings(&mut app);
        for (rank, spot) in spots.into_iter().enumerate() {
            assert_eq!(found[rank], (rank, spot, Visibility::Inherited));
        }

        // The third bee loses its points: its ring goes.
        app.world_mut().resource_mut::<Game>().garden.bees[20].score = 0;
        app.update();
        let found = rings(&mut app);
        assert_eq!(found[1], (1, spots[1], Visibility::Inherited));
        assert_eq!(found[2].2, Visibility::Hidden);
    }

    #[test]
    fn ponds_and_traps_follow_the_garden() {
        let mut app = test_app();
        app.update();
        assert_eq!(
            (count::<PondSprite>(&mut app), count::<TrapSprite>(&mut app)),
            (2, 2)
        );
        let ponds = [Vec2::new(100.0, 400.0), Vec2::new(800.0, 90.0)];
        let traps = [Vec2::new(640.0, 333.0), Vec2::new(250.0, 120.0)];
        {
            let mut game = app.world_mut().resource_mut::<Game>();
            game.garden.ponds = ponds;
            game.garden.traps = traps;
        }
        // Already right on the first frame after the change, and still two of each later.
        for _ in 0..3 {
            app.update();
            let mut q = app.world_mut().query::<(&PondSprite, &Transform)>();
            for (i, &want) in ponds.iter().enumerate() {
                let (_, t) = q.iter(app.world()).find(|(p, _)| p.0 == i).unwrap();
                assert_eq!(t.translation.truncate(), want);
            }
            let mut q = app.world_mut().query::<(&TrapSprite, &Transform)>();
            for (i, &want) in traps.iter().enumerate() {
                let (_, t) = q.iter(app.world()).find(|(p, _)| p.0 == i).unwrap();
                assert_eq!(t.translation.truncate(), want);
            }
            assert_eq!(
                (count::<PondSprite>(&mut app), count::<TrapSprite>(&mut app)),
                (2, 2)
            );
        }
    }

    #[test]
    fn wings_keep_moving_while_the_bees_stand_still() {
        let mut app = test_app();
        let widths = |app: &mut App| -> Vec<f32> {
            let mut q = app.world_mut().query_filtered::<&Transform, With<Wing>>();
            q.iter(app.world()).map(|t| t.scale.x).collect()
        };
        app.update();
        app.update();
        let before = widths(&mut app);
        assert_eq!(before.len(), 2 * BEE_COUNT);
        app.update();
        app.update();
        let after = widths(&mut app);
        // No tick was played, so only the clock can have moved them.
        assert!(before.iter().zip(&after).any(|(a, b)| (a - b).abs() > 1e-3));
    }

    #[test]
    fn animations_are_bounded() {
        assert_eq!(
            (
                bloom_scale(0.0),
                bloom_scale(BLOOM_SECONDS),
                bloom_scale(60.0)
            ),
            (0.0, 1.0, 1.0)
        );
        assert!(bloom_scale(BLOOM_SECONDS / 2.0) > 0.0 && bloom_scale(BLOOM_SECONDS / 2.0) < 1.0);
        let beats = |dry: bool| {
            // Count the wing's upward swings through its middle over ten seconds.
            let s: Vec<f32> = (0..=10_000)
                .map(|i| wing_scale(i as f32 / 1_000.0, dry))
                .collect();
            assert!(s.iter().all(|v| (0.2..=1.0).contains(v)));
            s.windows(2).filter(|w| w[0] < 0.6 && w[1] >= 0.6).count()
        };
        // Half as often by design; the test leaves room for a beat lost at either end.
        assert!(beats(true) >= 10 && 4 * beats(true) <= 3 * beats(false));
    }
}
