use crate::play::{Game, Phase};
use bevy::{
    asset::RenderAssetUsages,
    camera::ScalingMode,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use knotball::court::{CENTER, LINKS};

pub const SKY: Color = Color::srgb_u8(104, 224, 255);
pub const RED: Color = Color::srgb_u8(255, 128, 104);
pub const GOLD: Color = Color::srgb_u8(255, 214, 134);
pub const CREAM: Color = Color::srgb_u8(255, 248, 235);

pub fn world(pt: Vec2) -> Vec2 {
    Vec2::new(pt.x - CENTER.x, CENTER.y - pt.y)
}

pub fn at(pt: Vec2, z: f32) -> Transform {
    Transform::from_translation(world(pt).extend(z))
}

pub fn load(images: &mut Assets<Image>, bytes: &[u8]) -> Handle<Image> {
    images.add(
        Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            RenderAssetUsages::RENDER_WORLD,
        )
        .expect("embedded artwork must be a valid PNG"),
    )
}

pub fn sprite(image: Handle<Image>, size: Vec2) -> Sprite {
    Sprite {
        image,
        custom_size: Some(size),
        ..default()
    }
}

#[derive(Component)]
pub enum Part {
    Rink,
    Ring,
    Peg(usize),
    Head(usize),
    Tail(usize),
    Tether(usize),
    Flash(usize),
    Aim,
    Pulse,
}

#[derive(Resource)]
pub struct Art {
    heads: [Handle<Image>; 2],
    loose: [Handle<Image>; 2],
    caps: [Handle<Image>; 2],
    peg: Handle<Image>,
}

#[derive(Component)]
pub struct Cord(usize);
#[derive(Component)]
pub struct Tile(usize);

const STEPS: usize = 4;
const SLICES: usize = (LINKS - 1) * STEPS + 1;

fn ribbon(points: &[Vec2; LINKS]) -> Vec<[f32; 3]> {
    let mut vertices = Vec::with_capacity(SLICES * 2);
    for i in 0..SLICES {
        let n = (i / STEPS).min(LINKS - 2);
        let t = (i - n * STEPS) as f32 / STEPS as f32;
        let [a, b, c, d] =
            [n.saturating_sub(1), n, n + 1, (n + 2).min(LINKS - 1)].map(|j| world(points[j]));
        let v1 = (c - a) * 0.5;
        let v2 = a - b * 2.5 + c * 2. - d * 0.5;
        let v3 = (d - a) * 0.5 + (b - c) * 1.5;
        let pt = b + (v1 + (v2 + v3 * t) * t) * t;
        let tangent = v1 + v2 * 2. * t + v3 * 3. * t * t;
        let normal = tangent.try_normalize().unwrap_or(Vec2::X).perp() * 14.;
        vertices.extend([
            (pt + normal).extend(0.).to_array(),
            (pt - normal).extend(0.).to_array(),
        ]);
    }
    vertices
}

fn mesh(points: &[Vec2; LINKS]) -> Mesh {
    let indices = (0..SLICES as u16 - 1)
        .flat_map(|s| {
            let i = s * 2;
            [i, i + 1, i + 2, i + 2, i + 1, i + 3]
        })
        .collect();
    let uv = (0..SLICES)
        .flat_map(|s| {
            let t = s as f32 / (SLICES - 1) as f32;
            [[t, 0.], [t, 1.]]
        })
        .collect::<Vec<_>>();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_indices(Indices::U16(indices))
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, ribbon(points))
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    game: Res<Game>,
) {
    commands.spawn((
        Camera2d,
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 1000.,
                min_height: 700.,
            },
            ..OrthographicProjection::default_2d()
        }),
    ));
    let mut asset = |data: &[u8]| load(&mut images, data);
    let art = Art {
        heads: [
            asset(include_bytes!("../art/head0.png")),
            asset(include_bytes!("../art/head1.png")),
        ],
        loose: [
            asset(include_bytes!("../art/loose0.png")),
            asset(include_bytes!("../art/loose1.png")),
        ],
        caps: [
            asset(include_bytes!("../art/brace0.png")),
            asset(include_bytes!("../art/brace1.png")),
        ],
        peg: asset(include_bytes!("../art/peg.png")),
    };
    let halo = asset(include_bytes!("../art/halo.png"));
    let rink = asset(include_bytes!("../art/rink.png"));
    let weaves = [
        asset(include_bytes!("../art/weave0.png")),
        asset(include_bytes!("../art/weave1.png")),
    ];
    let tails = [
        asset(include_bytes!("../art/tail0.png")),
        asset(include_bytes!("../art/tail1.png")),
    ];
    let ring = asset(include_bytes!("../art/ring.png"));
    for tile in 0..crate::watch::TILES {
        commands.spawn((
            Tile(tile),
            Part::Rink,
            sprite(rink.clone(), CENTER * 2.),
            at(CENTER, 0.),
        ));

        commands.spawn((
            Tile(tile),
            Part::Ring,
            sprite(ring.clone(), Vec2::splat(112.)),
            at(CENTER, 7.),
        ));
        for j in 0..game.session.court().pegs.len() {
            commands.spawn((
                Tile(tile),
                Part::Peg(j),
                sprite(art.peg.clone(), Vec2::splat(80.)),
                at(CENTER, if j < 3 { 1. } else { 5. }),
            ));
        }
        for (part, z) in [(Part::Aim, 12.), (Part::Pulse, 3.)] {
            commands.spawn((
                Tile(tile),
                part,
                sprite(halo.clone(), Vec2::splat(100.)),
                at(CENTER, z),
            ));
        }
        for i in 0..2 {
            commands.spawn((
                Tile(tile),
                Cord(i),
                Mesh2d(meshes.add(mesh(&game.session.court().ropes[i].pos))),
                MeshMaterial2d(materials.add(weaves[i].clone())),
                at(CENTER, 2. + i as f32 * 0.2),
            ));
            commands.spawn((
                Tile(tile),
                Part::Head(i),
                sprite(art.heads[i].clone(), Vec2::splat(80.)),
                at(CENTER, 9. + i as f32),
            ));
            commands.spawn((
                Tile(tile),
                Part::Tail(i),
                sprite(tails[i].clone(), Vec2::splat(32.)),
                at(CENTER, 3.),
            ));
            commands.spawn((
                Tile(tile),
                Part::Tether(i),
                Sprite::from_color([SKY, RED][i], Vec2::ONE),
                at(CENTER, 6.),
            ));
            commands.spawn((
                Tile(tile),
                Part::Flash(i),
                sprite(halo.clone(), Vec2::splat(70.)),
                at(CENTER, 8.),
            ));
        }
    }
    commands.insert_resource(art);
}

type MeshQuery<'a> = (
    &'a Tile,
    &'a Cord,
    &'a Mesh2d,
    &'a mut Transform,
    &'a mut Visibility,
);
pub fn bend(game: Res<Game>, mut meshes: ResMut<Assets<Mesh>>, mut cords: Query<MeshQuery>) {
    for (tile, cord, handle, mut tf, mut vis) in &mut cords {
        let Some((court, center, scale)) = game.view(tile.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Visible;
        tf.translation = world(center).extend(tf.translation.z);
        tf.scale = Vec3::new(scale, scale, 1.);
        let mut mesh = meshes.get_mut(&handle.0).unwrap();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, ribbon(&court.ropes[cord.0].pos));
    }
}

pub fn paint(
    game: Res<Game>,
    art: Res<Art>,
    time: Res<Time>,
    mut sprites: Query<(&Tile, &Part, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    for (tile, part, mut sprite, mut tf, mut vis) in &mut sprites {
        let Some((court, center, scale)) = game.view(tile.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        tf.scale = Vec3::new(scale, scale, 1.);
        let ring = court.ring;
        let ropes = &court.ropes;

        let pos = match *part {
            Part::Rink => Some(CENTER),
            Part::Ring => Some(ring),
            Part::Peg(i) => {
                if i >= 3 && court.pegs[i].is_some() {
                    sprite.image = art.caps[i - 3].clone();
                    sprite.color = if ropes[i - 3].brace > 0 {
                        Color::WHITE
                    } else {
                        Color::srgb(0.72, 0.72, 0.74)
                    };
                }
                court.pegs[i]
            }
            Part::Tail(i) => Some(ropes[i].pos[LINKS - 1]),
            Part::Head(i) => {
                let r = &ropes[i];
                let p = r.pos[0];
                sprite.image = if r.lockout > 0 {
                    &art.loose[i]
                } else {
                    &art.heads[i]
                }
                .clone();
                sprite.flip_x = if r.hooked {
                    ring.x < p.x
                } else {
                    r.pos[1].x > p.x
                };
                Some(p)
            }
            Part::Tether(i) => {
                let r = &ropes[i];
                let delta = world(ring) - world(r.pos[0]);
                tf.rotation = Quat::from_rotation_z(delta.to_angle());
                sprite.custom_size = Some(Vec2::new(
                    (delta.length() - 22.).max(0.),
                    if r.charge > 0 { 4. } else { 8. },
                ));
                sprite.color = if r.charge > 0 { GOLD } else { [SKY, RED][i] };
                r.hooked.then_some(
                    (ring + r.pos[0]) * 0.5 - delta.normalize_or_zero() * Vec2::new(11., -11.),
                )
            }
            Part::Flash(i) => {
                let r = &ropes[i];
                let charging = r.charge > 0;
                let size = if charging {
                    62. + r.charge as f32
                } else {
                    156. - r.burst as f32 * 5.
                };
                sprite.custom_size = Some(Vec2::splat(size));
                sprite.color = if charging {
                    GOLD
                } else {
                    [SKY, RED][i].with_alpha(r.burst as f32 / 18.)
                };
                (charging || r.burst > 0).then_some(r.pos[0])
            }
            Part::Aim => {
                sprite.custom_size = Some(Vec2::splat(30.));
                sprite.color = SKY;
                game.cursor
                    .filter(|_| game.dragging)
                    .map(|p| p.clamp(Vec2::ZERO, CENTER * 2.))
            }
            Part::Pulse => {
                sprite.color = GOLD.with_alpha(0.7);
                sprite.custom_size =
                    Some(Vec2::splat(105. + (time.elapsed_secs() * 4.).sin() * 9.));
                (!game.watching && game.phase == Phase::Ready).then_some(ring)
            }
        };
        *vis = if let Some(pt) = pos {
            tf.translation = (world(center) + world(pt) * scale).extend(tf.translation.z);
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}
