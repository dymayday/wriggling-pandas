mod app;
mod bees;
mod fighter;
mod game;
#[cfg(test)]
mod pair;
mod reef;
mod rings;
mod world;

use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, SystemTime};

use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;

use crate::bees::garden::Garden;
use crate::fighter::arena::Arena;
use crate::game::{Game, default_counts};
use crate::reef::lagoon::{FISH_PER_SIDE, Lagoon};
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

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Fighter,
    Bees,
    Reef,
}

/// The mode named by the first command-line word; no word is the fighter mode.
fn mode(word: Option<&str>) -> Result<Mode, String> {
    match word {
        None | Some(Arena::NAME) => Ok(Mode::Fighter),
        Some(Garden::NAME) => Ok(Mode::Bees),
        Some(Lagoon::NAME) => Ok(Mode::Reef),
        Some(word) => Err(format!(
            "Unknown mode '{word}'. Modes: {}, {}, {}.",
            Arena::NAME,
            Garden::NAME,
            Lagoon::NAME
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
        Ok(Mode::Reef) => reef_options(options)
            .map(|(counts, size)| run::<Lagoon>(reef::draw::plugin, counts, size)),
        Ok(_) if !options.is_empty() => Err(format!(
            "Unknown option '{}'. Only the reef mode takes options.",
            options[0]
        )),
        Ok(Mode::Fighter) => Ok(run::<Arena>(
            fighter::draw::plugin,
            default_counts::<Arena>(),
            WORLD_SIZE,
        )),
        Ok(Mode::Bees) => Ok(run::<Garden>(
            bees::draw::plugin,
            default_counts::<Garden>(),
            WORLD_SIZE,
        )),
        Err(e) => Err(e),
    };
    started.unwrap_or_else(|e| {
        eprintln!("{e}");
        AppExit::error()
    })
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

/// The whole app for one mode, with `counts` and `size` as `Game::start` takes them. The
/// window title is `wriggling-pandas: <W::NAME>`.
fn run<W: World>(drawing: fn(&mut App), counts: Vec<usize>, size: Vec2) -> AppExit {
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
        app::plugin::<W>(counts, size),
        drawing,
    ))
    .add_systems(Startup, spawn_camera::<W>);

    if let Some(path) = shot_path {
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
    shot: Option<ResMut<ShotRequest>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut camera = commands.spawn((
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
        for word in ["Bees", "bee", "--help", "", "lagoon"] {
            let err = mode(Some(word)).unwrap_err();
            assert!(
                err.contains("fighter") && err.contains("bees") && err.contains("reef"),
                "{err}"
            );
        }
        assert_eq!(
            mode(Some("lagoon")).unwrap_err(),
            "Unknown mode 'lagoon'. Modes: fighter, bees, reef."
        );
    }

    fn options(words: &str) -> Result<(Vec<usize>, Vec2), String> {
        let words: Vec<String> = words.split_whitespace().map(String::from).collect();
        reef_options(&words)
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
}
