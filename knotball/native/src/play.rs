use bevy::{prelude::*, window::PrimaryWindow};
use knotball::{
    League, Match,
    court::{CENTER, Command},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Ready,
    Playing,
    Paused,
    Point,
    Won,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Sound,
    Help,
    Pause,
    Brace,
    Snap,
    Continue,
    Restart,
    Population,
}

impl Action {
    pub const ALL: [Self; 8] = [
        Self::Sound,
        Self::Help,
        Self::Pause,
        Self::Brace,
        Self::Snap,
        Self::Continue,
        Self::Restart,
        Self::Population,
    ];

    pub fn bounds(self, game: &Game) -> Rect {
        let (x, y, w, h) = match self {
            Self::Sound => (744., -40., 94., 36.),
            Self::Population => (265., -40., 96., 36.),
            Self::Help => (845., -40., 88., 36.),
            Self::Pause => (928., -40., 60., 36.),
            Self::Brace => (727., 580., 140., 49.),
            Self::Snap => (882., 580., 144., 49.),
            Self::Continue if game.help => (480., 400., 190., 44.),
            Self::Continue if game.phase == Phase::Paused => (390., 340., 160., 44.),
            Self::Continue => (480., 340., 190., 44.),
            Self::Restart => (570., 340., 160., 44.),
        };
        Rect::from_center_size(Vec2::new(x, y), Vec2::new(w, h))
    }

    pub fn shown(self, game: &Game) -> bool {
        match self {
            Self::Continue => game.covered(),
            Self::Restart => game.phase == Phase::Paused && !game.help,
            _ => true,
        }
    }

    pub fn enabled(self, game: &Game) -> bool {
        if !self.shown(game) {
            return false;
        }
        let court = game.session.court();
        let blue = &court.ropes[0];
        match self {
            Self::Population | Self::Help | Self::Sound | Self::Restart | Self::Continue => true,
            Self::Pause => !game.help && matches!(game.phase, Phase::Playing | Phase::Paused),
            Self::Snap => game.phase == Phase::Playing && blue.hooked && blue.cool == 0,
            Self::Brace => {
                game.phase == Phase::Playing && blue.can_brace(0, court.ring, &court.pegs)
            }
        }
    }
}

#[derive(Resource)]
pub struct Game {
    pub session: Match,
    pub seed: u64,
    pub phase: Phase,
    pub help: bool,
    pub audio: bool,
    pub cursor: Option<Vec2>,
    pub dragging: bool,
    pub watching: bool,
    pub league: League,
    pub watch: crate::watch::Watch,
    input: Command,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let league = League::new(seed);
        Self {
            session: league.challenge(),
            seed,
            phase: Phase::Ready,
            help: false,
            audio: false,
            cursor: None,
            dragging: false,
            watching: true,
            league,
            watch: default(),
            input: default(),
        }
    }
    pub fn covered(&self) -> bool {
        self.help || matches!(self.phase, Phase::Paused | Phase::Point | Phase::Won)
    }
    fn switch(&mut self, phase: Phase) {
        self.phase = phase;
        self.input = default();
        self.dragging = false;
    }
    fn pause(&mut self) {
        if self.phase == Phase::Playing {
            self.switch(Phase::Paused)
        }
    }
    fn fresh(&mut self) {
        self.session = self.league.challenge();
        self.switch(Phase::Ready);
    }
    pub fn challenge(&mut self) {
        self.watching = false;
        self.help = false;
        self.fresh();
    }
    fn return_to_population(&mut self) {
        self.switch(Phase::Ready);
        self.help = false;
        self.watching = true;
    }
    fn proceed(&mut self) {
        if self.help {
            self.help = false;
            return;
        }
        match self.phase {
            Phase::Ready | Phase::Paused => self.switch(Phase::Playing),
            Phase::Won => self.fresh(),
            Phase::Point => {
                self.session.next_rally();
                self.switch(Phase::Ready);
            }
            Phase::Playing => {}
        }
    }
    fn trigger(&mut self, action: Action) {
        if !action.enabled(self) {
            return;
        }
        match action {
            Action::Sound => self.audio = !self.audio,
            Action::Help => {
                self.pause();
                self.help = !self.help;
            }
            Action::Pause => {
                if self.phase == Phase::Paused {
                    self.proceed()
                } else {
                    self.pause()
                }
            }
            Action::Restart => self.fresh(),
            Action::Population => self.return_to_population(),
            Action::Continue => self.proceed(),
            Action::Brace => self.input.peg = true,
            Action::Snap => self.input.snap = true,
        }
    }

    pub(super) fn sample(
        &mut self,
        focused: bool,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        cursor: Option<Vec2>,
    ) {
        self.cursor = cursor;
        if !focused {
            self.pause();
            return;
        }
        if self.watching {
            self.spectate(keys, mouse);
            return;
        }
        if keys.just_pressed(KeyCode::KeyC) {
            self.return_to_population();
            return;
        }
        if mouse.just_pressed(MouseButton::Left)
            && let Some(pt) = cursor
        {
            if let Some(action) = Action::ALL
                .into_iter()
                .find(|b| b.shown(self) && b.bounds(self).contains(pt))
            {
                self.trigger(action);
                return;
            }
            if !self.covered() && Rect::from_corners(Vec2::ZERO, CENTER * 2.).contains(pt) {
                if self.phase == Phase::Ready {
                    self.proceed()
                }
                self.dragging = true;
            }
        }
        if !mouse.pressed(MouseButton::Left) {
            self.dragging = false
        }
        if keys.just_pressed(KeyCode::KeyM) {
            self.trigger(Action::Sound)
        }
        if keys.just_pressed(KeyCode::KeyH) || (self.help && keys.just_pressed(KeyCode::Escape)) {
            self.trigger(Action::Help);
            return;
        }
        if keys.just_pressed(KeyCode::Enter) {
            self.proceed();
            return;
        }
        if self.help {
            return;
        }
        if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]) {
            self.trigger(Action::Pause);
            return;
        }
        if self.phase == Phase::Paused && keys.just_pressed(KeyCode::KeyR) {
            self.fresh();
            return;
        }
        if self.covered() {
            return;
        }
        let key = |a, b| u8::from(keys.any_pressed([a, b])) as f32;
        let mut steer = Vec2::new(
            key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft),
            key(KeyCode::KeyS, KeyCode::ArrowDown) - key(KeyCode::KeyW, KeyCode::ArrowUp),
        );
        if self.phase == Phase::Ready && steer != Vec2::ZERO {
            self.proceed()
        }
        if self.phase != Phase::Playing {
            return;
        }
        if steer == Vec2::ZERO
            && self.dragging
            && let Some(pt) = cursor
        {
            steer =
                (pt.clamp(Vec2::ZERO, CENTER * 2.) - self.session.court().ropes[0].pos[0]) / 28.;
        }
        self.input.steer = steer.clamp_length_max(1.);
        if keys.just_pressed(KeyCode::KeyE) {
            self.trigger(Action::Brace)
        }
        if keys.just_pressed(KeyCode::Space) || mouse.just_pressed(MouseButton::Right) {
            self.trigger(Action::Snap)
        }
    }

    pub fn step(&mut self) -> Option<Cue> {
        if self.watching {
            if self.watch.help || self.watch.entry.is_some() {
                return None;
            }
            let speed = self.watch.rate();
            if let Some(replay) = &mut self.watch.replay {
                if !replay.paused {
                    for _ in 0..speed {
                        replay.trial.step()
                    }
                }
            } else if !self.watch.stopped && self.watch.target.is_none() {
                self.league.train(speed);
            }
            return None;
        }
        if self.phase != Phase::Playing {
            return None;
        }
        let before = &self.session.court().ropes[0];
        let (hook, brace, burst, stun) =
            (before.hooked, before.brace, before.burst, before.lockout);
        self.session.play(self.input);
        self.input.snap = false;
        self.input.peg = false;
        if let Some(winner) = self.session.point() {
            self.switch(if self.session.scores()[winner] >= 3 {
                Phase::Won
            } else {
                Phase::Point
            });
            return Some(if winner == 0 { Cue::Score } else { Cue::Loss });
        }
        let after = &self.session.court().ropes[0];
        if after.burst > burst {
            Some(Cue::Snap)
        } else if after.lockout > stun {
            Some(Cue::Loose)
        } else if after.brace > brace {
            Some(Cue::Brace)
        } else if after.hooked && !hook {
            Some(Cue::Hook)
        } else {
            None
        }
    }
}

pub fn input(
    mut game: ResMut<Game>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut events: MessageReader<bevy::input::keyboard::KeyboardInput>,
) {
    let modified = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
    ]);
    let mut captured = false;
    for event in events.read() {
        if window.focused && !modified {
            captured |= game.generation_key(event);
        }
    }
    if captured {
        return;
    }
    let point = window
        .cursor_position()
        .and_then(|p| camera.0.viewport_to_world_2d(camera.1, p).ok())
        .map(|p| CENTER + Vec2::new(p.x, -p.y));
    game.sample(window.focused, &keys, &mouse, point);
}

pub enum Cue {
    Hook,
    Brace,
    Snap,
    Loose,
    Score,
    Loss,
}

#[derive(Resource)]
pub struct Sounds([Handle<AudioSource>; 6]);

pub fn load_sounds(mut commands: Commands, mut audio: ResMut<Assets<AudioSource>>) {
    let files: [&[u8]; 6] = [
        include_bytes!("../art/hook.ogg"),
        include_bytes!("../art/brace.ogg"),
        include_bytes!("../art/snap.ogg"),
        include_bytes!("../art/loose.ogg"),
        include_bytes!("../art/score.ogg"),
        include_bytes!("../art/loss.ogg"),
    ];
    commands.insert_resource(Sounds(files.map(|bytes| {
        audio.add(AudioSource {
            bytes: bytes.into(),
        })
    })));
}

pub fn simulate(mut game: ResMut<Game>, sounds: Res<Sounds>, mut commands: Commands) {
    if let Some(cue) = game.step()
        && game.audio
    {
        commands.spawn((
            AudioPlayer::new(sounds.0[cue as usize].clone()),
            PlaybackSettings::DESPAWN,
        ));
    }
}
