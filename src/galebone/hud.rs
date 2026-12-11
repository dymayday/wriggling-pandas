use bevy::prelude::*;

use crate::app::{CustomHud, Panel, Simulation, TICKS_PER_SECOND as APP_TICKS_PER_SECOND};
use crate::game::Game;
use crate::galebone::scene::Observer;
use crate::galebone::storm::{StormArena, StormState};
use crate::world::{ROUND_TICKS, World};

const TICKS_PER_SECOND: u32 = APP_TICKS_PER_SECOND as u32;

const CARD_BG: Color = Color::srgba(0.025, 0.048, 0.095, 0.74);
const CARD_BORDER: Color = Color::srgba(0.28, 0.86, 1.0, 0.65);
const BADGE_BG: Color = Color::srgba(0.04, 0.11, 0.20, 0.90);
const BADGE_BORDER: Color = Color::srgba(0.28, 0.86, 1.0, 0.90);
const BADGE_TEXT: Color = Color::srgb(0.92, 0.99, 1.0);
const WORDMARK_TEXT: Color = Color::srgba(0.66, 0.80, 0.95, 0.92);
const TELEMETRY_TEXT: Color = Color::srgba(0.72, 0.88, 1.0, 0.95);
const GUST_BG: Color = Color::srgba(0.46, 0.22, 0.04, 0.90);
const GUST_BORDER: Color = Color::srgba(1.0, 0.62, 0.18, 0.85);
const GUST_TEXT: Color = Color::srgb(1.0, 0.86, 0.62);
const META_TEXT: Color = Color::srgba(0.64, 0.78, 0.92, 0.85);
const TRACK_BG: Color = Color::srgba(0.05, 0.10, 0.20, 0.90);
const CHIP_BG: Color = Color::srgba(0.04, 0.08, 0.16, 0.86);
const CHIP_BORDER: Color = Color::srgba(0.28, 0.60, 0.85, 0.30);
const CHIP_TEXT: Color = Color::srgba(0.90, 0.95, 1.0, 0.94);
const STATUS_BG: Color = Color::srgba(0.28, 0.14, 0.03, 0.88);
const STATUS_BORDER: Color = Color::srgba(1.0, 0.66, 0.20, 0.55);
const STATUS_TEXT: Color = Color::srgb(1.0, 0.90, 0.72);
const HINT_BG: Color = Color::srgba(0.025, 0.048, 0.095, 0.72);
const HINT_BORDER: Color = Color::srgba(0.28, 0.86, 1.0, 0.40);
const HINT_TEXT: Color = Color::srgba(0.84, 0.96, 1.0, 0.92);

const MEDAL_COLORS: [Color; 3] = [
    Color::srgb(1.0, 208.0 / 255.0, 72.0 / 255.0),
    Color::srgb(216.0 / 255.0, 232.0 / 255.0, 1.0),
    Color::srgb(232.0 / 255.0, 140.0 / 255.0, 72.0 / 255.0),
];

#[derive(Component)]
struct GenBadgeText;

#[derive(Component)]
struct MwhCounterText;

#[derive(Component)]
struct StormTelemetryText;

#[derive(Component)]
struct GustBadge;

#[derive(Component)]
struct BestRoundText;

#[derive(Component)]
struct CountdownText;

#[derive(Component)]
struct CountdownBarFill;

#[derive(Component)]
struct LeaderChipText(usize);

#[derive(Component)]
struct StatusRow;

#[derive(Component)]
struct StatusRowText;

#[derive(Component)]
struct ControlsHintChip;

pub const EXTRA_CONTROLS: &[&str] = &[
    "Wheel: zoom   Drag: orbit   Middle or Shift+Drag: pan",
    "Right-Drag: free-fly (WASD / Q E / Shift)",
    "Click / F / [ ]: follow spire   Z: reset view",
];

pub fn plugin(app: &mut App) {
    app.insert_resource(CustomHud {
        extra_controls: EXTRA_CONTROLS,
    })
    .add_systems(Startup, spawn_galebone_hud)
    .add_systems(
        Update,
        (
            update_hud_header,
            update_hud_storm,
            update_hud_countdown,
            update_hud_leaders,
            update_hud_status,
            sync_controls_hint,
        )
            .after(Simulation),
    );
}

fn font_with_size(font: &FontSource, size: f32) -> TextFont {
    TextFont {
        font: font.clone(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn storm_telemetry(storm: &StormState) -> String {
    if storm.in_break {
        format!("BOUT {}/4 · EYE CALM", storm.bout + 1)
    } else {
        let km_h = (storm.wind_speed * 200.0).round() as u32;
        let deg = (storm.wind_azimuth.to_degrees().rem_euclid(360.0).round() as u32) % 360;
        format!(
            "BOUT {}/4 · CAT-{} · {} km/h · {}°",
            storm.bout + 1,
            storm.category,
            km_h,
            deg
        )
    }
}

fn gust_active(storm: &StormState) -> bool {
    !storm.in_break && (storm.baro_precursor > 0.25 || storm.gust_factor > 0.15)
}

fn format_countdown(ticks: u32) -> String {
    let total_secs = ticks / TICKS_PER_SECOND;
    format!("{}:{:02} · {ticks}", total_secs / 60, total_secs % 60)
}

fn countdown_fill_color(remaining_ratio: f32) -> Color {
    let elapsed = (1.0 - remaining_ratio).clamp(0.0, 1.0);
    Color::srgb(
        0.28 + (0.98 - 0.28) * elapsed,
        0.86 + (0.72 - 0.86) * elapsed,
        1.0 + (0.22 - 1.0) * elapsed,
    )
}

fn set_text(mut text: Mut<Text>, value: String) {
    if text.0 != value {
        text.0 = value;
    }
}

fn spawn_galebone_hud(mut commands: Commands, asset_server: Option<Res<AssetServer>>) {
    let font: FontSource = asset_server
        .map(|assets| assets.load("FiraSans-Regular.ttf").into())
        .unwrap_or_default();

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(10),
                left: px(12),
                width: px(316),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(10), px(8)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(CARD_BORDER),
        ))
        .with_children(|card| {
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(8),
                ..default()
            })
            .with_children(|header| {
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(1)),
                                padding: UiRect::axes(px(6), px(2)),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BackgroundColor(BADGE_BG),
                            BorderColor::all(BADGE_BORDER),
                        ))
                        .with_children(|badge| {
                            badge.spawn((
                                Text("GEN 0".to_string()),
                                font_with_size(&font, 18.0),
                                TextColor(BADGE_TEXT),
                                GenBadgeText,
                            ));
                        });
                        left.spawn((
                            Text("GALEBONE".to_string()),
                            font_with_size(&font, 13.0),
                            TextColor(WORDMARK_TEXT),
                        ));
                    });
                header.spawn((
                    Text("0 MWh".to_string()),
                    font_with_size(&font, 12.0),
                    TextColor(META_TEXT),
                    MwhCounterText,
                ));
            });

            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(6),
                ..default()
            })
            .with_children(|storm_row| {
                storm_row.spawn((
                    Text(String::new()),
                    font_with_size(&font, 11.0),
                    TextColor(TELEMETRY_TEXT),
                    StormTelemetryText,
                ));
                storm_row
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1)),
                            padding: UiRect::axes(px(6), px(2)),
                            border_radius: BorderRadius::all(px(4)),
                            display: Display::None,
                            ..default()
                        },
                        BackgroundColor(GUST_BG),
                        BorderColor::all(GUST_BORDER),
                        GustBadge,
                    ))
                    .with_children(|gust| {
                        gust.spawn((
                            Text("GUST".to_string()),
                            font_with_size(&font, 9.0),
                            TextColor(GUST_TEXT),
                        ));
                    });
            });

            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(6),
                ..default()
            })
            .with_children(|meta| {
                meta.spawn((
                    Text(String::new()),
                    font_with_size(&font, 10.0),
                    TextColor(META_TEXT),
                    BestRoundText,
                ));
                meta.spawn((
                    Text(String::new()),
                    font_with_size(&font, 10.0),
                    TextColor(META_TEXT),
                    CountdownText,
                ));
            });

            card.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: px(5),
                    border_radius: BorderRadius::all(px(3)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(TRACK_BG),
            ))
            .with_children(|track| {
                track.spawn((
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(px(3)),
                        ..default()
                    },
                    BackgroundColor(countdown_fill_color(1.0)),
                    CountdownBarFill,
                ));
            });

            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                column_gap: px(6),
                ..default()
            })
            .with_children(|chips| {
                for (rank, &medal) in MEDAL_COLORS.iter().enumerate() {
                    chips.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            column_gap: px(6),
                            padding: UiRect::axes(px(6), px(4)),
                            border: UiRect::all(px(1)),
                            border_radius: BorderRadius::all(px(4)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(CHIP_BG),
                        BorderColor::all(CHIP_BORDER),
                    ))
                    .with_children(|chip| {
                        chip.spawn((
                            Node {
                                width: px(3),
                                height: px(14),
                                border_radius: BorderRadius::all(px(2)),
                                ..default()
                            },
                            BackgroundColor(medal),
                        ));
                        chip.spawn((
                            Text(String::new()),
                            font_with_size(&font, 10.0),
                            TextColor(CHIP_TEXT),
                            LeaderChipText(rank),
                        ));
                    });
                }
            });

            card.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(8), px(4)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(4)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(STATUS_BG),
                BorderColor::all(STATUS_BORDER),
                StatusRow,
            ))
            .with_children(|status| {
                status.spawn((
                    Text(String::new()),
                    font_with_size(&font, 10.0),
                    TextColor(STATUS_TEXT),
                    StatusRowText,
                ));
            });
        });

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(10),
                right: px(12),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(8), px(4)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(HINT_BG),
            BorderColor::all(HINT_BORDER),
            ControlsHintChip,
        ))
        .with_children(|hint| {
            hint.spawn((
                Text("? Controls".to_string()),
                font_with_size(&font, 10.0),
                TextColor(HINT_TEXT),
            ));
        });
}

fn update_hud_header(
    badge: Single<&mut Text, (With<GenBadgeText>, Without<MwhCounterText>)>,
    counter: Single<&mut Text, (With<MwhCounterText>, Without<GenBadgeText>)>,
    game: Res<Game<StormArena>>,
) {
    set_text(badge.into_inner(), format!("GEN {}", game.generation));
    set_text(counter.into_inner(), format!("{} MWh", game.tally(0)));
}

fn update_hud_storm(
    telemetry: Single<&mut Text, With<StormTelemetryText>>,
    mut gust: Single<&mut Node, With<GustBadge>>,
    game: Res<Game<StormArena>>,
) {
    set_text(telemetry.into_inner(), storm_telemetry(&game.world.storm));
    let display = if gust_active(&game.world.storm) {
        Display::Flex
    } else {
        Display::None
    };
    if gust.display != display {
        gust.display = display;
    }
}

fn update_hud_countdown(
    best: Single<&mut Text, (With<BestRoundText>, Without<CountdownText>)>,
    countdown: Single<&mut Text, (With<CountdownText>, Without<BestRoundText>)>,
    mut fill: Single<&mut Node, With<CountdownBarFill>>,
    mut fill_color: Single<&mut BackgroundColor, With<CountdownBarFill>>,
    game: Res<Game<StormArena>>,
) {
    set_text(
        best.into_inner(),
        match game.best_round.first() {
            Some(Some((mwh, best_gen))) => format!("Best {mwh} MWh (Gen {best_gen})"),
            _ => String::new(),
        },
    );
    set_text(countdown.into_inner(), format_countdown(game.countdown));
    let ratio = (game.countdown as f32 / ROUND_TICKS as f32).clamp(0.0, 1.0);
    let width = Val::Percent(ratio * 100.0);
    if fill.width != width {
        fill.width = width;
    }
    let color = countdown_fill_color(ratio);
    if fill_color.0 != color {
        fill_color.0 = color;
    }
}

fn update_hud_leaders(
    mut chips: Query<(&LeaderChipText, &mut Text)>,
    game: Res<Game<StormArena>>,
) {
    let top = game.top(0, 3);
    for (rank, text) in &mut chips {
        set_text(
            text,
            match top.get(rank.0) {
                Some(&id) => format!(
                    "#{} · {}T · {}",
                    id + 1,
                    game.world.towers.get(id).map_or(0, |tower| tower.intact_tiers),
                    game.world.score(id)
                ),
                None => "—".to_string(),
            },
        );
    }
}

fn update_hud_status(
    mut row: Single<&mut Node, With<StatusRow>>,
    text: Single<&mut Text, With<StatusRowText>>,
    game: Res<Game<StormArena>>,
    observer: Option<Res<Observer>>,
) {
    let status = if let Some(target) = game.fast_forward {
        Some(format!("Fast-forwarding -> Gen {target}"))
    } else if let Some(digits) = &game.gen_input {
        Some(format!("Jump to Gen: {digits}_"))
    } else {
        observer
            .as_ref()
            .and_then(|obs| obs.follow)
            .filter(|&id| id < game.world.towers.len())
            .map(|id| format!("Following Spire #{}", id + 1))
    };

    if let Some(message) = status {
        if row.display != Display::Flex {
            row.display = Display::Flex;
        }
        set_text(text.into_inner(), message);
    } else if row.display != Display::None {
        row.display = Display::None;
    }
}

fn sync_controls_hint(
    mut hint: Single<&mut Node, With<ControlsHintChip>>,
    panels: Query<(&Panel, &Visibility)>,
) {
    let display = if panels
        .iter()
        .any(|(&panel, &vis)| panel == Panel::Controls && vis != Visibility::Hidden)
    {
        Display::None
    } else {
        Display::Flex
    };
    if hint.display != display {
        hint.display = display;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storm(in_break: bool, wind_speed: f32, wind_azimuth: f32) -> StormState {
        StormState {
            bout: 1,
            bout_tick: 120,
            in_break,
            wind_vec: Vec2::new(wind_speed, 0.0),
            wind_speed,
            wind_azimuth,
            gust_factor: 0.0,
            baro_precursor: 0.0,
            vortex_intensity: 0.5,
            category: 3,
            lightning_flash: 0.2,
        }
    }

    fn text_of<T: Component>(app: &mut App) -> String {
        let world = app.world_mut();
        world
            .query_filtered::<&Text, With<T>>()
            .single(world)
            .unwrap()
            .0
            .clone()
    }

    fn node_of<T: Component>(app: &mut App) -> Node {
        let world = app.world_mut();
        world
            .query_filtered::<&Node, With<T>>()
            .single(world)
            .unwrap()
            .clone()
    }

    #[test]
    fn formats_storm_telemetry_and_countdown() {
        assert_eq!(
            storm_telemetry(&storm(false, 0.5, std::f32::consts::PI)),
            "BOUT 2/4 · CAT-3 · 100 km/h · 180°"
        );
        assert_eq!(
            storm_telemetry(&storm(true, 0.9, -2.5)),
            "BOUT 2/4 · EYE CALM"
        );
        let ticks = TICKS_PER_SECOND + 5;
        assert_eq!(format_countdown(ticks), format!("0:01 · {ticks}"));
        let long = TICKS_PER_SECOND * 125 + 3;
        assert_eq!(format_countdown(long), format!("2:05 · {long}"));
        assert!(!gust_active(&storm(false, 0.5, 0.0)));
        let mut gusted = storm(false, 0.5, 0.0);
        gusted.baro_precursor = 0.3;
        assert!(gust_active(&gusted));
        let mut gustier = storm(false, 0.5, 0.0);
        gustier.gust_factor = 0.2;
        assert!(gust_active(&gustier));
        assert!(!gust_active(&storm(true, 0.5, 0.0)));
    }

    #[test]
    fn hud_systems_spawn_and_update_in_minimal_app() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Game::<StormArena>::start(&[4], Vec2::splat(100.0), 0));
        let observer = Observer {
            follow: Some(2),
            ..Observer::default()
        };
        app.insert_resource(observer);
        app.add_systems(Startup, spawn_galebone_hud);
        app.add_systems(
            Update,
            (
                update_hud_header,
                update_hud_storm,
                update_hud_countdown,
                update_hud_leaders,
                update_hud_status,
                sync_controls_hint,
            ),
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.generation = 3;
            game.countdown = ROUND_TICKS / 2;
            game.best_round.resize(1, None);
            game.best_round[0] = Some((123, 2));
            game.world.storm.baro_precursor = 0.6;
        }

        app.update();

        assert_eq!(text_of::<GenBadgeText>(&mut app), "GEN 3");
        let tally = app.world().resource::<Game<StormArena>>().tally(0);
        assert_eq!(text_of::<MwhCounterText>(&mut app), format!("{tally} MWh"));

        let expected_telemetry = {
            let game = app.world().resource::<Game<StormArena>>();
            storm_telemetry(&game.world.storm)
        };
        assert_eq!(text_of::<StormTelemetryText>(&mut app), expected_telemetry);

        assert_eq!(node_of::<GustBadge>(&mut app).display, Display::Flex);

        assert_eq!(text_of::<BestRoundText>(&mut app), "Best 123 MWh (Gen 2)");
        let countdown_ticks = app.world().resource::<Game<StormArena>>().countdown;
        assert_eq!(
            text_of::<CountdownText>(&mut app),
            format_countdown(countdown_ticks)
        );
        let ratio = (countdown_ticks as f32 / ROUND_TICKS as f32).clamp(0.0, 1.0);
        assert_eq!(
            node_of::<CountdownBarFill>(&mut app).width,
            Val::Percent(ratio * 100.0)
        );

        let chip_count = {
            let world = app.world_mut();
            world
                .query_filtered::<&LeaderChipText, ()>()
                .iter(world)
                .count()
        };
        assert_eq!(chip_count, 3);

        assert_eq!(node_of::<StatusRow>(&mut app).display, Display::Flex);
        assert_eq!(text_of::<StatusRowText>(&mut app), "Following Spire #3");

        app.world_mut().resource_mut::<Game<StormArena>>().fast_forward = Some(5);
        app.update();
        assert_eq!(
            text_of::<StatusRowText>(&mut app),
            "Fast-forwarding -> Gen 5"
        );

        assert_eq!(node_of::<ControlsHintChip>(&mut app).display, Display::Flex);

        app.world_mut().spawn((Panel::Scores, Visibility::Visible));
        app.update();
        assert_eq!(node_of::<ControlsHintChip>(&mut app).display, Display::Flex);

        app.world_mut().spawn((Panel::Controls, Visibility::Visible));
        app.update();
        assert_eq!(node_of::<ControlsHintChip>(&mut app).display, Display::None);

        assert_eq!(
            storm_telemetry(&storm(false, 0.5, 359.8_f32.to_radians())),
            "BOUT 2/4 · CAT-3 · 100 km/h · 0°"
        );
    }
}
