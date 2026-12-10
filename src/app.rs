use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use fluffy_penguin::genetic_algorithm::Population;

use crate::game::{EVOLVE_INTERVAL, Game};
use crate::world::World;

pub const TICKS_PER_SECOND: f64 = 90.0;
/// Wall-clock time per frame spent simulating extra ticks while fast-forwarding.
const FAST_FORWARD_BUDGET: Duration = Duration::from_millis(10);
const FONT_SIZE: f32 = 12.0;
/// Data rows shared across all sides in the on-screen scores panel. Default populations
/// (32 pandas, 48 bees, 40 prey + 16 hunters) all fit within this budget in two columns;
/// larger populations are capped so every side stays visible above the controls panel.
const MAX_SCORE_ROWS: usize = 28;
const COLUMN_GAP: &str = "    ";
/// Key bindings, printed to the terminal at start and shown on screen.
const CONTROLS: &[&str] = &[
    "Up/Down arrows: change the simulation's speed",
    "N: reset the speed (and stop fast-forward)",
    "E: finish the current round (or stop fast-forward)",
    "G + digits + Enter: fast-forward to a generation",
    "M: return to the game menu",
    "Esc: cancel fast-forward or typing, else quit",
    "S: save the last settled population, L: load last save",
    "T: show/hide the scores",
    "R: render each brain to dot/svg in tmp/<mode>/ (needs Graphviz)",
    "P: screenshot to tmp/screenshot.png",
    "?: show/hide this panel",
];
/// Physical digit keys (top row, numpad), so typing a generation works on any layout.
const DIGIT_KEYS: [(KeyCode, KeyCode); 10] = [
    (KeyCode::Digit0, KeyCode::Numpad0),
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
    (KeyCode::Digit5, KeyCode::Numpad5),
    (KeyCode::Digit6, KeyCode::Numpad6),
    (KeyCode::Digit7, KeyCode::Numpad7),
    (KeyCode::Digit8, KeyCode::Numpad8),
    (KeyCode::Digit9, KeyCode::Numpad9),
];

/// The systems that change the game state in `Update`. What shows the game runs after them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Simulation;

/// The `PreUpdate` keyboard handler set. Mode camera systems run before it to update `KeyCapture`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct AppKeys;

/// Keyboard suppressions requested by a mode's observer camera while free-flying.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyCapture {
    pub suppress_fly_keys: bool,
    pub consume_escape: bool,
    pub gen_input_handled: bool,
}

#[derive(Resource, Clone, Default)]
pub struct ReturnToMenu(Arc<AtomicBool>);

impl ReturnToMenu {
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn clear(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Where saves go. A resource so tests can point it at a temporary directory.
#[derive(Resource)]
struct SaveDir(PathBuf);
/// With this resource the evolve rounds are not saved: a screenshot run must not become the
/// save that `L` loads next.
#[derive(Resource)]
pub struct NoAutosave;
/// Inserted by a mode that provides its own styled HUD and starts with the controls panel collapsed.
#[derive(Resource)]
pub struct CustomHud {
    pub extra_controls: &'static [&'static str],
}
/// The toggleable on-screen panels.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Panel {
    Controls,
    Scores,
}
/// The current ticks per real second. Kept here because Bevy stores the timestep rounded
/// to whole nanoseconds, so reading the rate back from it would drift.
#[derive(Resource)]
struct Speed(f64);
/// One line of the HUD, by its index in `hud_lines`.
#[derive(Component)]
struct HudLine(usize);

/// Where a mode's saves go: `tmp/save/<W::NAME>`.
pub fn save_dir<W: World>() -> PathBuf {
    Path::new("tmp/save").join(W::NAME)
}

/// The game, with `counts` and `size` as `Game::start` takes them.
pub fn plugin<W: World>(counts: Vec<usize>, size: Vec2) -> impl Fn(&mut App) {
    move |app| {
        print_controls();
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        systems(app, Game::<W>::start(&counts, size, seed), save_dir::<W>());
        app.add_systems(Startup, spawn_hud::<W>)
            .add_systems(Update, (hud::<W>, scores_panel::<W>).after(Simulation));
    }
}

/// Everything but the on-screen text: resources and the tick, key, fast-forward and
/// autosave systems. `plugin` calls it with a clock-seeded game and `save_dir::<W>()`.
fn systems<W: World>(app: &mut App, game: Game<W>, save_dir: PathBuf) {
    app.insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND))
        .insert_resource(Speed(TICKS_PER_SECOND))
        .insert_resource(game)
        .insert_resource(SaveDir(save_dir))
        .init_resource::<ReturnToMenu>()
        .add_systems(FixedUpdate, tick::<W>.in_set(Simulation))
        .add_systems(
            PreUpdate,
            keys::<W>.in_set(AppKeys).after(bevy::input::InputSystems),
        )
        .add_systems(Update, fast_forward::<W>.in_set(Simulation));
}

fn print_controls() {
    println!();
    println!("{:*<70}", "");
    println!("* {: ^66} *", "Welcome !");
    println!("* {: <66} *", "How to play:");
    for line in CONTROLS {
        println!("* {: <66} *", line);
    }
    println!("{:*<70}", "");
    println!();
}

/// The HUD, one span per line of `hud_lines`, the controls panel, and the hidden scores panel.
/// Without an asset server (a test) the text keeps the default font.
fn spawn_hud<W: World>(
    mut commands: Commands,
    asset_server: Option<Res<AssetServer>>,
    custom_hud: Option<Res<CustomHud>>,
) {
    let font = TextFont {
        font: asset_server
            .map(|assets| assets.load("FiraSans-Regular.ttf").into())
            .unwrap_or_default(),
        font_size: FontSize::Px(FONT_SIZE),
        ..default()
    };
    let mono = TextFont {
        font_size: FontSize::Px(FONT_SIZE),
        ..default()
    };

    if let Some(custom_hud) = custom_hud {
        let glass_bg = BackgroundColor(Color::srgba(0.03, 0.05, 0.13, 0.88));
        let glass_border = BorderColor::all(Color::srgba(0.24, 0.82, 1.0, 0.55));
        let glass_text = TextColor(Color::srgba(0.88, 0.96, 1.0, 0.95));
        let controls_text = CONTROLS
            .iter()
            .chain(custom_hud.extra_controls.iter())
            .copied()
            .collect::<Vec<_>>()
            .join("\n");

        commands.spawn((
            Text::new(controls_text),
            Panel::Controls,
            Visibility::Hidden,
            font,
            glass_text,
            glass_bg,
            glass_border,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(10),
                right: px(12),
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(12), px(10)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
        ));

        commands.spawn((
            Text::default(),
            Panel::Scores,
            Visibility::Hidden,
            mono,
            glass_text,
            glass_bg,
            glass_border,
            Node {
                position_type: PositionType::Absolute,
                top: px(10),
                right: px(12),
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(12), px(10)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
        ));
        return;
    }

    let backdrop = BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6));
    commands
        .spawn((
            Text::default(),
            font.clone(),
            backdrop,
            Node {
                position_type: PositionType::Absolute,
                top: px(5),
                left: px(10),
                padding: UiRect::all(px(4)),
                ..default()
            },
        ))
        .with_children(|parent| {
            for i in 0..2 + 2 * W::SIDES.len() {
                parent.spawn((TextSpan::default(), font.clone(), HudLine(i)));
            }
        });

    commands.spawn((
        Text::new(CONTROLS.join("\n")),
        Panel::Controls,
        font,
        backdrop,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(5),
            right: px(10),
            padding: UiRect::all(px(4)),
            ..default()
        },
    ));

    commands.spawn((
        Text::default(),
        Panel::Scores,
        Visibility::Hidden,
        mono,
        backdrop,
        Node {
            position_type: PositionType::Absolute,
            top: px(5),
            right: px(10),
            padding: UiRect::all(px(4)),
            ..default()
        },
    ));
}

/// Splits `budget` rows across sides: sides that need no more than an equal share get all
/// they need, and the leftover rows are shared evenly among the rest (earlier sides take
/// any remainder).
fn row_budgets(needed: &[usize], budget: usize) -> Vec<usize> {
    let mut caps = vec![0; needed.len()];
    let mut remaining = budget;
    let mut unsettled: Vec<usize> = (0..needed.len()).collect();
    while !unsettled.is_empty() {
        let share = remaining / unsettled.len();
        let mut settled_any = false;
        unsettled.retain(|&s| {
            if needed[s] <= share {
                caps[s] = needed[s];
                remaining -= needed[s];
                settled_any = true;
                false
            } else {
                true
            }
        });
        if !settled_any {
            let extra = remaining % unsettled.len();
            for (i, &s) in unsettled.iter().enumerate() {
                caps[s] = share + usize::from(i < extra);
            }
            break;
        }
    }
    caps
}

/// The round's scores, best first, split into two columns per side so the default
/// populations fit a 720-pixel-high window above the controls panel. When a larger
/// population would overflow, sides share `MAX_SCORE_ROWS` data rows so every side stays
/// visible. A specimen's number is its brain's index in its side's population, the number
/// `R` gives its brain's file.
fn scores_table<W: World>(game: &Game<W>) -> String {
    let rankings: Vec<Vec<usize>> = (0..W::SIDES.len()).map(|s| game.ranking(s)).collect();
    let needed: Vec<usize> = rankings.iter().map(|r| r.len().div_ceil(2)).collect();
    let caps = row_budgets(&needed, MAX_SCORE_ROWS);

    let mut table = format!(
        "Scores, generation {}, {} ticks left",
        game.generation, game.countdown
    );
    for (side, named) in W::SIDES.iter().enumerate() {
        if side > 0 {
            table += "\n";
        }
        if W::SIDES.len() > 1 {
            table += &format!("\n{}", named.name);
        }
        let ranking = &rankings[side];
        let shown = (caps[side] * 2).min(ranking.len());
        let rows = shown.div_ceil(2);
        let score_width = ranking[..shown]
            .iter()
            .map(|&s| game.world.score(game.actor(side, s)).to_string().len())
            .max()
            .unwrap_or(0)
            .max(5);
        let header = format!(
            "rank  specimen  {:>score_width$}  {:>5}",
            "score", named.tally_column
        );
        if shown > 1 {
            table += &format!("\n{header}{COLUMN_GAP}{header}");
        } else {
            table += &format!("\n{header}");
        }
        let entry = |rank: usize, specimen: usize| {
            let actor = game.actor(side, specimen);
            format!(
                "{:4}  {specimen:8}  {:>score_width$}  {:5}",
                rank + 1,
                game.world.score(actor),
                game.world.tally_of(actor)
            )
        };
        for row in 0..rows {
            let left = entry(row, ranking[row]);
            if let Some(&specimen) = ranking[..shown].get(row + rows) {
                let right = entry(row + rows, specimen);
                table += &format!("\n{left}{COLUMN_GAP}{right}");
            } else {
                table += &format!("\n{left}");
            }
        }
        if shown < ranking.len() {
            table += &format!("\n... {} more", ranking.len() - shown);
        }
    }
    table
}

/// The HUD lines, top to bottom: the generation, two per side, the status.
fn hud_lines<W: World>(game: &Game<W>) -> Vec<String> {
    let mut lines = vec![format!(
        "Generation {}   Countdown {}",
        game.generation, game.countdown
    )];
    for (side, named) in W::SIDES.iter().enumerate() {
        let top: Vec<String> = game
            .top(side, 3)
            .into_iter()
            .map(|specimen| {
                let score = game.world.score(game.actor(side, specimen));
                format!("{specimen}: {score}")
            })
            .collect();
        let top = if top.is_empty() {
            "-".to_string()
        } else {
            top.join("   ")
        };
        let best = match game.best_round[side] {
            Some((tally, generation)) => format!("{tally} (gen {generation})"),
            None => "-".to_string(),
        };
        // A one-sided world's side is named nowhere.
        let name = if W::SIDES.len() > 1 {
            format!(" {}", named.name)
        } else {
            String::new()
        };
        lines.push(format!(
            "{} this round {}   Best round {best}",
            named.tally,
            game.tally(side)
        ));
        lines.push(format!("Top 3{name} (gold, silver, bronze)   {top}"));
    }
    let status = match (&game.gen_input, game.fast_forward) {
        (Some(typed), _) => format!("Go to generation: {typed}_"),
        (None, Some(target)) => format!(
            "Fast-forward → gen {target} (now gen {}, {} ticks to next gen)",
            game.generation, game.countdown
        ),
        (None, None) => String::new(),
    };
    lines.push(status);
    lines
}

/// Each line after the first starts on a new line; an empty one takes no room.
fn hud<W: World>(game: Res<Game<W>>, mut spans: Query<(&HudLine, &mut TextSpan)>) {
    if spans.is_empty() {
        return;
    }
    let lines = hud_lines(&game);
    for (&HudLine(i), mut span) in &mut spans {
        span.0 = match &lines[i] {
            line if i == 0 || line.is_empty() => line.clone(),
            line => format!("\n{line}"),
        };
    }
}

/// Keeps the on-screen scores panel up to date while it is shown. Hidden panels are skipped
/// so no text is rebuilt or laid out until `T` opens them.
fn scores_panel<W: World>(game: Res<Game<W>>, mut panels: Query<(&Panel, &Visibility, &mut Text)>) {
    for (panel, visibility, mut text) in &mut panels {
        if *panel != Panel::Scores || *visibility == Visibility::Hidden {
            continue;
        }
        let next = scores_table(&game);
        if text.0 != next {
            text.0 = next;
        }
    }
}

fn toggle_panel(panels: &mut Query<(&Panel, &mut Visibility)>, target: Panel) {
    panels
        .iter_mut()
        .filter(|(panel, _)| **panel == target)
        .for_each(|(_, mut v)| v.toggle_inherited_hidden());
}

fn tick<W: World>(mut game: ResMut<Game<W>>, dir: Res<SaveDir>, off: Option<Res<NoAutosave>>) {
    if game.fast_forward.is_none() && game.step() && off.is_none() {
        save(&dir.0, &game);
    }
}

fn fast_forward<W: World>(
    mut game: ResMut<Game<W>>,
    dir: Res<SaveDir>,
    off: Option<Res<NoAutosave>>,
) {
    if game.run_fast_forward(FAST_FORWARD_BUDGET) && off.is_none() {
        save(&dir.0, &game);
    }
}

/// The generation typed after G, if it is ahead of the current one.
fn target_generation(typed: &str, current: usize) -> Option<usize> {
    typed.parse().ok().filter(|&n| n > current)
}

/// Ticks per second after the Up arrow (`faster`) or the Down arrow.
fn changed_speed(hz: f64, faster: bool) -> f64 {
    let hz = if faster { hz * 2.0 } else { hz / 2.0 };
    hz.clamp(22.5, 1_440.0)
}

/// The name of a save without its extension: `<date>_Population-gen<NNNNNN>`.
fn save_stem(date: &str, generation: usize) -> String {
    format!("{date}_Population-gen{generation:06}")
}

/// Whether `name` is a stem as `save_to` writes it: `2026-12-07T10h00m00s_Population-gen000010`,
/// with digits where these are and six or more of them at the end.
fn is_save_stem(name: &str) -> bool {
    let Some((date, generation)) = name.split_once("_Population-gen") else {
        return false;
    };
    let template = "0000-00-00T00h00m00s";
    date.len() == template.len()
        && date.bytes().zip(template.bytes()).all(|(c, t)| match t {
            b'0' => c.is_ascii_digit(),
            t => c == t,
        })
        && generation.len() >= 6
        && generation.bytes().all(|c| c.is_ascii_digit())
}

/// Whether something, even a dangling link, is at `path`.
fn taken(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn not_saved(path: &Path) -> String {
    format!("Not saved: '{}' already exists.", path.display())
}

/// Writes `population` to `file` and reads it back.
fn write_checked(population: &Population<f32>, file: &Path) -> Result<(), String> {
    population
        .save_to_file(file)
        .map_err(|e| format!("{e:?}"))?;
    Population::<f32>::load_from_file(file)
        .map(drop)
        .map_err(|e| format!("it does not read back: {e:?}"))
}

/// `save_as` under the clock's date and the settled populations' generation.
fn save_to<W: World>(dir: &Path, game: &Game<W>) -> Result<PathBuf, String> {
    let date = jiff::ZonedDateTime::now().strftime("%FT%Hh%Mm%Ss");
    let generation = game.settled[0].generation() * EVOLVE_INTERVAL;
    save_as(dir, &save_stem(&date.to_string(), generation), game)
}

/// Saves the settled populations as `stem`, so a save that was not written whole never
/// becomes the last save. One side: the file `<stem>.bc`, written to a temporary file, read
/// back, and only then renamed. Several: the folder `<stem>/` with a `<side name>.bc` per side,
/// staged then published; a name that is taken is left as it is and the save is refused.
fn save_as<W: World>(dir: &Path, stem: &str, game: &Game<W>) -> Result<PathBuf, String> {
    if W::SIDES.len() > 1 {
        let folder = dir.join(stem);
        if taken(&folder) {
            return Err(not_saved(&folder));
        }
        publish(&stage(dir, stem, game)?, &folder)?;
        return Ok(folder);
    }
    let path = dir.join(format!("{stem}.bc"));
    // The process id keeps two running games from sharing one temporary file.
    let temp = path.with_extension(format!("bc.{}.tmp", std::process::id()));
    let published = write_checked(&game.settled[0], &temp)
        .and_then(|()| std::fs::rename(&temp, &path).map_err(|e| e.to_string()));
    if let Err(e) = published {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Fail to save to '{}': {e}", path.display()));
    }
    Ok(path)
}

/// Writes every side's settled population into a new temporary folder `<stem>.<pid>.tmp/` in
/// `dir`, reads each back, and returns the folder. A folder of that name already there is an
/// error and is left alone; on a later failure the folder is removed.
fn stage<W: World>(dir: &Path, stem: &str, game: &Game<W>) -> Result<PathBuf, String> {
    let fail = |e: String| format!("Fail to save to '{}': {e}", dir.join(stem).display());
    let staged = dir.join(format!("{stem}.{}.tmp", std::process::id()));
    std::fs::create_dir_all(dir).map_err(|e| fail(e.to_string()))?;
    std::fs::create_dir(&staged).map_err(|e| fail(e.to_string()))?;
    let written = W::SIDES
        .iter()
        .zip(&game.settled)
        .try_for_each(|(side, population)| {
            write_checked(population, &staged.join(format!("{}.bc", side.name)))
        });
    if let Err(e) = written {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(fail(e));
    }
    Ok(staged)
}

/// Renames `staged` to `folder` unless something is already there. Whenever it does not
/// publish, `staged` is removed.
fn publish(staged: &Path, folder: &Path) -> Result<(), String> {
    // Checked right before the rename: on some systems a rename replaces an empty folder.
    let published = if taken(folder) {
        Err(not_saved(folder))
    } else {
        std::fs::rename(staged, folder).map_err(|e| {
            if taken(folder) {
                not_saved(folder)
            } else {
                format!("Fail to save to '{}': {e}", folder.display())
            }
        })
    };
    if published.is_err() {
        let _ = std::fs::remove_dir_all(staged);
    }
    published
}

/// `save_to`, logged.
fn save<W: World>(dir: &Path, game: &Game<W>) {
    match save_to(dir, game) {
        Ok(path) => info!("Saving Population to '{}'.", path.display()),
        Err(e) => warn!("{e}"),
    }
}

/// The newest save directly in `dir`: for one side the greatest `*.bc` file, for several the
/// greatest folder named as a save stem (so never a temporary folder).
fn last_save<W: World>(dir: &Path) -> Option<PathBuf> {
    if W::SIDES.len() == 1 {
        let pattern = format!("{}/*.bc", glob::Pattern::escape(&dir.to_string_lossy()));
        return glob::glob(&pattern)
            .ok()?
            .filter_map(Result::ok)
            .filter(|path| path.is_file())
            .max();
    }
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_str().is_some_and(is_save_stem))
        // The entry itself, not what a link points at: that could be a folder still staged.
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .max()
}

/// Load the newest save in `dir` into the game, every side at once. On any failure the game
/// is unchanged.
fn load_last<W: World>(dir: &Path, game: &mut Game<W>) -> Result<PathBuf, String> {
    let path = last_save::<W>(dir)
        .ok_or_else(|| format!("No saved game found in '{}'.", dir.display()))?;
    let files = if W::SIDES.len() == 1 {
        vec![path.clone()]
    } else {
        W::SIDES
            .iter()
            .map(|side| path.join(format!("{}.bc", side.name)))
            .collect()
    };
    let populations = files
        .iter()
        .map(|file| {
            // Only a file is opened: anything else (a pipe, say) could block the game.
            if !file.is_file() {
                return Err(format!("Fail to load '{}': not a file", file.display()));
            }
            Population::load_from_file(file)
                .map_err(|e| format!("Fail to load '{}': {e:?}", file.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    game.adopt(populations)
        .map_err(|e| format!("Refused '{}': {e}", path.display()))?;
    Ok(path)
}

/// Where `R` renders a side: `tmp/<mode>/`, or `tmp/<mode>/<side name>/` with several sides.
fn render_dir<W: World>(side: usize) -> String {
    if W::SIDES.len() == 1 {
        format!("tmp/{}/", W::NAME)
    } else {
        format!("tmp/{}/{}/", W::NAME, W::SIDES[side].name)
    }
}

/// Runs `<name> -V`.
fn has_program(name: &str) -> bool {
    Command::new(name)
        .arg("-V")
        .output()
        .is_ok_and(|out| out.status.success())
}

/// The digit typed by this key press: from the key's label when it is a digit, else from the
/// physical key, so unshifted AZERTY digits and NumLock-off numpad keys still work.
pub(crate) fn typed_digit(event: &KeyboardInput) -> Option<char> {
    if let Key::Character(c) = &event.logical_key
        && let [d] = c.as_bytes()
        && d.is_ascii_digit()
    {
        return Some(char::from(*d));
    }
    DIGIT_KEYS
        .iter()
        .position(|&(top, pad)| event.key_code == top || event.key_code == pad)
        .map(|i| char::from(b'0' + i as u8))
}

/// Handle key presses by the key's label, so any keyboard layout works. OS key repeats are
/// honored (e.g. holding the Up arrow), except for Esc, E, ?, R, P, S, L, T and M so holding them never
/// chains actions or file writes. While a generation is being typed (after G), keys only edit that input.
fn keys<W: World>(
    mut game: ResMut<Game<W>>,
    (mut speed, mut time): (ResMut<Speed>, ResMut<Time<Fixed>>),
    (dir, mut capture, return_to_menu): (
        Res<SaveDir>,
        Option<ResMut<KeyCapture>>,
        Res<ReturnToMenu>,
    ),
    mut events: MessageReader<KeyboardInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut panels: Query<(&Panel, &mut Visibility)>,
) {
    let (fly_captured, escape_captured) = capture
        .as_deref_mut()
        .map(|c| {
            c.gen_input_handled = false;
            (c.suppress_fly_keys, c.consume_escape)
        })
        .unwrap_or((false, false));
    let mut escape_handled = false;
    let mut quit_requested = false;
    let mut menu_requested = false;
    let game = &mut *game;
    for event in events.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        let key = match &event.logical_key {
            Key::Character(c) => c.to_lowercase(),
            Key::ArrowUp => "arrowup".into(),
            Key::ArrowDown => "arrowdown".into(),
            Key::Escape => "escape".into(),
            Key::Enter => "enter".into(),
            Key::Backspace => "backspace".into(),
            _ => String::new(),
        };
        if event.repeat
            && matches!(
                key.as_str(),
                "escape" | "e" | "?" | "r" | "p" | "s" | "l" | "t" | "m"
            )
        {
            continue;
        }

        if let Some(buf) = &mut game.gen_input {
            if let Some(state) = capture.as_deref_mut() {
                state.gen_input_handled = true;
            }
            if let Some(digit) = typed_digit(event) {
                buf.push(digit);
                continue;
            }
            match key.as_str() {
                "backspace" => {
                    buf.pop();
                }
                "escape" => {
                    game.gen_input = None;
                    escape_handled = true;
                }
                "enter" => {
                    let target = target_generation(buf, game.generation);
                    game.gen_input = None;
                    match target {
                        Some(n) => {
                            game.fast_forward = Some(n);
                            info!("Fast-forwarding to generation {n}...");
                        }
                        None => warn!(
                            "Ignored: type a generation above the current one ({}).",
                            game.generation
                        ),
                    }
                }
                _ => (),
            }
            continue;
        }

        if fly_captured
            && matches!(
                event.key_code,
                KeyCode::KeyW
                    | KeyCode::KeyA
                    | KeyCode::KeyS
                    | KeyCode::KeyD
                    | KeyCode::KeyQ
                    | KeyCode::KeyE
            )
        {
            continue;
        }

        match key.as_str() {
            "l" => match load_last(&dir.0, game) {
                Ok(path) => info!("Loading Game from '{}'.", path.display()),
                Err(e) => warn!("{e}"),
            },
            "p" => {
                if let Err(e) = std::fs::create_dir_all("tmp") {
                    warn!("Fail to create 'tmp/' for the screenshot: {e}");
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("tmp/screenshot.png"));
            }
            "e" => {
                if fly_captured {
                    continue;
                }
                if game.fast_forward.take().is_some() {
                    info!("Fast-forward cancelled.");
                } else {
                    game.fast_forward = Some(game.generation + 1);
                    info!("Finishing round...");
                }
            }
            "g" => {
                game.gen_input = Some(String::new());
                if let Some(state) = capture.as_deref_mut() {
                    state.gen_input_handled = true;
                }
            }
            "?" => toggle_panel(&mut panels, Panel::Controls),
            "r" => {
                // Per mode and side: files are named by specimen and generation only.
                if !has_program("dot") {
                    warn!("Cannot render: Graphviz's 'dot' is not installed.");
                    continue;
                }
                for (side, population) in game.populations.iter().enumerate() {
                    let dir = render_dir::<W>(side);
                    if let Err(e) = std::fs::create_dir_all(&dir) {
                        warn!("Fail to create '{dir}' for the rendering: {e}");
                    } else {
                        info!("Rendering Specimens to '{dir}'...");
                        if let Err(e) = population.render(&dir, false, false) {
                            warn!("Fail to render to '{dir}': {e:?}");
                        }
                    }
                }
            }
            "s" => {
                if fly_captured {
                    continue;
                }
                save(&dir.0, game);
            }
            "t" => toggle_panel(&mut panels, Panel::Scores),
            "m" => {
                menu_requested = true;
            }
            "n" => {
                if game.fast_forward.take().is_some() {
                    info!("Fast-forward cancelled.");
                }
                speed.0 = TICKS_PER_SECOND;
                time.set_timestep_hz(speed.0);
                info!("{} ticks per second.", speed.0);
            }
            "arrowup" | "arrowdown" => {
                speed.0 = changed_speed(speed.0, key == "arrowup");
                time.set_timestep_hz(speed.0);
                info!("{} ticks per second.", speed.0);
            }
            "escape" => {
                escape_handled = true;
                if game.fast_forward.take().is_some() {
                    info!("Fast-forward cancelled.");
                } else if !escape_captured {
                    quit_requested = true;
                }
            }
            _ => (),
        }
    }
    if quit_requested {
        return_to_menu.clear();
        exit.write(AppExit::Success);
    } else if menu_requested && !escape_handled {
        return_to_menu.request();
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bees::garden::{CONTROL_COUNT, Garden, ROUND_TICKS, SENSE_COUNT};
    use crate::fighter::arena::Arena;
    use crate::game::evolved;
    use crate::pair::Pair;
    use crate::reef::lagoon::Lagoon;
    use crate::world::WORLD_SIZE;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use fluffy_penguin::genetic_algorithm::{Population, Specimen};

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("wriggling-pandas-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A windowless app with the real systems, saving into `dir`. The first `app.update()`
    /// only starts the app's clock; each later one moves it by exactly `frame`. So with
    /// `Duration::ZERO` no fixed tick ever runs.
    fn test_app<W: World>(dir: &Path, frame: Duration) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(frame));
        app.add_message::<KeyboardInput>();
        systems(&mut app, Game::<W>::new(1), dir.to_path_buf());
        app
    }

    fn set_before_evolve(app: &mut App, target: Option<usize>) {
        let mut game = app.world_mut().resource_mut::<Game<Garden>>();
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
        game.fast_forward = target;
    }

    /// The last save, which must be of the first structure step and hold a settled population:
    /// no tick of the next round has proposed new weights (which would make the fitness NaN).
    fn assert_settled_evolve_save(dir: &Path) {
        let saved = Population::<f32>::load_from_file(last_save::<Garden>(dir).unwrap()).unwrap();
        assert_eq!(saved.generation(), 1);
        assert!(!saved.species()[0].fitness.is_nan());
    }

    fn press(app: &mut App, key: Key) {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::F24,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
    }

    fn letter(c: &str) -> Key {
        Key::Character(c.into())
    }

    fn game(app: &App) -> &Game<Garden> {
        app.world().resource::<Game<Garden>>()
    }

    #[test]
    fn hud_lines_follow_the_game() {
        let mut game = Game::<Garden>::new(1);
        assert_eq!(
            hud_lines(&game),
            [
                format!("Generation 0   Countdown {ROUND_TICKS}"),
                "Delivered this round 0   Best round -".to_string(),
                "Top 3 (gold, silver, bronze)   -".to_string(),
                String::new(),
            ]
        );
        game.world.bees[7].score = 60;
        game.world.bees[3].score = 110;
        game.world.bees[3].deliveries = 2;
        assert_eq!(
            hud_lines(&game)[2],
            "Top 3 (gold, silver, bronze)   3: 110   7: 60"
        );
        let table = scores_table(&game);
        let rows: Vec<&str> = table.lines().collect();
        let half = Garden::SIDES[0].actors.div_ceil(2);
        assert_eq!(rows.len(), 2 + half);
        assert_eq!(
            rows[1],
            "rank  specimen  score  loads    rank  specimen  score  loads"
        );
        assert!(rows[2].starts_with("   1         3    110      2    "));
        assert!(rows[3].starts_with("   2         7     60      0    "));
        game.world.bees[0].deliveries = 2;
        game.best_round = vec![Some((23, 38))];
        game.fast_forward = Some(50);
        assert_eq!(
            hud_lines(&game)[1],
            "Delivered this round 4   Best round 23 (gen 38)"
        );
        assert_eq!(
            hud_lines(&game)[3],
            format!("Fast-forward → gen 50 (now gen 0, {ROUND_TICKS} ticks to next gen)")
        );
        game.gen_input = Some("12".into());
        assert_eq!(hud_lines(&game)[3], "Go to generation: 12_");
    }

    #[test]
    fn target_generation_must_be_ahead() {
        assert_eq!(target_generation("12", 3), Some(12));
        for bad in ["", "3", "2", "99999999999999999999999999"] {
            assert_eq!(target_generation(bad, 3), None);
        }
    }

    #[test]
    fn speed_doubles_and_halves_within_bounds() {
        assert_eq!(changed_speed(90.0, true), 180.0);
        assert_eq!(changed_speed(90.0, false), 45.0);
        assert_eq!(changed_speed(1_440.0, true), 1_440.0);
        assert_eq!(changed_speed(22.5, false), 22.5);
    }

    #[test]
    fn a_save_loads_back_and_the_newest_wins() {
        let dir = temp_dir("roundtrip");
        assert!(last_save::<Garden>(&dir).is_none());
        let mut game = Game::<Garden>::new(1);
        assert!(load_last(&dir, &mut game).is_err());
        // Within one second, saves order by generation, across a change in the number of digits.
        assert!(save_stem("2026-12-07T10h00m00s", 999) < save_stem("2026-12-07T10h00m00s", 1_000));
        game.settled[0] = evolved(game.settled[0].clone(), 19);
        let first = save_to(&dir, &game).unwrap();
        game.settled[0] = evolved(game.settled[0].clone(), 1);
        let second = save_to(&dir, &game).unwrap();
        assert!(first != second && last_save::<Garden>(&dir) == Some(second.clone()));
        let files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|f| f.extension() == Some("bc".as_ref())));

        let mut other = Game::<Garden>::new(2);
        assert_eq!(load_last(&dir, &mut other), Ok(second));
        assert_eq!(other.generation, 20 * EVOLVE_INTERVAL);
    }

    #[test]
    fn a_failed_save_creates_nothing() {
        let dir = temp_dir("blocked");
        // The save directory is a regular file, so neither it nor a file in it can be created.
        let blocked = dir.join("not-a-dir");
        std::fs::write(&blocked, b"plain").unwrap();
        assert!(save_to(&blocked, &Game::<Garden>::new(1)).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(std::fs::read(&blocked).unwrap(), b"plain");
    }

    #[test]
    fn a_save_made_mid_round_holds_settled_brains() {
        let dir = temp_dir("mid-round");
        let mut game = Game::<Garden>::new(1);
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
        game.world.bees[0].score = 5;
        assert!(game.step()); // an evolve round: the settled copy holds scored brains
        game.play_tick(); // the live population now holds trials
        assert!(game.populations[0].species()[0].fitness.is_nan());

        let path = save_to(&dir, &game).unwrap();
        let saved = Population::<f32>::load_from_file(&path).unwrap();
        let weights = |p: &Population<f32>| -> Vec<f32> {
            p.species()[0]
                .ann()
                .genome()
                .iter()
                .map(|n| n.weight())
                .collect()
        };
        assert!(!saved.species()[0].fitness.is_nan());
        assert_eq!(weights(&saved), weights(&game.settled[0]));
        assert_ne!(weights(&saved), weights(&game.populations[0]));
    }

    #[test]
    fn loading_garbage_leaves_the_game_alone() {
        let dir = temp_dir("garbage");
        std::fs::write(dir.join("9999_Population-gen000000.bc"), b"not a save").unwrap();
        let mut game = Game::<Garden>::new(1);
        game.generation = 5;
        assert!(load_last(&dir, &mut game).is_err());
        assert_eq!(
            (game.generation, game.populations[0].species().len()),
            (5, Garden::SIDES[0].actors)
        );

        // A readable save of brains for another world is refused the same way.
        let dir = temp_dir("unsafe");
        Population::new(2, SENSE_COUNT + 1, CONTROL_COUNT)
            .save_to_file(dir.join("9999_Population-gen000000.bc"))
            .unwrap();
        assert!(load_last(&dir, &mut game).is_err());
        assert_eq!(
            (game.generation, game.populations[0].species().len()),
            (5, Garden::SIDES[0].actors)
        );
    }

    #[test]
    fn saves_go_to_the_modes_folder() {
        assert_eq!(save_dir::<Garden>(), PathBuf::from("tmp/save/bees"));
        // And that is the folder the plugin installs.
        let mut app = App::new();
        plugin::<Garden>(vec![Garden::SIDES[0].actors], WORLD_SIZE)(&mut app);
        assert_eq!(app.world().resource::<SaveDir>().0, save_dir::<Garden>());
    }

    // Pins what already holds: a save is looked for in the mode's folder only.

    #[test]
    fn a_save_one_folder_up_is_not_seen() {
        let parent = temp_dir("one-folder-up");
        let dir = parent.join("bees");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            parent.join("2018-01-01T00h00m00s_Population-gen050.bc"),
            b"old",
        )
        .unwrap();
        let mut game = Game::<Garden>::new(1);
        let err = load_last(&dir, &mut game).unwrap_err();
        assert!(err.starts_with("No saved game found"), "{err}");
    }

    #[test]
    fn missing_program_is_detected() {
        assert!(!has_program("wriggling-pandas-no-such-program"));
    }

    #[test]
    fn keys_reach_the_game() {
        let dir = temp_dir("keys");
        let mut app = test_app::<Garden>(&dir, Duration::ZERO);
        let panel = app
            .world_mut()
            .spawn((Panel::Controls, Visibility::Inherited))
            .id();
        // Bevy stores the timestep in whole nanoseconds, so compare timesteps, not rates.
        let step_of = |hz: f64| Duration::from_secs_f64(1.0 / hz);
        let timestep = |app: &App| app.world().resource::<Time<Fixed>>().timestep();

        press(&mut app, Key::ArrowUp);
        assert_eq!(timestep(&app), step_of(180.0));
        press(&mut app, Key::ArrowDown);
        press(&mut app, Key::ArrowDown);
        assert_eq!(timestep(&app), step_of(45.0));
        press(&mut app, letter("n"));
        assert_eq!(timestep(&app), step_of(90.0));

        press(&mut app, letter("?"));
        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Hidden)
        );

        // E finishes the round and stops before the next one. (No assertion between the key
        // and the loop: the same frame already fast-forwards for its time budget.)
        press(&mut app, letter("e"));
        while game(&app).fast_forward.is_some() {
            app.update();
        }
        assert_eq!(
            (game(&app).generation, game(&app).countdown),
            (1, ROUND_TICKS)
        );

        // Nothing is saved by starting, nor by a round that was not an evolve round.
        assert_eq!(last_save::<Garden>(&dir).is_some(), EVOLVE_INTERVAL == 1);
        press(&mut app, letter("s"));
        assert!(last_save::<Garden>(&dir).is_some());
        app.world_mut().resource_mut::<Game<Garden>>().generation = 77;
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::F24,
            logical_key: letter("l"),
            state: ButtonState::Pressed,
            text: None,
            repeat: true,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(game(&app).generation, 77); // a held L does not load again and again
        press(&mut app, letter("l"));
        assert_eq!(game(&app).generation, usize::from(EVOLVE_INTERVAL == 1));

        press(&mut app, letter("g"));
        press(&mut app, letter("7"));
        press(&mut app, Key::Escape); // cancels the typing only
        assert_eq!(
            (game(&app).gen_input.clone(), game(&app).fast_forward),
            (None, None)
        );
        press(&mut app, letter("g"));
        for digit in ["9", "9", "9"] {
            press(&mut app, letter(digit));
        }
        press(&mut app, Key::Enter); // far enough ahead that one frame cannot reach it
        assert_eq!(game(&app).fast_forward, Some(999));
        press(&mut app, Key::Escape); // cancels the fast-forward, does not quit
        assert_eq!(game(&app).fast_forward, None);
        assert!(app.should_exit().is_none());

        press(&mut app, Key::Escape); // nothing left to cancel: quit
        assert!(app.should_exit().is_some());
    }

    #[test]
    fn n_and_e_stop_fast_forward() {
        let dir = temp_dir("stop-fast-forward");
        let mut app = test_app::<Garden>(&dir, Duration::ZERO);
        let step_of = |hz: f64| Duration::from_secs_f64(1.0 / hz);
        let timestep = |app: &App| app.world().resource::<Time<Fixed>>().timestep();

        press(&mut app, Key::ArrowUp);
        assert_eq!(timestep(&app), step_of(180.0));
        let before = (game(&app).generation, game(&app).countdown);
        app.world_mut().resource_mut::<Game<Garden>>().fast_forward = Some(999);
        press(&mut app, letter("n"));
        assert_eq!(game(&app).fast_forward, None);
        assert_eq!(timestep(&app), step_of(TICKS_PER_SECOND));
        assert_eq!((game(&app).generation, game(&app).countdown), before);

        app.world_mut().resource_mut::<Game<Garden>>().fast_forward = Some(999);
        press(&mut app, letter("e"));
        assert_eq!(game(&app).fast_forward, None);
        assert_eq!((game(&app).generation, game(&app).countdown), before);
    }

    #[test]
    fn fast_forward_saves_an_evolve_round_at_once() {
        let dir = temp_dir("autosave-fast");
        let mut app = test_app::<Garden>(&dir, Duration::ZERO);
        set_before_evolve(&mut app, Some(EVOLVE_INTERVAL + 5));
        app.update(); // the one remaining tick ends the round; the target is still ahead
        assert_settled_evolve_save(&dir);
        assert_eq!(game(&app).fast_forward, Some(EVOLVE_INTERVAL + 5));
    }

    #[test]
    fn no_autosave_saves_no_evolve_round() {
        let dir = temp_dir("no-autosave");
        // Fast-forwarding, then at normal speed: the two systems that save.
        let two_ticks = Duration::from_secs_f64(2.5 / TICKS_PER_SECOND);
        for (frame, target) in [
            (Duration::ZERO, Some(EVOLVE_INTERVAL + 5)),
            (two_ticks, None),
        ] {
            let mut app = test_app::<Garden>(&dir, frame);
            app.insert_resource(NoAutosave);
            set_before_evolve(&mut app, target);
            for _ in 0..4 {
                if game(&app).generation == EVOLVE_INTERVAL {
                    break;
                }
                app.update();
            }
            assert_eq!(game(&app).generation, EVOLVE_INTERVAL);
            assert_eq!(last_save::<Garden>(&dir), None);
        }
    }

    #[test]
    fn fixed_ticks_wait_while_fast_forwarding() {
        let dir = temp_dir("gate");
        // Each frame has clock for two fixed ticks. Without the gate they would run first, end
        // the round, and play a tick of the target round before the fast-forward could stop.
        let mut app = test_app::<Garden>(&dir, Duration::from_secs_f64(2.5 / TICKS_PER_SECOND));
        app.update(); // starts the clock
        {
            let mut game = app.world_mut().resource_mut::<Game<Garden>>();
            game.countdown = 1;
            game.fast_forward = Some(game.generation + 1);
        }
        let target = game(&app).generation + 1;
        app.update();
        assert_eq!(
            (game(&app).generation, game(&app).fast_forward),
            (target, None)
        );
        assert_eq!(game(&app).countdown, ROUND_TICKS);
    }

    #[test]
    fn normal_speed_saves_an_evolve_round_before_the_next_tick() {
        let dir = temp_dir("autosave-fixed");
        // Two and a half ticks of clock per frame: the frame that ends the round also plays a
        // tick of the next one, and the save must have been written in between.
        let mut app = test_app::<Garden>(&dir, Duration::from_secs_f64(2.5 / TICKS_PER_SECOND));
        set_before_evolve(&mut app, None);
        for _ in 0..4 {
            if game(&app).generation == EVOLVE_INTERVAL {
                break;
            }
            app.update();
        }
        assert_eq!(game(&app).generation, EVOLVE_INTERVAL);
        assert!(game(&app).countdown < ROUND_TICKS); // the next round has started in the game...
        assert!(game(&app).populations[0].species()[0].fitness.is_nan());
        assert_settled_evolve_save(&dir); // ...but not in the save
    }

    /// A two-sided game in mid-round: scores, tallies and a best round on the left.
    fn pair_game() -> Game<Pair> {
        let mut game = Game::<Pair>::new(1);
        game.world.scores = vec![5, -1, 9, 7, 2];
        game.world.tallies = vec![1, 0, 2, 4, 0];
        game.best_round = vec![Some((6, 2)), None];
        game
    }

    fn specimen_0(population: &Population<f32>) -> Vec<f32> {
        population.species()[0]
            .ann()
            .genome()
            .iter()
            .map(|n| n.weight())
            .collect()
    }

    fn load(file: &Path) -> Population<f32> {
        Population::load_from_file(file).unwrap()
    }

    /// The names of what is directly in `dir`, sorted.
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Each file directly in `dir` with its bytes, by name.
    fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
        names(dir)
            .into_iter()
            .map(|name| {
                let bytes = std::fs::read(dir.join(&name)).unwrap();
                (name, bytes)
            })
            .collect()
    }

    #[test]
    fn a_two_sided_hud_names_each_side() {
        let mut game = pair_game();
        let lines = vec![
            format!("Generation 0   Countdown {ROUND_TICKS}"),
            "Lefts this round 3   Best round 6 (gen 2)".to_string(),
            "Top 3 left (gold, silver, bronze)   2: 9   0: 5".to_string(),
            "Rights this round 4   Best round -".to_string(),
            "Top 3 right (gold, silver, bronze)   0: 7   1: 2".to_string(),
            String::new(),
        ];
        assert_eq!(hud_lines(&game), lines);

        // As spawned and shown: one span per line, the status line last.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let mut shown = pair_game();
        shown.fast_forward = Some(9);
        app.insert_resource(shown)
            .add_systems(Startup, spawn_hud::<Pair>)
            .add_systems(Update, hud::<Pair>);
        app.update();
        let block = app
            .world_mut()
            .query_filtered::<&ChildOf, With<HudLine>>()
            .iter(app.world())
            .next()
            .unwrap()
            .parent();
        let spans: Vec<String> = app
            .world()
            .get::<Children>(block)
            .unwrap()
            .iter()
            .map(|span| app.world().get::<TextSpan>(span).unwrap().0.clone())
            .collect();
        let mut expected: Vec<String> = lines[..5]
            .iter()
            .enumerate()
            .map(|(i, line)| match i {
                0 => line.clone(),
                _ => format!("\n{line}"),
            })
            .collect();
        expected.push(format!(
            "\nFast-forward → gen 9 (now gen 0, {ROUND_TICKS} ticks to next gen)"
        ));
        assert_eq!(spans, expected);

        // Other counts: side 1's specimen 0 is actor 5, and actor 3 is a left one.
        game.adopt(vec![Population::new(5, 2, 1), Population::new(2, 1, 1)])
            .unwrap();
        game.world.scores[5] = 7;
        game.world.scores[3] = 4;
        assert_eq!(
            hud_lines(&game)[4],
            "Top 3 right (gold, silver, bronze)   0: 7"
        );
        assert_eq!(
            hud_lines(&game)[2],
            "Top 3 left (gold, silver, bronze)   3: 4"
        );
    }

    #[test]
    fn a_two_sided_table_has_a_block_per_side() {
        assert_eq!(
            scores_table(&pair_game()),
            [
                format!("Scores, generation 0, {ROUND_TICKS} ticks left"),
                "left".to_string(),
                "rank  specimen  score  lefts    rank  specimen  score  lefts".to_string(),
                "   1         2      9      2       3         1     -1      0".to_string(),
                "   2         0      5      1".to_string(),
                String::new(),
                "right".to_string(),
                "rank  specimen  score  right    rank  specimen  score  right".to_string(),
                "   1         0      7      4       2         1      2      0".to_string(),
            ]
            .join("\n")
        );
    }

    #[test]
    fn fighter_scores_table_aligns_short_column_heading_and_wide_scores() {
        let mut game = Game::<Arena>::new(1);
        game.world.pandas[4].score = 33;
        game.world.pandas[4].hits = 1;
        let table = scores_table(&game);
        let rows: Vec<&str> = table.lines().collect();
        assert_eq!(rows.len(), 2 + Arena::SIDES[0].actors.div_ceil(2));
        assert_eq!(
            rows[1],
            "rank  specimen  score   hits    rank  specimen  score   hits"
        );
        assert_eq!(rows[1].len(), rows[2].len());
        assert!(rows[2].starts_with("   1         4     33      1    "));

        // A 6-character score widens the score column across header and rows so columns stay aligned.
        game.world.pandas[0].score = -10_010;
        let wide: Vec<String> = scores_table(&game).lines().map(String::from).collect();
        assert_eq!(
            wide[1],
            "rank  specimen   score   hits    rank  specimen   score   hits"
        );
        assert!(wide[2..].iter().all(|row| row.len() == wide[1].len()));
    }

    #[test]
    fn row_budgets_share_fairly_across_sides() {
        assert_eq!(row_budgets(&[], 28), Vec::<usize>::new());
        assert_eq!(row_budgets(&[20, 8], 28), vec![20, 8]);
        assert_eq!(row_budgets(&[75, 20], 28), vec![14, 14]);
        assert_eq!(row_budgets(&[75, 5], 28), vec![23, 5]);
        assert_eq!(row_budgets(&[0, 10], 5), vec![0, 5]);
        assert_eq!(row_budgets(&[10, 10, 10], 28), vec![10, 9, 9]);
    }

    #[test]
    fn default_reef_scores_table_shows_every_fish_and_large_reef_fits() {
        let default_reef = Game::<Lagoon>::new(1);
        let table = scores_table(&default_reef);
        assert!(!table.contains("more"));
        assert!(table.contains("\nprey\n"));
        assert!(table.contains("\nhunters\n"));
        // 1 title + (1 name + 1 header + 20 rows) + 1 blank + (1 name + 1 header + 8 rows) = 34
        assert_eq!(table.lines().count(), 34);

        let max_reef = Game::<Lagoon>::start(&[200, 200], WORLD_SIZE, 1);
        let table = scores_table(&max_reef);
        let hidden = 200 - (MAX_SCORE_ROWS / 2) * 2;
        assert_eq!(table.matches(&format!("... {hidden} more")).count(), 2);
        // 1 title + 2 * (1 name + 1 header + 14 rows + 1 footer) + 1 blank = 36 (fits above controls)
        assert_eq!(table.lines().count(), 36);
    }

    #[test]
    fn scores_table_caps_large_populations_across_sides() {
        // Two large sides split MAX_SCORE_ROWS evenly so both stay visible.
        let mut game = Game::<Pair>::new(1);
        game.adopt(vec![Population::new(150, 2, 1), Population::new(40, 1, 1)])
            .unwrap();
        let table = scores_table(&game);
        let per_side = MAX_SCORE_ROWS / 2;
        assert_eq!(table.matches("... ").count(), 2);
        assert!(table.contains(&format!("... {} more", 150 - per_side * 2)));
        assert!(table.contains(&format!("... {} more", 40 - per_side * 2)));
        assert_eq!(table.lines().count(), 8 + MAX_SCORE_ROWS);

        // When one side fits easily, the other gets the remaining row budget.
        game.adopt(vec![Population::new(150, 2, 1), Population::new(10, 1, 1)])
            .unwrap();
        let table = scores_table(&game);
        let right_rows = 5;
        let left_shown = (MAX_SCORE_ROWS - right_rows) * 2;
        assert!(table.contains(&format!("... {} more", 150 - left_shown)));
        assert_eq!(table.matches("... ").count(), 1);
        assert_eq!(table.lines().count(), 7 + MAX_SCORE_ROWS);
    }

    #[test]
    fn scores_panel_toggles_with_t_and_updates_live() {
        let dir = temp_dir("scores-panel");
        let mut app = test_app::<Pair>(&dir, Duration::ZERO);
        app.add_systems(Startup, spawn_hud::<Pair>)
            .add_systems(Update, scores_panel::<Pair>.after(Simulation));
        app.update();

        let panel = app
            .world_mut()
            .query::<(Entity, &Panel)>()
            .iter(app.world())
            .find_map(|(e, p)| (*p == Panel::Scores).then_some(e))
            .unwrap();
        let state = |app: &App| {
            (
                *app.world().get::<Visibility>(panel).unwrap(),
                app.world().get::<Text>(panel).unwrap().0.clone(),
            )
        };

        // Starts hidden and is not rewritten while hidden.
        assert_eq!(state(&app), (Visibility::Hidden, String::new()));
        app.world_mut().resource_mut::<Game<Pair>>().world.scores[0] = 42;
        app.update();
        assert_eq!(state(&app), (Visibility::Hidden, String::new()));

        // Pressing T shows the panel with the live table on the same frame.
        press(&mut app, letter("t"));
        let expected = scores_table(app.world().resource::<Game<Pair>>());
        assert_eq!(state(&app), (Visibility::Inherited, expected));

        // While open, score changes on either side update the panel dynamically.
        app.world_mut().resource_mut::<Game<Pair>>().world.scores[4] = 99;
        app.update();
        let updated = scores_table(app.world().resource::<Game<Pair>>());
        assert_eq!(state(&app), (Visibility::Inherited, updated.clone()));

        // Holding T (OS key repeat) does not flicker the panel shut.
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::F24,
            logical_key: letter("t"),
            state: ButtonState::Pressed,
            text: None,
            repeat: true,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(state(&app), (Visibility::Inherited, updated.clone()));

        // Pressing T again hides the panel and stops rewriting its text.
        press(&mut app, letter("t"));
        app.world_mut().resource_mut::<Game<Pair>>().world.scores[4] = 123;
        app.update();
        assert_eq!(state(&app), (Visibility::Hidden, updated));
    }

    #[test]
    fn a_two_sided_save_is_one_folder() {
        let dir = temp_dir("two-sided").join("not-yet");
        let stem = save_stem("2026-12-07T10h00m00s", 10);
        let mut game = Game::<Pair>::new(1);
        for settled in &mut game.settled {
            *settled = evolved(settled.clone(), 1);
        }
        assert_eq!(save_as(&dir, &stem, &game), Ok(dir.join(&stem)));
        assert_eq!(names(&dir.join(&stem)), ["left.bc", "right.bc"]);
        assert_eq!(names(&dir), [stem.as_str()]);

        // L reads it back, every side.
        let mut app = test_app::<Pair>(&dir, Duration::ZERO);
        {
            let mut live = app.world_mut().resource_mut::<Game<Pair>>();
            live.generation = 77;
            for side in 0..Pair::SIDES.len() {
                assert_ne!(
                    specimen_0(&live.populations[side]),
                    specimen_0(&game.settled[side])
                );
            }
        }
        press(&mut app, letter("l"));
        let live = app.world().resource::<Game<Pair>>();
        assert_eq!(live.generation, 10);
        for (side, named) in Pair::SIDES.iter().enumerate() {
            let saved = specimen_0(&load(&dir.join(&stem).join(format!("{}.bc", named.name))));
            assert_eq!(specimen_0(&live.populations[side]), saved);
            assert_eq!(specimen_0(&live.settled[side]), saved);
        }

        // The clock's save is named by the settled generation, not the live one.
        game.generation = 17;
        let clock_dir = dir.join("by-the-clock"); // alone, so the machine's date decides nothing
        let latest = save_to(&clock_dir, &game).unwrap();
        assert!(
            latest
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("_Population-gen000010"),
            "{}",
            latest.display()
        );
        // And `L` knows the clock's name for a save.
        assert_eq!(last_save::<Pair>(&clock_dir), Some(latest));

        // One side: a file, as ever.
        let bees = Game::<Garden>::new(1);
        assert_eq!(
            save_as(&dir, &stem, &bees),
            Ok(dir.join("2026-12-07T10h00m00s_Population-gen000010.bc"))
        );
        assert!(dir.join(format!("{stem}.bc")).is_file());
    }

    #[test]
    fn a_two_sided_save_holds_the_settled_brains_of_both_sides() {
        let dir = temp_dir("two-sided-mid-round");
        let mut game = Game::<Pair>::new(1);
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
        game.world.scores = vec![5, -1, 9, 7, 2];
        assert!(game.step()); // an evolve round: the settled copies hold scored brains
        game.play_tick(); // the live populations now hold trials
        for population in &mut game.populations {
            assert!(population.species()[0].fitness.is_nan());
            // The engine may have proposed no change: make one.
            let live = &mut population.species_mut()[0];
            *live = Specimen::new(live.input_size(), live.output_size());
        }
        let folder = save_as(&dir, &save_stem("2026-12-07T10h00m00s", 10), &game).unwrap();
        for (side, named) in Pair::SIDES.iter().enumerate() {
            let saved = specimen_0(&load(&folder.join(format!("{}.bc", named.name))));
            assert_eq!(saved, specimen_0(&game.settled[side]));
            assert_ne!(saved, specimen_0(&game.populations[side]));
        }
    }

    #[test]
    fn a_taken_name_is_left_alone() {
        let dir = temp_dir("taken");
        let [s1, s2, s3, s4] = [10, 20, 30, 40].map(|g| save_stem("2026-12-07T10h00m00s", g));
        let game = Game::<Pair>::new(1);
        let other = Game::<Pair>::new(2);
        assert_ne!(specimen_0(&other.settled[0]), specimen_0(&game.settled[0]));

        // By a whole save.
        let first = save_as(&dir, &s1, &game).unwrap();
        let saved = contents(&first);
        let err = save_as(&dir, &s1, &other).unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(contents(&first), saved);

        // By a folder lacking a side's file.
        let lacking = dir.join(&s2);
        std::fs::create_dir(&lacking).unwrap();
        std::fs::write(lacking.join("left.bc"), &saved[0].1).unwrap();
        assert!(save_as(&dir, &s2, &game).is_err());
        assert_eq!(contents(&lacking), saved[..1].to_vec());

        // By an empty folder.
        std::fs::create_dir(dir.join(&s3)).unwrap();
        assert!(save_as(&dir, &s3, &game).is_err());
        assert!(names(&dir.join(&s3)).is_empty());

        // By an empty folder made after staging: a bare rename would replace it.
        let staged = stage(&dir, &s4, &game).unwrap();
        std::fs::create_dir(dir.join(&s4)).unwrap();
        assert!(staged.is_dir());
        let err = publish(&staged, &dir.join(&s4)).unwrap_err();
        assert!(err.contains("already exists"), "{err}");
        assert!(names(&dir.join(&s4)).is_empty());
        assert!(!staged.exists());

        assert!(names(&dir).iter().all(|name| !name.ends_with(".tmp")));
    }

    #[test]
    fn a_staging_folder_already_there_is_left_alone() {
        let dir = temp_dir("staging-taken");
        let stem = save_stem("2026-12-07T10h00m00s", 10);
        let staging = format!("{stem}.{}.tmp", std::process::id());
        std::fs::create_dir(dir.join(&staging)).unwrap();
        std::fs::write(dir.join(&staging).join("left.bc"), b"plain").unwrap();
        assert!(save_as(&dir, &stem, &Game::<Pair>::new(1)).is_err());
        assert_eq!(names(&dir), [staging.as_str()]);
        assert_eq!(names(&dir.join(&staging)), ["left.bc"]);
        assert_eq!(
            std::fs::read(dir.join(&staging).join("left.bc")).unwrap(),
            b"plain"
        );
    }

    #[test]
    fn only_whole_saves_of_the_right_kind_are_loaded() {
        let [a, b, c, d, e] = ["10", "11", "12", "13", "15"]
            .map(|h| save_stem(&format!("2026-12-07T{h}h00m00s"), 10));
        let dir = temp_dir("kinds");
        let game = Game::<Pair>::new(1);
        save_as(&dir, &a, &game).unwrap();
        for folder in [
            format!("{b}.123.tmp"),
            format!("{b}.bc"),
            "zzz-backup_Population-gen000010".to_string(),
            "2026-12-07T14h00m00s_Population-gen10".to_string(),
        ] {
            std::fs::create_dir(dir.join(folder)).unwrap();
        }
        std::fs::write(dir.join(format!("{c}.bc")), b"plain").unwrap();
        std::fs::write(dir.join(&d), b"plain").unwrap();
        assert_eq!(last_save::<Pair>(&dir), Some(dir.join(&a)));
        #[cfg(unix)]
        {
            // A link named as a save, even to a whole one, is not a save.
            let link = dir.join(save_stem("2026-12-07T16h00m00s", 10));
            std::os::unix::fs::symlink(dir.join(&a), &link).unwrap();
            assert_eq!(last_save::<Pair>(&dir), Some(dir.join(&a)));
            std::fs::remove_file(&link).unwrap();
        }

        // A newest save that is not whole, or whose sides disagree, changes nothing.
        let newest = dir.join(&e);
        std::fs::create_dir(&newest).unwrap();
        std::fs::copy(dir.join(&a).join("left.bc"), newest.join("left.bc")).unwrap();
        let mut other = Game::<Pair>::new(2);
        other.generation = 5;
        let state = |game: &Game<Pair>| {
            let brains: Vec<_> = (0..Pair::SIDES.len())
                .map(|s| {
                    (
                        specimen_0(&game.populations[s]),
                        specimen_0(&game.settled[s]),
                    )
                })
                .collect();
            (game.generation, brains)
        };
        let before = state(&other);
        let err = load_last(&dir, &mut other).unwrap_err();
        assert!(err.contains("right.bc"), "{err}");
        assert_eq!(state(&other), before);

        // A side that is not a file (a folder here) is not opened.
        std::fs::create_dir(newest.join("right.bc")).unwrap();
        let err = load_last(&dir, &mut other).unwrap_err();
        assert!(
            err.contains("right.bc") && err.contains("not a file"),
            "{err}"
        );
        assert_eq!(state(&other), before);
        std::fs::remove_dir(newest.join("right.bc")).unwrap();

        std::fs::write(newest.join("right.bc"), b"garbage").unwrap();
        let err = load_last(&dir, &mut other).unwrap_err();
        assert!(err.contains("right.bc"), "{err}");
        assert_eq!(state(&other), before);

        for (side, counter) in [(0, 1), (1, 2)] {
            let population = evolved(game.settled[side].clone(), counter);
            let file = newest.join(format!("{}.bc", Pair::SIDES[side].name));
            population.save_to_file(&file).unwrap();
        }
        let err = load_last(&dir, &mut other).unwrap_err();
        assert!(
            err.contains(&format!("Refused '{}'", newest.display())),
            "{err}"
        );
        assert_eq!(state(&other), before);

        // One side: a folder named `*.bc` is not a save.
        let dir = temp_dir("kinds-one-side");
        std::fs::create_dir(dir.join(format!("{d}.bc"))).unwrap();
        std::fs::write(dir.join(format!("{a}.bc")), b"plain").unwrap();
        assert_eq!(last_save::<Garden>(&dir), Some(dir.join(format!("{a}.bc"))));
    }

    #[test]
    fn render_folders_are_per_mode_then_per_side() {
        assert_eq!(render_dir::<Garden>(0), "tmp/bees/");
        assert_eq!(
            (render_dir::<Pair>(0), render_dir::<Pair>(1)),
            ("tmp/pair/left/".into(), "tmp/pair/right/".into())
        );
    }

    #[test]
    fn key_capture_suppresses_fly_keys_and_tracks_gen_input() {
        let dir = temp_dir("key-capture-minds");
        let mut app = test_app::<Garden>(&dir, Duration::ZERO);
        app.insert_resource(KeyCapture {
            suppress_fly_keys: true,
            ..default()
        });

        press(&mut app, letter("e"));
        press(&mut app, letter("s"));
        assert_eq!(game(&app).fast_forward, None);
        assert_eq!(last_save::<Garden>(&dir), None);

        app.world_mut().resource_mut::<Game<Garden>>().gen_input = Some(String::from("5"));
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyE,
            logical_key: letter("e"),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(game(&app).gen_input, None);
        assert_eq!(game(&app).fast_forward, None);
        assert!(app.world().resource::<KeyCapture>().gen_input_handled);

        app.world_mut()
            .resource_mut::<KeyCapture>()
            .suppress_fly_keys = false;
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyG,
            logical_key: letter("g"),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyF,
            logical_key: letter("f"),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert_eq!(game(&app).gen_input, None);
        assert!(app.world().resource::<KeyCapture>().gen_input_handled);
    }

    fn enqueue_key(app: &mut App, key: Key, repeat: bool) {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::F24,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
    }

    #[test]
    fn m_returns_to_menu_and_respects_repeat_and_gen_input() {
        let dir = temp_dir("return-to-menu");
        let mut app = test_app::<Garden>(&dir, Duration::ZERO);

        enqueue_key(&mut app, letter("m"), true);
        app.update();
        assert!(!app.world().resource::<ReturnToMenu>().is_requested());
        assert!(app.should_exit().is_none());

        app.world_mut().resource_mut::<Game<Garden>>().gen_input = Some("12".into());
        press(&mut app, letter("m"));
        assert!(!app.world().resource::<ReturnToMenu>().is_requested());
        assert!(app.should_exit().is_none());

        app.world_mut().resource_mut::<Game<Garden>>().gen_input = None;
        press(&mut app, letter("m"));
        assert!(app.world().resource::<ReturnToMenu>().is_requested());
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn escape_overrides_m_in_both_orders_across_all_modal_states() {
        let dir = temp_dir("m-vs-esc");
        for order in [[letter("m"), Key::Escape], [Key::Escape, letter("m")]] {
            let mut app = test_app::<Garden>(&dir, Duration::ZERO);
            for key in &order {
                enqueue_key(&mut app, key.clone(), false);
            }
            app.update();
            assert!(!app.world().resource::<ReturnToMenu>().is_requested());
            assert_eq!(app.should_exit(), Some(AppExit::Success));

            let mut app = test_app::<Garden>(&dir, Duration::ZERO);
            app.world_mut().resource_mut::<Game<Garden>>().gen_input = Some("7".into());
            for key in &order {
                enqueue_key(&mut app, key.clone(), false);
            }
            app.update();
            assert_eq!(game(&app).gen_input, None);
            assert!(!app.world().resource::<ReturnToMenu>().is_requested());
            assert!(app.should_exit().is_none());

            let mut app = test_app::<Garden>(&dir, Duration::ZERO);
            app.world_mut().resource_mut::<Game<Garden>>().fast_forward = Some(999);
            for key in &order {
                enqueue_key(&mut app, key.clone(), false);
            }
            app.update();
            assert_eq!(game(&app).fast_forward, None);
            assert!(!app.world().resource::<ReturnToMenu>().is_requested());
            assert!(app.should_exit().is_none());

            let mut app = test_app::<Garden>(&dir, Duration::ZERO);
            app.insert_resource(KeyCapture {
                consume_escape: true,
                ..default()
            });
            for key in &order {
                enqueue_key(&mut app, key.clone(), false);
            }
            app.update();
            assert!(!app.world().resource::<ReturnToMenu>().is_requested());
            assert!(app.should_exit().is_none());
        }
    }
}
