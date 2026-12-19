use super::*;
use crate::play::Phase;
use bevy::{
    audio::Decodable,
    camera::RenderTarget,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    render::{
        render_resource::{TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use knotball::{ARENAS, HEATS, court::BUZZER};
use std::{path::PathBuf, time::Duration};

#[derive(Resource, Default)]
struct Saved(bool);

#[test]
#[ignore = "Requires a GPU and KNOTBALL_SHOTS output directory"]
fn render_match() {
    let dest = PathBuf::from(std::env::var_os("KNOTBALL_SHOTS").unwrap());
    std::fs::create_dir_all(&dest).unwrap();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .build()
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    );
    gameplay(&mut app, 1701);
    app.init_resource::<Saved>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
        .add_systems(
            PostStartup,
            |mut commands: Commands,
             cam: Single<Entity, With<Camera2d>>,
             mut images: ResMut<Assets<Image>>| {
                let mut img =
                    Image::new_target_texture(1500, 1050, TextureFormat::Rgba8UnormSrgb, None);
                img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
                commands
                    .entity(*cam)
                    .insert(RenderTarget::Image(images.add(img).into()));
            },
        );
    app.finish();
    app.cleanup();
    for label in [
        "population",
        "target",
        "fast-forward",
        "inspect",
        "replay",
        "guide",
        "ready",
        "rally",
        "help",
        "point",
    ] {
        {
            let mut g = app.world_mut().resource_mut::<Game>();
            match label {
                "population" => {
                    g.league.train(HEATS as u32 * BUZZER + 60 * 60 + 135);
                }
                "target" => {
                    for c in ["g", "2", "5"] {
                        typed(&mut g, Key::Character(c.into()));
                    }
                }
                "fast-forward" => {
                    typed(&mut g, Key::Enter);
                    assert_eq!(g.watch.target, Some(25));
                }
                "inspect" => {
                    typed(&mut g, Key::Escape);
                    assert_eq!(g.watch.target, None);

                    keys(&mut g, &[KeyCode::KeyB]);
                }
                "replay" => {
                    keys(&mut g, &[KeyCode::KeyR]);
                    for _ in 0..(17 * 60 + 25) {
                        g.step();
                    }
                }
                "guide" => {
                    keys(&mut g, &[KeyCode::KeyH]);
                }
                "ready" => {
                    keys(&mut g, &[KeyCode::KeyH]);
                    keys(&mut g, &[KeyCode::KeyC]);
                }
                "rally" => {
                    drive(&mut g);
                    assert!(!g.watching);
                }
                "help" => {
                    g.phase = Phase::Paused;
                    g.help = true;
                }
                "point" => {
                    g.help = false;
                    g.phase = Phase::Playing;
                    for _ in 0..BUZZER + 120 {
                        keys(&mut g, &[KeyCode::KeyA]);
                        g.step();
                        if g.phase == Phase::Point {
                            break;
                        }
                    }
                    assert_eq!(g.phase, Phase::Point);
                }
                _ => {}
            }
        }
        for _ in 0..20 {
            app.update();
        }
        let world = app.world_mut();
        let target = world
            .query_filtered::<&RenderTarget, With<Camera2d>>()
            .single(world)
            .unwrap()
            .clone();
        let path = dest.join(format!("{label}.png"));
        world.resource_mut::<Saved>().0 = false;
        world.spawn(Screenshot(target)).observe(
            move |shot: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| {
                let img = shot.image.clone().try_into_dynamic().unwrap();
                img.to_rgb8().save(&path).unwrap();
                saved.0 = true;
            },
        );
        for _ in 0..180 {
            app.update();
            if app.world().resource::<Saved>().0 {
                break;
            }
        }
        assert!(app.world().resource::<Saved>().0);
    }
    let sounds = app.world().resource::<Assets<AudioSource>>();
    assert_eq!(sounds.len(), 6);
    for (_, source) in sounds.iter() {
        assert!(source.decoder().any(|sample| sample.abs() > 0.01));
    }
    for (w, h) in [(1400, 800), (800, 960)] {
        let world = app.world_mut();
        let image = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        let handle = world.resource_mut::<Assets<Image>>().add(image);
        *world
            .query_filtered::<&mut RenderTarget, With<Camera2d>>()
            .single_mut(world)
            .unwrap() = RenderTarget::Image(handle.into());
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let (camera, transform) = world
            .query_filtered::<(&Camera, &GlobalTransform), With<Camera2d>>()
            .single(world)
            .unwrap();
        let size = Vec2::new(w as f32, h as f32);
        let scale = (size.x / 1000.).min(size.y / 700.);
        let button = play::Action::Snap.bounds(world.resource::<Game>()).center();
        let pixel = size * 0.5 + (button - knotball::court::CENTER) * scale;
        let hit = camera.viewport_to_world_2d(transform, pixel).unwrap();
        assert!(hit.distance(render::world(button)) < 0.1);
    }
}

fn keys(game: &mut Game, held: &[KeyCode]) {
    let mut keyboard = ButtonInput::default();
    for key in held {
        keyboard.press(*key)
    }
    game.sample(true, &keyboard, &default(), None);
}

fn typed(game: &mut Game, key: Key) -> bool {
    game.generation_key(&KeyboardInput {
        key_code: KeyCode::F24,
        logical_key: key,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    })
}

fn drive(game: &mut Game) {
    for i in 0..68 {
        let d = if i < 33 { KeyCode::KeyD } else { KeyCode::KeyA };
        match i {
            58 => keys(game, &[d, KeyCode::KeyE]),
            63 => keys(game, &[d, KeyCode::Space]),
            _ => keys(game, &[d]),
        }
        game.step();
    }
}

#[test]
fn key_edges_survive_a_render_frame_without_a_tick() {
    let mut game = Game::new(1701);
    game.challenge();
    for _ in 0..36 {
        keys(&mut game, &[KeyCode::ArrowRight]);
        game.step();
    }
    assert!(game.session.court().ropes[0].hooked);
    keys(&mut game, &[KeyCode::KeyE, KeyCode::Space]);
    keys(&mut game, &[KeyCode::ArrowLeft]);
    game.step();
    let me = &game.session.court().ropes[0];
    assert!(me.charge > 0 && me.brace > 0);
    for _ in 0..13 {
        game.step();
    }
    assert!(game.session.court().ropes[0].burst > 0);
}

#[test]
fn drag_steers_and_blur_pauses_without_leaving_a_stuck_drag() {
    let mut game = Game::new(1701);
    game.challenge();
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Left);
    game.sample(true, &default(), &mouse, Some(knotball::court::CENTER));
    for _ in 0..34 {
        game.step();
    }
    assert!(game.dragging && game.session.court().ropes[0].hooked);
    game.sample(false, &default(), &mouse, None);
    game.step();
    assert_eq!(game.session.court().tick, 34);
    assert_eq!(game.phase, Phase::Paused);
    assert!(!game.dragging);
    keys(&mut game, &[KeyCode::Enter]);
    game.step();
    assert_eq!(game.phase, Phase::Playing);
    assert_eq!(game.session.court().tick, 35);
}

#[test]
fn every_slot_can_be_inspected_and_challenges_do_not_train() {
    let mut game = Game::new(1701);
    assert!(game.watching);
    game.step();
    assert_eq!(game.league.tick, 1);
    keys(&mut game, &[KeyCode::Space]);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..ARENAS / watch::TILES {
        for tile in 0..watch::TILES {
            assert!(seen.insert(game.watch.slot(tile)));
        }
        keys(&mut game, &[KeyCode::ArrowRight]);
    }
    assert_eq!(seen.len(), ARENAS);
    keys(&mut game, &[KeyCode::KeyB]);
    assert_eq!(game.watch.zoom, Some(game.league.leader(0)));
    keys(&mut game, &[KeyCode::KeyC]);
    assert!(!game.watching);
    keys(&mut game, &[KeyCode::Enter]);
    keys(&mut game, &[KeyCode::KeyH]);
    assert_eq!(game.phase, Phase::Paused);
    keys(&mut game, &[KeyCode::Escape]);
    for _ in 0..5 {
        keys(&mut game, &[KeyCode::Enter]);
        for i in 0..BUZZER + 120 {
            keys(
                &mut game,
                &[if i < 34 { KeyCode::KeyD } else { KeyCode::KeyA }],
            );
            game.step();
            if game.covered() {
                break;
            }
        }
        if game.phase == Phase::Won {
            break;
        }
        assert_eq!(game.phase, Phase::Point);
        keys(&mut game, &[KeyCode::Enter]);
    }
    assert_eq!(game.phase, Phase::Won);
    keys(&mut game, &[KeyCode::KeyC]);
    assert!(game.watching && game.watch.stopped);
    assert_eq!(game.league.tick, 1);
    keys(&mut game, &[KeyCode::Space]);
    game.step();
    assert_eq!(game.league.tick, 2);
}

#[test]
fn replay_holds_the_population_and_can_change_sides() {
    let mut g = Game::new(1701);
    g.league.train(HEATS as u32 * BUZZER - 2);
    g.watch.stopped = true;
    let mut pointer = ButtonInput::default();
    pointer.press(MouseButton::Left);
    g.sample(
        true,
        &default(),
        &pointer,
        Some(watch::Control::NextRound.bounds().center()),
    );
    assert_eq!(g.watch.target, Some(2));
    let mut app = App::new();
    app.insert_resource(g)
        .add_systems(Update, watch::fast_forward);
    app.update();
    let mut g = app.world_mut().remove_resource::<Game>().unwrap();
    assert_eq!(
        (g.watch.target, g.league.generation(), g.league.tick),
        (None, 2, 0)
    );
    g.step();
    assert_eq!(g.league.tick, 0);
    keys(&mut g, &[KeyCode::Space]);
    let tick = g.league.tick;
    keys(&mut g, &[KeyCode::KeyR]);
    g.step();
    assert_eq!(g.watch.replay.as_ref().unwrap().trial.tick, 1);
    keys(&mut g, &[KeyCode::KeyF]);
    assert_eq!(g.watch.replay.as_ref().unwrap().team, 1);
    assert_eq!(g.league.tick, tick);
    keys(&mut g, &[KeyCode::Escape]);
    g.step();
    assert_eq!(g.league.tick, tick + 1);
}

#[test]
fn generation_entry_validates_edits_and_preserves_input_modes() {
    let mut g = Game::new(31);
    g.watch.speed = 3;
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Left);
    let click = |g: &mut Game, button: watch::Control| {
        g.sample(true, &default(), &mouse, Some(button.bounds().center()));
    };
    click(&mut g, watch::Control::Target);
    typed(&mut g, Key::Character("1".into()));
    typed(&mut g, Key::Enter);
    g.step();
    assert_eq!((g.league.tick, g.watch.target), (0, None));
    for c in ["2", "0"] {
        assert!(typed(&mut g, Key::Character(c.into())));
    }
    typed(&mut g, Key::Backspace);
    click(&mut g, watch::Control::Confirm);
    assert_eq!(g.watch.target, Some(12));
    g.step();
    assert_eq!(g.league.tick, 0);
    typed(&mut g, Key::Character("g".into()));
    typed(&mut g, Key::Escape);
    assert_eq!(g.watch.target, Some(12));
    click(&mut g, watch::Control::NextRound);
    assert_eq!(g.watch.target, None);
    g.step();
    assert_eq!(g.league.tick, 8);
    typed(&mut g, Key::Character("e".into()));
    assert_eq!(g.watch.target, Some(2));
    typed(&mut g, Key::Escape);
    assert_eq!(g.watch.target, None);
    click(&mut g, watch::Control::NextRound);
    assert_eq!(g.watch.target, Some(2));
    typed(&mut g, Key::Character("n".into()));
    assert_eq!((g.watch.target, g.watch.rate()), (None, 1));
    g.challenge();
    assert!(!typed(&mut g, Key::Character("e".into())));
    assert!(!typed(&mut g, Key::Character("g".into())));
}
