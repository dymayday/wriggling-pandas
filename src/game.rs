use std::ops::Range;
use std::time::{Duration, Instant};

use bevy::math::Vec2;
use bevy::prelude::Resource;
use fluffy_penguin::cge::Network;
use fluffy_penguin::genetic_algorithm::{Population, Specimen};
use rayon::prelude::*;

use crate::world::{ROUND_TICKS, Side, World};

/// Rounds between two structure steps (`Population::evolve`).
pub const EVOLVE_INTERVAL: usize = 10;

#[derive(Resource)]
pub struct Game<W: World> {
    pub world: W,
    /// One population per side, in `W::SIDES` order. Specimen `i` of side `s` flies actor
    /// `actor(s, i)`.
    pub populations: Vec<Population<f32>>,
    /// The populations as of the last settle: what a save writes.
    pub settled: Vec<Population<f32>>,
    pub generation: usize,
    /// Ticks left in the current round.
    pub countdown: u32,
    /// Generation to simulate up to as fast as possible.
    pub fast_forward: Option<usize>,
    /// Digits typed after pressing G.
    pub gen_input: Option<String>,
    /// Per side, the best round tally since the program started: (tally, generation).
    pub best_round: Vec<Option<(u32, usize)>>,
    pub adopted: u64,
}

#[cfg(test)]
pub fn evolved(mut population: Population<f32>, evolutions: usize) -> Population<f32> {
    for _ in 0..evolutions {
        for s in population.species_mut() {
            s.fitness = 0.0;
        }
        population.evolve();
    }
    population
}

fn generation_of(evolutions: usize) -> Result<usize, String> {
    evolutions
        .checked_mul(EVOLVE_INTERVAL)
        .ok_or_else(|| format!("generation counter {evolutions} is too large"))
}

/// Every side's `Side::actors`: how many brains a fresh population has.
pub fn default_counts<W: World>() -> Vec<usize> {
    W::SIDES.iter().map(|side| side.actors).collect()
}

impl<W: World> Game<W> {
    /// Fresh populations of `side.actors` brains on the `WORLD_SIZE` board.
    #[cfg(test)]
    pub fn new(seed: u64) -> Self {
        Self::start(&default_counts::<W>(), crate::world::WORLD_SIZE, seed)
    }

    /// Fresh populations of `counts[s]` brains, at least 2 each, on a `size` board the world
    /// can be played on.
    pub fn start(counts: &[usize], size: Vec2, seed: u64) -> Self {
        let populations: Vec<Population<f32>> = W::SIDES
            .iter()
            .zip(counts)
            .map(|(side, &count)| Population::new(count, side.senses, W::CONTROLS))
            .collect();
        let mut game = Self {
            world: W::new(counts, size, seed),
            settled: populations.clone(),
            populations,
            generation: 0,
            countdown: ROUND_TICKS,
            fast_forward: None,
            gen_input: None,
            best_round: vec![None; W::SIDES.len()],
            adopted: 0,
        };
        game.sync_world_brains();
        game
    }

    fn sync_world_brains(&mut self) {
        let brains: Vec<&Network<f32>> = self
            .populations
            .iter()
            .flat_map(|p| p.species().iter().map(Specimen::ann))
            .collect();
        self.world.sync_brains(&brains);
    }

    /// The live number of brains per side. The world is always reset to it.
    pub fn counts(&self) -> Vec<usize> {
        self.populations.iter().map(|p| p.species().len()).collect()
    }

    /// Side `side`'s actor numbers.
    pub fn actors(&self, side: usize) -> Range<usize> {
        let start: usize = self.populations[..side]
            .iter()
            .map(|p| p.species().len())
            .sum();
        start..start + self.populations[side].species().len()
    }

    /// The actor number of side `side`'s specimen `specimen`.
    pub fn actor(&self, side: usize, specimen: usize) -> usize {
        self.actors(side).start + specimen
    }

    /// One tick. Never ends the round.
    pub fn play_tick(&mut self) {
        if self.countdown == ROUND_TICKS {
            // Here, not in `end_round`: between rounds the populations stay settled, as saved.
            for population in &mut self.populations {
                population.exploitation();
            }
            self.sync_world_brains();
        }
        self.world.begin_tick();
        let reset_state = self.world.reset_brains();
        // Every brain in actor order: the sides in order, each side's specimens in order.
        let mut brains: Vec<&mut Specimen<f32>> = self
            .populations
            .iter_mut()
            .flat_map(|p| p.species_mut().iter_mut())
            .collect();
        for (actor, s) in brains.iter_mut().enumerate() {
            if reset_state {
                s.reset_state();
            }
            s.update_input(self.world.senses(actor).as_ref());
        }
        let controls: Vec<W::Controls> = brains
            .into_par_iter()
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
        for side in 0..W::SIDES.len() {
            let tally = self.tally(side);
            if self.best_round[side].is_none_or(|(best, _)| tally > best) {
                self.best_round[side] = Some((tally, self.generation));
            }
            let start = self.actors(side).start;
            for (i, s) in self.populations[side].species_mut().iter_mut().enumerate() {
                s.fitness = self.world.score(start + i) as f32;
            }
        }
        self.generation += 1;
        let evolved = self.generation.is_multiple_of(EVOLVE_INTERVAL);
        if evolved {
            // Every side on the same round: their `generation()`s stay equal.
            for population in &mut self.populations {
                population.evolve();
            }
            self.settled = self.populations.clone();
        }
        self.world.reset(&self.counts());
        self.sync_world_brains();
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
    /// caller can save exactly those populations. The target stays set until it is reached.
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

    /// Take over loaded populations, one per side, or refuse them and change nothing.
    pub fn adopt(&mut self, populations: Vec<Population<f32>>) -> Result<(), String> {
        let sides = W::SIDES.len();
        if populations.len() != sides {
            return Err(format!(
                "{} populations for {sides} sides",
                populations.len()
            ));
        }
        let mut generations = Vec::with_capacity(sides);
        for (side, population) in W::SIDES.iter().zip(&populations) {
            match Self::check(side, population) {
                Ok(generation) => generations.push(generation),
                Err(e) if sides > 1 => return Err(format!("{}: {e}", side.name)),
                Err(e) => return Err(e),
            }
        }
        if generations.windows(2).any(|w| w[0] != w[1]) {
            return Err("the sides are at different generations".to_string());
        }

        self.generation = generations[0];
        self.settled = populations.clone();
        self.populations = populations;
        self.world.on_adopt(self.generation);
        self.world.reset(&self.counts());
        self.sync_world_brains();
        self.countdown = ROUND_TICKS;
        self.fast_forward = None;
        self.adopted = self.adopted.wrapping_add(1);
        Ok(())
    }

    /// Today's checks of one side's loaded population. Returns the generation it is at.
    fn check(side: &Side, population: &Population<f32>) -> Result<usize, String> {
        if let Some(i) = population
            .species()
            .iter()
            .position(|s| s.input_size() != side.senses || s.output_size() != W::CONTROLS)
        {
            return Err(format!(
                "brain {i} does not take {} senses to {} controls",
                side.senses,
                W::CONTROLS
            ));
        }
        generation_of(population.generation())
    }

    /// Side `side`'s specimens by this round's score, best first; equal scores keep their order.
    pub fn ranking(&self, side: usize) -> Vec<usize> {
        let start = self.actors(side).start;
        let mut specimens: Vec<usize> = (0..self.populations[side].species().len()).collect();
        specimens.sort_by_key(|&i| std::cmp::Reverse(self.world.score(start + i)));
        specimens
    }

    /// The first `n` of `ranking(side)`, without the specimens that have scored nothing.
    pub fn top(&self, side: usize, n: usize) -> Vec<usize> {
        let mut top = self.ranking(side);
        top.truncate(n);
        top.retain(|&i| self.world.score(self.actor(side, i)) > 0);
        top
    }

    /// Side `side`'s tally of the round so far, all its actors together.
    pub fn tally(&self, side: usize) -> u32 {
        self.actors(side).map(|a| self.world.tally_of(a)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bees::garden::HIVE;
    use crate::bees::garden::{CONTROL_COUNT, Garden, SENSE_COUNT};
    use crate::pair::Pair;

    /// Put the game on the last tick of the round before an evolve round.
    fn before_evolving(game: &mut Game<Garden>) {
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
    }

    fn all_unscored(game: &Game<Garden>) -> bool {
        game.populations[0]
            .species()
            .iter()
            .all(|s| s.fitness.is_nan())
    }

    /// A bee count that is not the starting one.
    const OTHER_COUNT: usize = Garden::SIDES[0].actors + 1;

    #[test]
    fn the_ranking_is_by_score_and_the_top_has_scored() {
        let mut game = Game::<Garden>::new(1);
        assert!(game.top(0, 3).is_empty());
        for (slot, score) in [(5, 30), (2, 50), (9, 30), (4, -30), (11, 10)] {
            game.world.bees[slot].score = score;
        }
        let ranking = game.ranking(0);
        assert_eq!(ranking.len(), Garden::SIDES[0].actors);
        assert_eq!(ranking[..5], [2, 5, 9, 11, 0]);
        assert_eq!(ranking[Garden::SIDES[0].actors - 1], 4);
        assert_eq!(game.top(0, 3), [2, 5, 9]);
        // A bee in the first three with nothing scored, or less, is left out.
        for bee in &mut game.world.bees {
            bee.score = -10;
        }
        game.world.bees[6].score = 20;
        assert_eq!(game.top(0, 3), [6]);
    }

    #[test]
    fn a_new_game_starts_unscored() {
        let game = Game::<Garden>::new(3);
        assert_eq!(
            (game.populations[0].species().len(), game.world.bees.len()),
            (Garden::SIDES[0].actors, Garden::SIDES[0].actors)
        );
        assert_eq!((game.generation, game.countdown), (0, ROUND_TICKS));
        assert!(all_unscored(&game));
        assert_eq!(game.populations[0].generation(), 0);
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
            game.populations[0].generation(),
            usize::from(EVOLVE_INTERVAL == 1)
        );
        assert!(
            game.world
                .bees
                .iter()
                .all(|b| b.pos == HIVE && b.score == 0 && !b.carrying)
        );
        if !evolved {
            assert!(
                game.populations[0]
                    .species()
                    .iter()
                    .all(|s| !s.fitness.is_nan())
            );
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
            game.populations[0].species()[0]
                .ann()
                .genome()
                .iter()
                .map(|n| n.weight())
                .collect()
        };
        let before = weights(&game);
        let counter = game.populations[0].generation();
        game.play_tick();
        assert!(all_unscored(&game)); // a proposal is unscored
        assert_ne!(weights(&game), before);
        assert_eq!(game.populations[0].generation(), counter);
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
        assert_eq!(game.populations[0].generation(), 1);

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
        assert_eq!(game.populations[0].generation(), 1);
        assert_eq!(
            (game.populations[0].species().len(), game.world.bees.len()),
            (Garden::SIDES[0].actors, Garden::SIDES[0].actors)
        );
        assert_eq!(game.populations[0].species()[0].fitness, 5.0); // the best is first
        assert_eq!(game.settled[0].generation(), 1);
        assert_eq!(game.settled[0].species()[0].fitness, 5.0);
        let starting_length = CONTROL_COUNT * (SENSE_COUNT + 1);
        assert!(
            game.populations[0]
                .species()
                .iter()
                .any(|s| s.ann().genome().len() != starting_length)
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
        assert_eq!(game.tally(0), 3);
        game.end_round();
        assert_eq!(game.best_round, [Some((3, 0))]);
        game.end_round();
        assert_eq!(game.best_round, [Some((3, 0))]);
    }

    #[test]
    fn adopt_follows_the_save() {
        let mut game = Game::<Garden>::new(3);
        game.best_round = vec![Some((9, 4))];
        game.fast_forward = Some(99);
        let saved = evolved(Population::new(OTHER_COUNT, SENSE_COUNT, CONTROL_COUNT), 7);
        assert!(game.adopt(vec![saved]).is_ok());
        assert_eq!(
            (
                game.generation,
                game.world.bees.len(),
                game.populations[0].species().len()
            ),
            (7 * EVOLVE_INTERVAL, OTHER_COUNT, OTHER_COUNT)
        );
        assert_eq!(
            (game.countdown, game.fast_forward, game.best_round.clone()),
            (ROUND_TICKS, None, vec![Some((9, 4))])
        );
        for _ in 0..ROUND_TICKS {
            game.step(); // a round with the other bee count plays without a panic
        }
        assert_eq!(game.generation, 7 * EVOLVE_INTERVAL + 1);
    }

    #[test]
    fn adopt_refuses_unsafe_saves() {
        let mut game = Game::<Garden>::new(3);
        game.generation = 5;
        for bad in [
            Population::new(Garden::SIDES[0].actors, 8, CONTROL_COUNT),
            Population::new(Garden::SIDES[0].actors, SENSE_COUNT, 7),
        ] {
            assert!(game.adopt(vec![bad]).is_err());
            assert_eq!(
                (
                    game.generation,
                    game.populations[0].species().len(),
                    game.countdown
                ),
                (5, Garden::SIDES[0].actors, ROUND_TICKS)
            );
        }
    }

    #[test]
    fn a_generation_counter_too_large_for_the_game_is_refused() {
        assert_eq!(generation_of(7), Ok(7 * EVOLVE_INTERVAL));
        assert!(generation_of(usize::MAX).is_err());
    }

    fn weights(population: &Population<f32>) -> Vec<f32> {
        population.species()[0]
            .ann()
            .genome()
            .iter()
            .map(|n| n.weight())
            .collect()
    }

    #[test]
    fn a_pair_keeps_its_two_populations_apart() {
        let mut game = Game::<Pair>::new(1);
        assert_eq!(game.counts(), vec![3, 2]);
        assert_eq!(
            (game.actors(0), game.actors(1), game.actor(1, 0)),
            (0..3, 3..5, 3)
        );
        assert!(
            game.populations[0]
                .species()
                .iter()
                .all(|s| s.input_size() == 2)
        );
        assert!(
            game.populations[1]
                .species()
                .iter()
                .all(|s| s.input_size() == 1)
        );
        // Five different brains. Each one's output, from a clone given its own actor's senses,
        // is worked out first.
        game.populations = vec![
            Population::with_seed(3, 2, 1, 1),
            Population::with_seed(2, 1, 1, 2),
        ];
        let mut expected = Vec::new();
        for side in 0..2 {
            let start = game.actors(side).start;
            for (i, s) in game.populations[side].species().iter().enumerate() {
                let actor = start + i;
                let mut clone = s.clone();
                clone.update_input(&game.world.senses(actor));
                expected.push([clone.evaluate()[0]]);
            }
        }
        for (i, a) in expected.iter().enumerate() {
            assert!(expected[i + 1..].iter().all(|b| b != a), "{expected:?}");
        }
        // Would panic in the engine's `update_input` if a brain got the other side's senses.
        game.play_tick();
        // Fresh specimens are unscored, so the round's first tick proposed no new weights.
        assert_eq!(game.world.last_controls, expected);
    }

    #[test]
    fn each_side_is_scored_ranked_and_tallied_on_its_own() {
        let mut game = Game::<Pair>::new(1);
        game.world.scores = vec![5, -1, 9, 7, 2];
        game.world.tallies = vec![1, 0, 2, 4, 0];
        assert_eq!(
            (game.ranking(0), game.ranking(1)),
            (vec![2, 0, 1], vec![0, 1])
        );
        assert_eq!((game.top(0, 3), game.top(1, 3)), (vec![2, 0], vec![0, 1]));
        assert_eq!((game.tally(0), game.tally(1)), (3, 4));
        let resets = game.world.resets;
        game.end_round();
        let fitness = |side: usize| -> Vec<f32> {
            game.populations[side]
                .species()
                .iter()
                .map(|s| s.fitness)
                .collect()
        };
        assert_eq!(
            (fitness(0), fitness(1)),
            (vec![5.0, -1.0, 9.0], vec![7.0, 2.0])
        );
        assert_eq!(game.best_round, [Some((3, 0)), Some((4, 0))]);
        assert_eq!(
            (game.world.resets, game.world.counts.clone()),
            (resets + 1, vec![3, 2])
        );
    }

    #[test]
    fn both_sides_evolve_on_the_same_round() {
        let mut game = Game::<Pair>::new(1);
        game.generation = EVOLVE_INTERVAL - 1;
        game.countdown = 1;
        game.world.scores[1] = 6;
        let right_1 = game.actor(1, 1);
        game.world.scores[right_1] = 4;
        assert!(game.step());
        assert_eq!(
            (
                game.populations[0].generation(),
                game.populations[1].generation()
            ),
            (1, 1)
        );
        // The best is first, and settled with its score.
        assert_eq!(
            (
                game.settled[0].species()[0].fitness,
                game.settled[1].species()[0].fitness
            ),
            (6.0, 4.0)
        );
    }

    struct Hooked {
        begun: Vec<Vec<usize>>,
        actors: usize,
    }

    impl World for Hooked {
        const NAME: &'static str = "hooked";
        const SIDES: &'static [Side] = &[Side {
            name: "hooked",
            actors: 3,
            senses: 2,
            radius: 1.0,
            tally: "Hooks",
            tally_column: "hooks",
        }];
        const CONTROLS: usize = 1;
        type Senses = [f32; 2];
        type Controls = [f32; 1];

        fn new(counts: &[usize], _size: Vec2, _seed: u64) -> Self {
            Hooked {
                begun: Vec::new(),
                actors: counts[0],
            }
        }

        fn reset(&mut self, counts: &[usize]) {
            self.actors = counts[0];
        }

        fn sync_brains(&mut self, brains: &[&Network<f32>]) {
            self.begun
                .push(brains.iter().map(|b| b.genome().len()).collect());
        }

        fn senses(&self, _actor: usize) -> [f32; 2] {
            [self.begun.len() as f32; 2]
        }

        fn advance(&mut self, controls: &[[f32; 1]]) {
            assert_eq!(controls.len(), self.actors);
        }

        fn score(&self, actor: usize) -> i32 {
            if actor == 0 { 10 } else { 0 }
        }

        fn position(&self, _actor: usize) -> Vec2 {
            Vec2::ZERO
        }

        fn tally_of(&self, _actor: usize) -> u32 {
            0
        }
    }

    fn lengths(game: &Game<Hooked>) -> Vec<usize> {
        game.populations[0]
            .species()
            .iter()
            .map(|s| s.ann().genome().len())
            .collect()
    }

    #[test]
    fn the_brains_are_synced_before_any_senses() {
        let mut game = Game::<Hooked>::new(1);
        assert_eq!(game.world.begun.len(), 1);
        game.play_tick();
        assert_eq!(game.world.begun.len(), 2);
        assert_eq!(game.world.begun[1], lengths(&game));
        assert_eq!(game.world.begun[1], vec![3, 3, 3]);
        for s in game.populations[0].species() {
            assert_eq!(s.ann().input(), [2.0, 2.0]);
        }
        game.play_tick();
        assert_eq!(game.world.begun.len(), 2);
    }

    #[test]
    fn the_synced_brains_are_the_handed_out_networks() {
        let mut game = Game::<Hooked>::new(1);
        game.populations = vec![Population::with_seed(3, 2, 1, 7)];
        game.settled = game.populations.clone();
        let mut shortened = None;
        for round in 0..500 {
            let before = lengths(&game);
            game.play_tick();
            let after = lengths(&game);
            if after.iter().zip(&before).any(|(now, was)| now < was) {
                shortened = Some((round, after));
                break;
            }
            game.end_round();
        }
        let (_, after) = shortened.expect("a pruning probe is handed out within 500 rounds");
        assert_eq!(game.world.begun.last(), Some(&after));
    }

    #[test]
    fn adopt_takes_every_side_or_none() {
        let mut game = Game::<Pair>::new(1);
        game.generation = 5;
        game.countdown = 7;
        game.fast_forward = Some(99);
        game.best_round = vec![Some((6, 2)), Some((4, 1))];
        let fingerprint = |game: &Game<Pair>| {
            (
                (0..2)
                    .map(|s| (weights(&game.populations[s]), weights(&game.settled[s])))
                    .collect::<Vec<_>>(),
                game.counts(),
                (game.generation, game.countdown, game.fast_forward),
                game.best_round.clone(),
                (game.world.counts.clone(), game.world.resets),
            )
        };
        let before = fingerprint(&game);
        // One population, offered in every refused set: it is not the live one.
        let good_left = Population::new(3, 2, 1);
        let good_right = || Population::new(2, 1, 1);
        assert_ne!(weights(&good_left), weights(&game.populations[0]));
        let left_at_3 = evolved(good_left.clone(), 3);
        let right_at_4 = evolved(good_right(), 4);
        for bad in [
            vec![good_left.clone()],
            vec![good_left.clone(), good_right(), good_right()],
            vec![good_left.clone(), Population::new(2, 2, 1)],
            vec![good_left.clone(), Population::new(2, 1, 2)],
            vec![left_at_3, right_at_4],
        ] {
            let right = bad.get(1).map(|p| &p.species()[0]);
            let right_misfits = right.is_some_and(|s| (s.input_size(), s.output_size()) != (1, 1));
            let err = game.adopt(bad).unwrap_err();
            assert!(!right_misfits || err.contains("right"), "{err}");
            assert!(fingerprint(&game) == before, "{err}");
        }

        let (left, right) = (
            evolved(Population::new(5, 2, 1), 3),
            evolved(good_right(), 3),
        );
        game.adopt(vec![left, right]).unwrap();
        assert_eq!(game.generation, 3 * EVOLVE_INTERVAL);
        assert_eq!(
            (game.counts(), game.world.counts.clone()),
            (vec![5, 2], vec![5, 2])
        );
        assert_eq!(game.actor(1, 0), 5);
        assert_eq!(
            (
                game.settled[0].species().len(),
                game.settled[1].species().len()
            ),
            (5, 2)
        );
        assert_eq!((game.countdown, game.fast_forward), (ROUND_TICKS, None));
        assert_eq!(game.best_round, [Some((6, 2)), Some((4, 1))]);
        for _ in 0..ROUND_TICKS {
            game.step();
        }
        assert_eq!(game.generation, 3 * EVOLVE_INTERVAL + 1);
    }

    #[test]
    fn sync_brains_tracks_actor_order_across_lifecycle() {
        let mut game = Game::<Pair>::new(1);
        assert_eq!(game.world.sync_calls, 1);
        assert_eq!(
            game.world.synced_brains,
            vec![(2, 1, 3), (2, 1, 3), (2, 1, 3), (1, 1, 2), (1, 1, 2)]
        );

        let before_tick = game.world.sync_calls;
        game.play_tick();
        assert_eq!(game.world.sync_calls, before_tick + 1);
        game.play_tick();
        assert_eq!(game.world.sync_calls, before_tick + 1);

        game.end_round();
        assert_eq!(game.world.sync_calls, before_tick + 2);

        let left = evolved(Population::with_seed(4, 2, 1, 11), 2);
        let right = evolved(Population::with_seed(2, 1, 1, 12), 2);
        let expected: Vec<(usize, usize, usize)> = left
            .species()
            .iter()
            .chain(right.species().iter())
            .map(|s| (s.input_size(), s.output_size(), s.ann().genome().len()))
            .collect();
        game.adopt(vec![left, right]).unwrap();
        assert_eq!(game.world.synced_brains, expected);
    }

    #[test]
    fn reset_brains_clears_recurrent_state_before_tick() {
        let mut pop_a = Population::with_seed(16, 2, 1, 99);
        let mut pop_b = Population::with_seed(16, 1, 1, 100);
        for _ in 0..30 {
            for s in pop_a.species_mut() {
                s.fitness = 1.0;
            }
            for s in pop_b.species_mut() {
                s.fitness = 1.0;
            }
            pop_a.exploitation();
            pop_b.exploitation();
            pop_a.evolve();
            pop_b.evolve();
        }
        for s in pop_a.species_mut() {
            s.fitness = 1.0;
        }
        for s in pop_b.species_mut() {
            s.fitness = 1.0;
        }
        pop_a.exploitation();
        pop_b.exploitation();
        let has_nonzero_recurrent = pop_a.species().iter().chain(pop_b.species()).any(|s| {
            s.ann().genome().iter().any(|n| {
                matches!(
                    n.allele(),
                    fluffy_penguin::cge::Allele::JumpRecurrent { .. }
                ) && n.weight().abs() > 1e-6
            })
        });
        assert!(has_nonzero_recurrent);

        let mut game = Game::<Pair>::new(1);
        game.adopt(vec![pop_a, pop_b]).unwrap();
        game.world.reset_brains_flag = true;
        game.play_tick();
        let first_controls = game.world.last_controls.clone();
        game.world.reset_brains_flag = false;
        game.play_tick();
        let second_controls = game.world.last_controls.clone();
        assert_ne!(second_controls, first_controls);
        game.world.reset_brains_flag = true;
        game.play_tick();
        assert_eq!(game.world.last_controls, first_controls);
    }
}
