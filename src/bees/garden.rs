use std::f32::consts::TAU;

use bevy::math::Vec2;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::world::World;
pub use crate::world::{ROUND_TICKS, WORLD_HEIGHT, WORLD_WIDTH};

pub const HIVE: Vec2 = Vec2::new(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0);
pub const FLOWER_COUNT: usize = 12;
pub const MIN_TRIP: f32 = 120.0;
pub const PLACEMENT_MARGIN: f32 = 10.0;
pub const BEE_RADIUS: f32 = 6.0;
pub const FLOWER_RADIUS: f32 = 8.0;
pub const HIVE_RADIUS: f32 = 30.0;
pub const POND_RADIUS: f32 = 35.0;
pub const TRAP_RADIUS: f32 = 20.0;
pub const TOP_SPEED: f32 = 2.0; // units per tick
pub const TURN_RATE: f32 = 0.06; // radians per tick at full turn
pub const EYE_INNER_DEG: f32 = 10.0; // how far each eye sees across the nose
pub const EYE_OUTER_DEG: f32 = 90.0; // how far each eye sees on its own side
pub const EYE_RANGE: f32 = 240.0;
pub const THIRST_TICKS: u32 = 1_200; // full to dry
pub const DRY_SPEED: f32 = 0.1; // share of TOP_SPEED left to a dry bee
pub const TRAP_COOLDOWN: u32 = 90;
pub const PICKUP_POINTS: i32 = 10;
pub const DELIVERY_POINTS: i32 = 50;
pub const DRINK_POINTS: i32 = 1;
pub const TRAP_POINTS: i32 = 30;
pub const SENSE_COUNT: usize = 12;
pub const CONTROL_COUNT: usize = 3;

const _: () = assert!(ROUND_TICKS / (THIRST_TICKS / 2 + 1) < PICKUP_POINTS as u32);
const _: () = assert!(THIRST_TICKS / 2 * 2 == THIRST_TICKS); // even
const _: () = assert!(TRAP_COOLDOWN >= 2);
const _: () = assert!(HIVE_RADIUS + BEE_RADIUS + FLOWER_RADIUS + BEE_RADIUS < MIN_TRIP / 2.0);
// A bee starting at the hive centre touches no pond and no trap.
const _: () = assert!(POND_RADIUS + BEE_RADIUS < MIN_TRIP && TRAP_RADIUS + BEE_RADIUS < MIN_TRIP);

#[derive(Debug, Clone, PartialEq)]
pub struct Bee {
    pub pos: Vec2,
    pub heading: f32,
    pub carrying: bool,
    pub ticks_since_drink: u32,
    pub trap_cooldown: u32,
    pub score: i32,
    #[allow(dead_code)] // read only by the checks
    pub pickups: u32,
    pub deliveries: u32,
    #[allow(dead_code)] // read only by the checks
    pub scoring_drinks: u32,
    #[allow(dead_code)] // read only by the checks
    pub trap_touches: u32,
    #[allow(dead_code)] // read only by the checks
    pub dry_ticks: u32,
}

impl Bee {
    /// 1.0 full, 0.0 dry.
    pub fn thirst(&self) -> f32 {
        (THIRST_TICKS - self.ticks_since_drink.min(THIRST_TICKS)) as f32 / THIRST_TICKS as f32
    }

    /// True from `THIRST_TICKS` ticks since the last drink.
    pub fn is_dry(&self) -> bool {
        self.ticks_since_drink >= THIRST_TICKS
    }
}

pub struct Garden {
    pub bees: Vec<Bee>,
    pub flowers: Vec<Vec2>,
    pub ponds: [Vec2; 2],
    pub traps: [Vec2; 2],
    rng: StdRng,
}

impl Garden {
    pub fn new(bee_count: usize, seed: u64) -> Self {
        let mut garden = Self {
            bees: Vec::new(),
            flowers: Vec::new(),
            ponds: [HIVE; 2],
            traps: [HIVE; 2],
            rng: StdRng::seed_from_u64(seed),
        };
        garden.reset(bee_count);
        garden
    }

    /// Start a new round: `bee_count` fresh bees, new ponds, traps and flowers. Keeps the
    /// random stream going (it is not re-seeded).
    pub fn reset(&mut self, bee_count: usize) {
        let rng = &mut self.rng;
        self.bees = (0..bee_count)
            .map(|_| Bee {
                pos: HIVE,
                heading: rng.random_range(0.0..TAU),
                carrying: false,
                ticks_since_drink: 0,
                trap_cooldown: 0,
                score: 0,
                pickups: 0,
                deliveries: 0,
                scoring_drinks: 0,
                trap_touches: 0,
                dry_ticks: 0,
            })
            .collect();
        let pond = random_spot(rng, POND_RADIUS, |_| true);
        let other_pond = random_spot(rng, POND_RADIUS, |p| p.distance(pond) > 2.0 * POND_RADIUS);
        self.ponds = [pond, other_pond];
        let clear_of_ponds = |p: Vec2| {
            self.ponds
                .iter()
                .all(|&q| p.distance(q) > TRAP_RADIUS + POND_RADIUS)
        };
        let trap = random_spot(rng, TRAP_RADIUS, clear_of_ponds);
        let other_trap = random_spot(rng, TRAP_RADIUS, |p| {
            clear_of_ponds(p) && p.distance(trap) > 2.0 * TRAP_RADIUS
        });
        self.traps = [trap, other_trap];
        self.flowers.clear();
        for _ in 0..FLOWER_COUNT {
            let flower = self.place_flower();
            self.flowers.push(flower);
        }
    }

    /// Tick step 1: every bee's `ticks_since_drink` goes up by one, every running
    /// `trap_cooldown` goes down by one.
    pub fn drain(&mut self) {
        for b in &mut self.bees {
            b.ticks_since_drink += 1;
            b.trap_cooldown = b.trap_cooldown.saturating_sub(1);
        }
    }

    /// Tick step 2: the 12 inputs of one bee's brain, in the spec's order.
    pub fn senses(&self, bee: usize) -> [f32; SENSE_COUNT] {
        let b = &self.bees[bee];
        let (sin, cos) = b.heading.sin_cos();
        let (forward, right) = (Vec2::new(sin, cos), Vec2::new(cos, -sin));
        // Positive when `d` points to the bee's right.
        let bearing = |d: Vec2| d.dot(right).atan2(d.dot(forward));
        // [left, right]: the closeness of the nearest of `things` in each eye's wedge and range.
        // Closeness never rises with centre distance, so the nearest thing has the highest.
        let eyes = |things: &[Vec2], radius: f32, range: f32| {
            let mut seen = [0.0_f32; 2];
            for &t in things {
                let d = t - b.pos;
                let gap = (d.length() - radius - BEE_RADIUS).max(0.0);
                if gap >= range {
                    continue;
                }
                let closeness = 1.0 - gap / range;
                let on_top = d.length() < 1e-3;
                let deg = bearing(d).to_degrees();
                for (eye, wedge) in [
                    -EYE_OUTER_DEG..=EYE_INNER_DEG,
                    -EYE_INNER_DEG..=EYE_OUTER_DEG,
                ]
                .iter()
                .enumerate()
                {
                    if on_top || wedge.contains(&deg) {
                        seen[eye] = seen[eye].max(closeness);
                    }
                }
            }
            seen
        };

        let flowers = if b.carrying {
            [0.0; 2]
        } else {
            eyes(&self.flowers, FLOWER_RADIUS, EYE_RANGE)
        };
        let want_water = (1.0 - 2.0 * b.thirst()).max(0.0);
        let ponds =
            eyes(&self.ponds, POND_RADIUS, WORLD_WIDTH.hypot(WORLD_HEIGHT)).map(|c| c * want_water);
        let traps = eyes(&self.traps, TRAP_RADIUS, EYE_RANGE);
        let to_hive = HIVE - b.pos;
        let (hive_sin, hive_cos) = if b.carrying && to_hive.length() >= 1e-3 {
            bearing(to_hive).sin_cos()
        } else {
            (0.0, 0.0)
        };
        [
            flowers[0],
            ponds[0],
            traps[0],
            flowers[1],
            ponds[1],
            traps[1],
            hive_sin,
            hive_cos,
            to_hive.length() / HIVE.length(), // the hive is the centre: HIVE.length() reaches a corner
            if b.carrying { 1.0 } else { 0.0 },
            b.thirst(),
            1.0,
        ]
    }

    /// Tick steps 3 to 5: move every bee by its controls `[thrust, turn, sidestep]`, then
    /// resolve contacts (traps, ponds, flowers, hive), then replace taken flowers.
    /// `controls.len()` must equal `self.bees.len()`.
    pub fn advance(&mut self, controls: &[[f32; CONTROL_COUNT]]) {
        assert_eq!(controls.len(), self.bees.len());
        let edge = Vec2::splat(BEE_RADIUS);
        let far_edge = Vec2::new(WORLD_WIDTH, WORLD_HEIGHT) - edge;
        for (b, c) in self.bees.iter_mut().zip(controls) {
            let [thrust, turn, sidestep] =
                c.map(|v| if v.is_nan() { 0.0 } else { v.clamp(-1.0, 1.0) });
            let mut cap = TOP_SPEED;
            if b.is_dry() {
                b.dry_ticks += 1;
                cap *= DRY_SPEED;
            }
            b.heading = (b.heading + turn * TURN_RATE).rem_euclid(TAU);
            let (sin, cos) = b.heading.sin_cos();
            let (forward, right) = (Vec2::new(sin, cos), Vec2::new(cos, -sin));
            let step = (forward * thrust + right * sidestep) * TOP_SPEED;
            b.pos = (b.pos + step.clamp_length_max(cap)).clamp(edge, far_edge);
        }

        let touches = |b: &Bee, at: Vec2, radius: f32| b.pos.distance(at) <= radius + BEE_RADIUS;
        for b in &mut self.bees {
            // Touching both traps at once is still one charge.
            if b.trap_cooldown == 0 && self.traps.iter().any(|&t| touches(b, t, TRAP_RADIUS)) {
                b.score -= TRAP_POINTS;
                b.carrying = false;
                b.trap_touches += 1;
                b.trap_cooldown = TRAP_COOLDOWN;
            }
            if self.ponds.iter().any(|&p| touches(b, p, POND_RADIUS)) {
                if b.ticks_since_drink * 2 > THIRST_TICKS {
                    b.score += DRINK_POINTS;
                    b.scoring_drinks += 1;
                }
                b.ticks_since_drink = 0;
            }
        }

        let mut taken = Vec::new();
        for (slot, &f) in self.flowers.iter().enumerate() {
            // `min_by` keeps the first of equals: ties go to the lowest bee index.
            let nearest = self
                .bees
                .iter_mut()
                .filter(|b| !b.carrying && touches(b, f, FLOWER_RADIUS))
                .min_by(|a, b| a.pos.distance(f).total_cmp(&b.pos.distance(f)));
            if let Some(b) = nearest {
                b.score += PICKUP_POINTS;
                b.pickups += 1;
                b.carrying = true;
                taken.push(slot);
            }
        }

        for b in &mut self.bees {
            if b.carrying && touches(b, HIVE, HIVE_RADIUS) {
                b.score += DELIVERY_POINTS;
                b.deliveries += 1;
                b.carrying = false;
            }
        }

        for slot in taken {
            self.flowers[slot] = self.place_flower();
        }
    }

    /// A free spot for a flower: clear of every pond, every trap, every flower and every bee.
    fn place_flower(&mut self) -> Vec2 {
        let Self {
            bees,
            flowers,
            ponds,
            traps,
            rng,
        } = self;
        random_spot(rng, FLOWER_RADIUS, |p| {
            ponds
                .iter()
                .all(|&q| p.distance(q) > FLOWER_RADIUS + POND_RADIUS)
                && traps
                    .iter()
                    .all(|&q| p.distance(q) > FLOWER_RADIUS + TRAP_RADIUS)
                && flowers.iter().all(|&q| p.distance(q) > 2.0 * FLOWER_RADIUS)
                && bees
                    .iter()
                    .all(|b| p.distance(b.pos) > FLOWER_RADIUS + BEE_RADIUS)
        })
    }
}

impl World for Garden {
    const NAME: &'static str = "bees";
    const ACTORS: usize = 48;
    const SENSES: usize = SENSE_COUNT;
    const CONTROLS: usize = CONTROL_COUNT;
    const ACTOR_RADIUS: f32 = BEE_RADIUS;
    const TALLY: &'static str = "Delivered";
    const TALLY_COLUMN: &'static str = "loads";
    type Senses = [f32; SENSE_COUNT];
    type Controls = [f32; CONTROL_COUNT];

    fn new(actors: usize, seed: u64) -> Self {
        Garden::new(actors, seed)
    }
    fn reset(&mut self, actors: usize) {
        Garden::reset(self, actors);
    }
    fn begin_tick(&mut self) {
        self.drain();
    }
    fn senses(&self, actor: usize) -> Self::Senses {
        Garden::senses(self, actor)
    }
    fn advance(&mut self, controls: &[Self::Controls]) {
        Garden::advance(self, controls);
    }
    fn score(&self, actor: usize) -> i32 {
        self.bees[actor].score
    }
    fn position(&self, actor: usize) -> Vec2 {
        self.bees[actor].pos
    }
    fn tally_of(&self, actor: usize) -> u32 {
        self.bees[actor].deliveries
    }
}

/// Rejection sampling: a point for a thing of `radius`, inside the wall margin, at least
/// `MIN_TRIP` from the hive, and `free`.
fn random_spot(rng: &mut StdRng, radius: f32, free: impl Fn(Vec2) -> bool) -> Vec2 {
    let m = radius + PLACEMENT_MARGIN;
    loop {
        let p = Vec2::new(
            rng.random_range(m..=WORLD_WIDTH - m),
            rng.random_range(m..=WORLD_HEIGHT - m),
        );
        if p.distance(HIVE) >= MIN_TRIP && free(p) {
            return p;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn things(g: &Garden) -> Vec<(Vec2, f32)> {
        let mut v: Vec<(Vec2, f32)> = g.flowers.iter().map(|&p| (p, FLOWER_RADIUS)).collect();
        v.extend(g.ponds.iter().map(|&p| (p, POND_RADIUS)));
        v.extend(g.traps.iter().map(|&p| (p, TRAP_RADIUS)));
        v
    }

    fn assert_placement_rules(g: &Garden) {
        let t = things(g);
        assert_eq!(g.flowers.len(), FLOWER_COUNT);
        for (i, &(p, r)) in t.iter().enumerate() {
            let m = r + PLACEMENT_MARGIN;
            assert!((m..=WORLD_WIDTH - m).contains(&p.x) && (m..=WORLD_HEIGHT - m).contains(&p.y));
            assert!(p.distance(HIVE) >= MIN_TRIP);
            assert!(
                p.distance(HIVE) > r + BEE_RADIUS,
                "a bee at the hive would touch {p}"
            );
            for &(q, s) in &t[i + 1..] {
                assert!(p.distance(q) > r + s, "{p} and {q} overlap");
            }
        }
    }

    #[test]
    fn placement_follows_the_rules() {
        for seed in 0..200 {
            let mut g = Garden::new(48, seed);
            assert_placement_rules(&g);
            g.reset(16);
            assert_placement_rules(&g);
            assert_eq!(g.bees.len(), 16);
        }
    }

    #[test]
    fn bees_start_fresh_at_the_hive() {
        let g = Garden::new(48, 5);
        assert_eq!(g.bees.len(), 48);
        for b in &g.bees {
            assert_eq!(b.pos, HIVE);
            assert!(!b.carrying);
            assert_eq!((b.ticks_since_drink, b.trap_cooldown, b.score), (0, 0, 0));
            assert_eq!(
                (
                    b.pickups,
                    b.deliveries,
                    b.scoring_drinks,
                    b.trap_touches,
                    b.dry_ticks
                ),
                (0, 0, 0, 0, 0)
            );
        }
        assert!(g.bees.iter().any(|b| b.heading != g.bees[0].heading));
    }

    #[test]
    fn same_seed_same_garden() {
        let (mut a, mut b) = (Garden::new(48, 7), Garden::new(48, 7));
        assert_eq!(
            (&a.bees, &a.flowers, a.ponds, a.traps),
            (&b.bees, &b.flowers, b.ponds, b.traps)
        );
        assert_ne!(a.flowers, Garden::new(48, 8).flowers);
        // A reset carries the random stream on: same again in both, and not the first layout.
        let first = a.flowers.clone();
        a.reset(48);
        b.reset(48);
        assert_eq!(
            (&a.bees, &a.flowers, a.ponds, a.traps),
            (&b.bees, &b.flowers, b.ponds, b.traps)
        );
        assert_ne!(a.flowers, first);
    }

    #[test]
    fn thirst_gauge_falls_on_exact_ticks() {
        let mut b = Garden::new(1, 1).bees.remove(0);
        let t = THIRST_TICKS;
        for (ticks, gauge, dry) in [
            (0, 1.0, false),
            (t / 2, 0.5, false),
            (t - 1, 1.0 / t as f32, false),
            (t, 0.0, true),
            (t * 7, 0.0, true),
        ] {
            b.ticks_since_drink = ticks;
            assert!((b.thirst() - gauge).abs() < 1e-6);
            assert_eq!(b.is_dry(), dry);
        }
    }

    use std::f32::consts::{FRAC_PI_2, TAU};

    fn tick(g: &mut Garden) {
        g.drain();
        let still = vec![[0.0; CONTROL_COUNT]; g.bees.len()];
        g.advance(&still);
    }

    /// A garden with `bees` bees, no flowers, and ponds and traps out of everyone's way.
    fn bare(bees: usize) -> Garden {
        let mut g = Garden::new(bees, 1);
        g.flowers.clear();
        g.ponds = [Vec2::new(900.0, 500.0); 2];
        g.traps = [Vec2::new(900.0, 60.0); 2];
        g
    }

    #[test]
    fn nectar_is_picked_up_once_and_delivered() {
        let mut g = Garden::new(1, 1);
        let first = g.flowers[0];
        g.bees[0].pos = first;
        tick(&mut g);
        assert!(g.bees[0].carrying);
        assert_eq!((g.bees[0].score, g.bees[0].pickups), (PICKUP_POINTS, 1));
        assert_ne!(g.flowers[0], first);
        assert_placement_rules(&g);

        let second = g.flowers[1];
        g.bees[0].pos = second;
        tick(&mut g);
        assert_eq!(g.bees[0].score, PICKUP_POINTS);
        assert_eq!(g.flowers[1], second);

        g.bees[0].pos = HIVE;
        tick(&mut g);
        assert!(!g.bees[0].carrying);
        assert_eq!(
            (g.bees[0].score, g.bees[0].deliveries),
            (PICKUP_POINTS + DELIVERY_POINTS, 1)
        );
        tick(&mut g);
        assert_eq!(g.bees[0].score, PICKUP_POINTS + DELIVERY_POINTS);
    }

    #[test]
    fn touching_is_centre_distance_up_to_the_sum_of_radii() {
        for trap in 0..2 {
            let mut g = bare(2);
            g.traps[trap] = Vec2::new(0.0, 100.0);
            let reach = TRAP_RADIUS + BEE_RADIUS;
            g.bees[0].pos = Vec2::new(reach, 100.0);
            g.bees[1].pos = Vec2::new(reach + 0.5, 100.0);
            tick(&mut g);
            assert_eq!((g.bees[0].score, g.bees[1].score), (-TRAP_POINTS, 0));
        }
    }

    #[test]
    fn trap_charges_each_bee_once_per_cooldown_and_takes_the_load() {
        let mut g = bare(2);
        let trap = g.traps[0]; // both traps are there
        let away = g.bees[1].pos; // the hive, far from the traps
        g.bees[0].pos = trap;
        g.bees[0].carrying = true;
        tick(&mut g); // tick 1: bee 0 is charged
        assert_eq!(
            (g.bees[0].score, g.bees[0].trap_touches, g.bees[0].carrying),
            (-TRAP_POINTS, 1, false)
        );

        // During its cooldown bee 0 keeps a new load; bee 1 arrives and is charged on its own.
        g.bees[0].carrying = true;
        g.bees[1].pos = trap;
        tick(&mut g); // tick 2: bee 1 is charged
        assert_eq!((g.bees[0].score, g.bees[0].carrying), (-TRAP_POINTS, true));
        assert_eq!((g.bees[1].score, g.bees[1].trap_touches), (-TRAP_POINTS, 1));

        // Bee 1 leaves. Its cooldown keeps counting while it is away.
        g.bees[1].pos = away;
        for _ in 0..TRAP_COOLDOWN - 2 {
            tick(&mut g);
        }
        assert_eq!((g.bees[0].score, g.bees[0].carrying), (-TRAP_POINTS, true));
        tick(&mut g); // bee 0's cooldown ends: charged again, load lost
        assert_eq!(
            (g.bees[0].score, g.bees[0].trap_touches, g.bees[0].carrying),
            (-2 * TRAP_POINTS, 2, false)
        );
        g.bees[1].pos = trap;
        tick(&mut g); // bee 1 is back on the tick its own cooldown ends; bee 0 is immune again
        assert_eq!(
            (g.bees[1].score, g.bees[1].trap_touches),
            (-2 * TRAP_POINTS, 2)
        );
        assert_eq!(g.bees[0].score, -2 * TRAP_POINTS);
        assert!(g.bees[0].score < 0);
    }

    #[test]
    fn either_trap_charges_and_both_at_once_charge_once() {
        let mut g = bare(3);
        g.traps = [Vec2::new(200.0, 400.0), Vec2::new(700.0, 400.0)];
        g.bees[0].pos = g.traps[0];
        g.bees[1].pos = g.traps[1];
        tick(&mut g);
        for b in &g.bees[..2] {
            assert_eq!((b.score, b.trap_touches), (-TRAP_POINTS, 1));
        }
        assert_eq!(g.bees[2].score, 0); // at the hive
        // The cooldown is shared: the other trap does not charge bee 0 during it.
        g.bees[0].pos = g.traps[1];
        tick(&mut g);
        assert_eq!((g.bees[0].score, g.bees[0].trap_touches), (-TRAP_POINTS, 1));

        let mut g = bare(1);
        let at = Vec2::new(300.0, 300.0);
        let reach = TRAP_RADIUS + BEE_RADIUS;
        g.traps = [at - Vec2::X * reach * 0.5, at + Vec2::X * reach * 0.5];
        g.bees[0].pos = at;
        g.bees[0].carrying = true;
        assert!(g.traps.iter().all(|&t| t.distance(at) <= reach)); // touching both
        tick(&mut g);
        assert_eq!(
            (g.bees[0].score, g.bees[0].trap_touches, g.bees[0].carrying),
            (-TRAP_POINTS, 1, false)
        );
    }

    #[test]
    fn the_trap_is_resolved_before_the_flower() {
        let mut g = bare(1);
        g.traps[0] = Vec2::new(300.0, 300.0); // the other trap stays out of the way
        g.flowers = vec![g.traps[0] + Vec2::X * (TRAP_RADIUS + BEE_RADIUS)];
        g.bees[0].pos = g.flowers[0] - Vec2::X * BEE_RADIUS; // touching both
        tick(&mut g);
        assert_eq!(
            (g.bees[0].score, g.bees[0].carrying),
            (PICKUP_POINTS - TRAP_POINTS, true)
        );
    }

    #[test]
    fn drinking_scores_only_strictly_below_half() {
        let mut g = Garden::new(1, 1);
        g.bees[0].pos = g.ponds[0];
        g.bees[0].ticks_since_drink = 10; // nearly full: still refilled, no point
        tick(&mut g);
        assert_eq!((g.bees[0].score, g.bees[0].ticks_since_drink), (0, 0));
        g.bees[0].ticks_since_drink = THIRST_TICKS / 2 - 1; // drains to exactly one half
        tick(&mut g);
        assert_eq!(
            (
                g.bees[0].score,
                g.bees[0].scoring_drinks,
                g.bees[0].ticks_since_drink
            ),
            (0, 0, 0)
        );
        g.bees[0].ticks_since_drink = THIRST_TICKS / 2; // drains to just below one half
        tick(&mut g);
        assert_eq!(
            (
                g.bees[0].score,
                g.bees[0].scoring_drinks,
                g.bees[0].ticks_since_drink
            ),
            (DRINK_POINTS, 1, 0)
        );
    }

    #[test]
    fn a_bee_sitting_in_a_pond_earns_nothing() {
        let mut g = Garden::new(1, 1);
        g.bees[0].pos = g.ponds[1];
        for _ in 0..ROUND_TICKS {
            tick(&mut g);
        }
        assert_eq!(
            (
                g.bees[0].score,
                g.bees[0].dry_ticks,
                g.bees[0].ticks_since_drink
            ),
            (0, 0, 0)
        );
    }

    #[test]
    fn a_bee_is_slowed_only_while_dry() {
        let mut g = bare(1);
        let pond = Vec2::new(500.0, 300.0);
        g.ponds = [pond; 2];
        let dry_step = TOP_SPEED * DRY_SPEED;
        // Facing the pond, one full step and most of a dry step short of touching it.
        let start = pond - Vec2::X * (POND_RADIUS + BEE_RADIUS + TOP_SPEED + dry_step * 0.8);
        g.bees[0] = Bee {
            pos: start,
            heading: FRAC_PI_2,
            ticks_since_drink: THIRST_TICKS - 2,
            ..g.bees[0].clone()
        };
        let step = |g: &mut Garden| {
            let x = g.bees[0].pos.x;
            g.drain();
            g.advance(&[[1.0, 0.0, 0.0]]);
            g.bees[0].pos.x - x
        };
        assert!(near(step(&mut g), TOP_SPEED)); // one tick short of dry: full speed
        assert_eq!(g.bees[0].dry_ticks, 0);
        assert!(near(step(&mut g), dry_step)); // dry when it moves, and that move reaches the pond
        assert_eq!(
            (
                g.bees[0].dry_ticks,
                g.bees[0].ticks_since_drink,
                g.bees[0].score
            ),
            (1, 0, DRINK_POINTS)
        );
        assert!(near(step(&mut g), TOP_SPEED)); // refilled: full speed at once
        assert_eq!(g.bees[0].dry_ticks, 1);
    }

    #[test]
    fn controls_are_clamped_and_nan_is_zero() {
        let mut g = bare(1);
        let start = Vec2::new(100.0, 100.0);
        let mut moved = |controls: [f32; 3]| {
            g.bees[0].pos = start;
            g.bees[0].heading = 0.0;
            g.advance(&[controls]);
            (g.bees[0].pos - start, g.bees[0].heading)
        };
        let close = |a: Vec2, b: Vec2| (a - b).length() < 1e-4;
        assert!(close(moved([9.0, 0.0, 0.0]).0, Vec2::Y * TOP_SPEED));
        assert!(close(moved([-1.0, 0.0, 0.0]).0, -Vec2::Y * TOP_SPEED));
        assert!(close(moved([0.0, 0.0, 1.0]).0, Vec2::X * TOP_SPEED));
        assert!(close(
            moved([1.0, 0.0, 1.0]).0,
            Vec2::ONE.normalize() * TOP_SPEED
        ));
        // Each control is clamped on its own, before the speed cap.
        assert!(close(
            moved([9.0, 0.0, 0.5]).0,
            Vec2::new(0.5, 1.0).normalize() * TOP_SPEED
        ));
        assert!(close(
            moved([0.5, 0.0, -9.0]).0,
            Vec2::new(-1.0, 0.5).normalize() * TOP_SPEED
        ));
        // Below the cap, controls are proportional.
        assert!(close(moved([0.5, 0.0, 0.0]).0, Vec2::Y * TOP_SPEED * 0.5));
        assert!(close(
            moved([0.3, 0.0, -0.4]).0,
            Vec2::new(-0.4, 0.3) * TOP_SPEED
        ));
        assert!((moved([0.0, 0.5, 0.0]).1 - TURN_RATE * 0.5).abs() < 1e-6);
        assert_eq!(moved([0.0, 0.0, 1.0]).1, 0.0);
        assert!((moved([0.0, 1.0, 0.0]).1 - TURN_RATE).abs() < 1e-6);
        // A left turn, whether or not the heading is kept within one full turn.
        assert!((moved([0.0, -7.0, 0.0]).1.rem_euclid(TAU) - (TAU - TURN_RATE)).abs() < 1e-5);
        // The bee turns first and moves along its new heading.
        assert!(close(
            moved([1.0, 1.0, 0.0]).0,
            Vec2::new(TURN_RATE.sin(), TURN_RATE.cos()) * TOP_SPEED
        ));
        let (delta, heading) = moved([f32::NAN, f32::NAN, f32::NAN]);
        assert_eq!((delta, heading), (Vec2::ZERO, 0.0));
    }

    #[test]
    fn walls_stop_a_bee_and_let_it_slide() {
        let mut g = bare(1);
        g.bees[0].pos = Vec2::new(BEE_RADIUS + TOP_SPEED, 100.0);
        g.bees[0].heading = 3.0 * FRAC_PI_2; // facing -x; its right is +y
        for _ in 0..5 {
            g.advance(&[[1.0, 0.0, 1.0]]);
        }
        assert_eq!(g.bees[0].pos.x, BEE_RADIUS);
        assert!(g.bees[0].pos.y > 100.0 + TOP_SPEED);
    }

    #[test]
    fn a_flower_goes_to_the_nearest_bee_after_everyone_has_moved() {
        // Bee 0 starts nearer but flies away; bee 1 starts farther and ends nearer.
        let mut g = bare(2);
        let f = Vec2::new(300.0, 300.0);
        g.flowers = vec![f];
        g.bees[0] = Bee {
            pos: f + Vec2::X * TOP_SPEED * 0.1,
            heading: FRAC_PI_2,
            ..g.bees[0].clone()
        };
        g.bees[1] = Bee {
            pos: f - Vec2::X * TOP_SPEED * 1.5,
            heading: FRAC_PI_2,
            ..g.bees[1].clone()
        };
        g.drain();
        g.advance(&[[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]);
        assert_eq!((g.bees[0].carrying, g.bees[1].carrying), (false, true));

        // A tie goes to the lowest index.
        let mut g = bare(2);
        g.flowers = vec![f];
        g.bees[0].pos = f;
        g.bees[1].pos = f;
        tick(&mut g);
        assert_eq!((g.bees[0].carrying, g.bees[1].carrying), (true, false));
    }

    #[test]
    fn flowers_are_handled_in_slot_order() {
        // One bee touches two flowers and is nearer to the second: it still takes the first.
        let mut g = bare(1);
        let bee = Vec2::new(300.0, 300.0);
        let reach = FLOWER_RADIUS + BEE_RADIUS;
        let (a, b) = (bee - Vec2::X * reach * 0.9, bee + Vec2::X * reach * 0.8);
        g.flowers = vec![a, b];
        g.bees[0].pos = bee;
        tick(&mut g);
        assert_eq!((g.bees[0].pickups, g.bees[0].score), (1, PICKUP_POINTS));
        assert_ne!(g.flowers[0], a);
        assert_eq!(g.flowers[1], b);
    }

    #[test]
    fn a_new_flower_is_never_under_a_bee() {
        let mut g = Garden::new(48, 1);
        for (i, b) in g.bees.iter_mut().enumerate() {
            b.pos = Vec2::new(100.0 + 100.0 * (i % 8) as f32, 60.0 + 80.0 * (i / 8) as f32);
        }
        for _ in 0..2_000 {
            let p = g.place_flower();
            assert!(
                g.bees
                    .iter()
                    .all(|b| b.pos.distance(p) > FLOWER_RADIUS + BEE_RADIUS)
            );
        }
    }

    /// One bee at `pos` facing +y, no flowers, ponds and traps far behind it and out of sight.
    fn lone_bee(pos: Vec2) -> Garden {
        let mut g = Garden::new(1, 1);
        g.flowers.clear();
        g.ponds = [pos - Vec2::Y * 2_000.0; 2];
        g.traps = [pos - Vec2::Y * 2_000.0; 2];
        g.bees[0].pos = pos;
        g.bees[0].heading = 0.0;
        g
    }

    /// The point `dist` away from `from`, `degrees` clockwise from straight ahead (+y).
    fn toward(from: Vec2, degrees: f32, dist: f32) -> Vec2 {
        let r = degrees.to_radians();
        from + Vec2::new(r.sin(), r.cos()) * dist
    }

    const AT: Vec2 = Vec2::new(300.0, 250.0);
    /// A bearing only the right eye covers; its negative is one only the left eye covers.
    const SIDE: f32 = (EYE_INNER_DEG + EYE_OUTER_DEG) / 2.0;

    /// The centre distance at which a thing of touch radius `radius` has closeness `1 - share`.
    fn at_gap(radius: f32, share: f32) -> f32 {
        BEE_RADIUS + radius + EYE_RANGE * share
    }

    fn flower_eyes(flower: Vec2) -> (f32, f32) {
        let mut g = lone_bee(AT);
        g.flowers = vec![flower];
        let s = g.senses(0);
        (s[0], s[3])
    }

    #[test]
    fn eyes_see_flowers_by_side_and_load() {
        let d = |share: f32| at_gap(FLOWER_RADIUS, share);
        let ahead = flower_eyes(AT + Vec2::Y * d(0.5));
        assert!(near(ahead.0, 0.5) && near(ahead.1, 0.5));
        let left = flower_eyes(toward(AT, -SIDE, d(0.25)));
        assert!(near(left.0, 0.75) && left.1 == 0.0);
        let right = flower_eyes(toward(AT, SIDE, d(0.25)));
        assert!(right.0 == 0.0 && near(right.1, 0.75));
        assert_eq!(flower_eyes(AT - Vec2::Y * d(0.25)), (0.0, 0.0)); // behind
        assert!(flower_eyes(AT + Vec2::Y * d(0.2)).0 > flower_eyes(AT + Vec2::Y * d(0.4)).0);
        assert_eq!(flower_eyes(AT), (1.0, 1.0)); // sitting on it

        let mut g = lone_bee(AT);
        g.flowers = vec![AT + Vec2::Y * d(0.25)];
        g.bees[0].carrying = true;
        assert_eq!((g.senses(0)[0], g.senses(0)[3]), (0.0, 0.0));
    }

    #[test]
    fn eye_wedges_and_range_have_exact_edges() {
        let seen = |degrees: f32| {
            let (l, r) = flower_eyes(toward(AT, degrees, at_gap(FLOWER_RADIUS, 0.25)));
            (l > 0.0, r > 0.0)
        };
        assert_eq!(seen(EYE_INNER_DEG - 1.0), (true, true)); // the overlap across the nose
        assert_eq!(seen(-(EYE_INNER_DEG - 1.0)), (true, true));
        assert_eq!(seen(EYE_INNER_DEG + 1.0), (false, true));
        assert_eq!(seen(-(EYE_INNER_DEG + 1.0)), (true, false));
        assert_eq!(seen(EYE_OUTER_DEG - 1.0), (false, true));
        assert_eq!(seen(-(EYE_OUTER_DEG - 1.0)), (true, false));
        assert_eq!(seen(EYE_OUTER_DEG + 1.0), (false, false));
        assert_eq!(seen(-(EYE_OUTER_DEG + 1.0)), (false, false));

        // In range by the gap between the two circles, not by centre distance.
        let touch = BEE_RADIUS + FLOWER_RADIUS;
        assert!(flower_eyes(AT + Vec2::Y * (touch + EYE_RANGE - 1.0)).0 > 0.0);
        assert_eq!(
            flower_eyes(AT + Vec2::Y * (touch + EYE_RANGE + 1.0)),
            (0.0, 0.0)
        );
    }

    #[test]
    fn eyes_pick_the_nearest_flower_on_each_side() {
        let mut g = lone_bee(AT);
        let d = |share: f32| at_gap(FLOWER_RADIUS, share);
        g.flowers = vec![
            toward(AT, -SIDE, d(0.6)),
            toward(AT, -SIDE, d(0.2)),
            toward(AT, SIDE, d(0.35)),
        ];
        let s = g.senses(0);
        assert!(near(s[0], 0.8) && near(s[3], 0.65));
    }

    #[test]
    fn the_trap_is_seen_like_a_flower_even_while_carrying() {
        for trap in 0..2 {
            let mut g = lone_bee(AT);
            g.traps[trap] = toward(AT, SIDE, at_gap(TRAP_RADIUS, 0.25));
            g.bees[0].carrying = true;
            let s = g.senses(0);
            assert!(s[2] == 0.0 && near(s[5], 0.75));
        }
    }

    #[test]
    fn each_eye_reports_its_nearest_trap() {
        let mut g = lone_bee(AT);
        let d = |share: f32| at_gap(TRAP_RADIUS, share);
        let (left, right) = (toward(AT, -SIDE, d(0.6)), toward(AT, SIDE, d(0.3)));
        for traps in [[left, right], [right, left]] {
            g.traps = traps;
            let s = g.senses(0);
            assert!(near(s[2], 0.4) && near(s[5], 0.7), "{} and {}", s[2], s[5]);
        }
        // Both in the left eye: it reports the nearer one, whichever slot it is in.
        let nearer = toward(AT, -SIDE, d(0.2));
        for traps in [[left, nearer], [nearer, left]] {
            g.traps = traps;
            let s = g.senses(0);
            assert!(near(s[2], 0.8) && s[5] == 0.0, "{} and {}", s[2], s[5]);
        }
    }

    #[test]
    fn ponds_are_noticed_only_below_half_thirst_at_any_distance() {
        let mut g = lone_bee(AT);
        // One pond in each eye, both farther than a flower could be seen.
        let gap = EYE_RANGE + 50.0;
        let far = BEE_RADIUS + POND_RADIUS + gap;
        g.ponds = [toward(AT, -SIDE, far), toward(AT, SIDE, far)];
        let full = 1.0 - gap / WORLD_WIDTH.hypot(WORLD_HEIGHT);
        let t = THIRST_TICKS;
        for (ticks, want) in [
            (0, 0.0),
            (t / 2, 0.0),
            (t * 3 / 4, full * 0.5),
            (t, full),
            (t * 3, full),
        ] {
            g.bees[0].ticks_since_drink = ticks;
            let s = g.senses(0);
            assert!(
                near(s[1], want) && near(s[4], want),
                "{ticks} ticks: {} and {} vs {want}",
                s[1],
                s[4]
            );
        }
        g.bees[0].ticks_since_drink = t / 2 + 1;
        assert!(g.senses(0)[1] > 0.0 && g.senses(0)[4] > 0.0);

        // With only a left pond, the right eye reports nothing.
        g.ponds = [toward(AT, -SIDE, far); 2];
        g.bees[0].ticks_since_drink = t;
        assert!(near(g.senses(0)[1], full) && g.senses(0)[4] == 0.0);
    }

    #[test]
    fn homing_switches_on_with_a_load() {
        let mut g = lone_bee(HIVE - Vec2::Y * 170.0); // hive straight ahead
        assert_eq!(
            (g.senses(0)[6], g.senses(0)[7], g.senses(0)[9]),
            (0.0, 0.0, 0.0)
        );
        g.bees[0].carrying = true;
        let s = g.senses(0);
        assert!(near(s[6], 0.0) && near(s[7], 1.0) && s[9] == 1.0);
        g.bees[0].heading = FRAC_PI_2; // facing +x: the hive is to the left
        let s = g.senses(0);
        assert!(near(s[6], -1.0) && near(s[7], 0.0));
        g.bees[0].pos = HIVE;
        assert_eq!((g.senses(0)[6], g.senses(0)[7]), (0.0, 0.0));
    }

    #[test]
    fn distance_thirst_and_constant() {
        let mut g = lone_bee(HIVE);
        assert_eq!(
            (g.senses(0)[8], g.senses(0)[10], g.senses(0)[11]),
            (0.0, 1.0, 1.0)
        );
        g.bees[0].pos = Vec2::ZERO;
        g.bees[0].ticks_since_drink = THIRST_TICKS / 4;
        assert!(near(g.senses(0)[8], 1.0) && near(g.senses(0)[10], 0.75));
    }

    #[test]
    fn the_garden_is_the_bee_world() {
        assert_eq!(
            (
                Garden::NAME,
                Garden::ACTORS,
                Garden::SENSES,
                Garden::CONTROLS
            ),
            ("bees", 48, SENSE_COUNT, CONTROL_COUNT)
        );
        assert_eq!(
            (Garden::TALLY, Garden::TALLY_COLUMN),
            ("Delivered", "loads")
        );
        assert_eq!(Garden::ACTOR_RADIUS, BEE_RADIUS);
        let mut garden = <Garden as World>::new(4, 1);
        garden.bees[2].score = 60;
        garden.bees[2].deliveries = 1;
        garden.bees[2].pos = Vec2::new(10.0, 20.0);
        assert_eq!(
            (
                World::score(&garden, 2),
                garden.tally_of(2),
                World::position(&garden, 2)
            ),
            (60, 1, Vec2::new(10.0, 20.0))
        );
        // `begin_tick` is the drain: thirst goes up by one tick.
        garden.begin_tick();
        assert_eq!(garden.bees[0].ticks_since_drink, 1);
    }

    #[test]
    fn senses_stay_in_range_and_finite() {
        for seed in 0..50 {
            let mut g = Garden::new(48, seed);
            for t in 0..200_u32 {
                g.drain();
                let controls: Vec<_> = (0..48_u32)
                    .map(|i| {
                        [
                            1.0,
                            ((t + i * 7) % 5) as f32 / 2.0 - 1.0,
                            ((t + i * 3) % 3) as f32 - 1.0,
                        ]
                    })
                    .collect();
                g.advance(&controls);
                g.bees[0].pos = g.flowers[0];
                g.bees[1].pos = g.ponds[0];
                g.bees[2].pos = g.traps[0];
                g.bees[4].pos = g.traps[1];
                g.bees[3].ticks_since_drink = THIRST_TICKS * 2;
                for b in 0..48 {
                    assert!(
                        g.senses(b)
                            .iter()
                            .all(|v| v.is_finite() && (-1.0..=1.0).contains(v))
                    );
                }
            }
        }
    }
}
