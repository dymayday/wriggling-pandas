use bevy::prelude::*;

use crate::app::{CustomHud, Panel, Simulation, TICKS_PER_SECOND as APP_TICKS_PER_SECOND};
use crate::brains::arena::Nebula;
use crate::brains::draw::CameraRig;
use crate::game::Game;
use crate::world::{ROUND_TICKS, World};

const CARD_BG: Color = Color::srgba(6.0 / 255.0, 10.0 / 255.0, 26.0 / 255.0, 0.80);
const CARD_BORDER: Color = Color::srgba(65.0 / 255.0, 225.0 / 255.0, 1.0, 0.65);
const BADGE_BG: Color = Color::srgba(0.03, 0.16, 0.25, 0.92);
const BADGE_BORDER: Color = Color::srgba(0.26, 0.90, 1.0, 0.90);
const BADGE_TEXT: Color = Color::srgb(0.92, 0.99, 1.0);
const WORDMARK_TEXT: Color = Color::srgba(0.76, 0.80, 1.0, 0.92);
const LOBS_TEXT: Color = Color::srgba(0.62, 0.94, 1.0, 0.95);
const META_TEXT: Color = Color::srgba(0.68, 0.82, 0.96, 0.85);
const TRACK_BG: Color = Color::srgba(0.08, 0.13, 0.28, 0.88);
const CHIP_BG: Color = Color::srgba(0.05, 0.08, 0.20, 0.86);
const CHIP_BORDER: Color = Color::srgba(0.28, 0.56, 0.82, 0.30);
const CHIP_TEXT: Color = Color::srgba(0.90, 0.95, 1.0, 0.94);
const STATUS_BG: Color = Color::srgba(0.16, 0.06, 0.24, 0.85);
const STATUS_BORDER: Color = Color::srgba(0.82, 0.36, 1.0, 0.58);
const STATUS_TEXT: Color = Color::srgb(0.96, 0.88, 1.0);
const HINT_BG: Color = Color::srgba(6.0 / 255.0, 10.0 / 255.0, 26.0 / 255.0, 0.72);
const HINT_BORDER: Color = Color::srgba(65.0 / 255.0, 225.0 / 255.0, 1.0, 0.40);
const HINT_TEXT: Color = Color::srgba(0.84, 0.96, 1.0, 0.92);

const MEDAL_COLORS: [Color; 3] = [
    Color::srgb(1.0, 208.0 / 255.0, 72.0 / 255.0),
    Color::srgb(216.0 / 255.0, 232.0 / 255.0, 1.0),
    Color::srgb(232.0 / 255.0, 140.0 / 255.0, 72.0 / 255.0),
];

#[derive(Component)]
struct GenBadgeText;

#[derive(Component)]
struct LobsCounterText;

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

const EXTRA_CONTROLS: &[&str] = &[
    "Wheel: zoom / fly dolly",
    "Drag: orbit   Middle or Shift+Drag: pan",
    "Right-Drag or V: free-fly (WASD / Q E / Shift)",
    "F: follow top 3   Z: reset view",
];

/// Registers the Glass Brains custom sci-fi glassmorphic HUD.
pub fn plugin(app: &mut App) {
    app.insert_resource(CustomHud {
        extra_controls: EXTRA_CONTROLS,
    })
    .add_systems(Startup, spawn_brains_hud)
    .add_systems(
        Update,
        (
            update_hud_header,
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

const TICKS_PER_SECOND: u32 = APP_TICKS_PER_SECOND as u32;

fn format_countdown(ticks: u32) -> String {
    let total_secs = ticks / TICKS_PER_SECOND;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02} · {ticks}")
}

fn countdown_fill_color(remaining_ratio: f32) -> Color {
    let elapsed = (1.0 - remaining_ratio).clamp(0.0, 1.0);
    Color::srgb(
        0.22 + (0.94 - 0.22) * elapsed,
        0.90 + (0.30 - 0.90) * elapsed,
        1.0 + (0.95 - 1.0) * elapsed,
    )
}

fn spawn_brains_hud(mut commands: Commands, asset_server: Option<Res<AssetServer>>) {
    let font_handle: FontSource = asset_server
        .map(|assets| assets.load("FiraSans-Regular.ttf").into())
        .unwrap_or_default();

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(10),
                left: px(12),
                width: px(326),
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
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
                                border: UiRect::all(px(1)),
                                padding: UiRect::axes(px(8), px(2)),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BackgroundColor(BADGE_BG),
                            BorderColor::all(BADGE_BORDER),
                        ))
                        .with_children(|badge| {
                            badge.spawn((
                                Text::new("GEN 0"),
                                font_with_size(&font_handle, 18.0),
                                TextColor(BADGE_TEXT),
                                GenBadgeText,
                            ));
                        });

                        left.spawn((
                            Text::new("GLASS BRAINS"),
                            font_with_size(&font_handle, 13.0),
                            TextColor(WORDMARK_TEXT),
                        ));
                    });

                header.spawn((
                    Text::new("LOBOTOMIES 0"),
                    font_with_size(&font_handle, 12.0),
                    TextColor(LOBS_TEXT),
                    LobsCounterText,
                ));
            });

            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            })
            .with_children(|progress| {
                progress
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|meta| {
                        meta.spawn((
                            Text::new(""),
                            font_with_size(&font_handle, 10.5),
                            TextColor(META_TEXT),
                            BestRoundText,
                        ));
                        meta.spawn((
                            Text::new(format_countdown(ROUND_TICKS)),
                            font_with_size(&font_handle, 10.5),
                            TextColor(META_TEXT),
                            CountdownText,
                        ));
                    });

                progress
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: px(4),
                            border_radius: BorderRadius::all(px(2)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(TRACK_BG),
                    ))
                    .with_children(|track| {
                        track.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                border_radius: BorderRadius::all(px(2)),
                                ..default()
                            },
                            BackgroundColor(countdown_fill_color(1.0)),
                            CountdownBarFill,
                        ));
                    });
            });

            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                column_gap: px(6),
                ..default()
            })
            .with_children(|leaders| {
                for (rank, &medal) in MEDAL_COLORS.iter().enumerate() {
                    leaders
                        .spawn((
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: px(5),
                                border: UiRect::all(px(1)),
                                padding: UiRect::axes(px(5), px(3)),
                                border_radius: BorderRadius::all(px(4)),
                                ..default()
                            },
                            BackgroundColor(CHIP_BG),
                            BorderColor::all(CHIP_BORDER),
                        ))
                        .with_children(|chip| {
                            chip.spawn((
                                Node {
                                    width: px(3),
                                    height: px(13),
                                    border_radius: BorderRadius::all(px(2)),
                                    ..default()
                                },
                                BackgroundColor(medal),
                            ));
                            chip.spawn((
                                Text::new("—"),
                                font_with_size(&font_handle, 11.0),
                                TextColor(CHIP_TEXT),
                                LeaderChipText(rank),
                            ));
                        });
                }
            });

            card.spawn((
                Node {
                    width: Val::Percent(100.0),
                    display: Display::None,
                    border: UiRect::all(px(1)),
                    padding: UiRect::axes(px(7), px(3)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(STATUS_BG),
                BorderColor::all(STATUS_BORDER),
                StatusRow,
            ))
            .with_children(|row| {
                row.spawn((
                    Text::new(""),
                    font_with_size(&font_handle, 11.0),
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
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(10), px(5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(HINT_BG),
            BorderColor::all(HINT_BORDER),
            Visibility::Inherited,
            ControlsHintChip,
        ))
        .with_children(|hint| {
            hint.spawn((
                Text::new("? Controls  ·  Drag · Pan · V Fly · F · Z"),
                font_with_size(&font_handle, 12.0),
                TextColor(HINT_TEXT),
            ));
        });
}

fn update_text(text: &mut Text, next: String) {
    if text.0 != next {
        text.0 = next;
    }
}

fn update_hud_header(
    game: Res<Game<Nebula>>,
    mut gen_text: Query<&mut Text, With<GenBadgeText>>,
    mut lobs_text: Query<&mut Text, (With<LobsCounterText>, Without<GenBadgeText>)>,
) {
    for mut text in &mut gen_text {
        update_text(&mut text, format!("GEN {}", game.generation));
    }
    for mut text in &mut lobs_text {
        update_text(&mut text, format!("LOBOTOMIES {}", game.tally(0)));
    }
}

fn update_hud_countdown(
    game: Res<Game<Nebula>>,
    mut best_text: Query<&mut Text, With<BestRoundText>>,
    mut countdown_text: Query<&mut Text, (With<CountdownText>, Without<BestRoundText>)>,
    mut bar_fill: Query<(&mut Node, &mut BackgroundColor), With<CountdownBarFill>>,
) {
    let best_label = match game.best_round.first().copied().flatten() {
        Some((tally, generation)) => format!("BEST {tally} · G{generation}"),
        None => String::new(),
    };
    for mut text in &mut best_text {
        update_text(&mut text, best_label.clone());
    }
    for mut text in &mut countdown_text {
        update_text(&mut text, format_countdown(game.countdown));
    }
    let ratio = (game.countdown as f32 / ROUND_TICKS as f32).clamp(0.0, 1.0);
    for (mut node, mut color) in &mut bar_fill {
        node.width = Val::Percent(ratio * 100.0);
        color.0 = countdown_fill_color(ratio);
    }
}

fn update_hud_leaders(
    game: Res<Game<Nebula>>,
    mut leader_chips: Query<(&LeaderChipText, &mut Text)>,
) {
    let leaders = game.top(0, 3);
    for (&LeaderChipText(rank), mut text) in &mut leader_chips {
        let label = match leaders.get(rank) {
            Some(&specimen) => {
                let score = game.world.score(game.actor(0, specimen));
                format!("{specimen} · {score}")
            }
            None => "—".to_string(),
        };
        update_text(&mut text, label);
    }
}

fn update_hud_status(
    game: Res<Game<Nebula>>,
    rig: Option<Res<CameraRig>>,
    mut status_row: Query<&mut Node, With<StatusRow>>,
    mut status_text: Query<&mut Text, With<StatusRowText>>,
) {
    let status = match (&game.gen_input, game.fast_forward) {
        (Some(typed), _) => Some(format!("Go to gen: {typed}_")),
        (None, Some(target)) => Some(format!("Fast-forward → gen {target}")),
        (None, None) => match rig.as_deref() {
            Some(r) if r.is_flying() => {
                Some("FREE FLY · WASD/QE · Shift boost · V/Esc exit".to_string())
            }
            Some(r) => r
                .follow_rank
                .map(|rank| format!("FOLLOW #{} · F cycle · Z reset", rank + 1)),
            None => None,
        },
    };

    let target_display = if status.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut status_row {
        if node.display != target_display {
            node.display = target_display;
        }
    }
    if let Some(status_label) = status {
        for mut text in &mut status_text {
            update_text(&mut text, status_label.clone());
        }
    }
}

fn sync_controls_hint(
    panels: Query<(&Panel, &Visibility)>,
    mut hints: Query<&mut Visibility, (With<ControlsHintChip>, Without<Panel>)>,
) {
    let controls_visible = panels
        .iter()
        .any(|(&panel, &vis)| panel == Panel::Controls && vis != Visibility::Hidden);
    let desired = if controls_visible {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut vis in &mut hints {
        if *vis != desired {
            *vis = desired;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app;
    use crate::world::WORLD_SIZE;
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
    use std::time::Duration;

    fn test_brains_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
        app.add_message::<KeyboardInput>();
        app::plugin::<Nebula>(vec![Nebula::SIDES[0].actors], WORLD_SIZE)(&mut app);
        plugin(&mut app);
        app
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

    #[test]
    fn hud_updates_telemetry_and_swaps_controls_hint() {
        let mut app = test_brains_app();
        app.update();

        let controls_panel = app
            .world_mut()
            .query::<(Entity, &Panel)>()
            .iter(app.world())
            .find_map(|(e, &p)| (p == Panel::Controls).then_some(e))
            .unwrap();
        let hint_chip = app
            .world_mut()
            .query_filtered::<Entity, With<ControlsHintChip>>()
            .single(app.world())
            .unwrap();

        assert_eq!(
            app.world().get::<Visibility>(controls_panel),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            app.world().get::<Visibility>(hint_chip),
            Some(&Visibility::Inherited)
        );

        {
            let mut game = app.world_mut().resource_mut::<Game<Nebula>>();
            game.generation = 120;
            game.countdown = ROUND_TICKS / 2;
            game.best_round = vec![Some((19, 88))];
            game.world.ships[14].combat_points = 350.0;
            game.world.ships[14].lobotomies = 15;
            game.world.ships[3].combat_points = 210.0;
            game.world.ships[3].lobotomies = 7;
            game.world.ships[9].combat_points = 95.0;
            game.gen_input = Some("200".into());
        }
        app.update();

        let gen_label = app
            .world_mut()
            .query_filtered::<&Text, With<GenBadgeText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert_eq!(gen_label, "GEN 120");

        let lobs = app
            .world_mut()
            .query_filtered::<&Text, With<LobsCounterText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert_eq!(lobs, "LOBOTOMIES 22");

        let countdown = app
            .world_mut()
            .query_filtered::<&Text, With<CountdownText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert_eq!(countdown, format_countdown(ROUND_TICKS / 2));

        let best = app
            .world_mut()
            .query_filtered::<&Text, With<BestRoundText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert_eq!(best, "BEST 19 · G88");

        let mut leaders = app
            .world_mut()
            .query::<(&LeaderChipText, &Text)>()
            .iter(app.world())
            .map(|(chip, text)| (chip.0, text.0.clone()))
            .collect::<Vec<_>>();
        leaders.sort_by_key(|(rank, _)| *rank);
        assert_eq!(
            leaders,
            vec![
                (0, "14 · 350".to_string()),
                (1, "3 · 210".to_string()),
                (2, "9 · 95".to_string()),
            ]
        );

        let status_display = app
            .world_mut()
            .query_filtered::<&Node, With<StatusRow>>()
            .single(app.world())
            .unwrap()
            .display;
        assert_eq!(status_display, Display::Flex);
        let status_label = app
            .world_mut()
            .query_filtered::<&Text, With<StatusRowText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert_eq!(status_label, "Go to gen: 200_");

        app.world_mut().resource_mut::<Game<Nebula>>().gen_input = None;
        press(&mut app, Key::Character("?".into()));
        assert_eq!(
            app.world().get::<Visibility>(controls_panel),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            app.world().get::<Visibility>(hint_chip),
            Some(&Visibility::Hidden)
        );

        app.world_mut().resource_mut::<Game<Nebula>>().gen_input = None;
        press(&mut app, Key::Character("?".into()));
        assert_eq!(
            app.world().get::<Visibility>(controls_panel),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            app.world().get::<Visibility>(hint_chip),
            Some(&Visibility::Inherited)
        );

        let mut fly_rig = CameraRig::default();
        fly_rig.fly_toggled = true;
        app.insert_resource(fly_rig);
        app.update();
        let fly_status = app
            .world_mut()
            .query_filtered::<&Text, With<StatusRowText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert!(fly_status.starts_with("FREE FLY"));

        let mut follow_rig = CameraRig::default();
        follow_rig.follow_rank = Some(1);
        app.insert_resource(follow_rig);
        app.update();
        let follow_status = app
            .world_mut()
            .query_filtered::<&Text, With<StatusRowText>>()
            .single(app.world())
            .unwrap()
            .0
            .clone();
        assert!(follow_status.starts_with("FOLLOW #2"));
    }
}
