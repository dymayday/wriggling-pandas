use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::layout::{HULL_FACES, hull_face};
use super::space::{EYE, MAX_ROAM, lens, to_scene};
use super::{Bodies, BodySprite, Target, fit_lens, read_plans, watch_target};
use crate::app::{KeyCapture, Simulation};
use crate::game::Game;
use crate::minds::abyss::{Abyss, BOX};
use crate::observer::{
    FollowHud, ObserverConfig, ObserverPose, PointerState, PointerSteerContext, click_ray,
    input_plugin, sync_follow_hud_text,
};
use crate::world::World as _;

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
const PICK_FALLBACK_TAN: f32 = 0.008;

fn minds_floor_y(_: Vec2) -> f32 {
    MIN_EYE_Y
}

const MINDS_CONFIG: ObserverConfig = ObserverConfig {
    eye: EYE,
    aim: Vec3::ZERO,
    floor_y: minds_floor_y,
    min_floor_y: MIN_EYE_Y,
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

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub(super) struct Observer {
    pub(super) pose: ObserverPose,
    pub(super) follow: Option<usize>,
}

impl Default for Observer {
    fn default() -> Self {
        Self {
            pose: ObserverPose::from_config(&MINDS_CONFIG),
            follow: None,
        }
    }
}

impl Observer {
    fn settled_pose(&self) -> Transform {
        self.pose.settled_pose(&MINDS_CONFIG)
    }

    pub(super) fn settled_eye(&self) -> Vec3 {
        self.pose.settled_eye(&MINDS_CONFIG)
    }

    fn follow_slot(&mut self, slot: usize) {
        self.follow = Some(slot);
        self.pose.distance = self.pose.distance.min(FOLLOW_DISTANCE);
        self.pose.overview = false;
    }
}

#[derive(Resource, Default)]
struct PendingPick(Option<usize>);

pub(super) fn plugin(app: &mut App) {
    input_plugin(app);
    app.init_resource::<PendingPick>().add_systems(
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
    let Some((camera, global_transform)) = cameras.single().ok() else {
        return;
    };
    let Some(ray) = click_ray(click, window, camera, global_transform, Some(target.0)) else {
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

    let gen_input_active = game.gen_input.is_some() || key_capture.gen_input_handled;
    let outcome = next.pose.steer_pointer(
        &MINDS_CONFIG,
        &pointer,
        &keys,
        PointerSteerContext {
            gen_input_active,
            window_height: windows.single().ok().map(Window::height),
            fov: lens(target.0),
            dt: time_real.delta_secs(),
        },
    );
    if outcome.release_follow {
        next.follow = None;
    }

    let allow_shortcuts = !gen_input_active && !key_capture.suppress_fly_keys;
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
    use crate::minds::abyss::{CONTROL_COUNT, SENSE_COUNT};
    use crate::minds::draw::space::{EYE, light_from};
    use crate::minds::draw::{Strokes, camera, systems};
    use crate::observer::OBSERVER_MAX_PITCH;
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
        assert!(!app.world().resource::<Observer>().pose.overview);
        assert!(orbited.translation.distance(EYE) > 100.0);

        push_event(&mut app, button_event(window, MouseButton::Left, false));
        app.update();

        push_event(
            &mut app,
            key_event(window, KeyCode::KeyZ, Key::Character("z".into()), true),
        );
        app.update();
        let reset = *app.world().get::<Transform>(cam).unwrap();
        assert!(app.world().resource::<Observer>().pose.overview);
        assert_eq!(reset.translation, EYE);
        assert!(reset.rotation.abs_diff_eq(expected.rotation, 1e-6));
    }

    #[test]
    fn bounds_hold_jointly_and_handoff_has_no_jump() {
        let samples = [
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(3180.0, -300.0, 0.0),
                    yaw: std::f32::consts::FRAC_PI_2,
                    pitch: -0.25,
                    distance: 180.0,
                    overview: false,
                },
                follow: None,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(0.0, 3900.0, 0.0),
                    yaw: 0.0,
                    pitch: OBSERVER_MAX_PITCH,
                    distance: 35.0,
                    overview: false,
                },
                follow: None,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(3370.0, 0.0, 0.0),
                    yaw: 0.0,
                    pitch: 0.0,
                    distance: 180.0,
                    overview: false,
                },
                follow: None,
            },
            Observer {
                pose: ObserverPose {
                    focus: Vec3::new(0.0, -262.0, 0.0),
                    yaw: 0.4,
                    pitch: 45.0_f32.to_radians(),
                    distance: 160.0,
                    overview: false,
                },
                follow: Some(0),
            },
        ];

        for mut obs in samples {
            let before = obs.settled_pose();
            assert!(before.translation.y >= MIN_EYE_Y - 1e-3, "{before:?}");
            assert!(before.translation.length() <= MAX_ROAM + 1e-3, "{before:?}");

            let (eye, _) = obs.pose.seed_from_settled(&MINDS_CONFIG);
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

        let mut polar = Observer {
            pose: ObserverPose {
                focus: Vec3::new(3370.0, 0.0, 0.0),
                yaw: 0.0,
                pitch: 0.0,
                distance: 180.0,
                overview: false,
            },
            follow: None,
        };
        let pose = polar.settled_pose();
        let to_focus = (polar.pose.focus - pose.translation).normalize();
        assert!((pose.rotation * Vec3::NEG_Z).distance(to_focus) < 1e-3);
        polar.pose.distance = 2400.0;
        let zoomed = polar.settled_pose();
        assert!(zoomed.translation.length() <= MAX_ROAM + 1e-3);
    }

    #[test]
    fn zoom_handles_line_and_pixel_units_and_pan_tracks_settled_depth() {
        let (mut app, window, _) = observer_app();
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
        let after_line = app.world().resource::<Observer>().pose.distance;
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
        let after_pixel = app.world().resource::<Observer>().pose.distance;
        assert!((after_pixel - start_dist).abs() < 1e-2);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pose.focus = Vec3::new(0.0, 0.0, 3100.0);
            obs.pose.yaw = 0.0;
            obs.pose.pitch = 0.0;
            obs.pose.distance = 1000.0;
            obs.pose.overview = false;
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
            obs.pose.focus = Vec3::new(0.0, 0.0, 3020.0);
            obs.pose.yaw = 0.0;
            obs.pose.pitch = 0.0;
            obs.pose.distance = 180.0;
            obs.pose.overview = false;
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
            obs.pose.yaw = 0.0;
            obs.pose.pitch = 0.0;
            obs.pose.distance = 1000.0;
            obs.pose.focus = Vec3::new(0.0, 0.0, -MAX_ROAM - 1000.0);
            obs.pose.overview = false;
        }
        app.update();
        let before_dist = app.world().resource::<Observer>().pose.distance;
        push_event(&mut app, button_event(window, MouseButton::Right, true));
        push_event(
            &mut app,
            key_event(window, KeyCode::KeyW, Key::Character("w".into()), true),
        );
        app.update();
        assert_eq!(
            app.world().resource::<Observer>().pose.distance,
            before_dist
        );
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
        assert!(!app.world().resource::<Observer>().pose.overview);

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
        assert!(app.world().resource::<Observer>().pose.distance <= FOLLOW_DISTANCE);

        let mut hud_q = app
            .world_mut()
            .query_filtered::<(&Text, &Visibility), With<FollowHud>>();
        let (hud_text, hud_vis) = hud_q.single(app.world()).unwrap();
        assert_eq!(*hud_vis, Visibility::Inherited);
        assert!(hud_text.0.contains("#3"), "{}", hud_text.0);

        {
            let mut obs = app.world_mut().resource_mut::<Observer>();
            obs.pose.pitch = 40.0_f32.to_radians();
        }
        app.update();
        assert!(app.world().resource::<Observer>().settled_eye().y >= MIN_EYE_Y - 1e-3);
        assert!(
            (app.world().resource::<Observer>().pose.pitch - 40.0_f32.to_radians()).abs() < 1e-4
        );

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
