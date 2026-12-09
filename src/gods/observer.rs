use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder};
use bevy::math::ops;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::app::{KeyCapture, Simulation};
use crate::game::Game;
use crate::gods::archipelago::{ARENA_RADIUS, Archipelago, MORTAL_RADIUS, surface_y};
use crate::gods::draw::{
    AIM, EYE, FAR, FIELD_OF_VIEW, default_sun_cascades, ground, pantheon_ranks,
    pantheon_throne_pose,
};
use crate::gods::environment::SUB_ISLET_SPECS;
use crate::gods::mortals::MortalSprite;
use crate::gods::pantheon::DeityThrone;
use crate::gods::sky::SkyDome;
use crate::observer::{
    FollowHud, ObserverConfig, ObserverPose, PointerState, PointerSteerContext, click_ray,
    input_plugin, sync_follow_hud_text,
};
use crate::world::World as _;

const MIN_FLOOR_Y: f32 = -120.0;
const ISLAND_FLOOR_Y: f32 = 10.0;
const ISLAND_FLOOR_INNER_R: f32 = 300.0;
const ISLAND_FLOOR_OUTER_R: f32 = 400.0;
const MAX_ROAM: f32 = 1900.0;
const MIN_DISTANCE: f32 = 32.0;
const MAX_DISTANCE: f32 = 2200.0;
const FOLLOW_MORTAL_DISTANCE: f32 = 135.0;
const FOLLOW_DEITY_DISTANCE: f32 = 220.0;
const FLY_PIVOT_MIN: f32 = 180.0;
const ORBIT_SENSITIVITY: f32 = 0.005;
const LOOK_SENSITIVITY: f32 = 0.004;
const ZOOM_PER_LINE: f32 = 1.12;
const FLY_SPEED: f32 = 360.0;
const FLY_BOOST: f32 = 2.5;
const MAX_FLY_DT: f32 = 0.1;

const MORTAL_FOCUS_Y: f32 = 5.5;
const MORTAL_PICK_Y: f32 = 6.5;
const MORTAL_PICK_RADIUS: f32 = MORTAL_RADIUS * 1.45;
const DEITY_FOCUS_Y: f32 = 16.0;
const DEITY_PICK_Y: f32 = 16.0;
const DEITY_PICK_RADIUS: f32 = 26.0;
const PICK_FALLBACK_TAN: f32 = 0.010;
const CLIFF_OCCLUDER_RADIUS: f32 = ARENA_RADIUS + 8.0;
const CLIFF_OCCLUDER_BOTTOM_Y: f32 = -56.0;

const SCENE_SHADOW_CENTER: Vec3 = Vec3::new(0.0, 12.0, -30.0);
const SCENE_SHADOW_RADIUS: f32 = 360.0;

fn smoothstep01(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

pub(crate) fn gods_floor_y(xz: Vec2) -> f32 {
    let r = xz.length();
    let ramp =
        smoothstep01((r - ISLAND_FLOOR_INNER_R) / (ISLAND_FLOOR_OUTER_R - ISLAND_FLOOR_INNER_R));
    let mut floor = ISLAND_FLOOR_Y + (MIN_FLOOR_Y - ISLAND_FLOOR_Y) * ramp;

    for &(deg, islet_r, islet_y, rad, _) in &SUB_ISLET_SPECS {
        let (s, c) = ops::sin_cos(deg.to_radians());
        let center = Vec2::new(islet_r * c, -islet_r * s);
        let dist = xz.distance(center);
        let outer = rad + 14.0;
        if dist < outer {
            let inner = rad + 2.0;
            let blend = 1.0 - smoothstep01((dist - inner) / (outer - inner));
            let peak = islet_y + rad * 0.45 + 4.0;
            let islet_floor = floor + (peak - floor).max(0.0) * blend;
            floor = floor.max(islet_floor);
        }
    }
    floor
}

pub(crate) const GODS_CONFIG: ObserverConfig = ObserverConfig {
    eye: EYE,
    aim: AIM,
    floor_y: gods_floor_y,
    min_floor_y: MIN_FLOOR_Y,
    max_roam: MAX_ROAM,
    min_distance: MIN_DISTANCE,
    max_distance: MAX_DISTANCE,
    fly_pivot_min: FLY_PIVOT_MIN,
    orbit_sensitivity: ORBIT_SENSITIVITY,
    look_sensitivity: LOOK_SENSITIVITY,
    zoom_per_line: ZOOM_PER_LINE,
    fly_speed: FLY_SPEED,
    fly_boost: FLY_BOOST,
    max_fly_dt: MAX_FLY_DT,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum FollowGroup {
    #[default]
    Mortals,
    Deities,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FollowTarget {
    Mortal(usize),
    Deity(usize),
}

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub(crate) struct Observer {
    pub(crate) pose: ObserverPose,
    pub(crate) follow: Option<FollowTarget>,
    pub(crate) last_group: FollowGroup,
}

impl Default for Observer {
    fn default() -> Self {
        Self {
            pose: ObserverPose::from_config(&GODS_CONFIG),
            follow: None,
            last_group: FollowGroup::Mortals,
        }
    }
}

impl Observer {
    fn settled_pose(&self) -> Transform {
        self.pose.settled_pose(&GODS_CONFIG)
    }

    fn follow_target(&mut self, target: FollowTarget) {
        self.follow = Some(target);
        let max_dist = match target {
            FollowTarget::Mortal(_) => {
                self.last_group = FollowGroup::Mortals;
                FOLLOW_MORTAL_DISTANCE
            }
            FollowTarget::Deity(_) => {
                self.last_group = FollowGroup::Deities;
                FOLLOW_DEITY_DISTANCE
            }
        };
        self.pose.distance = self.pose.distance.min(max_dist);
        self.pose.overview = false;
    }
}

#[derive(Resource, Default)]
struct PendingPick(Option<FollowTarget>);

pub(crate) fn plugin(app: &mut App) {
    input_plugin(app);
    app.init_resource::<Observer>()
        .init_resource::<PendingPick>()
        .add_systems(
            Update,
            (
                pick_actor.before(Simulation),
                steer_observer
                    .after(Simulation)
                    .after(pick_actor)
                    .before(place_camera),
                place_camera,
                sync_follow_hud.after(place_camera),
            ),
        );
}

fn island_cliff_hit_distance(ray: Ray3d) -> Option<f32> {
    let o = ray.origin;
    let d = *ray.direction;
    let r = CLIFF_OCCLUDER_RADIUS;
    let mut best: Option<f32> = None;

    let a = d.x * d.x + d.z * d.z;
    if a > 1e-8 {
        let b = 2.0 * (o.x * d.x + o.z * d.z);
        let c = o.x * o.x + o.z * o.z - r * r;
        let disc = b * b - 4.0 * a * c;
        if disc >= 0.0 {
            let root = disc.sqrt();
            for t in [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)] {
                if t >= 0.0 {
                    let y = o.y + t * d.y;
                    if (CLIFF_OCCLUDER_BOTTOM_Y..=0.0).contains(&y)
                        && best.is_none_or(|cur| t < cur)
                    {
                        best = Some(t);
                    }
                }
            }
        }
    }

    if d.y.abs() > 1e-8 {
        let t = (CLIFF_OCCLUDER_BOTTOM_Y - o.y) / d.y;
        if t >= 0.0 {
            let hit = o + d * t;
            if hit.xz().length_squared() <= r * r && best.is_none_or(|cur| t < cur) {
                best = Some(t);
            }
        }
    }

    for &(deg, islet_r, islet_y, rad, _) in &SUB_ISLET_SPECS {
        let (s, c) = ops::sin_cos(deg.to_radians());
        let center = Vec3::new(islet_r * c, islet_y - rad * 0.08, -islet_r * s);
        let inv_scale = Vec3::new(1.0 / rad, 1.0 / (rad * 0.45), 1.0 / rad);
        let oc = (o - center) * inv_scale;
        let sd = d * inv_scale;
        let sa = sd.length_squared();
        if sa <= 1e-8 {
            continue;
        }
        let sb = oc.dot(sd);
        let sc = oc.length_squared() - 1.0;
        let disc = sb * sb - sa * sc;
        if disc < 0.0 {
            continue;
        }
        let root = disc.sqrt();
        for t in [(-sb - root) / sa, (-sb + root) / sa] {
            if t >= 0.0 && best.is_none_or(|cur| t < cur) {
                best = Some(t);
            }
        }
    }

    best
}

fn sphere_hit_distance(ray: Ray3d, center: Vec3, radius: f32) -> Option<f32> {
    if radius <= 0.0 {
        return None;
    }
    let oc = ray.origin - center;
    let b = oc.dot(*ray.direction);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let t_near = -b - root;
    if t_near >= 0.0 {
        return Some(t_near);
    }
    let t_far = -b + root;
    (t_far >= 0.0).then_some(t_far)
}

fn pick_actor_along_ray(
    ray: Ray3d,
    mortals: &Query<(&MortalSprite, &Transform), Without<DeityThrone>>,
    deities: &Query<(&DeityThrone, &Transform), Without<MortalSprite>>,
) -> Option<FollowTarget> {
    let cliff_t = island_cliff_hit_distance(ray);

    let mut exact: Option<(FollowTarget, f32)> = None;
    for (sprite, transform) in mortals {
        let center = transform.translation + Vec3::Y * MORTAL_PICK_Y;
        if let Some(t) = sphere_hit_distance(ray, center, MORTAL_PICK_RADIUS)
            && cliff_t.is_none_or(|c| t <= c)
            && exact.is_none_or(|(_, best)| t < best)
        {
            exact = Some((FollowTarget::Mortal(sprite.0), t));
        }
    }
    for (throne, transform) in deities {
        let scale = transform.scale.x.max(0.1);
        let center = transform.translation + Vec3::Y * (DEITY_PICK_Y * scale);
        if let Some(t) = sphere_hit_distance(ray, center, DEITY_PICK_RADIUS * scale)
            && cliff_t.is_none_or(|c| t <= c)
            && exact.is_none_or(|(_, best)| t < best)
        {
            exact = Some((FollowTarget::Deity(throne.0), t));
        }
    }
    if let Some((target, _)) = exact {
        return Some(target);
    }

    let mut fallback: Option<(FollowTarget, f32)> = None;
    for (sprite, transform) in mortals {
        let center = transform.translation + Vec3::Y * MORTAL_PICK_Y;
        let along = (center - ray.origin).dot(*ray.direction);
        if along < 0.0 || cliff_t.is_some_and(|c| along > c) {
            continue;
        }
        let radius = MORTAL_PICK_RADIUS + along * PICK_FALLBACK_TAN;
        let closest = ray.origin + *ray.direction * along;
        if center.distance_squared(closest) <= radius * radius
            && fallback.is_none_or(|(_, best)| along < best)
        {
            fallback = Some((FollowTarget::Mortal(sprite.0), along));
        }
    }
    for (throne, transform) in deities {
        let scale = transform.scale.x.max(0.1);
        let center = transform.translation + Vec3::Y * (DEITY_PICK_Y * scale);
        let along = (center - ray.origin).dot(*ray.direction);
        if along < 0.0 || cliff_t.is_some_and(|c| along > c) {
            continue;
        }
        let radius = DEITY_PICK_RADIUS * scale + along * PICK_FALLBACK_TAN;
        let closest = ray.origin + *ray.direction * along;
        if center.distance_squared(closest) <= radius * radius
            && fallback.is_none_or(|(_, best)| along < best)
        {
            fallback = Some((FollowTarget::Deity(throne.0), along));
        }
    }
    fallback.map(|(target, _)| target)
}

fn pick_actor(
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mortals: Query<(&MortalSprite, &Transform), Without<DeityThrone>>,
    deities: Query<(&DeityThrone, &Transform), Without<MortalSprite>>,
    mut pointer: ResMut<PointerState>,
    mut pending: ResMut<PendingPick>,
) {
    pending.0 = None;
    let Some(click) = pointer.click.take() else {
        return;
    };
    let Some(window) = windows.single().ok() else {
        return;
    };
    let Some((camera, global_transform)) = cameras.single().ok() else {
        return;
    };
    let Some(ray) = click_ray(click, window, camera, global_transform, None) else {
        return;
    };
    pending.0 = pick_actor_along_ray(ray, &mortals, &deities);
}

fn leader_for(game: &Game<Archipelago>, group: FollowGroup) -> Option<FollowTarget> {
    match group {
        FollowGroup::Mortals => game
            .ranking(0)
            .first()
            .copied()
            .filter(|&slot| slot < game.world.mortals.len())
            .map(FollowTarget::Mortal)
            .or_else(|| (!game.world.mortals.is_empty()).then_some(FollowTarget::Mortal(0))),
        FollowGroup::Deities => game
            .ranking(1)
            .first()
            .copied()
            .filter(|&slot| slot < game.world.deities.len())
            .map(FollowTarget::Deity)
            .or_else(|| (!game.world.deities.is_empty()).then_some(FollowTarget::Deity(0))),
    }
}

fn cycle_follow(observer: &mut Observer, game: &Game<Archipelago>, forward: bool) {
    match observer.follow {
        Some(FollowTarget::Mortal(slot)) => {
            let count = game.world.mortals.len();
            if count == 0 {
                observer.follow = None;
                return;
            }
            let next_slot = if forward {
                (slot + 1) % count
            } else {
                (slot + count - 1) % count
            };
            observer.follow_target(FollowTarget::Mortal(next_slot));
        }
        Some(FollowTarget::Deity(slot)) => {
            let count = game.world.deities.len();
            if count == 0 {
                observer.follow = None;
                return;
            }
            let next_slot = if forward {
                (slot + 1) % count
            } else {
                (slot + count - 1) % count
            };
            observer.follow_target(FollowTarget::Deity(next_slot));
        }
        None => {
            if let Some(target) = leader_for(game, observer.last_group).or_else(|| {
                let other = match observer.last_group {
                    FollowGroup::Mortals => FollowGroup::Deities,
                    FollowGroup::Deities => FollowGroup::Mortals,
                };
                leader_for(game, other)
            }) {
                observer.follow_target(target);
            }
        }
    }
}

fn steer_observer(
    game: Res<Game<Archipelago>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    time_real: Res<Time<Real>>,
    (keys, key_capture, pointer): (
        Res<ButtonInput<KeyCode>>,
        Res<KeyCapture>,
        Res<PointerState>,
    ),
    mut key_events: MessageReader<KeyboardInput>,
    (mut pending_pick, mut observer): (ResMut<PendingPick>, ResMut<Observer>),
    mut last_adopted: Local<u64>,
) {
    let mut next = *observer;

    if game.adopted != *last_adopted {
        *last_adopted = game.adopted;
        next.follow = None;
        pending_pick.0 = None;
    }

    if let Some(target) = pending_pick.0.take() {
        let valid = match target {
            FollowTarget::Mortal(slot) => slot < game.world.mortals.len(),
            FollowTarget::Deity(slot) => slot < game.world.deities.len(),
        };
        if valid {
            next.follow_target(target);
        }
    }

    let gen_input_active = game.gen_input.is_some() || key_capture.gen_input_handled;
    let outcome = next.pose.steer_pointer(
        &GODS_CONFIG,
        &pointer,
        &keys,
        PointerSteerContext {
            gen_input_active,
            window_height: windows.single().ok().map(Window::height),
            fov: FIELD_OF_VIEW,
            dt: time_real.delta_secs(),
        },
    );
    if outcome.release_follow {
        next.follow = None;
    }

    let allow_shortcuts = !gen_input_active && !key_capture.suppress_fly_keys;
    for event in key_events.read() {
        if !allow_shortcuts || event.state != ButtonState::Pressed {
            continue;
        }
        match &event.logical_key {
            Key::Character(ch) if ch.eq_ignore_ascii_case("z") && !event.repeat => {
                next = Observer::default();
            }
            Key::Character(ch) if ch.eq_ignore_ascii_case("f") && !event.repeat => {
                if next.follow.is_some() {
                    next.follow = None;
                } else {
                    let other = match next.last_group {
                        FollowGroup::Mortals => FollowGroup::Deities,
                        FollowGroup::Deities => FollowGroup::Mortals,
                    };
                    if let Some(target) =
                        leader_for(&game, next.last_group).or_else(|| leader_for(&game, other))
                    {
                        next.follow_target(target);
                    }
                }
            }
            Key::Tab if !event.repeat => {
                let target_group = match next.follow {
                    Some(FollowTarget::Mortal(_)) => FollowGroup::Deities,
                    Some(FollowTarget::Deity(_)) => FollowGroup::Mortals,
                    None => FollowGroup::Deities,
                };
                if let Some(target) = leader_for(&game, target_group) {
                    next.follow_target(target);
                }
            }
            Key::ArrowRight => cycle_follow(&mut next, &game, true),
            Key::Character(ch) if ch.as_str() == "]" => cycle_follow(&mut next, &game, true),
            Key::ArrowLeft => cycle_follow(&mut next, &game, false),
            Key::Character(ch) if ch.as_str() == "[" => cycle_follow(&mut next, &game, false),
            _ => {}
        }
    }

    observer.set_if_neq(next);
}

pub(crate) fn dynamic_sun_cascades(pose: Transform) -> Option<CascadeShadowConfig> {
    let forward = pose.rotation * Vec3::NEG_Z;
    let d_center = (SCENE_SHADOW_CENTER - pose.translation).dot(forward);
    if d_center + SCENE_SHADOW_RADIUS <= 2.0 {
        return None;
    }
    let max_dist = (d_center + SCENE_SHADOW_RADIUS).clamp(122.0, FAR);
    let min_dist = (d_center - SCENE_SHADOW_RADIUS).clamp(2.0, max_dist - 120.0);
    let first_bound =
        (min_dist + (max_dist - min_dist) * 0.38).clamp(min_dist + 20.0, max_dist - 20.0);
    Some(
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: min_dist,
            first_cascade_far_bound: first_bound,
            maximum_distance: max_dist,
            ..default()
        }
        .build(),
    )
}

fn sync_cascade_config(mut current: Mut<CascadeShadowConfig>, next: CascadeShadowConfig) {
    let cur = current.as_ref();
    if cur.minimum_distance != next.minimum_distance || cur.bounds != next.bounds {
        *current = next;
    }
}

fn place_camera(
    windows: Query<&Window, With<PrimaryWindow>>,
    game: Res<Game<Archipelago>>,
    mut observer: ResMut<Observer>,
    mut cameras: Query<&mut Transform, (With<Camera3d>, Without<SkyDome>)>,
    mut sky_domes: Query<&mut Transform, (With<SkyDome>, Without<Camera3d>)>,
    mut lights: Query<(&DirectionalLight, &mut CascadeShadowConfig)>,
) {
    if windows.single().is_err() {
        return;
    }

    let d_count = game.world.deities.len();
    if let Some(target) = observer.follow {
        let focus = match target {
            FollowTarget::Mortal(slot) => game.world.mortals.get(slot).map(|mortal| {
                ground(mortal.pos) + Vec3::Y * (surface_y(mortal.pos, d_count) + MORTAL_FOCUS_Y)
            }),
            FollowTarget::Deity(slot) => (slot < d_count).then(|| {
                let ranks = pantheon_ranks(d_count);
                let (base_pos, _, pod_scale) = pantheon_throne_pose(ranks[slot], d_count);
                base_pos + Vec3::Y * (DEITY_FOCUS_Y * pod_scale)
            }),
        };
        if let Some(focus) = focus {
            if observer.pose.focus != focus {
                observer.pose.focus = focus;
            }
        } else {
            observer.follow = None;
        }
    }

    let pose = observer.settled_pose();
    for mut camera in &mut cameras {
        camera.set_if_neq(pose);
    }

    let sky_origin = if observer.pose.overview {
        Vec3::ZERO
    } else {
        pose.translation
    };
    for mut dome in &mut sky_domes {
        if dome.translation != sky_origin {
            dome.translation = sky_origin;
        }
    }

    let next_cascades = if observer.pose.overview {
        Some(default_sun_cascades())
    } else {
        dynamic_sun_cascades(pose)
    };
    if let Some(next_cascades) = next_cascades {
        for (light, cascades) in &mut lights {
            if light.shadow_maps_enabled {
                sync_cascade_config(cascades, next_cascades.clone());
            }
        }
    }
}

fn sync_follow_hud(
    game: Res<Game<Archipelago>>,
    observer: Res<Observer>,
    mut huds: Query<(&mut Text, &mut Visibility), With<FollowHud>>,
) {
    let label = observer.follow.and_then(|target| match target {
        FollowTarget::Mortal(slot) => {
            let mortal = game.world.mortals.get(slot)?;
            let score = game.world.score(game.actor(0, slot));
            Some(format!(
                "Following Mortal #{slot}   offer {}   score {score}   |   Left/Right: cycle   Tab: deities   F: release   Z: reset",
                mortal.deliveries
            ))
        }
        FollowTarget::Deity(slot) => {
            let deity = game.world.deities.get(slot)?;
            let score = game.world.score(game.actor(1, slot));
            Some(format!(
                "Following Deity #{slot}   bless {}   mana {:.0}   score {score}   |   Left/Right: cycle   Tab: mortals   F: release   Z: reset",
                deity.blessed_sacrifices, deity.mana
            ))
        }
    });
    sync_follow_hud_text(label, &mut huds);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::camera::CameraUpdateSystems;
    use bevy::input::mouse::{
        MouseButtonInput, MouseMotion, MouseScrollPixelsPerLine, MouseScrollUnit, MouseWheel,
    };
    use bevy::input::touch::TouchPhase;
    use bevy::render::camera::camera_system;
    use bevy::render::texture::ManualTextureViews;
    use bevy::window::{
        CursorLeft, CursorMoved, PrimaryWindow, WindowCreated, WindowEvent, WindowFocused,
        WindowResized, WindowResolution, WindowScaleFactorChanged,
    };
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::game::default_counts;
    use crate::gods::archipelago::{CONTROL_COUNT, DEITY_SENSES, MORTAL_SENSES};
    use crate::gods::draw::{camera, systems};
    use crate::observer::{OBSERVER_MAX_PITCH, clamp_eye};
    use crate::world::WORLD_SIZE;

    fn observer_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::input::InputPlugin));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(50),
        ));
        app.add_message::<WindowEvent>()
            .add_message::<WindowResized>()
            .add_message::<WindowCreated>()
            .add_message::<WindowScaleFactorChanged>()
            .add_message::<WindowFocused>()
            .add_message::<CursorMoved>()
            .add_message::<CursorLeft>()
            .add_message::<AssetEvent<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<ManualTextureViews>()
            .insert_resource(Game::<Archipelago>::start(
                &default_counts::<Archipelago>(),
                WORLD_SIZE,
                7,
            ))
            .add_systems(PostStartup, camera_system.in_set(CameraUpdateSystems))
            .add_systems(PostUpdate, camera_system.in_set(CameraUpdateSystems));
        systems(&mut app);
        plugin(&mut app);

        let window = app
            .world_mut()
            .spawn((
                Window {
                    resolution: WindowResolution::new(1280, 720),
                    focused: true,
                    ..default()
                },
                PrimaryWindow,
            ))
            .id();
        let cam = app.world_mut().spawn_empty().id();
        camera(&mut app.world_mut().commands().entity(cam));
        app.world_mut().flush();
        app.update();
        app.update();
        (app, window, cam)
    }

    fn push_event(app: &mut App, event: WindowEvent) {
        match &event {
            WindowEvent::MouseButtonInput(btn) => {
                app.world_mut().write_message(*btn);
            }
            WindowEvent::CursorMoved(moved) => {
                if let Some(mut win) = app.world_mut().get_mut::<Window>(moved.window) {
                    win.set_cursor_position(Some(moved.position));
                }
                app.world_mut().write_message(moved.clone());
            }
            WindowEvent::CursorLeft(left) => {
                if let Some(mut win) = app.world_mut().get_mut::<Window>(left.window) {
                    win.set_cursor_position(None);
                }
                app.world_mut().write_message(left.clone());
            }
            WindowEvent::WindowFocused(focus) => {
                if let Some(mut win) = app.world_mut().get_mut::<Window>(focus.window) {
                    win.focused = focus.focused;
                }
                app.world_mut().write_message(focus.clone());
            }
            WindowEvent::KeyboardInput(key) => {
                app.world_mut().write_message(key.clone());
            }
            WindowEvent::MouseWheel(wheel) => {
                app.world_mut().write_message(*wheel);
            }
            WindowEvent::MouseMotion(motion) => {
                app.world_mut().write_message(*motion);
            }
            _ => {}
        }
        app.world_mut().write_message(event);
    }

    fn key_event(
        window: Entity,
        key_code: KeyCode,
        logical_key: Key,
        pressed: bool,
    ) -> WindowEvent {
        WindowEvent::KeyboardInput(KeyboardInput {
            key_code,
            logical_key,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            text: None,
            repeat: false,
            window,
        })
    }

    fn button_event(window: Entity, button: MouseButton, pressed: bool) -> WindowEvent {
        WindowEvent::MouseButtonInput(MouseButtonInput {
            button,
            state: if pressed {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            },
            window,
        })
    }

    fn cursor_event(window: Entity, position: Vec2) -> WindowEvent {
        WindowEvent::CursorMoved(CursorMoved {
            window,
            position,
            delta: None,
        })
    }

    fn sun_cascades(app: &mut App) -> CascadeShadowConfig {
        app.world_mut()
            .query::<(&DirectionalLight, &CascadeShadowConfig)>()
            .iter(app.world())
            .find(|(light, _)| light.shadow_maps_enabled)
            .map(|(_, cfg)| cfg.clone())
            .expect("shadow-casting sun")
    }

    fn sky_dome_pos(app: &mut App) -> Vec3 {
        app.world_mut()
            .query_filtered::<&Transform, With<SkyDome>>()
            .single(app.world())
            .unwrap()
            .translation
    }

    #[test]
    fn overview_orbit_sky_dome_shadows_and_z_reset() {
        let (mut app, window, cam) = observer_app();
        let initial = *app.world().get::<Transform>(cam).unwrap();
        let expected = Transform::from_translation(EYE).looking_at(AIM, Vec3::Y);
        let default_cascades = default_sun_cascades();
        assert_eq!(initial.translation, EYE);
        assert!(initial.rotation.abs_diff_eq(expected.rotation, 1e-6));
        assert_eq!(sky_dome_pos(&mut app), Vec3::ZERO);
        assert_eq!(
            sun_cascades(&mut app).minimum_distance,
            default_cascades.minimum_distance
        );
        assert_eq!(sun_cascades(&mut app).bounds, default_cascades.bounds);

        push_event(&mut app, cursor_event(window, Vec2::new(640.0, 360.0)));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, cursor_event(window, Vec2::new(720.0, 360.0)));
        push_event(
            &mut app,
            WindowEvent::MouseMotion(MouseMotion {
                delta: Vec2::new(80.0, 0.0),
            }),
        );
        app.update();

        let orbited = *app.world().get::<Transform>(cam).unwrap();
        assert!(!app.world().resource::<Observer>().pose.overview);
        assert!(orbited.translation.distance(EYE) > 100.0);
        assert_eq!(sky_dome_pos(&mut app), orbited.translation);

        push_event(&mut app, button_event(window, MouseButton::Left, false));
        push_event(
            &mut app,
            key_event(window, KeyCode::KeyZ, Key::Character("z".into()), true),
        );
        app.update();

        let reset = *app.world().get::<Transform>(cam).unwrap();
        assert!(app.world().resource::<Observer>().pose.overview);
        assert_eq!(reset.translation, EYE);
        assert!(reset.rotation.abs_diff_eq(expected.rotation, 1e-6));
        assert_eq!(sky_dome_pos(&mut app), Vec3::ZERO);
        assert_eq!(
            sun_cascades(&mut app).minimum_distance,
            default_cascades.minimum_distance
        );
        assert_eq!(sun_cascades(&mut app).bounds, default_cascades.bounds);
    }

    #[test]
    fn floor_clears_island_and_detached_islets_and_handoff_has_no_jump() {
        assert!(gods_floor_y(Vec2::ZERO) >= ISLAND_FLOOR_Y);
        assert!(gods_floor_y(Vec2::new(240.0, 0.0)) >= ISLAND_FLOOR_Y);
        assert!((gods_floor_y(Vec2::new(420.0, 0.0)) - MIN_FLOOR_Y).abs() < 1e-4);

        for &(deg, islet_r, islet_y, rad, _) in &SUB_ISLET_SPECS {
            let (s, c) = ops::sin_cos(deg.to_radians());
            let xz = Vec2::new(islet_r * c, -islet_r * s);
            let rock_top = islet_y + rad * 0.36;
            assert!(
                gods_floor_y(xz) > rock_top + 2.0,
                "islet at deg={deg} r={islet_r}: floor={} rock_top={rock_top}",
                gods_floor_y(xz)
            );
        }

        let islet_34 = {
            let (s, c) = ops::sin_cos(34.0_f32.to_radians());
            Vec3::new(280.0 * c, 0.0, -280.0 * s)
        };
        let clamped_34 = clamp_eye(&GODS_CONFIG, islet_34);
        assert!(clamped_34.y >= 20.0, "{clamped_34:?}");
        assert!(clamped_34.length() <= MAX_ROAM + 1e-3);

        let samples = [
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(0.0, 5.5, 0.0),
                    yaw: 0.4,
                    pitch: 35.0_f32.to_radians(),
                    distance: 120.0,
                    overview: false,
                },
                follow: Some(FollowTarget::Mortal(0)),
                last_group: FollowGroup::Mortals,
            },
            Observer {
                pose: ObserverPose {
                    focus: islet_34 + Vec3::Y * 5.0,
                    yaw: 1.0,
                    pitch: 20.0_f32.to_radians(),
                    distance: 100.0,
                    overview: false,
                },
                follow: None,
                last_group: FollowGroup::Mortals,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(350.0, -40.0, 0.0),
                    yaw: -0.5,
                    pitch: 15.0_f32.to_radians(),
                    distance: 140.0,
                    overview: false,
                },
                follow: None,
                last_group: FollowGroup::Mortals,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(1850.0, -60.0, 0.0),
                    yaw: std::f32::consts::FRAC_PI_2,
                    pitch: -0.2,
                    distance: 180.0,
                    overview: false,
                },
                follow: None,
                last_group: FollowGroup::Mortals,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(0.0, 2100.0, 0.0),
                    yaw: 0.0,
                    pitch: OBSERVER_MAX_PITCH,
                    distance: 40.0,
                    overview: false,
                },
                follow: None,
                last_group: FollowGroup::Mortals,
            },
        ];

        for mut obs in samples {
            let before = obs.settled_pose();
            let local_floor = gods_floor_y(before.translation.xz());
            assert!(
                before.translation.y >= local_floor - 1e-3,
                "{before:?} floor={local_floor}"
            );
            assert!(before.translation.length() <= MAX_ROAM + 1e-3, "{before:?}");

            let (eye, _) = obs.pose.seed_from_settled(&GODS_CONFIG);
            let forward =
                Quat::from_euler(EulerRot::YXZ, obs.pose.yaw, obs.pose.pitch, 0.0) * Vec3::NEG_Z;
            obs.pose.focus = eye + forward * obs.pose.distance;
            let after = obs.settled_pose();
            assert!(
                before.translation.distance(after.translation) < 1e-2,
                "{before:?} vs {after:?}"
            );
            assert!(
                (before.rotation * Vec3::NEG_Z).distance(after.rotation * Vec3::NEG_Z) < 1e-3,
                "{before:?} vs {after:?}"
            );
        }
    }

    #[test]
    fn pan_zoom_and_free_fly_suppress_hotkeys() {
        let (mut app, window, cam) = observer_app();
        let start_dist = app.world().resource::<Observer>().pose.distance;

        push_event(
            &mut app,
            WindowEvent::MouseWheel(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: 2.0,
                window,
                phase: TouchPhase::Moved,
            }),
        );
        app.update();
        let zoomed_dist = app.world().resource::<Observer>().pose.distance;
        assert!(zoomed_dist < start_dist);

        let ppl = **app.world().resource::<MouseScrollPixelsPerLine>();
        push_event(
            &mut app,
            WindowEvent::MouseWheel(MouseWheel {
                unit: MouseScrollUnit::Pixel,
                x: 0.0,
                y: -2.0 * ppl,
                window,
                phase: TouchPhase::Moved,
            }),
        );
        app.update();
        assert!((app.world().resource::<Observer>().pose.distance - start_dist).abs() < 1e-2);

        let focus_before_pan = app.world().resource::<Observer>().pose.focus;
        push_event(&mut app, cursor_event(window, Vec2::new(500.0, 360.0)));
        push_event(&mut app, button_event(window, MouseButton::Middle, true));
        push_event(&mut app, cursor_event(window, Vec2::new(560.0, 340.0)));
        app.update();
        let focus_after_pan = app.world().resource::<Observer>().pose.focus;
        assert!(focus_after_pan.distance(focus_before_pan) > 5.0);
        push_event(&mut app, button_event(window, MouseButton::Middle, false));
        app.update();

        let eye_before_fly = app.world().get::<Transform>(cam).unwrap().translation;
        push_event(&mut app, button_event(window, MouseButton::Right, true));
        push_event(
            &mut app,
            WindowEvent::MouseMotion(MouseMotion {
                delta: Vec2::new(20.0, -10.0),
            }),
        );
        push_event(
            &mut app,
            key_event(window, KeyCode::KeyW, Key::Character("w".into()), true),
        );
        app.update();

        assert!(app.world().resource::<KeyCapture>().suppress_fly_keys);
        let moved = app.world().get::<Transform>(cam).unwrap().translation;
        assert!(moved.distance(eye_before_fly) > 10.0);

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyW, Key::Character("w".into()), false),
        );
        push_event(&mut app, button_event(window, MouseButton::Right, false));
        app.update();
        app.update();
        assert!(!app.world().resource::<KeyCapture>().suppress_fly_keys);
    }

    #[test]
    fn picking_selects_mortals_and_deities_and_rejects_cliff_occluded_clicks() {
        let (mut app, window, cam) = observer_app();
        {
            let mut game = app.world_mut().resource_mut::<Game<Archipelago>>();
            for (slot, mortal) in game.world.mortals.iter_mut().enumerate() {
                let angle = (slot as f32) * 0.13;
                let (s, c) = ops::sin_cos(angle);
                mortal.pos = WORLD_SIZE / 2.0 + Vec2::new(c, s) * 185.0;
            }
            game.world.mortals[5].pos = WORLD_SIZE / 2.0;
        }
        app.update();
        app.update();

        let (cam_comp, cam_global) = (
            app.world().get::<Camera>(cam).unwrap().clone(),
            *app.world().get::<GlobalTransform>(cam).unwrap(),
        );
        let mortal_world = ground(WORLD_SIZE / 2.0) + Vec3::Y * MORTAL_PICK_Y;
        let mortal_px = cam_comp
            .world_to_viewport(&cam_global, mortal_world)
            .unwrap();

        push_event(&mut app, cursor_event(window, mortal_px));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Mortal(5))
        );

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyZ, Key::Character("z".into()), true),
        );
        app.update();
        app.update();

        let d_count = app
            .world()
            .resource::<Game<Archipelago>>()
            .world
            .deities
            .len();
        let ranks = pantheon_ranks(d_count);
        let (deity_base, _, pod_scale) = pantheon_throne_pose(ranks[2], d_count);
        let deity_world = deity_base + Vec3::Y * (DEITY_PICK_Y * pod_scale);
        let (cam_comp, cam_global) = (
            app.world().get::<Camera>(cam).unwrap().clone(),
            *app.world().get::<GlobalTransform>(cam).unwrap(),
        );
        let deity_px = cam_comp
            .world_to_viewport(&cam_global, deity_world)
            .unwrap();

        push_event(&mut app, cursor_event(window, deity_px));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Deity(2))
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Archipelago>>();
            game.world.mortals[0].pos = WORLD_SIZE / 2.0;
            game.world.mortals[1].pos = WORLD_SIZE / 2.0 + Vec2::new(230.0, 0.0);
            game.world.mortals[2].pos = WORLD_SIZE / 2.0 + Vec2::new(100.0, 0.0);
            game.world.mortals[3].pos = WORLD_SIZE / 2.0 + Vec2::new(200.0, 0.0);
        }
        app.update();

        let mut pick_state = bevy::ecs::system::SystemState::<(
            Query<(&MortalSprite, &Transform), Without<DeityThrone>>,
            Query<(&DeityThrone, &Transform), Without<MortalSprite>>,
        )>::new(app.world_mut());

        let islet_34_ray = {
            let (s, c) = ops::sin_cos(34.0_f32.to_radians());
            let dir_in = Vec3::new(-c, 0.0, s);
            Ray3d::new(
                Vec3::new(420.0 * c, 9.5, -420.0 * s),
                Dir3::new(dir_in).unwrap(),
            )
        };

        for ray in [
            Ray3d::new(
                Vec3::new(400.0, -50.0, 0.0),
                Dir3::new(Vec3::new(-400.0, 56.5, 0.0)).unwrap(),
            ),
            Ray3d::new(
                Vec3::new(300.0, -150.0, 0.0),
                Dir3::new(Vec3::new(-200.0, 156.5, 0.0)).unwrap(),
            ),
            Ray3d::new(
                Vec3::new(400.0, -69.9, 0.0),
                Dir3::new(Vec3::new(-1.0, 0.44, 0.0)).unwrap(),
            ),
            islet_34_ray,
        ] {
            assert!(
                island_cliff_hit_distance(ray).is_some(),
                "expected cliff hit for ray {ray:?}"
            );
            let (mortals_q, deities_q) = pick_state.get(app.world()).unwrap();
            assert_eq!(pick_actor_along_ray(ray, &mortals_q, &deities_q), None);
        }
    }

    #[test]
    fn follow_cycles_switches_groups_respects_adopt_and_updates_hud() {
        let (mut app, window, _) = observer_app();
        {
            let mut game = app.world_mut().resource_mut::<Game<Archipelago>>();
            for m in &mut game.world.mortals {
                m.score = 0;
            }
            game.world.mortals[4].score = 200;
            game.world.mortals[4].deliveries = 3;
            for d in &mut game.world.deities {
                d.score = 0;
            }
            game.world.deities[2].score = 300;
            game.world.deities[2].blessed_sacrifices = 2;
        }
        app.update();

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyF, Key::Character("f".into()), true),
        );
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Mortal(4))
        );
        assert!(app.world().resource::<Observer>().pose.distance <= FOLLOW_MORTAL_DISTANCE);

        {
            let mut hud_q = app
                .world_mut()
                .query_filtered::<(&Text, &Visibility), With<FollowHud>>();
            let (text, vis) = hud_q.single(app.world()).unwrap();
            assert_eq!(*vis, Visibility::Inherited);
            assert!(text.0.contains("Mortal #4"), "{}", text.0);
        }

        push_event(
            &mut app,
            key_event(window, KeyCode::ArrowRight, Key::ArrowRight, true),
        );
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Mortal(5))
        );

        push_event(
            &mut app,
            key_event(window, KeyCode::ArrowLeft, Key::ArrowLeft, true),
        );
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Mortal(4))
        );

        push_event(&mut app, key_event(window, KeyCode::Tab, Key::Tab, true));
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().follow,
            Some(FollowTarget::Deity(2))
        );
        assert!(app.world().resource::<Observer>().pose.distance <= FOLLOW_DEITY_DISTANCE);

        {
            let mut hud_q = app
                .world_mut()
                .query_filtered::<(&Text, &Visibility), With<FollowHud>>();
            let (text, vis) = hud_q.single(app.world()).unwrap();
            assert_eq!(*vis, Visibility::Inherited);
            assert!(text.0.contains("Deity #2"), "{}", text.0);
        }

        let counts = default_counts::<Archipelago>();
        let pops = vec![
            Population::with_seed(counts[0], MORTAL_SENSES, CONTROL_COUNT, 41),
            Population::with_seed(counts[1], DEITY_SENSES, CONTROL_COUNT, 43),
        ];
        app.world_mut()
            .resource_mut::<Game<Archipelago>>()
            .adopt(pops)
            .unwrap();
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);
    }

    #[test]
    fn dynamic_shadow_cascades_handle_closeup_rear_and_look_away_without_panic() {
        let (mut app, _, _) = observer_app();

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pose.focus = Vec3::new(0.0, 5.5, 0.0);
            obs.pose.distance = 80.0;
            obs.pose.yaw = 0.0;
            obs.pose.pitch = -0.3;
            obs.pose.overview = false;
        }
        app.update();
        let close = sun_cascades(&mut app);
        assert!(close.minimum_distance < 20.0, "{close:?}");
        assert!(close.bounds[0] > close.minimum_distance);
        assert!(close.bounds[1] > close.bounds[0]);

        let tick_after_change = app.world().read_change_tick();
        app.update();
        let changed_on_same_pose = app
            .world_mut()
            .query::<(&DirectionalLight, Ref<CascadeShadowConfig>)>()
            .iter(app.world())
            .filter(|(light, cfg)| {
                light.shadow_maps_enabled
                    && cfg
                        .last_changed()
                        .is_newer_than(tick_after_change, app.world().read_change_tick())
            })
            .count();
        assert_eq!(changed_on_same_pose, 0);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pose.focus = Vec3::new(0.0, 20.0, 1500.0);
            obs.pose.yaw = std::f32::consts::PI;
            obs.pose.pitch = 0.1;
            obs.pose.distance = 100.0;
            obs.pose.overview = false;
        }
        app.update();
        let look_away = sun_cascades(&mut app);
        assert_eq!(look_away.minimum_distance, close.minimum_distance);
        assert_eq!(look_away.bounds, close.bounds);

        assert!(
            dynamic_sun_cascades(Transform::from_translation(EYE).looking_to(Vec3::Z, Vec3::Y))
                .is_none()
        );
    }

    #[test]
    fn plaza_orbit_stops_at_island_floor_and_zoom_out_never_pulls_closer() {
        let (mut app, window, _) = observer_app();
        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pose.focus = Vec3::new(0.0, 5.5, 0.0);
            obs.pose.yaw = 0.0;
            obs.pose.pitch = 60.0_f32.to_radians();
            obs.pose.distance = 135.0;
            obs.pose.overview = false;
        }
        app.update();

        let before = app.world().resource::<Observer>().settled_pose();
        let before_dist = before.translation.distance(Vec3::new(0.0, 5.5, 0.0));
        assert!(before_dist > 130.0, "dist={before_dist}");
        assert!(before.translation.y >= ISLAND_FLOOR_Y - 1e-3);

        push_event(
            &mut app,
            WindowEvent::MouseWheel(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: -1.0,
                window,
                phase: TouchPhase::Moved,
            }),
        );
        app.update();
        let after = app.world().resource::<Observer>().settled_pose();
        let after_dist = after.translation.distance(Vec3::new(0.0, 5.5, 0.0));
        assert!(
            after_dist > before_dist + 5.0,
            "before={before_dist} after={after_dist}"
        );

        push_event(&mut app, cursor_event(window, Vec2::new(640.0, 360.0)));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, cursor_event(window, Vec2::new(640.0, 260.0)));
        push_event(
            &mut app,
            WindowEvent::MouseMotion(MouseMotion {
                delta: Vec2::new(0.0, -200.0),
            }),
        );
        app.update();
        let orbited = app.world().resource::<Observer>().settled_pose();
        let orbited_dist = orbited.translation.distance(Vec3::new(0.0, 5.5, 0.0));
        assert!(
            (orbited_dist - after_dist).abs() < 2.0,
            "orbited={orbited_dist} expected~{after_dist}"
        );
        assert!(orbited.translation.y >= ISLAND_FLOOR_Y - 1e-3);
    }
}
