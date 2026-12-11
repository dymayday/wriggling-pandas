#[cfg(any(not(unix), test))]
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

#[cfg(any(not(unix), test))]
use bevy::app::AppExit;
use bevy::math::{UVec2, Vec2};

use crate::bees::garden::Garden;
use crate::brains::arena::Nebula;
use crate::fighter::arena::Arena;
use crate::galebone::storm::StormArena;
use crate::game::default_counts;
use crate::gods::archipelago::Archipelago;
use crate::minds::abyss::Abyss;
use crate::reef::lagoon::{FISH_PER_SIDE, Lagoon};
use crate::sumo::platform::{
    BOTS, BOUT_TICKS, BOUT_TICKS_RANGE, PLATFORM_RADIUS, Platform, RADII, board_for,
};
use crate::world::{WORLD_SIZE, World};

pub const MENU_ARGS_ENV: &str = "WRIGGLING_PANDAS_MENU_ARGS";
pub const MENU_SIZE_ENV: &str = "WRIGGLING_PANDAS_MENU_SIZE";
#[cfg(not(unix))]
pub const HANDOFF_FILE_ENV: &str = "WRIGGLING_PANDAS_HANDOFF_FILE";

pub const TRANSITION_CLEARED_ENVS: &[&str] = &[
    MENU_SIZE_ENV,
    "WRIGGLING_PANDAS_SHOT",
    "WRIGGLING_PANDAS_GEN",
    "WRIGGLING_PANDAS_TICKS",
    "WRIGGLING_PANDAS_BURST",
    "WRIGGLING_PANDAS_SEED",
    "WRIGGLING_PANDAS_LOAD",
    "WRIGGLING_PANDAS_GEN_LABEL",
];

pub const SUGGESTED_BOARDS: [(u32, u32); 7] = [
    (960, 540),
    (1280, 720),
    (1600, 900),
    (1920, 1080),
    (2560, 1440),
    (3200, 1800),
    (3840, 2160),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Fighter,
    Bees,
    Reef,
    Sumo,
    Brains,
    Gods,
    Minds,
    Galebone,
}

impl Mode {
    pub const ALL: [Self; 8] = [
        Self::Fighter,
        Self::Bees,
        Self::Reef,
        Self::Sumo,
        Self::Brains,
        Self::Gods,
        Self::Minds,
        Self::Galebone,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Fighter => Arena::NAME,
            Self::Bees => Garden::NAME,
            Self::Reef => Lagoon::NAME,
            Self::Sumo => Platform::NAME,
            Self::Brains => Nebula::NAME,
            Self::Gods => Archipelago::NAME,
            Self::Minds => Abyss::NAME,
            Self::Galebone => StormArena::NAME,
        }
    }

    pub fn from_name(word: &str) -> Option<Self> {
        match word {
            Arena::NAME => Some(Self::Fighter),
            Garden::NAME => Some(Self::Bees),
            Lagoon::NAME => Some(Self::Reef),
            Platform::NAME => Some(Self::Sumo),
            Nebula::NAME => Some(Self::Brains),
            Archipelago::NAME => Some(Self::Gods),
            Abyss::NAME => Some(Self::Minds),
            StormArena::NAME => Some(Self::Galebone),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&candidate| candidate == self)
            .unwrap_or(0)
    }

    pub fn stepped(self, delta: isize) -> Self {
        let len = Self::ALL.len() as isize;
        let next = (self.index() as isize + delta).rem_euclid(len) as usize;
        Self::ALL[next]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReefConfig {
    pub prey: usize,
    pub hunters: usize,
    pub size: UVec2,
}

impl Default for ReefConfig {
    fn default() -> Self {
        Self {
            prey: Lagoon::SIDES[0].actors,
            hunters: Lagoon::SIDES[1].actors,
            size: WORLD_SIZE.as_uvec2(),
        }
    }
}

impl ReefConfig {
    pub fn counts(&self) -> Vec<usize> {
        vec![self.prey, self.hunters]
    }

    pub fn board_size(&self) -> Vec2 {
        self.size.as_vec2()
    }

    pub fn scaled_counts_for_board(size: UVec2) -> (usize, usize) {
        let most = Lagoon::SIDES
            .iter()
            .map(|side| *FISH_PER_SIDE.end() as f32 / side.actors as f32)
            .fold(f32::MAX, f32::min);
        let scale =
            ((size.x as f64 * size.y as f64) as f32 / WORLD_SIZE.element_product()).min(most);
        let prey = (Lagoon::SIDES[0].actors as f32 * scale)
            .round()
            .clamp(*FISH_PER_SIDE.start() as f32, *FISH_PER_SIDE.end() as f32)
            as usize;
        let hunters = (Lagoon::SIDES[1].actors as f32 * scale)
            .round()
            .clamp(*FISH_PER_SIDE.start() as f32, *FISH_PER_SIDE.end() as f32)
            as usize;
        (prey, hunters)
    }

    pub fn stepped_board(&self, delta: isize) -> Option<UVec2> {
        if delta == 0 {
            return None;
        }
        if let Some(index) = SUGGESTED_BOARDS
            .iter()
            .position(|&(w, h)| UVec2::new(w, h) == self.size)
        {
            let target = index.checked_add_signed(delta)?;
            return SUGGESTED_BOARDS.get(target).map(|&(w, h)| UVec2::new(w, h));
        }
        let area = self.size.x as u64 * self.size.y as u64;
        if delta < 0 {
            SUGGESTED_BOARDS
                .iter()
                .rev()
                .find(|&&(w, h)| (w as u64) * (h as u64) < area)
                .map(|&(w, h)| UVec2::new(w, h))
        } else {
            SUGGESTED_BOARDS
                .iter()
                .find(|&&(w, h)| (w as u64) * (h as u64) > area)
                .map(|&(w, h)| UVec2::new(w, h))
        }
    }

    pub fn can_step_board(&self, delta: isize) -> bool {
        self.stepped_board(delta).is_some()
    }

    pub fn step_board(&mut self, delta: isize) -> bool {
        let Some(next) = self.stepped_board(delta) else {
            return false;
        };
        self.size = next;
        true
    }

    pub fn adjust_prey(&mut self, delta: isize) -> bool {
        let next = clamp_usize_delta(
            self.prey,
            delta,
            *FISH_PER_SIDE.start(),
            *FISH_PER_SIDE.end(),
        );
        if next == self.prey {
            return false;
        }
        self.prey = next;
        true
    }

    pub fn adjust_hunters(&mut self, delta: isize) -> bool {
        let next = clamp_usize_delta(
            self.hunters,
            delta,
            *FISH_PER_SIDE.start(),
            *FISH_PER_SIDE.end(),
        );
        if next == self.hunters {
            return false;
        }
        self.hunters = next;
        true
    }

    pub fn apply_density_counts(&mut self) -> bool {
        let (prey, hunters) = Self::scaled_counts_for_board(self.size);
        if (self.prey, self.hunters) == (prey, hunters) {
            return false;
        }
        self.prey = prey;
        self.hunters = hunters;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SumoConfig {
    pub bots: usize,
    pub radius: f32,
    pub bout_ticks: u32,
}

impl Default for SumoConfig {
    fn default() -> Self {
        Self {
            bots: Platform::SIDES[0].actors,
            radius: PLATFORM_RADIUS,
            bout_ticks: BOUT_TICKS,
        }
    }
}

impl SumoConfig {
    pub fn counts(&self) -> Vec<usize> {
        vec![self.bots]
    }

    pub fn board(&self) -> Vec2 {
        board_for(self.radius)
    }

    pub fn adjust_bots(&mut self, delta: isize) -> bool {
        let next = clamp_usize_delta(self.bots, delta, *BOTS.start(), *BOTS.end());
        if next == self.bots {
            return false;
        }
        self.bots = next;
        true
    }

    pub fn adjust_radius(&mut self, delta: f32) -> bool {
        let next = (self.radius + delta).clamp(*RADII.start(), *RADII.end());
        if (next - self.radius).abs() < f32::EPSILON {
            return false;
        }
        self.radius = next;
        true
    }

    pub fn adjust_bout(&mut self, delta: i32) -> bool {
        let min = *BOUT_TICKS_RANGE.start() as i64;
        let max = *BOUT_TICKS_RANGE.end() as i64;
        let next = (self.bout_ticks as i64 + delta as i64).clamp(min, max) as u32;
        if next == self.bout_ticks {
            return false;
        }
        self.bout_ticks = next;
        true
    }
}

fn clamp_usize_delta(value: usize, delta: isize, min: usize, max: usize) -> usize {
    value.saturating_add_signed(delta).clamp(min, max)
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaunchSpec {
    Fighter,
    Bees,
    Reef(ReefConfig),
    Sumo(SumoConfig),
    Brains,
    Gods,
    Minds,
    Galebone,
}

impl LaunchSpec {
    pub const fn mode(&self) -> Mode {
        match self {
            Self::Fighter => Mode::Fighter,
            Self::Bees => Mode::Bees,
            Self::Reef(_) => Mode::Reef,
            Self::Sumo(_) => Mode::Sumo,
            Self::Brains => Mode::Brains,
            Self::Gods => Mode::Gods,
            Self::Minds => Mode::Minds,
            Self::Galebone => Mode::Galebone,
        }
    }

    pub fn to_args(&self) -> Vec<String> {
        match self {
            Self::Fighter => vec![Mode::Fighter.name().to_string()],
            Self::Bees => vec![Mode::Bees.name().to_string()],
            Self::Reef(cfg) => vec![
                Mode::Reef.name().to_string(),
                "--size".to_string(),
                format!("{}x{}", cfg.size.x, cfg.size.y),
                "--prey".to_string(),
                cfg.prey.to_string(),
                "--hunters".to_string(),
                cfg.hunters.to_string(),
            ],
            Self::Sumo(cfg) => vec![
                Mode::Sumo.name().to_string(),
                "--bots".to_string(),
                cfg.bots.to_string(),
                "--radius".to_string(),
                cfg.radius.to_string(),
                "--bout".to_string(),
                cfg.bout_ticks.to_string(),
            ],
            Self::Brains => vec![Mode::Brains.name().to_string()],
            Self::Gods => vec![Mode::Gods.name().to_string()],
            Self::Minds => vec![Mode::Minds.name().to_string()],
            Self::Galebone => vec![Mode::Galebone.name().to_string()],
        }
    }

    pub fn cli_preview(&self) -> String {
        self.to_args().join(" ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CliCommand {
    Menu,
    Run {
        spec: LaunchSpec,
        show_reef_suggestions: bool,
    },
}

pub fn parse_cli(args: &[String]) -> Result<CliCommand, String> {
    let Some((word, options)) = args.split_first() else {
        return Ok(CliCommand::Menu);
    };
    let mode = Mode::from_name(word).ok_or_else(|| unknown_mode_error(word))?;
    match mode {
        Mode::Reef => {
            let config = reef_options(options)?;
            let show_reef_suggestions = !options.iter().any(|option| option == "--size");
            Ok(CliCommand::Run {
                spec: LaunchSpec::Reef(config),
                show_reef_suggestions,
            })
        }
        Mode::Sumo => {
            let config = sumo_options(options)?;
            Ok(CliCommand::Run {
                spec: LaunchSpec::Sumo(config),
                show_reef_suggestions: false,
            })
        }
        Mode::Fighter => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Fighter,
            show_reef_suggestions: false,
        }),
        Mode::Bees => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Bees,
            show_reef_suggestions: false,
        }),
        Mode::Brains => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Brains,
            show_reef_suggestions: false,
        }),
        Mode::Gods => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Gods,
            show_reef_suggestions: false,
        }),
        Mode::Minds => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Minds,
            show_reef_suggestions: false,
        }),
        Mode::Galebone => no_options(options).map(|()| CliCommand::Run {
            spec: LaunchSpec::Galebone,
            show_reef_suggestions: false,
        }),
    }
}

pub fn parse_menu_restore(raw: &str) -> Result<LaunchSpec, String> {
    let args: Vec<String> = raw.split_whitespace().map(String::from).collect();
    match parse_cli(&args)? {
        CliCommand::Run { spec, .. } => Ok(spec),
        CliCommand::Menu => Err("empty menu restore args".to_string()),
    }
}

fn unknown_mode_error(word: &str) -> String {
    let names = Mode::ALL
        .iter()
        .map(|m| m.name())
        .collect::<Vec<_>>()
        .join(", ");
    format!("Unknown mode '{word}'. Modes: {names}.")
}

fn no_options(options: &[String]) -> Result<(), String> {
    match options.first() {
        None => Ok(()),
        Some(option) => Err(format!(
            "Unknown option '{option}'. Only the reef and sumo modes take options."
        )),
    }
}

pub fn board_suggestions() -> String {
    let mut text = String::from(
        "No --size given: the reef starts on the default 960x540 board. Boards that fill the \
         window, with the default's fish per area up to 200 prey:\n",
    );
    for (width, height) in SUGGESTED_BOARDS {
        let (prey, hunters) = ReefConfig::scaled_counts_for_board(UVec2::new(width, height));
        let size = format!("{width}x{height}");
        text += &format!(
            "  cargo run --release -- reef --size {size:<9} --prey {prey:<3} --hunters {hunters}\n"
        );
    }
    text
}

fn reef_options(options: &[String]) -> Result<ReefConfig, String> {
    let mut counts = default_counts::<Lagoon>();
    let mut size = WORLD_SIZE.as_uvec2();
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
                .and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)))
                .ok_or_else(|| {
                    format!("'--size {value}' is not <width>x<height>, like 1920x1080.")
                })?;
            Lagoon::check_size(size.as_vec2())?;
        }
    }
    Ok(ReefConfig {
        prey: counts[0],
        hunters: counts[1],
        size,
    })
}

fn sumo_options(options: &[String]) -> Result<SumoConfig, String> {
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
    Ok(SumoConfig {
        bots: counts[0],
        radius,
        bout_ticks,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuArgsEnv {
    #[cfg(any(not(unix), test))]
    Inherit,
    Set(String),
    Clear,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandoffDirective {
    Launch(Vec<String>),
    Menu(Vec<String>),
}

impl HandoffDirective {
    fn transition(&self) -> (Vec<String>, MenuArgsEnv) {
        match self {
            Self::Launch(args) => (args.clone(), MenuArgsEnv::Clear),
            Self::Menu(prev_args) => {
                let menu_args = if prev_args.is_empty() {
                    MenuArgsEnv::Clear
                } else {
                    MenuArgsEnv::Set(prev_args.join(" "))
                };
                (Vec::new(), menu_args)
            }
        }
    }
}

pub fn build_handoff_command(
    exe: &Path,
    args: &[String],
    menu_args: &MenuArgsEnv,
    strip_launch_env: bool,
) -> Command {
    let mut cmd = Command::new(exe);
    cmd.args(args);
    match menu_args {
        #[cfg(any(not(unix), test))]
        MenuArgsEnv::Inherit => {}
        MenuArgsEnv::Set(val) => {
            cmd.env(MENU_ARGS_ENV, val);
        }
        MenuArgsEnv::Clear => {
            cmd.env_remove(MENU_ARGS_ENV);
        }
    }
    if strip_launch_env {
        for var in TRANSITION_CLEARED_ENVS {
            cmd.env_remove(var);
        }
    }
    cmd
}

#[cfg(any(unix, test))]
pub fn build_directive_command(exe: &Path, directive: &HandoffDirective) -> Command {
    let (args, menu_args) = directive.transition();
    build_handoff_command(exe, &args, &menu_args, true)
}

#[cfg(any(not(unix), test))]
impl HandoffDirective {
    pub fn encode(&self) -> String {
        let (kind, args) = match self {
            Self::Launch(args) => ("launch", args),
            Self::Menu(args) => ("menu", args),
        };
        let mut out = String::from(kind);
        for arg in args {
            out.push('\n');
            out.push_str(arg);
        }
        out.push('\n');
        out
    }

    pub fn decode(raw: &str) -> Result<Self, String> {
        let mut lines = raw.lines();
        let kind = lines
            .next()
            .ok_or_else(|| "handoff directive is empty".to_string())?;
        let args: Vec<String> = lines.map(String::from).collect();
        match kind {
            "launch" => {
                if args.is_empty() {
                    return Err("launch handoff directive has no mode".to_string());
                }
                Ok(Self::Launch(args))
            }
            "menu" => Ok(Self::Menu(args)),
            other => Err(format!("unknown handoff directive '{other}'")),
        }
    }
}

#[cfg(any(not(unix), test))]
struct FileCleanup<'a>(&'a Path);

#[cfg(any(not(unix), test))]
impl Drop for FileCleanup<'_> {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.0);
    }
}

#[cfg(any(not(unix), test))]
pub fn run_supervisor_with<F>(
    initial_args: Vec<String>,
    handoff_path: &Path,
    mut run_child: F,
) -> AppExit
where
    F: FnMut(&[String], &MenuArgsEnv, bool) -> Result<AppExit, String>,
{
    let _cleanup = FileCleanup(handoff_path);
    let mut current_args = initial_args;
    let mut menu_args = MenuArgsEnv::Inherit;
    let mut strip_launch_env = false;

    loop {
        if let Err(e) = std::fs::remove_file(handoff_path)
            && e.kind() != ErrorKind::NotFound
        {
            eprintln!(
                "Cannot clear handoff file '{}': {e}",
                handoff_path.display()
            );
            return AppExit::error();
        }

        let exit = match run_child(&current_args, &menu_args, strip_launch_env) {
            Ok(exit) => exit,
            Err(e) => {
                eprintln!("{e}");
                return AppExit::error();
            }
        };
        if !exit.is_success() {
            return exit;
        }

        let raw = match std::fs::read_to_string(handoff_path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == ErrorKind::NotFound => return AppExit::Success,
            Err(e) => {
                eprintln!(
                    "Cannot read handoff directive '{}': {e}",
                    handoff_path.display()
                );
                return AppExit::error();
            }
        };
        if let Err(e) = std::fs::remove_file(handoff_path)
            && e.kind() != ErrorKind::NotFound
        {
            eprintln!(
                "Cannot remove handoff file '{}': {e}",
                handoff_path.display()
            );
            return AppExit::error();
        }

        match HandoffDirective::decode(&raw) {
            Ok(directive) => {
                let (next_args, next_menu_args) = directive.transition();
                current_args = next_args;
                menu_args = next_menu_args;
                strip_launch_env = true;
            }
            Err(e) => {
                eprintln!("Invalid handoff directive: {e}");
                return AppExit::error();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    fn options(text: &str) -> Result<ReefConfig, String> {
        reef_options(&words(text))
    }

    fn sumo(text: &str) -> Result<SumoConfig, String> {
        sumo_options(&words(text))
    }

    fn bout(text: &str) -> Result<u32, String> {
        sumo(text).map(|cfg| cfg.bout_ticks)
    }

    fn temp_handoff_path(tag: &str) -> PathBuf {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "wriggling-pandas-handoff-{}-{tag}-{id}",
            std::process::id()
        ))
    }

    #[test]
    fn the_mode_word_picks_the_mode() {
        assert_eq!(parse_cli(&[]), Ok(CliCommand::Menu));
        assert_eq!(
            parse_cli(&words(Arena::NAME)),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Fighter,
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words(Garden::NAME)),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Bees,
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words(Lagoon::NAME)),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Reef(ReefConfig::default()),
                show_reef_suggestions: true,
            })
        );
        assert_eq!(
            parse_cli(&words("sumo")),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Sumo(SumoConfig::default()),
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words("brains")),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Brains,
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words("gods")),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Gods,
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words("minds")),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Minds,
                show_reef_suggestions: false,
            })
        );
        assert_eq!(
            parse_cli(&words("galebone")),
            Ok(CliCommand::Run {
                spec: LaunchSpec::Galebone,
                show_reef_suggestions: false,
            })
        );
        for word in ["Bees", "bee", "--help", "", "lagoon"] {
            let err = parse_cli(&[word.to_string()]).unwrap_err();
            assert!(
                err.contains("fighter")
                    && err.contains("bees")
                    && err.contains("reef")
                    && err.contains("sumo")
                    && err.contains("brains")
                    && err.contains("gods")
                    && err.contains("minds")
                    && err.contains("galebone"),
                "{err}"
            );
        }
        assert_eq!(
            parse_cli(&words("lagoon")).unwrap_err(),
            "Unknown mode 'lagoon'. Modes: fighter, bees, reef, sumo, brains, gods, minds, galebone."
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

    #[test]
    fn options_set_the_counts_and_the_board() {
        assert_eq!(options(""), Ok(ReefConfig::default()));
        assert_eq!(
            options("--size 1920x1080 --hunters 10 --prey 60"),
            Ok(ReefConfig {
                prey: 60,
                hunters: 10,
                size: UVec2::new(1920, 1080),
            })
        );
        let (fewest, most) = (*FISH_PER_SIDE.start(), *FISH_PER_SIDE.end());
        assert_eq!(
            options(&format!("--hunters {fewest} --prey {most}")),
            Ok(ReefConfig {
                prey: most,
                hunters: fewest,
                size: WORLD_SIZE.as_uvec2(),
            })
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
            let cfg = options(words).unwrap();
            assert_eq!(cfg.board_size(), Vec2::new(width as f32, height as f32));
            assert_eq!(width * 9, height * 16, "{line}");
            assert!(cfg.board_size().element_product() > last_area);
            last_area = cfg.board_size().element_product();
            let area = cfg.board_size().element_product() / WORLD_SIZE.element_product();
            let prey = Lagoon::SIDES[0].actors as f32 * area;
            assert_eq!(
                cfg.prey,
                (prey.round() as usize).min(*FISH_PER_SIDE.end()),
                "{line}"
            );
            let ratio = Lagoon::SIDES[1].actors as f32 / Lagoon::SIDES[0].actors as f32;
            assert!(
                (cfg.hunters as f32 - cfg.prey as f32 * ratio).abs() <= 1.0,
                "{line}"
            );
            if cfg.prey == *FISH_PER_SIDE.end() {
                let hunters =
                    *FISH_PER_SIDE.end() * Lagoon::SIDES[1].actors / Lagoon::SIDES[0].actors;
                assert_eq!(cfg.hunters, hunters, "{line}");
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
        assert_eq!(sumo(""), Ok(SumoConfig::default()));
        assert_eq!(
            sumo("--radius 500 --bots 80"),
            Ok(SumoConfig {
                bots: 80,
                radius: 500.0,
                bout_ticks: BOUT_TICKS,
            })
        );
        assert_eq!(
            sumo("--bots 80"),
            Ok(SumoConfig {
                bots: 80,
                radius: PLATFORM_RADIUS,
                bout_ticks: BOUT_TICKS,
            })
        );
        assert_eq!(
            sumo("--radius 500"),
            Ok(SumoConfig {
                bots: 40,
                radius: 500.0,
                bout_ticks: BOUT_TICKS,
            })
        );
        assert_eq!(
            sumo("--bots 2 --radius 100"),
            Ok(SumoConfig {
                bots: 2,
                radius: 100.0,
                bout_ticks: BOUT_TICKS,
            })
        );
        assert_eq!(
            sumo("--bots 200 --radius 1000"),
            Ok(SumoConfig {
                bots: 200,
                radius: 1000.0,
                bout_ticks: BOUT_TICKS,
            })
        );
        assert_eq!(
            sumo("--bout 2000 --radius 500 --bots 80"),
            Ok(SumoConfig {
                bots: 80,
                radius: 500.0,
                bout_ticks: 2000,
            })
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

    #[test]
    fn reef_config_steps_presets_and_custom_boards_consistently() {
        let mut cfg = ReefConfig::default();
        assert!(!cfg.can_step_board(-1));
        assert!(!cfg.step_board(-1));
        assert!(cfg.can_step_board(1));
        assert!(cfg.step_board(1));
        assert_eq!(cfg.size, UVec2::new(1280, 720));

        for _ in 0..SUGGESTED_BOARDS.len() {
            cfg.step_board(1);
        }
        assert_eq!(cfg.size, UVec2::new(3840, 2160));
        assert!(!cfg.can_step_board(1));
        assert!(!cfg.step_board(1));

        let mut below = ReefConfig {
            size: UVec2::new(800, 600),
            ..ReefConfig::default()
        };
        assert!(!below.can_step_board(-1));
        assert_eq!(below.stepped_board(-1), None);
        assert!(below.can_step_board(1));
        assert_eq!(below.stepped_board(1), Some(UVec2::new(960, 540)));
        assert!(below.step_board(1));
        assert_eq!(below.size, UVec2::new(960, 540));

        let between = ReefConfig {
            size: UVec2::new(1000, 600),
            ..ReefConfig::default()
        };
        assert_eq!(between.stepped_board(-1), Some(UVec2::new(960, 540)));
        assert_eq!(between.stepped_board(1), Some(UVec2::new(1280, 720)));

        let mut above = ReefConfig {
            size: UVec2::new(4000, 3000),
            ..ReefConfig::default()
        };
        assert!(!above.can_step_board(1));
        assert_eq!(above.stepped_board(1), None);
        assert!(above.can_step_board(-1));
        assert_eq!(above.stepped_board(-1), Some(UVec2::new(3840, 2160)));
        assert!(above.step_board(-1));
        assert_eq!(above.size, UVec2::new(3840, 2160));

        cfg.size = UVec2::new(1920, 1080);
        assert!(cfg.apply_density_counts());
        assert_eq!((cfg.prey, cfg.hunters), (160, 64));
        assert!(!cfg.apply_density_counts());

        cfg.adjust_prey(500);
        assert_eq!(cfg.prey, *FISH_PER_SIDE.end());
        assert!(!cfg.adjust_prey(1));
        cfg.adjust_prey(-500);
        assert_eq!(cfg.prey, *FISH_PER_SIDE.start());
        assert!(!cfg.adjust_prey(-1));

        cfg.adjust_hunters(500);
        assert_eq!(cfg.hunters, *FISH_PER_SIDE.end());
        cfg.adjust_hunters(-500);
        assert_eq!(cfg.hunters, *FISH_PER_SIDE.start());
    }

    #[test]
    fn sumo_config_clamps_and_preserves_fractional_radius() {
        let mut cfg = SumoConfig {
            bots: 40,
            radius: 250.5,
            bout_ticks: 1000,
        };
        assert!(cfg.adjust_radius(10.0));
        assert_eq!(cfg.radius, 260.5);
        cfg.adjust_radius(2000.0);
        assert_eq!(cfg.radius, *RADII.end());
        assert!(!cfg.adjust_radius(10.0));
        cfg.adjust_radius(-2000.0);
        assert_eq!(cfg.radius, *RADII.start());
        assert!(!cfg.adjust_radius(-10.0));

        cfg.adjust_bots(500);
        assert_eq!(cfg.bots, *BOTS.end());
        cfg.adjust_bots(-500);
        assert_eq!(cfg.bots, *BOTS.start());

        cfg.adjust_bout(10_000);
        assert_eq!(cfg.bout_ticks, *BOUT_TICKS_RANGE.end());
        cfg.adjust_bout(-10_000);
        assert_eq!(cfg.bout_ticks, *BOUT_TICKS_RANGE.start());
    }

    #[test]
    fn launch_specs_round_trip_through_cli_and_menu_restore() {
        let specs = [
            LaunchSpec::Fighter,
            LaunchSpec::Bees,
            LaunchSpec::Reef(ReefConfig::default()),
            LaunchSpec::Reef(ReefConfig {
                prey: 150,
                hunters: 40,
                size: UVec2::new(800, 600),
            }),
            LaunchSpec::Sumo(SumoConfig::default()),
            LaunchSpec::Sumo(SumoConfig {
                bots: 80,
                radius: 375.5,
                bout_ticks: 2400,
            }),
            LaunchSpec::Brains,
            LaunchSpec::Gods,
            LaunchSpec::Minds,
            LaunchSpec::Galebone,
        ];
        for spec in specs {
            let args = spec.to_args();
            let parsed = parse_cli(&args).unwrap();
            assert_eq!(
                parsed,
                CliCommand::Run {
                    spec: spec.clone(),
                    show_reef_suggestions: false,
                }
            );
            assert_eq!(parse_menu_restore(&spec.cli_preview()), Ok(spec));
        }
        assert!(parse_menu_restore("").is_err());
        assert!(parse_menu_restore("unknown_mode").is_err());
    }

    #[test]
    fn handoff_directive_round_trips_and_rejects_malformed() {
        let launch =
            HandoffDirective::Launch(words("reef --size 1920x1080 --prey 120 --hunters 40"));
        assert_eq!(HandoffDirective::decode(&launch.encode()), Ok(launch));

        let menu = HandoffDirective::Menu(words("sumo --bots 80 --radius 500 --bout 1000"));
        assert_eq!(HandoffDirective::decode(&menu.encode()), Ok(menu));

        assert!(HandoffDirective::decode("").is_err());
        assert!(HandoffDirective::decode("launch\n").is_err());
        assert!(HandoffDirective::decode("bogus\nfighter\n").is_err());
    }

    #[test]
    fn supervisor_loops_cleanly_and_preserves_initial_menu_args() {
        let handoff = temp_handoff_path("happy");
        let mut calls = Vec::new();
        let exit = run_supervisor_with(Vec::new(), &handoff, |args, menu_args, strip| {
            calls.push((args.to_vec(), menu_args.clone(), strip));
            match calls.len() {
                1 => {
                    let directive = HandoffDirective::Launch(
                        LaunchSpec::Reef(ReefConfig {
                            prey: 120,
                            hunters: 40,
                            size: UVec2::new(1920, 1080),
                        })
                        .to_args(),
                    );
                    std::fs::write(&handoff, directive.encode()).unwrap();
                    Ok(AppExit::Success)
                }
                2 => {
                    let directive = HandoffDirective::Menu(args.to_vec());
                    std::fs::write(&handoff, directive.encode()).unwrap();
                    Ok(AppExit::Success)
                }
                3 => {
                    let directive =
                        HandoffDirective::Launch(LaunchSpec::Sumo(SumoConfig::default()).to_args());
                    std::fs::write(&handoff, directive.encode()).unwrap();
                    Ok(AppExit::Success)
                }
                _ => Ok(AppExit::Success),
            }
        });
        assert_eq!(exit, AppExit::Success);
        assert!(!handoff.exists());
        assert_eq!(calls.len(), 4);
        assert_eq!(calls[0], (Vec::new(), MenuArgsEnv::Inherit, false));
        assert_eq!(
            calls[1],
            (
                words("reef --size 1920x1080 --prey 120 --hunters 40"),
                MenuArgsEnv::Clear,
                true
            )
        );
        assert_eq!(
            calls[2],
            (
                Vec::new(),
                MenuArgsEnv::Set("reef --size 1920x1080 --prey 120 --hunters 40".to_string()),
                true
            )
        );
        assert_eq!(
            calls[3],
            (
                words("sumo --bots 40 --radius 250 --bout 1000"),
                MenuArgsEnv::Clear,
                true
            )
        );
    }

    #[test]
    fn supervisor_errors_on_malformed_or_unreadable_handoff_and_nonzero_exit() {
        let malformed = temp_handoff_path("malformed");
        let exit = run_supervisor_with(Vec::new(), &malformed, |_, _, _| {
            std::fs::write(&malformed, "corrupt\n").unwrap();
            Ok(AppExit::Success)
        });
        assert_eq!(exit, AppExit::error());
        assert!(!malformed.exists());

        let unreadable = temp_handoff_path("unreadable");
        let exit = run_supervisor_with(Vec::new(), &unreadable, |_, _, _| {
            std::fs::create_dir(&unreadable).unwrap();
            Ok(AppExit::Success)
        });
        assert_eq!(exit, AppExit::error());
        let _ = std::fs::remove_dir_all(&unreadable);

        let nonzero = temp_handoff_path("nonzero");
        let mut count = 0;
        let exit = run_supervisor_with(words("fighter"), &nonzero, |_, _, _| {
            count += 1;
            std::fs::write(&nonzero, HandoffDirective::Menu(words("fighter")).encode()).unwrap();
            Ok(AppExit::error())
        });
        assert_eq!(exit, AppExit::error());
        assert_eq!(count, 1);
        assert!(!nonzero.exists());
    }

    #[test]
    fn handoff_commands_configure_args_and_env_consistently() {
        let exe = Path::new("/bin/wriggling-pandas");

        let launch_cmd = build_directive_command(
            exe,
            &HandoffDirective::Launch(words("reef --size 1920x1080 --prey 160 --hunters 64")),
        );
        let launch_args: Vec<&str> = launch_cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(
            launch_args,
            vec![
                "reef",
                "--size",
                "1920x1080",
                "--prey",
                "160",
                "--hunters",
                "64"
            ]
        );
        let launch_envs: Vec<(&str, Option<&str>)> = launch_cmd
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str())))
            .collect();
        assert!(launch_envs.contains(&(MENU_ARGS_ENV, None)));
        for &var in TRANSITION_CLEARED_ENVS {
            assert!(
                launch_envs.contains(&(var, None)),
                "missing removal of {var}"
            );
        }

        let menu_cmd = build_directive_command(
            exe,
            &HandoffDirective::Menu(words("sumo --bots 80 --radius 500 --bout 1500")),
        );
        assert_eq!(menu_cmd.get_args().count(), 0);
        let menu_envs: Vec<(&str, Option<&str>)> = menu_cmd
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str())))
            .collect();
        assert!(menu_envs.contains(&(
            MENU_ARGS_ENV,
            Some("sumo --bots 80 --radius 500 --bout 1500")
        )));
        for &var in TRANSITION_CLEARED_ENVS {
            assert!(menu_envs.contains(&(var, None)), "missing removal of {var}");
        }

        let empty_menu_cmd = build_directive_command(exe, &HandoffDirective::Menu(Vec::new()));
        let empty_menu_envs: Vec<(&str, Option<&str>)> = empty_menu_cmd
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap(), v.and_then(|s| s.to_str())))
            .collect();
        assert!(empty_menu_envs.contains(&(MENU_ARGS_ENV, None)));

        let inherited = build_handoff_command(exe, &[], &MenuArgsEnv::Inherit, false);
        assert_eq!(inherited.get_envs().count(), 0);
    }
}
