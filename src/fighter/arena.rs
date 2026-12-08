//! The fighter world: pandas shooting at each other, on the `World` trait.

use super::colors::COLOR_ARRAY;
use super::{AI_ENGINE_INPUT_LEN, AI_ENGINE_OUTPUT_LEN, Body, Bullet, HITBOX_RADIUS, Panda};
use crate::world::{Side, World};
use bevy::math::Vec2;
use rand::SeedableRng;
use rand::rngs::StdRng;

/// The length of a tick, in seconds.
pub const DT: f32 = 1.0 / 180.0;
/// To the shooter, per scored contact.
pub const HIT_POINTS: i32 = 33;
/// Lost by the panda hit.
pub const SHOT_POINTS: i32 = 77;

pub struct Arena {
    pub pandas: Vec<Panda>,
    pub bullets: Vec<Bullet>,
    rng: StdRng,
}

impl Arena {
    /// The old `handle_collisions`: every panda against every bullet of another panda in
    /// contact. A bullet already marked still scores on a second panda in the same tick.
    fn handle_collisions(&mut self) {
        // Hits scored by each panda (indexed by tag) whose bullet touched someone.
        let mut hits = vec![0; self.pandas.len()];

        for panda in &mut self.pandas {
            let panda_body = panda.body();
            for bullet in &mut self.bullets {
                if panda.tag != bullet.tag && panda_body.in_contact(&bullet.body()) {
                    panda.score -= SHOT_POINTS;
                    bullet.to_remove = true;
                    hits[bullet.tag] += 1;
                }
            }
        }

        for (panda, hits) in self.pandas.iter_mut().zip(hits) {
            panda.score += HIT_POINTS * hits as i32;
            panda.hits += hits;
        }
    }
}

impl World for Arena {
    const NAME: &'static str = "fighter";
    const SIDES: &'static [Side] = &[Side {
        name: "pandas",
        actors: 32,
        senses: AI_ENGINE_INPUT_LEN,
        radius: HITBOX_RADIUS,
        tally: "Hits",
        tally_column: "hits",
    }];
    const CONTROLS: usize = AI_ENGINE_OUTPUT_LEN;
    type Senses = [f32; AI_ENGINE_INPUT_LEN];
    type Controls = [f32; AI_ENGINE_OUTPUT_LEN];

    fn new(counts: &[usize], _size: Vec2, seed: u64) -> Self {
        let mut arena = Arena {
            pandas: Vec::new(),
            bullets: Vec::new(),
            rng: StdRng::seed_from_u64(seed),
        };
        arena.reset(counts);
        arena
    }

    fn reset(&mut self, counts: &[usize]) {
        let rng = &mut self.rng;
        self.pandas = (0..counts[0])
            .map(|tag| Panda::new(tag, COLOR_ARRAY[tag % COLOR_ARRAY.len()], rng))
            .collect();
        self.bullets.clear();
    }

    fn senses(&self, actor: usize) -> Self::Senses {
        self.pandas[actor].input_to_ai
    }

    /// The old `Game::step`, tick for tick.
    fn advance(&mut self, controls: &[Self::Controls]) {
        // Here we clean the gameboard from all unnecessary bullet.
        self.bullets.retain(|b| !b.to_remove);
        for bullet in &mut self.bullets {
            bullet.update(DT);
        }

        // All the object each panda can interact with: the other pandas and the bullets.
        let bodies: Vec<Body> = self
            .pandas
            .iter()
            .map(Panda::body)
            .chain(self.bullets.iter().map(Bullet::body))
            .collect();

        assert_eq!(controls.len(), self.pandas.len());
        for (panda, control) in self.pandas.iter_mut().zip(controls) {
            panda.handle_input(&Panda::build_input_from_ai(control), &mut self.bullets, DT);
            panda.update(&bodies, DT);
        }

        self.handle_collisions();
    }

    fn score(&self, actor: usize) -> i32 {
        self.pandas[actor].score
    }

    fn position(&self, actor: usize) -> Vec2 {
        self.pandas[actor].pos
    }

    fn tally_of(&self, actor: usize) -> u32 {
        self.pandas[actor].hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{EVOLVE_INTERVAL, Game};
    use crate::world::{ROUND_TICKS, WORLD_WIDTH};
    use fluffy_penguin::genetic_algorithm::Population;

    const STILL: [f32; 7] = [0.0; 7];
    /// Only the trigger.
    const FIRE: [f32; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

    /// `n` pandas standing 300 apart on one line (out of each other's sight), no bullets.
    fn arena(n: usize) -> Arena {
        let mut a = <Arena as World>::new(&[n], crate::world::WORLD_SIZE, 1);
        for (i, p) in a.pandas.iter_mut().enumerate() {
            p.pos = Vec2::new(100.0 + 300.0 * i as f32, 270.0);
        }
        a
    }

    /// A bullet of `shooter` that stays where it is put.
    fn bullet_at(a: &mut Arena, shooter: usize, pos: Vec2) {
        let mut b = Bullet::new(shooter, pos, 0.0, a.pandas[shooter].color);
        b.velocity = Vec2::ZERO;
        a.bullets.push(b);
    }

    #[test]
    fn the_arena_is_the_fighter_world() {
        let side = &Arena::SIDES[0];
        assert_eq!(Arena::SIDES.len(), 1);
        assert_eq!(
            (Arena::NAME, side.actors, side.senses, Arena::CONTROLS),
            ("fighter", 32, 8, 7)
        );
        assert_eq!(
            (side.name, side.tally, side.tally_column, side.radius),
            ("pandas", "Hits", "hits", 2.5)
        );
    }

    #[test]
    fn a_hit_scores_for_the_shooter_and_against_the_panda_hit() {
        let mut a = arena(3);
        let target = a.pandas[1].pos;
        bullet_at(&mut a, 0, target);
        a.advance(&[STILL; 3]);
        assert_eq!((HIT_POINTS, SHOT_POINTS), (33, 77));
        assert_eq!((a.score(0), a.tally_of(0)), (33, 1));
        assert_eq!((a.score(1), a.tally_of(1)), (-77, 0));
        assert_eq!((a.score(2), a.tally_of(2)), (0, 0));
        // The spent bullet is dropped at the start of the next tick, and scores no more.
        assert_eq!(a.bullets.len(), 1);
        a.advance(&[STILL; 3]);
        assert!(a.bullets.is_empty());
        assert_eq!(a.score(0), 33);
    }

    #[test]
    fn a_bullet_scores_on_the_tick_it_is_fired() {
        let mut a = arena(2);
        a.pandas[1].pos = a.pandas[0].pos;
        // A fresh panda cannot fire on its first tick: its cooldown starts at 0 and must be below.
        a.advance(&[FIRE, STILL]);
        assert!(a.bullets.is_empty());
        a.advance(&[FIRE, STILL]);
        assert_eq!(a.bullets.len(), 1);
        assert_eq!(a.bullets[0].pos, a.pandas[0].pos); // a fresh bullet has not moved yet
        assert_eq!((a.score(0), a.tally_of(0), a.score(1)), (33, 1, -77));
    }

    #[test]
    fn one_bullet_scores_on_every_panda_it_touches_even_as_it_leaves_the_board() {
        let mut a = arena(3);
        // Both targets stand just past the right edge, inside the pandas' wrap margin.
        let target = Vec2::new(WORLD_WIDTH + 3.0, 270.0);
        a.pandas[1].pos = target;
        a.pandas[2].pos = target;
        // A bullet of panda 0 flying right (heading PI/2) crosses the edge on this tick.
        let color = a.pandas[0].color;
        let start = Vec2::new(WORLD_WIDTH - 2.0, 270.0);
        a.bullets
            .push(Bullet::new(0, start, std::f32::consts::FRAC_PI_2, color));
        a.advance(&[STILL; 3]);
        assert!(a.bullets[0].pos.x > WORLD_WIDTH && a.bullets[0].to_remove);
        assert_eq!((a.score(0), a.tally_of(0)), (66, 2));
        assert_eq!((a.score(1), a.score(2)), (-77, -77));
        a.advance(&[STILL; 3]);
        assert!(a.bullets.is_empty());
    }

    #[test]
    fn a_bullet_does_not_hit_its_own_panda() {
        let mut a = arena(2);
        let own = a.pandas[1].pos;
        bullet_at(&mut a, 1, own);
        a.advance(&[STILL; 2]);
        assert_eq!((a.score(0), a.score(1), a.tally_of(1)), (0, 0, 0));
    }

    #[test]
    fn senses_are_zero_at_first_and_a_blind_ray_reads_minus_999() {
        let mut a = arena(2);
        assert_eq!(a.senses(0), [0.0; 8]);
        a.advance(&[STILL; 2]);
        let s = a.senses(0);
        // [can shoot, sensor spread, left: bullet, panda, distance, right: bullet, panda, distance]
        assert_eq!((s[2], s[3], s[4]), (0.0, 0.0, -999.0));
        assert_eq!((s[5], s[6], s[7]), (0.0, 0.0, -999.0));
    }

    #[test]
    fn only_panda_positions_wrap() {
        let mut a = arena(2);
        a.pandas[0].pos.x = WORLD_WIDTH + 5.5;
        a.advance(&[STILL; 2]);
        assert_eq!(a.pandas[0].pos.x, -4.5);
        // A bullet past the board's edge is spent, not wrapped.
        let mut a = arena(2);
        bullet_at(&mut a, 0, Vec2::new(WORLD_WIDTH + 20.0, 270.0));
        a.advance(&[STILL; 2]);
        a.advance(&[STILL; 2]);
        assert!(a.bullets.is_empty());
    }

    #[test]
    fn a_nan_or_infinite_control_is_no_control() {
        let mut a = arena(2);
        let before = (a.pandas[0].pos, a.pandas[1].pos);
        for _ in 0..10 {
            a.advance(&[[f32::NAN; 7], [f32::INFINITY; 7]]);
        }
        assert_eq!((a.pandas[0].pos, a.pandas[1].pos), before);
        assert!((0..2).all(|i| a.senses(i).iter().all(|v| v.is_finite())));
        assert!(a.bullets.is_empty());
    }

    #[test]
    fn the_same_seed_plays_the_same_round() {
        let play = || {
            let mut a = <Arena as World>::new(&[8], crate::world::WORLD_SIZE, 7);
            // Forward, turning, sensors opening, firing.
            let busy = [1.0, 0.0, 0.5, 0.0, 0.3, 0.0, 1.0];
            for _ in 0..200 {
                a.advance(&[busy; 8]);
            }
            let pandas: Vec<_> = a.pandas.iter().map(|p| (p.pos, p.score, p.hits)).collect();
            (pandas, a.bullets.len(), a.senses(3))
        };
        let first = play();
        assert_eq!(first, play());
        assert!(first.1 > 0, "pandas that fire leave bullets");
        // The seed is what places the pandas.
        let layout = |seed: u64| -> Vec<Vec2> {
            let a = <Arena as World>::new(&[8], crate::world::WORLD_SIZE, seed);
            a.pandas.iter().map(|p| p.pos).collect()
        };
        assert_eq!(layout(7), layout(7));
        assert_ne!(layout(7), layout(8));
    }

    #[test]
    fn reset_starts_the_round_over() {
        let mut a = <Arena as World>::new(&[8], crate::world::WORLD_SIZE, 7);
        let first: Vec<Vec2> = a.pandas.iter().map(|p| p.pos).collect();
        for _ in 0..10 {
            a.advance(&[[1.0, 0.0, 0.5, 0.0, 0.0, 0.0, 1.0]; 8]);
        }
        assert!(!a.bullets.is_empty());
        a.pandas[0].score = 99;
        a.pandas[0].hits = 3;
        a.reset(&[5]);
        assert_eq!(a.pandas.len(), 5);
        assert!(a.bullets.is_empty());
        for i in 0..5 {
            assert_eq!((a.score(i), a.tally_of(i), a.senses(i)), (0, 0, [0.0; 8]));
            assert_eq!(a.pandas[i].tag, i);
        }
        // The random stream goes on: the new pandas do not stand where the first ones stood.
        let now: Vec<Vec2> = a.pandas.iter().map(|p| p.pos).collect();
        assert_ne!(now, first[..5].to_vec());
        // No cooldown is carried over: like fresh pandas, none fires on its first tick, all on the next.
        a.advance(&[FIRE; 5]);
        assert!(a.bullets.is_empty());
        a.advance(&[FIRE; 5]);
        assert_eq!(a.bullets.len(), 5);
    }

    #[test]
    fn the_shell_plays_a_fighter_round_through_an_evolve() {
        let mut game = Game::<Arena>::new(1);
        assert_eq!(game.populations[0].species.len(), Arena::SIDES[0].actors);
        // An ordinary round: no evolve.
        for _ in 0..ROUND_TICKS {
            assert!(!game.step());
        }
        assert_eq!((game.generation, game.countdown), (1, ROUND_TICKS));
        assert_eq!(game.populations[0].generation_counter, 0);
        // An evolve round.
        game.generation = EVOLVE_INTERVAL - 1;
        let mut ticks = 0;
        while !game.step() {
            ticks += 1;
            assert!(ticks < ROUND_TICKS, "a round is exactly ROUND_TICKS ticks");
        }
        assert_eq!(ticks + 1, ROUND_TICKS);
        assert_eq!(
            (game.generation, game.countdown),
            (EVOLVE_INTERVAL, ROUND_TICKS)
        );
        assert_eq!(
            (
                game.populations[0].generation_counter,
                game.settled[0].generation_counter
            ),
            (1, 1)
        );
        assert_eq!(game.world.pandas.len(), Arena::SIDES[0].actors);
        assert!(game.world.bullets.is_empty());
        assert!((0..Arena::SIDES[0].actors).all(|i| game.world.score(i) == 0));
    }

    #[test]
    fn the_fighter_refuses_a_save_of_another_shape() {
        let mut game = Game::<Arena>::new(1);
        game.generation = 4;
        game.world.pandas[0].score = 33;
        let bees = Population::new(48, 12, 3);
        assert!(game.adopt(vec![bees]).is_err());
        // Refused, and nothing changed: the brains are still the fighter's own.
        assert_eq!(
            (
                game.generation,
                game.world.pandas.len(),
                game.world.score(0)
            ),
            (4, Arena::SIDES[0].actors, 33)
        );
        assert_eq!(
            (
                game.populations[0].species.len(),
                game.settled[0].species.len()
            ),
            (Arena::SIDES[0].actors, Arena::SIDES[0].actors)
        );
    }

    #[test]
    fn two_pandas_have_two_ranks() {
        let mut game = Game::<Arena>::new(1);
        game.adopt(vec![Population::new(
            2,
            Arena::SIDES[0].senses,
            Arena::CONTROLS,
        )])
        .unwrap();
        game.world.pandas[1].score = 33;
        assert_eq!(game.ranking(0), [1, 0]);
        assert_eq!(game.top(0, 3), [1]);
    }
}
