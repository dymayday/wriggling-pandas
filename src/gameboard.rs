//! Hold our game state and the Bevy systems driving it.

use crate::actors::{
    AI_ENGINE_INPUT_LEN, AI_ENGINE_OUTPUT_LEN, Body, Bullet, Panda, WORLD_HEIGHT, WORLD_WIDTH,
};
use crate::color_picker::*;
use crate::gameboard_controller::InputState;
use bevy::camera::ScalingMode;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use rayon::prelude::*;
use std::time::{Duration, Instant};

use fluffy_penguin::genetic_algorithm::Population;

// The rate (in Hz) at which our world simulation ticks.
pub const DESIRED_FPS: f64 = 90.0;
// Wall-clock time per frame spent simulating extra ticks while fast-forwarding.
const FAST_FORWARD_BUDGET: Duration = Duration::from_millis(10);
const SAVE_DIR: &str = "tmp/save/";
// Game speed value.
const GAME_SPEED: f32 = DESIRED_FPS as f32 * 2.0;
// The step at which rate we want to modify the speed of the simulation at run time.
const SPEED_STEP: f32 = 5.0;
// Number of simulation ticks before next auto evolution pops.
const COUNTDOWN: usize = 5_000;
// Every this value tick we trigger a structural mutation.
const EXPLORATION_TICK: usize = 50;
// Font size of text that will be printed on the screen to inform the user.
const FONT_SIZE: f32 = 12.0;
// Number of actor per board.
const ACTOR_NUMBER_PER_BOARD: usize = 32;
// Number of score point win when a panda shot an other panda.
const POINT_WIN_PER_SUCCESSFUL_SHOT: f32 = 33.0;
// Number of score point lost when shot.
const POINT_LOST_WHEN_SHOT: f32 = 77.0;
// All the color a panda can wear.
const COLOR_ARRAY: [Color; 8] = [WHITE, AQUA, RED, GREEN, BLUE, ORANGE, PURPLE, YELLOW];
// Probability for any mutation to apply on each specimen during exploration phase.
// Usually set between 0.05 and 0.1 (5 and 10 %).
const MUTATION_PROBABILITY: f32 = 0.05;
// Number of HUD lines before the per-panda scores.
const HUD_HEADER_LINES: usize = 5;
// Key bindings, printed to the terminal at start and shown on screen.
pub const CONTROLS: &[&str] = &[
    "PageUp/PageDown: change the simulation's speed",
    "N: reset the speed",
    "E: finish the current round (fully simulated)",
    "G + digits + Enter: fast-forward to a generation",
    "Esc: cancel fast-forward or typing, else quit",
    "W: parametric mutation (connection weights)",
    "S: save population, L: load last save",
    "R: render each ANN to dot/svg in tmp/",
    "P: screenshot to tmp/screenshot.png",
    "?: show/hide this panel",
];
// Physical digit keys (top row, numpad), so typing a generation works on any layout.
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

/// This is our main state data handler.
#[derive(Resource)]
pub struct Game {
    panda_vector: Vec<Panda>,
    population: Population<f32>,
    bullet_vector: Vec<Bullet>,
    speed: f32,
    generation: usize,
    countdown: usize,
    wrap_world: bool,
    // Generation to simulate up to as fast as possible.
    fast_forward: Option<usize>,
    // Digits typed after pressing G.
    gen_input: Option<String>,
}

/// Marks the on-screen list of controls.
#[derive(Component)]
pub struct ControlsPanel;

/// Marks one line of the HUD text.
#[derive(Component)]
pub struct HudLine(usize);

impl Game {
    /// `wrap_world` determines if the position of each Panda will be wrap in a toric world, or if
    /// they will be stuck on the imaginary walls of the arena.
    pub fn new(wrap_world: bool) -> Self {
        let mut population: Population<f32> = Population::new(
            ACTOR_NUMBER_PER_BOARD,
            AI_ENGINE_INPUT_LEN,
            AI_ENGINE_OUTPUT_LEN,
            MUTATION_PROBABILITY,
        );
        population.set_s_rank(1.5);
        population.exploration();

        Game {
            panda_vector: new_actor_population(ACTOR_NUMBER_PER_BOARD),
            population,
            bullet_vector: Vec::new(),
            speed: GAME_SPEED,
            generation: 0,
            countdown: COUNTDOWN,
            wrap_world,
            fast_forward: None,
            gen_input: None,
        }
    }

    /// This is where the collision between the pandas and the bullets are handled.
    fn handle_collisions(&mut self) {
        // Score won by each panda (indexed by tag) whose bullet hit someone.
        let mut gains = vec![0.0; self.panda_vector.len()];

        for panda in &mut self.panda_vector {
            let panda_body = panda.body();
            for bullet in &mut self.bullet_vector {
                if panda.tag != bullet.tag && panda_body.in_contact(&bullet.body()) {
                    panda.score -= POINT_LOST_WHEN_SHOT;
                    bullet.to_remove = true;
                    gains[bullet.tag] += POINT_WIN_PER_SUCCESSFUL_SHOT;
                }
            }
        }

        for (panda, gain) in self.panda_vector.iter_mut().zip(gains) {
            panda.score += gain;
        }
    }

    /// Advance the simulation by one tick.
    fn step(&mut self) {
        let dt: f32 = 1.0 / self.speed;

        // Here we clean the gameboard from all unnecessary bullet.
        self.bullet_vector.retain(|b| !b.to_remove);
        for bullet in &mut self.bullet_vector {
            bullet.update(dt);
        }

        // All the object each panda can interact with: the other pandas and the bullets.
        let body_vector: Vec<Body> = self
            .panda_vector
            .iter()
            .map(Panda::body)
            .chain(self.bullet_vector.iter().map(Bullet::body))
            .collect();

        // We manually update the input values we feed to the ANN.
        for (panda, specimen) in self.panda_vector.iter().zip(&mut self.population.species) {
            specimen.update_input(&panda.input_to_ai);
        }

        // Here we evaluate each specimen in parallel.
        let input_state_v: Vec<InputState> = self
            .population
            .species
            .par_iter_mut()
            .map(|specimen| Panda::build_input_from_ai(&specimen.evaluate()))
            .collect();

        for (panda, input) in self.panda_vector.iter_mut().zip(&input_state_v) {
            panda.handle_input(input, &mut self.bullet_vector, dt);
            panda.update(&body_vector, self.wrap_world, dt);
        }

        self.handle_collisions();

        // Run the countdown before next auto evolution triggers.
        if self.countdown == 0 {
            self.evolve();
        } else {
            self.countdown -= 1;
        }
    }

    /// Simulate ticks for up to `budget` toward the fast-forward target, if any.
    fn run_fast_forward(&mut self, budget: Duration) {
        let Some(target) = self.fast_forward else {
            return;
        };
        let start = Instant::now();
        while self.generation < target && start.elapsed() < budget {
            self.step();
        }
        if self.generation >= target {
            self.fast_forward = None;
            info!("Fast-forward reached generation {}.", self.generation);
        }
    }

    /// Update the population from the A.I. engine.
    fn evolve(&mut self) {
        // Let's keep track of how far we can get.
        self.generation += 1;

        // Update the fitness value of each Specimen with the score of its associated Panda.
        for (panda, specimen) in self.panda_vector.iter().zip(&mut self.population.species) {
            specimen.fitness = panda.score;
        }

        // Evolve the population by mating them together.
        self.population.evolve();

        if self.generation.is_multiple_of(EXPLORATION_TICK) {
            info!(
                "Generation {:>3} : Structural Exploration.",
                self.generation
            );
            self.population.exploration();

            info!("Rendering Specimens...");
            self.population.render("tmp/vizualisation/", false, false);
            self.save_to_file();
        } else {
            info!(
                "Generation {:>3} : Parametric Exploitation.",
                self.generation
            );
            self.population.exploitation();
        }

        self.reset_board();
    }

    /// Save the Panda's brains to file.
    fn save_to_file(&self) {
        let date = jiff::ZonedDateTime::now().strftime("%FT%Hh%Mm%Ss");
        let file_name = format!(
            "{}/{}_Population-gen{:03}.bc",
            SAVE_DIR, date, self.generation
        );
        match self.population.save_to_file(&file_name) {
            Ok(_) => info!("Saving Population to '{}'.", file_name),
            Err(e) => warn!("Fail to save to '{}': {:?}", file_name, e),
        };
    }

    /// Load the Panda's brains from the last previous save file.
    /// The board is only reset when the load succeeds.
    fn reload_population_from_last_saved_game(&mut self) {
        let mut saves: Vec<_> = glob::glob(&format!("{}/*.bc", SAVE_DIR))
            .expect("Failed to read glob pattern")
            .filter_map(Result::ok)
            .collect();
        saves.sort();
        let Some(file_name) = saves.last() else {
            warn!("No saved game found in '{}'.", SAVE_DIR);
            return;
        };

        match Population::load_from_file(&file_name.to_string_lossy()) {
            Ok(population) => {
                self.generation = population.generation_counter;
                self.population = population;
                self.reset_board();
                self.fast_forward = None;
                info!("Loading Game from '{}'.", file_name.display());
            }
            Err(e) => error!(
                "Fail to load the game from '{}': {:?}",
                file_name.display(),
                e
            ),
        }
    }

    /// Wipe clean the entire gameboard.
    fn reset_board(&mut self) {
        self.panda_vector = new_actor_population(self.panda_vector.len());
        self.bullet_vector.clear();
        self.countdown = COUNTDOWN;
    }
}

/// Spawn a fresh population of Panda, cycling through the available colors.
fn new_actor_population(actor_size: usize) -> Vec<Panda> {
    (0..actor_size)
        .map(|tag| Panda::new(tag, COLOR_ARRAY[tag % COLOR_ARRAY.len()]))
        .collect()
}

pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>, state: Res<Game>) {
    commands.spawn((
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

    let font = TextFont {
        font: asset_server.load("FiraSans-Regular.ttf").into(),
        font_size: FontSize::Px(FONT_SIZE),
        ..default()
    };
    let colors = (0..HUD_HEADER_LINES)
        .map(|_| WHITE)
        .chain(state.panda_vector.iter().map(|p| p.color));
    commands
        .spawn((
            Text::default(),
            font.clone(),
            Node {
                position_type: PositionType::Absolute,
                top: px(5),
                left: px(10),
                ..default()
            },
        ))
        .with_children(|parent| {
            for (i, color) in colors.enumerate() {
                parent.spawn((
                    TextSpan::default(),
                    font.clone(),
                    TextColor(color),
                    HudLine(i),
                ));
            }
        });

    commands.spawn((
        Text::new(CONTROLS.join("\n")),
        ControlsPanel,
        font,
        TextColor(WHITE),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(5),
            right: px(10),
            ..default()
        },
    ));
}

pub fn tick(mut state: ResMut<Game>) {
    state.step();
}

pub fn fast_forward(mut state: ResMut<Game>) {
    state.run_fast_forward(FAST_FORWARD_BUDGET);
}

/// This is where our world is drawn from the abysses.
pub fn draw(state: Res<Game>, mut gizmos: Gizmos) {
    for panda in &state.panda_vector {
        panda.draw(&mut gizmos);
    }
    for bullet in &state.bullet_vector {
        bullet.draw(&mut gizmos);
    }
}

/// Print the FPS, countdown, generation and scores on the screen.
pub fn hud(
    state: Res<Game>,
    diagnostics: Res<DiagnosticsStore>,
    mut lines: Query<(&HudLine, &mut TextSpan)>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);
    for (HudLine(i), mut span) in &mut lines {
        span.0 = match *i {
            0 => format!("{fps:.1} fps\n"),
            1 => format!("Countdown : {:>6}\n", state.countdown),
            2 => format!("Generation : {:>4}\n", state.generation),
            3 => match (&state.gen_input, state.fast_forward) {
                (Some(buf), _) => format!("Go to generation: {buf}_\n"),
                (None, Some(target)) => format!(
                    "Fast-forward → gen {target} (now gen {}, {} ticks to next gen)\n",
                    state.generation,
                    // `step()` still runs one tick at countdown 0 before evolving.
                    state.countdown + 1
                ),
                (None, None) => "\n".to_string(),
            },
            4 => "Scores :\n".to_string(),
            i => {
                let panda = &state.panda_vector[i - HUD_HEADER_LINES];
                format!("{:3} : {:4}\n", panda.tag + 1, panda.score)
            }
        };
    }
}

/// The digit typed by this key press: from the key's label when it is a digit, else from the
/// physical key, so unshifted AZERTY digits and NumLock-off numpad keys still work.
fn typed_digit(event: &KeyboardInput) -> Option<char> {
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
/// honored (e.g. holding PageUp), except for Esc, E and ? so holding them never chains actions.
/// While a generation is being typed (after G), keys only edit that input.
/// Runs before the fixed-step simulation, like the original ggez event loop.
pub fn keys(
    mut state: ResMut<Game>,
    mut events: MessageReader<KeyboardInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut controls_panel: Query<&mut Visibility, With<ControlsPanel>>,
) {
    let state = &mut *state;
    for event in events.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        let key = match &event.logical_key {
            Key::Character(c) => c.to_lowercase(),
            Key::PageUp => "pageup".into(),
            Key::PageDown => "pagedown".into(),
            Key::Escape => "escape".into(),
            Key::Enter => "enter".into(),
            Key::Backspace => "backspace".into(),
            _ => String::new(),
        };
        if event.repeat && matches!(key.as_str(), "escape" | "e" | "?") {
            continue;
        }

        if let Some(buf) = &mut state.gen_input {
            if let Some(digit) = typed_digit(event) {
                buf.push(digit);
                continue;
            }
            match key.as_str() {
                "backspace" => {
                    buf.pop();
                }
                "escape" => state.gen_input = None,
                "enter" => {
                    let parsed = buf.parse::<usize>();
                    state.gen_input = None;
                    match parsed {
                        Ok(n) if n > state.generation => {
                            state.fast_forward = Some(n);
                            info!("Fast-forwarding to generation {n}...");
                        }
                        _ => warn!(
                            "Ignored: type a generation above the current one ({}).",
                            state.generation
                        ),
                    }
                }
                _ => (),
            }
            continue;
        }

        match key.as_str() {
            "l" => state.reload_population_from_last_saved_game(),
            "p" => {
                if let Err(e) = std::fs::create_dir_all("tmp") {
                    warn!("Fail to create 'tmp/' for the screenshot: {}", e);
                }
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("tmp/screenshot.png"));
            }
            "e" => {
                if state.fast_forward.is_none() {
                    state.fast_forward = Some(state.generation + 1);
                    info!("Finishing round...");
                }
            }
            "g" => state.gen_input = Some(String::new()),
            "?" => controls_panel
                .iter_mut()
                .for_each(|mut v| v.toggle_inherited_hidden()),
            "r" => {
                info!("Rendering Specimens...");
                state.population.render("tmp/", false, false);
            }
            "s" => state.save_to_file(),
            "w" => {
                info!("Parametric Exploitation.");
                state.population.exploitation();
            }
            "pagedown" => {
                state.speed += SPEED_STEP;
                info!("FPS = {}", state.speed);
            }
            "pageup" => {
                if state.speed > SPEED_STEP {
                    state.speed -= SPEED_STEP;
                    info!("FPS = {}", state.speed);
                }
            }
            "n" => {
                state.speed = GAME_SPEED;
                info!("Reset game speed to {}.", state.speed);
            }
            "escape" => {
                if state.fast_forward.take().is_some() {
                    info!("Fast-forward cancelled.");
                } else {
                    exit.write(AppExit::Success);
                }
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finishing_a_round_runs_it_to_the_next_generation() {
        let mut game = Game::new(true);
        game.fast_forward = Some(game.generation + 1);
        game.run_fast_forward(Duration::MAX);
        assert_eq!(game.generation, 1);
        assert_eq!(game.fast_forward, None);
        assert_eq!(game.countdown, COUNTDOWN);
    }
}
