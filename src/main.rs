mod app;
mod bees;
mod brains;
mod fighter;
mod galebone;
mod game;
mod gods;
#[cfg(test)]
mod hand_brain;
mod launch;
mod menu;
mod minds;
mod observer;
#[cfg(test)]
mod pair;
mod reef;
mod rings;
mod sumo;
mod world;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use fluffy_penguin::genetic_algorithm::Population;

use crate::app::ReturnToMenu;
use crate::bees::garden::Garden;
use crate::brains::arena::Nebula;
use crate::fighter::arena::Arena;
use crate::galebone::storm::StormArena;
use crate::game::{Game, default_counts};
use crate::gods::archipelago::Archipelago;
#[cfg(unix)]
use crate::launch::build_directive_command;
use crate::launch::{
    CliCommand, HandoffDirective, LaunchSpec, MENU_ARGS_ENV, board_suggestions, parse_cli,
    parse_menu_restore,
};
#[cfg(not(unix))]
use crate::launch::{HANDOFF_FILE_ENV, build_handoff_command, run_supervisor_with};
use crate::menu::MenuOutcome;
use crate::minds::abyss::Abyss;
use crate::reef::lagoon::Lagoon;
use crate::sumo::platform::Platform;
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

/// Ticks between two shots of a burst.
const BURST_GAP: u32 = 30;
/// The last shot is due at least this many ticks before the round ends.
const ROUND_END_MARGIN: u32 = 500;
/// Real time the screenshots get to reach the disk after the last one is queued.
pub(crate) const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);
/// A screenshot is this many pixels: a 1280 x 720 window at `SHOT_SCALE`.
pub(crate) const SHOT_SIZE: UVec2 = UVec2::new(2560, 1440);
pub(crate) const SHOT_SCALE: f32 = 2.0;

/// Screenshots asked for through `WRIGGLING_PANDAS_SHOT` and its companions.
#[derive(Resource)]
struct ShotRequest {
    path: PathBuf,
    generation: Option<usize>,
    /// Ticks the round has played before the first shot.
    ticks: u32,
    burst: u32,
    /// Shots queued.
    taken: u32,
    /// Shots handed to `save_to_disk`.
    captured: u32,
    /// Real time at which the last shot was queued.
    last_queued: Option<Duration>,
    /// When the app started: a picture older than this is an earlier run's.
    started: SystemTime,
    /// What the camera draws on, set when the camera is spawned.
    target: RenderTarget,
}

impl ShotRequest {
    /// Where shot `i` is saved.
    fn path_of(&self, i: u32) -> PathBuf {
        if self.burst == 1 {
            self.path.clone()
        } else {
            numbered(&self.path, i)
        }
    }
}

#[derive(Resource, Clone, Copy)]
enum View {
    Flat,
    Own(fn(&mut EntityCommands)),
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    #[cfg(not(unix))]
    if std::env::var_os(HANDOFF_FILE_ENV).is_none() {
        return run_supervisor(args);
    }
    run_once(&args)
}

fn run_once(args: &[String]) -> AppExit {
    match parse_cli(args) {
        Ok(CliCommand::Menu) => {
            let initial = match std::env::var(MENU_ARGS_ENV) {
                Ok(raw) if !raw.trim().is_empty() => match parse_menu_restore(&raw) {
                    Ok(spec) => Some(spec),
                    Err(e) => {
                        eprintln!("Ignoring invalid {MENU_ARGS_ENV}='{raw}': {e}");
                        None
                    }
                },
                _ => None,
            };
            let shot_path = std::env::var_os("WRIGGLING_PANDAS_SHOT")
                .filter(|p| !p.is_empty())
                .map(PathBuf::from);
            let (exit, outcome) = menu::run(initial, shot_path);
            if exit.is_success()
                && let MenuOutcome::Launch(spec) = outcome
            {
                return handoff(HandoffDirective::Launch(spec.to_args()));
            }
            exit
        }
        Ok(CliCommand::Run {
            spec,
            show_reef_suggestions,
        }) => {
            if show_reef_suggestions {
                print!("{}", board_suggestions());
            }
            let (exit, return_to_menu) = launch_spec(&spec);
            if exit.is_success() && return_to_menu {
                return handoff(HandoffDirective::Menu(spec.to_args()));
            }
            exit
        }
        Err(e) => {
            eprintln!("{e}");
            AppExit::error()
        }
    }
}

fn launch_spec(spec: &LaunchSpec) -> (AppExit, bool) {
    match spec {
        LaunchSpec::Reef(cfg) => run::<Lagoon>(
            reef::draw::plugin,
            View::Flat,
            cfg.counts(),
            cfg.board_size(),
            |_| {},
        ),
        LaunchSpec::Sumo(cfg) => run::<Platform>(
            sumo::draw::plugin,
            View::Own(sumo::draw::camera),
            cfg.counts(),
            cfg.board(),
            |platform| platform.set_bout_ticks(cfg.bout_ticks),
        ),
        LaunchSpec::Fighter => run::<Arena>(
            fighter::draw::plugin,
            View::Flat,
            default_counts::<Arena>(),
            WORLD_SIZE,
            |_| {},
        ),
        LaunchSpec::Bees => run::<Garden>(
            bees::draw::plugin,
            View::Flat,
            default_counts::<Garden>(),
            WORLD_SIZE,
            |_| {},
        ),
        LaunchSpec::Brains => run::<Nebula>(
            brains::draw::plugin,
            View::Own(brains::draw::camera),
            default_counts::<Nebula>(),
            WORLD_SIZE,
            |_| {},
        ),
        LaunchSpec::Gods => run::<Archipelago>(
            gods::draw::plugin,
            View::Own(gods::draw::camera),
            default_counts::<Archipelago>(),
            WORLD_SIZE,
            |_| {},
        ),
        LaunchSpec::Minds => run::<Abyss>(
            minds::draw::plugin,
            View::Own(minds::draw::camera),
            default_counts::<Abyss>(),
            WORLD_SIZE,
            |_| {},
        ),
        LaunchSpec::Galebone => run::<StormArena>(
            galebone::draw::plugin,
            View::Own(galebone::draw::camera),
            default_counts::<StormArena>(),
            WORLD_SIZE,
            |_| {},
        ),
    }
}

#[cfg(unix)]
fn handoff(directive: HandoffDirective) -> AppExit {
    use std::os::unix::process::CommandExt;

    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("{}: {e}", handoff_error_prefix(&directive));
            return AppExit::error();
        }
    };
    let mut cmd = build_directive_command(&exe, &directive);
    let err = cmd.exec();
    eprintln!("{}: {err}", handoff_error_prefix(&directive));
    AppExit::error()
}

#[cfg(not(unix))]
fn handoff(directive: HandoffDirective) -> AppExit {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let Some(path) = std::env::var_os(HANDOFF_FILE_ENV).filter(|p| !p.is_empty()) else {
        eprintln!(
            "{}: missing {HANDOFF_FILE_ENV}",
            handoff_error_prefix(&directive)
        );
        return AppExit::error();
    };
    if let Err(e) = std::fs::write(&path, directive.encode()) {
        eprintln!("{}: {e}", handoff_error_prefix(&directive));
        return AppExit::error();
    }
    AppExit::Success
}

#[cfg(not(unix))]
fn run_supervisor(initial_args: Vec<String>) -> AppExit {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("Cannot locate executable: {e}");
            return AppExit::error();
        }
    };
    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let handoff_path = std::env::temp_dir().join(format!(
        "wriggling-pandas-handoff-{}-{stamp}.txt",
        std::process::id()
    ));
    run_supervisor_with(initial_args, &handoff_path, |args, menu_args, strip| {
        let mut cmd = build_handoff_command(&exe, args, menu_args, strip);
        cmd.env(HANDOFF_FILE_ENV, &handoff_path);
        let status = cmd
            .status()
            .map_err(|e| format!("Cannot launch '{}': {e}", exe.display()))?;
        if status.success() {
            Ok(AppExit::Success)
        } else {
            Ok(status
                .code()
                .and_then(|c| u8::try_from(c).ok())
                .and_then(std::num::NonZero::new)
                .map(AppExit::Error)
                .unwrap_or_else(AppExit::error))
        }
    })
}

fn handoff_error_prefix(directive: &HandoffDirective) -> String {
    match directive {
        HandoffDirective::Launch(args) => {
            let mode = args.first().map(String::as_str).unwrap_or("game");
            format!("Cannot launch '{mode}'")
        }
        HandoffDirective::Menu(_) => "Cannot return to the menu".to_string(),
    }
}

/// The whole app for one mode, with `counts` and `size` as `Game::start` takes them. The
/// window title is `wriggling-pandas: <W::NAME>`.
fn run<W: World>(
    drawing: fn(&mut App),
    view: View,
    counts: Vec<usize>,
    size: Vec2,
    setup: impl FnOnce(&mut W),
) -> (AppExit, bool) {
    let shot_path = std::env::var_os("WRIGGLING_PANDAS_SHOT").filter(|p| !p.is_empty());
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(WindowPlugin {
                // Screenshots are drawn off screen, with no window: macOS stops drawing a
                // covered one.
                primary_window: shot_path.is_none().then(|| Window {
                    title: format!("wriggling-pandas: {}", W::NAME),
                    ..default()
                }),
                exit_condition: if shot_path.is_some() {
                    ExitCondition::DontExit
                } else {
                    ExitCondition::OnAllClosed
                },
                ..default()
            })
            .set(AssetPlugin {
                file_path: "resources".into(),
                ..default()
            }),
        app::plugin::<W>(counts.clone(), size),
        drawing,
    ))
    .insert_resource(view)
    .add_systems(Startup, spawn_camera::<W>);
    if let View::Flat = view {
        app.add_plugins(rings::plugin::<W>);
    }

    if let Some(path) = shot_path {
        let seed: Option<u64> = match std::env::var("WRIGGLING_PANDAS_SEED") {
            Ok(raw) if !raw.is_empty() => match raw.parse::<u64>() {
                Ok(parsed) => Some(parsed),
                Err(e) => {
                    eprintln!("Ignoring invalid WRIGGLING_PANDAS_SEED='{raw}': {e}");
                    None
                }
            },
            _ => None,
        };
        let load_path = std::env::var_os("WRIGGLING_PANDAS_LOAD")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from);
        let gen_label: Option<usize> = env("WRIGGLING_PANDAS_GEN_LABEL");

        if seed.is_some() || load_path.is_some() {
            let mut game = app.world_mut().resource_mut::<Game<W>>();
            if let Some(seed) = seed {
                game.world = W::new(&counts, size, seed);
                if load_path.is_none() {
                    let populations = W::SIDES
                        .iter()
                        .zip(&counts)
                        .enumerate()
                        .map(|(i, (side, &count))| {
                            Population::with_seed(
                                count,
                                side.senses,
                                W::CONTROLS,
                                seed.wrapping_add(i as u64 + 1),
                            )
                        })
                        .collect();
                    if let Err(e) = game.adopt(populations) {
                        eprintln!("Cannot adopt seeded populations: {e}");
                        return (AppExit::error(), false);
                    }
                }
            }
            if let Some(file) = load_path {
                if W::SIDES.len() != 1 {
                    eprintln!(
                        "WRIGGLING_PANDAS_LOAD only supports single-side modes (mode '{}' has {} sides)",
                        W::NAME,
                        W::SIDES.len()
                    );
                    return (AppExit::error(), false);
                }
                if !file.is_file() {
                    eprintln!("Cannot load population from {}: not a file", file.display());
                    return (AppExit::error(), false);
                }
                let mut pop = match Population::<f32>::load_from_file(&file) {
                    Ok(pop) => pop,
                    Err(e) => {
                        eprintln!("Cannot load population from {}: {e}", file.display());
                        return (AppExit::error(), false);
                    }
                };
                if let Some(seed) = seed {
                    pop.set_seed(seed.wrapping_add(1));
                }
                if let Err(e) = game.adopt(vec![pop]) {
                    eprintln!("Cannot adopt population from {}: {e}", file.display());
                    return (AppExit::error(), false);
                }
                if let Some(label) = gen_label {
                    game.generation = label;
                }
            }
        }

        let generation = env("WRIGGLING_PANDAS_GEN");
        let burst = env("WRIGGLING_PANDAS_BURST").unwrap_or(1).clamp(1, 100);
        let ticks = env("WRIGGLING_PANDAS_TICKS")
            .unwrap_or(300)
            // The first frames are drawn before the meshes and the font are ready.
            .max(BURST_GAP)
            .min(ROUND_TICKS - ROUND_END_MARGIN - BURST_GAP * (burst - 1));
        app.insert_resource(ShotRequest {
            path: path.into(),
            generation,
            ticks,
            burst,
            taken: 0,
            captured: 0,
            last_queued: None,
            started: SystemTime::now(),
            target: RenderTarget::default(),
        })
        .insert_resource(app::NoAutosave)
        .add_systems(PostStartup, start_fast_forward::<W>)
        .add_systems(Last, take_shots::<W>);
    }

    setup(&mut app.world_mut().resource_mut::<Game<W>>().world);

    let return_to_menu = app.world().resource::<ReturnToMenu>().clone();
    let exit = app.run();
    (exit, return_to_menu.is_requested())
}

/// After every start-up system, so it works wherever `app.rs` inserts the `Game`.
fn start_fast_forward<W: World>(mut game: ResMut<Game<W>>, shot: Res<ShotRequest>) {
    if let Some(target) = shot.generation {
        game.fast_forward = Some(target);
    }
}

fn env<T: FromStr>(name: &str) -> Option<T> {
    std::env::var(name).ok()?.parse().ok()
}

fn spawn_camera<W: World>(
    mut commands: Commands,
    game: Res<Game<W>>,
    view: Res<View>,
    shot: Option<ResMut<ShotRequest>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut camera = commands.spawn_empty();
    match *view {
        View::Flat => {
            camera.insert((
                Camera2d,
                Projection::from(OrthographicProjection {
                    scaling_mode: ScalingMode::AutoMin {
                        min_width: game.world.size().x,
                        min_height: game.world.size().y,
                    },
                    ..OrthographicProjection::default_2d()
                }),
                Transform::from_translation((game.world.size() / 2.0).extend(0.0)),
            ));
        }
        View::Own(own) => own(&mut camera),
    }
    if let Some(mut shot) = shot {
        let mut image = Image::new_target_texture(
            SHOT_SIZE.x,
            SHOT_SIZE.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        // The screenshot must name the very same target, scale included, to be drawn on.
        shot.target = RenderTarget::Image(ImageRenderTarget {
            handle: images.add(image),
            scale_factor: SHOT_SCALE,
        });
        camera.insert((
            shot.target.clone(),
            // The text goes where the camera draws.
            IsDefaultUiCamera,
        ));
    }
}

fn take_shots<W: World>(
    mut commands: Commands,
    game: Res<Game<W>>,
    mut shot: ResMut<ShotRequest>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    if shot.taken == shot.burst {
        // Read here, not in `count_capture`: the observers of one capture run in no set order,
        // but all of them, `save_to_disk` included, have run before any later system.
        if shot.captured == shot.burst {
            let missing: Vec<PathBuf> = (0..shot.burst)
                .map(|i| shot.path_of(i))
                .filter(|path| !written_since(path, shot.started))
                .collect();
            if missing.is_empty() {
                exit.write(AppExit::Success);
            } else {
                warn!("Screenshots not saved: {missing:?}");
                exit.write(AppExit::error());
            }
        } else if shot
            .last_queued
            .is_some_and(|queued| time.elapsed().saturating_sub(queued) > CAPTURE_TIMEOUT)
        {
            warn!(
                "Only {} of {} screenshots were captured within {CAPTURE_TIMEOUT:?}.",
                shot.captured, shot.burst
            );
            exit.write(AppExit::error());
        }
        return;
    }
    if let Some(asked) = shot.generation
        && game.generation > asked
    {
        warn!(
            "The game passed generation {asked} with {} of {} screenshots taken.",
            shot.taken, shot.burst
        );
        exit.write(AppExit::error());
        return;
    }
    let at_generation = shot.generation.is_none_or(|g| game.generation == g);
    let played = ROUND_TICKS - game.countdown;
    if game.fast_forward.is_some() || !at_generation || played < shot.ticks + BURST_GAP * shot.taken
    {
        return;
    }
    let path = shot.path_of(shot.taken);
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty())
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        warn!("Cannot create {} for the screenshot: {e}", dir.display());
    }
    commands
        .spawn(Screenshot(shot.target.clone()))
        .observe(save_to_disk(path))
        .observe(count_capture);
    shot.taken += 1;
    if shot.taken == shot.burst {
        shot.last_queued = Some(time.elapsed());
    }
}

fn count_capture(_: On<ScreenshotCaptured>, mut shot: ResMut<ShotRequest>) {
    shot.captured += 1;
}

/// Whether `path` is a non-empty file written at or after `start`.
pub(crate) fn written_since(path: &Path, start: SystemTime) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.len() > 0 && m.modified().is_ok_and(|at| at >= start))
}

/// `<stem>-<i>.<ext>` next to `path`.
fn numbered(path: &Path, i: u32) -> PathBuf {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    path.with_file_name(match path.extension() {
        Some(ext) => format!("{stem}-{i}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{i}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spawned_camera<W: World>(game: Game<W>, view: View, shot: bool) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Image>>()
            .insert_resource(game)
            .insert_resource(view)
            .add_systems(Startup, spawn_camera::<W>);
        if shot {
            app.insert_resource(ShotRequest {
                path: PathBuf::from("shot.png"),
                generation: None,
                ticks: 0,
                burst: 1,
                taken: 0,
                captured: 0,
                last_queued: None,
                started: SystemTime::now(),
                target: RenderTarget::default(),
            });
        }
        app.update();
        let cameras: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<Camera>>()
            .iter(app.world())
            .collect();
        assert_eq!(cameras.len(), 1);
        (app, cameras[0])
    }

    fn assert_shot_lands_on(app: &App, camera: Entity, shot: bool) {
        let entity = app.world().entity(camera);
        assert_eq!(entity.contains::<IsDefaultUiCamera>(), shot);
        if shot {
            let RenderTarget::Image(expected) = &app.world().resource::<ShotRequest>().target
            else {
                panic!("the shot request names no image target");
            };
            let Some(RenderTarget::Image(drawn_on)) = entity.get::<RenderTarget>() else {
                panic!("the camera draws on no image");
            };
            assert_eq!(drawn_on, expected);
        }
    }

    #[test]
    fn each_view_spawns_its_own_camera() {
        let board = Vec2::new(1920.0, 1080.0);
        for shot in [false, true] {
            let game = Game::<Lagoon>::start(&default_counts::<Lagoon>(), board, 1);
            let (app, camera) = spawned_camera(game, View::Flat, shot);
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera2d>());
            assert_eq!(
                entity.get::<Transform>().unwrap().translation,
                (board / 2.0).extend(0.0)
            );
            let Some(Projection::Orthographic(projection)) = entity.get::<Projection>() else {
                panic!("a flat view is orthographic");
            };
            assert!(matches!(
                projection.scaling_mode,
                ScalingMode::AutoMin { min_width, min_height }
                    if Vec2::new(min_width, min_height) == board
            ));
            assert_shot_lands_on(&app, camera, shot);

            let (app, camera) = spawned_camera(
                Game::<Platform>::new(1),
                View::Own(sumo::draw::camera),
                shot,
            );
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera3d>());
            assert!(!entity.contains::<Camera2d>());
            assert_shot_lands_on(&app, camera, shot);

            let (app, camera) = spawned_camera(
                Game::<Nebula>::start(&default_counts::<Nebula>(), WORLD_SIZE, 1),
                View::Own(brains::draw::camera),
                shot,
            );
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera3d>());
            assert!(!entity.contains::<Camera2d>());
            assert_shot_lands_on(&app, camera, shot);

            let (app, camera) = spawned_camera(
                Game::<Archipelago>::new(1),
                View::Own(gods::draw::camera),
                shot,
            );
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera3d>());
            assert!(!entity.contains::<Camera2d>());
            assert_shot_lands_on(&app, camera, shot);

            let (app, camera) =
                spawned_camera(Game::<Abyss>::new(1), View::Own(minds::draw::camera), shot);
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera3d>());
            assert!(!entity.contains::<Camera2d>());
            assert_shot_lands_on(&app, camera, shot);

            let (app, camera) = spawned_camera(
                Game::<StormArena>::new(1),
                View::Own(galebone::draw::camera),
                shot,
            );
            let entity = app.world().entity(camera);
            assert!(entity.contains::<Camera3d>());
            assert!(!entity.contains::<Camera2d>());
            assert_shot_lands_on(&app, camera, shot);
        }
    }
}
