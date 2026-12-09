use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowEvent};

use super::layout::{HULL_FACES, hull_face};
use super::space::{EYE, MAX_ROAM, lens, to_scene, usable};
use super::{Bodies, BodySprite, Target, fit_lens, read_plans, watch_target};
use crate::app::{AppKeys, KeyCapture, Simulation};
use crate::game::Game;
use crate::minds::abyss::{Abyss, BOX};
use crate::world::World as _;

const OBSERVER_MAX_PITCH: f32 = 85.0_f32.to_radians();
const MIN_EYE_Y: f32 = -BOX.y / 2.0 + 15.0;
const MIN_DISTANCE: f32 = 35.0;
const MAX_DISTANCE: f32 = 2400.0;
const FOLLOW_DISTANCE: f32 = 160.0;
const FLY_PIVOT_MIN: f32 = 180.0;
const ORBIT_SENSITIVITY: f32 = 0.005;
const LOOK_SENSITIVITY: f32 = 0.004;
const ZOOM_PER_LINE: f32 = 1.12;
const FLY_SPEED: f32 = 360.0;
const FLY_BOOST: f32 = 2.5;
const MAX_FLY_DT: f32 = 0.1;
const CLICK_DRAG_THRESHOLD: f32 = 5.0;
const PICK_FALLBACK_TAN: f32 = 0.008;
const HUD_FONT_SIZE: f32 = 12.0;

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub(super) struct Observer {
    pub(super) focus: Vec3,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    pub(super) distance: f32,
    pub(super) follow: Option<usize>,
    pub(super) overview: bool,
}

impl Default for Observer {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            yaw: 0.0,
            pitch: (-EYE.y).atan2(EYE.z),
            distance: EYE.length(),
            follow: None,
            overview: true,
        }
    }
}

impl Observer {
    fn settled_pose(&self) -> Transform {
        if self.overview {
            return Transform::from_translation(EYE).looking_at(Vec3::ZERO, Vec3::Y);
        }
        let upper = floor_pitch_limit(self.focus.y, self.distance);
        let shown_pitch = self
            .pitch
            .min(upper)
            .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, shown_pitch, 0.0);
        let forward = rotation * Vec3::NEG_Z;
        let mut eye = self.focus - forward * self.distance;
        let mut off_ray = false;

        if eye.length() > MAX_ROAM {
            if self.focus.length() < MAX_ROAM {
                let b = -self.focus.dot(forward);
                let c = self.focus.length_squared() - MAX_ROAM * MAX_ROAM;
                let disc = (b * b - c).max(0.0);
                let t = (-b + disc.sqrt()).max(0.0);
                eye = self.focus - forward * t;
            } else {
                eye = eye.clamp_length_max(MAX_ROAM);
                off_ray = true;
            }
        }

        let clamped = clamp_eye(eye);
        if clamped != eye {
            eye = clamped;
            off_ray = true;
        }

        if off_ray && (self.focus - eye).xz().length_squared() > 1e-4 {
            let (lyaw, lpitch, _) = Transform::from_translation(eye)
                .looking_at(self.focus, Vec3::Y)
                .rotation
                .to_euler(EulerRot::YXZ);
            let clamped_pitch = lpitch.clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
            return Transform {
                translation: eye,
                rotation: Quat::from_euler(EulerRot::YXZ, lyaw, clamped_pitch, 0.0),
                scale: Vec3::ONE,
            };
        }

        Transform {
            translation: eye,
            rotation,
            scale: Vec3::ONE,
        }
    }

    pub(super) fn settled_eye(&self) -> Vec3 {
        self.settled_pose().translation
    }

    fn seed_from_settled(&mut self) -> (Vec3, f32) {
        let settled = self.settled_pose();
        let (shown_yaw, shown_pitch, _) = settled.rotation.to_euler(EulerRot::YXZ);
        let settled_depth = settled
            .translation
            .distance(self.focus)
            .clamp(MIN_DISTANCE, MAX_DISTANCE);
        self.yaw = shown_yaw;
        self.pitch = shown_pitch.clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        self.distance = settled_depth;
        self.overview = false;
        (settled.translation, settled_depth)
    }

    fn follow_slot(&mut self, slot: usize) {
        self.follow = Some(slot);
        self.distance = self.distance.min(FOLLOW_DISTANCE);
        self.overview = false;
    }
}

fn floor_pitch_limit(focus_y: f32, distance: f32) -> f32 {
    ((focus_y - MIN_EYE_Y) / distance.max(1e-3))
        .clamp(-1.0, 1.0)
        .asin()
}

fn clamp_eye(mut eye: Vec3) -> Vec3 {
    if eye.y < MIN_EYE_Y {
        eye.y = MIN_EYE_Y;
    }
    if eye.length() > MAX_ROAM {
        if eye.y.abs() >= MAX_ROAM {
            eye = Vec3::new(0.0, eye.y.clamp(MIN_EYE_Y, MAX_ROAM), 0.0);
        } else {
            let max_horiz = (MAX_ROAM * MAX_ROAM - eye.y * eye.y).max(0.0).sqrt();
            let horiz = Vec2::new(eye.x, eye.z).clamp_length_max(max_horiz);
            eye.x = horiz.x;
            eye.z = horiz.y;
        }
    }
    eye
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum LeftGesture {
    #[default]
    Idle,
    Pending {
        start: Vec2,
        motion: Vec2,
    },
    Orbiting,
    Panning,
}

#[derive(Resource, Default, Debug)]
struct PointerState {
    focused: Option<bool>,
    cursor: Option<Vec2>,
    shift_left: bool,
    shift_right: bool,
    right_armed: bool,
    middle_armed: bool,
    left: LeftGesture,
    right_active_this_frame: bool,
    right_engaged: bool,
    orbit_motion: Vec2,
    orbit_cursor: Vec2,
    look_motion: Vec2,
    look_cursor: Vec2,
    pan_delta: Vec2,
    wheel_lines: f32,
    click: Option<Vec2>,
}

impl PointerState {
    fn reset_frame(&mut self) {
        self.right_active_this_frame = self.right_armed;
        self.right_engaged = self.right_armed;
        self.orbit_motion = Vec2::ZERO;
        self.orbit_cursor = Vec2::ZERO;
        self.look_motion = Vec2::ZERO;
        self.look_cursor = Vec2::ZERO;
        self.pan_delta = Vec2::ZERO;
        self.wheel_lines = 0.0;
        self.click = None;
    }

    fn disarm_all(&mut self) {
        self.right_armed = false;
        self.middle_armed = false;
        self.left = LeftGesture::Idle;
        self.shift_left = false;
        self.shift_right = false;
        self.click = None;
    }

    fn shift_held(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.shift_left
            || self.shift_right
            || keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
    }
}

#[derive(Resource, Default)]
struct PendingPick(Option<usize>);

#[derive(Component)]
struct FollowHud;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<KeyCapture>()
        .init_resource::<PointerState>()
        .init_resource::<PendingPick>()
        .add_systems(Startup, spawn_follow_hud)
        .add_systems(
            PreUpdate,
            capture_input
                .after(bevy::input::InputSystems)
                .before(AppKeys),
        )
        .add_systems(
            Update,
            (
                pick_creature.before(read_plans).before(watch_target),
                steer_observer
                    .after(Simulation)
                    .after(read_plans)
                    .after(fit_lens)
                    .after(pick_creature)
                    .before(place_camera),
                sync_follow_hud.after(place_camera),
            ),
        );
}

fn spawn_follow_hud(mut commands: Commands, asset_server: Option<Res<AssetServer>>) {
    let font = TextFont {
        font: asset_server
            .map(|assets| assets.load("FiraSans-Regular.ttf").into())
            .unwrap_or_default(),
        font_size: FontSize::Px(HUD_FONT_SIZE),
        ..default()
    };
    commands.spawn((
        Text::default(),
        FollowHud,
        Visibility::Hidden,
        font,
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(5),
            left: px(10),
            padding: UiRect::all(px(4)),
            ..default()
        },
    ));
}

fn capture_input(
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    pixels_per_line: Res<MouseScrollPixelsPerLine>,
    mut events: MessageReader<WindowEvent>,
    mut pointer: ResMut<PointerState>,
    mut key_capture: ResMut<KeyCapture>,
) {
    pointer.reset_frame();

    let Some((primary, window)) = windows.single().ok() else {
        for _ in events.read() {}
        pointer.disarm_all();
        pointer.focused = None;
        pointer.cursor = None;
        key_capture.suppress_fly_keys = pointer.right_active_this_frame;
        return;
    };

    if pointer.cursor.is_none() {
        pointer.cursor = window.cursor_position();
    }
    let mut focused = pointer.focused.unwrap_or(window.focused);
    let mut saw_focus_event = false;

    for event in events.read() {
        match event {
            WindowEvent::WindowFocused(focus) if focus.window == primary => {
                saw_focus_event = true;
                focused = focus.focused;
                pointer.focused = Some(focus.focused);
                if !focus.focused {
                    pointer.disarm_all();
                }
            }
            WindowEvent::KeyboardFocusLost(_) => {
                pointer.shift_left = false;
                pointer.shift_right = false;
            }
            WindowEvent::KeyboardInput(input) if input.window == primary => {
                let pressed = input.state == ButtonState::Pressed;
                match input.key_code {
                    KeyCode::ShiftLeft => pointer.shift_left = pressed,
                    KeyCode::ShiftRight => pointer.shift_right = pressed,
                    _ => {}
                }
                if focused
                    && pressed
                    && matches!(input.key_code, KeyCode::ShiftLeft | KeyCode::ShiftRight)
                    && matches!(pointer.left, LeftGesture::Pending { .. })
                {
                    pointer.left = LeftGesture::Panning;
                }
            }
            WindowEvent::CursorLeft(left) if left.window == primary => {
                pointer.cursor = None;
                if matches!(pointer.left, LeftGesture::Pending { .. }) {
                    pointer.left = LeftGesture::Idle;
                }
            }
            WindowEvent::CursorMoved(moved) if moved.window == primary => {
                let prev = pointer.cursor.replace(moved.position);
                if !focused {
                    continue;
                }
                if pointer.right_armed {
                    if let Some(previous) = prev {
                        pointer.look_cursor += moved.position - previous;
                    }
                } else if matches!(pointer.left, LeftGesture::Panning) || pointer.middle_armed {
                    if let Some(previous) = prev {
                        pointer.pan_delta += moved.position - previous;
                    }
                    if pointer.middle_armed && matches!(pointer.left, LeftGesture::Pending { .. }) {
                        pointer.left = LeftGesture::Idle;
                    }
                } else if matches!(pointer.left, LeftGesture::Orbiting) {
                    if let Some(previous) = prev {
                        pointer.orbit_cursor += moved.position - previous;
                    }
                } else if let LeftGesture::Pending { start, motion } = pointer.left
                    && moved.position.distance(start) >= CLICK_DRAG_THRESHOLD
                {
                    pointer.left = LeftGesture::Orbiting;
                    pointer.orbit_motion += motion;
                    pointer.orbit_cursor += moved.position - start;
                }
            }
            WindowEvent::MouseMotion(motion) => {
                if !focused {
                    continue;
                }
                if pointer.right_armed {
                    pointer.look_motion += motion.delta;
                } else if matches!(pointer.left, LeftGesture::Orbiting) {
                    pointer.orbit_motion += motion.delta;
                } else if let LeftGesture::Pending {
                    motion: buffered, ..
                } = &mut pointer.left
                {
                    *buffered += motion.delta;
                }
            }
            WindowEvent::MouseWheel(wheel) if wheel.window == primary => {
                if !focused {
                    continue;
                }
                pointer.wheel_lines += match wheel.unit {
                    MouseScrollUnit::Line => wheel.y,
                    MouseScrollUnit::Pixel => wheel.y / **pixels_per_line,
                };
            }
            WindowEvent::MouseButtonInput(button) if button.window == primary => {
                let pressed = button.state == ButtonState::Pressed;
                if !focused {
                    if !pressed {
                        match button.button {
                            MouseButton::Right => pointer.right_armed = false,
                            MouseButton::Middle => pointer.middle_armed = false,
                            MouseButton::Left => pointer.left = LeftGesture::Idle,
                            _ => {}
                        }
                    }
                    continue;
                }
                match button.button {
                    MouseButton::Right => {
                        if pressed {
                            pointer.right_armed = true;
                            pointer.right_active_this_frame = true;
                            pointer.right_engaged = true;
                            pointer.left = LeftGesture::Idle;
                            pointer.middle_armed = false;
                            pointer.click = None;
                        } else {
                            pointer.right_armed = false;
                        }
                    }
                    MouseButton::Middle => {
                        if pressed {
                            if !pointer.right_armed {
                                pointer.middle_armed = true;
                                if matches!(pointer.left, LeftGesture::Pending { .. }) {
                                    pointer.left = LeftGesture::Idle;
                                }
                            }
                        } else {
                            pointer.middle_armed = false;
                        }
                    }
                    MouseButton::Left => {
                        if pressed {
                            if !pointer.right_armed
                                && let Some(pos) = pointer.cursor
                            {
                                if pointer.shift_held(&keys) {
                                    pointer.left = LeftGesture::Panning;
                                } else {
                                    pointer.left = LeftGesture::Pending {
                                        start: pos,
                                        motion: Vec2::ZERO,
                                    };
                                }
                            }
                        } else {
                            if matches!(pointer.left, LeftGesture::Pending { .. }) {
                                pointer.click = pointer.cursor;
                            }
                            pointer.left = LeftGesture::Idle;
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if !saw_focus_event && !window.focused {
        pointer.focused = Some(false);
        pointer.disarm_all();
    } else if pointer.focused.is_none() {
        pointer.focused = Some(window.focused);
    }

    key_capture.suppress_fly_keys = pointer.right_active_this_frame;
}

fn hull_hit_distance(ray: Ray3d, body_transform: &Transform, hull: Vec2) -> Option<f32> {
    if hull.x <= 0.0 || hull.y <= 0.0 || body_transform.scale.min_element() <= 0.0 {
        return None;
    }
    let to_world =
        body_transform.compute_affine() * Affine3A::from_scale(Vec3::new(hull.x, hull.x, hull.y));
    let inv = to_world.inverse();
    let origin = inv.transform_point3(ray.origin);
    let dir = inv.transform_vector3(*ray.direction);

    let mut t_enter = f32::NEG_INFINITY;
    let mut t_exit = f32::INFINITY;
    for face in HULL_FACES {
        let (outside, on_plane) = hull_face(face, Vec2::ONE);
        let num = outside.dot(on_plane - origin);
        let denom = outside.dot(dir);
        if denom.abs() < 1e-8 {
            if num < 0.0 {
                return None;
            }
        } else if denom > 0.0 {
            t_exit = t_exit.min(num / denom);
        } else {
            t_enter = t_enter.max(num / denom);
        }
        if t_enter > t_exit {
            return None;
        }
    }
    if t_exit < 0.0 {
        return None;
    }
    Some(if t_enter >= 0.0 { t_enter } else { t_exit })
}

fn pick_creature_along_ray(
    ray: Ray3d,
    bodies: &Bodies,
    sprites: &Query<(&BodySprite, &Transform)>,
) -> Option<usize> {
    let mut exact: Option<(usize, f32)> = None;
    for (sprite, transform) in sprites {
        let Some(built) = bodies.0.get(sprite.0) else {
            continue;
        };
        if let Some(t) = hull_hit_distance(ray, transform, built.layout.hull)
            && exact.is_none_or(|(_, best)| t < best)
        {
            exact = Some((sprite.0, t));
        }
    }
    if let Some((slot, _)) = exact {
        return Some(slot);
    }

    let mut fallback: Option<(usize, f32)> = None;
    for (sprite, transform) in sprites {
        let Some(built) = bodies.0.get(sprite.0) else {
            continue;
        };
        let to = transform.translation - ray.origin;
        let along = to.dot(*ray.direction);
        if along < 0.0 {
            continue;
        }
        let radius = transform.scale.x * built.layout.hull.y * 0.5 + along * PICK_FALLBACK_TAN;
        let closest = ray.origin + *ray.direction * along;
        if transform.translation.distance_squared(closest) <= radius * radius
            && fallback.is_none_or(|(_, best)| along < best)
        {
            fallback = Some((sprite.0, along));
        }
    }
    fallback.map(|(slot, _)| slot)
}

fn pick_creature(
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    target: Res<Target>,
    bodies: Res<Bodies>,
    sprites: Query<(&BodySprite, &Transform)>,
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
    if window.size().min_element() <= 0.0 {
        return;
    }
    let Some((camera, global_transform)) = cameras.single().ok() else {
        return;
    };
    if usable(camera.physical_target_size()) != target.0
        || camera.physical_target_size() != Some(window.physical_size())
        || camera.target_scaling_factor() != Some(window.scale_factor())
    {
        return;
    }
    let Ok(ray) = camera.viewport_to_world(global_transform, click) else {
        return;
    };
    pending.0 = pick_creature_along_ray(ray, &bodies, &sprites);
}

fn steer_observer(
    game: Res<Game<Abyss>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    (target, time_real): (Res<Target>, Res<Time<Real>>),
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

    if let Some(slot) = pending_pick.0.take()
        && slot < game.world.creatures.len()
    {
        next.follow_slot(slot);
    }

    if pointer.wheel_lines != 0.0 {
        let base = if next.overview {
            next.distance
        } else {
            next.settled_eye()
                .distance(next.focus)
                .clamp(MIN_DISTANCE, MAX_DISTANCE)
        };
        next.distance =
            (base * ZOOM_PER_LINE.powf(-pointer.wheel_lines)).clamp(MIN_DISTANCE, MAX_DISTANCE);
        next.overview = false;
    }

    if pointer.right_engaged {
        let (mut eye, _) = next.seed_from_settled();
        next.follow = None;
        let look_delta = if pointer.look_motion != Vec2::ZERO {
            pointer.look_motion
        } else {
            pointer.look_cursor
        };
        if look_delta != Vec2::ZERO {
            next.yaw -= look_delta.x * LOOK_SENSITIVITY;
            next.pitch = (next.pitch - look_delta.y * LOOK_SENSITIVITY)
                .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        }
        let rotation = Quat::from_euler(EulerRot::YXZ, next.yaw, next.pitch, 0.0);
        let forward = rotation * Vec3::NEG_Z;
        let right = rotation * Vec3::X;

        if pointer.right_armed && game.gen_input.is_none() && !key_capture.gen_input_handled {
            let mut move_dir = Vec3::ZERO;
            if keys.pressed(KeyCode::KeyW) {
                move_dir += forward;
            }
            if keys.pressed(KeyCode::KeyS) {
                move_dir -= forward;
            }
            if keys.pressed(KeyCode::KeyD) {
                move_dir += right;
            }
            if keys.pressed(KeyCode::KeyA) {
                move_dir -= right;
            }
            if keys.pressed(KeyCode::KeyE) {
                move_dir += Vec3::Y;
            }
            if keys.pressed(KeyCode::KeyQ) {
                move_dir -= Vec3::Y;
            }
            if let Some(unit) = move_dir.try_normalize() {
                let boost = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                    FLY_BOOST
                } else {
                    1.0
                };
                let dt = time_real.delta_secs().min(MAX_FLY_DT);
                let before = eye;
                eye = clamp_eye(eye + unit * (FLY_SPEED * boost * dt));
                let actual = eye - before;
                if actual != Vec3::ZERO {
                    next.distance =
                        (next.distance - actual.dot(forward)).clamp(FLY_PIVOT_MIN, MAX_DISTANCE);
                }
            }
        }
        next.focus = eye + forward * next.distance;
    } else {
        if pointer.pan_delta != Vec2::ZERO
            && let Some(window) = windows.single().ok()
            && window.height() > 0.0
        {
            let (eye, settled_depth) = next.seed_from_settled();
            next.follow = None;
            let rotation = Quat::from_euler(EulerRot::YXZ, next.yaw, next.pitch, 0.0);
            let forward = rotation * Vec3::NEG_Z;
            let right = rotation * Vec3::X;
            let up = rotation * Vec3::Y;
            let fov = lens(target.0);
            let scale = 2.0 * settled_depth * (fov / 2.0).tan() / window.height();
            let delta_world = (-right * pointer.pan_delta.x + up * pointer.pan_delta.y) * scale;
            let new_eye = clamp_eye(eye + delta_world);
            next.focus = new_eye + forward * next.distance;
        }

        let orbit_delta = if pointer.orbit_motion != Vec2::ZERO {
            pointer.orbit_motion
        } else {
            pointer.orbit_cursor
        };
        if orbit_delta != Vec2::ZERO {
            next.overview = false;
            next.yaw -= orbit_delta.x * ORBIT_SENSITIVITY;
            let upper = floor_pitch_limit(next.focus.y, next.distance);
            next.pitch = (next.pitch - orbit_delta.y * ORBIT_SENSITIVITY)
                .min(upper)
                .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        }
    }

    let allow_shortcuts = game.gen_input.is_none()
        && !key_capture.gen_input_handled
        && !key_capture.suppress_fly_keys;
    let count = game.world.creatures.len();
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
                } else if let Some(&leader) = game.ranking(0).first() {
                    next.follow_slot(leader);
                }
            }
            Key::ArrowRight => cycle_follow(&mut next, &game, count, true),
            Key::Character(ch) if ch.as_str() == "]" => cycle_follow(&mut next, &game, count, true),
            Key::ArrowLeft => cycle_follow(&mut next, &game, count, false),
            Key::Character(ch) if ch.as_str() == "[" => {
                cycle_follow(&mut next, &game, count, false);
            }
            _ => {}
        }
    }

    observer.set_if_neq(next);
}

fn cycle_follow(observer: &mut Observer, game: &Game<Abyss>, count: usize, forward: bool) {
    if count == 0 {
        return;
    }
    let slot = observer.follow.map_or_else(
        || game.ranking(0).first().copied().unwrap_or(0),
        |slot| {
            if forward {
                (slot + 1) % count
            } else {
                (slot + count - 1) % count
            }
        },
    );
    observer.follow_slot(slot);
}

pub(super) fn place_camera(
    game: Res<Game<Abyss>>,
    mut observer: ResMut<Observer>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if let Some(slot) = observer.follow {
        if let Some(creature) = game.world.creatures.get(slot) {
            let focus = to_scene(creature.pos);
            if observer.focus != focus {
                observer.focus = focus;
            }
        } else {
            observer.follow = None;
        }
    }
    let pose = observer.settled_pose();
    for mut camera in &mut cameras {
        camera.set_if_neq(pose);
    }
}

fn sync_follow_hud(
    game: Res<Game<Abyss>>,
    bodies: Res<Bodies>,
    observer: Res<Observer>,
    mut huds: Query<(&mut Text, &mut Visibility), With<FollowHud>>,
) {
    let label = observer.follow.and_then(|slot| {
        let built = bodies.0.get(slot)?;
        let score = game.world.score(game.actor(0, slot));
        Some(format!(
            "Following #{slot}   score {score}   {} genes   |   Left/Right: cycle   F: release   Z: reset",
            built.plan.genes
        ))
    });
    for (mut text, mut visible) in &mut huds {
        match &label {
            Some(next) => {
                if text.0 != *next {
                    text.0 = next.clone();
                }
                visible.set_if_neq(Visibility::Inherited);
            }
            None => {
                visible.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::camera::CameraUpdateSystems;
    use bevy::input::mouse::{MouseButtonInput, MouseMotion, MouseWheel};
    use bevy::input::touch::TouchPhase;
    use bevy::render::camera::camera_system;
    use bevy::render::texture::ManualTextureViews;
    use bevy::window::{
        CursorLeft, CursorMoved, PrimaryWindow, WindowCreated, WindowFocused, WindowResized,
        WindowResolution, WindowScaleFactorChanged,
    };
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::game::default_counts;
    use crate::minds::abyss::{CONTROL_COUNT, SENSE_COUNT};
    use crate::minds::draw::space::{EYE, light_from};
    use crate::minds::draw::{Strokes, camera, systems};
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
            .insert_resource(Game::<Abyss>::start(
                &default_counts::<Abyss>(),
                WORLD_SIZE,
                1,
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

    #[test]
    fn default_overview_matches_eye_and_resets_with_z() {
        let (mut app, window, cam) = observer_app();
        let initial = *app.world().get::<Transform>(cam).unwrap();
        let expected = Transform::from_translation(EYE).looking_at(Vec3::ZERO, Vec3::Y);
        assert_eq!(initial.translation, EYE);
        assert!(initial.rotation.abs_diff_eq(expected.rotation, 1e-6));

        push_event(&mut app, cursor_event(window, Vec2::new(640.0, 360.0)));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, cursor_event(window, Vec2::new(700.0, 360.0)));
        push_event(
            &mut app,
            WindowEvent::MouseMotion(MouseMotion {
                delta: Vec2::new(60.0, 0.0),
            }),
        );
        app.update();
        let orbited = *app.world().get::<Transform>(cam).unwrap();
        assert!(!app.world().resource::<Observer>().overview);
        assert!(orbited.translation.distance(EYE) > 100.0);

        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyZ, Key::Character("z".into()), true),
        );
        app.update();
        let reset = *app.world().get::<Transform>(cam).unwrap();
        assert!(app.world().resource::<Observer>().overview);
        assert_eq!(reset.translation, EYE);
        assert!(reset.rotation.abs_diff_eq(expected.rotation, 1e-6));
    }

    #[test]
    fn bounds_hold_jointly_and_handoff_has_no_jump() {
        let samples = [
            Observer {
                focus: Vec3::new(3180.0, -300.0, 0.0),
                yaw: std::f32::consts::FRAC_PI_2,
                pitch: -0.25,
                distance: 180.0,
                follow: None,
                overview: false,
            },
            Observer {
                focus: Vec3::new(0.0, 3900.0, 0.0),
                yaw: 0.0,
                pitch: OBSERVER_MAX_PITCH,
                distance: 35.0,
                follow: None,
                overview: false,
            },
            Observer {
                focus: Vec3::new(3370.0, 0.0, 0.0),
                yaw: 0.0,
                pitch: 0.0,
                distance: 180.0,
                follow: None,
                overview: false,
            },
            Observer {
                focus: Vec3::new(0.0, -262.0, 0.0),
                yaw: 0.4,
                pitch: 45.0_f32.to_radians(),
                distance: 160.0,
                follow: Some(0),
                overview: false,
            },
        ];

        for mut obs in samples {
            let before = obs.settled_pose();
            assert!(before.translation.y >= MIN_EYE_Y - 1e-3, "{before:?}");
            assert!(before.translation.length() <= MAX_ROAM + 1e-3, "{before:?}");

            let (eye, _) = obs.seed_from_settled();
            let forward = Quat::from_euler(EulerRot::YXZ, obs.yaw, obs.pitch, 0.0) * Vec3::NEG_Z;
            obs.focus = eye + forward * obs.distance;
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

        let mut polar = Observer {
            focus: Vec3::new(3370.0, 0.0, 0.0),
            yaw: 0.0,
            pitch: 0.0,
            distance: 180.0,
            follow: None,
            overview: false,
        };
        let pose = polar.settled_pose();
        let to_focus = (polar.focus - pose.translation).normalize();
        assert!((pose.rotation * Vec3::NEG_Z).distance(to_focus) < 1e-3);
        polar.distance = 2400.0;
        let zoomed = polar.settled_pose();
        assert!(zoomed.translation.length() <= MAX_ROAM + 1e-3);
    }

    #[test]
    fn zoom_handles_line_and_pixel_units_and_pan_tracks_settled_depth() {
        let (mut app, window, _) = observer_app();
        let start_dist = app.world().resource::<Observer>().distance;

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
        let after_line = app.world().resource::<Observer>().distance;
        assert!(after_line < start_dist);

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
        let after_pixel = app.world().resource::<Observer>().distance;
        assert!((after_pixel - start_dist).abs() < 1e-2);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.focus = Vec3::new(0.0, 0.0, 3100.0);
            obs.yaw = 0.0;
            obs.pitch = 0.0;
            obs.distance = 1000.0;
            obs.overview = false;
        }
        app.update();
        let eye_before = app.world().resource::<Observer>().settled_eye();
        push_event(&mut app, cursor_event(window, Vec2::new(400.0, 360.0)));
        push_event(&mut app, button_event(window, MouseButton::Middle, true));
        push_event(&mut app, cursor_event(window, Vec2::new(410.0, 360.0)));
        app.update();
        let step1 = app.world().resource::<Observer>().settled_eye() - eye_before;
        let eye_mid = app.world().resource::<Observer>().settled_eye();

        push_event(&mut app, cursor_event(window, Vec2::new(420.0, 360.0)));
        app.update();
        let step2 = app.world().resource::<Observer>().settled_eye() - eye_mid;
        assert!((step1.x - step2.x).abs() < 1e-2, "{step1:?} vs {step2:?}");
        assert!(step1.x.abs() < 5.0, "{step1:?}");

        push_event(&mut app, button_event(window, MouseButton::Middle, false));
        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.focus = Vec3::new(0.0, 0.0, 3020.0);
            obs.yaw = 0.0;
            obs.pitch = 0.0;
            obs.distance = 180.0;
            obs.overview = false;
        }
        app.update();
        for _ in 0..10 {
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
        }
        let clamped_eye = app.world().resource::<Observer>().settled_eye();
        push_event(
            &mut app,
            WindowEvent::MouseWheel(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: 1.0,
                window,
                phase: TouchPhase::Moved,
            }),
        );
        app.update();
        let zoomed_in_eye = app.world().resource::<Observer>().settled_eye();
        assert!(zoomed_in_eye.z < clamped_eye.z - 5.0);
    }

    #[test]
    fn free_fly_moves_respects_roam_and_suppresses_hotkeys_across_focus_loss() {
        let (mut app, window, cam) = observer_app();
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
        let moved = *app.world().get::<Transform>(cam).unwrap();
        assert!(moved.translation.distance(EYE) > 10.0);
        assert!(moved.translation.z < EYE.z);

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyW, Key::Character("w".into()), false),
        );
        push_event(
            &mut app,
            WindowEvent::WindowFocused(WindowFocused {
                window,
                focused: false,
            }),
        );
        app.update();
        assert!(app.world().resource::<KeyCapture>().suppress_fly_keys);

        app.update();
        assert!(!app.world().resource::<KeyCapture>().suppress_fly_keys);

        push_event(
            &mut app,
            WindowEvent::WindowFocused(WindowFocused {
                window,
                focused: true,
            }),
        );
        app.update();
        assert!(!app.world().resource::<KeyCapture>().suppress_fly_keys);

        push_event(&mut app, button_event(window, MouseButton::Right, true));
        push_event(
            &mut app,
            WindowEvent::WindowFocused(WindowFocused {
                window,
                focused: false,
            }),
        );
        app.update();
        assert!(app.world().resource::<KeyCapture>().suppress_fly_keys);

        push_event(
            &mut app,
            WindowEvent::WindowFocused(WindowFocused {
                window,
                focused: true,
            }),
        );
        app.update();
        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.yaw = 0.0;
            obs.pitch = 0.0;
            obs.distance = 1000.0;
            obs.focus = Vec3::new(0.0, 0.0, -MAX_ROAM - 1000.0);
            obs.overview = false;
        }
        app.update();
        let before_dist = app.world().resource::<Observer>().distance;
        push_event(&mut app, button_event(window, MouseButton::Right, true));
        push_event(
            &mut app,
            key_event(window, KeyCode::KeyW, Key::Character("w".into()), true),
        );
        app.update();
        assert_eq!(app.world().resource::<Observer>().distance, before_dist);
    }

    #[test]
    fn ordered_gestures_and_exact_hull_picking_work() {
        let (mut app, window, cam) = observer_app();
        {
            let mut game = app.world_mut().resource_mut::<Game<Abyss>>();
            for (slot, creature) in game.world.creatures.iter_mut().enumerate() {
                creature.pos = Vec3::new(80.0 + (slot as f32) * 20.0, 480.0, 50.0);
                creature.yaw = 0.0;
                creature.pitch = 0.0;
            }
            game.world.creatures[7].pos = BOX / 2.0;
            game.world.creatures[7].yaw = 0.0;
            game.world.creatures[7].pitch = 0.0;
        }
        app.update();
        app.update();

        let (cam_comp, cam_global) = (
            app.world().get::<Camera>(cam).unwrap().clone(),
            *app.world().get::<GlobalTransform>(cam).unwrap(),
        );
        let center_px = cam_comp.world_to_viewport(&cam_global, Vec3::ZERO).unwrap();

        push_event(&mut app, cursor_event(window, Vec2::new(100.0, 100.0)));
        app.update();

        push_event(&mut app, cursor_event(window, center_px));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, Some(7));

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyZ, Key::Character("z".into()), true),
        );
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);

        push_event(&mut app, cursor_event(window, center_px));
        app.update();
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(
            &mut app,
            cursor_event(window, center_px + Vec2::new(10.0, 0.0)),
        );
        push_event(
            &mut app,
            cursor_event(window, center_px + Vec2::new(2.0, 0.0)),
        );
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);
        assert!(!app.world().resource::<Observer>().overview);

        let hull = Vec2::new(16.0, 44.0);
        let body = Transform::IDENTITY;
        let tail_point = Vec3::new(0.0, 7.5 * 0.5, 17.0);
        let tail_ray = Ray3d::new(tail_point + Vec3::X * 50.0, Dir3::NEG_X);
        assert!(hull_hit_distance(tail_ray, &body, hull).is_some());

        let beside_waist = Ray3d::new(Vec3::new(7.5, 0.0, 50.0), Dir3::NEG_Z);
        assert!(hull_hit_distance(beside_waist, &body, hull).is_none());

        let surface_start = Ray3d::new(Vec3::new(0.0, 0.0, -22.0), Dir3::Z);
        let t_surface = hull_hit_distance(surface_start, &body, hull).unwrap();
        assert!(t_surface.abs() < 1e-4, "{t_surface}");

        let inside_start = Ray3d::new(Vec3::ZERO, Dir3::Z);
        let t_exit = hull_hit_distance(inside_start, &body, hull).unwrap();
        assert!((t_exit - 22.0).abs() < 1e-3, "{t_exit}");
    }

    #[test]
    fn follow_tracks_cycles_respects_adopt_and_updates_live_fog() {
        let (mut app, window, _) = observer_app();
        {
            let mut game = app.world_mut().resource_mut::<Game<Abyss>>();
            for c in &mut game.world.creatures {
                c.caught = 1;
            }
            game.world.creatures[3].caught = 0;
            game.world.creatures[3].pos = Vec3::new(120.0, 8.0, 40.0);
        }
        app.update();

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyF, Key::Character("f".into()), true),
        );
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, Some(3));
        assert!(app.world().resource::<Observer>().distance <= FOLLOW_DISTANCE);

        let mut hud_q = app
            .world_mut()
            .query_filtered::<(&Text, &Visibility), With<FollowHud>>();
        let (hud_text, hud_vis) = hud_q.single(app.world()).unwrap();
        assert_eq!(*hud_vis, Visibility::Inherited);
        assert!(hud_text.0.contains("#3"), "{}", hud_text.0);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pitch = 40.0_f32.to_radians();
        }
        app.update();
        assert!(app.world().resource::<Observer>().settled_eye().y >= MIN_EYE_Y - 1e-3);
        assert!((app.world().resource::<Observer>().pitch - 40.0_f32.to_radians()).abs() < 1e-4);

        push_event(
            &mut app,
            key_event(window, KeyCode::ArrowRight, Key::ArrowRight, true),
        );
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, Some(4));

        push_event(
            &mut app,
            key_event(window, KeyCode::ArrowLeft, Key::ArrowLeft, true),
        );
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, Some(3));

        let same_size =
            Population::with_seed(default_counts::<Abyss>()[0], SENSE_COUNT, CONTROL_COUNT, 99);
        app.world_mut()
            .resource_mut::<Game<Abyss>>()
            .adopt(vec![same_size])
            .unwrap();
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);

        *app.world_mut().resource_mut::<Observer>() = Observer::default();
        let far_pos = Vec3::new(40.0, 270.0, 20.0);
        {
            let mut game = app.world_mut().resource_mut::<Game<Abyss>>();
            game.world.tick = 10;
            game.world.creatures[0].pos = far_pos;
            (game.world.creatures[0].yaw, game.world.creatures[0].pitch) = (0.0, 0.0);
        }
        app.update();
        let dim_color = app.world().resource::<Strokes>().0[0].color;
        let expected_dim = light_from(EYE, to_scene(far_pos));
        assert!(expected_dim < 0.8);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.follow_slot(0);
        }
        app.update();
        let close_color = app.world().resource::<Strokes>().0[0].color;
        assert!(close_color.blue > dim_color.blue * 1.2);
    }

    #[test]
    fn middle_pan_and_cursor_left_cancel_pending_click() {
        let (mut app, window, cam) = observer_app();
        {
            let mut game = app.world_mut().resource_mut::<Game<Abyss>>();
            game.world.creatures[0].pos = BOX / 2.0;
        }
        app.update();
        app.update();
        let (cam_comp, cam_global) = (
            app.world().get::<Camera>(cam).unwrap().clone(),
            *app.world().get::<GlobalTransform>(cam).unwrap(),
        );
        let center_px = cam_comp.world_to_viewport(&cam_global, Vec3::ZERO).unwrap();

        push_event(&mut app, cursor_event(window, center_px));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(&mut app, WindowEvent::CursorLeft(CursorLeft { window }));
        push_event(&mut app, cursor_event(window, center_px));
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);

        push_event(&mut app, cursor_event(window, center_px));
        push_event(&mut app, button_event(window, MouseButton::Middle, true));
        push_event(&mut app, button_event(window, MouseButton::Left, true));
        push_event(
            &mut app,
            cursor_event(window, center_px + Vec2::new(20.0, 0.0)),
        );
        push_event(&mut app, button_event(window, MouseButton::Left, false));
        push_event(&mut app, button_event(window, MouseButton::Middle, false));
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);
    }
}
