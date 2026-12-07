//! Hold our game state and the Bevy systems driving it.

use crate::actors::{
    AI_ENGINE_INPUT_LEN, AI_ENGINE_OUTPUT_LEN, Body, Bullet, Panda, WORLD_HEIGHT, WORLD_WIDTH,
};
use crate::color_picker::*;
use crate::gameboard_controller::InputState;
use bevy::camera::ScalingMode;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use rayon::prelude::*;

use fluffy_penguin::genetic_algorithm::Population;

// The rate (in Hz) at which our world simulation ticks.
pub const DESIRED_FPS: f64 = 90.0;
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
const HUD_HEADER_LINES: usize = 4;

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
}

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
        let date = chrono::Local::now().format("%FT%Hh%Mm%Ss");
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
}

pub fn tick(mut state: ResMut<Game>) {
    state.step();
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
            3 => "Scores :\n".to_string(),
            i => {
                let panda = &state.panda_vector[i - HUD_HEADER_LINES];
                format!("{:3} : {:4}\n", panda.tag + 1, panda.score)
            }
        };
    }
}

/// Handle key presses (including OS key repeats), by the key's label so any keyboard layout works.
/// Runs before the fixed-step simulation, like the original ggez event loop.
pub fn keys(
    mut state: ResMut<Game>,
    mut events: MessageReader<KeyboardInput>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    for event in events.read() {
        if event.state != ButtonState::Pressed {
            continue;
        }
        let key = match &event.logical_key {
            Key::Character(c) => c.to_lowercase(),
            Key::PageUp => "pageup".into(),
            Key::PageDown => "pagedown".into(),
            Key::Escape => "escape".into(),
            _ => continue,
        };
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
                info!("Evolving...");
                state.evolve();
                if state.generation.is_multiple_of(5) {
                    info!("Structural Exploration.");
                    state.population.exploration();
                } else {
                    info!("Parametric Exploitation.");
                    state.population.exploitation();
                }
            }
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
                exit.write(AppExit::Success);
            }
            _ => (),
        }
    }
}
