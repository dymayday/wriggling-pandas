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
use crate::game::Game;
use crate::reef::lagoon::Lagoon;
use crate::world::{ROUND_TICKS, WORLD_HEIGHT, WORLD_WIDTH, World};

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
    let word = std::env::args_os().nth(1);
    match mode(word.as_deref().map(|w| w.to_string_lossy()).as_deref()) {
        Ok(Mode::Fighter) => run::<Arena>(fighter::draw::plugin),
        Ok(Mode::Bees) => run::<Garden>(bees::draw::plugin),
        Ok(Mode::Reef) => run::<Lagoon>(reef::draw::plugin),
        Err(e) => {
            eprintln!("{e}");
            AppExit::error()
        }
    }
}

/// The whole app for one mode. The window title is `wriggling-pandas: <W::NAME>`.
fn run<W: World>(drawing: fn(&mut App)) -> AppExit {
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
        app::plugin::<W>,
        drawing,
    ))
    .add_systems(Startup, spawn_camera);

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

fn spawn_camera(
    mut commands: Commands,
    shot: Option<ResMut<ShotRequest>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut camera = commands.spawn((
        Camera2d,
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: WORLD_WIDTH,
                min_height: WORLD_HEIGHT,
            },
            ..OrthographicProjection::default_2d()
        }),
        Transform::from_xyz(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0, 0.0),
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
}
