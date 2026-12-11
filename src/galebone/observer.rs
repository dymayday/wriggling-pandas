use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::input::keyboard::KeyCode;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::app::{AppKeys, KeyCapture, Simulation};
use crate::game::Game;
use crate::galebone::scene::{
    default_observer_config, FIELD_OF_VIEW, OCEAN_FLOOR_Y, Observer, SkyDome,
};
use crate::galebone::storm::{crown_world_pos, sea_stack_pose, StormArena, DEFAULT_TOWERS};
use crate::observer::{
    click_ray, input_plugin, sync_follow_hud_text, FollowHud, ObserverConfig, ObserverPose,
    PointerState, PointerSteerContext,
};
use crate::world::World;

pub fn galebone_floor_y(xz: Vec2) -> f32 {
    let mut floor = OCEAN_FLOOR_Y;
    for slot in 0..DEFAULT_TOWERS {
        let stack = sea_stack_pose(slot);
        let dist = xz.distance(stack.pos);
        let inner = stack.rock_radius + 6.0;
        let outer = stack.rock_radius + 16.0;
        if dist < outer {
            let t = ((dist - inner) / (outer - inner)).clamp(0.0, 1.0);
            let blend = t * t * (3.0 - 2.0 * t);
            let rise = (stack.plinth_y + 4.0 - OCEAN_FLOOR_Y).max(0.0);
            floor = floor.max(OCEAN_FLOOR_Y + rise * (1.0 - blend));
        }
    }
    floor
}

pub fn observer_config() -> ObserverConfig {
    default_observer_config(galebone_floor_y)
}

#[derive(Resource, Default)]
struct PendingPick(Option<usize>);

#[derive(Resource, Default)]
struct LastAdopted(u64);

pub fn plugin(app: &mut App) {
    input_plugin(app);
    app.init_resource::<Observer>();
    app.init_resource::<PendingPick>();
    app.init_resource::<LastAdopted>();
    app.add_systems(
        PreUpdate,
        capture_escape_unfollow
            .after(InputSystems)
            .before(AppKeys),
    );
    app.add_systems(
        Update,
        (
            pick_tower.before(Simulation),
            steer_observer
                .after(Simulation)
                .after(pick_tower)
                .before(place_camera),
            place_camera,
            sync_follow_hud.after(place_camera),
        ),
    );
}

fn capture_escape_unfollow(
    game: Res<Game<StormArena>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    pointer: Res<PointerState>,
    mut observer: ResMut<Observer>,
    mut key_capture: ResMut<KeyCapture>,
) {
    let right_held =
        pointer.right_armed || buttons.is_some_and(|b| b.pressed(MouseButton::Right));
    if keys.just_pressed(KeyCode::Escape)
        && game.gen_input.is_none()
        && game.fast_forward.is_none()
        && observer.follow.is_some()
        && !right_held
    {
        observer.follow = None;
        key_capture.consume_escape = true;
    } else {
        key_capture.consume_escape = false;
    }
}

fn pick_tower(
    mut pending: ResMut<PendingPick>,
    pointer: Res<PointerState>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    game: Res<Game<StormArena>>,
) {
    let Some(click) = pointer.click else {
        return;
    };
    let (Ok(window), Ok((camera, global_transform))) =
        (windows.single(), cameras.single())
    else {
        return;
    };
    let Some(ray) = click_ray(click, window, camera, global_transform, None) else {
        return;
    };
    let mut best: Option<(f32, usize)> = None;
    for (idx, tower) in game.world.towers.iter().enumerate() {
        let stack = game
            .world
            .stacks
            .get(idx)
            .copied()
            .unwrap_or_else(|| sea_stack_pose(idx));
        let a = Vec3::new(stack.pos.x, stack.plinth_y, stack.pos.y);
        let b = crown_world_pos(stack, tower);
        let radius = tower.blueprint.base_radius.max(6.0) * 1.45;
        if let Some(t) = ray_capsule_hit(&ray, a, b, radius)
            && best.is_none_or(|(best_t, _)| t < best_t)
        {
            best = Some((t, idx));
        }
    }
    if let Some((_, idx)) = best {
        pending.0 = Some(idx);
    }
}

fn ray_capsule_hit(ray: &Ray3d, a: Vec3, b: Vec3, radius: f32) -> Option<f32> {
    let d = ray.direction;
    let u = b - a;
    let w = ray.origin - a;
    let aa = d.dot(*d);
    if aa <= 1e-12 {
        return None;
    }
    let bb = d.dot(u);
    let cc = u.dot(u);
    let dd = d.dot(w);
    let ee = u.dot(w);
    let denom = aa * cc - bb * bb;
    let s = if denom.abs() < 1e-6 {
        0.0
    } else {
        ((aa * ee - bb * dd) / denom).clamp(0.0, 1.0)
    };
    let t = (s * bb - dd) / aa;
    if t < 0.0 {
        return None;
    }
    let offset = ray.origin + d * t - (a + u * s);
    (offset.length_squared() <= radius * radius).then_some(t)
}

#[derive(SystemParam)]
struct ObserverInputs<'w, 's> {
    pointer: Res<'w, PointerState>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    key_capture: ResMut<'w, KeyCapture>,
    last_adopted: ResMut<'w, LastAdopted>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    time: Res<'w, Time>,
}

fn steer_observer(
    mut observer: ResMut<Observer>,
    mut pending: ResMut<PendingPick>,
    mut inputs: ObserverInputs,
    game: Res<Game<StormArena>>,
) {
    let cfg = observer_config();
    let count = game.world.towers.len();
    if inputs.last_adopted.0 != game.adopted {
        inputs.last_adopted.0 = game.adopted;
        pending.0 = None;
        observer.follow = None;
    }
    observer.follow = clamp_follow(observer.follow, count);
    if game.gen_input.is_none()
        && !inputs.key_capture.gen_input_handled
        && !inputs.key_capture.suppress_fly_keys
        && !inputs.pointer.right_armed
    {
        for key in [
            KeyCode::KeyZ,
            KeyCode::KeyF,
            KeyCode::BracketRight,
            KeyCode::BracketLeft,
        ] {
            if inputs.keys.just_pressed(key) {
                let order = if key == KeyCode::KeyF {
                    let top = game.top(0, 3);
                    if top.is_empty() {
                        (0..count).collect::<Vec<_>>()
                    } else {
                        top
                    }
                } else {
                    Vec::new()
                };
                follow_key_transition(&mut observer, key, &order, count);
            }
        }
    }
    if let Some(idx) = pending.0.take()
        && idx < count
    {
        observer.follow = Some(idx);
        observer.pose.overview = false;
        observer.pose.distance = observer.pose.distance.min(120.0);
    }
    let outcome = observer.pose.steer_pointer(
        &cfg,
        &inputs.pointer,
        &inputs.keys,
        PointerSteerContext {
            gen_input_active: game.gen_input.is_some(),
            window_height: inputs.windows.single().ok().map(|w| w.height()),
            fov: FIELD_OF_VIEW,
            dt: inputs.time.delta_secs(),
        },
    );
    if outcome.release_follow {
        observer.follow = None;
    }
    if let Some(actor) = observer.follow
        && actor < count
    {
        let stack = game
            .world
            .stacks
            .get(actor)
            .copied()
            .unwrap_or_else(|| sea_stack_pose(actor));
        let base = Vec3::new(stack.pos.x, stack.plinth_y, stack.pos.y);
        let crown = crown_world_pos(stack, &game.world.towers[actor]);
        observer.pose.focus = base.lerp(crown, 0.55);
    }
}

fn follow_key_transition(
    observer: &mut Observer,
    key: KeyCode,
    order: &[usize],
    count: usize,
) {
    match key {
        KeyCode::KeyZ => {
            observer.pose = ObserverPose::from_config(&observer_config());
            observer.follow = None;
        }
        KeyCode::KeyF if count > 0 => {
            observer.follow = Some(follow_cycle(order, observer.follow));
            observer.pose.overview = false;
            observer.pose.distance = observer.pose.distance.min(120.0);
        }
        KeyCode::BracketRight if count > 0 => {
            observer.follow = Some(follow_step(observer.follow, count, 1));
            observer.pose.overview = false;
            observer.pose.distance = observer.pose.distance.min(120.0);
        }
        KeyCode::BracketLeft if count > 0 => {
            observer.follow = Some(follow_step(observer.follow, count, -1));
            observer.pose.overview = false;
            observer.pose.distance = observer.pose.distance.min(120.0);
        }
        _ => {}
    }
}

fn follow_cycle(order: &[usize], current: Option<usize>) -> usize {
    match current.and_then(|cur| order.iter().position(|&a| a == cur)) {
        Some(i) => order[(i + 1) % order.len()],
        None => order[0],
    }
}

fn follow_step(follow: Option<usize>, count: usize, delta: i64) -> usize {
    match follow {
        Some(cur) => (cur as i64 + delta).rem_euclid(count as i64) as usize,
        None => {
            if delta > 0 {
                0
            } else {
                count.saturating_sub(1)
            }
        }
    }
}

fn clamp_follow(follow: Option<usize>, count: usize) -> Option<usize> {
    follow.filter(|&a| a < count)
}

fn place_camera(
    observer: Res<Observer>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
    mut domes: Query<&mut Transform, (With<SkyDome>, Without<Camera3d>)>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    if windows.single().is_err() {
        return;
    }
    let pose = observer.pose.settled_pose(&observer_config());
    for mut transform in cameras.iter_mut() {
        *transform = pose;
    }
    for mut transform in domes.iter_mut() {
        transform.translation = pose.translation;
    }
}

fn sync_follow_hud(
    observer: Res<Observer>,
    game: Res<Game<StormArena>>,
    mut huds: Query<(&mut Text, &mut Visibility), With<FollowHud>>,
) {
    let label = observer
        .follow
        .filter(|&a| a < game.world.towers.len())
        .map(|actor| {
            let rank = game
                .ranking(0)
                .iter()
                .position(|&a| a == actor)
                .map_or(0, |p| p + 1);
            let tower = &game.world.towers[actor];
            format!(
                "Following Spire #{} · Rank #{} · {}/{}T · {} pts",
                actor + 1,
                rank,
                tower.intact_tiers,
                tower.blueprint.tiers.len(),
                game.world.score(actor)
            )
        });
    sync_follow_hud_text(label, &mut huds);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(observer: &mut Observer, key: KeyCode) {
        follow_key_transition(observer, key, &[2, 0, 1], 5);
    }

    #[test]
    fn floor_y_ocean_vs_sea_stack_plinth() {
        let ocean = galebone_floor_y(Vec2::new(1.0e4, 1.0e4));
        assert_eq!(ocean, OCEAN_FLOOR_Y);
        let stack = sea_stack_pose(0);
        let center = galebone_floor_y(stack.pos);
        let expected = OCEAN_FLOOR_Y + (stack.plinth_y + 4.0 - OCEAN_FLOOR_Y);
        assert!((center - expected).abs() < 1.0e-4);
        let mid = stack.pos + Vec2::Y * ((stack.rock_radius + 6.0 + stack.rock_radius + 16.0) * 0.5);
        let blended = galebone_floor_y(mid);
        assert!(blended > OCEAN_FLOOR_Y);
        assert!(blended < center);
    }

    #[test]
    fn follow_key_transitions() {
        let mut observer = Observer::default();
        observer.pose.distance = 400.0;
        observer.pose.overview = true;
        press(&mut observer, KeyCode::KeyF);
        assert_eq!(observer.follow, Some(2));
        assert!(!observer.pose.overview);
        assert!((observer.pose.distance - 120.0).abs() < 1e-4);
        press(&mut observer, KeyCode::BracketRight);
        assert_eq!(observer.follow, Some(3));
        press(&mut observer, KeyCode::BracketLeft);
        assert_eq!(observer.follow, Some(2));
        press(&mut observer, KeyCode::KeyF);
        assert_eq!(observer.follow, Some(0));
        press(&mut observer, KeyCode::KeyF);
        assert_eq!(observer.follow, Some(1));
        press(&mut observer, KeyCode::KeyF);
        assert_eq!(observer.follow, Some(2));
        observer.follow = Some(1);
        press(&mut observer, KeyCode::KeyZ);
        assert_eq!(observer.follow, None);
        let reset = ObserverPose::from_config(&observer_config());
        assert!((observer.pose.distance - reset.distance).abs() < 1e-4);
        assert!(observer.pose.focus.distance(reset.focus) < 1e-4);
        assert!((observer.pose.yaw - reset.yaw).abs() < 1e-4);
        assert!((observer.pose.pitch - reset.pitch).abs() < 1e-4);
        assert_eq!(observer.pose.overview, reset.overview);
    }

    #[test]
    fn escape_in_pre_update_unfollows_and_resets_consume_flag() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Game::<StormArena>::start(&[4], Vec2::splat(100.0), 0));
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<PointerState>();
        app.init_resource::<KeyCapture>();
        app.insert_resource(Observer {
            follow: Some(2),
            ..Observer::default()
        });
        app.add_systems(PreUpdate, capture_escape_unfollow);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.world_mut()
            .resource_mut::<Game<StormArena>>()
            .fast_forward = Some(10);
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, Some(2));
        assert!(!app.world().resource::<KeyCapture>().consume_escape);

        app.world_mut()
            .resource_mut::<Game<StormArena>>()
            .fast_forward = None;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        assert_eq!(app.world().resource::<Observer>().follow, None);
        assert!(app.world().resource::<KeyCapture>().consume_escape);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        assert!(!app.world().resource::<KeyCapture>().consume_escape);
    }

    #[test]
    fn clicking_pending_pick_exits_overview_and_clamps_distance() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Game::<StormArena>::start(&[4], Vec2::splat(100.0), 0));
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<PointerState>();
        app.init_resource::<KeyCapture>();
        app.init_resource::<LastAdopted>();
        let mut observer = Observer::default();
        observer.pose.overview = true;
        observer.pose.distance = 300.0;
        app.insert_resource(observer);
        app.insert_resource(PendingPick(Some(1)));
        app.add_systems(Update, steer_observer);
        app.update();
        let obs = app.world().resource::<Observer>();
        assert_eq!(obs.follow, Some(1));
        assert!(!obs.pose.overview);
        assert!(obs.pose.distance <= 120.0);
    }

    #[test]
    fn shrink_clears_out_of_range_follow() {
        assert_eq!(clamp_follow(Some(2), 3), Some(2));
        assert_eq!(clamp_follow(Some(3), 3), None);
        assert_eq!(clamp_follow(None, 3), None);
        let mut observer = Observer::default();
        observer.follow = Some(DEFAULT_TOWERS + 5);
        observer.follow = clamp_follow(observer.follow, DEFAULT_TOWERS);
        assert_eq!(observer.follow, None);
    }
}