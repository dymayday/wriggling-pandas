use std::time::{Duration, Instant};

use bevy::prelude::Resource;
use fluffy_penguin::genetic_algorithm::{Population, Specimen};
use rayon::prelude::*;

use crate::world::{ROUND_TICKS, World};

/// Rounds between two structure steps (`Population::evolve`).
pub const EVOLVE_INTERVAL: usize = 10;

#[derive(Resource)]
pub struct Game<W: World> {
    pub world: W,
    pub population: Population<f32>,
    /// The population as of the last settle: what a save writes.
    pub settled: Population<f32>,
    pub generation: usize,
    /// Ticks left in the current round.
    pub countdown: u32,
    /// Generation to simulate up to as fast as possible.
    pub fast_forward: Option<usize>,
    /// Digits typed after pressing G.
    pub gen_input: Option<String>,
    /// Best round tally since the program started: (tally, generation).
    pub best_round: Option<(u32, usize)>,
}

impl<W: World> Game<W> {
    pub fn new(seed: u64) -> Self {
        let population = Population::new(W::ACTORS, W::SENSES, W::CONTROLS);
        Self {
            world: W::new(W::ACTORS, seed),
            settled: population.clone(),
            population,
            generation: 0,
            countdown: ROUND_TICKS,
            fast_forward: None,
            gen_input: None,
            best_round: None,
        }
    }

    /// One tick. Never ends the round.
    pub fn play_tick(&mut self) {
        if self.countdown == ROUND_TICKS {
            // Here, not in `end_round`: between rounds the population stays settled, as saved.
            self.population.exploitation();
        }
        self.world.begin_tick();
        for (i, s) in self.population.species.iter_mut().enumerate() {
            s.update_input(self.world.senses(i).as_ref());
        }
        let controls: Vec<W::Controls> = self
            .population
            .species
            .par_iter_mut()
            .map(|s| {
                let out = s.evaluate();
                let mut controls = W::Controls::default();
                controls.as_mut().copy_from_slice(&out[..W::CONTROLS]);
                controls
            })
            .collect();
        self.world.advance(&controls);
        self.countdown = self.countdown.saturating_sub(1);
    }

    /// Fitness, evolve on an evolve round, reset. Its own operation so a test can read a round
    /// before it. Returns true when the round ended with an evolve (the app then saves).
    pub fn end_round(&mut self) -> bool {
        let tally = self.tally();
        if self.best_round.is_none_or(|(best, _)| tally > best) {
            self.best_round = Some((tally, self.generation));
        }
        for (i, s) in self.population.species.iter_mut().enumerate() {
            s.fitness = self.world.score(i) as f32;
        }
        self.generation += 1;
        let evolved = self.generation.is_multiple_of(EVOLVE_INTERVAL);
        if evolved {
            self.population.evolve();
            self.settled = self.population.clone();
        }
        self.world.reset(self.population.species.len());
        self.countdown = ROUND_TICKS;
        evolved
    }

    /// `play_tick`, then `end_round` when the countdown reaches 0. Returns what
    /// `end_round` returned, or false when the round goes on.
    pub fn step(&mut self) -> bool {
        self.play_tick();
        self.countdown == 0 && self.end_round()
    }

    /// Step towards the fast-forward target for up to `budget`. Returns true when it
    /// stopped right after an evolve round, before any tick of the next round, so the
    /// caller can save exactly that population. The target stays set until it is reached.
    pub fn run_fast_forward(&mut self, budget: Duration) -> bool {
        let Some(target) = self.fast_forward else {
            return false;
        };
        let start = Instant::now();
        let mut evolved = false;
        while !evolved && self.generation < target && start.elapsed() < budget {
            evolved = self.step();
        }
        if self.generation >= target {
            self.fast_forward = None;
        }
        evolved
    }

    /// Take over a loaded population, or refuse it and change nothing.
    pub fn adopt(&mut self, population: Population<f32>) -> Result<(), String> {
        let count = population.species.len();
        if count < 2 {
            return Err(format!("{count} brains is fewer than 2"));
        }
        let species = &population.species;
        if let Some(i) = species
            .iter()
            .position(|s| s.ann.input_map.len() != W::SENSES || s.ann.output_size != W::CONTROLS)
        {
            return Err(format!(
                "brain {i} does not take {} senses to {} controls",
                W::SENSES,
                W::CONTROLS
            ));
        }
        if let Some(i) = species.iter().position(|s| !s.ann.is_valid()) {
            return Err(format!("brain {i} is not a well-formed network"));
        }
        // Crossover asserts that both parents' output neurons (the neurons without a parent, in
        // genome order) have the same gins. In a well-formed genome they are those at depth 0.
        let output_gins = |s: &Specimen<f32>| -> Vec<usize> {
            s.ann
                .genome
                .iter()
                .filter(|n| n.is_neuron() && n.depth == 0)
                .map(|n| n.gin)
                .collect()
        };
        let first_outputs = output_gins(&species[0]);
        if let Some(i) = species.iter().position(|s| output_gins(s) != first_outputs) {
            return Err(format!(
                "brain {i} has other output neurons than brain 0: it cannot be crossed"
            ));
        }
        let Some(generation) = population.generation_counter.checked_mul(EVOLVE_INTERVAL) else {
            return Err(format!(
                "generation counter {} is too large",
                population.generation_counter
            ));
        };

        self.generation = generation;
        self.settled = population.clone();
        self.population = population;
        self.world.reset(count);
        self.countdown = ROUND_TICKS;
        self.fast_forward = None;
        Ok(())
    }

    /// The actor slots by this round's score, best first; equal scores keep their slot order.
    /// The actor in slot `i` is flown by specimen `i`.
    pub fn ranking(&self) -> Vec<usize> {
        let mut slots: Vec<usize> = (0..self.population.species.len()).collect();
        slots.sort_by_key(|&i| std::cmp::Reverse(self.world.score(i)));
        slots
    }

    /// The first `n` of `ranking`, without the actors that have scored nothing.
    pub fn top(&self, n: usize) -> Vec<usize> {
        let mut top = self.ranking();
        top.truncate(n);
        top.retain(|&i| self.world.score(i) > 0);
        top
    }

    /// The round's tally so far, all actors together.
    pub fn tally(&self) -> u32 {
        (0..self.population.species.len())
            .map(|i| self.world.tally_of(i))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bees::garden::HIVE;
    use crate::bees::garden::{CONTROL_COUNT, Garden, SENSE_COUNT};
    use fluffy_penguin::cge::Allele;

    /// Put the game on the last tick of the round before an evolve round.
    fn before_evolving(game: &mut Game<Garden>) {
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
    }

    fn all_unscored(game: &Game<Garden>) -> bool {
        game.population.species.iter().all(|s| s.fitness.is_nan())
    }

    /// A bee count that is not the starting one.
    const OTHER_COUNT: usize = Garden::ACTORS + 1;

    #[test]
    fn the_ranking_is_by_score_and_the_top_has_scored() {
        let mut game = Game::<Garden>::new(1);
        assert!(game.top(3).is_empty());
        for (slot, score) in [(5, 30), (2, 50), (9, 30), (4, -30), (11, 10)] {
            game.world.bees[slot].score = score;
        }
        let ranking = game.ranking();
        assert_eq!(ranking.len(), Garden::ACTORS);
        assert_eq!(ranking[..5], [2, 5, 9, 11, 0]);
        assert_eq!(ranking[Garden::ACTORS - 1], 4);
        assert_eq!(game.top(3), [2, 5, 9]);
        // A bee in the first three with nothing scored, or less, is left out.
        for bee in &mut game.world.bees {
            bee.score = -10;
        }
        game.world.bees[6].score = 20;
        assert_eq!(game.top(3), [6]);
    }

    #[test]
    fn a_new_game_starts_unscored() {
        let game = Game::<Garden>::new(3);
        assert_eq!(
            (game.population.species.len(), game.world.bees.len()),
            (Garden::ACTORS, Garden::ACTORS)
        );
        assert_eq!((game.generation, game.countdown), (0, ROUND_TICKS));
        assert!(all_unscored(&game));
        assert_eq!(game.population.generation_counter, 0);
    }

    #[test]
    fn a_round_is_exactly_the_round_length() {
        let mut game = Game::<Garden>::new(3);
        for _ in 0..ROUND_TICKS - 1 {
            assert!(!game.step());
        }
        assert_eq!((game.generation, game.countdown), (0, 1));
        let evolved = game.step();
        assert_eq!(evolved, EVOLVE_INTERVAL == 1);
        assert_eq!((game.generation, game.countdown), (1, ROUND_TICKS));
        assert_eq!(
            game.population.generation_counter,
            usize::from(EVOLVE_INTERVAL == 1)
        );
        assert!(
            game.world
                .bees
                .iter()
                .all(|b| b.pos == HIVE && b.score == 0 && !b.carrying)
        );
        if !evolved {
            assert!(game.population.species.iter().all(|s| !s.fitness.is_nan()));
        }
    }

    #[test]
    fn each_round_tries_new_weights() {
        if EVOLVE_INTERVAL == 1 {
            return; // the first round would evolve
        }
        let mut game = Game::<Garden>::new(3);
        for _ in 0..ROUND_TICKS {
            game.step();
        }
        let weights = |game: &Game<Garden>| -> Vec<f32> {
            game.population.species[0]
                .ann
                .genome
                .iter()
                .map(|n| n.w)
                .collect()
        };
        let before = weights(&game);
        let counter = game.population.generation_counter;
        game.play_tick();
        assert!(all_unscored(&game)); // a proposal is unscored
        assert_ne!(weights(&game), before);
        assert_eq!(game.population.generation_counter, counter);
    }

    #[test]
    fn playing_a_round_does_not_end_it() {
        let mut game = Game::<Garden>::new(3);
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        assert_eq!((game.generation, game.countdown), (0, 0));
        game.end_round();
        assert_eq!((game.generation, game.countdown), (1, ROUND_TICKS));
    }

    #[test]
    fn fast_forward_stops_at_the_target_before_playing_it() {
        let mut game = Game::<Garden>::new(3);
        game.fast_forward = Some(1);
        while game.fast_forward.is_some() {
            game.run_fast_forward(Duration::MAX);
        }
        assert_eq!((game.generation, game.countdown), (1, ROUND_TICKS));
    }

    #[test]
    fn fast_forward_pauses_right_after_an_evolve_round() {
        let mut game = Game::<Garden>::new(3);
        before_evolving(&mut game);
        game.fast_forward = Some(EVOLVE_INTERVAL + 5);
        assert!(game.run_fast_forward(Duration::MAX));
        assert_eq!(
            (game.generation, game.countdown),
            (EVOLVE_INTERVAL, ROUND_TICKS)
        );
        assert_eq!(game.fast_forward, Some(EVOLVE_INTERVAL + 5));
        assert_eq!(game.population.generation_counter, 1);

        // A target that is itself an evolve round: reported and cleared in one call.
        let mut game = Game::<Garden>::new(3);
        before_evolving(&mut game);
        game.fast_forward = Some(EVOLVE_INTERVAL);
        assert!(game.run_fast_forward(Duration::MAX));
        assert_eq!(
            (game.generation, game.fast_forward),
            (EVOLVE_INTERVAL, None)
        );
    }

    #[test]
    fn an_evolve_round_keeps_the_best_and_changes_structure() {
        let mut game = Game::<Garden>::new(3);
        game.generation = EVOLVE_INTERVAL - 1;
        game.world.bees[1].score = 5;
        assert_eq!(game.world.bees.iter().filter(|b| b.score != 0).count(), 1);
        assert!(game.end_round());
        assert_eq!(game.generation, EVOLVE_INTERVAL);
        assert_eq!(game.population.generation_counter, 1);
        assert_eq!(
            (game.population.species.len(), game.world.bees.len()),
            (Garden::ACTORS, Garden::ACTORS)
        );
        assert_eq!(game.population.species[0].fitness, 5.0); // the best is first
        assert_eq!(game.settled.generation_counter, 1);
        assert_eq!(game.settled.species[0].fitness, 5.0);
        let starting_length = CONTROL_COUNT * (SENSE_COUNT + 1);
        assert!(
            game.population
                .species
                .iter()
                .any(|s| s.ann.genome.len() != starting_length)
        );
        for _ in 0..ROUND_TICKS {
            game.step(); // the changed brains run
        }
        assert_eq!(game.generation, EVOLVE_INTERVAL + 1);
    }

    #[test]
    fn the_best_round_is_remembered_with_its_generation() {
        let mut game = Game::<Garden>::new(3);
        game.world.bees[0].deliveries = 2;
        game.world.bees[5].deliveries = 1;
        assert_eq!(game.tally(), 3);
        game.end_round();
        assert_eq!(game.best_round, Some((3, 0)));
        game.end_round();
        assert_eq!(game.best_round, Some((3, 0)));
    }

    #[test]
    fn adopt_follows_the_save() {
        let mut game = Game::<Garden>::new(3);
        game.best_round = Some((9, 4));
        game.fast_forward = Some(99);
        let mut saved = Population::new(OTHER_COUNT, SENSE_COUNT, CONTROL_COUNT);
        saved.generation_counter = 7;
        assert!(game.adopt(saved).is_ok());
        assert_eq!(
            (
                game.generation,
                game.world.bees.len(),
                game.population.species.len()
            ),
            (7 * EVOLVE_INTERVAL, OTHER_COUNT, OTHER_COUNT)
        );
        assert_eq!(
            (game.countdown, game.fast_forward, game.best_round),
            (ROUND_TICKS, None, Some((9, 4)))
        );
        for _ in 0..ROUND_TICKS {
            game.step(); // a round with the other bee count plays without a panic
        }
        assert_eq!(game.generation, 7 * EVOLVE_INTERVAL + 1);
    }

    #[test]
    fn adopt_refuses_unsafe_saves() {
        let fresh = |bees, inputs, outputs| Population::new(bees, inputs, outputs);
        // Two output neurons and a loose input: evaluates to three values, but one is no neuron.
        let mut two_outputs = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        let genome = &mut two_outputs.species[0].ann.genome;
        genome.truncate(2 * (SENSE_COUNT + 1));
        let loose = genome[1].clone();
        genome.push(loose);
        // All three output neurons and a loose input: evaluates to four values.
        let mut four_values = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        let genome = &mut four_values.species[0].ann.genome;
        let loose = genome[1].clone();
        genome.push(loose);
        let mut bad_label = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        bad_label.species[0].ann.genome[1].allele = Allele::Input { label: SENSE_COUNT };
        // Three loose inputs evaluate to three values, but there is no output neuron.
        let mut no_neurons = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        let genome = &mut no_neurons.species[0].ann.genome;
        *genome = genome[1..=CONTROL_COUNT].to_vec();
        // Well-formed brains, but one output neuron is from another history: crossover panics.
        let mut other_history = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        let ann = &mut other_history.species[1].ann;
        ann.genome[0].gin = 1_000_000;
        assert!(ann.is_valid());
        let mut overflowing = fresh(Garden::ACTORS, SENSE_COUNT, CONTROL_COUNT);
        overflowing.generation_counter = usize::MAX;

        let mut game = Game::<Garden>::new(3);
        game.generation = 5;
        for bad in [
            fresh(2, SENSE_COUNT, CONTROL_COUNT).shrink_to(1),
            fresh(Garden::ACTORS, 8, 7),
            two_outputs,
            four_values,
            bad_label,
            no_neurons,
            other_history,
            overflowing,
        ] {
            assert!(game.adopt(bad).is_err());
            assert_eq!(
                (
                    game.generation,
                    game.population.species.len(),
                    game.countdown
                ),
                (5, Garden::ACTORS, ROUND_TICKS)
            );
        }
    }
}
