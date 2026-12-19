use crate::{
    play::Game,
    render::{CREAM, GOLD, RED, SKY, at, load, sprite},
    watch::{Control, TILES, status, tile_center, tile_rect},
};
use bevy::prelude::*;
use knotball::{
    ARENAS,
    court::{BUZZER, CENTER},
};

const DIM: Color = Color::srgb_u8(160, 187, 203);
const TEAL: Color = Color::srgb_u8(90, 231, 197);
const TRACK: Color = Color::srgb_u8(36, 61, 75);
const INK: Color = Color::srgb_u8(7, 21, 30);
const SAMPLES: usize = 48;

#[derive(Component, Clone, Copy)]
pub enum Mark {
    Text(Control),
    Button(Control),
    Name,
    Generation,
    Subhead,
    Heat,
    Clock,
    Track,
    Progress,
    Slot(usize, usize),
    Score(usize),
    Line(usize),
    Detail(usize),
    Telemetry(usize),
    FocusScore,
    Stats,
    Champion,
    History,
    Bar(usize),
    Dim,
    Panel,
    Help,
    Title,
    Digits,
    Close,
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../art/Barlow-Bold.ttf").to_vec(),
    ));
    let panel = load(&mut images, include_bytes!("../art/panel.png"));
    let button = load(&mut images, include_bytes!("../art/button.png"));
    commands.spawn((
        Mark::Dim,
        Sprite::from_color(INK.with_alpha(0.84), Vec2::new(1000., 700.)),
        at(CENTER, 31.),
    ));
    commands.spawn((
        Mark::Panel,
        sprite(panel, Vec2::new(660., 451.)),
        at(CENTER, 32.),
    ));
    for control in Control::ALL {
        let rect = control.bounds();
        commands.spawn((
            Mark::Button(control),
            sprite(button.clone(), rect.size()),
            at(
                rect.center(),
                if matches!(control, Control::Confirm | Control::Cancel) {
                    33.
                } else {
                    14.
                },
            ),
        ));
    }
    for i in 0..TILES {
        commands.spawn((
            Mark::Line(i),
            Sprite::from_color(TRACK, Vec2::new(210., 2.)),
            at(tile_center(i) + Vec2::Y * 58., 11.),
        ));
    }
    for i in 0..SAMPLES {
        commands.spawn((
            Mark::Bar(i),
            Sprite::from_color(TEAL, Vec2::ONE),
            at(CENTER, 12.),
        ));
    }
    commands.spawn((
        Mark::Track,
        Sprite::from_color(TRACK, Vec2::new(454., 4.)),
        at(Vec2::new(238., -24.), 12.),
    ));
    commands.spawn((
        Mark::Progress,
        Sprite::from_color(GOLD, Vec2::ONE),
        at(CENTER, 13.),
    ));
    let mut label = |mark, size, x, y| {
        let z = if matches!(
            mark,
            Mark::Title
                | Mark::Help
                | Mark::Close
                | Mark::Digits
                | Mark::Text(Control::Confirm | Control::Cancel)
        ) {
            34.
        } else {
            16.
        };
        commands.spawn((
            mark,
            Text2d::new(""),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(CREAM),
            at(Vec2::new(x, y), z),
        ));
    };
    label(Mark::Name, 23., 65., -52.);
    label(Mark::Generation, 18., 184., -52.);
    label(Mark::Heat, 13., 290., -52.);
    label(Mark::Clock, 16., 360., -52.);
    label(Mark::Subhead, 14., 724., -25.);
    for i in 0..TILES {
        let p = tile_center(i);
        label(Mark::Slot(i, 0), 14., p.x - 69., p.y - 66.);
        label(Mark::Score(i), 15., p.x, p.y - 66.);
        label(Mark::Slot(i, 1), 14., p.x + 69., p.y - 66.);
    }
    label(Mark::FocusScore, 21., 480., 6.);
    for (team, x) in [222., 738.].into_iter().enumerate() {
        label(Mark::Detail(team), 16., x, 6.);
        label(Mark::Telemetry(team), 14., x, 530.);
    }
    label(Mark::Stats, 15., 183., 543.);
    label(Mark::Champion, 14., 819., 543.);
    label(Mark::History, 13., 528., 543.);
    label(Mark::Help, 17., 480., 275.);
    label(Mark::Digits, 46., 480., 190.);
    label(Mark::Title, 30., 480., 103.);
    label(Mark::Close, 15., 480., 453.);
    for ctrl in Control::ALL {
        let p = ctrl.bounds().center();
        label(Mark::Text(ctrl), 14., p.x, p.y);
    }
}

const GUIDE: &str = "64 courts. All 128 players get one opponent per 90-second heat.\nNext round runs all remaining heats to the next generation.\nA goal starts a new rally. The higher score wins. The ring’s half\nbreaks a tie unless the ring is centered.\n\nHeat 1 tests both inherited networks. Only blue changes in heat 2,\nthen only red in heat 3. Each side keeps its best run against the\nsame opponent. Catch the ring to earn credit beyond proximity.\n\nG    Go to generation       E    Next round       Esc    Stop\nN    Normal speed       R    Replay champion       B / F    Switch side\n\nSpace    Pause       + / –    Speed       Left / Right    Browse\nB / F    Inspect leader       C    Play or return       Esc    Grid";
type Parts<'a> = (
    &'a Mark,
    &'a mut Transform,
    &'a mut Visibility,
    Option<&'a mut Sprite>,
    Option<&'a mut Text2d>,
    Option<&'a mut TextColor>,
);

pub fn update(game: Res<Game>, mut query: Query<Parts>) {
    let league = &game.league;
    let watch = &game.watch;
    let leaders = [league.leader(0), league.leader(1)];

    let replay = watch.replay.as_ref();
    let entry = watch.entry.as_deref();
    let valid = watch.destination(league.generation()).is_some();
    let focus = replay
        .map(|r| &r.trial)
        .or_else(|| watch.zoom.map(|i| &league.trials[i]));
    let clock = replay.map_or(league.tick, |r| r.trial.tick);
    let record = replay.map(|r| &league.history[r.index]);
    let recent = record.or_else(|| league.history.back());
    let counts = record.map_or_else(|| league.counts(), |r| r.counts);
    for (mark, mut tf, mut vis, sprite, text, tint) in &mut query {
        if !game.watching {
            *vis = Visibility::Hidden;
            continue;
        }
        let write = |s: String, color: Color| {
            if let Some(mut t) = text
                && t.0 != s
            {
                t.0 = s
            }
            if let Some(mut t) = tint
                && t.0 != color
            {
                t.0 = color
            }
        };
        let mut show = true;
        match *mark {
            Mark::Name => write("KNOTBALL".into(), GOLD),
            Mark::Generation => write(
                format!(
                    "GEN  {}",
                    record.map_or(league.generation(), |r| r.generation)
                ),
                CREAM,
            ),
            Mark::Heat => write(
                if let Some(run) = replay {
                    if run.paused { "PAUSED" } else { "REPLAY" }
                } else if watch.stopped && watch.target.is_none() {
                    "PAUSED"
                } else {
                    ["1 / INHERITED", "2 / BLUE TEST", "3 / RED TEST"][league.heat]
                }
                .into(),
                TEAL,
            ),
            Mark::Clock => {
                let secs = (BUZZER - clock).div_ceil(60);
                write(format!("{}:{:02}", secs / 60, secs % 60), GOLD)
            }
            Mark::Subhead => {
                if let Some(target) = watch.target
                    && replay.is_none()
                {
                    write(
                        format!("Fast-forward to gen {target}     /     Esc to stop"),
                        GOLD,
                    )
                } else {
                    write(
                        if replay.is_some() {
                            "Replay    /    Browse generations with < and >"
                        } else if focus.is_some() {
                            "Click to return to the population"
                        } else {
                            "64 courts   /   128 players   /   Click a court to inspect both"
                        }
                        .into(),
                        DIM,
                    );
                }
            }
            Mark::Track => {}
            Mark::Progress => {
                let w = 454. * clock as f32 / BUZZER as f32;
                sprite.unwrap().custom_size = Some(Vec2::new(w.max(1.), 4.));
                tf.translation = at(Vec2::new(11. + w * 0.5, -24.), 13.).translation;
            }
            Mark::Text(ctrl) | Mark::Button(ctrl) => {
                show = match ctrl {
                    Control::Confirm | Control::Cancel => entry.is_some(),
                    Control::Target | Control::NextRound => replay.is_none(),
                    _ => true,
                };
                let on = game.cursor.is_some_and(|pt| ctrl.bounds().contains(pt));
                let active = match ctrl {
                    Control::Blue => SKY,
                    Control::Red => RED,
                    Control::Play => GOLD,
                    Control::Confirm if valid => GOLD,
                    Control::Confirm => TRACK,
                    Control::NextRound if watch.target.is_some() => GOLD,
                    Control::NextRound => TEAL,
                    Control::Pause if watch.stopped && watch.target.is_none() => TEAL,
                    _ => {
                        if on {
                            Color::srgb_u8(87, 115, 138)
                        } else {
                            Color::srgb_u8(51, 78, 99)
                        }
                    }
                };
                if let Some(mut s) = sprite {
                    s.color = active
                }
                let dark = matches!(
                    ctrl,
                    Control::Blue | Control::Red | Control::Play | Control::NextRound
                ) || (ctrl == Control::Confirm && valid)
                    || (ctrl == Control::Pause && watch.stopped && watch.target.is_none());
                write(ctrl.label(&game), if dark { INK } else { CREAM });
            }
            Mark::Line(i) | Mark::Slot(i, _) | Mark::Score(i) => {
                show = focus.is_none();
                if show {
                    let id = watch.slot(i);
                    let trial = &league.trials[id];
                    let over = game.cursor.is_some_and(|pt| tile_rect(i).contains(pt));
                    if let Some(mut s) = sprite {
                        s.color = if over {
                            CREAM
                        } else if leaders.contains(&id) {
                            GOLD
                        } else {
                            TRACK
                        }
                    }
                    if let Mark::Slot(_, team) = *mark {
                        let name = ["B", "R"][team];
                        write(
                            format!(
                                "{}{:02}  {}",
                                name,
                                trial.slots[team] + 1,
                                status(trial, team)
                            ),
                            if leaders[team] == id {
                                GOLD
                            } else {
                                [SKY, RED][team]
                            },
                        );
                    } else if matches!(mark, Mark::Score(_)) {
                        write(format!("{} – {}", trial.scores[0], trial.scores[1]), CREAM);
                    }
                }
            }
            Mark::FocusScore => {
                show = focus.is_some();
                if let Some(t) = focus {
                    write(format!("{} – {}", t.scores[0], t.scores[1]), GOLD)
                }
            }
            Mark::Detail(team) | Mark::Telemetry(team) => {
                show = focus.is_some();
                if let Some(t) = focus {
                    let r = &t.court.ropes[team];
                    let tint = [SKY, RED][team];
                    if matches!(mark, Mark::Detail(_)) {
                        let name = if replay.is_some_and(|run| run.team == team) {
                            "CHAMP"
                        } else {
                            ["BLUE", "RED"][team]
                        };
                        write(
                            format!(
                                "{} {:02}    /    {} neurons    /    {} genes    /    {:+.1} fitness",
                                name,
                                t.slots[team] + 1,
                                t.neurons(team),
                                t.genes(team),
                                t.fitness(team)
                            ),
                            tint,
                        );
                    } else {
                        let intent = r.intent;
                        let flag = |v| if v { "yes" } else { "no" };
                        write(
                            format!(
                                "X {:+.2}  Y {:+.2}    grip {}    snap {}    peg {}    curls {:+.2} / {:+.2}",
                                intent.steer.x,
                                intent.steer.y,
                                flag(!intent.open),
                                flag(intent.snap),
                                flag(intent.peg),
                                r.curls[1],
                                r.curls[r.curls.len() - 2]
                            ),
                            tint,
                        );
                    }
                }
            }
            Mark::Stats => {
                if focus.is_some() {
                    tf.translation.y = CENTER.y - 609.
                } else {
                    tf.translation.y = CENTER.y - 543.
                }
                write(
                    format!(
                        "{} hooked     /     {} snaps     /     {} braces",
                        counts.hooks, counts.snaps, counts.braces
                    ),
                    CREAM,
                )
            }
            Mark::Champion => {
                tf.translation.y = CENTER.y - if focus.is_some() { 609. } else { 543. };
                write(
                    format!(
                        "{}     /     B {}    R {} genes",
                        if recent.is_some() {
                            "CHAMPS"
                        } else {
                            "FOUNDERS"
                        },
                        record.map_or(league.champion_genes(0), |r| r.genes[0]),
                        record.map_or(league.champion_genes(1), |r| r.genes[1])
                    ),
                    DIM,
                )
            }
            Mark::History => {
                tf.translation.y = CENTER.y - if focus.is_some() { 562. } else { 543. };
                write(
                    recent.map_or_else(
                        || "Hook rate    /    Waiting for generation 1".into(),
                        |r| {
                            format!(
                                "G{}    {:.0}% hooked    /    click to replay",
                                r.generation,
                                r.counts.percent()
                            )
                        },
                    ),
                    TEAL,
                )
            }
            Mark::Bar(i) => {
                let row = league.history.get(i);
                let h = row
                    .map_or(2., |r| {
                        r.counts.percent() * (if focus.is_some() { 0.26 } else { 0.46 })
                    })
                    .max(2.);
                let mut s = sprite.unwrap();
                s.color = if row.is_none() {
                    TRACK
                } else if i == replay.map_or(league.history.len().saturating_sub(1), |r| r.index) {
                    GOLD
                } else {
                    TEAL
                };
                s.custom_size = Some(Vec2::new(4.5, h));
                tf.translation =
                    at(Vec2::new(385. + i as f32 * 6., 602. - h * 0.5), 12.).translation;
            }
            Mark::Digits => {
                show = entry.is_some();
                if let Some(digits) = entry {
                    write(
                        format!("{digits}_"),
                        if digits.is_empty() || valid {
                            TEAL
                        } else {
                            RED
                        },
                    );
                }
            }
            Mark::Dim | Mark::Panel | Mark::Title | Mark::Help | Mark::Close => {
                show = watch.help || entry.is_some();
                if let Some(digits) = entry {
                    let current = league.generation();
                    match mark {
                        Mark::Title => write("Go to generation".into(), GOLD),
                        Mark::Help if valid => write(
                            format!(
                                "Generation {current}    /    {} ahead\nAll 64 courts will keep playing at full speed.",
                                watch.destination(current).unwrap() - current
                            ),
                            CREAM,
                        ),
                        Mark::Help => write(
                            format!(
                                "Current generation    {current}\nEnter a later generation, up to 7 digits."
                            ),
                            if digits.is_empty() { CREAM } else { RED },
                        ),
                        Mark::Close => {
                            write("TYPE A NUMBER     /     BACKSPACE TO EDIT".into(), DIM)
                        }
                        _ => {}
                    }
                } else if matches!(mark, Mark::Title) {
                    write("Watch them evolve".into(), GOLD)
                } else if matches!(mark, Mark::Help) {
                    write(format!("{GUIDE}\nSeed {}", game.seed), CREAM)
                } else if matches!(mark, Mark::Close) {
                    write("CLICK ANYWHERE TO CLOSE".into(), TEAL)
                }
            }
        }
        *vis = if show {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    debug_assert_eq!(league.trials.len(), ARENAS);
}
