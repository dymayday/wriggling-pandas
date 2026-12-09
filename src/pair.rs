//! A two-sided world for the shell's tests.

use bevy::math::Vec2;
use fluffy_penguin::cge::Network;

use crate::world::{Side, World};

/// A two-sided world for the shell's tests. It records what it is given and scores what it is told.
pub struct Pair {
    pub counts: Vec<usize>,
    /// By actor, as `advance` last got them.
    pub last_controls: Vec<[f32; 1]>,
    /// By actor; tests write them.
    pub scores: Vec<i32>,
    /// By actor; tests write them.
    pub tallies: Vec<u32>,
    pub resets: u32,
    pub synced_brains: Vec<(usize, usize, usize)>,
    pub sync_calls: u32,
    pub reset_brains_flag: bool,
}

impl World for Pair {
    const NAME: &'static str = "pair";
    const SIDES: &'static [Side] = &[
        Side {
            name: "left",
            actors: 3,
            senses: 2,
            radius: 4.0,
            tally: "Lefts",
            tally_column: "lefts",
        },
        Side {
            name: "right",
            actors: 2,
            senses: 1,
            radius: 10.0,
            tally: "Rights",
            tally_column: "right",
        },
    ];
    const CONTROLS: usize = 1;
    type Senses = Vec<f32>;
    type Controls = [f32; 1];

    fn new(counts: &[usize], _size: Vec2, _seed: u64) -> Self {
        let mut pair = Pair {
            counts: Vec::new(),
            last_controls: Vec::new(),
            scores: Vec::new(),
            tallies: Vec::new(),
            resets: 0,
            synced_brains: Vec::new(),
            sync_calls: 0,
            reset_brains_flag: false,
        };
        pair.reset(counts);
        pair.resets = 0;
        pair
    }

    fn reset(&mut self, counts: &[usize]) {
        let total = counts.iter().sum();
        self.counts = counts.to_vec();
        self.scores = vec![0; total];
        self.tallies = vec![0; total];
        self.resets += 1;
    }

    fn sync_brains(&mut self, brains: &[&Network<f32>]) {
        self.sync_calls += 1;
        self.synced_brains = brains
            .iter()
            .map(|net| (net.input_size(), net.output_size(), net.genome().len()))
            .collect();
    }

    fn reset_brains(&self) -> bool {
        self.reset_brains_flag
    }

    /// No two actors sense the same; a left actor senses two values, a right one one.
    fn senses(&self, actor: usize) -> Self::Senses {
        let own = 0.1 * (actor + 1) as f32;
        if actor < self.counts[0] {
            vec![1.0, own]
        } else {
            vec![own]
        }
    }

    fn advance(&mut self, controls: &[Self::Controls]) {
        assert_eq!(controls.len(), self.scores.len());
        self.last_controls = controls.to_vec();
    }

    fn score(&self, actor: usize) -> i32 {
        self.scores[actor]
    }

    fn position(&self, actor: usize) -> Vec2 {
        Vec2::new(100.0 * actor as f32, 50.0)
    }

    fn tally_of(&self, actor: usize) -> u32 {
        self.tallies[actor]
    }
}
