use crate::play::Game;
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
};
use knotball::{
    ARENAS, Trial,
    court::{CENTER, Court},
};
use std::time::{Duration, Instant};

pub const TILES: usize = 16;
const PAGES: usize = ARENAS / TILES;
const SPEEDS: [u32; 4] = [1, 2, 4, 8];

pub struct Playback {
    pub trial: Trial,
    pub team: usize,
    pub index: usize,
    pub paused: bool,
}

#[derive(Default)]
pub struct Watch {
    pub page: usize,
    pub replay: Option<Playback>,
    pub zoom: Option<usize>,
    pub stopped: bool,
    pub help: bool,
    pub speed: usize,
    pub target: Option<usize>,
    pub entry: Option<String>,
}

pub fn tile_center(tile: usize) -> Vec2 {
    Vec2::new(
        120. + (tile % 4) as f32 * 240.,
        57. + (tile / 4) as f32 * 134.,
    )
}

pub fn tile_rect(tile: usize) -> Rect {
    Rect::from_center_size(tile_center(tile) - Vec2::Y * 9., Vec2::new(234., 132.))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Control {
    Target,
    NextRound,
    Confirm,
    Cancel,
    Slower,
    Speed,
    Pause,
    Next,
    Prev,
    Blue,
    Red,
    Help,
    Play,
    Grid,
}

impl Control {
    pub const ALL: [Self; 14] = [
        Self::Target,
        Self::NextRound,
        Self::Confirm,
        Self::Cancel,
        Self::Slower,
        Self::Speed,
        Self::Pause,
        Self::Next,
        Self::Prev,
        Self::Blue,
        Self::Red,
        Self::Help,
        Self::Play,
        Self::Grid,
    ];

    pub fn bounds(self) -> Rect {
        let (x, y, w) = match self {
            Self::Target => (436., -51., 96.),
            Self::NextRound => (548., -51., 114.),
            Self::Confirm => (566., 364., 168.),
            Self::Cancel => (394., 364., 148.),
            Self::Slower => (628., -51., 32.),
            Self::Speed => (674., -51., 46.),
            Self::Pause => (738., -51., 68.),
            Self::Help => (805., -51., 52.),
            Self::Play => (895., -51., 114.),
            Self::Prev => (722., 580., 38.),
            Self::Next => (929., 580., 38.),
            Self::Grid => (826., 580., 154.),
            Self::Blue => (97., 580., 165.),
            Self::Red => (275., 580., 165.),
        };
        Rect::from_center_size(Vec2::new(x, y), Vec2::new(w, 34.))
    }
    pub fn label(self, game: &Game) -> String {
        let w = &game.watch;
        if let Some(run) = &w.replay {
            match self {
                Self::Blue => return "Replay blue".into(),
                Self::Red => return "Replay red".into(),
                Self::Grid => return "BACK TO LIVE".into(),
                Self::Pause => {
                    return if run.trial.done() {
                        "REPLAY"
                    } else if run.paused {
                        "RESUME"
                    } else {
                        "PAUSE"
                    }
                    .into();
                }
                _ => {}
            }
        }
        match self {
            Self::Target => "GO TO GEN  G".into(),
            Self::NextRound => if w.target.is_some() {
                "STOP    E"
            } else {
                "NEXT ROUND  E"
            }
            .into(),
            Self::Confirm => "START    Enter".into(),
            Self::Cancel => "CANCEL    Esc".into(),
            Self::Slower => "–".into(),
            Self::Speed => format!("{}x +", w.rate()),
            Self::Pause => if w.stopped && w.target.is_none() {
                "RESUME"
            } else {
                "PAUSE"
            }
            .into(),
            Self::Help => if w.help { "CLOSE" } else { "HELP" }.into(),
            Self::Play => "CHALLENGE  C".into(),
            Self::Prev => "<".into(),
            Self::Next => ">".into(),
            Self::Grid => {
                if w.zoom.is_some() {
                    "ALL COURTS".into()
                } else {
                    format!("PAGE  {} / {}", w.page + 1, PAGES)
                }
            }
            Self::Blue => format!(
                "Blue leader   {:02}",
                game.league.trials[game.league.leader(0)].slots[0] + 1
            ),
            Self::Red => format!(
                "Red leader   {:02}",
                game.league.trials[game.league.leader(1)].slots[1] + 1
            ),
        }
    }
}

impl Watch {
    pub fn destination(&self, current: usize) -> Option<usize> {
        let digits = self.entry.as_ref()?;
        let n = digits.parse().ok()?;
        (digits.len() <= 7 && n > current).then_some(n)
    }

    pub fn rate(&self) -> u32 {
        SPEEDS[self.speed]
    }

    pub fn slot(&self, tile: usize) -> usize {
        self.zoom.unwrap_or(self.page * TILES + tile)
    }

    fn change_page(&mut self, delta: isize) {
        if let Some(slot) = self.zoom {
            self.zoom = Some((slot as isize + delta).rem_euclid(ARENAS as isize) as usize);
        } else {
            self.page = (self.page as isize + delta).rem_euclid(PAGES as isize) as usize;
        }
    }
}

impl Game {
    pub fn generation_key(&mut self, event: &KeyboardInput) -> bool {
        if event.state != ButtonState::Pressed
            || !self.watching
            || self.watch.replay.is_some()
            || self.watch.help
        {
            return false;
        }
        if let Some(buf) = &mut self.watch.entry {
            match event.logical_key {
                Key::Escape => self.control(Control::Cancel),
                Key::Enter => self.control(Control::Confirm),
                Key::Backspace => {
                    buf.pop();
                }
                _ => {
                    if let Some(digit) = digit(event)
                        && buf.len() < 8
                    {
                        buf.push(digit);
                    }
                }
            }
            return true;
        }
        if event.repeat {
            return false;
        }
        let key = match &event.logical_key {
            Key::Character(c) => c.to_ascii_lowercase(),
            Key::Escape if self.watch.target.is_some() => "escape".into(),
            _ => return false,
        };
        match key.as_str() {
            "g" => self.control(Control::Target),
            "e" => self.control(Control::NextRound),
            "n" => {
                self.watch.target = None;
                self.watch.speed = 0;
            }
            "escape" => self.watch.target = None,
            _ => return false,
        }
        true
    }

    pub fn view(&self, tile: usize) -> Option<(&Court, Vec2, f32)> {
        if !self.watching {
            return (tile == 0).then(|| (self.session.court(), CENTER, 1.));
        }
        if let Some(run) = &self.watch.replay {
            return (tile == 0).then_some((&run.trial.court, CENTER, 0.91));
        }
        if self.watch.zoom.is_some() && tile != 0 {
            return None;
        }
        let court = &self.league.trials[self.watch.slot(tile)].court;
        if self.watch.zoom.is_some() {
            Some((court, CENTER, 0.91))
        } else {
            Some((court, tile_center(tile), 0.2125))
        }
    }

    fn review(&mut self, index: usize, team: usize) {
        if let Some(r) = self.league.history.get(index) {
            self.watch.replay = Some(Playback {
                index,
                trial: r.replay(team),
                team,
                paused: false,
            });
        }
    }

    fn control(&mut self, action: Control) {
        if self.watch.help && action != Control::Help {
            return;
        }
        if let Some(run) = &mut self.watch.replay {
            let (i, team) = (run.index, run.team);
            let n = self.league.history.len();
            match action {
                Control::Grid => {
                    self.watch.replay = None;
                    return;
                }
                Control::Blue | Control::Red => {
                    self.review(i, usize::from(action == Control::Red));
                    return;
                }
                Control::Prev => {
                    self.review((i + n - 1) % n, team);
                    return;
                }
                Control::Next => {
                    self.review((i + 1) % n, team);
                    return;
                }
                Control::Pause => {
                    if run.trial.done() {
                        self.review(i, team)
                    } else {
                        run.paused = !run.paused
                    }
                    return;
                }
                Control::Play => self.watch.replay = None,
                Control::Target | Control::NextRound => return,
                _ => {}
            }
        }
        match action {
            Control::Target => self.watch.entry = Some(String::new()),
            Control::NextRound => {
                if self.watch.target.take().is_none() {
                    self.watch.target = Some(self.league.generation() + 1);
                }
            }
            Control::Confirm => {
                if let Some(target) = self.watch.destination(self.league.generation()) {
                    self.watch.target = Some(target);
                    self.watch.entry = None;
                }
            }
            Control::Cancel => self.watch.entry = None,
            Control::Pause => {
                self.watch.stopped = self.watch.target.take().is_some() || !self.watch.stopped;
            }
            Control::Speed => self.watch.speed = (self.watch.speed + 1) % SPEEDS.len(),
            Control::Slower => self.watch.speed = self.watch.speed.saturating_sub(1),
            Control::Help => self.watch.help = !self.watch.help,
            Control::Blue => self.watch.zoom = Some(self.league.leader(0)),
            Control::Red => self.watch.zoom = Some(self.league.leader(1)),
            Control::Grid => {
                if let Some(index) = self.watch.zoom.take() {
                    self.watch.page = index / TILES
                } else {
                    self.watch.change_page(1)
                }
            }
            Control::Prev => self.watch.change_page(-1),
            Control::Next => self.watch.change_page(1),
            Control::Play => self.challenge(),
        }
    }

    pub fn spectate(&mut self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) {
        if self.watch.entry.is_some() {
            if mouse.just_pressed(MouseButton::Left)
                && let Some(pt) = self.cursor
            {
                for action in [Control::Confirm, Control::Cancel] {
                    if action.bounds().contains(pt) {
                        self.control(action);
                    }
                }
            }
            return;
        }
        if keys.just_pressed(KeyCode::Escape) {
            if self.watch.help {
                self.watch.help = false
            } else if self.watch.replay.is_some() || self.watch.zoom.is_some() {
                self.control(Control::Grid);
            }
            return;
        }
        if !self.watch.help && keys.just_pressed(KeyCode::KeyR) && !self.league.history.is_empty() {
            self.review(self.league.history.len() - 1, 0);
            return;
        }
        for (key, action) in [
            (KeyCode::Space, Control::Pause),
            (KeyCode::KeyP, Control::Pause),
            (KeyCode::KeyH, Control::Help),
            (KeyCode::ArrowRight, Control::Next),
            (KeyCode::ArrowLeft, Control::Prev),
            (KeyCode::Minus, Control::Slower),
            (KeyCode::Equal, Control::Speed),
            (KeyCode::KeyC, Control::Play),
            (KeyCode::KeyB, Control::Blue),
            (KeyCode::KeyF, Control::Red),
        ] {
            if keys.just_pressed(key) {
                self.control(action);
                return;
            }
        }
        if !mouse.just_pressed(MouseButton::Left) {
            return;
        }
        let Some(pt) = self.cursor else { return };
        if self.watch.help {
            self.watch.help = false;
            return;
        }
        if (380.0..=674.0).contains(&pt.x)
            && (535.0..=605.0).contains(&pt.y)
            && !self.league.history.is_empty()
        {
            let i = (((pt.x - 382.).max(0.) / 6.) as usize).min(self.league.history.len() - 1);
            self.review(i, self.watch.replay.as_ref().map_or(0, |r| r.team));
            return;
        }
        if let Some(action) = Control::ALL
            .into_iter()
            .find(|x| !matches!(x, Control::Confirm | Control::Cancel) && x.bounds().contains(pt))
        {
            self.control(action);
        } else if self.watch.replay.is_some() || self.watch.zoom.is_some() {
            if Rect::from_corners(Vec2::ZERO, CENTER * 2.).contains(pt) {
                self.control(Control::Grid)
            }
        } else {
            self.watch.zoom = (0..TILES)
                .find(|&i| tile_rect(i).contains(pt))
                .map(|i| self.watch.slot(i));
        }
    }
}

pub fn status(t: &Trial, side: usize) -> &'static str {
    let me = &t.court.ropes[side];
    if t.done() {
        return match t.result {
            Some(team) if team == side => "WON",
            Some(_) => "LOST",
            None => "DRAW",
        };
    }
    if me.lockout > 0 {
        "LOOSE"
    } else if me.charge > 0 {
        "WINDUP"
    } else if me.burst > 0 {
        "SNAP"
    } else if me.brace > 0 {
        "BRACED"
    } else if me.jammed {
        "SNAGGED"
    } else if me.hooked {
        "HOOKED"
    } else if me.intent.open {
        "OPEN"
    } else {
        "CLOSED"
    }
}

fn digit(event: &KeyboardInput) -> Option<char> {
    if let Key::Character(c) = &event.logical_key
        && let [d] = c.as_bytes()
        && d.is_ascii_digit()
    {
        return Some(char::from(*d));
    }
    use KeyCode::*;
    match event.key_code {
        Digit0 | Numpad0 => Some('0'),
        Digit1 | Numpad1 => Some('1'),
        Digit2 | Numpad2 => Some('2'),
        Digit3 | Numpad3 => Some('3'),
        Digit4 | Numpad4 => Some('4'),
        Digit5 | Numpad5 => Some('5'),
        Digit6 | Numpad6 => Some('6'),
        Digit7 | Numpad7 => Some('7'),
        Digit8 | Numpad8 => Some('8'),
        Digit9 | Numpad9 => Some('9'),
        _ => None,
    }
}

pub fn fast_forward(mut game: ResMut<Game>) {
    if !game.watching
        || game.watch.help
        || game.watch.entry.is_some()
        || game.watch.replay.is_some()
    {
        return;
    }
    let Some(target) = game.watch.target else {
        return;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(10) {
        if game.league.seek(target, 4) {
            game.watch.target = None;
            break;
        }
    }
}
