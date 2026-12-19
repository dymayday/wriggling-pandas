use crate::{
    play::{Action, Game, Phase},
    render::{CREAM, GOLD, RED, SKY, at, load, sprite},
};
use bevy::prelude::*;
use knotball::court::{BUZZER, CENTER};

const PALE: Color = Color::srgb_u8(171, 199, 212);
const INK: Color = Color::srgb_u8(6, 23, 35);

#[derive(Component, Clone, Copy)]
pub enum Item {
    Chrome,
    Score(usize),
    Timer,
    Hint,
    Stats,
    Badge,
    Name(usize),
    Status,
    Curtain,
    Panel,
    Title,
    Explanation,
    Plate(Action),
    Caption(Action),
    Meter,
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let header = load(&mut images, include_bytes!("../art/header.png"));
    let footer = load(&mut images, include_bytes!("../art/footer.png"));
    let panel = load(&mut images, include_bytes!("../art/panel.png"));
    let badge = load(&mut images, include_bytes!("../art/badge.png"));
    let plate = load(&mut images, include_bytes!("../art/button.png"));
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../art/Barlow-Bold.ttf").to_vec(),
    ));
    for (image, y) in [(header, -40.), (footer, 580.)] {
        commands.spawn((
            Item::Chrome,
            sprite(image, Vec2::new(960., 80.)),
            at(Vec2::new(480., y), 0.),
        ));
    }
    commands.spawn((
        Item::Badge,
        sprite(badge, Vec2::new(220., 40.)),
        at(CENTER, 14.),
    ));
    commands.spawn((
        Item::Curtain,
        Sprite::from_color(INK.with_alpha(0.78), CENTER * 2.),
        at(CENTER, 20.),
    ));
    commands.spawn((
        Item::Panel,
        sprite(panel, Vec2::new(560., 370.)),
        at(CENTER, 21.),
    ));
    commands.spawn((
        Item::Meter,
        Sprite::from_color(SKY, Vec2::ONE),
        at(CENTER, 26.),
    ));
    for action in Action::ALL {
        commands.spawn((
            Item::Plate(action),
            sprite(plate.clone(), Vec2::ONE),
            at(CENTER, 25.),
        ));
    }
    let mut label = |item, size, pt| {
        commands.spawn((
            item,
            Text2d::new(""),
            TextFont {
                font: font.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextLayout::justify(Justify::Center),
            TextColor(CREAM),
            at(
                pt,
                match item {
                    Item::Caption(_) => 27.,
                    Item::Title | Item::Explanation => 22.,
                    _ => 15.,
                },
            ),
        ));
    };
    for (i, x) in [399., 561.].into_iter().enumerate() {
        label(Item::Score(i), 42., Vec2::new(x, -41.));
        label(
            Item::Name(i),
            17.,
            Vec2::new(if i == 0 { 295. } else { 665. }, 214.),
        );
    }
    label(Item::Timer, 26., Vec2::new(480., -49.));
    label(Item::Hint, 19., Vec2::new(177., 568.));
    label(Item::Stats, 14., Vec2::new(177., 592.));
    label(Item::Status, 18., CENTER);
    label(Item::Title, 38., CENTER);
    label(Item::Explanation, 18., CENTER);
    for action in Action::ALL {
        label(
            Item::Caption(action),
            if matches!(
                action,
                Action::Sound | Action::Help | Action::Pause | Action::Population
            ) {
                14.
            } else {
                18.
            },
            CENTER,
        );
    }
}

fn caption(action: Action, g: &Game) -> String {
    let court = g.session.court();
    let me = &court.ropes[0];
    match action {
        Action::Sound => {
            if g.audio {
                "SOUND ON"
            } else {
                "MUTED"
            }
        }
        Action::Help => {
            if g.help {
                "CLOSE"
            } else {
                "HELP"
            }
        }
        Action::Pause => {
            if g.phase == Phase::Paused {
                "PLAY"
            } else {
                "II"
            }
        }
        Action::Brace => {
            if me.brace > 0 {
                "BRACED"
            } else if court.pegs[3].is_some() {
                "PEG USED"
            } else if g.phase == Phase::Playing && !action.enabled(g) {
                "BLOCKED"
            } else {
                "BRACE   E"
            }
        }
        Action::Snap => {
            if me.cool > 0 {
                return format!("SNAP   {:.1}s", me.cool as f32 / 60.);
            } else {
                "SNAP   SPACE"
            }
        }
        Action::Continue => {
            if g.help {
                "BACK"
            } else {
                match g.phase {
                    Phase::Paused => "RESUME",
                    Phase::Point => "NEXT RALLY",
                    _ => "REMATCH",
                }
            }
        }
        Action::Restart => "RESTART",
        Action::Population => "EVOLVE  C",
    }
    .into()
}

fn message(g: &Game) -> (&'static str, &'static str) {
    let c = g.session.court();
    let r = &c.ropes[0];
    if g.phase == Phase::Ready {
        return ("DRAG TO PLAY", "You’re blue. Hook the gold ring.");
    }
    if r.lockout > 0 {
        return ("LOOSE!", "Chase the ring to hook it again");
    }
    if r.charge > 0 {
        return ("SLACK...", "Aim your snap!");
    }
    if r.burst > 0 {
        return ("SNAP!", "Pull toward the blue goal");
    }
    if r.jammed {
        return ("SNAGGED", "Snap or steer clear of the peg");
    }
    if r.brace > 0 {
        return ("BRACED", "Snap now for extra power");
    }
    if !r.hooked {
        return ("CHASE THE RING", "Touch the ring to hook it");
    }
    if c.ropes[1].hooked {
        return ("TUG OF WAR", "Brace and snap to break free");
    }
    ("PULL LEFT", "Pull toward the blue goal")
}

fn overlay(g: &Game) -> (&'static str, String) {
    if g.help {
        return ("How to play",
            "Steer with WASD, arrow keys or a mouse drag.\nTouch the ring, then pull it across the blue goal line.\n\nE     Plant one peg per rally for a stronger snap.\nSpace     Give slack, then snap in your steering direction.\nLet grip build for 0.6s, or brace for full power.\nAvoid wrapping neutral or rival pegs.\n\nAt 1:30 the ring’s half wins. First to three takes the match.\nP   Pause      M   Sound      H   Help".into());
    }
    if g.phase == Phase::Paused {
        return ("Time out", "Enter to resume    /    R to restart".into());
    }
    let won = g.session.point() == Some(0);
    let title = match (g.phase, won) {
        (Phase::Won, true) => "You win!",
        (Phase::Won, false) => "Fox wins!",
        (_, true) => "Blue scores!",
        _ => "Fox scores!",
    };
    let score = g.session.scores();
    let how = if g.session.court().tick >= BUZZER {
        "Buzzer"
    } else {
        "Goal"
    };
    let more = if g.phase == Phase::Won {
        "Match complete"
    } else {
        "Evolution paused during challenge"
    };
    (
        title,
        format!("{how}    {}  –  {}\n{more}", score[0], score[1]),
    )
}

type HudItem<'a> = (
    &'a Item,
    &'a mut Transform,
    &'a mut Visibility,
    Option<&'a mut Sprite>,
    Option<&'a mut Text2d>,
    Option<&'a mut TextColor>,
);

pub fn update(game: Res<Game>, mut query: Query<HudItem>) {
    if !game.is_changed() {
        return;
    }
    let c = game.session.court();
    let me = &c.ropes[0];
    let secs = (BUZZER.saturating_sub(c.tick)).div_ceil(60);
    let (status, hint) = message(&game);
    let y = if game.phase == Phase::Playing && c.ring.y < 125. {
        480.
    } else {
        60.
    };
    for (item, mut tf, mut vis, sprite, text, color) in &mut query {
        if game.watching {
            *vis = Visibility::Hidden;
            continue;
        }
        let write = |s: String, tint: Color| {
            if let Some(mut text) = text
                && text.0 != s
            {
                text.0 = s
            }
            if let Some(mut color) = color
                && color.0 != tint
            {
                color.0 = tint
            }
        };
        let mut place = |pt: Vec2| tf.translation = at(pt, tf.translation.z).translation;
        let mut shown = true;
        match *item {
            Item::Chrome => {}
            Item::Score(i) => write(game.session.scores()[i].to_string(), [SKY, RED][i]),
            Item::Timer => write(
                format!("{}:{:02}", secs / 60, secs % 60),
                if secs <= 5 { GOLD } else { CREAM },
            ),
            Item::Hint => write(
                if game.help {
                    "How to play"
                } else if game.phase == Phase::Paused {
                    "Match paused"
                } else if game.covered() {
                    "Rally over"
                } else {
                    hint
                }
                .into(),
                CREAM,
            ),
            Item::Stats => write(
                format!(
                    "Red challenger    /    G{}    /    {} genes",
                    game.session.generation(),
                    game.session.genes()
                ),
                PALE,
            ),
            Item::Name(i) => {
                shown = game.phase == Phase::Ready && !game.help;
                write(["YOU", "FOX"][i].into(), [SKY, RED][i])
            }
            Item::Badge | Item::Status => {
                place(Vec2::new(480., y));
                shown = !game.covered();
                write(
                    status.into(),
                    if game.phase == Phase::Ready || me.charge > 0 || me.burst > 0 {
                        GOLD
                    } else {
                        SKY
                    },
                );
            }
            Item::Curtain | Item::Panel => shown = game.covered(),
            Item::Title | Item::Explanation => {
                shown = game.covered();
                if shown {
                    let (title, info) = overlay(&game);
                    if matches!(item, Item::Title) {
                        place(Vec2::new(480., if game.help { 130. } else { 202. }));
                        write(title.into(), GOLD)
                    } else {
                        place(Vec2::new(480., 263.));
                        write(info, CREAM)
                    }
                }
            }
            Item::Plate(b) | Item::Caption(b) => {
                let bounds = b.bounds(&game);
                place(bounds.center());
                shown = b.shown(&game);
                let on = b.enabled(&game);
                let hover = game.cursor.is_some_and(|p| bounds.contains(p));
                let lit = matches!(b, Action::Snap | Action::Continue) && on;
                let accent = if b == Action::Continue { GOLD } else { SKY };
                if let Some(mut s) = sprite {
                    s.custom_size = Some(bounds.size());
                    s.color = if lit {
                        if hover { CREAM } else { accent }
                    } else if on && hover {
                        Color::srgb_u8(92, 128, 148)
                    } else if b == Action::Brace && on {
                        Color::srgb_u8(112, 84, 51)
                    } else {
                        Color::srgb_u8(51, 79, 94)
                    };
                    if !on {
                        s.color = s.color.with_alpha(0.55)
                    }
                }
                write(
                    caption(b, &game),
                    if lit {
                        INK
                    } else if !on {
                        PALE.with_alpha(0.73)
                    } else if b == Action::Brace {
                        GOLD
                    } else {
                        CREAM
                    },
                );
            }
            Item::Meter => {
                let bounds = Action::Snap.bounds(&game);
                let width = (bounds.width() - 20.) * (me.held as f32 / 36.).min(1.);
                shown = Action::Snap.enabled(&game) && me.brace == 0 && me.held < 36;
                if let Some(mut s) = sprite {
                    s.custom_size = Some(Vec2::new(width.max(1.), 4.));
                    s.color = INK
                }
                place(bounds.min + Vec2::new(10. + width * 0.5, 40.));
            }
        }
        *vis = if shown {
            Visibility::Visible
        } else {
            Visibility::Hidden
        }
    }
}
