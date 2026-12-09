use bevy::input::ButtonState;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowEvent};

use crate::app::{AppKeys, KeyCapture};

pub const OBSERVER_MAX_PITCH: f32 = 85.0_f32.to_radians();
const CLICK_DRAG_THRESHOLD: f32 = 5.0;
const HUD_FONT_SIZE: f32 = 12.0;

#[derive(Clone, Copy, Debug)]
pub struct ObserverConfig {
    pub eye: Vec3,
    pub aim: Vec3,
    pub floor_y: fn(Vec2) -> f32,
    pub min_floor_y: f32,
    pub max_roam: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub fly_pivot_min: f32,
    pub orbit_sensitivity: f32,
    pub look_sensitivity: f32,
    pub zoom_per_line: f32,
    pub fly_speed: f32,
    pub fly_boost: f32,
    pub max_fly_dt: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ObserverPose {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub overview: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct PointerOutcome {
    pub release_follow: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PointerSteerContext {
    pub gen_input_active: bool,
    pub window_height: Option<f32>,
    pub fov: f32,
    pub dt: f32,
}

impl ObserverPose {
    pub fn from_config(cfg: &ObserverConfig) -> Self {
        let delta = cfg.aim - cfg.eye;
        let horiz = delta.xz().length();
        let yaw = if delta.x == 0.0 && delta.z <= 0.0 {
            0.0
        } else {
            (-delta.x).atan2(-delta.z)
        };
        Self {
            focus: cfg.aim,
            yaw,
            pitch: delta.y.atan2(horiz),
            distance: delta.length(),
            overview: true,
        }
    }

    fn orbit_floor_y(&self, cfg: &ObserverConfig) -> f32 {
        let (sy, cy) = self.yaw.sin_cos();
        let horiz_eye = self.focus.xz() + Vec2::new(sy, cy) * self.distance;
        (cfg.floor_y)(horiz_eye)
    }

    pub fn settled_pose(&self, cfg: &ObserverConfig) -> Transform {
        if self.overview {
            return Transform::from_translation(cfg.eye).looking_at(cfg.aim, Vec3::Y);
        }
        let upper = floor_pitch_limit(self.focus.y, self.distance, self.orbit_floor_y(cfg));
        let shown_pitch = self
            .pitch
            .min(upper)
            .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, shown_pitch, 0.0);
        let forward = rotation * Vec3::NEG_Z;
        let mut eye = self.focus - forward * self.distance;
        let mut off_ray = false;

        if eye.length() > cfg.max_roam {
            if self.focus.length() < cfg.max_roam {
                let b = -self.focus.dot(forward);
                let c = self.focus.length_squared() - cfg.max_roam * cfg.max_roam;
                let disc = (b * b - c).max(0.0);
                let t = (-b + disc.sqrt()).max(0.0);
                eye = self.focus - forward * t;
            } else {
                eye = eye.clamp_length_max(cfg.max_roam);
                off_ray = true;
            }
        }

        let clamped = clamp_eye(cfg, eye);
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

    pub fn settled_eye(&self, cfg: &ObserverConfig) -> Vec3 {
        self.settled_pose(cfg).translation
    }

    pub fn seed_from_settled(&mut self, cfg: &ObserverConfig) -> (Vec3, f32) {
        let settled = self.settled_pose(cfg);
        let (shown_yaw, shown_pitch, _) = settled.rotation.to_euler(EulerRot::YXZ);
        let settled_depth = settled
            .translation
            .distance(self.focus)
            .clamp(cfg.min_distance, cfg.max_distance);
        self.yaw = shown_yaw;
        self.pitch = shown_pitch.clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
        self.distance = settled_depth;
        self.overview = false;
        (settled.translation, settled_depth)
    }

    pub fn steer_pointer(
        &mut self,
        cfg: &ObserverConfig,
        pointer: &PointerState,
        keys: &ButtonInput<KeyCode>,
        ctx: PointerSteerContext,
    ) -> PointerOutcome {
        let mut outcome = PointerOutcome::default();

        if pointer.wheel_lines != 0.0 {
            let base = if self.overview {
                self.distance
            } else {
                let (_, settled_depth) = self.seed_from_settled(cfg);
                settled_depth
            };
            self.distance = (base * cfg.zoom_per_line.powf(-pointer.wheel_lines))
                .clamp(cfg.min_distance, cfg.max_distance);
            self.overview = false;
        }

        if pointer.right_engaged {
            let (mut eye, _) = self.seed_from_settled(cfg);
            outcome.release_follow = true;
            let look_delta = if pointer.look_motion != Vec2::ZERO {
                pointer.look_motion
            } else {
                pointer.look_cursor
            };
            if look_delta != Vec2::ZERO {
                self.yaw -= look_delta.x * cfg.look_sensitivity;
                self.pitch = (self.pitch - look_delta.y * cfg.look_sensitivity)
                    .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
            }
            let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
            let forward = rotation * Vec3::NEG_Z;
            let right = rotation * Vec3::X;

            if pointer.right_armed && !ctx.gen_input_active {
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
                        cfg.fly_boost
                    } else {
                        1.0
                    };
                    let step_dt = ctx.dt.min(cfg.max_fly_dt);
                    let before = eye;
                    eye = clamp_eye(cfg, eye + unit * (cfg.fly_speed * boost * step_dt));
                    let actual = eye - before;
                    if actual != Vec3::ZERO {
                        self.distance = (self.distance - actual.dot(forward))
                            .clamp(cfg.fly_pivot_min, cfg.max_distance);
                    }
                }
            }
            self.focus = eye + forward * self.distance;
        } else {
            if pointer.pan_delta != Vec2::ZERO
                && let Some(height) = ctx.window_height
                && height > 0.0
            {
                let (eye, settled_depth) = self.seed_from_settled(cfg);
                outcome.release_follow = true;
                let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, 0.0);
                let forward = rotation * Vec3::NEG_Z;
                let right = rotation * Vec3::X;
                let up = rotation * Vec3::Y;
                let scale = 2.0 * settled_depth * (ctx.fov / 2.0).tan() / height;
                let delta_world = (-right * pointer.pan_delta.x + up * pointer.pan_delta.y) * scale;
                let new_eye = clamp_eye(cfg, eye + delta_world);
                self.focus = new_eye + forward * self.distance;
            }

            let orbit_delta = if pointer.orbit_motion != Vec2::ZERO {
                pointer.orbit_motion
            } else {
                pointer.orbit_cursor
            };
            if orbit_delta != Vec2::ZERO {
                self.overview = false;
                self.yaw -= orbit_delta.x * cfg.orbit_sensitivity;
                let upper = floor_pitch_limit(self.focus.y, self.distance, self.orbit_floor_y(cfg));
                self.pitch = (self.pitch - orbit_delta.y * cfg.orbit_sensitivity)
                    .min(upper)
                    .clamp(-OBSERVER_MAX_PITCH, OBSERVER_MAX_PITCH);
            }
        }

        outcome
    }
}

pub fn floor_pitch_limit(focus_y: f32, distance: f32, min_floor_y: f32) -> f32 {
    ((focus_y - min_floor_y) / distance.max(1e-3))
        .clamp(-1.0, 1.0)
        .asin()
}

pub fn clamp_eye(cfg: &ObserverConfig, mut eye: Vec3) -> Vec3 {
    if eye.y < cfg.min_floor_y {
        eye.y = cfg.min_floor_y;
    }
    if eye.length() > cfg.max_roam {
        if eye.y.abs() >= cfg.max_roam {
            eye = Vec3::new(0.0, eye.y.clamp(cfg.min_floor_y, cfg.max_roam), 0.0);
        } else {
            let max_horiz = (cfg.max_roam * cfg.max_roam - eye.y * eye.y)
                .max(0.0)
                .sqrt();
            let horiz = Vec2::new(eye.x, eye.z).clamp_length_max(max_horiz);
            eye.x = horiz.x;
            eye.z = horiz.y;
        }
    }
    let local_floor = (cfg.floor_y)(eye.xz());
    if eye.y < local_floor {
        eye.y = local_floor;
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
pub struct PointerState {
    focused: Option<bool>,
    cursor: Option<Vec2>,
    shift_left: bool,
    shift_right: bool,
    pub right_armed: bool,
    middle_armed: bool,
    left: LeftGesture,
    pub right_active_this_frame: bool,
    pub right_engaged: bool,
    pub orbit_motion: Vec2,
    pub orbit_cursor: Vec2,
    pub look_motion: Vec2,
    pub look_cursor: Vec2,
    pub pan_delta: Vec2,
    pub wheel_lines: f32,
    pub click: Option<Vec2>,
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

#[derive(Component)]
pub struct FollowHud;

pub fn input_plugin(app: &mut App) {
    app.init_resource::<KeyCapture>()
        .init_resource::<PointerState>()
        .add_systems(Startup, spawn_follow_hud)
        .add_systems(
            PreUpdate,
            capture_input
                .after(bevy::input::InputSystems)
                .before(AppKeys),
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

pub fn sync_follow_hud_text(
    label: Option<String>,
    huds: &mut Query<(&mut Text, &mut Visibility), With<FollowHud>>,
) {
    for (mut text, mut visible) in huds {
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

pub fn click_ray(
    click: Vec2,
    window: &Window,
    camera: &Camera,
    global_transform: &GlobalTransform,
    expected_target: Option<Option<UVec2>>,
) -> Option<Ray3d> {
    if window.size().min_element() <= 0.0 {
        return None;
    }
    if let Some(expected) = expected_target {
        let usable = camera
            .physical_target_size()
            .filter(|size| size.x > 0 && size.y > 0);
        if usable != expected {
            return None;
        }
    }
    if camera.physical_target_size() != Some(window.physical_size())
        || camera.target_scaling_factor() != Some(window.scale_factor())
    {
        return None;
    }
    camera.viewport_to_world(global_transform, click).ok()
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
