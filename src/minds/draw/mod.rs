use std::f32::consts::{FRAC_PI_2, PI};

use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::mesh::{ConeAnchor, ConeMeshBuilder};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;

use self::effects::{
    ANGLER_BODY, catch_flash, ember, gape, meal_flash, respawn_growth, shown_state, swell,
};
use self::layout::{
    FIN_CHORD, FIN_SPAN, JET_LENGTH, JET_RADIUS, Layout, elevator_turn, hull_mesh, layout,
    orb_radius, rudder_turn,
};
use self::observer::{Observer, place_camera};
use self::rings::{HALO_RADIUS, halo, halo_color, upward_reach};
use self::scene::{SceneArt, faceted};
use self::space::{
    ABYSS, EYE, FAR, FIELD_OF_VIEW, FOG_END, FOG_START, NEAR, body_transform, lens, line_widths,
    to_scene, usable,
};
use self::strokes::{
    AMBER, GLASS, GOLD, Kind, NEGATIVE, POSITIVE, Stroke, frame_strokes, orb_scale, shade,
    shown_controls,
};
use crate::app::Simulation;
use crate::game::Game;
use crate::minds::abyss::{Abyss, Creature, mass};
use crate::minds::angler::{ANGLER_RADIUS, ANGLERS, Angler, AnglerState};
use crate::minds::body::{BodyPlan, Shape};

mod effects;
mod layout;
mod observer;
mod rings;
#[cfg(test)]
pub(super) mod samples;
mod scene;
mod space;
mod strokes;

const AMBIENT: Color = Color::srgb(0.25, 0.4, 0.8);
const AMBIENT_LIGHT: f32 = 260.0;
const LAMP_RANGE: f32 = 140.0;
const LAMP_LIGHT: f32 = 2.0e8;
const LAMP: Color = Color::srgb(0.55, 0.85, 1.0);
const LURE_LAMP: Color = Color::srgb(1.0, 0.75, 0.3);
const LURE_LAMP_LIGHT: f32 = 5.0e8;

const GLASS_TINT: f32 = 0.008;
const ORB_GLOW: f32 = 10.0;
const JET_GLOW: f32 = 8.0;
const MOTE_RADIUS: f32 = 2.0;
const MOTE_GLOW: f32 = 9.0;
const FIN_THICKNESS: f32 = 0.3;
const HALO_TUBE: f32 = 0.7;
const CATCH_FLASH_SIZE: f32 = 12.0;
const MEAL_FLASH_SIZE: f32 = 7.0;
const FLASH_GLOW: f32 = 10.0;

const ANGLER_SKIN: Color = Color::srgb(0.38, 0.24, 0.58);
const ANGLER_TOOTH: LinearRgba = LinearRgba::rgb(0.9, 0.95, 0.7);
const TOOTH_GLOW: f32 = 1.6;
const ANGLER_GIRTH: Vec3 = Vec3::new(0.85, 0.9, 0.8);
const JAW_HINGE: f32 = 8.0;
const JAW_LENGTH: f32 = ANGLER_RADIUS - JAW_HINGE + 2.0;
const JAW_WIDTH: f32 = 15.0;
const JAW_THICKNESS: f32 = 3.5;
const TEETH: [f32; 3] = [0.45, 0.65, 0.85];
const TOOTH_LENGTH: f32 = 7.0;
const TOOTH_GIRTH: f32 = 1.6;
const ANGLER_EYE: Vec3 = Vec3::new(14.5, 12.0, -12.5);
const EYE_SIZE: f32 = 4.2;
const EYE_GLOW: f32 = 12.0;
const EMBER_SIZE: f32 = 5.0;
const EMBER_GLOW: f32 = 7.0;
const BROW: Vec3 = Vec3::new(0.0, 22.0, -8.0);
const BLOOM: Bloom = Bloom {
    intensity: 0.3,
    prefilter: BloomPrefilter {
        threshold: 0.8,
        threshold_softness: 0.5,
    },
    composite_mode: BloomCompositeMode::Additive,
    ..Bloom::NATURAL
};
const PULSE_BIAS: f32 = -4.0e-5;
const _: () = assert!(PULSE_BIAS > -5.0e-4 && PULSE_BIAS < 0.0);

/// The `minds` mode's look, in 3D: glass bodies built from their networks, the motes, the
/// anglers and the seabed. Everything it draws follows the rules' state alone, never the clock.
pub fn plugin(app: &mut App) {
    systems(app);
    observer::plugin(app);
    app.init_gizmo_group::<Filaments>()
        .init_gizmo_group::<Pulses>()
        .add_systems(
            Update,
            (tune_gizmos.after(watch_target), paint).after(collect_strokes),
        );
}

fn systems(app: &mut App) {
    app.insert_resource(ClearColor(ABYSS))
        .insert_resource(GlobalAmbientLight {
            color: AMBIENT,
            brightness: AMBIENT_LIGHT,
            ..default()
        })
        .init_resource::<Art>()
        .init_resource::<Bodies>()
        .init_resource::<Observer>()
        .init_resource::<Target>()
        .init_resource::<Strokes>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                (
                    read_plans,
                    sync_bodies,
                    sync_orbs,
                    sync_fins,
                    sync_motes,
                    sync_anglers,
                    sync_flashes,
                    sync_halos,
                    place_camera,
                    collect_strokes,
                )
                    .chain()
                    .after(Simulation),
                (watch_target, fit_lens).chain(),
            ),
        );
}

/// The camera in front of the box, a little above its middle, looking at its centre. The observer
/// can orbit, pan, zoom, free-fly, or follow a creature from here, and bright colours bloom and
/// fade with distance into the dark.
pub fn camera(camera: &mut EntityCommands) {
    camera.insert((
        Camera3d::default(),
        Projection::from(PerspectiveProjection {
            fov: FIELD_OF_VIEW,
            near: NEAR,
            far: FAR,
            ..default()
        }),
        Transform::from_translation(EYE).looking_at(Vec3::ZERO, Vec3::Y),
        Hdr,
        BLOOM,
        Tonemapping::TonyMcMapface,
        DebandDither::Enabled,
        DistanceFog {
            color: ABYSS,
            falloff: FogFalloff::Linear {
                start: FOG_START,
                end: FOG_END,
            },
            ..default()
        },
    ));
}

#[derive(Resource, Default)]
struct Target(Option<UVec2>);

#[derive(Clone)]
struct Built {
    plan: BodyPlan,
    shape: Shape,
    layout: Layout,
    senses: Vec<f32>,
    alpha: f32,
}

#[derive(Resource, Default)]
struct Bodies(Vec<Built>);

#[derive(Resource, Default)]
struct Strokes(Vec<Stroke>);

#[derive(Default, Reflect, GizmoConfigGroup)]
struct Filaments;

#[derive(Default, Reflect, GizmoConfigGroup)]
struct Pulses;

#[derive(Component)]
struct BodySprite(usize);

#[derive(Component)]
struct Grown(Shape);

#[derive(Component)]
struct Orb {
    slot: usize,
    neuron: usize,
}

#[derive(Component)]
struct Fin {
    slot: usize,
    control: usize,
}

#[derive(Component)]
struct Jet(usize);

#[derive(Component)]
struct MoteSprite(usize);

#[derive(Component)]
struct AnglerSprite(usize);

#[derive(Component)]
struct Jaw {
    angler: usize,
    upper: bool,
}

#[derive(Component)]
struct Eye(usize);

#[derive(Component)]
struct Ember(usize);

#[derive(Component)]
struct LureSprite(usize);

#[derive(Component)]
struct CatchFlash(usize);

#[derive(Component)]
struct MealFlash(usize);

#[derive(Component)]
struct Halo(usize);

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

    fn placed(&self, at: Transform) -> Self {
        Part { at, ..self.clone() }
    }
}

#[derive(Resource, Default)]
struct Art {
    hull: Part,
    orb: Part,
    orb_signs: [Handle<StandardMaterial>; 2],
    rudder: Part,
    elevator: Part,
    jet: Part,
    mote: Part,
    angler: Vec<Part>,
    jaw: Vec<Part>,
    eyes: [Part; 2],
    eye_lit: Handle<StandardMaterial>,
    eye_dark: Handle<StandardMaterial>,
    ember: Part,
    catch_flash: Part,
    meal_flash: Part,
    halo: Handle<Mesh>,
    halos: [Handle<StandardMaterial>; 3],
}

fn body_scale(genes: usize) -> f32 {
    mass(genes).sqrt()
}

fn since(kept: Option<(u32, Vec3)>, tick: u32) -> Option<u32> {
    kept.and_then(|(at_tick, _)| tick.checked_sub(at_tick))
}

fn body_pose(creature: &Creature, genes: usize, tick: u32) -> Transform {
    let grown = respawn_growth(since(creature.last_catch, tick));
    body_transform(
        creature.pos,
        creature.frame().forward,
        body_scale(genes) * grown,
    )
}

fn angler_pose(angler: &Angler) -> Transform {
    body_transform(
        angler.pos,
        angler.frame().forward,
        swell(angler.state, angler.ticks),
    )
}

fn jaw_turn(upper: bool, state: AnglerState) -> Quat {
    let half = gape(state) / 2.0;
    if upper {
        Quat::from_rotation_x(half)
    } else {
        Quat::from_rotation_x(-half) * Quat::from_rotation_z(PI)
    }
}

fn jet_pose(mount: Vec3, thrust: f32) -> (Transform, Visibility) {
    (
        Transform::from_translation(mount).with_scale(Vec3::new(
            JET_RADIUS,
            JET_RADIUS,
            JET_LENGTH * thrust,
        )),
        if thrust > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    )
}

fn flash_pose(
    kept: Option<(u32, Vec3)>,
    tick: u32,
    left: fn(Option<u32>) -> Option<f32>,
    size: f32,
) -> Option<Transform> {
    let (_, place) = kept?;
    let left = left(since(kept, tick))?;
    Some(Transform::from_translation(to_scene(place)).with_scale(Vec3::splat(size * left)))
}

fn shown(pose: Option<Transform>) -> (Transform, Visibility) {
    match pose {
        Some(at) => (at, Visibility::Inherited),
        None => (Transform::default(), Visibility::Hidden),
    }
}

fn show(pose: Option<Transform>, at: &mut Mut<Transform>, visible: &mut Mut<Visibility>) {
    match pose {
        Some(pose) => {
            at.set_if_neq(pose);
            visible.set_if_neq(Visibility::Inherited);
        }
        None => {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}

fn glowing(hue: LinearRgba, level: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: shade(hue, level).into(),
        unlit: true,
        ..default()
    }
}

fn angler_parts(ball: &Part, spike: &Part) -> Vec<Part> {
    let ahead = Quat::from_rotation_x(-FRAC_PI_2);
    let girth = ANGLER_GIRTH * ANGLER_BODY;
    let spine = |along: f32, lean: f32| {
        let stands = Quat::from_rotation_x(lean);
        spike.placed(Transform {
            translation: Vec3::new(0.0, 0.8 * girth.y, along) + stands * Vec3::Y * 5.0,
            rotation: stands,
            scale: Vec3::new(2.2, 14.0, 2.2),
        })
    };
    let side_fin = |side: f32| {
        let splayed = Quat::from_rotation_z(-side * 1.9) * Quat::from_rotation_x(0.5);
        spike.placed(Transform {
            translation: Vec3::new(side * 0.85 * girth.x, -4.0, 4.0) + splayed * Vec3::Y * 6.0,
            rotation: splayed,
            scale: Vec3::new(1.5, 16.0, 6.0),
        })
    };
    vec![
        ball.placed(Transform::from_scale(girth)),
        spike.placed(Transform {
            translation: Vec3::Z * (girth.z + 6.0),
            rotation: ahead,
            scale: Vec3::new(2.0, 18.0, 14.0),
        }),
        side_fin(-1.0),
        side_fin(1.0),
        spine(-8.0, -0.3),
        spine(-1.0, 0.0),
        spine(6.0, 0.3),
        spine(12.0, 0.6),
    ]
}

fn jaw_parts(plate: &Part, tooth: &Part) -> Vec<Part> {
    let ahead = Quat::from_rotation_x(-FRAC_PI_2);
    let mut parts = vec![plate.placed(Transform {
        translation: Vec3::new(0.0, JAW_THICKNESS / 2.0, -JAW_LENGTH / 2.0),
        rotation: ahead,
        scale: Vec3::new(JAW_WIDTH, JAW_LENGTH, JAW_THICKNESS),
    })];
    let fang = |x: f32, along: f32| {
        tooth.placed(Transform {
            translation: Vec3::new(x, -TOOTH_LENGTH / 2.0, -JAW_LENGTH * along),
            rotation: Quat::from_rotation_x(PI),
            scale: Vec3::new(TOOTH_GIRTH, TOOTH_LENGTH, TOOTH_GIRTH),
        })
    };
    for along in TEETH {
        for side in [-1.0, 1.0] {
            parts.push(fang(side * JAW_WIDTH * (1.0 - along), along));
        }
    }
    parts.push(fang(0.0, 0.97));
    parts
}

fn setup(
    mut commands: Commands,
    mut art: ResMut<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let scenery: SceneArt = scene::art(&mut meshes, &mut materials);
    scene::spawn(&mut commands, &scenery);

    let part = |mesh: Handle<Mesh>, material: Handle<StandardMaterial>| Part {
        mesh,
        material,
        at: Transform::default(),
    };
    let glass = materials.add(StandardMaterial {
        base_color: Color::from(GLASS).with_alpha(GLASS_TINT),
        alpha_mode: AlphaMode::Add,
        perceptual_roughness: 0.25,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let ball = meshes.add(
        Sphere::new(1.0)
            .mesh()
            .ico(2)
            .expect("an icosphere of two subdivisions"),
    );
    let facets = meshes.add(faceted(
        Sphere::new(1.0)
            .mesh()
            .ico(1)
            .expect("an icosphere of one subdivision"),
    ));
    let spike = meshes.add(faceted(ConeMeshBuilder::new(1.0, 1.0, 5).build()));
    let astern = Quat::from_rotation_x(FRAC_PI_2);
    let plate = |across: Vec3| {
        Cuboid::from_size(across + Vec3::Z * FIN_CHORD)
            .mesh()
            .build()
            .translated_by(Vec3::Z * FIN_CHORD / 2.0)
    };

    art.hull = part(meshes.add(hull_mesh()), glass.clone());
    art.orb_signs = [POSITIVE, NEGATIVE].map(|hue| materials.add(glowing(hue, ORB_GLOW)));
    art.orb = part(ball.clone(), art.orb_signs[0].clone());
    art.rudder = part(
        meshes.add(plate(Vec3::new(FIN_THICKNESS, 2.0 * FIN_SPAN, 0.0))),
        glass.clone(),
    );
    art.elevator = part(
        meshes.add(plate(Vec3::new(2.0 * FIN_SPAN, FIN_THICKNESS, 0.0))),
        glass,
    );
    art.jet = part(
        meshes.add(
            ConeMeshBuilder::new(1.0, 1.0, 8)
                .anchor(ConeAnchor::Base)
                .build()
                .rotated_by(astern),
        ),
        materials.add(StandardMaterial {
            alpha_mode: AlphaMode::Add,
            ..glowing(POSITIVE, JET_GLOW)
        }),
    );
    art.mote = part(
        meshes.add(
            Sphere::new(MOTE_RADIUS)
                .mesh()
                .ico(1)
                .expect("an icosphere of one subdivision"),
        ),
        materials.add(glowing(GOLD, MOTE_GLOW)),
    );

    let skin = materials.add(StandardMaterial {
        base_color: ANGLER_SKIN,
        perceptual_roughness: 1.0,
        reflectance: 0.05,
        ..default()
    });
    let bone = materials.add(glowing(ANGLER_TOOTH, TOOTH_GLOW));
    art.angler = angler_parts(
        &part(facets, skin.clone()),
        &part(spike.clone(), skin.clone()),
    );
    art.jaw = jaw_parts(&part(spike.clone(), skin), &part(spike, bone));
    art.eye_lit = materials.add(glowing(AMBER, EYE_GLOW));
    art.eye_dark = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        perceptual_roughness: 0.3,
        ..default()
    });
    art.eyes = [-1.0, 1.0].map(|side| {
        part(ball.clone(), art.eye_dark.clone()).placed(
            Transform::from_translation(ANGLER_EYE * Vec3::new(side, 1.0, 1.0))
                .with_scale(Vec3::splat(EYE_SIZE)),
        )
    });
    art.ember = part(ball.clone(), materials.add(glowing(GLASS, EMBER_GLOW)))
        .placed(Transform::from_xyz(0.0, 0.0, -ANGLER_RADIUS + 6.0));
    art.catch_flash = part(
        ball.clone(),
        materials.add(glowing(LinearRgba::WHITE, FLASH_GLOW)),
    );
    art.meal_flash = part(ball, materials.add(glowing(GOLD, FLASH_GLOW)));

    art.halo = meshes.add(Torus {
        minor_radius: HALO_TUBE,
        major_radius: HALO_RADIUS,
    });
    art.halos = std::array::from_fn(|rank| {
        materials.add(StandardMaterial {
            base_color: halo_color(rank).into(),
            unlit: true,
            fog_enabled: false,
            ..default()
        })
    });
    for rank in 0..art.halos.len() {
        commands.spawn((
            Halo(rank),
            Mesh3d(art.halo.clone()),
            MeshMaterial3d(art.halos[rank].clone()),
            Visibility::Hidden,
        ));
    }

    for angler in 0..ANGLERS {
        commands
            .spawn((
                AnglerSprite(angler),
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|body| {
                for part in &art.angler {
                    body.spawn(part.bundle());
                }
                for eye in &art.eyes {
                    body.spawn((Eye(angler), eye.bundle()));
                }
                body.spawn((Ember(angler), art.ember.bundle(), Visibility::Hidden));
                for upper in [true, false] {
                    body.spawn((
                        Jaw { angler, upper },
                        Transform::from_xyz(0.0, 0.0, -JAW_HINGE),
                        Visibility::default(),
                    ))
                    .with_children(|jaw| {
                        for part in &art.jaw {
                            jaw.spawn(part.bundle());
                        }
                    });
                }
            });
        commands.spawn((
            LureSprite(angler),
            art.mote.bundle(),
            Visibility::default(),
            PointLight {
                color: LURE_LAMP,
                intensity: LURE_LAMP_LIGHT,
                range: LAMP_RANGE,
                shadow_maps_enabled: false,
                ..default()
            },
        ));
    }
}

fn read_plans(game: Res<Game<Abyss>>, mut bodies: ResMut<Bodies>) {
    let brains = game.populations[0].species();
    bodies.0.truncate(brains.len());
    for (slot, brain) in brains.iter().enumerate() {
        let network = brain.ann();
        let plan = BodyPlan::of(network);
        let shape = plan.shape();
        match bodies.0.get_mut(slot) {
            Some(built) => {
                if built.shape != shape {
                    built.layout = layout(&shape);
                    built.shape = shape;
                }
                built.plan = plan;
                built.senses.clear();
                built.senses.extend_from_slice(network.input());
                built.alpha = network.alpha();
            }
            None => bodies.0.push(Built {
                plan,
                layout: layout(&shape),
                shape,
                senses: network.input().to_vec(),
                alpha: network.alpha(),
            }),
        }
    }
}

fn spawn_parts(body: &mut ChildSpawnerCommands, art: &Art, slot: usize, built: &Built) {
    let glass = built.layout.hull;
    body.spawn(art.hull.placed(Transform::from_scale(glass.xxy())).bundle());
    for (neuron, &seat) in built.layout.orbs.iter().enumerate() {
        let rest = orb_radius(built.plan.neurons[neuron].control) * orb_scale(0.0, 0);
        body.spawn((
            Orb { slot, neuron },
            art.orb
                .placed(Transform::from_translation(seat).with_scale(Vec3::splat(rest)))
                .bundle(),
        ));
    }
    let [rudder, elevator, jet] = built.layout.mounts;
    for (control, fin, mount) in [(0, &art.rudder, rudder), (1, &art.elevator, elevator)] {
        body.spawn((
            Fin { slot, control },
            fin.placed(Transform::from_translation(mount)).bundle(),
        ));
    }
    let (at, visible) = jet_pose(jet, 0.0);
    body.spawn((Jet(slot), art.jet.placed(at).bundle(), visible));
    body.spawn(PointLight {
        color: LAMP,
        intensity: LAMP_LIGHT,
        range: LAMP_RANGE,
        shadow_maps_enabled: false,
        ..default()
    });
}

fn sync_bodies(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &BodySprite, &mut Transform, &mut Grown)>,
) {
    let abyss = &game.world;
    let alive = bodies.0.len().min(abyss.creatures.len());
    let mut drawn = vec![false; alive];
    for (entity, sprite, mut at, mut grown) in &mut sprites {
        let slot = sprite.0;
        if slot >= alive {
            commands.entity(entity).despawn();
            continue;
        }
        drawn[slot] = true;
        let built = &bodies.0[slot];
        at.set_if_neq(body_pose(
            &abyss.creatures[slot],
            built.plan.genes,
            abyss.tick,
        ));
        if grown.0 != built.shape {
            grown.0 = built.shape.clone();
            commands
                .entity(entity)
                .despawn_children()
                .with_children(|body| spawn_parts(body, &art, slot, built));
        }
    }
    for slot in (0..alive).filter(|&slot| !drawn[slot]) {
        let built = &bodies.0[slot];
        commands
            .spawn((
                BodySprite(slot),
                Grown(built.shape.clone()),
                body_pose(&abyss.creatures[slot], built.plan.genes, abyss.tick),
                Visibility::default(),
            ))
            .with_children(|body| spawn_parts(body, &art, slot, built));
    }
}

fn sync_orbs(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    art: Res<Art>,
    mut orbs: Query<(&Orb, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let tick = game.world.tick;
    for (orb, mut at, mut paint) in &mut orbs {
        let Some(neuron) = bodies
            .0
            .get(orb.slot)
            .and_then(|built| built.plan.neurons.get(orb.neuron))
        else {
            continue;
        };
        let size = Vec3::splat(orb_radius(neuron.control) * orb_scale(neuron.value, tick));
        if at.scale != size {
            at.scale = size;
        }
        let negative = tick > 0 && neuron.value.is_finite() && neuron.value < 0.0;
        let sign = &art.orb_signs[usize::from(negative)];
        if paint.0 != *sign {
            paint.0 = sign.clone();
        }
    }
}

fn sync_fins(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    mut fins: Query<(&Fin, &mut Transform), Without<Jet>>,
    mut jets: Query<(&Jet, &mut Transform, &mut Visibility)>,
) {
    let tick = game.world.tick;
    let shown_by = |slot: usize| {
        bodies
            .0
            .get(slot)
            .map(|built| (shown_controls(&built.plan, tick), built.layout.mounts))
    };
    for (fin, mut at) in &mut fins {
        let Some(([yaw, pitch, _], _)) = shown_by(fin.slot) else {
            continue;
        };
        let turn = match fin.control {
            0 => rudder_turn(yaw),
            _ => elevator_turn(pitch),
        };
        if at.rotation != turn {
            at.rotation = turn;
        }
    }
    for (jet, mut at, mut visible) in &mut jets {
        let Some(([_, _, thrust], [_, _, mount])) = shown_by(jet.0) else {
            continue;
        };
        let (pose, now_visible) = jet_pose(mount, thrust);
        at.set_if_neq(pose);
        visible.set_if_neq(now_visible);
    }
}

fn sync_motes(
    game: Res<Game<Abyss>>,
    art: Res<Art>,
    mut commands: Commands,
    mut sprites: Query<(Entity, &MoteSprite, &mut Transform)>,
) {
    let motes = &game.world.motes;
    let mut drawn = vec![false; motes.len()];
    for (entity, sprite, mut at) in &mut sprites {
        match motes.get(sprite.0) {
            Some(mote) => {
                drawn[sprite.0] = true;
                at.set_if_neq(Transform::from_translation(to_scene(mote.pos)));
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (slot, mote) in motes.iter().enumerate() {
        if !drawn[slot] {
            let at = Transform::from_translation(to_scene(mote.pos));
            commands.spawn((
                MoteSprite(slot),
                art.mote.placed(at).bundle(),
                Visibility::default(),
            ));
        }
    }
}

type Others<A, B> = (Without<A>, Without<B>);
type NoBodyJawOrLure = (Without<AnglerSprite>, Without<Jaw>, Without<LureSprite>);

fn sync_anglers(
    game: Res<Game<Abyss>>,
    art: Res<Art>,
    mut sprites: Query<(&AnglerSprite, &mut Transform), Others<Jaw, LureSprite>>,
    mut jaws: Query<(&Jaw, &mut Transform), Others<AnglerSprite, LureSprite>>,
    mut lures: Query<(&LureSprite, &mut Transform), Others<AnglerSprite, Jaw>>,
    mut eyes: Query<(&Eye, &mut MeshMaterial3d<StandardMaterial>)>,
    mut embers: Query<(&Ember, &mut Transform, &mut Visibility), NoBodyJawOrLure>,
) {
    let (anglers, tick) = (&game.world.anglers, game.world.tick);
    for (sprite, mut at) in &mut sprites {
        if let Some(angler) = anglers.get(sprite.0) {
            at.set_if_neq(angler_pose(angler));
        }
    }
    for (jaw, mut at) in &mut jaws {
        if let Some(angler) = anglers.get(jaw.angler) {
            let turn = jaw_turn(jaw.upper, shown_state(angler, tick));
            if at.rotation != turn {
                at.rotation = turn;
            }
        }
    }
    for (lure, mut at) in &mut lures {
        if let Some(angler) = anglers.get(lure.0) {
            at.set_if_neq(Transform::from_translation(to_scene(angler.lure())));
        }
    }
    for (eye, mut paint) in &mut eyes {
        if let Some(angler) = anglers.get(eye.0) {
            let glow = if angler.hungry() {
                &art.eye_lit
            } else {
                &art.eye_dark
            };
            if paint.0 != *glow {
                paint.0 = glow.clone();
            }
        }
    }
    for (ember, mut at, mut visible) in &mut embers {
        let pose = anglers
            .get(ember.0)
            .and_then(|angler| self::ember(angler.state, angler.ticks))
            .map(|left| art.ember.at.with_scale(Vec3::splat(EMBER_SIZE * left)));
        show(pose, &mut at, &mut visible);
    }
}

fn sync_flashes(
    game: Res<Game<Abyss>>,
    art: Res<Art>,
    mut commands: Commands,
    mut catches: Query<(Entity, &CatchFlash, &mut Transform, &mut Visibility), Without<MealFlash>>,
    mut meals: Query<(Entity, &MealFlash, &mut Transform, &mut Visibility), Without<CatchFlash>>,
) {
    let (creatures, tick) = (&game.world.creatures, game.world.tick);
    let burst =
        |creature: &Creature| flash_pose(creature.last_catch, tick, catch_flash, CATCH_FLASH_SIZE);
    let gulp =
        |creature: &Creature| flash_pose(creature.last_meal, tick, meal_flash, MEAL_FLASH_SIZE);
    let mut drawn = vec![false; creatures.len()];
    for (entity, flash, mut at, mut visible) in &mut catches {
        match creatures.get(flash.0) {
            Some(creature) => {
                drawn[flash.0] = true;
                show(burst(creature), &mut at, &mut visible);
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (entity, flash, mut at, mut visible) in &mut meals {
        match creatures.get(flash.0) {
            Some(creature) => show(gulp(creature), &mut at, &mut visible),
            None => commands.entity(entity).despawn(),
        }
    }
    for (slot, creature) in creatures.iter().enumerate() {
        if !drawn[slot] {
            let (at, visible) = shown(burst(creature));
            commands.spawn((
                CatchFlash(slot),
                art.catch_flash.placed(at).bundle(),
                visible,
            ));
            let (at, visible) = shown(gulp(creature));
            commands.spawn((MealFlash(slot), art.meal_flash.placed(at).bundle(), visible));
        }
    }
}

fn sync_halos(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    mut halos: Query<(&Halo, &mut Transform, &mut Visibility)>,
) {
    let top = game.top(0, halos.iter().len());
    for (ring, mut at, mut visible) in &mut halos {
        let pose = top.get(ring.0).and_then(|&holder| {
            let creature = game.world.creatures.get(game.actor(0, holder))?;
            let built = bodies.0.get(holder)?;
            let reach = upward_reach(&built.layout, body_scale(built.plan.genes), creature.pitch);
            Some(halo(to_scene(creature.pos), reach))
        });
        show(pose, &mut at, &mut visible);
    }
}

fn collect_strokes(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    observer: Res<Observer>,
    mut strokes: ResMut<Strokes>,
) {
    frame_strokes(
        &game.world,
        &bodies.0,
        observer.settled_eye(),
        &mut strokes.0,
    );
}

fn line_config(pulses: bool, target: Option<UVec2>) -> GizmoConfig {
    let [thin, thick] = line_widths(target);
    GizmoConfig {
        line: GizmoLineConfig {
            width: if pulses { thick } else { thin },
            perspective: false,
            style: GizmoLineStyle::Solid,
            ..default()
        },
        depth_bias: if pulses { PULSE_BIAS } else { 0.0 },
        ..default()
    }
}

fn tune<Group: GizmoConfigGroup>(store: &mut ResMut<GizmoConfigStore>, wanted: GizmoConfig) {
    let (held, _) = store.config::<Group>();
    if held.line.width != wanted.line.width || held.depth_bias != wanted.depth_bias {
        *store.config_mut::<Group>().0 = wanted;
    }
}

fn tune_gizmos(target: Res<Target>, mut store: ResMut<GizmoConfigStore>) {
    tune::<Filaments>(&mut store, line_config(false, target.0));
    tune::<Pulses>(&mut store, line_config(true, target.0));
}

fn paint(strokes: Res<Strokes>, mut filaments: Gizmos<Filaments>, mut pulses: Gizmos<Pulses>) {
    for stroke in &strokes.0 {
        match stroke.kind {
            Kind::Bead => pulses.line(stroke.from, stroke.to, stroke.color),
            _ => filaments.line(stroke.from, stroke.to, stroke.color),
        }
    }
}

fn watch_target(cameras: Query<&Camera, With<Camera3d>>, mut target: ResMut<Target>) {
    let seen = cameras
        .iter()
        .find_map(|camera| usable(camera.physical_target_size()));
    if seen.is_some() && target.0 != seen {
        target.0 = seen;
    }
}

fn fit_lens(target: Res<Target>, mut cameras: Query<&mut Projection, With<Camera3d>>) {
    let fov = lens(target.0);
    for mut projection in &mut cameras {
        let fitted = matches!(&*projection, Projection::Perspective(optics) if optics.fov == fov);
        if !fitted && let Projection::Perspective(optics) = &mut *projection {
            optics.fov = fov;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bevy::camera::primitives::MeshAabb;
    use bevy::camera::{CameraProjection, CameraUpdateSystems};
    use bevy::ecs::change_detection::Tick;
    use bevy::render::camera::camera_system;
    use bevy::render::texture::ManualTextureViews;
    use bevy::window::{
        PrimaryWindow, WindowCreated, WindowResized, WindowResolution, WindowScaleFactorChanged,
    };
    use fluffy_penguin::genetic_algorithm::Population;

    use super::effects::{CATCH_TICKS, FLASH_TICKS, MEAL_TICKS, RESPAWN_TICKS};
    use super::layout::{FIN_SWING, FRESH_HULL};
    use super::samples::{
        fresh, grown_population, mean_genome, output, plan, rest, senseless,
        strike_that_catches_at_once,
    };
    use super::space::{field_of_view, light_at};
    use super::strokes::{FILAMENT_FLOOR, TENDRIL_FLOOR};
    use super::*;
    use crate::game::{EVOLVE_INTERVAL, default_counts};
    use crate::minds::abyss::{
        BOX, CONTROL_COUNT, CREATURE_RADIUS, FRESH_GENES, MAX_PITCH, MIN_MOTES, SENSE_COUNT, frame,
    };
    use crate::minds::angler::{DIGEST_TICKS, Lunge};
    use crate::world::{ROUND_TICKS, WORLD_SIZE};

    #[derive(Resource, Default)]
    struct Crafted(Vec<(usize, BodyPlan)>);

    fn craft(crafted: Res<Crafted>, mut bodies: ResMut<Bodies>) {
        for (slot, plan) in &crafted.0 {
            let built = &mut bodies.0[*slot];
            built.plan = plan.clone();
            built.shape = plan.shape();
            built.layout = layout(&built.shape);
        }
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(37),
        ));
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        app.insert_resource(Game::<Abyss>::start(
            &default_counts::<Abyss>(),
            WORLD_SIZE,
            1,
        ));
        systems(&mut app);
        app
    }

    fn crafted_app() -> App {
        let mut app = test_app();
        app.init_resource::<Crafted>()
            .add_systems(Update, craft.after(read_plans).before(sync_bodies));
        app
    }

    fn minds(app: &mut App) -> Mut<'_, Game<Abyss>> {
        app.world_mut().resource_mut::<Game<Abyss>>()
    }

    fn adopt(app: &mut App, population: Population<f32>) {
        minds(app)
            .adopt(vec![population])
            .expect("the abyss adopts the population");
        app.update();
    }

    fn seeded(brains: usize) -> Population<f32> {
        Population::with_seed(brains, SENSE_COUNT, CONTROL_COUNT, 7)
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-3
    }

    fn built(app: &App, slot: usize) -> &Built {
        &app.world().resource::<Bodies>().0[slot]
    }

    fn art(app: &App) -> &Art {
        app.world().resource::<Art>()
    }

    fn sprites<M: Component>(
        app: &mut App,
        slot: fn(&M) -> usize,
    ) -> Vec<(Entity, Transform, Visibility)> {
        let mut query = app
            .world_mut()
            .query::<(Entity, &M, &Transform, &Visibility)>();
        let mut found: Vec<_> = query
            .iter(app.world())
            .map(|(entity, marker, at, shown)| (slot(marker), entity, *at, *shown))
            .collect();
        found.sort_by_key(|sprite| sprite.0);
        assert!(found.iter().map(|sprite| sprite.0).eq(0..found.len()));
        found
            .into_iter()
            .map(|(_, entity, at, shown)| (entity, at, shown))
            .collect()
    }

    fn bodies(app: &mut App) -> Vec<(Entity, Transform, Visibility)> {
        sprites(app, |body: &BodySprite| body.0)
    }

    fn children(app: &App, parent: Entity) -> Vec<Entity> {
        app.world()
            .get::<Children>(parent)
            .map(|children| children.to_vec())
            .unwrap_or_default()
    }

    fn worn(app: &App, entity: Entity) -> (AssetId<Mesh>, AssetId<StandardMaterial>) {
        let entity = app.world().entity(entity);
        (
            entity.get::<Mesh3d>().unwrap().0.id(),
            entity
                .get::<MeshMaterial3d<StandardMaterial>>()
                .unwrap()
                .0
                .id(),
        )
    }

    fn hull_of(app: &App, body: Entity) -> Transform {
        let glass = art(app).hull.mesh.id();
        let hulls: Vec<Entity> = children(app, body)
            .into_iter()
            .filter(|&part| {
                app.world()
                    .get::<Mesh3d>(part)
                    .is_some_and(|mesh| mesh.0.id() == glass)
            })
            .collect();
        assert_eq!(hulls.len(), 1);
        *app.world().get::<Transform>(hulls[0]).unwrap()
    }

    fn fin(app: &mut App, slot: usize, control: usize) -> Transform {
        let mut query = app.world_mut().query::<(&Fin, &Transform)>();
        let found: Vec<Transform> = query
            .iter(app.world())
            .filter(|(fin, _)| fin.slot == slot && fin.control == control)
            .map(|(_, at)| *at)
            .collect();
        assert_eq!(found.len(), 1);
        found[0]
    }

    fn jet(app: &mut App, slot: usize) -> (Transform, Visibility) {
        let mut query = app.world_mut().query::<(&Jet, &Transform, &Visibility)>();
        let found: Vec<_> = query
            .iter(app.world())
            .filter(|(jet, _, _)| jet.0 == slot)
            .map(|(_, at, shown)| (*at, *shown))
            .collect();
        assert_eq!(found.len(), 1);
        found[0]
    }

    fn steered(shape: &Shape, controls: [f32; CONTROL_COUNT]) -> BodyPlan {
        let mut steered = plan(shape);
        for (control, wanted) in controls.into_iter().enumerate() {
            let root = &mut steered.neurons[output(shape, control)];
            (root.value, root.weight) = (1.0, wanted);
        }
        steered
    }

    fn craft_slot(app: &mut App, slot: usize, crafted: &BodyPlan) {
        app.world_mut().resource_mut::<Crafted>().0 = vec![(slot, crafted.clone())];
        app.update();
    }

    fn assert_drawn_where_the_rules_have_it(app: &mut App) {
        let (creatures, motes, anglers) = {
            let abyss = &minds(app).world;
            (
                abyss.creatures.clone(),
                abyss.motes.clone(),
                abyss.anglers.clone(),
            )
        };
        let glow = (art(app).mote.mesh.id(), art(app).mote.material.id());

        let drawn = bodies(app);
        assert_eq!(drawn.len(), creatures.len());
        for ((_, at, _), creature) in drawn.iter().zip(&creatures) {
            assert_eq!(at.translation, to_scene(creature.pos));
            assert!(close(at.rotation * Vec3::NEG_Z, creature.frame().forward));
        }

        let drawn = sprites(app, |mote: &MoteSprite| mote.0);
        assert_eq!(drawn.len(), motes.len());
        for ((entity, at, shown), mote) in drawn.iter().zip(&motes) {
            assert_eq!(at.translation, to_scene(mote.pos));
            assert_eq!((at.scale, *shown), (Vec3::ONE, Visibility::Inherited));
            assert_eq!(worn(app, *entity), glow);
        }

        let drawn = sprites(app, |lure: &LureSprite| lure.0);
        assert_eq!(drawn.len(), anglers.len());
        for ((entity, at, shown), angler) in drawn.iter().zip(&anglers) {
            assert_eq!(at.translation, to_scene(angler.lure()));
            assert_eq!((at.scale, *shown), (Vec3::ONE, Visibility::Inherited));
            assert_eq!(worn(app, *entity), glow);
        }

        let drawn = sprites(app, |angler: &AnglerSprite| angler.0);
        assert_eq!(drawn.len(), anglers.len());
        for ((_, at, _), angler) in drawn.iter().zip(&anglers) {
            assert_eq!(at.translation, to_scene(angler.pos));
            assert!(close(at.rotation * Vec3::NEG_Z, angler.frame().forward));
        }
    }

    #[test]
    fn everything_is_drawn_where_the_rules_have_it() {
        let mut app = test_app();
        app.update();
        assert_drawn_where_the_rules_have_it(&mut app);

        for (yaw, pitch) in [(0.0, -MAX_PITCH), (2.0, 0.0), (4.0, MAX_PITCH)] {
            {
                let abyss = &mut minds(&mut app).world;
                let creature = &mut abyss.creatures[3];
                creature.pos = Vec3::new(100.0 + 200.0 * yaw, 300.0, 50.0);
                (creature.yaw, creature.pitch) = (yaw, pitch);
                abyss.motes[5].pos = Vec3::new(40.0 + 40.0 * yaw, 500.0, 20.0);
                let angler = &mut abyss.anglers[1];
                angler.pos = Vec3::new(800.0, 100.0 + 50.0 * yaw, 400.0);
                (angler.yaw, angler.pitch) = (yaw, pitch);
            }
            app.update();
            assert_drawn_where_the_rules_have_it(&mut app);
        }
    }

    #[test]
    fn fins_swing_the_way_the_nose_turns() {
        let swing = FIN_SWING.sin();
        let trailing = |turn: Quat| turn * Vec3::Z;
        assert!((trailing(rudder_turn(1.0)).x - swing).abs() < 1e-6);
        assert!((trailing(rudder_turn(-1.0)).x + swing).abs() < 1e-6);
        assert_eq!(trailing(rudder_turn(1.0)).y, 0.0);
        assert!((trailing(elevator_turn(1.0)).y - swing).abs() < 1e-6);
        assert!((trailing(elevator_turn(-1.0)).y + swing).abs() < 1e-6);
        assert_eq!(trailing(elevator_turn(1.0)).x, 0.0);
        assert_eq!(rudder_turn(0.0), Quat::IDENTITY);
        assert_eq!(elevator_turn(0.0), Quat::IDENTITY);
        for yaw in [0.0, 1.0, 2.5, -2.0] {
            assert!(frame(yaw + 0.1, 0.0).forward.dot(frame(yaw, 0.0).right) > 0.0);
        }
        for pitch in [-0.8, 0.0, 0.8] {
            assert!(frame(0.0, pitch + 0.1).forward.dot(frame(0.0, pitch).up) > 0.0);
        }

        let mut app = crafted_app();
        craft_slot(&mut app, 0, &steered(&fresh(), [1.0, 1.0, 1.0]));
        assert_eq!(minds(&mut app).world.tick, 0);
        assert_eq!(fin(&mut app, 0, 0).rotation, Quat::IDENTITY);
        assert_eq!(fin(&mut app, 0, 1).rotation, Quat::IDENTITY);
        assert_eq!(jet(&mut app, 0).1, Visibility::Hidden);
        let body = bodies(&mut app)[0].0;
        let kept = children(&app, body);
        assert_eq!(kept.len(), 8);

        minds(&mut app).world.tick = 7;
        for (controls, rudder_side, elevator_side) in [
            ([1.0, 0.0, 1.0], 1.0, 0.0),
            ([-1.0, 0.0, 0.5], -1.0, 0.0),
            ([0.0, 1.0, 0.0], 0.0, 1.0),
            ([0.0, -1.0, 1.0], 0.0, -1.0),
            ([0.0, 0.0, 0.0], 0.0, 0.0),
            ([1.0, 1.0, 1.0], 1.0, 1.0),
        ] {
            let crafted = steered(&fresh(), controls);
            craft_slot(&mut app, 0, &crafted);
            let held = built(&app, 0);
            assert_eq!(held.plan, crafted);
            assert_eq!(held.shape, crafted.shape());
            assert_eq!(shown_controls(&held.plan, 7), controls);
            let network = BodyPlan::of(minds(&mut app).populations[0].species()[0].ann());
            assert_ne!(network, crafted);

            let rudder = fin(&mut app, 0, 0).rotation * Vec3::Z;
            assert!(
                (rudder.x - rudder_side * swing).abs() < 1e-6,
                "{controls:?}"
            );
            let elevator = fin(&mut app, 0, 1).rotation * Vec3::Z;
            assert!(
                (elevator.y - elevator_side * swing).abs() < 1e-6,
                "{controls:?}"
            );
            let (thrust, shown) = jet(&mut app, 0);
            assert_eq!(thrust.scale.z, JET_LENGTH * controls[2]);
            assert_eq!(shown == Visibility::Hidden, controls[2] == 0.0);
            assert_eq!(children(&app, body), kept);
        }
    }

    #[test]
    fn a_body_is_sized_by_its_genes() {
        assert_eq!(body_scale(36), 1.0);
        assert_eq!(body_scale(72), 1.5_f32.sqrt());
        assert!(body_scale(18) < body_scale(36) && body_scale(36) < body_scale(72));

        let mut app = test_app();
        app.update();
        let drawn = bodies(&mut app);
        assert_eq!(drawn.len(), 40);
        for (slot, (body, at, _)) in drawn.iter().enumerate() {
            assert_eq!(built(&app, slot).plan.genes, FRESH_GENES);
            assert_eq!(at.scale, Vec3::ONE);
            let glass = hull_of(&app, *body);
            assert_eq!(glass.scale, FRESH_HULL.xxy());
            assert_eq!(glass.scale.x, 2.0 * CREATURE_RADIUS);
        }

        minds(&mut app).world.creatures[0].mass = 9.0;
        app.update();
        assert_eq!(bodies(&mut app)[0].1.scale, Vec3::ONE);
    }

    fn kept_bodies(app: &mut App) -> Vec<(Entity, Vec<Entity>, Shape)> {
        bodies(app)
            .into_iter()
            .enumerate()
            .map(|(slot, (body, _, _))| (body, children(app, body), built(app, slot).shape.clone()))
            .collect()
    }

    fn weights(app: &mut App) -> Vec<Vec<f32>> {
        minds(app).populations[0]
            .species()
            .iter()
            .map(|brain| {
                brain
                    .ann()
                    .genome()
                    .iter()
                    .map(|gene| gene.weight())
                    .collect()
            })
            .collect()
    }

    fn assert_orbs_match_neurons(app: &mut App) {
        let drawn = bodies(app);
        let mut query = app.world_mut().query::<(&Orb, &ChildOf)>();
        let orbs: Vec<(usize, usize, Entity)> = query
            .iter(app.world())
            .map(|(orb, child_of)| (orb.slot, orb.neuron, child_of.parent()))
            .collect();
        assert!(orbs.iter().all(|orb| orb.0 < drawn.len()));
        for (slot, (body, _, _)) in drawn.iter().enumerate() {
            let mut neurons: Vec<usize> = orbs
                .iter()
                .filter(|orb| orb.0 == slot)
                .map(|orb| {
                    assert_eq!(orb.2, *body);
                    orb.1
                })
                .collect();
            neurons.sort_unstable();
            assert!(
                neurons
                    .into_iter()
                    .eq(0..built(app, slot).plan.neurons.len())
            );
        }
    }

    #[test]
    fn bodies_are_rebuilt_only_on_a_new_shape() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        let kept = kept_bodies(&mut app);
        let as_built = weights(&mut app);
        assert_orbs_match_neurons(&mut app);

        minds(&mut app).populations[0].exploitation();
        assert_eq!(weights(&mut app), as_built);
        {
            let mut game = minds(&mut app);
            for brain in game.populations[0].species_mut() {
                brain.fitness = 1.0;
            }
            game.populations[0].exploitation();
        }
        assert_ne!(weights(&mut app), as_built);
        app.update();
        assert_eq!(kept_bodies(&mut app), kept);

        adopt(&mut app, grown_population(40, 40, 7));
        let regrown = kept_bodies(&mut app);
        assert_eq!(regrown.len(), kept.len());
        let mut changed = 0;
        for ((body, parts, shape), (old_body, old_parts, old_shape)) in regrown.iter().zip(&kept) {
            assert_eq!(body, old_body);
            if shape == old_shape {
                assert_eq!(parts, old_parts);
            } else {
                changed += 1;
                assert!(parts.iter().all(|part| !old_parts.contains(part)));
            }
        }
        assert!(changed > 0);
        assert_orbs_match_neurons(&mut app);
    }

    #[test]
    fn the_picture_follows_the_populations_size() {
        let mut app = test_app();
        app.update();
        for brains in [3, 60, 3] {
            adopt(&mut app, seeded(brains));
            let parents: Vec<Entity> = bodies(&mut app)
                .into_iter()
                .map(|(body, _, _)| body)
                .collect();
            assert_eq!(parents.len(), brains);

            let glass = art(&app).hull.mesh.id();
            let mut meshes = app.world_mut().query::<&Mesh3d>();
            let hulls = meshes
                .iter(app.world())
                .filter(|mesh| mesh.0.id() == glass)
                .count();
            assert_eq!(hulls, brains);
            let mut lights = app.world_mut().query::<(&PointLight, &ChildOf)>();
            let lamps: Vec<Entity> = lights
                .iter(app.world())
                .map(|(_, child_of)| child_of.parent())
                .collect();
            assert_eq!(lamps.len(), brains);
            for &body in &parents {
                hull_of(&app, body);
                assert_eq!(lamps.iter().filter(|&&lit| lit == body).count(), 1);
            }
            assert_eq!(
                sprites(&mut app, |flash: &CatchFlash| flash.0).len(),
                brains
            );
            assert_eq!(sprites(&mut app, |flash: &MealFlash| flash.0).len(), brains);

            let motes = minds(&mut app).world.motes.clone();
            assert_eq!(motes.len(), brains.max(MIN_MOTES));
            let drawn = sprites(&mut app, |mote: &MoteSprite| mote.0);
            assert_eq!(drawn.len(), motes.len());
            for ((_, at, _), mote) in drawn.iter().zip(&motes) {
                assert_eq!(at.translation, to_scene(mote.pos));
            }

            let mut parts = app
                .world_mut()
                .query::<(AnyOf<(&Orb, &Fin, &Jet)>, Option<&ChildOf>)>();
            let mut found = 0;
            for ((orb, fin, jet), child_of) in parts.iter(app.world()) {
                let slot = orb
                    .map(|orb| orb.slot)
                    .or(fin.map(|fin| fin.slot))
                    .or(jet.map(|jet| jet.0))
                    .unwrap();
                assert_eq!(child_of.map(ChildOf::parent), parents.get(slot).copied());
                found += 1;
            }
            assert_eq!(found, brains * (CONTROL_COUNT + 3));
        }
    }

    #[test]
    fn orbs_fins_and_jets_show_the_last_evaluation() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        for _ in 0..40 {
            minds(&mut app).play_tick();
        }
        app.update();
        let tick = minds(&mut app).world.tick;
        assert_eq!(tick, 40);

        let signs = art(&app).orb_signs.clone().map(|sign| sign.id());
        let mut query = app
            .world_mut()
            .query::<(&Orb, &Transform, &MeshMaterial3d<StandardMaterial>)>();
        let orbs: Vec<(usize, usize, Transform, AssetId<StandardMaterial>)> = query
            .iter(app.world())
            .map(|(orb, at, paint)| (orb.slot, orb.neuron, *at, paint.0.id()))
            .collect();
        assert_eq!(orbs.len(), 40 * CONTROL_COUNT);
        let (mut swollen, mut negative) = (0, 0);
        for (slot, neuron, at, paint) in orbs {
            let held = built(&app, slot);
            let live = &held.plan.neurons[neuron];
            let radius = orb_radius(live.control);
            assert_eq!(at.translation, held.layout.orbs[neuron]);
            assert_eq!(at.scale, Vec3::splat(radius * orb_scale(live.value, tick)));
            assert_eq!(paint, signs[usize::from(live.value < 0.0)]);
            swollen += usize::from(at.scale.x > radius * orb_scale(0.0, tick));
            negative += usize::from(live.value < 0.0);
        }
        assert!(swollen > 0 && negative > 0);

        let mut jets = 0;
        for slot in 0..40 {
            let shown = shown_controls(&built(&app, slot).plan, tick);
            let mounts = built(&app, slot).layout.mounts;
            let (at, visible) = jet(&mut app, slot);
            assert_eq!(at.translation, mounts[2]);
            assert_eq!(at.scale.z, JET_LENGTH * shown[2]);
            assert_eq!(visible == Visibility::Hidden, shown[2] == 0.0);
            jets += usize::from(visible != Visibility::Hidden);
            let rudder = fin(&mut app, slot, 0);
            assert_eq!(
                (rudder.translation, rudder.rotation),
                (mounts[0], rudder_turn(shown[0]))
            );
            let elevator = fin(&mut app, slot, 1);
            assert_eq!(
                (elevator.translation, elevator.rotation),
                (mounts[1], elevator_turn(shown[1]))
            );
        }
        assert!(jets > 0);
    }

    fn pose_angler(app: &mut App, state: AnglerState, ticks: u32) {
        let angler = &mut minds(app).world.anglers[0];
        (angler.state, angler.ticks) = (state, ticks);
        app.update();
    }

    fn gape_of(app: &mut App) -> f32 {
        let mut query = app.world_mut().query::<(&Jaw, &Transform)>();
        let jaws: Vec<(bool, Vec3)> = query
            .iter(app.world())
            .filter(|(jaw, _)| jaw.angler == 0)
            .map(|(jaw, at)| (jaw.upper, at.rotation * Vec3::NEG_Z))
            .collect();
        assert_eq!(jaws.len(), 2);
        let bite = |upper: bool| jaws.iter().find(|jaw| jaw.0 == upper).unwrap().1;
        assert!(bite(true).y >= bite(false).y);
        bite(true).angle_between(bite(false)).to_degrees()
    }

    fn eyes_lit(app: &mut App) -> bool {
        let (lit, dark) = (art(app).eye_lit.id(), art(app).eye_dark.id());
        assert_ne!(lit, dark);
        let mut query = app
            .world_mut()
            .query::<(&Eye, &MeshMaterial3d<StandardMaterial>)>();
        let eyes: Vec<AssetId<StandardMaterial>> = query
            .iter(app.world())
            .filter(|(eye, _)| eye.0 == 0)
            .map(|(_, paint)| paint.0.id())
            .collect();
        assert_eq!(eyes.len(), 2);
        assert!(eyes.iter().all(|&eye| eye == lit) || eyes.iter().all(|&eye| eye == dark));
        eyes[0] == lit
    }

    fn ember_of(app: &mut App) -> Option<f32> {
        let (_, at, shown) = sprites(app, |ember: &Ember| ember.0)[0];
        (shown != Visibility::Hidden).then_some(at.scale.x)
    }

    fn angler_scale(app: &mut App) -> Vec3 {
        sprites(app, |angler: &AnglerSprite| angler.0)[0].1.scale
    }

    #[test]
    fn anglers_show_their_state() {
        let mut app = test_app();
        app.update();

        pose_angler(&mut app, AnglerState::Lunging, 3);
        assert!((gape_of(&mut app) - 70.0).abs() < 1e-3);
        assert!(eyes_lit(&mut app));
        assert_eq!(ember_of(&mut app), None);
        assert_eq!(angler_scale(&mut app), Vec3::ONE);

        pose_angler(&mut app, AnglerState::Cruising, 10);
        let cruising = gape_of(&mut app);
        assert!(cruising > 0.0 && cruising < 35.0);
        assert!(eyes_lit(&mut app));
        assert_eq!(ember_of(&mut app), None);
        assert_eq!(angler_scale(&mut app), Vec3::ONE);

        pose_angler(&mut app, AnglerState::CoolingDown, 20);
        let cooling = gape_of(&mut app);
        assert!(cooling > cruising && cooling < 70.0);
        assert!(!eyes_lit(&mut app));
        assert_eq!(ember_of(&mut app), None);
        assert_eq!(angler_scale(&mut app), Vec3::ONE);

        pose_angler(&mut app, AnglerState::Digesting, 0);
        assert!(gape_of(&mut app) < 1e-3);
        assert!(!eyes_lit(&mut app));
        let fed = ember_of(&mut app).expect("an ember glows between the teeth");
        assert!(fed > 0.0);
        let swollen = angler_scale(&mut app);
        assert_eq!(swollen, Vec3::splat(swell(AnglerState::Digesting, 0)));
        assert!(swollen.x > 1.0);

        pose_angler(&mut app, AnglerState::Digesting, 120);
        let fading = ember_of(&mut app).expect("the ember lasts the digestion");
        assert!(fading > 0.0 && fading < fed);
        assert_eq!(
            angler_scale(&mut app),
            Vec3::splat(swell(AnglerState::Digesting, 120))
        );
        assert!(angler_scale(&mut app).x < swollen.x);

        pose_angler(&mut app, AnglerState::Digesting, DIGEST_TICKS);
        assert_eq!(ember_of(&mut app), None);
        assert_eq!(angler_scale(&mut app), Vec3::ONE);
        assert!(!eyes_lit(&mut app));
    }

    #[test]
    fn a_strike_that_catches_at_once_opens_the_jaws() {
        let mut app = test_app();
        adopt(&mut app, seeded(3));
        strike_that_catches_at_once(&mut minds(&mut app).world);
        app.update();
        let (tick, striker) = {
            let abyss = &minds(&mut app).world;
            (abyss.tick, abyss.anglers[0].clone())
        };
        let started = striker.lunge.as_ref().map(|lunge| lunge.started);
        assert_eq!(
            (striker.state, started),
            (AnglerState::Digesting, Some(tick))
        );
        assert!(!striker.hungry());

        assert!((gape_of(&mut app) - 70.0).abs() < 1e-3);
        assert!(!eyes_lit(&mut app));
        assert!(ember_of(&mut app).is_some());
        assert_eq!(
            angler_scale(&mut app),
            Vec3::splat(swell(AnglerState::Digesting, 0))
        );
        let struck = drawn_strokes(&app);
        assert_eq!(count(&struck, Kind::Trail), 6);
        assert_eq!(count(&struck, Kind::Shard), 0);
        assert!(struck.iter().all(|stroke| stroke.from != stroke.to));
        assert!(catch_flash_of(&mut app, 0).is_some());

        rest(&mut minds(&mut app).world);
        app.update();
        assert_eq!(
            minds(&mut app).world.anglers[0].state,
            AnglerState::Digesting
        );
        assert!(gape_of(&mut app) < 1e-3);
        assert!(!eyes_lit(&mut app));
        let after = drawn_strokes(&app);
        assert_eq!(count(&after, Kind::Trail), 0);
        assert_eq!(count(&after, Kind::Shard), 14);
        assert!(after.iter().all(|stroke| stroke.from != stroke.to));
        assert!(catch_flash_of(&mut app, 0).is_some());
    }

    fn orb_of(app: &mut App, slot: usize, neuron: usize) -> (Vec3, AssetId<StandardMaterial>) {
        let mut query = app
            .world_mut()
            .query::<(&Orb, &Transform, &MeshMaterial3d<StandardMaterial>)>();
        let found: Vec<_> = query
            .iter(app.world())
            .filter(|(orb, _, _)| orb.slot == slot && orb.neuron == neuron)
            .map(|(_, at, paint)| (at.scale, paint.0.id()))
            .collect();
        assert_eq!(found.len(), 1);
        found[0]
    }

    #[test]
    fn an_orb_without_a_finite_value_rests_unsigned() {
        let mut app = crafted_app();
        app.update();
        minds(&mut app).world.tick = 7;
        let signs = art(&app).orb_signs.clone().map(|sign| sign.id());
        let shape = fresh();
        let (yaw, pitch) = (output(&shape, 0), output(&shape, 1));
        let radius = orb_radius(Some(0));
        for invalid in [f32::NEG_INFINITY, f32::INFINITY, f32::NAN] {
            let mut crafted = plan(&shape);
            crafted.neurons[yaw].value = invalid;
            crafted.neurons[pitch].value = -0.5;
            craft_slot(&mut app, 0, &crafted);
            assert_eq!(
                orb_of(&mut app, 0, yaw),
                (Vec3::splat(radius * orb_scale(0.0, 0)), signs[0]),
                "{invalid}"
            );
            assert_eq!(
                orb_of(&mut app, 0, pitch),
                (Vec3::splat(radius * orb_scale(-0.5, 7)), signs[1])
            );
        }
    }

    fn flash<M: Component>(
        app: &mut App,
        slot_of: fn(&M) -> usize,
        slot: usize,
    ) -> Option<Transform> {
        let (_, at, shown) = sprites(app, slot_of)[slot];
        (shown != Visibility::Hidden).then_some(at)
    }

    fn catch_flash_of(app: &mut App, slot: usize) -> Option<Transform> {
        flash(app, |flash: &CatchFlash| flash.0, slot)
    }

    fn meal_flash_of(app: &mut App, slot: usize) -> Option<Transform> {
        flash(app, |flash: &MealFlash| flash.0, slot)
    }

    fn full_size(app: &mut App, slot: usize) -> bool {
        bodies(app)[slot].1.scale == Vec3::splat(body_scale(built(app, slot).plan.genes))
    }

    #[test]
    fn a_catch_and_a_respawn_follow_the_ticks() {
        let mut app = test_app();
        app.update();
        let (place, spot) = (Vec3::new(700.0, 100.0, 200.0), Vec3::new(90.0, 80.0, 70.0));
        let caught_at = 395;
        let at_tick = |app: &mut App, tick: u32| {
            minds(app).world.tick = tick;
            app.update();
        };
        minds(&mut app).world.creatures[2].last_catch = Some((caught_at, place));
        at_tick(&mut app, caught_at + 5);

        let burst = catch_flash_of(&mut app, 2).expect("the catch flashes");
        assert_eq!(burst.translation, to_scene(place));
        assert_eq!(
            burst.scale,
            Vec3::splat(CATCH_FLASH_SIZE * catch_flash(Some(5)).unwrap())
        );
        let home = minds(&mut app).world.creatures[2].pos;
        let (_, reborn, _) = bodies(&mut app)[2];
        assert_eq!(reborn.translation, to_scene(home));
        assert_eq!(
            reborn.scale,
            Vec3::splat(body_scale(FRESH_GENES) * respawn_growth(Some(5)))
        );
        assert!(reborn.scale.x < 1.0);
        assert!(full_size(&mut app, 3));
        assert_eq!(catch_flash_of(&mut app, 3), None);

        let moved = home + Vec3::new(30.0, -20.0, 10.0);
        minds(&mut app).world.creatures[2].pos = moved;
        at_tick(&mut app, caught_at + 6);
        assert_eq!(
            catch_flash_of(&mut app, 2).unwrap().translation,
            to_scene(place)
        );
        assert_eq!(bodies(&mut app)[2].1.translation, to_scene(moved));

        at_tick(&mut app, caught_at + FLASH_TICKS);
        assert_eq!(catch_flash_of(&mut app, 2), None);
        assert!(!full_size(&mut app, 2));
        at_tick(&mut app, caught_at + RESPAWN_TICKS);
        assert!(full_size(&mut app, 2));
        at_tick(&mut app, caught_at + CATCH_TICKS);
        assert_eq!(catch_flash_of(&mut app, 2), None);
        assert!(full_size(&mut app, 2));
        at_tick(&mut app, caught_at - 1);
        assert_eq!(catch_flash_of(&mut app, 2), None);
        assert!(full_size(&mut app, 2));

        minds(&mut app).world.creatures[4].last_meal = Some((500, spot));
        at_tick(&mut app, 503);
        let gulp = meal_flash_of(&mut app, 4).expect("the meal flashes");
        assert_eq!(gulp.translation, to_scene(spot));
        assert_eq!(
            gulp.scale,
            Vec3::splat(MEAL_FLASH_SIZE * meal_flash(Some(3)).unwrap())
        );
        assert_eq!(meal_flash_of(&mut app, 3), None);
        at_tick(&mut app, 500 + MEAL_TICKS);
        assert_eq!(meal_flash_of(&mut app, 4), None);
        at_tick(&mut app, 499);
        assert_eq!(meal_flash_of(&mut app, 4), None);
    }

    #[test]
    fn a_new_round_starts_without_old_effects() {
        let mut app = test_app();
        for _ in 0..50 {
            minds(&mut app).play_tick();
        }
        {
            let abyss = &mut minds(&mut app).world;
            let (tick, place) = (abyss.tick, Vec3::new(300.0, 200.0, 100.0));
            abyss.creatures[1].last_catch = Some((tick, place));
            abyss.creatures[1].last_meal = Some((tick, place));
        }
        app.update();
        assert!(catch_flash_of(&mut app, 1).is_some() && meal_flash_of(&mut app, 1).is_some());
        assert!(!full_size(&mut app, 1));

        minds(&mut app).end_round();
        app.update();
        assert_eq!(minds(&mut app).world.tick, 0);
        let unmarked = |app: &mut App| {
            (0..40).all(|slot| catch_flash_of(app, slot).is_none() && full_size(app, slot))
        };
        assert!(unmarked(&mut app));
        assert!((0..40).all(|slot| meal_flash_of(&mut app, slot).is_none()));

        for _ in 0..80 {
            let mut game = minds(&mut app);
            for angler in &mut game.world.anglers {
                (angler.state, angler.ticks) = (AnglerState::Digesting, 0);
            }
            game.play_tick();
        }
        app.update();
        let abyss = &minds(&mut app).world;
        assert_eq!(abyss.tick, 80);
        assert!(abyss.creatures.iter().all(|c| c.last_catch.is_none()));
        let fed: Vec<bool> = abyss
            .creatures
            .iter()
            .map(|c| meal_flash(since(c.last_meal, 80)).is_some())
            .collect();
        assert!(unmarked(&mut app));
        for (slot, fed) in fed.into_iter().enumerate() {
            assert_eq!(meal_flash_of(&mut app, slot).is_some(), fed);
        }
    }

    fn halos(app: &mut App) -> Vec<(Entity, Transform, Visibility)> {
        sprites(app, |halo: &Halo| halo.0)
    }

    fn lowest_rim(ring: &Transform) -> f32 {
        (0..360)
            .map(|degree| {
                let (sin, cos) = (degree as f32).to_radians().sin_cos();
                ring.transform_point(Vec3::new(cos, 0.0, sin) * HALO_RADIUS)
                    .y
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn box_tops(app: &App, body: Entity) -> Vec<(Entity, f32)> {
        let pose = *app.world().get::<Transform>(body).unwrap();
        let meshes = app.world().resource::<Assets<Mesh>>();
        children(app, body)
            .into_iter()
            .filter_map(|part| {
                let mesh = app.world().get::<Mesh3d>(part)?;
                let at = app.world().get::<Transform>(part).unwrap();
                let bounds = meshes.get(&mesh.0).unwrap().get_aabb().unwrap();
                let (centre, half) = (Vec3::from(bounds.center), Vec3::from(bounds.half_extents));
                let top = (0..8)
                    .map(|corner| {
                        let side = |bit: usize| if corner >> bit & 1 == 1 { 1.0 } else { -1.0 };
                        let local = centre + half * Vec3::new(side(0), side(1), side(2));
                        pose.transform_point(at.transform_point(local)).y
                    })
                    .fold(f32::NEG_INFINITY, f32::max);
                Some((part, top))
            })
            .collect()
    }

    #[test]
    fn halos_float_over_the_top_three() {
        let mut app = crafted_app();
        app.update();
        let rings = halos(&mut app);
        assert_eq!(rings.len(), 3);
        for (rank, (ring, _, shown)) in rings.iter().enumerate() {
            assert_eq!(*shown, Visibility::Hidden);
            let (_, paint) = worn(&app, *ring);
            let glow = app
                .world()
                .resource::<Assets<StandardMaterial>>()
                .get(paint)
                .unwrap();
            assert_eq!(glow.base_color, Color::from(halo_color(rank)));
            assert!(glow.unlit && !glow.fog_enabled);
        }

        let scorers = [5, 9, 20];
        for (rank, &scorer) in scorers.iter().enumerate() {
            let creature = &mut minds(&mut app).world.creatures[scorer];
            (creature.motes, creature.pitch) = (3 - rank as u32, 0.3 * rank as f32);
        }
        app.update();
        assert_eq!(minds(&mut app).top(0, 3), scorers);
        let expected = |app: &mut App, slot: usize| {
            let creature = minds(app).world.creatures[slot].clone();
            let held = built(app, slot);
            let reach = upward_reach(&held.layout, body_scale(held.plan.genes), creature.pitch);
            halo(to_scene(creature.pos), reach)
        };
        for (rank, &scorer) in scorers.iter().enumerate() {
            let (_, at, shown) = halos(&mut app)[rank];
            assert_eq!(shown, Visibility::Inherited);
            assert_eq!(at, expected(&mut app, scorer));
        }

        minds(&mut app).world.tick = 7;
        let body = bodies(&mut app)[5].0;
        let senseless_plan = steered(&senseless(), [1.0, 1.0, 1.0]);
        let cases = [
            (steered(&fresh(), [1.0, 1.0, 1.0]), -MAX_PITCH),
            (steered(&fresh(), [1.0, 1.0, 1.0]), MAX_PITCH),
            (steered(&fresh(), [-1.0, -1.0, 1.0]), -MAX_PITCH),
            (steered(&fresh(), [-1.0, -1.0, 1.0]), MAX_PITCH),
            (senseless_plan.clone(), -MAX_PITCH),
            (senseless_plan, MAX_PITCH),
        ];
        for (crafted, pitch) in cases {
            minds(&mut app).world.creatures[5].pitch = pitch;
            craft_slot(&mut app, 5, &crafted);
            let held = built(&app, 5);
            assert_eq!(held.plan, crafted);
            assert_eq!(held.layout, layout(&crafted.shape()));
            if crafted.sensors.is_empty() {
                assert!(held.layout.tendrils.is_empty());
                assert!(held.layout.roots.iter().all(Option::is_none));
                assert_eq!(held.plan.neurons.len(), CONTROL_COUNT);
                assert_orbs_match_neurons(&mut app);
            }
            assert_eq!(jet(&mut app, 5).0.scale.z, JET_LENGTH);
            for control in 0..2 {
                let swung = fin(&mut app, 5, control).rotation;
                assert!((swung.angle_between(Quat::IDENTITY) - FIN_SWING).abs() < 1e-4);
            }

            let (_, ring, shown) = halos(&mut app)[0];
            assert_eq!(shown, Visibility::Inherited);
            assert_eq!(ring, expected(&mut app, 5));
            let rim = lowest_rim(&ring);
            let tops = box_tops(&app, body);
            assert_eq!(tops.len(), built(&app, 5).plan.neurons.len() + 4);
            let (highest, top) = tops
                .iter()
                .copied()
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            assert!(top < rim, "{pitch}");
            if pitch < 0.0 {
                assert!(app.world().get::<Jet>(highest).is_some());
                assert!(top <= rim - 4.0, "{top} {rim}");
            }
        }

        let respawned = Vec3::new(120.0, 400.0, 300.0);
        {
            let abyss = &mut minds(&mut app).world;
            let (tick, creature) = (abyss.tick, &mut abyss.creatures[5]);
            creature.last_catch = Some((tick, creature.pos));
            (creature.pos, creature.pitch) = (respawned, 0.0);
        }
        app.update();
        let (_, ring, _) = halos(&mut app)[0];
        assert_eq!(ring, expected(&mut app, 5));
        assert_eq!(
            (ring.translation.x, ring.translation.z),
            (to_scene(respawned).x, to_scene(respawned).z)
        );

        minds(&mut app).world.creatures[20].motes = 0;
        app.update();
        let shown: Vec<Visibility> = halos(&mut app).iter().map(|halo| halo.2).collect();
        assert_eq!(
            shown,
            [
                Visibility::Inherited,
                Visibility::Inherited,
                Visibility::Hidden
            ]
        );
    }

    #[test]
    fn nothing_moves_without_a_tick() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        for _ in 0..40 {
            minds(&mut app).play_tick();
        }
        {
            let abyss = &mut minds(&mut app).world;
            abyss.tick = 400;
            let place = Vec3::new(300.0, 200.0, 100.0);
            abyss.creatures[0].last_catch = Some((397, place));
            abyss.creatures[1].last_meal = Some((395, place));
            abyss.creatures[2].motes = 4;
            abyss.creatures[3].motes = 2;
            let lunging = &mut abyss.anglers[0];
            (lunging.state, lunging.ticks) = (AnglerState::Lunging, 3);
            lunging.lunge = Some(Lunge {
                started: 397,
                from: lunging.pos - Vec3::X * 30.0,
                target: 0,
                by_lure: false,
                caught: None,
            });
            let digesting = &mut abyss.anglers[1];
            (digesting.state, digesting.ticks) = (AnglerState::Digesting, 50);
        }
        let picture = |app: &mut App| {
            app.update();
            let mut query = app.world_mut().query::<(
                Entity,
                &Transform,
                &Visibility,
                Option<&MeshMaterial3d<StandardMaterial>>,
            )>();
            let mut found: Vec<_> = query
                .iter(app.world())
                .map(|(entity, at, shown, paint)| {
                    (entity, *at, *shown, paint.map(|paint| paint.0.id()))
                })
                .collect();
            found.sort_by_key(|part| part.0);
            found
        };
        let first = picture(&mut app);
        assert!(catch_flash_of(&mut app, 0).is_some() && meal_flash_of(&mut app, 1).is_some());
        assert!(ember_of(&mut app).is_none());
        assert_eq!(picture(&mut app), first);
    }

    #[test]
    fn the_picture_stays_in_its_entity_budget() {
        let mut app = test_app();
        adopt(&mut app, grown_population(40, 100, 1));
        assert!(mean_genome(&minds(&mut app).populations[0]) >= 100.0);
        app.update();
        assert_eq!(bodies(&mut app).len(), 40);
        assert_orbs_match_neurons(&mut app);
        assert!(app.world().entities().count_spawned() < 2_500);
    }

    fn drawn_strokes(app: &App) -> Vec<Stroke> {
        app.world().resource::<Strokes>().0.clone()
    }

    fn count(strokes: &[Stroke], kind: Kind) -> usize {
        strokes.iter().filter(|stroke| stroke.kind == kind).count()
    }

    fn jets_shown(app: &mut App) -> usize {
        let mut query = app.world_mut().query::<(&Jet, &Visibility)>();
        query
            .iter(app.world())
            .filter(|(_, shown)| **shown != Visibility::Hidden)
            .count()
    }

    fn senses_are_kept(app: &mut App) -> bool {
        minds(app).populations[0]
            .species()
            .iter()
            .all(|brain| brain.ann().input().iter().any(|&sense| sense != 0.0))
    }

    fn brightest(stroke: &Stroke) -> f32 {
        stroke.color.to_vec3().max_element()
    }

    fn assert_unlit(app: &mut App) {
        let drawn = drawn_strokes(app);
        assert_eq!(count(&drawn, Kind::Bead), 0);
        let creatures = minds(app).world.creatures.clone();
        let starts: Vec<usize> = (0..drawn.len())
            .filter(|&at| {
                drawn[at].kind == Kind::Edge && (at == 0 || drawn[at - 1].kind != Kind::Edge)
            })
            .collect();
        assert_eq!(starts.len(), creatures.len());
        for (slot, creature) in creatures.iter().enumerate() {
            let end = starts.get(slot + 1).copied().unwrap_or(drawn.len());
            let own = &drawn[starts[slot]..end];
            let held = built(app, slot);
            let light = light_at(to_scene(creature.pos));
            let links: usize = held.layout.paths.iter().map(|path| path.len() - 1).sum();
            assert_eq!(count(own, Kind::Edge), 42);
            assert_eq!(count(own, Kind::Tendril), 4 * held.plan.sensors.len());
            assert_eq!(count(own, Kind::Filament) + count(own, Kind::Arc), links);
            for stroke in own {
                match stroke.kind {
                    Kind::Filament | Kind::Arc => {
                        assert_eq!(brightest(stroke), FILAMENT_FLOOR * light);
                    }
                    Kind::Tendril => assert_eq!(brightest(stroke), TENDRIL_FLOOR * light),
                    _ => {}
                }
            }
        }

        assert_eq!(jets_shown(app), 0);
        let rest = art(app).orb_signs[0].id();
        let mut orbs = app
            .world_mut()
            .query::<(&Orb, &Transform, &MeshMaterial3d<StandardMaterial>)>();
        for (orb, at, paint) in orbs.iter(app.world()) {
            let control = built(app, orb.slot).plan.neurons[orb.neuron].control;
            assert_eq!(
                at.scale,
                Vec3::splat(orb_radius(control) * orb_scale(0.0, 0))
            );
            assert_eq!(paint.0.id(), rest);
        }
        let mut fins = app.world_mut().query::<(&Fin, &Transform)>();
        assert!(
            fins.iter(app.world())
                .all(|(_, at)| at.rotation == Quat::IDENTITY)
        );
    }

    #[test]
    fn nothing_is_lit_at_tick_0() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        for _ in 0..60 {
            minds(&mut app).play_tick();
        }
        app.update();
        assert!(count(&drawn_strokes(&app), Kind::Bead) > 0);
        assert!(jets_shown(&mut app) > 0);

        minds(&mut app).end_round();
        app.update();
        assert_eq!(minds(&mut app).world.tick, 0);
        assert!(senses_are_kept(&mut app));
        assert_unlit(&mut app);
    }

    #[test]
    fn a_stop_right_after_an_evolve_draws_the_new_bodies_unlit() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        for _ in 0..60 {
            minds(&mut app).play_tick();
        }
        app.update();
        assert!(count(&drawn_strokes(&app), Kind::Bead) > 0);
        assert!(jets_shown(&mut app) > 0);
        let kept = kept_bodies(&mut app);

        {
            let mut game = minds(&mut app);
            game.generation = EVOLVE_INTERVAL - 1;
            game.countdown = 1;
            game.fast_forward = Some(EVOLVE_INTERVAL + 5);
            assert!(game.run_fast_forward(Duration::MAX));
            assert_eq!(game.populations[0].generation(), 1);
            assert_eq!(
                (game.generation, game.countdown, game.world.tick),
                (EVOLVE_INTERVAL, ROUND_TICKS, 0)
            );
            assert_eq!(game.fast_forward, Some(EVOLVE_INTERVAL + 5));
            let synced: Vec<f32> = game.populations[0]
                .species()
                .iter()
                .map(|s| crate::minds::abyss::mass(s.ann().genome().len()))
                .collect();
            let stored: Vec<f32> = game.world.creatures.iter().map(|c| c.mass).collect();
            assert_eq!(stored, synced);
        }
        app.update();

        let plans: Vec<BodyPlan> = minds(&mut app).populations[0]
            .species()
            .iter()
            .map(|brain| BodyPlan::of(brain.ann()))
            .collect();
        let scales: Vec<Vec3> = bodies(&mut app).iter().map(|body| body.1.scale).collect();
        let evolved = kept_bodies(&mut app);
        let (mut reshaped, mut resized) = (0, 0);
        for slot in 0..40 {
            let held = built(&app, slot);
            assert_eq!(held.plan, plans[slot]);
            assert_eq!(held.shape, plans[slot].shape());
            assert_eq!(held.layout, layout(&held.shape));
            assert_eq!(scales[slot], Vec3::splat(body_scale(plans[slot].genes)));
            if plans[slot].genes != FRESH_GENES {
                resized += 1;
                assert_ne!(scales[slot].x, 1.0);
            }
            let ((body, parts, shape), (old_body, old_parts, old_shape)) =
                (&evolved[slot], &kept[slot]);
            assert_eq!(body, old_body);
            if shape == old_shape {
                assert_eq!(parts, old_parts);
            } else {
                reshaped += 1;
                assert!(parts.iter().all(|part| !old_parts.contains(part)));
            }
        }
        assert!(reshaped > 0 && resized > 0);
        assert_orbs_match_neurons(&mut app);
        assert!(senses_are_kept(&mut app));
        assert_unlit(&mut app);
    }

    #[test]
    fn nothing_changes_without_a_tick() {
        let mut app = test_app();
        adopt(&mut app, seeded(40));
        for _ in 0..40 {
            minds(&mut app).play_tick();
        }
        minds(&mut app).world.tick = 400;
        app.update();
        let first = drawn_strokes(&app);
        assert!(count(&first, Kind::Bead) > 0);
        app.update();
        assert_eq!(drawn_strokes(&app), first);

        minds(&mut app).play_tick();
        app.update();
        let next = drawn_strokes(&app);
        assert_ne!(next, first);
        assert!(count(&next, Kind::Bead) > 0);
    }

    #[test]
    fn a_loaded_population_is_drawn_whole() {
        let mut app = test_app();
        app.update();
        for brains in [3, 60, 3] {
            adopt(&mut app, seeded(brains));
            let drawn = drawn_strokes(&app);
            assert_eq!(count(&drawn, Kind::Edge), 42 * brains);
            assert_eq!(count(&drawn, Kind::Tendril), 44 * brains);
            assert_eq!(count(&drawn, Kind::Filament), 33 * brains);
            assert_eq!(count(&drawn, Kind::Stalk), 8);
            assert_unlit(&mut app);
        }
    }

    fn resizing_app(window: bool) -> (App, Entity) {
        let mut app = test_app();
        app.add_message::<WindowResized>()
            .add_message::<WindowCreated>()
            .add_message::<WindowScaleFactorChanged>()
            .add_message::<AssetEvent<Image>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ManualTextureViews>()
            .add_systems(PostStartup, camera_system.in_set(CameraUpdateSystems))
            .add_systems(PostUpdate, camera_system.in_set(CameraUpdateSystems))
            .add_systems(Update, tune_gizmos.after(watch_target));
        let mut store = GizmoConfigStore::default();
        store.insert(GizmoConfig::default(), Filaments);
        store.insert(GizmoConfig::default(), Pulses);
        app.insert_resource(store);
        if window {
            app.world_mut().spawn((
                Window {
                    resolution: WindowResolution::new(2560, 1440),
                    ..default()
                },
                PrimaryWindow,
            ));
        }
        let eye = app.world_mut().spawn_empty().id();
        camera(&mut app.world_mut().commands().entity(eye));
        app.world_mut().flush();
        (app, eye)
    }

    fn resize(app: &mut App, width: u32, height: u32) {
        let mut windows = app
            .world_mut()
            .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>();
        let (window, mut frame) = windows.single_mut(app.world_mut()).unwrap();
        frame.resolution.set_physical_resolution(width, height);
        app.world_mut().write_message(WindowResized {
            window,
            width: width as f32,
            height: height as f32,
        });
    }

    fn matrix(fov: f32, aspect_ratio: f32) -> Mat4 {
        PerspectiveProjection {
            fov,
            aspect_ratio,
            near: NEAR,
            far: FAR,
            ..default()
        }
        .get_clip_from_view()
    }

    fn seen_size(app: &App, eye: Entity) -> Option<UVec2> {
        app.world()
            .get::<Camera>(eye)
            .unwrap()
            .physical_target_size()
    }

    fn clip(app: &App, eye: Entity) -> Mat4 {
        app.world().get::<Camera>(eye).unwrap().clip_from_view()
    }

    fn fov(app: &App, eye: Entity) -> f32 {
        let Some(Projection::Perspective(optics)) = app.world().get::<Projection>(eye) else {
            panic!("the camera has no perspective");
        };
        optics.fov
    }

    fn widths(app: &App) -> [f32; 2] {
        let store = app.world().resource::<GizmoConfigStore>();
        [
            store.config::<Filaments>().0.line.width,
            store.config::<Pulses>().0.line.width,
        ]
    }

    fn corners_seen(app: &App, eye: Entity) -> Vec<Vec3> {
        let view_from_world = app
            .world()
            .get::<Transform>(eye)
            .unwrap()
            .to_matrix()
            .inverse();
        (0..8)
            .map(|corner| {
                let side = |bit: usize| if corner >> bit & 1 == 1 { 1.0 } else { 0.0 };
                let at = to_scene(BOX * Vec3::new(side(0), side(1), side(2)));
                clip(app, eye).project_point3(view_from_world.transform_point3(at))
            })
            .collect()
    }

    fn write_ticks(app: &App, eye: Entity) -> (Tick, Tick) {
        (
            app.world()
                .entity(eye)
                .get_change_ticks::<Projection>()
                .unwrap()
                .changed,
            app.world()
                .get_resource_change_ticks::<GizmoConfigStore>()
                .unwrap()
                .changed,
        )
    }

    #[test]
    fn a_resize_settles_on_the_next_frame() {
        let wide = UVec2::new(2560, 1440);
        let narrow = UVec2::new(1440, 1080);
        let same = |a: Mat4, b: Mat4| a.abs_diff_eq(b, 1e-6);

        let (mut app, eye) = resizing_app(true);
        app.update();
        assert_eq!(seen_size(&app, eye), Some(wide));
        assert_eq!(app.world().resource::<Target>().0, Some(wide));
        assert_eq!(fov(&app, eye), FIELD_OF_VIEW);
        assert_eq!(widths(&app), [2.0, 5.0]);
        assert!(same(clip(&app, eye), matrix(FIELD_OF_VIEW, 16.0 / 9.0)));

        resize(&mut app, narrow.x, narrow.y);
        app.update();
        assert_eq!(seen_size(&app, eye), Some(narrow));
        assert!(same(clip(&app, eye), matrix(FIELD_OF_VIEW, 4.0 / 3.0)));
        assert!(
            corners_seen(&app, eye)
                .iter()
                .any(|seen| seen.x.abs() > 1.0)
        );
        assert_eq!(app.world().resource::<Target>().0, Some(wide));
        assert_eq!(fov(&app, eye), FIELD_OF_VIEW);
        assert_eq!(widths(&app), [2.0, 5.0]);

        app.update();
        let opened = field_of_view(4.0 / 3.0);
        assert_eq!(app.world().resource::<Target>().0, Some(narrow));
        assert_eq!(fov(&app, eye), opened);
        assert!(same(clip(&app, eye), matrix(opened, 4.0 / 3.0)));
        for seen in corners_seen(&app, eye) {
            assert!(seen.x.abs() <= 0.98 && seen.y.abs() <= 0.98, "{seen}");
        }
        assert_eq!(widths(&app), line_widths(Some(narrow)));
        assert_eq!(widths(&app), [1.5, 3.75]);

        let settled = write_ticks(&app, eye);
        app.update();
        assert_eq!(write_ticks(&app, eye), settled);

        for (width, height) in [(1440, 0), (0, 0)] {
            resize(&mut app, width, height);
            for _ in 0..2 {
                app.update();
                assert_eq!(seen_size(&app, eye), Some(UVec2::new(width, height)));
                assert_eq!(app.world().resource::<Target>().0, Some(narrow));
                assert_eq!(fov(&app, eye), opened);
                assert_eq!(widths(&app), [1.5, 3.75]);
                assert!(clip(&app, eye).is_finite());
            }
        }

        resize(&mut app, wide.x, wide.y);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Target>().0, Some(wide));
        assert_eq!(fov(&app, eye), FIELD_OF_VIEW);
        assert_eq!(widths(&app), [2.0, 5.0]);
        assert!(same(clip(&app, eye), matrix(FIELD_OF_VIEW, 16.0 / 9.0)));

        let (mut app, eye) = resizing_app(false);
        app.update();
        app.update();
        assert_eq!(seen_size(&app, eye), None);
        assert_eq!(app.world().resource::<Target>().0, None);
        assert_eq!(fov(&app, eye), FIELD_OF_VIEW);
        assert_eq!(widths(&app), [2.0, 5.0]);
        let store = app.world().resource::<GizmoConfigStore>();
        for (held, bias) in [
            (store.config::<Filaments>().0, 0.0),
            (store.config::<Pulses>().0, PULSE_BIAS),
        ] {
            assert_eq!(held.line.style, GizmoLineStyle::Solid);
            assert!(!held.line.perspective);
            assert_eq!(held.depth_bias, bias);
        }
    }

    fn pull(distance: f64) -> f64 {
        distance - distance / (distance / f64::from(NEAR)).powf(-f64::from(PULSE_BIAS))
    }

    #[test]
    fn pulses_win_over_their_filament() {
        let farthest = (0..8)
            .map(|corner| {
                let side = |bit: usize| if corner >> bit & 1 == 1 { 1.0 } else { 0.0 };
                EYE.distance(to_scene(BOX * Vec3::new(side(0), side(1), side(2))))
            })
            .fold(0.0, f32::max);
        let nearest = EYE.z - BOX.z / 2.0;
        assert!(nearest < EYE.length() && EYE.length() < farthest);
        for distance in [nearest, EYE.length(), farthest] {
            let pulled = pull(f64::from(distance));
            assert!(pulled > 0.01 && pulled < 1.5, "{distance} {pulled}");
        }

        for (target, [thin, thick]) in [
            (Some(UVec2::new(2560, 1440)), [2.0, 5.0]),
            (Some(UVec2::new(1280, 720)), [1.0, 2.5]),
            (None, [2.0, 5.0]),
        ] {
            let (filaments, pulses) = (line_config(false, target), line_config(true, target));
            assert_eq!((filaments.depth_bias, pulses.depth_bias), (0.0, PULSE_BIAS));
            assert_eq!((filaments.line.width, pulses.line.width), (thin, thick));
            for config in [filaments, pulses] {
                assert_eq!(config.line.style, GizmoLineStyle::Solid);
                assert!(!config.line.perspective && config.enabled);
            }
        }
    }

    #[test]
    #[ignore = "times 600 drawing updates of grown brains; run with --ignored --nocapture"]
    fn minds_drawing_time_report() {
        const FRAMES: usize = 600;
        let mut app = test_app();
        adopt(&mut app, grown_population(40, 100, 1));
        let genes = mean_genome(&minds(&mut app).populations[0]);
        assert!(genes >= 100.0, "{genes}");

        let mut updates = Vec::with_capacity(FRAMES);
        let (mut fewest, mut most) = (usize::MAX, 0);
        for _ in 0..FRAMES {
            minds(&mut app).play_tick();
            let start = Instant::now();
            app.update();
            updates.push(start.elapsed().as_secs_f64() * 1_000.0);
            let strokes = app.world().resource::<Strokes>().0.len();
            (fewest, most) = (fewest.min(strokes), most.max(strokes));
        }
        updates.sort_by(f64::total_cmp);
        let mean = updates.iter().sum::<f64>() / FRAMES as f64;
        println!(
            "drawing systems, windowless, {FRAMES} updates of 40 grown brains: mean {mean:.3} ms, \
             99th percentile {:.3} ms, worst {:.3} ms",
            updates[FRAMES * 99 / 100],
            updates[FRAMES - 1],
        );
        println!(
            "strokes per frame {fewest} to {most}, mean genome {genes:.1} genes, {} entities",
            app.world().entities().count_spawned(),
        );
        assert!(most <= 18_000, "{most}");
    }

    #[test]
    fn the_camera_glows() {
        let mut world = bevy::ecs::world::World::new();
        let entity = world.spawn_empty().id();
        camera(&mut world.commands().entity(entity));
        world.flush();

        assert!(world.get::<Camera3d>(entity).is_some());
        assert!(world.get::<Hdr>(entity).is_some());
        assert!(world.get::<Bloom>(entity).is_some());
        assert!(world.get::<DistanceFog>(entity).is_some());
        assert!(world.get::<Msaa>(entity).is_none());
        assert_eq!(
            world.get::<Tonemapping>(entity),
            Some(&Tonemapping::TonyMcMapface)
        );
        assert_eq!(
            world.get::<DebandDither>(entity),
            Some(&DebandDither::Enabled)
        );
        let Some(Projection::Perspective(optics)) = world.get::<Projection>(entity) else {
            panic!("the camera has no perspective");
        };
        assert_eq!(
            (optics.fov, optics.near, optics.far),
            (FIELD_OF_VIEW, NEAR, FAR)
        );
        assert_eq!(optics.near_clip_plane, Vec4::new(0.0, 0.0, -1.0, -NEAR));
        let view = world.get::<Transform>(entity).unwrap();
        assert_eq!(view.translation, EYE);
        assert!((view.rotation * Vec3::NEG_Z).distance(-EYE.normalize()) < 1e-6);
    }
}
