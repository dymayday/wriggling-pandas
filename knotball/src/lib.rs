pub mod court;
pub mod web;

use court::*;
use fluffy_penguin::{cge::Network, genetic_algorithm::Population};
use std::collections::VecDeque;

pub const SIDE: usize = 64;
pub const ARENAS: usize = SIDE;
pub const HEATS: usize = 3;
const HISTORY: usize = 48;
const MAX_GENES: usize = 240;

pub struct Trial {
    pub court: Court,
    pub slots: [usize; 2],
    pub scores: [u32; 2],
    pub tick: u32,
    pub result: Option<usize>,
    layout: usize,
    outcomes: [Outcome; 2],
}

#[derive(Clone, Copy, Default)]
struct Outcome {
    match_credit: f32,
    touched: bool,
    proximity: f32,
    snaps: u32,
    braces: u32,
}

impl Outcome {
    fn score(self) -> f32 {
        self.proximity
            + if self.touched {
                self.match_credit
            } else {
                self.match_credit.min(0.)
            }
    }
}

impl Trial {
    fn paired(nets: [&Network<f32>; 2], slots: [usize; 2], generation: usize) -> Self {
        Self::new(nets[0], nets[1], slots, generation - 1 + slots[0])
    }

    pub fn new(blue: &Network<f32>, red: &Network<f32>, slots: [usize; 2], layout: usize) -> Self {
        Self {
            court: Court::new(blue, red, layout),
            slots,
            scores: [0; 2],
            tick: 0,
            result: None,
            layout,
            outcomes: [Outcome::default(); 2],
        }
    }

    pub fn step(&mut self) {
        if self.done() {
            return;
        }
        let bursts = self.court.ropes.each_ref().map(|r| r.burst);
        let posts = self.court.pegs;
        self.court.compete(None);
        self.tick += 1;
        let goal = self.court.goal();
        if let Some(team) = goal {
            self.scores[team] += 1;
        }
        for (team, outcome) in self.outcomes.iter_mut().enumerate() {
            let player = &self.court.ropes[team];
            let away = player.pos[0].distance(self.court.ring);
            let close = (1. - away / 360.).clamp(0., 1.);
            let progress = (self.court.ring.x - CENTER.x) * (team as f32 * 2. - 1.) / 364.;
            let held = player.hooked as u8 as f32;
            outcome.proximity += 10. * close / BUZZER as f32;
            outcome.match_credit += (20. * held + 40. * progress) / BUZZER as f32;
            if player.hooked && !outcome.touched {
                outcome.match_credit += 10.;
                outcome.touched = true;
            }
            outcome.snaps += u32::from(player.burst > bursts[team]);
            outcome.braces +=
                u32::from(posts[3 + team].is_none() && self.court.pegs[3 + team].is_some());
            if let Some(scorer) = goal {
                outcome.match_credit += if scorer == team { 150. } else { -150. };
            }
        }
        if self.done() {
            self.result = match self.scores[0].cmp(&self.scores[1]) {
                std::cmp::Ordering::Greater => Some(0),
                std::cmp::Ordering::Less => Some(1),
                std::cmp::Ordering::Equal => self.court.territory(),
            };
            if let Some(winner) = self.result {
                self.outcomes[winner].match_credit += 50.;
                self.outcomes[1 - winner].match_credit -= 50.;
            }
        } else if goal.is_some() {
            self.layout += 1;
            let [blue, red] = &self.court.ropes;
            self.court = Court::new(&blue.net, &red.net, self.layout);
        }
    }

    pub fn done(&self) -> bool {
        self.tick >= BUZZER
    }
    pub fn fitness(&self, team: usize) -> f32 {
        self.outcomes[team].score()
    }
    pub fn genes(&self, team: usize) -> usize {
        self.court.ropes[team].net.genome().len()
    }
    pub fn neurons(&self, team: usize) -> usize {
        neurons(&self.court.ropes[team].net)
    }
}

fn neurons(net: &Network<f32>) -> usize {
    net.genome().iter().filter(|n| n.is_neuron()).count()
}

#[derive(Clone, Copy, Default)]
pub struct Counts {
    pub hooks: u32,
    pub snaps: u32,
    pub braces: u32,
}

impl Counts {
    fn add(&mut self, item: Outcome) {
        self.hooks += item.touched as u32;
        self.snaps += item.snaps;
        self.braces += item.braces;
    }
    pub fn percent(self) -> f32 {
        self.hooks as f32 * 100. / (2 * SIDE) as f32
    }
}

struct Pair {
    slots: [usize; 2],
    inherited: [Network<f32>; 2],
    retained: [Outcome; 2],
    improved: [Option<Network<f32>>; 2],
}

pub struct Record {
    slots: [[usize; 2]; 2],
    rivals: [Network<f32>; 2],
    winners: [Network<f32>; 2],
    pub generation: usize,
    pub best: [f32; 2],
    pub counts: Counts,
    pub genes: [usize; 2],
    pub neurons: [usize; 2],
}

impl Record {
    pub fn replay(&self, team: usize) -> Trial {
        let mut pair = [&self.rivals[team]; 2];
        pair[team] = &self.winners[team];
        Trial::paired(pair, self.slots[team], self.generation)
    }
}

pub struct League {
    populations: [Population<f32>; 2],
    champions: [Network<f32>; 2],
    pairs: Vec<Pair>,
    pub trials: Vec<Trial>,
    pub history: VecDeque<Record>,
    pub heat: usize,
    pub tick: u32,
}

impl League {
    pub fn new(seed: u64) -> Self {
        let mut populations = [seed, seed ^ 0x9e3779b97f4a7c15].map(|s| {
            let mut pop = Population::with_seed(SIDE, SENSES, ACTIONS, s);
            pop.set_lambda(12).set_max_tuning_steps(1);
            pop
        });
        let champions = std::array::from_fn(|i| populations[i].species()[0].ann().clone());
        for p in &mut populations {
            p.exploitation()
        }
        let mut league = Self {
            populations,
            champions,
            pairs: Vec::with_capacity(ARENAS),
            trials: Vec::with_capacity(ARENAS),
            history: VecDeque::new(),
            heat: 0,
            tick: 0,
        };
        league.pair();
        league
    }

    pub fn generation(&self) -> usize {
        self.populations[0].generation() + 1
    }

    pub fn champion(&self, team: usize) -> &Network<f32> {
        &self.champions[team]
    }

    pub fn champion_genes(&self, team: usize) -> usize {
        self.champions[team].genome().len()
    }

    pub fn champion_neurons(&self, team: usize) -> usize {
        neurons(&self.champions[team])
    }

    fn pair(&mut self) {
        let layout = self.generation() - 1;
        self.pairs.clear();
        for blue in 0..SIDE {
            let red = (blue * 17 + layout * 23 + 7) % SIDE;
            let slots = [blue, red];
            self.pairs.push(Pair {
                slots,
                inherited: std::array::from_fn(|team| {
                    self.populations[team].species()[slots[team]].ann().clone()
                }),
                retained: [Outcome::default(); 2],
                improved: [None, None],
            });
        }
        self.start_heat();
    }

    fn start_heat(&mut self) {
        self.trials.clear();
        self.tick = 0;
        let generation = self.generation();
        for pair in &self.pairs {
            let mut nets = pair.inherited.each_ref();
            if self.heat > 0 {
                let team = self.heat - 1;
                nets[team] = self.populations[team].species()[pair.slots[team]].ann();
            }
            self.trials
                .push(Trial::paired(nets, pair.slots, generation));
        }
    }

    fn finish_heat(&mut self) {
        for (pair, trial) in self.pairs.iter_mut().zip(&self.trials) {
            if self.heat == 0 {
                pair.retained = trial.outcomes;
                for (team, pop) in self.populations.iter_mut().enumerate() {
                    pop.species_mut()[pair.slots[team]].fitness = trial.fitness(team);
                }
            } else {
                let team = self.heat - 1;
                let specimen = &mut self.populations[team].species_mut()[pair.slots[team]];
                specimen.fitness = trial.fitness(team);
                if specimen.fitness > pair.retained[team].score() {
                    pair.retained[team] = trial.outcomes[team];
                    pair.improved[team] = Some(specimen.ann().clone());
                }
            }
        }
        if self.heat == 0 {
            for pop in &mut self.populations {
                pop.exploitation();
            }
        }
        self.heat += 1;
        if self.heat < HEATS {
            self.start_heat();
            return;
        }
        self.select();
        self.heat = 0;
        self.pair();
    }

    fn select(&mut self) {
        let generation = self.generation();
        let mut counts = Counts::default();
        for pair in &self.pairs {
            for outcome in pair.retained {
                counts.add(outcome);
            }
        }
        let mut best = [0.; 2];
        let mut slots = [[0; 2]; 2];
        let rivals = std::array::from_fn(|team| {
            let p = &mut self.populations[team];
            p.evolve();
            let winner = &p.species()[0];
            let pair = self
                .pairs
                .iter()
                .filter(|pair| {
                    pair.retained[team].score() == winner.fitness
                        && pair.improved[team]
                            .as_ref()
                            .unwrap_or(&pair.inherited[team])
                            == winner.ann()
                })
                .min_by_key(|pair| pair.slots[team])
                .expect("selected network must have played a scored trial");
            best[team] = winner.fitness;
            slots[team] = pair.slots;
            self.champions[team] = winner.ann().clone();
            for s in p.species_mut() {
                s.set_alpha(s.ann().alpha());
            }
            let retained = p.species()[0].clone();
            for child in p.species_mut() {
                if child.ann().genome().len() > MAX_GENES {
                    *child = retained.clone();
                }
            }
            p.exploitation();
            pair.inherited[1 - team].clone()
        });
        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(Record {
            slots,
            rivals,
            winners: self.champions.clone(),
            generation,
            best,
            counts,
            genes: std::array::from_fn(|i| self.champion_genes(i)),
            neurons: std::array::from_fn(|i| self.champion_neurons(i)),
        });
    }

    pub fn train(&mut self, steps: u32) {
        for _ in 0..steps {
            if self.tick >= BUZZER {
                self.finish_heat();
            }
            for t in &mut self.trials {
                t.step()
            }
            self.tick += 1;
        }
    }

    pub fn seek(&mut self, target: usize, mut budget: u32) -> bool {
        while self.generation() < target {
            let steps = budget.min(BUZZER - self.tick);
            self.train(steps);
            if self.tick < BUZZER {
                return false;
            }
            budget -= steps;
            self.finish_heat();
        }
        true
    }

    pub fn counts(&self) -> Counts {
        let mut result = Counts::default();
        for trial in &self.trials {
            for outcome in trial.outcomes {
                result.add(outcome);
            }
        }
        result
    }

    pub fn leader(&self, team: usize) -> usize {
        (0..ARENAS)
            .max_by(|&i, &j| {
                self.trials[i]
                    .fitness(team)
                    .total_cmp(&self.trials[j].fitness(team))
            })
            .unwrap()
    }

    pub fn challenge(&self) -> Match {
        Match {
            court: Court::new(
                &self.champions[0],
                &self.champions[1],
                self.generation() - 1,
            ),
            generation: self.generation() - 1,
            scores: [0; 2],
            point: None,
        }
    }
}

pub struct Match {
    court: Court,
    generation: usize,
    scores: [u32; 2],
    point: Option<usize>,
}

impl Match {
    pub fn play(&mut self, cmd: Command) {
        if self.point.is_some() {
            return;
        }
        if let Some(side) = self.court.compete(Some(cmd)) {
            self.point = Some(side);
            self.scores[side] += 1;
        }
    }
    pub fn next_rally(&mut self) {
        if self.point.is_none() || self.scores.contains(&3) {
            return;
        }
        self.court = Court::new(
            &self.court.ropes[0].net,
            &self.court.ropes[1].net,
            self.generation + self.scores.iter().sum::<u32>() as usize,
        );
        self.point = None;
    }
    pub fn court(&self) -> &Court {
        &self.court
    }
    pub fn scores(&self) -> [u32; 2] {
        self.scores
    }
    pub fn point(&self) -> Option<usize> {
        self.point
    }
    pub fn genes(&self) -> usize {
        self.court.ropes[1].net.genome().len()
    }
    pub fn generation(&self) -> usize {
        self.generation
    }
}

#[cfg(test)]
mod tests;
