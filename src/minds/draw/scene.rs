use std::f32::consts::TAU;

use bevy::mesh::ConeMeshBuilder;
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use super::space::{FOG_END, MAX_ROAM};
use super::strokes::{NEGATIVE, POSITIVE, shade};
use crate::minds::abyss::BOX;

const SEABED: f32 = -BOX.y / 2.0;
const FLANK: f32 = BOX.x / 2.0;
const BACK: f32 = -BOX.z / 2.0;
const FRONT: f32 = BOX.z / 2.0;

const ROCKS: usize = 40;
const CRYSTAL_CLUSTERS: usize = 15;
const CRYSTALS_PER_CLUSTER: usize = 4;
const FLANK_REACH: f32 = 300.0;
const BACKDROP_REACH: f32 = 1100.0;
const BACKDROP_DEPTH: f32 = 1300.0;
const CLUSTER_SPREAD: f32 = 16.0;
const MOST_LEAN: f32 = 0.3;
const CRYSTAL_SIDES: u32 = 6;
const CRYSTAL_TIP: f32 = 0.3;
const CRYSTAL_GLOW: f32 = 4.0;

const SEABED_SIZE: Vec2 = Vec2::splat(2.0 * (MAX_ROAM + FOG_END));
const SEABED_MIDDLE: f32 = 0.0;
const SAND: Color = Color::srgb(0.08, 0.14, 0.3);
const STONE: Color = Color::srgb(0.12, 0.13, 0.22);

const SHAFT_TOP: f32 = 900.0;
const SHAFT_HEIGHT: f32 = 1_500.0;
const SHAFT_LIGHT: Color = Color::linear_rgba(0.12, 0.45, 1.0, 0.01);
const SHAFT_SHELLS: [f32; 4] = [1.0, 0.72, 0.46, 0.22];
const DAYLIGHT: Color = Color::srgb(0.55, 0.75, 1.0);
const DAYLIGHT_LUX: f32 = 2_500.0;
const DAYLIGHT_WAY: Vec3 = Vec3::new(0.15, -1.0, -0.4);

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub(super) enum PropKind {
    Rock,
    CrystalCyan,
    CrystalMagenta,
}

#[derive(PartialEq, Clone, Copy, Debug)]
pub(super) struct Prop {
    pub(super) at: Vec3,
    pub(super) girth: f32,
    pub(super) height: f32,
    pub(super) turn: f32,
    pub(super) kind: PropKind,
}

fn beside_the_box(at: Vec3, girth: f32) -> bool {
    at.x.abs() >= FLANK + girth
}

fn kept_out(at: Vec3, beside: bool, girth: f32) -> Vec3 {
    if beside {
        Vec3::new(
            at.x.signum() * at.x.abs().max(FLANK + girth),
            SEABED,
            at.z.min(FRONT),
        )
    } else {
        Vec3::new(at.x, SEABED, at.z.min(BACK - girth))
    }
}

fn spot(rng: &mut StdRng) -> (Vec3, bool) {
    let beside = rng.random_bool(0.45);
    let at = if beside {
        let side = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
        Vec3::new(
            side * (FLANK + rng.random_range(0.0..FLANK_REACH)),
            SEABED,
            rng.random_range(BACK..FRONT),
        )
    } else {
        Vec3::new(
            rng.random_range(-BACKDROP_REACH..BACKDROP_REACH),
            SEABED,
            BACK - rng.random_range(0.0..BACKDROP_DEPTH),
        )
    };
    (at, beside)
}

pub(super) fn scenery() -> Vec<Prop> {
    let mut rng = StdRng::seed_from_u64(0);
    let mut props = Vec::with_capacity(ROCKS + CRYSTAL_CLUSTERS * CRYSTALS_PER_CLUSTER);
    for _ in 0..ROCKS {
        let (at, beside) = spot(&mut rng);
        let girth = rng.random_range(16.0..52.0);
        props.push(Prop {
            at: kept_out(at, beside, girth),
            girth,
            height: girth * rng.random_range(0.45..0.9),
            turn: rng.random_range(0.0..TAU),
            kind: PropKind::Rock,
        });
    }
    for cluster in 0..CRYSTAL_CLUSTERS {
        let (heart, beside) = spot(&mut rng);
        let kind = if cluster % 2 == 0 {
            PropKind::CrystalCyan
        } else {
            PropKind::CrystalMagenta
        };
        for nth in 0..CRYSTALS_PER_CLUSTER {
            let girth = rng.random_range(3.5..8.0);
            let aside = Vec3::new(
                rng.random_range(-CLUSTER_SPREAD..CLUSTER_SPREAD),
                0.0,
                rng.random_range(-CLUSTER_SPREAD..CLUSTER_SPREAD),
            );
            props.push(Prop {
                at: kept_out(heart + aside, beside, girth),
                girth,
                height: rng.random_range(30.0..70.0) / (1.0 + nth as f32).sqrt(),
                turn: rng.random_range(0.0..TAU),
                kind,
            });
        }
    }
    props
}

fn standing(prop: &Prop) -> Quat {
    let spin = Quat::from_rotation_y(prop.turn);
    if prop.kind == PropKind::Rock {
        return spin;
    }
    let away = if beside_the_box(prop.at, prop.girth) {
        Vec3::X * prop.at.x.signum()
    } else {
        Vec3::NEG_Z
    };
    Quat::from_axis_angle(Vec3::Y.cross(away), MOST_LEAN * prop.turn / TAU) * spin
}

pub(super) fn shafts() -> [Transform; 6] {
    std::array::from_fn(|nth| {
        let across = (nth as f32 - 2.5) * 330.0;
        let behind = BACK - 300.0 - 170.0 * ((3 * nth) % 4) as f32;
        let girth = 110.0 + 30.0 * (nth % 3) as f32;
        let lean = Quat::from_rotation_z(0.24 - 0.02 * nth as f32);
        Transform {
            translation: Vec3::new(across, SHAFT_TOP, behind) - lean * Vec3::Y * SHAFT_HEIGHT / 2.0,
            rotation: lean,
            scale: Vec3::new(girth, SHAFT_HEIGHT, girth),
        }
    })
}

pub(super) struct SceneArt {
    seabed: Handle<Mesh>,
    sand: Handle<StandardMaterial>,
    boulder: Handle<Mesh>,
    stone: Handle<StandardMaterial>,
    crystal_stem: Handle<Mesh>,
    crystal_tip: Handle<Mesh>,
    crystals: [Handle<StandardMaterial>; 2],
    shaft: Handle<Mesh>,
    shaft_light: Handle<StandardMaterial>,
}

pub(super) fn faceted(mesh: Mesh) -> Mesh {
    mesh.with_duplicated_vertices().with_computed_flat_normals()
}

pub(super) fn art(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> SceneArt {
    let mut matte = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 1.0,
            reflectance: 0.1,
            ..default()
        })
    };
    let (sand, stone) = (matte(SAND), matte(STONE));
    let mut crystal = |hue: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: shade(hue, CRYSTAL_GLOW).into(),
            unlit: true,
            ..default()
        })
    };
    let crystals = [crystal(POSITIVE), crystal(NEGATIVE)];
    SceneArt {
        seabed: meshes.add(Plane3d::default().mesh().size(SEABED_SIZE.x, SEABED_SIZE.y)),
        sand,
        boulder: meshes.add(faceted(
            Sphere::new(1.0)
                .mesh()
                .ico(1)
                .expect("an icosphere of one subdivision"),
        )),
        stone,
        crystal_stem: meshes.add(faceted(
            Cylinder::new(1.0, 1.0)
                .mesh()
                .resolution(CRYSTAL_SIDES)
                .build(),
        )),
        crystal_tip: meshes.add(faceted(
            ConeMeshBuilder::new(1.0, 1.0, CRYSTAL_SIDES).build(),
        )),
        crystals,
        shaft: meshes.add(Cone::new(1.0, 1.0)),
        shaft_light: materials.add(StandardMaterial {
            base_color: SHAFT_LIGHT,
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
    }
}

pub(super) fn spawn(commands: &mut Commands, art: &SceneArt) {
    commands.spawn((
        DirectionalLight {
            color: DAYLIGHT,
            illuminance: DAYLIGHT_LUX,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(DAYLIGHT_WAY, Vec3::Z),
    ));
    commands.spawn((
        Mesh3d(art.seabed.clone()),
        MeshMaterial3d(art.sand.clone()),
        Transform::from_xyz(0.0, SEABED, SEABED_MIDDLE),
    ));
    for prop in scenery() {
        let stands = standing(&prop);
        let part = |mesh: &Handle<Mesh>, paint: &Handle<StandardMaterial>, low: f32, high: f32| {
            let across = Vec3::new(prop.girth, (high - low) * prop.height, prop.girth);
            (
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform {
                    translation: prop.at + stands * Vec3::Y * prop.height * (low + high) / 2.0,
                    rotation: stands,
                    scale: across,
                },
            )
        };
        let glow = match prop.kind {
            PropKind::Rock => {
                commands.spawn(part(&art.boulder, &art.stone, -0.5, 0.5));
                continue;
            }
            PropKind::CrystalCyan => &art.crystals[0],
            PropKind::CrystalMagenta => &art.crystals[1],
        };
        commands.spawn(part(&art.crystal_stem, glow, 0.0, 1.0 - CRYSTAL_TIP));
        commands.spawn(part(&art.crystal_tip, glow, 1.0 - CRYSTAL_TIP, 1.0));
    }
    for beam in shafts() {
        for shell in SHAFT_SHELLS {
            commands.spawn((
                Mesh3d(art.shaft.clone()),
                MeshMaterial3d(art.shaft_light.clone()),
                beam.with_scale(beam.scale * Vec3::new(shell, 1.0, shell)),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::primitives::MeshAabb;

    use super::*;

    fn count(props: &[Prop], wanted: fn(PropKind) -> bool) -> usize {
        props.iter().filter(|prop| wanted(prop.kind)).count()
    }

    #[test]
    fn scenery_keeps_out_of_the_box() {
        let props = scenery();
        assert_eq!(count(&props, |kind| kind == PropKind::Rock), 40);
        assert_eq!(count(&props, |kind| kind != PropKind::Rock), 60);
        assert!(count(&props, |kind| kind == PropKind::CrystalCyan) > 0);
        assert!(count(&props, |kind| kind == PropKind::CrystalMagenta) > 0);
        for prop in &props {
            let beside = prop.at.x.abs() >= 480.0 + prop.girth;
            let behind = prop.at.z <= -270.0 - prop.girth;
            assert!(beside || behind, "{prop:?}");
            assert!(prop.at.z <= 270.0, "{prop:?}");
            assert_eq!(prop.at.y, -270.0);
            assert!(prop.girth > 0.0 && prop.height > 0.0 && prop.turn.is_finite());
        }
        assert_eq!(scenery(), props);
        for prop in props.iter().filter(|prop| prop.kind != PropKind::Rock) {
            let tip = prop.at + standing(prop) * Vec3::Y * prop.height;
            assert!(tip.x.abs() >= 480.0 || tip.z <= -270.0, "{prop:?}");
            assert!(tip.y > prop.at.y);
        }

        let beams = shafts();
        assert_eq!(beams.len(), 6);
        for beam in beams {
            let top = beam.translation + beam.rotation * Vec3::Y * beam.scale.y / 2.0;
            let foot = beam.translation - beam.rotation * Vec3::Y * beam.scale.y / 2.0;
            assert!(top.y > 270.0, "{beam:?}");
            assert!(top.y > foot.y);
            let girth = beam.scale.x.max(beam.scale.z);
            assert!(
                top.z + girth < -270.0 && foot.z + girth < -270.0,
                "{beam:?}"
            );
        }
    }

    #[test]
    fn rocks_are_squashed_boulders() {
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let scenery_art = art(&mut meshes, &mut materials);
        let mut world = World::new();
        spawn(&mut world.commands(), &scenery_art);
        world.flush();

        let ball = meshes
            .get(&scenery_art.boulder)
            .and_then(|mesh| mesh.get_aabb())
            .expect("the boulder has a size");
        assert_eq!(Vec3::from(ball.center), Vec3::ZERO);
        let mut drawn = world.query::<(&Mesh3d, &Transform)>();
        let rocks: Vec<Transform> = drawn
            .iter(&world)
            .filter(|(mesh, _)| mesh.0 == scenery_art.boulder)
            .map(|(_, at)| *at)
            .collect();
        assert_eq!(rocks.len(), ROCKS);

        for prop in scenery().iter().filter(|prop| prop.kind == PropKind::Rock) {
            let [at] = rocks
                .iter()
                .filter(|at| at.translation == prop.at)
                .collect::<Vec<_>>()[..]
            else {
                panic!("one boulder is drawn where the rock stands: {prop:?}");
            };
            let half = Vec3::from(ball.half_extents) * at.scale;
            assert!((half.y - prop.height).abs() < 1e-3, "{prop:?} {half}");
            assert!(half.x <= prop.girth + 1e-3 && half.x > 0.85 * prop.girth);
            assert!(half.z <= prop.girth + 1e-3 && half.z > 0.85 * prop.girth);
            assert!(half.y < half.x.min(half.z), "{prop:?} {half}");
            assert_eq!(at.rotation, Quat::from_rotation_y(prop.turn));
        }
    }

    #[test]
    fn seabed_edges_stay_beyond_fog_end_from_roam_sphere() {
        let half = SEABED_SIZE / 2.0;
        assert!(half.x - MAX_ROAM >= FOG_END);
        assert!(half.y - MAX_ROAM - SEABED_MIDDLE.abs() >= FOG_END);
    }
}
