use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::picking::Pickable;
use bevy::picking::events::{
    PointerCancel, PointerClick, PointerDrag, PointerEnter, PointerLeave, PointerPress,
    PointerRelease,
};
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::{ExitCondition, WindowResizeConstraints};

use crate::app::typed_digit;
use crate::bees::garden::Garden;
use crate::brains::arena::Nebula;
use crate::fighter::arena::Arena;
use crate::galebone::storm::StormArena;
use crate::gods::archipelago::Archipelago;
use crate::launch::{LaunchSpec, MENU_SIZE_ENV, Mode, ReefConfig, SumoConfig};
use crate::minds::abyss::Abyss;
use crate::reef::lagoon::FISH_PER_SIDE;
use crate::sumo::platform::{BOTS, BOUT_TICKS_RANGE, RADII};
use crate::world::World;
use crate::{CAPTURE_TIMEOUT, SHOT_SCALE, SHOT_SIZE, written_since};

const MIN_WINDOW_WIDTH: f32 = 960.0;
const MIN_WINDOW_HEIGHT: f32 = 640.0;
const DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(500);
const CLICK_DRAG_THRESHOLD: f32 = 8.0;
const SHOT_SETTLE_FRAMES: u32 = 2;

const BG_TOP: Color = Color::srgb_u8(12, 18, 34);
const BG_BOTTOM: Color = Color::srgb_u8(6, 9, 18);
const CARD_IDLE_BG: Color = Color::srgba(0.06, 0.09, 0.16, 0.90);
const CARD_HOVER_BG: Color = Color::srgba(0.10, 0.14, 0.24, 0.95);
const CARD_IDLE_BORDER: Color = Color::srgba(0.45, 0.58, 0.78, 0.18);
const CARD_HOVER_BORDER: Color = Color::srgba(0.62, 0.76, 0.96, 0.44);
const DETAIL_BG: Color = Color::srgba(0.05, 0.08, 0.15, 0.94);
const SURFACE_BG: Color = Color::srgba(0.08, 0.12, 0.22, 0.88);
const SURFACE_BORDER: Color = Color::srgba(0.45, 0.58, 0.78, 0.22);
const PILL_BG: Color = Color::srgba(0.11, 0.16, 0.28, 0.90);
const TEXT_PRIMARY: Color = Color::srgb_u8(240, 246, 255);
const TEXT_SECONDARY: Color = Color::srgb_u8(180, 198, 224);
const TEXT_MUTED: Color = Color::srgb_u8(128, 148, 178);
const STEPPER_BG: Color = Color::srgba(0.12, 0.17, 0.30, 0.94);
const STEPPER_HOVER_BG: Color = Color::srgba(0.18, 0.26, 0.44, 0.98);
const STEPPER_DISABLED_BG: Color = Color::srgba(0.08, 0.11, 0.19, 0.55);
const STEPPER_BORDER: Color = Color::srgba(0.48, 0.62, 0.84, 0.30);
const STEPPER_DISABLED_BORDER: Color = Color::srgba(0.35, 0.44, 0.60, 0.12);
const STEPPER_DISABLED_TEXT: Color = Color::srgba(0.50, 0.58, 0.70, 0.45);
const QUIT_BG: Color = Color::srgba(0.14, 0.11, 0.18, 0.92);
const QUIT_HOVER_BG: Color = Color::srgba(0.28, 0.13, 0.19, 0.96);
const QUIT_BORDER: Color = Color::srgba(0.74, 0.42, 0.50, 0.36);
const QUIT_HOVER_BORDER: Color = Color::srgba(0.95, 0.48, 0.56, 0.78);

#[derive(Clone, Copy)]
struct GameMeta {
    mode: Mode,
    title: &'static str,
    tagline: &'static str,
    description: &'static str,
    dimension: &'static str,
    sides: &'static str,
    camera: &'static str,
    metric: &'static str,
    controls_note: &'static str,
    configurable: bool,
    accent: (u8, u8, u8),
}

const GAMES: [GameMeta; 8] = [
    GameMeta {
        mode: Mode::Fighter,
        title: "Fighter",
        tagline: "Pandas dueling with bullets in a 2D arena",
        description: "Pandas roam an enclosed arena and fire bullets at rivals. A panda earns +33 per hit landed and loses 77 each time it is struck.",
        dimension: "2D",
        sides: "1 side",
        camera: "Fixed 2D arena",
        metric: "Bullet hits",
        controls_note: "Fixed 2D view. Use shared speed, fast-forward, save/load, and score table keys.",
        configurable: false,
        accent: (242, 96, 96),
    },
    GameMeta {
        mode: Mode::Bees,
        title: "Bees",
        tagline: "Foraging bees balancing nectar, ponds, and traps",
        description: "A swarm learns to gather nectar from blooming flowers, deliver it back to the hive, hydrate at ponds when dry, and steer clear of carnivorous traps.",
        dimension: "2D",
        sides: "1 side",
        camera: "Fixed 2D meadow",
        metric: "Nectar loads",
        controls_note: "Fixed 2D view. Press T to inspect live deliveries and hydration-driven scores.",
        configurable: false,
        accent: (242, 178, 62),
    },
    GameMeta {
        mode: Mode::Reef,
        title: "Reef",
        tagline: "Co-evolving silver prey and dark hunters in a sunlit lagoon",
        description: "Two independent populations evolve against each other: agile prey graze on plankton and hide inside coral clumps while faster hunters pursue and digest.",
        dimension: "2D",
        sides: "2 sides",
        camera: "Scaled 2D lagoon",
        metric: "Meals & catches",
        controls_note: "",
        configurable: true,
        accent: (52, 208, 224),
    },
    GameMeta {
        mode: Mode::Sumo,
        title: "Sumo Storm",
        tagline: "Bumper bots knocking rivals off a crumbling stone sky-ring",
        description: "Bots battle across timed bouts on a shrinking stone platform in the clouds, bracing to double their mass or ramming rivals over the receding rim.",
        dimension: "3D",
        sides: "1 side",
        camera: "3D zoom & drag",
        metric: "Knockouts & bouts",
        controls_note: "",
        configurable: true,
        accent: (96, 168, 242),
    },
    GameMeta {
        mode: Mode::Brains,
        title: "Glass Brains",
        tagline: "Zero-G ships whose 3D crystal hulls are their live genomes",
        description: "Translucent neural-constellation ships dogfight inside a shrinking nebula sphere. Plasma hits shatter live sensor dishes, armor pods, and engine cores mid-bout.",
        dimension: "3D",
        sides: "1 side",
        camera: "3D orbit / fly / follow",
        metric: "Lobotomies & kills",
        controls_note: "Drag orbit · Shift/Middle pan · Wheel zoom · Right-drag or V free-fly · F follow top 3 · Z reset.",
        configurable: false,
        accent: (65, 225, 255),
    },
    GameMeta {
        mode: Mode::Gods,
        title: "Puppeteer Gods",
        tagline: "Sky-deities blessing & smiting scamming archipelago mortals",
        description: "Mortals forage fruit on a floating plaza and carry offerings to outer totem shrines, while sky-ring deities cast golden blessing rain or crimson smite lightning.",
        dimension: "3D",
        sides: "2 sides",
        camera: "3D observer & follow",
        metric: "Offerings & smites",
        controls_note: "Drag orbit · Shift/Middle pan · Wheel zoom · Right-drag fly · Click or F/Tab/[ ] follow · Z reset.",
        configurable: false,
        accent: (62, 214, 142),
    },
    GameMeta {
        mode: Mode::Minds,
        title: "Glass Minds",
        tagline: "Abyssal network-creatures feeding on motes amid angler lures",
        description: "Deep-water creatures wear their live neural networks as glowing tendrils, orbs, and fins. Heavier brains turn slower as they forage sinking motes and dodge angler lures.",
        dimension: "3D",
        sides: "1 side",
        camera: "3D observer & follow",
        metric: "Motes eaten",
        controls_note: "Drag orbit · Shift/Middle pan · Wheel zoom · Right-drag fly · Click or F/[ ] follow · Z reset.",
        configurable: false,
        accent: (82, 232, 202),
    },
    GameMeta {
        mode: Mode::Galebone,
        title: "Galebone",
        tagline: "CGE-genome biomineral towers weathering a Cat-6 hypercane",
        description: "Translucent crystal-and-bone spires rise from volcanic sea-stacks as their live genomes grow floor tiers, cyan cross-bracing trusses, and golden core dampers against shifting hypercane gusts.",
        dimension: "3D",
        sides: "1 side",
        camera: "3D observer & follow",
        metric: "MWh harvested",
        controls_note: "Drag orbit · Shift/Middle pan · Wheel zoom · Right-drag fly · Click or F/[ ] follow · Z reset.",
        configurable: false,
        accent: (78, 224, 246),
    },
];

fn population_label(state: &MenuState) -> String {
    match state.selected {
        Mode::Fighter => format!("{} pandas", Arena::SIDES[0].actors),
        Mode::Bees => format!("{} bees", Garden::SIDES[0].actors),
        Mode::Reef => format!("{} prey / {} hunters", state.reef.prey, state.reef.hunters),
        Mode::Sumo => format!("{} bots", state.sumo.bots),
        Mode::Brains => format!("{} ships", Nebula::SIDES[0].actors),
        Mode::Gods => format!(
            "{} {} / {} {}",
            Archipelago::SIDES[0].actors,
            Archipelago::SIDES[0].name,
            Archipelago::SIDES[1].actors,
            Archipelago::SIDES[1].name
        ),
        Mode::Minds => format!("{} creatures", Abyss::SIDES[0].actors),
        Mode::Galebone => format!("{} spires", StormArena::SIDES[0].actors),
    }
}

fn meta_of(mode: Mode) -> &'static GameMeta {
    &GAMES[mode.index()]
}

fn accent_rgba((r, g, b): (u8, u8, u8), alpha: f32) -> Color {
    Color::srgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, alpha)
}

fn tinted_dark((r, g, b): (u8, u8, u8), mix: f32, alpha: f32) -> Color {
    let base = (0.055_f32, 0.082_f32, 0.145_f32);
    Color::srgba(
        base.0 + (r as f32 / 255.0 - base.0) * mix,
        base.1 + (g as f32 / 255.0 - base.1) * mix,
        base.2 + (b as f32 / 255.0 - base.2) * mix,
        alpha,
    )
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuOutcome {
    Pending,
    Launch(LaunchSpec),
    Quit,
}

#[derive(Resource, Clone)]
struct MenuDecision(Arc<Mutex<MenuOutcome>>);

impl Default for MenuDecision {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(MenuOutcome::Pending)))
    }
}

impl MenuDecision {
    fn request_launch(&self, spec: LaunchSpec) {
        let mut outcome = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*outcome, MenuOutcome::Pending) {
            *outcome = MenuOutcome::Launch(spec);
        }
    }

    fn request_quit(&self) {
        let mut outcome = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *outcome = MenuOutcome::Quit;
    }

    fn outcome(&self) -> MenuOutcome {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[derive(Resource)]
struct MenuState {
    selected: Mode,
    hovered_card: Option<Mode>,
    hovered_button: Option<Entity>,
    last_clicked_card: Option<(Mode, PointerId, Duration)>,
    pressed_targets: HashMap<PointerId, Entity>,
    reef: ReefConfig,
    sumo: SumoConfig,
}

impl MenuState {
    fn from_initial(initial: Option<LaunchSpec>) -> Self {
        let mut reef = ReefConfig::default();
        let mut sumo = SumoConfig::default();
        let selected = match initial {
            Some(LaunchSpec::Reef(cfg)) => {
                reef = cfg;
                Mode::Reef
            }
            Some(LaunchSpec::Sumo(cfg)) => {
                sumo = cfg;
                Mode::Sumo
            }
            Some(spec) => spec.mode(),
            None => Mode::Fighter,
        };
        Self {
            selected,
            hovered_card: None,
            hovered_button: None,
            last_clicked_card: None,
            pressed_targets: HashMap::new(),
            reef,
            sumo,
        }
    }

    fn launch_spec(&self) -> LaunchSpec {
        match self.selected {
            Mode::Fighter => LaunchSpec::Fighter,
            Mode::Bees => LaunchSpec::Bees,
            Mode::Reef => LaunchSpec::Reef(self.reef),
            Mode::Sumo => LaunchSpec::Sumo(self.sumo),
            Mode::Brains => LaunchSpec::Brains,
            Mode::Gods => LaunchSpec::Gods,
            Mode::Minds => LaunchSpec::Minds,
            Mode::Galebone => LaunchSpec::Galebone,
        }
    }

    fn reset_selected_options(&mut self) -> bool {
        match self.selected {
            Mode::Reef => {
                let defaults = ReefConfig::default();
                if self.reef == defaults {
                    return false;
                }
                self.reef = defaults;
                true
            }
            Mode::Sumo => {
                let defaults = SumoConfig::default();
                if self.sumo == defaults {
                    return false;
                }
                self.sumo = defaults;
                true
            }
            _ => false,
        }
    }
}

#[derive(Resource, Default)]
struct MenuFonts {
    sans: Handle<Font>,
    serif: Handle<Font>,
}

#[derive(Resource)]
struct MenuShot {
    path: PathBuf,
    size: UVec2,
    scale: f32,
    settle_frames: u32,
    queued: bool,
    captured: bool,
    queued_at: Option<Duration>,
    started: SystemTime,
    target: RenderTarget,
}

#[derive(Component, Clone, Copy)]
struct ModeCard(Mode);

#[derive(Component, Clone, Copy)]
struct CardKeyBadge(Mode);

#[derive(Component, Clone, Copy)]
struct CardKeyText(Mode);

#[derive(Component)]
struct DetailPanel;

#[derive(Component)]
struct HeroBanner;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuTextField {
    DetailModeMeta,
    DetailTitle,
    DetailTagline,
    DetailDescription,
    SpecValue(usize),
    ControlsModeNote,
    LaunchButton,
    ReefSize,
    ReefPrey,
    ReefHunters,
    ReefCliPreview,
    SumoBots,
    SumoRadius,
    SumoBout,
    SumoCliPreview,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ContextPanel {
    Reef,
    Sumo,
    Controls,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Launch,
    Quit,
    ReefBoard(isize),
    ReefPrey(isize),
    ReefHunters(isize),
    ReefScaleDensity,
    ReefReset,
    SumoBots(isize),
    SumoRadius(i32),
    SumoBout(i32),
    SumoReset,
}

impl MenuAction {
    fn is_enabled(self, state: &MenuState) -> bool {
        match self {
            Self::Launch | Self::Quit => true,
            Self::ReefBoard(delta) => state.reef.can_step_board(delta),
            Self::ReefPrey(delta) => {
                if delta < 0 {
                    state.reef.prey > *FISH_PER_SIDE.start()
                } else {
                    state.reef.prey < *FISH_PER_SIDE.end()
                }
            }
            Self::ReefHunters(delta) => {
                if delta < 0 {
                    state.reef.hunters > *FISH_PER_SIDE.start()
                } else {
                    state.reef.hunters < *FISH_PER_SIDE.end()
                }
            }
            Self::ReefScaleDensity => {
                let scaled = ReefConfig::scaled_counts_for_board(state.reef.size);
                (state.reef.prey, state.reef.hunters) != scaled
            }
            Self::ReefReset => state.reef != ReefConfig::default(),
            Self::SumoBots(delta) => {
                if delta < 0 {
                    state.sumo.bots > *BOTS.start()
                } else {
                    state.sumo.bots < *BOTS.end()
                }
            }
            Self::SumoRadius(delta) => {
                if delta < 0 {
                    state.sumo.radius > *RADII.start()
                } else {
                    state.sumo.radius < *RADII.end()
                }
            }
            Self::SumoBout(delta) => {
                if delta < 0 {
                    state.sumo.bout_ticks > *BOUT_TICKS_RANGE.start()
                } else {
                    state.sumo.bout_ticks < *BOUT_TICKS_RANGE.end()
                }
            }
            Self::SumoReset => state.sumo != SumoConfig::default(),
        }
    }

    fn apply(
        self,
        state: &mut MenuState,
        decision: &MenuDecision,
        exit: &mut MessageWriter<AppExit>,
    ) {
        state.last_clicked_card = None;
        match self {
            Self::Launch => {
                decision.request_launch(state.launch_spec());
                exit.write(AppExit::Success);
            }
            Self::Quit => {
                decision.request_quit();
                exit.write(AppExit::Success);
            }
            Self::ReefBoard(delta) => {
                state.reef.step_board(delta);
            }
            Self::ReefPrey(delta) => {
                state.reef.adjust_prey(delta);
            }
            Self::ReefHunters(delta) => {
                state.reef.adjust_hunters(delta);
            }
            Self::ReefScaleDensity => {
                state.reef.apply_density_counts();
            }
            Self::ReefReset => {
                state.reef = ReefConfig::default();
            }
            Self::SumoBots(delta) => {
                state.sumo.adjust_bots(delta);
            }
            Self::SumoRadius(delta) => {
                state.sumo.adjust_radius(delta as f32);
            }
            Self::SumoBout(delta) => {
                state.sumo.adjust_bout(delta);
            }
            Self::SumoReset => {
                state.sumo = SumoConfig::default();
            }
        }
    }
}

pub fn parse_menu_shot_size(raw: &str) -> Option<UVec2> {
    let (w, h) = raw.split_once('x')?;
    let width: u32 = w.parse().ok()?;
    let height: u32 = h.parse().ok()?;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    Some(UVec2::new(
        (width as f32 * SHOT_SCALE).round() as u32,
        (height as f32 * SHOT_SCALE).round() as u32,
    ))
}

pub fn run(initial: Option<LaunchSpec>, shot_path: Option<PathBuf>) -> (AppExit, MenuOutcome) {
    let decision = MenuDecision::default();
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: shot_path.is_none().then(|| Window {
                    title: "wriggling-pandas".into(),
                    resize_constraints: WindowResizeConstraints {
                        min_width: MIN_WINDOW_WIDTH,
                        min_height: MIN_WINDOW_HEIGHT,
                        ..default()
                    },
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
    )
    .insert_resource(ClearColor(BG_BOTTOM));

    if let Some(path) = shot_path {
        let size = match std::env::var(MENU_SIZE_ENV) {
            Ok(raw) if !raw.is_empty() => match parse_menu_shot_size(&raw) {
                Some(parsed) => parsed,
                None => {
                    eprintln!(
                        "Ignoring invalid {MENU_SIZE_ENV}='{raw}': expected <width>x<height>."
                    );
                    SHOT_SIZE
                }
            },
            _ => SHOT_SIZE,
        };
        app.insert_resource(MenuShot {
            path,
            size,
            scale: SHOT_SCALE,
            settle_frames: 0,
            queued: false,
            captured: false,
            queued_at: None,
            started: SystemTime::now(),
            target: RenderTarget::default(),
        })
        .add_systems(Last, take_menu_shot);
    }

    install_menu(&mut app, initial, decision.clone());
    app.add_systems(Startup, spawn_menu_camera);

    let exit = app.run();
    (exit, decision.outcome())
}

fn install_menu(app: &mut App, initial: Option<LaunchSpec>, decision: MenuDecision) {
    app.insert_resource(MenuState::from_initial(initial))
        .insert_resource(decision)
        .init_resource::<MenuFonts>()
        .add_systems(Startup, spawn_menu)
        .add_systems(
            Update,
            (
                handle_menu_keys,
                (
                    sync_cards,
                    sync_key_badges,
                    sync_detail_chrome,
                    sync_buttons,
                    sync_panels,
                    sync_texts,
                )
                    .run_if(resource_changed::<MenuState>),
            )
                .chain(),
        );
}

fn spawn_menu_camera(
    mut commands: Commands,
    shot: Option<ResMut<MenuShot>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut camera = commands.spawn(Camera2d);
    if let Some(mut shot) = shot {
        let mut image = Image::new_target_texture(
            shot.size.x,
            shot.size.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        shot.target = RenderTarget::Image(ImageRenderTarget {
            handle: images.add(image),
            scale_factor: shot.scale,
        });
        camera.insert((shot.target.clone(), IsDefaultUiCamera));
    }
}

fn font_style(font: &Handle<Font>, size: f32) -> TextFont {
    TextFont {
        font: font.clone().into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn spawn_menu(
    mut commands: Commands,
    asset_server: Option<Res<AssetServer>>,
    mut fonts: ResMut<MenuFonts>,
) {
    let (sans, serif) = match asset_server {
        Some(assets) => (
            assets.load("FiraSans-Regular.ttf"),
            assets.load("DejaVuSerif.ttf"),
        ),
        None => (Handle::default(), Handle::default()),
    };
    fonts.sans = sans.clone();
    fonts.serif = serif.clone();

    let root = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(24), px(18)),
                row_gap: px(12),
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                ColorStop::auto(BG_TOP),
                ColorStop::auto(BG_BOTTOM),
            ])),
        ))
        .observe(on_root_click)
        .observe(on_root_release)
        .observe(on_root_cancel)
        .id();

    commands.entity(root).with_children(|root| {
        root.spawn((
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(12),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|header| {
            header
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|brand| {
                    brand.spawn((
                        Text::new("WRIGGLING PANDAS"),
                        font_style(&serif, 24.0),
                        TextColor(TEXT_PRIMARY),
                        Pickable::IGNORE,
                    ));
                    brand.spawn((
                        Text::new("Neuroevolution arcade · 8 worlds powered by fluffy-penguin"),
                        font_style(&sans, 12.5),
                        TextColor(TEXT_MUTED),
                        Pickable::IGNORE,
                    ));
                });

            header
                .spawn((
                    Node {
                        border: UiRect::all(px(1)),
                        padding: UiRect::axes(px(12), px(6)),
                        border_radius: BorderRadius::all(px(999)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(PILL_BG),
                    BorderColor::all(SURFACE_BORDER),
                    Pickable::IGNORE,
                ))
                .with_children(|hint| {
                    hint.spawn((
                        Text::new("↑↓ / 1-8 Select  ·  Enter Launch  ·  Esc Quit"),
                        font_style(&sans, 11.5),
                        TextColor(TEXT_SECONDARY),
                        Pickable::IGNORE,
                    ));
                });
        });

        root.spawn((
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: px(0),
                flex_direction: FlexDirection::Row,
                column_gap: px(18),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|body| {
            body.spawn((
                Node {
                    flex_basis: Val::Percent(52.0),
                    flex_grow: 1.0,
                    min_width: px(0),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|cards| {
                for (index, meta) in GAMES.iter().enumerate() {
                    spawn_mode_card(cards, meta, index + 1, &sans);
                }
            });

            body.spawn((
                DetailPanel,
                Node {
                    flex_basis: Val::Percent(48.0),
                    flex_grow: 1.0,
                    min_width: px(0),
                    min_height: px(0),
                    flex_direction: FlexDirection::Column,
                    padding: px(16).into(),
                    row_gap: px(10),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(10)),
                    ..default()
                },
                BackgroundColor(DETAIL_BG),
                BorderColor::all(SURFACE_BORDER),
                Pickable::IGNORE,
            ))
            .with_children(|detail| {
                detail
                    .spawn((
                        HeroBanner,
                        Node {
                            width: Val::Percent(100.0),
                            flex_shrink: 0.0,
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::axes(px(14), px(11)),
                            row_gap: px(3),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(8)),
                            ..default()
                        },
                        BackgroundGradient::from(LinearGradient::to_bottom_right(vec![
                            ColorStop::auto(SURFACE_BG),
                            ColorStop::auto(DETAIL_BG),
                        ])),
                        BorderColor::all(SURFACE_BORDER),
                        Pickable::IGNORE,
                    ))
                    .with_children(|banner| {
                        banner.spawn((
                            MenuTextField::DetailModeMeta,
                            Text::new(""),
                            font_style(&sans, 11.0),
                            TextColor(TEXT_SECONDARY),
                            Pickable::IGNORE,
                        ));
                        banner.spawn((
                            MenuTextField::DetailTitle,
                            Text::new(""),
                            font_style(&serif, 21.0),
                            TextColor(TEXT_PRIMARY),
                            Pickable::IGNORE,
                        ));
                        banner.spawn((
                            MenuTextField::DetailTagline,
                            Text::new(""),
                            font_style(&sans, 12.5),
                            TextColor(TEXT_SECONDARY),
                            Pickable::IGNORE,
                        ));
                    });

                detail
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_shrink: 1.0,
                            min_height: px(0),
                            overflow: Overflow::clip(),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|about| {
                        about.spawn((
                            MenuTextField::DetailDescription,
                            Text::new(""),
                            font_style(&sans, 12.5),
                            TextColor(TEXT_SECONDARY),
                            Pickable::IGNORE,
                        ));

                        about
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    flex_shrink: 0.0,
                                    flex_direction: FlexDirection::Row,
                                    column_gap: px(8),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_children(|specs| {
                                for (idx, label) in
                                    ["POPULATION", "CAMERA", "METRIC"].into_iter().enumerate()
                                {
                                    specs
                                        .spawn((
                                            Node {
                                                flex_grow: 1.0,
                                                flex_basis: px(0),
                                                min_width: px(0),
                                                flex_direction: FlexDirection::Column,
                                                padding: UiRect::axes(px(9), px(6)),
                                                row_gap: px(2),
                                                border: UiRect::all(px(1)),
                                                border_radius: BorderRadius::all(px(6)),
                                                ..default()
                                            },
                                            BackgroundColor(SURFACE_BG),
                                            BorderColor::all(SURFACE_BORDER),
                                            Pickable::IGNORE,
                                        ))
                                        .with_children(|chip| {
                                            chip.spawn((
                                                Text::new(label),
                                                font_style(&sans, 9.5),
                                                TextColor(TEXT_MUTED),
                                                Pickable::IGNORE,
                                            ));
                                            chip.spawn((
                                                MenuTextField::SpecValue(idx),
                                                Text::new(""),
                                                font_style(&sans, 11.5),
                                                TextColor(TEXT_PRIMARY),
                                                Pickable::IGNORE,
                                            ));
                                        });
                                }
                            });
                    });

                spawn_reef_options(detail, &sans);
                spawn_sumo_options(detail, &sans);
                spawn_controls_info(detail, &sans);

                detail
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_shrink: 0.0,
                            margin: UiRect::top(Val::Auto),
                            flex_direction: FlexDirection::Row,
                            column_gap: px(10),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|actions| {
                        actions
                            .spawn((
                                MenuAction::Launch,
                                Node {
                                    flex_grow: 1.0,
                                    height: px(40),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(1)),
                                    border_radius: BorderRadius::all(px(7)),
                                    ..default()
                                },
                                BackgroundColor(STEPPER_BG),
                                BorderColor::all(STEPPER_BORDER),
                            ))
                            .observe(on_button_enter)
                            .observe(on_button_leave)
                            .observe(on_button_press)
                            .observe(on_button_cancel)
                            .observe(on_button_click)
                            .with_children(|btn| {
                                btn.spawn((
                                    MenuTextField::LaunchButton,
                                    Text::new(""),
                                    font_style(&sans, 14.0),
                                    TextColor(TEXT_PRIMARY),
                                    Pickable::IGNORE,
                                ));
                            });

                        actions
                            .spawn((
                                MenuAction::Quit,
                                Node {
                                    width: px(108),
                                    height: px(40),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(px(1)),
                                    border_radius: BorderRadius::all(px(7)),
                                    ..default()
                                },
                                BackgroundColor(QUIT_BG),
                                BorderColor::all(QUIT_BORDER),
                            ))
                            .observe(on_button_enter)
                            .observe(on_button_leave)
                            .observe(on_button_press)
                            .observe(on_button_cancel)
                            .observe(on_button_click)
                            .with_children(|btn| {
                                btn.spawn((
                                    Text::new("Quit  [Esc]"),
                                    font_style(&sans, 13.0),
                                    TextColor(TEXT_SECONDARY),
                                    Pickable::IGNORE,
                                ));
                            });
                    });
            });
        });
    });
}

fn spawn_mode_card(
    parent: &mut ChildSpawnerCommands,
    meta: &GameMeta,
    hotkey: usize,
    sans: &Handle<Font>,
) {
    let accent = accent_rgba(meta.accent, 0.95);
    parent
        .spawn((
            ModeCard(meta.mode),
            Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                min_height: px(50),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(12), px(6)),
                column_gap: px(11),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(CARD_IDLE_BG),
            BorderColor::all(CARD_IDLE_BORDER),
        ))
        .observe(on_card_enter)
        .observe(on_card_leave)
        .observe(on_card_press)
        .observe(on_card_drag)
        .observe(on_card_click)
        .observe(on_card_cancel)
        .with_children(|card| {
            card.spawn((
                Node {
                    width: px(4),
                    height: Val::Percent(78.0),
                    border_radius: BorderRadius::all(px(2)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(accent),
                Pickable::IGNORE,
            ));

            card.spawn((
                CardKeyBadge(meta.mode),
                Node {
                    width: px(24),
                    height: px(24),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                BackgroundColor(PILL_BG),
                BorderColor::all(SURFACE_BORDER),
                Pickable::IGNORE,
            ))
            .with_children(|badge| {
                badge.spawn((
                    CardKeyText(meta.mode),
                    Text::new(hotkey.to_string()),
                    font_style(sans, 12.0),
                    TextColor(TEXT_SECONDARY),
                    Pickable::IGNORE,
                ));
            });

            card.spawn((
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2),
                    overflow: Overflow::clip(),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|copy| {
                copy.spawn((
                    Text::new(meta.title),
                    font_style(sans, 14.5),
                    TextColor(TEXT_PRIMARY),
                    Pickable::IGNORE,
                ));
                copy.spawn((
                    Text::new(meta.tagline),
                    font_style(sans, 11.5),
                    TextColor(TEXT_MUTED),
                    Pickable::IGNORE,
                ));
            });

            card.spawn((
                Node {
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|tags| {
                if meta.configurable {
                    tags.spawn((
                        Node {
                            border: UiRect::all(px(1)),
                            padding: UiRect::axes(px(7), px(2)),
                            border_radius: BorderRadius::all(px(4)),
                            ..default()
                        },
                        BackgroundColor(tinted_dark(meta.accent, 0.22, 0.92)),
                        BorderColor::all(accent_rgba(meta.accent, 0.55)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|pill| {
                        pill.spawn((
                            Text::new("OPTIONS"),
                            font_style(sans, 10.0),
                            TextColor(accent_rgba(meta.accent, 0.98)),
                            Pickable::IGNORE,
                        ));
                    });
                }

                tags.spawn((
                    Node {
                        border: UiRect::all(px(1)),
                        padding: UiRect::axes(px(7), px(2)),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    BackgroundColor(PILL_BG),
                    BorderColor::all(SURFACE_BORDER),
                    Pickable::IGNORE,
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Text::new(meta.dimension),
                        font_style(sans, 10.5),
                        TextColor(TEXT_SECONDARY),
                        Pickable::IGNORE,
                    ));
                });
            });
        });
}

fn spawn_reef_options(parent: &mut ChildSpawnerCommands, sans: &Handle<Font>) {
    parent
        .spawn((
            ContextPanel::Reef,
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                display: Display::None,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(12), px(10)),
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(SURFACE_BG),
            BorderColor::all(SURFACE_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(8),
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|head| {
                    head.spawn((
                        Text::new("REEF OPTIONS"),
                        font_style(sans, 11.0),
                        TextColor(TEXT_SECONDARY),
                        Pickable::IGNORE,
                    ));
                    head.spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            column_gap: px(6),
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|tools| {
                        spawn_action_chip(tools, "Scale fish", MenuAction::ReefScaleDensity, sans);
                        spawn_action_chip(tools, "Reset [R]", MenuAction::ReefReset, sans);
                    });
                });

            spawn_stepper_row(
                panel,
                "Board size",
                MenuTextField::ReefSize,
                &[("-", MenuAction::ReefBoard(-1))],
                &[("+", MenuAction::ReefBoard(1))],
                92.0,
                sans,
            );
            spawn_stepper_row(
                panel,
                &format!("Prey ({}-{})", FISH_PER_SIDE.start(), FISH_PER_SIDE.end()),
                MenuTextField::ReefPrey,
                &[
                    ("-10", MenuAction::ReefPrey(-10)),
                    ("-1", MenuAction::ReefPrey(-1)),
                ],
                &[
                    ("+1", MenuAction::ReefPrey(1)),
                    ("+10", MenuAction::ReefPrey(10)),
                ],
                52.0,
                sans,
            );
            spawn_stepper_row(
                panel,
                &format!(
                    "Hunters ({}-{})",
                    FISH_PER_SIDE.start(),
                    FISH_PER_SIDE.end()
                ),
                MenuTextField::ReefHunters,
                &[
                    ("-10", MenuAction::ReefHunters(-10)),
                    ("-1", MenuAction::ReefHunters(-1)),
                ],
                &[
                    ("+1", MenuAction::ReefHunters(1)),
                    ("+10", MenuAction::ReefHunters(10)),
                ],
                52.0,
                sans,
            );

            panel.spawn((
                MenuTextField::ReefCliPreview,
                Text::new(""),
                font_style(sans, 11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_sumo_options(parent: &mut ChildSpawnerCommands, sans: &Handle<Font>) {
    parent
        .spawn((
            ContextPanel::Sumo,
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                display: Display::None,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(12), px(10)),
                row_gap: px(8),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(SURFACE_BG),
            BorderColor::all(SURFACE_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|head| {
                    head.spawn((
                        Text::new("SUMO OPTIONS"),
                        font_style(sans, 11.0),
                        TextColor(TEXT_SECONDARY),
                        Pickable::IGNORE,
                    ));
                    spawn_action_chip(head, "Reset [R]", MenuAction::SumoReset, sans);
                });

            spawn_stepper_row(
                panel,
                &format!("Bots ({}-{})", BOTS.start(), BOTS.end()),
                MenuTextField::SumoBots,
                &[
                    ("-10", MenuAction::SumoBots(-10)),
                    ("-1", MenuAction::SumoBots(-1)),
                ],
                &[
                    ("+1", MenuAction::SumoBots(1)),
                    ("+10", MenuAction::SumoBots(10)),
                ],
                52.0,
                sans,
            );
            spawn_stepper_row(
                panel,
                &format!("Radius ({}-{})", RADII.start(), RADII.end()),
                MenuTextField::SumoRadius,
                &[
                    ("-50", MenuAction::SumoRadius(-50)),
                    ("-10", MenuAction::SumoRadius(-10)),
                ],
                &[
                    ("+10", MenuAction::SumoRadius(10)),
                    ("+50", MenuAction::SumoRadius(50)),
                ],
                52.0,
                sans,
            );
            spawn_stepper_row(
                panel,
                &format!(
                    "Bout ticks ({}-{})",
                    BOUT_TICKS_RANGE.start(),
                    BOUT_TICKS_RANGE.end()
                ),
                MenuTextField::SumoBout,
                &[
                    ("-200", MenuAction::SumoBout(-200)),
                    ("-50", MenuAction::SumoBout(-50)),
                ],
                &[
                    ("+50", MenuAction::SumoBout(50)),
                    ("+200", MenuAction::SumoBout(200)),
                ],
                52.0,
                sans,
            );

            panel.spawn((
                MenuTextField::SumoCliPreview,
                Text::new(""),
                font_style(sans, 11.0),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_controls_info(parent: &mut ChildSpawnerCommands, sans: &Handle<Font>) {
    parent
        .spawn((
            ContextPanel::Controls,
            Node {
                width: Val::Percent(100.0),
                flex_shrink: 0.0,
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(px(12), px(10)),
                row_gap: px(6),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(SURFACE_BG),
            BorderColor::all(SURFACE_BORDER),
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn((
                Text::new("IN-GAME CONTROLS"),
                font_style(sans, 11.0),
                TextColor(TEXT_SECONDARY),
                Pickable::IGNORE,
            ));
            panel.spawn((
                Text::new("↑↓ Speed · N Normal · E Finish round · G Jump gen · T Scores · S/L Save/Load · M Menu · Esc Quit"),
                font_style(sans, 11.5),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
            panel.spawn((
                MenuTextField::ControlsModeNote,
                Text::new(""),
                font_style(sans, 11.5),
                TextColor(TEXT_MUTED),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_action_chip(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: MenuAction,
    sans: &Handle<Font>,
) {
    parent
        .spawn((
            action,
            Node {
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(8), px(3)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(STEPPER_BG),
            BorderColor::all(STEPPER_BORDER),
        ))
        .observe(on_button_enter)
        .observe(on_button_leave)
        .observe(on_button_press)
        .observe(on_button_cancel)
        .observe(on_button_click)
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                font_style(sans, 11.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn spawn_stepper_row<M: Component>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    marker: M,
    dec: &[(&str, MenuAction)],
    inc: &[(&str, MenuAction)],
    value_width: f32,
    sans: &Handle<Font>,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                font_style(sans, 12.0),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));

            row.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: px(4),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|controls| {
                for &(caption, action) in dec {
                    spawn_step_button(controls, caption, action, sans);
                }
                controls
                    .spawn((
                        Node {
                            width: px(value_width),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|val| {
                        val.spawn((
                            marker,
                            Text::new(""),
                            font_style(sans, 12.5),
                            TextColor(TEXT_PRIMARY),
                            Pickable::IGNORE,
                        ));
                    });
                for &(caption, action) in inc {
                    spawn_step_button(controls, caption, action, sans);
                }
            });
        });
}

fn spawn_step_button(
    parent: &mut ChildSpawnerCommands,
    caption: &str,
    action: MenuAction,
    sans: &Handle<Font>,
) {
    parent
        .spawn((
            action,
            Node {
                min_width: px(32),
                height: px(24),
                padding: UiRect::axes(px(6), px(0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(STEPPER_BG),
            BorderColor::all(STEPPER_BORDER),
        ))
        .observe(on_button_enter)
        .observe(on_button_leave)
        .observe(on_button_press)
        .observe(on_button_cancel)
        .observe(on_button_click)
        .with_children(|btn| {
            btn.spawn((
                Text::new(caption),
                font_style(sans, 11.5),
                TextColor(TEXT_PRIMARY),
                Pickable::IGNORE,
            ));
        });
}

fn on_root_click(click: On<PointerClick>, mut state: ResMut<MenuState>) {
    if click.button == PointerButton::Primary {
        state.last_clicked_card = None;
    }
}

fn on_root_release(release: On<PointerRelease>, mut state: ResMut<MenuState>) {
    if release.button == PointerButton::Primary {
        state.pressed_targets.remove(&release.pointer.id);
    }
}

fn on_root_cancel(cancel: On<PointerCancel>, mut state: ResMut<MenuState>) {
    state.pressed_targets.remove(&cancel.pointer.id);
}

fn on_card_enter(enter: On<PointerEnter>, cards: Query<&ModeCard>, mut state: ResMut<MenuState>) {
    if let Ok(&ModeCard(mode)) = cards.get(enter.entity) {
        state.hovered_card = Some(mode);
    }
}

fn on_card_leave(leave: On<PointerLeave>, cards: Query<&ModeCard>, mut state: ResMut<MenuState>) {
    if let Ok(&ModeCard(mode)) = cards.get(leave.entity)
        && state.hovered_card == Some(mode)
    {
        state.hovered_card = None;
    }
}

fn on_card_press(
    mut press: On<PointerPress>,
    cards: Query<(&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>), With<ModeCard>>,
    mut state: ResMut<MenuState>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    press.propagate(false);
    let inside = cards
        .get(press.entity)
        .is_ok_and(|(computed, transform, clip)| {
            pointer_inside_node(computed, transform, clip, press.pointer.position)
        });
    if inside {
        state.pressed_targets.insert(press.pointer.id, press.entity);
    } else {
        state.pressed_targets.remove(&press.pointer.id);
    }
}

fn on_card_drag(drag: On<PointerDrag>, mut state: ResMut<MenuState>) {
    if drag.button == PointerButton::Primary && drag.distance.length() >= CLICK_DRAG_THRESHOLD {
        state.pressed_targets.remove(&drag.pointer.id);
        state.last_clicked_card = None;
    }
}

fn on_card_cancel(cancel: On<PointerCancel>, mut state: ResMut<MenuState>) {
    state.pressed_targets.remove(&cancel.pointer.id);
}

fn pointer_inside_node(
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    clip: Option<&CalculatedClip>,
    logical_pos: Vec2,
) -> bool {
    if computed.size() == Vec2::ZERO {
        return false;
    }
    let inv = computed.inverse_scale_factor();
    let physical = if inv > 0.0 {
        logical_pos / inv
    } else {
        logical_pos
    };
    computed.contains_point(*transform, physical) && clip.is_none_or(|c| c.contains_point(physical))
}

fn on_card_click(
    mut click: On<PointerClick>,
    cards: Query<(
        &ModeCard,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&CalculatedClip>,
    )>,
    mut state: ResMut<MenuState>,
    decision: Res<MenuDecision>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    if state.pressed_targets.remove(&click.pointer.id) != Some(click.entity) {
        if state
            .last_clicked_card
            .is_some_and(|(_, prev_ptr, _)| prev_ptr == click.pointer.id)
        {
            state.last_clicked_card = None;
        }
        return;
    }
    let Ok((&ModeCard(mode), computed, transform, clip)) = cards.get(click.entity) else {
        return;
    };
    if !pointer_inside_node(computed, transform, clip, click.pointer.position) {
        if state
            .last_clicked_card
            .is_some_and(|(_, prev_ptr, _)| prev_ptr == click.pointer.id)
        {
            state.last_clicked_card = None;
        }
        return;
    }
    let now = time.elapsed();
    let consecutive_double = state.selected == mode
        && state.last_clicked_card.is_some_and(|(prev, prev_ptr, at)| {
            prev == mode
                && prev_ptr == click.pointer.id
                && now.saturating_sub(at) <= DOUBLE_CLICK_WINDOW
        });
    if consecutive_double {
        state.last_clicked_card = None;
        decision.request_launch(state.launch_spec());
        exit.write(AppExit::Success);
    } else {
        state.selected = mode;
        state.last_clicked_card = Some((mode, click.pointer.id, now));
    }
}

fn on_button_enter(enter: On<PointerEnter>, mut state: ResMut<MenuState>) {
    state.hovered_button = Some(enter.entity);
}

fn on_button_leave(leave: On<PointerLeave>, mut state: ResMut<MenuState>) {
    if state.hovered_button == Some(leave.entity) {
        state.hovered_button = None;
    }
}

fn on_button_press(
    mut press: On<PointerPress>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform, Option<&CalculatedClip>), With<MenuAction>>,
    mut state: ResMut<MenuState>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    press.propagate(false);
    let inside = buttons
        .get(press.entity)
        .is_ok_and(|(computed, transform, clip)| {
            pointer_inside_node(computed, transform, clip, press.pointer.position)
        });
    if inside {
        state.pressed_targets.insert(press.pointer.id, press.entity);
    } else {
        state.pressed_targets.remove(&press.pointer.id);
    }
}

fn on_button_cancel(cancel: On<PointerCancel>, mut state: ResMut<MenuState>) {
    state.pressed_targets.remove(&cancel.pointer.id);
}

fn on_button_click(
    mut click: On<PointerClick>,
    buttons: Query<(
        &MenuAction,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&CalculatedClip>,
    )>,
    mut state: ResMut<MenuState>,
    decision: Res<MenuDecision>,
    mut exit: MessageWriter<AppExit>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    click.propagate(false);
    if state.pressed_targets.remove(&click.pointer.id) != Some(click.entity) {
        if state
            .last_clicked_card
            .is_some_and(|(_, prev_ptr, _)| prev_ptr == click.pointer.id)
        {
            state.last_clicked_card = None;
        }
        return;
    }
    let Ok((&action, computed, transform, clip)) = buttons.get(click.entity) else {
        return;
    };
    if !pointer_inside_node(computed, transform, clip, click.pointer.position) {
        if state
            .last_clicked_card
            .is_some_and(|(_, prev_ptr, _)| prev_ptr == click.pointer.id)
        {
            state.last_clicked_card = None;
        }
        return;
    }
    action.apply(&mut state, &decision, &mut exit);
}

fn handle_menu_keys(
    mut events: MessageReader<KeyboardInput>,
    mut state: ResMut<MenuState>,
    decision: Res<MenuDecision>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut pending_launch: Option<LaunchSpec> = None;
    let mut quit_requested = false;

    for event in events.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        if let Some(digit) = typed_digit(event)
            && ('1'..='8').contains(&digit)
        {
            let idx = (digit as u8 - b'1') as usize;
            state.selected = Mode::ALL[idx];
            state.last_clicked_card = None;
            continue;
        }
        match &event.logical_key {
            Key::ArrowUp => {
                state.selected = state.selected.stepped(-1);
                state.last_clicked_card = None;
            }
            Key::ArrowDown => {
                state.selected = state.selected.stepped(1);
                state.last_clicked_card = None;
            }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "w" | "k" => {
                    state.selected = state.selected.stepped(-1);
                    state.last_clicked_card = None;
                }
                "s" | "j" => {
                    state.selected = state.selected.stepped(1);
                    state.last_clicked_card = None;
                }
                "r" if !event.repeat => {
                    state.last_clicked_card = None;
                    state.reset_selected_options();
                }
                _ => {}
            },
            Key::Enter | Key::Space if !event.repeat => {
                pending_launch.get_or_insert_with(|| state.launch_spec());
            }
            Key::Escape if !event.repeat => {
                quit_requested = true;
            }
            _ => {}
        }
    }

    if quit_requested {
        decision.request_quit();
        exit.write(AppExit::Success);
    } else if let Some(spec) = pending_launch {
        decision.request_launch(spec);
        exit.write(AppExit::Success);
    }
}

fn set_text(text: &mut Text, next: String) {
    if text.0 != next {
        text.0 = next;
    }
}

fn sync_cards(
    state: Res<MenuState>,
    mut cards: Query<(&ModeCard, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (&ModeCard(mode), mut bg, mut border) in &mut cards {
        let meta = meta_of(mode);
        if mode == state.selected {
            bg.0 = tinted_dark(meta.accent, 0.18, 0.96);
            *border = BorderColor::all(accent_rgba(meta.accent, 0.92));
        } else if state.hovered_card == Some(mode) {
            bg.0 = CARD_HOVER_BG;
            *border = BorderColor::all(CARD_HOVER_BORDER);
        } else {
            bg.0 = CARD_IDLE_BG;
            *border = BorderColor::all(CARD_IDLE_BORDER);
        }
    }
}

fn sync_key_badges(
    state: Res<MenuState>,
    mut badges: Query<(&CardKeyBadge, &mut BackgroundColor, &mut BorderColor)>,
    mut key_texts: Query<(&CardKeyText, &mut TextColor)>,
) {
    for (&CardKeyBadge(mode), mut bg, mut border) in &mut badges {
        let meta = meta_of(mode);
        if mode == state.selected {
            bg.0 = accent_rgba(meta.accent, 0.95);
            *border = BorderColor::all(accent_rgba(meta.accent, 1.0));
        } else {
            bg.0 = PILL_BG;
            *border = BorderColor::all(SURFACE_BORDER);
        }
    }
    for (&CardKeyText(mode), mut color) in &mut key_texts {
        color.0 = if mode == state.selected {
            BG_BOTTOM
        } else {
            TEXT_SECONDARY
        };
    }
}

fn sync_detail_chrome(
    state: Res<MenuState>,
    mut detail_panel: Query<&mut BorderColor, (With<DetailPanel>, Without<HeroBanner>)>,
    mut hero_banner: Query<(&mut BackgroundGradient, &mut BorderColor), With<HeroBanner>>,
) {
    let selected_accent = meta_of(state.selected).accent;
    for mut border in &mut detail_panel {
        *border = BorderColor::all(accent_rgba(selected_accent, 0.50));
    }
    for (mut gradient, mut border) in &mut hero_banner {
        *gradient = BackgroundGradient::from(LinearGradient::to_bottom_right(vec![
            ColorStop::auto(tinted_dark(selected_accent, 0.24, 0.96)),
            ColorStop::auto(tinted_dark(selected_accent, 0.06, 0.96)),
        ]));
        *border = BorderColor::all(accent_rgba(selected_accent, 0.45));
    }
}

fn sync_buttons(
    state: Res<MenuState>,
    mut buttons: Query<(
        Entity,
        &MenuAction,
        &mut BackgroundColor,
        &mut BorderColor,
        &Children,
    )>,
    mut label_colors: Query<&mut TextColor>,
) {
    let selected_accent = meta_of(state.selected).accent;
    for (entity, &action, mut bg, mut border, children) in &mut buttons {
        let hovered = state.hovered_button == Some(entity);
        let text_color = match action {
            MenuAction::Launch => {
                bg.0 = tinted_dark(selected_accent, if hovered { 0.44 } else { 0.30 }, 0.98);
                *border = BorderColor::all(accent_rgba(
                    selected_accent,
                    if hovered { 1.0 } else { 0.80 },
                ));
                TEXT_PRIMARY
            }
            MenuAction::Quit => {
                bg.0 = if hovered { QUIT_HOVER_BG } else { QUIT_BG };
                *border = BorderColor::all(if hovered {
                    QUIT_HOVER_BORDER
                } else {
                    QUIT_BORDER
                });
                if hovered {
                    TEXT_PRIMARY
                } else {
                    TEXT_SECONDARY
                }
            }
            _ => {
                if !action.is_enabled(&state) {
                    bg.0 = STEPPER_DISABLED_BG;
                    *border = BorderColor::all(STEPPER_DISABLED_BORDER);
                    STEPPER_DISABLED_TEXT
                } else if hovered {
                    bg.0 = STEPPER_HOVER_BG;
                    *border = BorderColor::all(accent_rgba(selected_accent, 0.72));
                    TEXT_PRIMARY
                } else {
                    bg.0 = STEPPER_BG;
                    *border = BorderColor::all(STEPPER_BORDER);
                    TEXT_PRIMARY
                }
            }
        };
        for child in children.iter() {
            if let Ok(mut color) = label_colors.get_mut(child) {
                color.0 = text_color;
            }
        }
    }
}

fn sync_panels(state: Res<MenuState>, mut panels: Query<(&ContextPanel, &mut Node)>) {
    let configurable = meta_of(state.selected).configurable;
    for (&panel, mut node) in &mut panels {
        let visible = match panel {
            ContextPanel::Reef => state.selected == Mode::Reef,
            ContextPanel::Sumo => state.selected == Mode::Sumo,
            ContextPanel::Controls => !configurable,
        };
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
    }
}

fn sync_texts(state: Res<MenuState>, mut texts: Query<(&MenuTextField, &mut Text)>) {
    let meta = meta_of(state.selected);
    let live_population = population_label(&state);
    for (&field, mut text) in &mut texts {
        let next = match field {
            MenuTextField::DetailModeMeta => format!(
                "MODE: {}  ·  {}  ·  {}",
                meta.mode.name(),
                meta.dimension,
                meta.sides
            ),
            MenuTextField::DetailTitle => meta.title.to_string(),
            MenuTextField::DetailTagline => meta.tagline.to_string(),
            MenuTextField::DetailDescription => meta.description.to_string(),
            MenuTextField::SpecValue(0) => live_population.clone(),
            MenuTextField::SpecValue(1) => meta.camera.to_string(),
            MenuTextField::SpecValue(_) => meta.metric.to_string(),
            MenuTextField::ControlsModeNote => meta.controls_note.to_string(),
            MenuTextField::LaunchButton => format!("Launch {}   [Enter]", meta.title),
            MenuTextField::ReefSize => format!("{} × {}", state.reef.size.x, state.reef.size.y),
            MenuTextField::ReefPrey => state.reef.prey.to_string(),
            MenuTextField::ReefHunters => state.reef.hunters.to_string(),
            MenuTextField::ReefCliPreview => {
                format!("$ {}", LaunchSpec::Reef(state.reef).cli_preview())
            }
            MenuTextField::SumoBots => state.sumo.bots.to_string(),
            MenuTextField::SumoRadius => state.sumo.radius.to_string(),
            MenuTextField::SumoBout => state.sumo.bout_ticks.to_string(),
            MenuTextField::SumoCliPreview => {
                format!("$ {}", LaunchSpec::Sumo(state.sumo).cli_preview())
            }
        };
        set_text(&mut text, next);
    }
}

fn take_menu_shot(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    fonts: Res<MenuFonts>,
    mut shot: ResMut<MenuShot>,
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    if shot.queued {
        if shot.captured {
            if written_since(&shot.path, shot.started) {
                exit.write(AppExit::Success);
            } else {
                warn!("Menu screenshot not saved: {}", shot.path.display());
                exit.write(AppExit::error());
            }
        } else if shot
            .queued_at
            .is_some_and(|queued| time.elapsed().saturating_sub(queued) > CAPTURE_TIMEOUT)
        {
            warn!("Menu screenshot was not captured within {CAPTURE_TIMEOUT:?}.");
            exit.write(AppExit::error());
        }
        return;
    }

    let handles = [fonts.sans.id(), fonts.serif.id()];
    if handles
        .iter()
        .any(|&id| asset_server.load_state(id).is_failed())
    {
        warn!("Cannot take menu screenshot: font asset failed to load.");
        exit.write(AppExit::error());
        return;
    }
    if !handles
        .iter()
        .all(|&id| asset_server.is_loaded_with_dependencies(id))
    {
        if time.elapsed() > CAPTURE_TIMEOUT {
            warn!("Cannot take menu screenshot: fonts did not load within {CAPTURE_TIMEOUT:?}.");
            exit.write(AppExit::error());
        }
        return;
    }

    if shot.settle_frames < SHOT_SETTLE_FRAMES {
        shot.settle_frames += 1;
        return;
    }

    if let Some(dir) = shot.path.parent().filter(|dir| !dir.as_os_str().is_empty())
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        warn!("Cannot create {} for the screenshot: {e}", dir.display());
    }
    commands
        .spawn(Screenshot(shot.target.clone()))
        .observe(save_to_disk(shot.path.clone()))
        .observe(count_menu_capture);
    shot.queued = true;
    shot.queued_at = Some(time.elapsed());
}

fn count_menu_capture(_: On<ScreenshotCaptured>, mut shot: ResMut<MenuShot>) {
    shot.captured = true;
}

#[cfg(test)]
mod tests {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::input::keyboard::KeyCode;
    use bevy::picking::backend::{HitData, PointerHits};
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::{Location, PointerAction, PointerInput};
    use bevy::picking::{InteractionPlugin, PickingPlugin};

    use super::*;

    fn test_menu_app(initial: Option<LaunchSpec>) -> (App, MenuDecision) {
        let decision = MenuDecision::default();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(100),
        ));
        app.add_message::<KeyboardInput>();
        install_menu(&mut app, initial, decision.clone());
        app.update();
        assign_test_hitboxes(&mut app);
        (app, decision)
    }

    fn assign_test_hitboxes(app: &mut App) {
        let interactive: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, Or<(With<ModeCard>, With<MenuAction>)>>()
            .iter(app.world())
            .collect();
        for entity in interactive {
            app.world_mut().entity_mut(entity).insert((
                ComputedNode {
                    size: Vec2::new(200.0, 60.0),
                    inverse_scale_factor: 1.0,
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::ZERO),
            ));
        }
    }

    fn press_key(app: &mut App, key: Key, key_code: KeyCode, repeat: bool) {
        app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
    }

    fn fake_pointer(id: PointerId) -> Pointer {
        Pointer::new(
            id,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        )
    }

    fn fake_hit() -> HitData {
        HitData::new(Entity::PLACEHOLDER, 0.0, None, None)
    }

    fn card_entity(app: &mut App, mode: Mode) -> Entity {
        app.world_mut()
            .query::<(Entity, &ModeCard)>()
            .iter(app.world())
            .find_map(|(e, c)| (c.0 == mode).then_some(e))
            .unwrap()
    }

    fn button_entity(app: &mut App, target: MenuAction) -> Entity {
        app.world_mut()
            .query::<(Entity, &MenuAction)>()
            .iter(app.world())
            .find_map(|(e, &a)| (a == target).then_some(e))
            .unwrap()
    }

    fn root_entity(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, (With<BackgroundGradient>, Without<HeroBanner>)>()
            .single(app.world())
            .unwrap()
    }

    fn click_entity(app: &mut App, entity: Entity, pointer: PointerId, count: u8) {
        press_entity(app, entity, pointer);
        app.world_mut().trigger(PointerClick {
            entity,
            pointer: fake_pointer(pointer),
            button: PointerButton::Primary,
            hit: fake_hit(),
            duration: Duration::from_millis(20),
            count,
        });
        app.update();
    }

    fn click_only(app: &mut App, entity: Entity, pointer: PointerId, count: u8) {
        app.world_mut().trigger(PointerClick {
            entity,
            pointer: fake_pointer(pointer),
            button: PointerButton::Primary,
            hit: fake_hit(),
            duration: Duration::from_millis(20),
            count,
        });
        app.update();
    }

    fn press_entity(app: &mut App, entity: Entity, pointer: PointerId) {
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: fake_pointer(pointer),
            button: PointerButton::Primary,
            hit: fake_hit(),
            count: 1,
        });
    }

    fn drag_entity(app: &mut App, entity: Entity, pointer: PointerId, distance: Vec2) {
        app.world_mut().trigger(PointerDrag {
            entity,
            pointer: fake_pointer(pointer),
            button: PointerButton::Primary,
            distance,
            delta: distance,
        });
    }

    fn release_entity(app: &mut App, entity: Entity, pointer: PointerId) {
        app.world_mut().trigger(PointerRelease {
            entity,
            pointer: fake_pointer(pointer),
            button: PointerButton::Primary,
            hit: fake_hit(),
        });
    }

    fn text_of(app: &mut App, field: MenuTextField) -> String {
        app.world_mut()
            .query::<(&MenuTextField, &Text)>()
            .iter(app.world())
            .find_map(|(&f, text)| (f == field).then(|| text.0.clone()))
            .unwrap()
    }

    fn display_of(app: &mut App, panel: ContextPanel) -> Display {
        app.world_mut()
            .query::<(&ContextPanel, &Node)>()
            .iter(app.world())
            .find_map(|(&p, node)| (p == panel).then_some(node.display))
            .unwrap()
    }

    #[test]
    fn initial_spec_restores_selection_and_mode_options() {
        let custom = LaunchSpec::Reef(ReefConfig {
            prey: 120,
            hunters: 42,
            size: UVec2::new(1920, 1080),
        });
        let (mut app, _) = test_menu_app(Some(custom));
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Reef);
        assert_eq!(display_of(&mut app, ContextPanel::Reef), Display::Flex);
        assert_eq!(display_of(&mut app, ContextPanel::Sumo), Display::None);
        assert_eq!(display_of(&mut app, ContextPanel::Controls), Display::None);
        assert_eq!(text_of(&mut app, MenuTextField::ReefSize), "1920 × 1080");
        assert_eq!(text_of(&mut app, MenuTextField::ReefPrey), "120");
        assert_eq!(text_of(&mut app, MenuTextField::ReefHunters), "42");
        assert_eq!(
            text_of(&mut app, MenuTextField::ReefCliPreview),
            "$ reef --size 1920x1080 --prey 120 --hunters 42"
        );
    }

    #[test]
    fn keyboard_navigation_wraps_selects_resets_and_launches() {
        let (mut app, decision) = test_menu_app(None);
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Fighter);

        press_key(&mut app, Key::ArrowUp, KeyCode::ArrowUp, false);
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Galebone);

        press_key(&mut app, Key::ArrowDown, KeyCode::ArrowDown, false);
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Fighter);

        for expected in Mode::ALL.iter().skip(1) {
            press_key(&mut app, Key::ArrowDown, KeyCode::ArrowDown, false);
            app.update();
            assert_eq!(app.world().resource::<MenuState>().selected, *expected);
        }
        press_key(&mut app, Key::ArrowDown, KeyCode::ArrowDown, false);
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Fighter);

        press_key(&mut app, Key::Character("8".into()), KeyCode::Digit8, false);
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Galebone);
        assert_eq!(display_of(&mut app, ContextPanel::Controls), Display::Flex);
        assert_eq!(text_of(&mut app, MenuTextField::DetailTitle), "Galebone");
        assert_eq!(
            text_of(&mut app, MenuTextField::SpecValue(0)),
            format!("{} spires", StormArena::SIDES[0].actors)
        );

        press_key(&mut app, Key::Character("4".into()), KeyCode::Digit4, false);
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Sumo);
        assert_eq!(display_of(&mut app, ContextPanel::Sumo), Display::Flex);

        let bots_up = button_entity(&mut app, MenuAction::SumoBots(10));
        click_entity(&mut app, bots_up, PointerId::Mouse, 1);
        assert_eq!(app.world().resource::<MenuState>().sumo.bots, 50);

        press_key(&mut app, Key::Character("r".into()), KeyCode::KeyR, false);
        app.update();
        assert_eq!(
            app.world().resource::<MenuState>().sumo,
            SumoConfig::default()
        );

        let radius_up = button_entity(&mut app, MenuAction::SumoRadius(50));
        click_entity(&mut app, radius_up, PointerId::Mouse, 1);
        let bout_down = button_entity(&mut app, MenuAction::SumoBout(-200));
        click_entity(&mut app, bout_down, PointerId::Mouse, 1);

        press_key(&mut app, Key::Enter, KeyCode::Enter, false);
        app.update();
        assert_eq!(
            decision.outcome(),
            MenuOutcome::Launch(LaunchSpec::Sumo(SumoConfig {
                bots: 40,
                radius: 300.0,
                bout_ticks: 800,
            }))
        );
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn escape_always_wins_over_same_frame_launch() {
        for order in [
            [(Key::Enter, KeyCode::Enter), (Key::Escape, KeyCode::Escape)],
            [(Key::Escape, KeyCode::Escape), (Key::Enter, KeyCode::Enter)],
        ] {
            let (mut app, decision) = test_menu_app(None);
            for (key, code) in order {
                press_key(&mut app, key, code, false);
            }
            app.update();
            assert_eq!(decision.outcome(), MenuOutcome::Quit);
            assert_eq!(app.should_exit(), Some(AppExit::Success));
        }

        let (mut app, decision) = test_menu_app(None);
        let launch_btn = button_entity(&mut app, MenuAction::Launch);
        press_entity(&mut app, launch_btn, PointerId::Mouse);
        app.world_mut().trigger(PointerClick {
            entity: launch_btn,
            pointer: fake_pointer(PointerId::Mouse),
            button: PointerButton::Primary,
            hit: fake_hit(),
            duration: Duration::from_millis(20),
            count: 1,
        });
        press_key(&mut app, Key::Escape, KeyCode::Escape, false);
        app.update();
        assert_eq!(decision.outcome(), MenuOutcome::Quit);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn double_click_requires_consecutive_uninterrupted_clicks_within_window() {
        let (mut app, decision) = test_menu_app(None);
        let fighter = card_entity(&mut app, Mode::Fighter);
        let bees = card_entity(&mut app, Mode::Bees);
        let root = root_entity(&mut app);

        click_entity(&mut app, fighter, PointerId::Mouse, 1);
        click_entity(&mut app, bees, PointerId::Mouse, 1);
        click_entity(&mut app, fighter, PointerId::Mouse, 2);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        click_entity(&mut app, root, PointerId::Mouse, 1);
        click_entity(&mut app, fighter, PointerId::Mouse, 2);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        for _ in 0..7 {
            app.update();
        }
        click_entity(&mut app, fighter, PointerId::Mouse, 2);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        press_entity(&mut app, fighter, PointerId::Mouse);
        drag_entity(&mut app, fighter, PointerId::Mouse, Vec2::new(12.0, 0.0));
        click_only(&mut app, fighter, PointerId::Mouse, 2);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        let finger_a = PointerId::Touch(1);
        let finger_b = PointerId::Touch(2);
        press_entity(&mut app, fighter, finger_a);
        drag_entity(&mut app, fighter, finger_a, Vec2::new(14.0, 0.0));
        press_entity(&mut app, fighter, finger_b);
        click_only(&mut app, fighter, finger_b, 1);
        release_entity(&mut app, fighter, finger_b);
        click_only(&mut app, fighter, finger_a, 2);
        release_entity(&mut app, fighter, finger_a);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        click_entity(&mut app, fighter, PointerId::Mouse, 1);
        click_entity(&mut app, fighter, PointerId::Mouse, 2);
        assert_eq!(decision.outcome(), MenuOutcome::Launch(LaunchSpec::Fighter));
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn reef_steppers_scale_density_and_quit_button_work() {
        let (mut app, decision) = test_menu_app(Some(LaunchSpec::Reef(ReefConfig::default())));
        let board_up = button_entity(&mut app, MenuAction::ReefBoard(1));
        click_entity(&mut app, board_up, PointerId::Mouse, 1);
        click_entity(&mut app, board_up, PointerId::Mouse, 1);
        click_entity(&mut app, board_up, PointerId::Mouse, 1);
        assert_eq!(text_of(&mut app, MenuTextField::ReefSize), "1920 × 1080");

        let scale_btn = button_entity(&mut app, MenuAction::ReefScaleDensity);
        click_entity(&mut app, scale_btn, PointerId::Mouse, 1);
        assert_eq!(text_of(&mut app, MenuTextField::ReefPrey), "160");
        assert_eq!(text_of(&mut app, MenuTextField::ReefHunters), "64");

        let quit_btn = button_entity(&mut app, MenuAction::Quit);
        click_entity(&mut app, quit_btn, PointerId::Mouse, 1);
        assert_eq!(decision.outcome(), MenuOutcome::Quit);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn menu_shot_size_parser_scales_valid_dimensions() {
        assert_eq!(
            parse_menu_shot_size("960x640"),
            Some(UVec2::new(1920, 1280))
        );
        assert_eq!(parse_menu_shot_size("0x640"), None);
        assert_eq!(parse_menu_shot_size("5000x640"), None);
        assert_eq!(parse_menu_shot_size("960"), None);
    }

    #[test]
    fn games_metadata_matches_mode_all_order() {
        assert_eq!(GAMES.len(), Mode::ALL.len());
        for (meta, mode) in GAMES.iter().zip(Mode::ALL) {
            assert_eq!(meta.mode, mode);
        }
    }

    #[test]
    fn enter_captures_selected_game_and_options_before_later_keys_in_same_batch() {
        let (mut app, decision) = test_menu_app(None);
        press_key(&mut app, Key::Enter, KeyCode::Enter, false);
        press_key(&mut app, Key::ArrowDown, KeyCode::ArrowDown, false);
        app.update();
        assert_eq!(decision.outcome(), MenuOutcome::Launch(LaunchSpec::Fighter));

        let custom_sumo = SumoConfig {
            bots: 80,
            radius: 500.0,
            bout_ticks: 1500,
        };
        let (mut app, decision) = test_menu_app(Some(LaunchSpec::Sumo(custom_sumo)));
        press_key(&mut app, Key::Enter, KeyCode::Enter, false);
        press_key(&mut app, Key::Character("r".into()), KeyCode::KeyR, false);
        app.update();
        assert_eq!(
            decision.outcome(),
            MenuOutcome::Launch(LaunchSpec::Sumo(custom_sumo))
        );
    }

    #[test]
    fn pointer_press_and_release_bounds_guard_rejects_short_edge_crossings() {
        let decision = MenuDecision::default();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PickingPlugin, InteractionPlugin));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(100),
        ));
        app.add_message::<KeyboardInput>();
        install_menu(&mut app, None, decision.clone());
        app.world_mut().spawn(PointerId::Mouse);
        app.update();

        let target = NormalizedRenderTarget::None {
            width: 1280,
            height: 720,
        };
        let center = Vec2::new(100.0, 100.0);
        let near_inside = Vec2::new(149.0, 100.0);
        let near_outside = Vec2::new(151.0, 100.0);
        let quit_btn = button_entity(&mut app, MenuAction::Quit);
        let bees_card = card_entity(&mut app, Mode::Bees);

        for entity in [quit_btn, bees_card] {
            app.world_mut().entity_mut(entity).insert((
                ComputedNode {
                    size: Vec2::new(200.0, 80.0),
                    inverse_scale_factor: 0.5,
                    ..default()
                },
                UiGlobalTransform::from_translation(center * 2.0),
            ));
        }

        let loc = |pos: Vec2| Location {
            target: target.clone(),
            position: pos,
        };

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(quit_btn, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Move {
                delta: near_outside - near_inside,
            },
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        let quit_clicks: Vec<PointerClick> = app
            .world()
            .resource::<Messages<PointerClick>>()
            .iter_current_update_messages()
            .cloned()
            .collect();
        assert_eq!(quit_clicks.len(), 1);
        assert_eq!(quit_clicks[0].entity, quit_btn);
        assert_eq!(quit_clicks[0].pointer.position, near_outside);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);
        assert!(app.should_exit().is_none());

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Move {
                delta: near_outside - near_inside,
            },
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        let card_clicks: Vec<PointerClick> = app
            .world()
            .resource::<Messages<PointerClick>>()
            .iter_current_update_messages()
            .cloned()
            .collect();
        assert_eq!(card_clicks.len(), 1);
        assert_eq!(card_clicks[0].entity, bees_card);
        assert_eq!(card_clicks[0].pointer.position, near_outside);
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Fighter);

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(quit_btn, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Move {
                delta: near_inside - near_outside,
            },
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(quit_btn, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        let press_outside_clicks: Vec<PointerClick> = app
            .world()
            .resource::<Messages<PointerClick>>()
            .iter_current_update_messages()
            .cloned()
            .collect();
        assert_eq!(press_outside_clicks.len(), 1);
        assert_eq!(press_outside_clicks[0].entity, quit_btn);
        assert_eq!(press_outside_clicks[0].pointer.position, near_inside);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);
        assert!(app.should_exit().is_none());

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Move {
                delta: near_inside - near_outside,
            },
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Fighter);

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        assert_eq!(app.world().resource::<MenuState>().selected, Mode::Bees);
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_outside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Move {
                delta: near_inside - near_outside,
            },
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(bees_card, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        assert_eq!(decision.outcome(), MenuOutcome::Pending);

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(quit_btn, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Press(PointerButton::Primary),
        ));
        app.update();

        app.world_mut().write_message(PointerHits::new(
            PointerId::Mouse,
            vec![(quit_btn, fake_hit())],
            1.0,
        ));
        app.world_mut().write_message(PointerInput::new(
            PointerId::Mouse,
            loc(near_inside),
            PointerAction::Release(PointerButton::Primary),
        ));
        app.update();
        assert_eq!(decision.outcome(), MenuOutcome::Quit);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }
}
