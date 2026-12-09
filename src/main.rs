mod app;
mod bees;
mod brains;
mod fighter;
mod game;
mod gods;
#[cfg(test)]
mod hand_brain;
mod minds;
mod observer;
#[cfg(test)]
mod pair;
mod reef;
mod rings;
mod sumo;
mod world;

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use fluffy_penguin::genetic_algorithm::Population;

use crate::bees::garden::Garden;
use crate::brains::arena::Nebula;
use crate::fighter::arena::Arena;
use crate::game::{Game, default_counts};
use crate::gods::archipelago::Archipelago;
use crate::minds::abyss::Abyss;
use crate::reef::lagoon::{FISH_PER_SIDE, Lagoon};
use crate::sumo::platform::{
    BOTS, BOUT_TICKS, BOUT_TICKS_RANGE, PLATFORM_RADIUS, Platform, RADII, board_for,
};
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

/// Ticks between two shots of a burst.
const BURST_GAP: u32 = 30;
/// The last shot is due at least this many ticks before the round ends.
const ROUND_END_MARGIN: u32 = 500;
/// Real time the screenshots get to reach the disk after the last one is queued.
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(10);
/// A screenshot is this many pixels: a 1280 x 720 window at `SHOT_SCALE`.
const SHOT_SIZE: UVec2 = UVec2::new(2560, 1440);
const SHOT_SCALE: f32 = 2.0;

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

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Fighter,
    Bees,
    Reef,
    Sumo,
    Brains,
    Gods,
    Minds,
}

/// The mode named by the first command-line word; no word is the fighter mode.
fn mode(word: Option<&str>) -> Result<Mode, String> {
    match word {
        None | Some(Arena::NAME) => Ok(Mode::Fighter),
        Some(Garden::NAME) => Ok(Mode::Bees),
        Some(Lagoon::NAME) => Ok(Mode::Reef),
        Some(Platform::NAME) => Ok(Mode::Sumo),
        Some(Nebula::NAME) => Ok(Mode::Brains),
        Some(Archipelago::NAME) => Ok(Mode::Gods),
        Some(Abyss::NAME) => Ok(Mode::Minds),
        Some(word) => Err(format!(
            "Unknown mode '{word}'. Modes: {}, {}, {}, {}, {}, {}, {}.",
            Arena::NAME,
            Garden::NAME,
            Lagoon::NAME,
            Platform::NAME,
            Nebula::NAME,
            Archipelago::NAME,
            Abyss::NAME
        )),
    }
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let (word, options) = match args.split_first() {
        Some((word, options)) => (Some(word.as_str()), options),
        None => (None, &[][..]),
    };
    let started = match mode(word) {
        Ok(Mode::Reef) => reef_options(options).map(|(counts, size)| {
            if !options.iter().any(|option| option == "--size") {
                print!("{}", board_suggestions());
            }
            run::<Lagoon>(reef::draw::plugin, View::Flat, counts, size, |_| {})
        }),
        Ok(Mode::Sumo) => sumo_options(options).map(|(counts, board, bout_ticks)| {
            run::<Platform>(
                sumo::draw::plugin,
                View::Own(sumo::draw::camera),
                counts,
                board,
                |platform| platform.set_bout_ticks(bout_ticks),
            )
        }),
        Ok(Mode::Fighter) => no_options(options).map(|()| {
            run::<Arena>(
                fighter::draw::plugin,
                View::Flat,
                default_counts::<Arena>(),
                WORLD_SIZE,
                |_| {},
            )
        }),
        Ok(Mode::Bees) => no_options(options).map(|()| {
            run::<Garden>(
                bees::draw::plugin,
                View::Flat,
                default_counts::<Garden>(),
                WORLD_SIZE,
                |_| {},
            )
        }),
        Ok(Mode::Brains) => no_options(options).map(|()| {
            run::<Nebula>(
                brains::draw::plugin,
                View::Own(brains::draw::camera),
                default_counts::<Nebula>(),
                WORLD_SIZE,
                |_| {},
            )
        }),
        Ok(Mode::Gods) => no_options(options).map(|()| {
            run::<Archipelago>(
                gods::draw::plugin,
                View::Own(gods::draw::camera),
                default_counts::<Archipelago>(),
                WORLD_SIZE,
                |_| {},
            )
        }),
        Ok(Mode::Minds) => no_options(options).map(|()| {
            run::<Abyss>(
                minds::draw::plugin,
                View::Own(minds::draw::camera),
                default_counts::<Abyss>(),
                WORLD_SIZE,
                |_| {},
            )
        }),
        Err(e) => Err(e),
    };
    started.unwrap_or_else(|e| {
        eprintln!("{e}");
        AppExit::error()
    })
}

fn no_options(options: &[String]) -> Result<(), String> {
    match options.first() {
        None => Ok(()),
        Some(option) => Err(format!(
            "Unknown option '{option}'. Only the reef and sumo modes take options."
        )),
    }
}

/// Reef boards in the window's 16:9 shape, so they fill it: the default, then bigger ones.
const SUGGESTED_BOARDS: [(u32, u32); 7] = [
    (960, 540),
    (1280, 720),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (3200, 1800),
    (3840, 2160),
];

/// One command line per suggested board, with as many fish per unit of area as the default
/// board has, until a side reaches the most fish it may start with; both sides stop growing
/// together, so prey and hunters keep the default's ratio.
fn board_suggestions() -> String {
    let mut text = String::from(
        "No --size given: the reef starts on the default 960x540 board. Boards that fill the \
         window, with the default's fish per area up to 200 prey:\n",
    );
    let most = Lagoon::SIDES
        .iter()
        .map(|side| *FISH_PER_SIDE.end() as f32 / side.actors as f32)
        .fold(f32::MAX, f32::min);
    for (width, height) in SUGGESTED_BOARDS {
        let scale = ((width * height) as f32 / WORLD_SIZE.element_product()).min(most);
        let [prey, hunters] =
            [0, 1].map(|side| (Lagoon::SIDES[side].actors as f32 * scale).round() as usize);
        let size = format!("{width}x{height}");
        text += &format!(
            "  cargo run --release -- reef --size {size:<9} --prey {prey:<3} --hunters {hunters}\n"
        );
    }
    text
}

/// The words after `reef`, in pairs and in any order: `--prey <count>`, `--hunters <count>`
/// and `--size <width>x<height>`. A side not named starts with `Side::actors` fish, and the
/// board is `WORLD_SIZE` unless named.
fn reef_options(options: &[String]) -> Result<(Vec<usize>, Vec2), String> {
    let mut counts = default_counts::<Lagoon>();
    let mut size = WORLD_SIZE;
    let mut options = options.iter();
    while let Some(option) = options.next() {
        let side = match option.as_str() {
            "--prey" => Some(0),
            "--hunters" => Some(1),
            "--size" => None,
            _ => {
                return Err(format!(
                    "Unknown option '{option}'. The reef takes --prey <count>, \
                     --hunters <count> and --size <width>x<height>."
                ));
            }
        };
        let value = options
            .next()
            .ok_or_else(|| format!("'{option}' needs a value."))?;
        if let Some(side) = side {
            counts[side] = value
                .parse()
                .ok()
                .filter(|count| FISH_PER_SIDE.contains(count))
                .ok_or_else(|| {
                    format!(
                        "'{option} {value}': a count must be between {} and {}.",
                        FISH_PER_SIDE.start(),
                        FISH_PER_SIDE.end()
                    )
                })?;
        } else {
            size = value
                .split_once('x')
                .and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?).as_vec2()))
                .ok_or_else(|| {
                    format!("'--size {value}' is not <width>x<height>, like 1920x1080.")
                })?;
            Lagoon::check_size(size)?;
        }
    }
    Ok((counts, size))
}

fn sumo_options(options: &[String]) -> Result<(Vec<usize>, Vec2, u32), String> {
    let mut counts = default_counts::<Platform>();
    let mut radius = PLATFORM_RADIUS;
    let mut bout_ticks = BOUT_TICKS;
    let mut options = options.iter();
    while let Some(option) = options.next() {
        if !matches!(option.as_str(), "--bots" | "--radius" | "--bout") {
            return Err(format!(
                "Unknown option '{option}'. Sumo takes --bots <count>, --radius <units> and \
                 --bout <ticks>."
            ));
        }
        let value = options
            .next()
            .ok_or_else(|| format!("'{option}' needs a value."))?;
        match option.as_str() {
            "--bots" => {
                counts[0] = value
                    .parse()
                    .ok()
                    .filter(|count| BOTS.contains(count))
                    .ok_or_else(|| {
                        format!(
                            "'{option} {value}': a count must be between {} and {}.",
                            BOTS.start(),
                            BOTS.end()
                        )
                    })?;
            }
            "--radius" => {
                radius = value
                    .parse()
                    .ok()
                    .filter(|radius: &f32| RADII.contains(radius))
                    .ok_or_else(|| {
                        format!(
                            "'{option} {value}': a radius must be between {} and {}.",
                            RADII.start(),
                            RADII.end()
                        )
                    })?;
            }
            _ => {
                bout_ticks = value
                    .parse()
                    .ok()
                    .filter(|ticks| BOUT_TICKS_RANGE.contains(ticks))
                    .ok_or_else(|| {
                        format!(
                            "'--bout {value}': a bout must last between {} and {} ticks.",
                            BOUT_TICKS_RANGE.start(),
                            BOUT_TICKS_RANGE.end()
                        )
                    })?;
            }
        }
    }
    Ok((counts, board_for(radius), bout_ticks))
}

/// The whole app for one mode, with `counts` and `size` as `Game::start` takes them. The
/// window title is `wriggling-pandas: <W::NAME>`.
fn run<W: World>(
    drawing: fn(&mut App),
    view: View,
    counts: Vec<usize>,
    size: Vec2,
    setup: impl FnOnce(&mut W),
) -> AppExit {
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
                        return AppExit::error();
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
                    return AppExit::error();
                }
                if !file.is_file() {
                    eprintln!("Cannot load population from {}: not a file", file.display());
                    return AppExit::error();
                }
                let mut pop = match Population::<f32>::load_from_file(&file) {
                    Ok(pop) => pop,
                    Err(e) => {
                        eprintln!("Cannot load population from {}: {e}", file.display());
                        return AppExit::error();
                    }
                };
                if let Some(seed) = seed {
                    pop.set_seed(seed.wrapping_add(1));
                }
                if let Err(e) = game.adopt(vec![pop]) {
                    eprintln!("Cannot adopt population from {}: {e}", file.display());
                    return AppExit::error();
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

    app.run()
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
fn written_since(path: &Path, start: SystemTime) -> bool {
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

    #[test]
    fn the_mode_word_picks_the_mode() {
        assert_eq!(mode(None), Ok(Mode::Fighter));
        assert_eq!(mode(Some(Arena::NAME)), Ok(Mode::Fighter));
        assert_eq!(mode(Some(Garden::NAME)), Ok(Mode::Bees));
        assert_eq!(mode(Some(Lagoon::NAME)), Ok(Mode::Reef));
        assert_eq!(mode(Some("sumo")), Ok(Mode::Sumo));
        assert_eq!(mode(Some("brains")), Ok(Mode::Brains));
        assert_eq!(mode(Some("gods")), Ok(Mode::Gods));
        assert_eq!(mode(Some("minds")), Ok(Mode::Minds));
        for word in ["Bees", "bee", "--help", "", "lagoon"] {
            let err = mode(Some(word)).unwrap_err();
            assert!(
                err.contains("fighter")
                    && err.contains("bees")
                    && err.contains("reef")
                    && err.contains("sumo")
                    && err.contains("brains")
                    && err.contains("gods")
                    && err.contains("minds"),
                "{err}"
            );
        }
        assert_eq!(
            mode(Some("lagoon")).unwrap_err(),
            "Unknown mode 'lagoon'. Modes: fighter, bees, reef, sumo, brains, gods, minds."
        );
    }

    #[test]
    fn modes_without_options_refuse_them() {
        assert_eq!(no_options(&[]), Ok(()));
        assert_eq!(
            no_options(&words("--bots 3")),
            Err("Unknown option '--bots'. Only the reef and sumo modes take options.".to_string())
        );
    }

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
        }
    }

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn options(text: &str) -> Result<(Vec<usize>, Vec2), String> {
        reef_options(&words(text))
    }

    fn sumo(text: &str) -> Result<(Vec<usize>, Vec2, u32), String> {
        sumo_options(&words(text))
    }

    fn bout(text: &str) -> Result<u32, String> {
        sumo(text).map(|(_, _, bout_ticks)| bout_ticks)
    }

    #[test]
    fn options_set_the_counts_and_the_board() {
        assert_eq!(options(""), Ok((default_counts::<Lagoon>(), WORLD_SIZE)));
        assert_eq!(
            options("--size 1920x1080 --hunters 10 --prey 60"),
            Ok((vec![60, 10], Vec2::new(1920.0, 1080.0)))
        );
        let (fewest, most) = (*FISH_PER_SIDE.start(), *FISH_PER_SIDE.end());
        assert_eq!(
            options(&format!("--hunters {fewest} --prey {most}")),
            Ok((vec![most, fewest], WORLD_SIZE))
        );
    }

    #[test]
    fn every_suggested_board_starts_as_written() {
        let suggestions = board_suggestions();
        let lines: Vec<&str> = suggestions.lines().skip(1).collect();
        assert_eq!(lines.len(), SUGGESTED_BOARDS.len());
        let mut last_area = 0.0;
        for (line, (width, height)) in lines.iter().zip(SUGGESTED_BOARDS) {
            let words = line
                .strip_prefix("  cargo run --release -- reef ")
                .unwrap_or_else(|| panic!("not a command: {line}"));
            let (counts, size) = options(words).unwrap();
            assert_eq!(size, Vec2::new(width as f32, height as f32));
            assert_eq!(width * 9, height * 16, "{line}");
            assert!(size.element_product() > last_area);
            last_area = size.element_product();
            // As dense as the default board until the prey reach their cap, then no more.
            let area = size.element_product() / WORLD_SIZE.element_product();
            let prey = Lagoon::SIDES[0].actors as f32 * area;
            assert_eq!(
                counts[0],
                (prey.round() as usize).min(*FISH_PER_SIDE.end()),
                "{line}"
            );
            let ratio = Lagoon::SIDES[1].actors as f32 / Lagoon::SIDES[0].actors as f32;
            assert!(
                (counts[1] as f32 - counts[0] as f32 * ratio).abs() <= 1.0,
                "{line}"
            );
            if counts[0] == *FISH_PER_SIDE.end() {
                // Capped: exactly the default's ratio of the most prey.
                let hunters =
                    *FISH_PER_SIDE.end() * Lagoon::SIDES[1].actors / Lagoon::SIDES[0].actors;
                assert_eq!(counts[1], hunters, "{line}");
            }
        }
        assert!(lines[0].contains(&format!(
            "--prey {:<3} --hunters {}",
            Lagoon::SIDES[0].actors,
            Lagoon::SIDES[1].actors
        )));
    }

    #[test]
    fn the_sumo_takes_a_bout_length() {
        let (shortest, longest) = (*BOUT_TICKS_RANGE.start(), *BOUT_TICKS_RANGE.end());
        assert_eq!(bout(""), Ok(BOUT_TICKS));
        assert_eq!(bout("--bout 2000"), Ok(2000));
        assert_eq!(bout(&format!("--bout {shortest}")), Ok(shortest));
        assert_eq!(bout(&format!("--bout 900 --bout {longest}")), Ok(longest));
        for words in [
            "--bout".to_string(),
            format!("--bout {}", shortest - 1),
            format!("--bout {}", longest + 1),
            "--bout -500".into(),
            "--bout fast".into(),
            "--bout 1.5".into(),
            "--prey 3".into(),
            "bout 500".into(),
        ] {
            assert!(bout(&words).is_err(), "{words}");
        }
        assert_eq!(
            bout("--bout 100").unwrap_err(),
            format!("'--bout 100': a bout must last between {shortest} and {longest} ticks.")
        );
        assert_eq!(
            bout("--prey 3").unwrap_err(),
            "Unknown option '--prey'. Sumo takes --bots <count>, --radius <units> and --bout <ticks>."
        );
    }

    #[test]
    fn bad_options_are_refused() {
        let (fewest, most) = (*FISH_PER_SIDE.start(), *FISH_PER_SIDE.end());
        for words in [
            "--prey".to_string(),
            format!("--prey {}", fewest - 1),
            format!("--hunters {}", most + 1),
            "--prey -3".into(),
            "--prey many".into(),
            "--sharks 3".into(),
            "prey 3".into(),
            "--size 1920".into(),
            "--size 1920x".into(),
            "--size x1080".into(),
            "--size 1920x1080x2".into(),
            "--size 100x100".into(),
            "--size".into(),
        ] {
            assert!(options(&words).is_err(), "{words}");
        }
        assert_eq!(
            options("--sharks 3").unwrap_err(),
            "Unknown option '--sharks'. The reef takes --prey <count>, --hunters <count> and \
             --size <width>x<height>."
        );
    }

    #[test]
    fn sumo_options_set_the_bots_and_the_radius() {
        assert_eq!(sumo(""), Ok((vec![40], WORLD_SIZE, BOUT_TICKS)));
        assert_eq!(
            sumo("--radius 500 --bots 80"),
            Ok((vec![80], board_for(500.0), BOUT_TICKS))
        );
        assert_eq!(sumo("--bots 80"), Ok((vec![80], WORLD_SIZE, BOUT_TICKS)));
        assert_eq!(
            sumo("--radius 500"),
            Ok((vec![40], board_for(500.0), BOUT_TICKS))
        );
        assert_eq!(
            sumo("--bots 2 --radius 100"),
            Ok((vec![2], board_for(100.0), BOUT_TICKS))
        );
        assert_eq!(
            sumo("--bots 200 --radius 1000"),
            Ok((vec![200], board_for(1000.0), BOUT_TICKS))
        );
        assert_eq!(
            sumo("--bout 2000 --radius 500 --bots 80"),
            Ok((vec![80], board_for(500.0), 2000))
        );
    }

    #[test]
    fn bad_sumo_options_are_refused() {
        for text in [
            "--bots",
            "--bots 0",
            "--bots 1",
            "--bots 201",
            "--bots many",
            "--radius 99.5",
            "--radius 1000.5",
            "--radius nan",
            "--radius inf",
            "--radius 1e9",
            "--size 1920x1080",
            "--prey 3",
            "--radius",
        ] {
            assert!(sumo(text).is_err(), "{text}");
        }
        assert_eq!(
            sumo("--bots 500").unwrap_err(),
            "'--bots 500': a count must be between 2 and 200."
        );
        assert_eq!(
            sumo("--radius 50").unwrap_err(),
            "'--radius 50': a radius must be between 100 and 1000."
        );
        assert_eq!(
            sumo("--size 1920x1080").unwrap_err(),
            "Unknown option '--size'. Sumo takes --bots <count>, --radius <units> and --bout <ticks>."
        );
    }
}
