//! The reef mode's look: a sunlit lagoon of filled 2D meshes. Coral clumps to hide in, clouds
//! of glowing plankton, small silver prey and big dark hunters. Everything that moves by
//! itself (tails, plankton, the water's light) moves on the real clock and is only for show.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::app::Simulation;
use crate::game::Game;
use crate::reef::lagoon::{
    DIGEST_TICKS, FISH_PER_SIDE, FOOD_RADIUS, HUNTER_RADIUS, Lagoon, PREY_RADIUS, SHELTER_RADIUS,
};
use crate::world::{WORLD_SIZE, World};

/// Tail beats per second: prey, hunters.
const TAIL_BEATS: [f32; 2] = [3.2, 1.3];
/// How far a tail swings to each side, in radians: prey, hunters.
const TAIL_SWING: [f32; 2] = [0.5, 0.32];
/// Seconds between the tail beats of fish `i` and fish `i + 1`.
const TAIL_OFFSET: f32 = 0.071;
/// Seconds for a plankton piece to bob once.
const BOB_SECONDS: f32 = 2.6;
/// A digesting hunter's belly shrinks from 1 to this while it digests.
const BELLY_EMPTY: f32 = 0.55;
/// Where a fish's shadow falls, from the fish's centre: the light comes from the top left.
const SHADOW_OFFSET: Vec2 = Vec2::new(2.2, -2.8);

// Layers, back to front; all below the rings.
const WATER_Z: f32 = 0.0;
const FOOD_Z: f32 = 2.0;
const CORAL_Z: f32 = 3.0;
/// Prey swim over coral, so a sheltered prey stays in sight; hunters over prey.
const FISH_Z: [f32; 2] = [5.0, 6.0];
/// A fish's shadow, under every fish of its kind.
const SHADOW_DEPTH: f32 = 0.5;
/// Between two fish of a kind, so the parts of two overlapping fish do not mix.
const SLOT_DEPTH: f32 = 0.002;
/// Between two parts of one fish.
const PART_DEPTH: f32 = 0.0003;
/// A fish's parts (`part(0)` to `part(5)`) stay under the next fish of its kind, and the most
/// fish of a kind stay under the other kind's shadows.
const _: () = assert!(
    5.0 * PART_DEPTH < SLOT_DEPTH
        && FISH_Z[0] + *FISH_PER_SIDE.end() as f32 * SLOT_DEPTH < FISH_Z[1] - SHADOW_DEPTH
);

const LETTERBOX: Color = Color::srgb_u8(9, 38, 62);

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(LETTERBOX))
        .init_resource::<Art>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                sync_fish,
                cast_shadows,
                fill_bellies,
                sync_food,
                sync_coral,
                wag,
                sway,
            )
                .chain()
                .after(Simulation),
        );
}

/// The fish in slot `slot` of side `side` (0 prey, 1 hunters, as `Lagoon::SIDES`).
#[derive(Component)]
struct FishSprite {
    side: usize,
    slot: usize,
}
/// A fish's tail, child of a `FishSprite`: it swings round its own origin.
#[derive(Component)]
struct Tail {
    beats: f32,
    swing: f32,
    /// Seconds this tail is ahead of the clock, so the fish do not beat in step.
    ahead: f32,
}
/// A fish's shadow, child of a `FishSprite`.
#[derive(Component)]
struct Shadow;
/// A hunter's full belly, child of a `FishSprite`: shown while the hunter digests.
#[derive(Component)]
struct Belly;
/// Piece `i` of the plankton in the water, counted through the clumps in order.
#[derive(Component)]
struct FoodSprite(usize);
/// The coral of shelter `i`.
#[derive(Component)]
struct CoralSprite(usize);
/// A part that drifts round `home` on the real clock, never farther than `reach` on either
/// axis; `phase` is the share of a round it is ahead.
#[derive(Component)]
struct Sway {
    home: Vec3,
    reach: Vec2,
    seconds: f32,
    phase: f32,
}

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

/// A fish drawn facing +y around its centre.
#[derive(Default)]
struct FishArt {
    body: Vec<Shape>,
    /// Drawn around the tail's root, the point the tail swings round.
    tail: Vec<Shape>,
    tail_root: Vec3,
    shadow: Shape,
}

/// Every mesh and material handle of what moves. `Default` gives empty handles and no parts:
/// only `setup` needs asset storage, the sync systems take `Res<Art>`.
#[derive(Resource, Default)]
struct Art {
    /// Prey, hunters.
    fish: [FishArt; 2],
    belly: Shape,
    /// A plankton piece's parts, each with how far it bobs.
    food: Vec<(Shape, Vec2)>,
    /// One coral per colour; shelter `i` wears `coral[i % 3]`.
    coral: [Vec<Shape>; 3],
}

fn setup(
    mut commands: Commands,
    game: Res<Game<Lagoon>>,
    mut art: ResMut<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let mut mesh = |m: Mesh| meshes.add(m);
    let mut tone = |r: u8, g: u8, b: u8, a: u8| materials.add(Color::srgba_u8(r, g, b, a));
    // Every round and oval part is this one disc, scaled.
    let disc = mesh(Circle::new(1.0).into());
    let oval = |at: Vec3, half: Vec2, angle: f32, color: &Handle<ColorMaterial>| Shape {
        mesh: disc.clone(),
        color: color.clone(),
        at: Transform::from_translation(at)
            .with_rotation(Quat::from_rotation_z(angle))
            .with_scale(half.extend(1.0)),
    };
    let round = |at: Vec3, radius: f32, color: &Handle<ColorMaterial>| {
        oval(at, Vec2::splat(radius), 0.0, color)
    };
    // The same with an edge that fades away: a glow fades from its centre, a patch from
    // half-way out.
    let fading = |mesh: Handle<Mesh>| {
        move |at: Vec3, half: Vec2, angle: f32, color: &Handle<ColorMaterial>| Shape {
            mesh: mesh.clone(),
            ..oval(at, half, angle, color)
        }
    };
    let glow = fading(mesh(soft_disc(0.0)));
    let patch = fading(mesh(soft_disc(0.5)));
    let mut rng = StdRng::seed_from_u64(0);
    let size = game.world.size();
    let spot = |rng: &mut StdRng, margin: Vec2| {
        Vec2::new(
            rng.random_range(margin.x..size.x - margin.x),
            rng.random_range(margin.y..size.y - margin.y),
        )
    };
    // As many of a thing as the default board has, per unit of area.
    let area = size.element_product() / WORLD_SIZE.element_product();
    let per_area = |n: usize| (n as f32 * area).round() as usize;

    // Water, all inside the world: deep and sunlit patches, sand showing through, pebbles,
    // then what moves: streaks of light and drifting specks. Each part gets its own depth, so
    // overlapping ones never swap.
    let mut water = Vec::new();
    let mut depth = WATER_Z;
    let mut lay = |shape: Shape, sway: Option<(Vec2, f32, f32)>| {
        // Smaller steps on a bigger board, so the water stays as deep as on the default one.
        depth += 0.0005 / area.max(1.0);
        let mut shape = shape;
        shape.at.translation.z = depth;
        water.push((shape, sway));
    };
    lay(
        Shape {
            mesh: mesh(Rectangle::from_size(size).into()),
            color: tone(28, 116, 160, 255),
            at: Transform::from_translation((size / 2.0).extend(0.0)),
        },
        None,
    );
    let deep = tone(10, 66, 120, 120);
    for _ in 0..per_area(14) {
        let half = Vec2::new(rng.random_range(80.0..150.0), rng.random_range(45.0..80.0));
        lay(
            patch(spot(&mut rng, half).extend(0.0), half, 0.0, &deep),
            None,
        );
    }
    // The light falls left of the middle: lighter and lighter towards it.
    let light = tone(150, 232, 236, 120);
    let sun = Vec2::new(0.42, 0.58) * size;
    let pool = Vec2::new(sun.x, size.y - sun.y);
    lay(glow(sun.extend(0.0), pool, 0.0, &light), None);
    lay(glow(sun.extend(0.0), pool * 0.5, 0.0, &light), None);
    let sand = [tone(232, 212, 150, 96), tone(246, 232, 184, 90)];
    for _ in 0..per_area(10) {
        let r = rng.random_range(40.0..84.0);
        let half = Vec2::new(r, r * rng.random_range(0.4..0.7));
        let (at, angle) = (spot(&mut rng, Vec2::splat(r)), rng.random_range(-0.5..0.5));
        lay(patch(at.extend(0.0), half, angle, &sand[0]), None);
        lay(glow(at.extend(0.0), half * 0.7, angle, &sand[1]), None);
    }
    let pebbles = [
        tone(14, 78, 122, 150),
        tone(120, 190, 208, 130),
        tone(232, 220, 176, 120),
    ];
    for i in 0..per_area(260) {
        let r = rng.random_range(0.6..1.9);
        let at = spot(&mut rng, Vec2::splat(3.0));
        lay(round(at.extend(0.0), r, &pebbles[i % 3]), None);
    }
    // Streaks of light, three to a set, swaying a little apart.
    let streak = tone(226, 250, 255, 40);
    for _ in 0..per_area(30) {
        let reach = Vec2::new(5.0, 1.2);
        let at = spot(&mut rng, Vec2::new(30.0, 12.0));
        let angle = rng.random_range(-0.2..0.2);
        let (seconds, phase) = (rng.random_range(5.0..9.0), rng.random_range(0.0..1.0));
        for k in 0..3 {
            let half = Vec2::new(rng.random_range(7.0..15.0), 0.6);
            let off = Vec2::new(rng.random_range(-6.0..6.0), (k as f32 - 1.0) * 3.6);
            lay(
                oval((at + off).extend(0.0), half, angle, &streak),
                Some((reach, seconds, phase + 0.09 * k as f32)),
            );
        }
    }
    // Specks carried to and fro by the swell, nearly in step.
    let speck = tone(214, 240, 248, 90);
    for _ in 0..per_area(110) {
        let reach = Vec2::new(rng.random_range(8.0..16.0), rng.random_range(2.0..5.0));
        let at = spot(&mut rng, reach + 2.0);
        let r = rng.random_range(0.45..1.1);
        lay(
            round(at.extend(0.0), r, &speck),
            Some((reach, 21.0, rng.random_range(0.0..0.2))),
        );
    }
    for (shape, sway) in water {
        let mut part = commands.spawn(shape.bundle());
        if let Some((reach, seconds, phase)) = sway {
            part.insert(Sway {
                home: shape.at.translation,
                reach,
                seconds,
                phase,
            });
        }
    }

    // A fin and its mirror image on the fish's other flank.
    let mut fins = |a: Vec2, b: Vec2, c: Vec2, z: f32, color: &Handle<ColorMaterial>| {
        [-1.0, 1.0]
            .map(|side| {
                let flank = Vec2::new(side, 1.0);
                Shape {
                    mesh: mesh(Triangle2d::new(a * flank, b * flank, c * flank).into()),
                    color: color.clone(),
                    at: Transform::from_xyz(0.0, 0.0, z),
                }
            })
            .to_vec()
    };
    // The two fins of a tail, from the tail's root back and out.
    let fork = |spread: f32, length: f32| {
        [
            Vec2::new(0.0, 0.2 * length),
            Vec2::new(spread, -length),
            Vec2::new(-0.08 * spread, -0.5 * length),
        ]
    };
    let part = |k: usize| k as f32 * PART_DEPTH;

    // Prey: a small silver fish with a blue-grey back, about as long as its touch disc is
    // wide, its tail trailing behind.
    let r = PREY_RADIUS;
    let silver = tone(232, 240, 248, 255);
    let back = tone(92, 134, 184, 255);
    let ink = tone(26, 34, 54, 255);
    let shade = tone(0, 20, 44, 120);
    let prey = FishArt {
        tail: {
            let [a, b, c] = fork(0.62 * r, 0.9 * r);
            fins(a, b, c, 0.0, &tone(170, 198, 226, 255))
        },
        tail_root: Vec3::new(0.0, -0.72 * r, part(0)),
        body: vec![
            // An edge in the back's colour: silver alone is lost on sunlit sand.
            oval(
                Vec3::new(0.0, 0.05 * r, part(1)),
                Vec2::new(0.62 * r, 1.05 * r),
                0.0,
                &back,
            ),
            oval(
                Vec3::new(0.0, 0.05 * r, part(2)),
                Vec2::new(0.5 * r, 0.93 * r),
                0.0,
                &silver,
            ),
            oval(
                Vec3::new(0.0, -0.05 * r, part(3)),
                Vec2::new(0.2 * r, 0.7 * r),
                0.0,
                &back,
            ),
            round(Vec3::new(-0.27 * r, 0.56 * r, part(4)), 0.13 * r, &ink),
            round(Vec3::new(0.27 * r, 0.56 * r, part(4)), 0.13 * r, &ink),
        ],
        shadow: patch(Vec3::ZERO, Vec2::new(0.7 * r, 1.2 * r), 0.0, &shade),
    };

    // Hunter: bigger, dark, with swept side fins and amber eyes.
    let r = HUNTER_RADIUS;
    let navy = tone(26, 32, 60, 255);
    let fin = tone(48, 60, 98, 255);
    let amber = tone(255, 196, 56, 255);
    let mut body = fins(
        Vec2::new(0.3 * r, 0.35 * r),
        Vec2::new(r, -0.3 * r),
        Vec2::new(0.36 * r, -0.2 * r),
        part(1),
        &fin,
    );
    body.push(oval(
        Vec3::new(0.0, 0.05 * r, part(2)),
        Vec2::new(0.52 * r, 1.05 * r),
        0.0,
        &navy,
    ));
    body.push(oval(
        Vec3::new(0.0, -0.1 * r, part(4)),
        Vec2::new(0.15 * r, 0.62 * r),
        0.0,
        &fin,
    ));
    for side in [-1.0, 1.0] {
        body.push(round(
            Vec3::new(side * 0.28 * r, 0.64 * r, part(5)),
            0.14 * r,
            &amber,
        ));
    }
    let hunter = FishArt {
        tail: {
            let [a, b, c] = fork(0.8 * r, 0.9 * r);
            fins(a, b, c, 0.0, &fin)
        },
        tail_root: Vec3::new(0.0, -0.75 * r, part(0)),
        body,
        shadow: patch(Vec3::ZERO, Vec2::new(0.8 * r, 1.3 * r), 0.0, &shade),
    };
    // The full belly bulges out of both flanks. A mesh of its own: its scale is the digestion.
    let belly = Shape {
        mesh: mesh(Ellipse::new(0.82 * r, 0.6 * r).into()),
        color: tone(255, 150, 104, 255),
        at: Transform::from_xyz(0.0, -0.08 * r, part(3)),
    };

    // Plankton: a bright bobbing dot with three motes round it, in a glow wide enough for the
    // pieces of a clump to run together into a cloud.
    let f = FOOD_RADIUS;
    let mote = tone(246, 255, 196, 255);
    let mut food = vec![
        (
            glow(
                Vec3::ZERO,
                Vec2::splat(3.2 * f),
                0.0,
                &tone(170, 255, 130, 110),
            ),
            Vec2::ZERO,
        ),
        (
            glow(
                Vec3::new(0.0, 0.0, 0.01),
                Vec2::splat(1.2 * f),
                0.0,
                &tone(220, 255, 150, 150),
            ),
            Vec2::ZERO,
        ),
        (
            round(
                Vec3::new(0.0, 0.0, 0.02),
                0.44 * f,
                &tone(214, 255, 110, 255),
            ),
            Vec2::splat(0.22 * f),
        ),
    ];
    for k in 0..3 {
        let out = Vec2::from_angle(0.6 + k as f32 * TAU / 3.0) * 0.72 * f;
        food.push((
            round(out.extend(0.03), 0.15 * f, &mote),
            Vec2::splat(0.2 * f),
        ));
    }

    // Coral: a dark floor ringed by bright lobes that reach the shelter's edge, each with a
    // lighter crown, and a few small growths further in. The middle stays open: that is where
    // a prey hides.
    let s = SHELTER_RADIUS;
    let shade = tone(0, 24, 48, 150);
    let coral = [
        [
            (108, 38, 70),
            (236, 96, 122),
            (250, 156, 168),
            (255, 226, 216),
        ],
        [
            (118, 50, 34),
            (244, 138, 60),
            (252, 188, 112),
            (255, 238, 204),
        ],
        [
            (96, 28, 44),
            (222, 66, 72),
            (244, 128, 112),
            (255, 220, 200),
        ],
    ]
    .map(|tones| {
        let [floor, lobe, crown, tip] = tones.map(|(r, g, b)| tone(r, g, b, 255));
        let mut parts = vec![
            patch(Vec3::ZERO, Vec2::splat(1.35 * s), 0.0, &shade),
            round(Vec3::new(0.0, 0.0, 0.01), 0.9 * s, &floor),
        ];
        let grow = |parts: &mut Vec<Shape>, at: Vec2, r: f32| {
            parts.push(round(at.extend(0.02), r, &lobe));
            parts.push(round(at.extend(0.03), 0.62 * r, &crown));
            parts.push(round(at.extend(0.04), 0.22 * r, &tip));
        };
        let lobes = 10;
        for k in 0..lobes {
            let r = s * rng.random_range(0.2..0.27);
            let angle = (k as f32 + rng.random_range(-0.2..0.2)) * TAU / lobes as f32;
            grow(&mut parts, Vec2::from_angle(angle) * (s - r), r);
        }
        for k in 0..5 {
            let r = s * rng.random_range(0.08..0.13);
            let angle = (k as f32 + rng.random_range(-0.3..0.3)) * TAU / 5.0;
            let out = s * rng.random_range(0.36..0.48);
            grow(&mut parts, Vec2::from_angle(angle) * out, r);
        }
        parts
    });

    *art = Art {
        fish: [prey, hunter],
        belly,
        food,
        coral,
    };
}

/// A disc of radius 1 that is whole out to `core` and fades to nothing at its edge. Its
/// material's colour must be see-through (alpha below 1) for the fade to show.
fn soft_disc(core: f32) -> Mesh {
    const SPOKES: u32 = 64;
    // The centre, then a ring at `core` and a ring at the edge.
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut colors = vec![[1.0, 1.0, 1.0, 1.0]];
    let mut indices = Vec::new();
    for k in 0..SPOKES {
        let out = Vec2::from_angle(k as f32 * TAU / SPOKES as f32);
        positions.push((out * core).extend(0.0).to_array());
        positions.push(out.extend(0.0).to_array());
        colors.push([1.0, 1.0, 1.0, 1.0]);
        colors.push([1.0, 1.0, 1.0, 0.0]);
        let (inner, rim) = (1 + 2 * k, 2 + 2 * k);
        let (next_inner, next_rim) = (1 + 2 * ((k + 1) % SPOKES), 2 + 2 * ((k + 1) % SPOKES));
        indices.extend([0, inner, next_inner]);
        indices.extend([inner, rim, next_rim, inner, next_rim, next_inner]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// How far above its side's layer the fish in `slot` is drawn. It wraps, so that a loaded
/// crowd of more fish than a side may start with never climbs into the next layer.
fn slot_depth(slot: usize) -> f32 {
    (slot % FISH_PER_SIDE.end()) as f32 * SLOT_DEPTH
}

/// A fish's sprite: on the fish, its +y (the nose) along the fish's forward `(sin h, cos h)`.
fn fish_transform(side: usize, slot: usize, pos: Vec2, heading: f32) -> Transform {
    Transform::from_translation(pos.extend(FISH_Z[side] + slot_depth(slot)))
        .with_rotation(Quat::from_rotation_z(-heading))
}

/// Where the shadow of a fish heading `heading` lies in the fish's own frame: always
/// `SHADOW_OFFSET` away on the screen, under every fish of its side.
fn shadow_translation(slot: usize, heading: f32) -> Vec3 {
    Vec2::from_angle(heading)
        .rotate(SHADOW_OFFSET)
        .extend(-SHADOW_DEPTH - slot_depth(slot))
}

/// How big a hunter's belly is drawn with `digesting` ticks of digestion left: 1 right after
/// the catch, down to `BELLY_EMPTY`.
fn belly_scale(digesting: u32) -> f32 {
    BELLY_EMPTY + (1.0 - BELLY_EMPTY) * (digesting as f32 / DIGEST_TICKS as f32).min(1.0)
}

/// One sprite per live fish of both sides, on its fish.
fn sync_fish(
    game: Res<Game<Lagoon>>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &FishSprite, &mut Transform)>,
) {
    let lagoon = &game.world;
    let fish: [Vec<(Vec2, f32)>; 2] = [
        lagoon.prey.iter().map(|p| (p.pos, p.heading)).collect(),
        lagoon.hunters.iter().map(|h| (h.pos, h.heading)).collect(),
    ];
    let mut have = [vec![false; fish[0].len()], vec![false; fish[1].len()]];
    for (e, s, mut t) in &mut sprites {
        match fish[s.side].get(s.slot) {
            Some(&(pos, heading)) => {
                have[s.side][s.slot] = true;
                *t = fish_transform(s.side, s.slot, pos, heading);
            }
            None => commands.entity(e).despawn(),
        }
    }
    for (side, look) in art.fish.iter().enumerate() {
        for (slot, &(pos, heading)) in fish[side].iter().enumerate() {
            if have[side][slot] {
                continue;
            }
            commands
                .spawn((
                    FishSprite { side, slot },
                    fish_transform(side, slot, pos, heading),
                    Visibility::default(),
                ))
                .with_children(|p| {
                    let mut shadow = look.shadow.clone();
                    shadow.at.translation = shadow_translation(slot, heading);
                    p.spawn((shadow.bundle(), Shadow));
                    p.spawn((
                        Tail {
                            beats: TAIL_BEATS[side],
                            swing: TAIL_SWING[side],
                            ahead: slot as f32 * TAIL_OFFSET,
                        },
                        Transform::from_translation(look.tail_root),
                        Visibility::default(),
                    ))
                    .with_children(|tail| {
                        for s in &look.tail {
                            tail.spawn(s.bundle());
                        }
                    });
                    for s in &look.body {
                        p.spawn(s.bundle());
                    }
                    if side == 1 {
                        p.spawn((art.belly.bundle(), Belly, Visibility::Hidden));
                    }
                });
        }
    }
}

/// Keeps every fish's shadow on the same side of it, whichever way the fish heads.
fn cast_shadows(
    game: Res<Game<Lagoon>>,
    sprites: Query<&FishSprite>,
    mut shadows: Query<(&ChildOf, &mut Transform), With<Shadow>>,
) {
    let lagoon = &game.world;
    for (child_of, mut t) in &mut shadows {
        let Ok(s) = sprites.get(child_of.parent()) else {
            continue;
        };
        let heading = match s.side {
            0 => lagoon.prey.get(s.slot).map(|p| p.heading),
            _ => lagoon.hunters.get(s.slot).map(|h| h.heading),
        };
        if let Some(heading) = heading {
            t.translation = shadow_translation(s.slot, heading);
        }
    }
}

/// Shows the belly of every digesting hunter, smaller as the digestion goes on.
fn fill_bellies(
    game: Res<Game<Lagoon>>,
    sprites: Query<&FishSprite>,
    mut bellies: Query<(&ChildOf, &mut Transform, &mut Visibility), With<Belly>>,
) {
    for (child_of, mut t, mut v) in &mut bellies {
        if let Ok(s) = sprites.get(child_of.parent())
            && let Some(hunter) = game.world.hunters.get(s.slot)
        {
            v.set_if_neq(if hunter.digesting > 0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            let size = belly_scale(hunter.digesting);
            t.scale = Vec3::new(size, size, 1.0);
        }
    }
}

/// Moves every sprite to its spot, removes a sprite whose spot is gone, and returns the spots
/// that have no sprite yet.
fn follow<S: Component>(
    spots: &[Vec2],
    z: f32,
    slot: fn(&S) -> usize,
    sprites: &mut Query<(Entity, &S, &mut Transform)>,
    commands: &mut Commands,
) -> Vec<usize> {
    let mut have = vec![false; spots.len()];
    for (e, s, mut t) in sprites {
        match spots.get(slot(s)) {
            Some(at) => {
                have[slot(s)] = true;
                // Written only when it moved: a write makes Bevy place every child again.
                let target = at.extend(z);
                if t.translation != target {
                    t.translation = target;
                }
            }
            None => commands.entity(e).despawn(),
        }
    }
    (0..spots.len()).filter(|&i| !have[i]).collect()
}

/// One sprite per piece of plankton in the water.
fn sync_food(
    game: Res<Game<Lagoon>>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &FoodSprite, &mut Transform)>,
) {
    let pieces: Vec<Vec2> = game.world.clumps.iter().flatten().copied().collect();
    for i in follow(&pieces, FOOD_Z, |f| f.0, &mut sprites, &mut commands) {
        commands
            .spawn((
                FoodSprite(i),
                Transform::from_translation(pieces[i].extend(FOOD_Z)),
                Visibility::default(),
            ))
            .with_children(|p| {
                for (k, (shape, reach)) in art.food.iter().enumerate() {
                    let mut part = p.spawn(shape.bundle());
                    if *reach != Vec2::ZERO {
                        part.insert(Sway {
                            home: shape.at.translation,
                            reach: *reach,
                            seconds: BOB_SECONDS * (1.0 + 0.17 * k as f32),
                            phase: (i as f32 * 0.618 + k as f32 * 0.29).fract(),
                        });
                    }
                }
            });
    }
}

/// One coral per shelter, on the shelter's centre.
fn sync_coral(
    game: Res<Game<Lagoon>>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &CoralSprite, &mut Transform)>,
) {
    let shelters = &game.world.shelters;
    for i in follow(shelters, CORAL_Z, |c| c.0, &mut sprites, &mut commands) {
        commands
            .spawn((
                CoralSprite(i),
                // Turned, so two corals of one colour do not look the same.
                Transform::from_translation(shelters[i].extend(CORAL_Z))
                    .with_rotation(Quat::from_rotation_z(i as f32 * 2.4)),
                Visibility::default(),
            ))
            .with_children(|p| {
                for shape in &art.coral[i % art.coral.len()] {
                    p.spawn(shape.bundle());
                }
            });
    }
}

/// The angle of a tail at `seconds`: within `swing` to either side, `beats` times a second.
fn tail_angle(seconds: f32, beats: f32, swing: f32) -> f32 {
    swing * (TAU * beats * seconds).sin()
}

/// How far from its home a swaying part is at `seconds`: within its `reach` on both axes.
fn sway_offset(sway: &Sway, seconds: f32) -> Vec2 {
    let turn = TAU * (seconds / sway.seconds + sway.phase);
    sway.reach * Vec2::new(turn.sin(), (0.7 * turn).cos())
}

/// Swings every tail on the real clock: the game's own clock stops and speeds up.
fn wag(time: Res<Time<Real>>, mut tails: Query<(&Tail, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (tail, mut t) in &mut tails {
        t.rotation = Quat::from_rotation_z(tail_angle(now + tail.ahead, tail.beats, tail.swing));
    }
}

/// Moves every swaying part (plankton, streaks of light, specks) on the real clock.
fn sway(time: Res<Time<Real>>, mut parts: Query<(&Sway, &mut Transform)>) {
    let now = time.elapsed_secs();
    for (sway, mut t) in &mut parts {
        t.translation = sway.home + sway_offset(sway, now).extend(0.0);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use bevy::mesh::VertexAttributeValues;

    use crate::reef::lagoon::{
        BOARD_SIDES, CLUMP_COUNT, CLUMP_PIECES, CONTROL_COUNT, HUNTER_SENSES, PREY_SENSES,
        SHELTER_COUNT,
    };

    /// The reef's drawing as the game runs it, without a window: the assets are stored but
    /// never drawn, no simulation tick is played, and after the first update every update
    /// moves the app's clock by 37 ms.
    fn test_app() -> App {
        test_app_with(Game::<Lagoon>::new(1))
    }

    fn test_app_with(game: Game<Lagoon>) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(37),
        ));
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<ColorMaterial>>();
        app.insert_resource(game);
        plugin(&mut app);
        app
    }

    fn lagoon(app: &mut App) -> Mut<'_, Game<Lagoon>> {
        app.world_mut().resource_mut::<Game<Lagoon>>()
    }

    fn count<C: Component>(app: &mut App) -> usize {
        app.world_mut().query::<&C>().iter(app.world()).count()
    }

    /// How many sprites each side has.
    fn fish_sprites(app: &mut App) -> [usize; 2] {
        let mut q = app.world_mut().query::<&FishSprite>();
        [0, 1].map(|side| q.iter(app.world()).filter(|s| s.side == side).count())
    }

    /// Where the sprites of kind `S` are, sorted.
    fn spots<S: Component>(app: &mut App) -> Vec<[f32; 2]> {
        let mut q = app.world_mut().query_filtered::<&Transform, With<S>>();
        let found = q.iter(app.world()).map(|t| t.translation.truncate());
        sorted(found.collect())
    }

    fn sorted(spots: Vec<Vec2>) -> Vec<[f32; 2]> {
        let mut spots: Vec<[f32; 2]> = spots.into_iter().map(|p| p.to_array()).collect();
        spots.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        spots
    }

    /// The angle of each tail of side `side`, by its fish's slot.
    fn tail_angles(app: &mut App, side: usize) -> Vec<f32> {
        let mut tails = app
            .world_mut()
            .query_filtered::<(&ChildOf, &Transform), With<Tail>>();
        let mut found: Vec<(usize, f32)> = tails
            .iter(app.world())
            .filter_map(|(child_of, t)| {
                let fish = app.world().get::<FishSprite>(child_of.parent())?;
                (fish.side == side).then(|| (fish.slot, t.rotation.to_euler(EulerRot::ZYX).0))
            })
            .collect();
        found.sort_by_key(|f| f.0);
        found.into_iter().map(|f| f.1).collect()
    }

    #[test]
    fn fish_sprites_follow_the_fish() {
        let mut app = test_app();
        app.update();
        let sides = Lagoon::SIDES;
        assert_eq!(fish_sprites(&mut app), [sides[0].actors, sides[1].actors]);
        for counts in [[7, 3], [50, 20], [7, 3]] {
            lagoon(&mut app)
                .adopt(vec![
                    Population::new(counts[0], PREY_SENSES, CONTROL_COUNT),
                    Population::new(counts[1], HUNTER_SENSES, CONTROL_COUNT),
                ])
                .unwrap();
            app.update();
            assert_eq!(fish_sprites(&mut app), counts);
        }
        // Each fish has one tail and one shadow; only a hunter has a belly to fill.
        assert_eq!(
            (
                count::<Tail>(&mut app),
                count::<Shadow>(&mut app),
                count::<Belly>(&mut app)
            ),
            (10, 10, 3)
        );

        // A sprite sits on its fish, its +y (the nose) along the fish's forward vector.
        let spots = [Vec2::new(123.0, 45.0), Vec2::new(600.0, 333.0)];
        let headings = [1.0_f32, 4.0];
        {
            let mut game = lagoon(&mut app);
            (game.world.prey[3].pos, game.world.prey[3].heading) = (spots[0], headings[0]);
            (game.world.hunters[1].pos, game.world.hunters[1].heading) = (spots[1], headings[1]);
        }
        app.update();
        let mut sprites = app.world_mut().query::<(&FishSprite, &Transform)>();
        for (side, slot) in [(0, 3), (1, 1)] {
            let (_, t) = sprites
                .iter(app.world())
                .find(|(s, _)| (s.side, s.slot) == (side, slot))
                .unwrap();
            assert!(t.translation.truncate().distance(spots[side]) < 1e-4);
            let forward = Vec2::new(headings[side].sin(), headings[side].cos());
            assert!((t.rotation * Vec3::Y).truncate().distance(forward) < 1e-4);
            assert!(t.translation.z < 7.0, "under the rings");
        }
    }

    #[test]
    fn food_sprites_follow_the_pieces() {
        let mut app = test_app();
        app.update();
        let pieces = |app: &mut App| -> Vec<Vec2> {
            let game = lagoon(app);
            game.world.clumps.iter().flatten().copied().collect()
        };
        let all = pieces(&mut app);
        assert_eq!(all.len(), CLUMP_COUNT * CLUMP_PIECES);
        assert_eq!(spots::<FoodSprite>(&mut app), sorted(all));

        // Prey 0 eats the piece it is put on; no hunter can catch it there.
        let eat = |app: &mut App, piece: Vec2| {
            let mut game = lagoon(app);
            let world = &mut game.world;
            world.prey[0].pos = piece;
            for h in &mut world.hunters {
                h.digesting = 2;
            }
            let meals = world.prey[0].meals;
            world.begin_tick();
            world.advance(&vec![
                [0.0; CONTROL_COUNT];
                world.prey.len() + world.hunters.len()
            ]);
            assert_eq!(world.prey[0].meals, meals + 1);
        };
        let piece = pieces(&mut app)[0];
        eat(&mut app, piece);
        app.update();
        let left = pieces(&mut app);
        assert_eq!(left.len(), CLUMP_COUNT * CLUMP_PIECES - 1);
        assert_eq!(spots::<FoodSprite>(&mut app), sorted(left));

        // The last piece of a clump: a full clump comes elsewhere.
        let last = WORLD_SIZE / 2.0;
        {
            let mut game = lagoon(&mut app);
            game.world.shelters = vec![Vec2::splat(SHELTER_RADIUS)];
            game.world.clumps[1] = vec![last];
        }
        app.update();
        let few = pieces(&mut app);
        assert_eq!(few.len(), (CLUMP_COUNT - 1) * CLUMP_PIECES);
        assert_eq!(spots::<FoodSprite>(&mut app), sorted(few));
        eat(&mut app, last);
        app.update();
        let now = pieces(&mut app);
        assert_eq!(now.len(), CLUMP_COUNT * CLUMP_PIECES - 1);
        assert!(!now.contains(&last));
        assert_eq!(spots::<FoodSprite>(&mut app), sorted(now));
    }

    #[test]
    fn coral_follows_the_shelters() {
        let mut app = test_app();
        app.update();
        let shelters = lagoon(&mut app).world.shelters.clone();
        assert_eq!(shelters.len(), SHELTER_COUNT);
        assert_eq!(spots::<CoralSprite>(&mut app), sorted(shelters.clone()));

        // A new round puts the shelters elsewhere.
        {
            let mut game = lagoon(&mut app);
            let counts = game.counts();
            game.world.reset(&counts);
        }
        let moved = lagoon(&mut app).world.shelters.clone();
        assert_ne!(moved, shelters);
        app.update();
        assert_eq!(spots::<CoralSprite>(&mut app), sorted(moved));
    }

    #[test]
    fn a_digesting_hunter_shows_it() {
        let mut app = test_app();
        app.update();
        // The slots of the hunters whose belly shows, sorted.
        let full = |app: &mut App| -> Vec<usize> {
            let mut bellies = app
                .world_mut()
                .query_filtered::<(&ChildOf, &Visibility), With<Belly>>();
            let mut found: Vec<usize> = bellies
                .iter(app.world())
                .filter(|(_, v)| **v != Visibility::Hidden)
                .map(|(child_of, _)| {
                    let fish = app.world().get::<FishSprite>(child_of.parent()).unwrap();
                    assert_eq!(fish.side, 1, "only hunters digest");
                    fish.slot
                })
                .collect();
            found.sort();
            found
        };
        assert_eq!(count::<Belly>(&mut app), Lagoon::SIDES[1].actors);
        assert_eq!(full(&mut app), Vec::<usize>::new());

        {
            let mut game = lagoon(&mut app);
            game.world.hunters[2].digesting = DIGEST_TICKS;
            game.world.hunters[5].digesting = 1;
        }
        app.update();
        assert_eq!(full(&mut app), [2, 5]);

        lagoon(&mut app).world.hunters[5].digesting = 0;
        app.update();
        assert_eq!(full(&mut app), [2]);
    }

    #[test]
    fn tails_wag_on_the_real_clock() {
        let mut app = test_app();
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        app.update();
        let fish = lagoon(&mut app).world.prey[0].clone();
        // Slot 0 of each side, frame after frame, over some eleven seconds.
        let mut angles = [Vec::new(), Vec::new()];
        for _ in 0..300 {
            app.update();
            for side in [0, 1] {
                angles[side].push(tail_angles(&mut app, side)[0]);
            }
        }
        // No tick was played and the game's clock stands still: only the real clock moved them.
        assert_eq!(lagoon(&mut app).world.prey[0], fish);
        assert_eq!(app.world().resource::<Time<Virtual>>().elapsed_secs(), 0.0);
        let cycles = [0, 1].map(|side| {
            let a = &angles[side];
            assert!(a.windows(2).all(|w| (w[0] - w[1]).abs() > 1e-4));
            // Swings through the middle, one way.
            a.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
        });
        assert!(cycles[1] >= 5 && 2 * cycles[1] <= cycles[0], "{cycles:?}");
    }

    #[test]
    fn every_fish_a_side_may_start_with_has_its_own_depth() {
        let depths: Vec<f32> = (0..*FISH_PER_SIDE.end()).map(slot_depth).collect();
        assert!(depths.windows(2).all(|w| w[1] - w[0] >= SLOT_DEPTH * 0.99));
        // With 150 prey, prey 0 and 120 start on the same coral.
        assert_ne!(slot_depth(0), slot_depth(120));
    }

    #[test]
    fn the_water_fills_the_board_under_the_food() {
        let counts: Vec<usize> = Lagoon::SIDES.iter().map(|s| s.actors).collect();
        let parts = [
            WORLD_SIZE,
            Vec2::new(BOARD_SIDES.1, 1000.0),
            Vec2::new(BOARD_SIDES.0, 1090.0),
        ]
        .map(|size| {
            let mut app = test_app_with(Game::start(&counts, size, 1));
            app.update();
            // The water: every mesh that is not a sprite or a part of one.
            let mut water = app.world_mut().query_filtered::<(&Mesh2d, &Transform), (
                Without<ChildOf>,
                Without<FishSprite>,
                Without<FoodSprite>,
                Without<CoralSprite>,
            )>();
            let water: Vec<(Handle<Mesh>, Transform)> = water
                .iter(app.world())
                .map(|(mesh, t)| (mesh.0.clone(), *t))
                .collect();
            assert!(
                water
                    .iter()
                    .all(|(_, t)| (WATER_Z..FOOD_Z).contains(&t.translation.z)),
                "{size}"
            );
            // The bottom fills the board.
            let (mesh, bottom) = water
                .iter()
                .min_by(|a, b| a.1.translation.z.total_cmp(&b.1.translation.z))
                .unwrap();
            let mesh = app.world().resource::<Assets<Mesh>>().get(mesh).unwrap();
            let Some(VertexAttributeValues::Float32x3(corners)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("the bottom has no corners");
            };
            let half = corners
                .iter()
                .fold(Vec2::ZERO, |half, c| half.max(Vec2::new(c[0], c[1]).abs()));
            assert_eq!(half * bottom.scale.truncate(), size / 2.0);
            assert_eq!(bottom.translation.truncate(), size / 2.0);
            assert!(water.iter().all(|(_, t)| {
                let at = t.translation.truncate();
                at.cmpge(Vec2::ZERO).all() && at.cmple(size).all()
            }));
            water.len()
        });
        // Nearly 8 times the area, nearly 8 times the water.
        assert!(parts[1] > 7 * parts[0], "{parts:?}");
    }

    #[test]
    fn animations_are_bounded() {
        let mut app = test_app();
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        {
            let mut game = lagoon(&mut app);
            for (i, h) in game.world.hunters.iter_mut().enumerate() {
                h.digesting = (i as u32 * 17) % (DIGEST_TICKS + 1);
                h.heading = i as f32;
            }
        }
        let slack = 1e-3;
        let mut moved = 0.0_f32;
        for _ in 0..1_000 {
            app.update();
            // Every swaying part stays within its reach of its home, inside the water if it
            // is part of the water.
            let mut sways = app.world_mut().query::<(&Sway, &Transform, Has<ChildOf>)>();
            let mut swaying = 0;
            for (sway, t, is_part) in sways.iter(app.world()) {
                let off = (t.translation - sway.home).truncate();
                assert!(off.abs().cmple(sway.reach + slack).all(), "{off}");
                assert_eq!(t.translation.z, sway.home.z);
                moved = moved.max(off.length());
                if !is_part {
                    // How far a turned oval reaches along x and along y.
                    let turn = Vec2::from_angle(t.rotation.to_euler(EulerRot::ZYX).0);
                    let half = t.scale.truncate();
                    let reach = Vec2::new(
                        (half * turn).length(),
                        (half * Vec2::new(turn.y, turn.x)).length(),
                    );
                    let at = t.translation.truncate();
                    assert!(at.cmpge(reach).all(), "{at} {reach}");
                    assert!((at + reach).cmple(WORLD_SIZE).all());
                }
                swaying += 1;
            }
            let pieces = CLUMP_COUNT * CLUMP_PIECES;
            assert!(swaying > pieces && count::<FoodSprite>(&mut app) == pieces);

            for side in [0, 1] {
                let angles = tail_angles(&mut app, side);
                assert_eq!(angles.len(), Lagoon::SIDES[side].actors);
                assert!(angles.iter().all(|a| a.abs() <= TAIL_SWING[side] + slack));
            }
            // A shadow falls the same way from its fish, whichever way the fish heads.
            let mut shadows = app
                .world_mut()
                .query_filtered::<(&ChildOf, &Transform), With<Shadow>>();
            for (child_of, t) in shadows.iter(app.world()) {
                let fish = app.world().get::<Transform>(child_of.parent()).unwrap();
                let falls = (fish.rotation * t.translation).truncate();
                assert!(falls.distance(SHADOW_OFFSET) < slack, "{falls}");
            }
            let mut bellies = app.world_mut().query_filtered::<&Transform, With<Belly>>();
            for t in bellies.iter(app.world()) {
                assert!((BELLY_EMPTY..=1.0).contains(&t.scale.x) && t.scale.x == t.scale.y);
            }
        }
        assert!(moved > 1.0, "something sways");
        assert_eq!(
            (
                belly_scale(0),
                belly_scale(DIGEST_TICKS),
                belly_scale(u32::MAX)
            ),
            (BELLY_EMPTY, 1.0, 1.0)
        );
    }
}
