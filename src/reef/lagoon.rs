use std::f32::consts::TAU;
use std::ops::RangeInclusive;

use bevy::math::{Vec2, ops};
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use crate::world::{Eyes, Side, WORLD_SIZE, World};

pub const PREY_RADIUS: f32 = 5.0;
pub const HUNTER_RADIUS: f32 = 9.0;
pub const FOOD_RADIUS: f32 = 5.0;
pub const SHELTER_RADIUS: f32 = 40.0;
pub const PREY_SPEED: f32 = 2.0; // units per tick
pub const HUNTER_SPEED: f32 = 2.4;
pub const PREY_TURN: f32 = 0.15; // radians per tick at full turn
pub const HUNTER_TURN: f32 = 0.04;
pub const SHELTER_COUNT: usize = 6;
/// The plankton clumps on the default board with the default prey: never fewer.
pub const CLUMP_COUNT: usize = 8;
pub const CLUMP_PIECES: usize = 6;
pub const CLUMP_RADIUS: f32 = 40.0;
pub const HUNTER_START_CLEARANCE: f32 = 60.0;
pub const MEAL_POINTS: i32 = 10;
pub const CATCH_POINTS: i32 = 80;
pub const HUNGER_POINTS: i32 = 10;
pub const HUNT_POINTS: i32 = 10;
pub const HUNGER_TICKS: u32 = 600;
pub const DIGEST_TICKS: u32 = 90;
pub const PREY_EYE_DEG: (f32, f32) = (10.0, 170.0); // inner, outer
pub const HUNTER_EYE_DEG: (f32, f32) = (10.0, 60.0);
pub const FOOD_RANGE: f32 = 240.0;
pub const DANGER_RANGE: f32 = 100.0;
pub const SHELTER_RANGE: f32 = 250.0;
pub const HUNT_RANGE: f32 = 300.0;
pub const PREY_SENSES: usize = 8;
pub const HUNTER_SENSES: usize = 3;
pub const CONTROL_COUNT: usize = 2; // [thrust, turn]

const SHELTER_WALL: f32 = SHELTER_RADIUS + 2.0 * HUNTER_RADIUS; // centre to wall
const SHELTER_SPACING: f32 = (3.0 * SHELTER_RADIUS).max(2.0 * (SHELTER_RADIUS + HUNTER_RADIUS));
const CLUMP_WALL: f32 = CLUMP_RADIUS + FOOD_RADIUS;
const CLUMP_KEEP_OUT: f32 = SHELTER_RADIUS + CLUMP_RADIUS + PREY_RADIUS + FOOD_RADIUS; // strictly farther
const HUNTER_KEEP_OUT: f32 = SHELTER_RADIUS + HUNTER_RADIUS + HUNTER_START_CLEARANCE;
/// The fish a side may start with: the engine evolves no population of fewer than 2, and the
/// drawing gives at most this many fish of a side each its own depth.
pub const FISH_PER_SIDE: RangeInclusive<usize> = 2..=200;
/// The shortest and longest side a board may have. The drawing's widest patch of water fits
/// in the shortest; the longest keeps the drawing's water, which grows with the board, small.
pub const BOARD_SIDES: (f32, f32) = (400.0, 4000.0);
/// True when the discs that placed shelters forbid (`keep_out` around each) can never cover
/// the band in which a centre kept `margin` from every wall of a `size` board may fall, so
/// a spot always exists.
const fn room(size: Vec2, margin: f32, keep_out: f32) -> bool {
    2.0 * margin < size.x
        && 2.0 * margin < size.y
        && SHELTER_COUNT as f32 * 3.2 * keep_out * keep_out
            < (size.x - 2.0 * margin) * (size.y - 2.0 * margin)
}
/// True when shelters, clumps and hunters can always be placed on a `size` board.
const fn fits(size: Vec2) -> bool {
    room(size, SHELTER_WALL, SHELTER_SPACING)
        && room(size, CLUMP_WALL, CLUMP_KEEP_OUT)
        && room(size, HUNTER_RADIUS, HUNTER_KEEP_OUT)
}
const _: () = assert!(fits(WORLD_SIZE));
const _: () = assert!(
    PREY_RADIUS > 0.0
        && HUNTER_RADIUS > 0.0
        && FOOD_RADIUS > 0.0
        && SHELTER_RADIUS > 0.0
        && CLUMP_RADIUS > 0.0
        && HUNTER_START_CLEARANCE >= 0.0
);
const _: () = assert!(SHELTER_WALL >= PREY_RADIUS); // prey start and come back on shelter centres
const _: () =
    assert!(DIGEST_TICKS >= 1 && HUNGER_TICKS >= 1 && CLUMP_PIECES >= 1 && SHELTER_COUNT >= 1);

#[derive(Debug, Clone, PartialEq)]
pub struct Prey {
    pub pos: Vec2,
    pub heading: f32,
    pub score: i32,
    pub meals: u32,
    /// Ticks since the last meal, catch or hunger charge.
    pub hunger: u32,
    #[allow(dead_code)] // read only by the checks
    pub caught: u32,
    /// Ticks this prey ended sheltered.
    #[allow(dead_code)] // read only by the checks
    pub sheltered_ticks: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hunter {
    pub pos: Vec2,
    pub heading: f32,
    pub score: i32,
    pub catches: u32,
    /// Ticks left before it can catch again.
    pub digesting: u32,
}

pub struct Lagoon {
    pub prey: Vec<Prey>,
    pub hunters: Vec<Hunter>,
    pub shelters: Vec<Vec2>,
    pub clumps: Vec<Vec<Vec2>>, // the pieces left in each clump
    size: Vec2,
    rng: StdRng,
}

/// A fish's senses: 8 values for a prey, 3 for a hunter.
pub struct Senses {
    values: [f32; PREY_SENSES],
    len: usize,
}

impl AsRef<[f32]> for Senses {
    fn as_ref(&self) -> &[f32] {
        &self.values[..self.len]
    }
}

impl Lagoon {
    /// Why the reef cannot be played on a `size` board.
    pub fn check_size(size: Vec2) -> Result<(), String> {
        let (shortest, longest) = BOARD_SIDES;
        if size.min_element() < shortest || size.max_element() > longest {
            Err(format!(
                "Each side of the reef's board must be between {shortest} and {longest}, not {}x{}.",
                size.x, size.y
            ))
        } else if !fits(size) {
            Err(format!(
                "A {}x{} board is too small for the reef's {SHELTER_COUNT} shelters.",
                size.x, size.y
            ))
        } else {
            Ok(())
        }
    }

    /// True when `at` is no farther from a shelter's centre than the shelter's radius.
    pub fn is_sheltered(&self, at: Vec2) -> bool {
        self.shelters
            .iter()
            .any(|&s| at.distance(s) <= SHELTER_RADIUS)
    }

    /// `[food L, hunter L, shelter L, food R, hunter R, shelter R, hiding, 1.0]`.
    pub fn prey_senses(&self, prey: usize) -> [f32; PREY_SENSES] {
        let p = &self.prey[prey];
        let eyes = Eyes {
            pos: p.pos,
            heading: p.heading,
            radius: PREY_RADIUS,
            inner_deg: PREY_EYE_DEG.0,
            outer_deg: PREY_EYE_DEG.1,
        };
        let food = eyes.nearest(
            self.clumps.iter().flatten().copied(),
            FOOD_RADIUS,
            FOOD_RANGE,
        );
        let hunters = eyes.nearest(
            self.hunters.iter().map(|h| h.pos),
            HUNTER_RADIUS,
            DANGER_RANGE,
        );
        let danger = hunters[0].max(hunters[1]);
        let shelters = eyes
            .nearest(self.shelters.iter().copied(), SHELTER_RADIUS, SHELTER_RANGE)
            .map(|c| c * danger);
        let hiding = if self.is_sheltered(p.pos) {
            danger
        } else {
            0.0
        };
        [
            food[0],
            hunters[0],
            shelters[0],
            food[1],
            hunters[1],
            shelters[1],
            hiding,
            1.0,
        ]
    }

    /// `[prey L, prey R, 1.0]`: only prey that are not sheltered are seen.
    pub fn hunter_senses(&self, hunter: usize) -> [f32; HUNTER_SENSES] {
        let h = &self.hunters[hunter];
        let eyes = Eyes {
            pos: h.pos,
            heading: h.heading,
            radius: HUNTER_RADIUS,
            inner_deg: HUNTER_EYE_DEG.0,
            outer_deg: HUNTER_EYE_DEG.1,
        };
        let open = self
            .prey
            .iter()
            .map(|p| p.pos)
            .filter(|&p| !self.is_sheltered(p));
        let [left, right] = eyes.nearest(open, PREY_RADIUS, HUNT_RANGE);
        [left, right, 1.0]
    }

    /// Tick step 4: catches, nearest pair first; each caught prey goes to a random shelter.
    fn catch(&mut self) {
        let reach = PREY_RADIUS + HUNTER_RADIUS;
        let mut pairs = Vec::new();
        for (h, hunter) in self.hunters.iter().enumerate() {
            if hunter.digesting > 0 {
                continue;
            }
            for (p, prey) in self.prey.iter().enumerate() {
                let dist = hunter.pos.distance(prey.pos);
                if dist <= reach && !self.is_sheltered(prey.pos) {
                    pairs.push((dist, h, p));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut caught = vec![false; self.prey.len()];
        for (_, h, p) in pairs {
            // A hunter in a catch this tick is digesting from it.
            if self.hunters[h].digesting > 0 || caught[p] {
                continue;
            }
            caught[p] = true;
            let hunter = &mut self.hunters[h];
            hunter.score += HUNT_POINTS;
            hunter.catches += 1;
            hunter.digesting = DIGEST_TICKS;
            let shelter = self.shelters[self.rng.random_range(0..self.shelters.len())];
            let prey = &mut self.prey[p];
            prey.score -= CATCH_POINTS;
            prey.caught += 1;
            prey.hunger = 0;
            prey.pos = shelter;
            prey.heading = self.rng.random_range(0.0..TAU);
        }
    }

    /// Tick step 5: each piece goes to the nearest prey touching it.
    fn feed(&mut self) {
        let prey = &mut self.prey;
        for clump in &mut self.clumps {
            clump.retain(|&piece| {
                // `min_by` keeps the first of equals: ties go to the lower number.
                let eater = prey
                    .iter_mut()
                    .filter(|p| p.pos.distance(piece) <= PREY_RADIUS + FOOD_RADIUS)
                    .min_by(|a, b| a.pos.distance(piece).total_cmp(&b.pos.distance(piece)));
                let Some(p) = eater else { return true };
                p.score += MEAL_POINTS;
                p.meals += 1;
                p.hunger = 0;
                false
            });
        }
    }

    /// A full clump in open water: its centre kept from the walls and out of every sheltered
    /// prey's reach, its pieces uniform over its disc.
    fn new_clump(&mut self) -> Vec<Vec2> {
        let shelters = &self.shelters;
        let centre = random_spot(&mut self.rng, self.size, CLUMP_WALL, |p| {
            shelters.iter().all(|&s| p.distance(s) > CLUMP_KEEP_OUT)
        });
        (0..CLUMP_PIECES)
            .map(|_| {
                loop {
                    // Rejection from the square: uniform over the disc, never past its edge.
                    let d = Vec2::new(
                        self.rng.random_range(-CLUMP_RADIUS..=CLUMP_RADIUS),
                        self.rng.random_range(-CLUMP_RADIUS..=CLUMP_RADIUS),
                    );
                    if d.length() <= CLUMP_RADIUS {
                        break centre + d;
                    }
                }
            })
            .collect()
    }
}

/// Turn by `turn` times the full turn, then move by `thrust` times the top speed along the new
/// heading, then stay `radius` inside the walls of a `size` board. A control that is not
/// finite is 0.
fn swim(
    size: Vec2,
    pos: &mut Vec2,
    heading: &mut f32,
    control: [f32; CONTROL_COUNT],
    speed: f32,
    turn: f32,
    radius: f32,
) {
    let [thrust, steer] = control.map(|v| if v.is_finite() { v } else { 0.0 });
    *heading = (*heading + steer.clamp(-1.0, 1.0) * turn).rem_euclid(TAU);
    let step = Vec2::new(ops::sin(*heading), ops::cos(*heading)) * thrust.clamp(0.0, 1.0) * speed;
    let edge = Vec2::splat(radius);
    *pos = (*pos + step).clamp(edge, size - edge);
}

impl World for Lagoon {
    const NAME: &'static str = "reef";
    const SIDES: &'static [Side] = &[
        Side {
            name: "prey",
            actors: 40,
            senses: PREY_SENSES,
            radius: PREY_RADIUS,
            tally: "Plankton eaten",
            tally_column: "meals",
        },
        Side {
            name: "hunters",
            actors: 16,
            senses: HUNTER_SENSES,
            radius: HUNTER_RADIUS,
            tally: "Prey caught",
            tally_column: "catch",
        },
    ];
    const CONTROLS: usize = CONTROL_COUNT;
    type Senses = Senses;
    type Controls = [f32; CONTROL_COUNT];

    fn new(counts: &[usize], size: Vec2, seed: u64) -> Self {
        let mut lagoon = Self {
            prey: Vec::new(),
            hunters: Vec::new(),
            shelters: Vec::new(),
            clumps: Vec::new(),
            size,
            rng: StdRng::seed_from_u64(seed),
        };
        lagoon.reset(counts);
        lagoon
    }

    fn size(&self) -> Vec2 {
        self.size
    }

    fn reset(&mut self, counts: &[usize]) {
        self.shelters.clear();
        for _ in 0..SHELTER_COUNT {
            let shelters = &self.shelters;
            let spot = random_spot(&mut self.rng, self.size, SHELTER_WALL, |p| {
                shelters.iter().all(|&s| p.distance(s) >= SHELTER_SPACING)
            });
            self.shelters.push(spot);
        }
        self.clumps = (0..clump_count(self.size, counts[0]))
            .map(|_| self.new_clump())
            .collect();
        let rng = &mut self.rng;
        self.prey = (0..counts[0])
            .map(|i| Prey {
                pos: self.shelters[i % self.shelters.len()],
                heading: rng.random_range(0.0..TAU),
                score: 0,
                meals: 0,
                hunger: 0,
                caught: 0,
                sheltered_ticks: 0,
            })
            .collect();
        let (shelters, size) = (&self.shelters, self.size);
        self.hunters = (0..counts[1])
            .map(|_| Hunter {
                pos: random_spot(rng, size, HUNTER_RADIUS, |p| {
                    shelters.iter().all(|&s| p.distance(s) >= HUNTER_KEEP_OUT)
                }),
                heading: rng.random_range(0.0..TAU),
                score: 0,
                catches: 0,
                digesting: 0,
            })
            .collect();
    }

    /// Tick step 1: hunger counts up and is charged; digestion counts down.
    fn begin_tick(&mut self) {
        for p in &mut self.prey {
            p.hunger += 1;
            if p.hunger >= HUNGER_TICKS {
                p.score -= HUNGER_POINTS;
                p.hunger = 0;
            }
        }
        for h in &mut self.hunters {
            h.digesting = h.digesting.saturating_sub(1);
        }
    }

    fn senses(&self, actor: usize) -> Senses {
        let mut values = [0.0; PREY_SENSES];
        let len = match actor.checked_sub(self.prey.len()) {
            None => {
                values = self.prey_senses(actor);
                PREY_SENSES
            }
            Some(hunter) => {
                values[..HUNTER_SENSES].copy_from_slice(&self.hunter_senses(hunter));
                HUNTER_SENSES
            }
        };
        Senses { values, len }
    }

    /// Tick steps 3 to 6: moves (prey, then hunters), catches, food, new clumps.
    fn advance(&mut self, controls: &[Self::Controls]) {
        assert_eq!(controls.len(), self.prey.len() + self.hunters.len());
        let (prey_controls, hunter_controls) = controls.split_at(self.prey.len());
        for (p, &c) in self.prey.iter_mut().zip(prey_controls) {
            swim(
                self.size,
                &mut p.pos,
                &mut p.heading,
                c,
                PREY_SPEED,
                PREY_TURN,
                PREY_RADIUS,
            );
        }
        let clear = SHELTER_RADIUS + HUNTER_RADIUS;
        for (h, &c) in self.hunters.iter_mut().zip(hunter_controls) {
            swim(
                self.size,
                &mut h.pos,
                &mut h.heading,
                c,
                HUNTER_SPEED,
                HUNTER_TURN,
                HUNTER_RADIUS,
            );
            // Pushed out of coral along the line from the centre: placement keeps the spot
            // clear of every other shelter and inside the walls.
            for &s in &self.shelters {
                if h.pos.distance(s) < clear {
                    h.pos = s + (h.pos - s).try_normalize().unwrap_or(Vec2::X) * clear;
                }
            }
        }
        self.catch();
        self.feed();
        for i in 0..self.clumps.len() {
            if self.clumps[i].is_empty() {
                self.clumps[i] = self.new_clump();
            }
        }
        for i in 0..self.prey.len() {
            if self.is_sheltered(self.prey[i].pos) {
                self.prey[i].sheltered_ticks += 1;
            }
        }
    }

    fn score(&self, actor: usize) -> i32 {
        match actor.checked_sub(self.prey.len()) {
            None => self.prey[actor].score,
            Some(h) => self.hunters[h].score,
        }
    }

    fn position(&self, actor: usize) -> Vec2 {
        match actor.checked_sub(self.prey.len()) {
            None => self.prey[actor].pos,
            Some(h) => self.hunters[h].pos,
        }
    }

    fn tally_of(&self, actor: usize) -> u32 {
        match actor.checked_sub(self.prey.len()) {
            None => self.prey[actor].meals,
            Some(h) => self.hunters[h].catches,
        }
    }
}

/// How many plankton clumps a `size` board with `prey` prey holds: as many as keep the default
/// board's food per unit of area, or the default prey's food per prey, whichever is more.
// ponytail: every prey looks at every piece each tick, about 1 ms a tick at 4000x4000 with 200
// prey and 200 hunters (0.18 ms on the default reef); skip far clumps if fast-forward on big
// boards gets too slow.
pub fn clump_count(size: Vec2, prey: usize) -> usize {
    let by_area = CLUMP_COUNT as f32 * size.element_product() / WORLD_SIZE.element_product();
    let by_prey = (CLUMP_COUNT * prey) as f32 / Lagoon::SIDES[0].actors as f32;
    (by_area.max(by_prey).round() as usize).max(CLUMP_COUNT)
}

/// Rejection sampling: a uniform spot on a `size` board, at least `margin` from every wall,
/// where `free` holds.
fn random_spot(rng: &mut StdRng, size: Vec2, margin: f32, free: impl Fn(Vec2) -> bool) -> Vec2 {
    loop {
        let p = Vec2::new(
            rng.random_range(margin..=size.x - margin),
            rng.random_range(margin..=size.y - margin),
        );
        if free(p) {
            return p;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::game::{EVOLVE_INTERVAL, Game};
    use crate::world::{ROUND_TICKS, WORLD_HEIGHT, WORLD_WIDTH};

    /// Open water: the middle of the reef, far from the scene's one shelter.
    const OPEN: Vec2 = Vec2::new(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0);

    /// Task 4's shape: one shelter in a corner, no clump; every prey on the shelter's centre,
    /// every hunter parked in the far corner, every fish facing +y and unscored.
    fn scene(prey: usize, hunters: usize) -> Lagoon {
        let mut l = Lagoon::new(&[prey, hunters], WORLD_SIZE, 1);
        l.shelters = vec![Vec2::splat(SHELTER_WALL)];
        l.clumps.clear();
        for p in &mut l.prey {
            (p.pos, p.heading) = (l.shelters[0], 0.0);
        }
        for h in &mut l.hunters {
            h.pos = Vec2::new(WORLD_WIDTH, WORLD_HEIGHT) - HUNTER_RADIUS;
            h.heading = 0.0;
        }
        l
    }

    fn counts() -> [usize; 2] {
        [Lagoon::SIDES[0].actors, Lagoon::SIDES[1].actors]
    }

    fn tick_with(l: &mut Lagoon, controls: &[[f32; CONTROL_COUNT]]) {
        l.begin_tick();
        l.advance(controls);
    }

    fn tick(l: &mut Lagoon) {
        let still = vec![[0.0; CONTROL_COUNT]; l.prey.len() + l.hunters.len()];
        tick_with(l, &still);
    }

    /// Controls that keep every fish swimming and turning, different per fish and per tick.
    fn busy(t: u32, fish: usize) -> Vec<[f32; CONTROL_COUNT]> {
        (0..fish)
            .map(|i| {
                let a = t as f32 * 0.01 + i as f32;
                [a.sin() * 0.6 + 0.6, (a * 1.3).cos()]
            })
            .collect()
    }

    /// A hunter reaching the prey: one unit inside the touch distance.
    const TOUCH: f32 = PREY_RADIUS + HUNTER_RADIUS - 1.0;

    fn assert_food_placed(l: &Lagoon) {
        for piece in l.clumps.iter().flatten() {
            assert!(
                (FOOD_RADIUS..=WORLD_WIDTH - FOOD_RADIUS).contains(&piece.x),
                "{piece}"
            );
            assert!(
                (FOOD_RADIUS..=WORLD_HEIGHT - FOOD_RADIUS).contains(&piece.y),
                "{piece}"
            );
            for &s in &l.shelters {
                assert!(
                    piece.distance(s) > SHELTER_RADIUS + PREY_RADIUS + FOOD_RADIUS,
                    "{piece} is in reach from {s}"
                );
            }
        }
    }

    #[test]
    fn a_meal_scores_and_removes_the_piece() {
        let mut l = scene(1, 0);
        let other = OPEN + Vec2::X * 2.0 * (PREY_RADIUS + FOOD_RADIUS);
        l.clumps = vec![vec![OPEN, other]];
        l.prey[0].pos = OPEN;
        l.prey[0].hunger = 5;
        tick(&mut l);
        let p = &l.prey[0];
        assert_eq!((p.score, p.meals, p.hunger), (MEAL_POINTS, 1, 0));
        assert_eq!(l.clumps, vec![vec![other]]);
    }

    #[test]
    fn the_last_piece_brings_a_new_clump() {
        let mut l = Lagoon::new(&[1, 0], WORLD_SIZE, 3);
        let piece = OPEN;
        l.clumps = vec![vec![piece]];
        l.prey[0].pos = piece;
        tick(&mut l);
        assert_eq!(l.prey[0].meals, 1);
        assert_eq!(l.clumps.len(), 1);
        assert_eq!(l.clumps[0].len(), CLUMP_PIECES);
        assert!(!l.clumps[0].contains(&piece));
        assert_food_placed(&l);
    }

    #[test]
    fn placed_food_is_inside_and_out_of_reach() {
        let mut l = Lagoon::new(&counts(), WORLD_SIZE, 7);
        for _ in 0..1_000_usize.div_ceil(CLUMP_COUNT) {
            l.reset(&counts());
            assert_eq!(l.clumps.len(), CLUMP_COUNT);
            assert!(l.clumps.iter().all(|c| c.len() == CLUMP_PIECES));
            assert_food_placed(&l);
        }
    }

    #[test]
    fn shelters_keep_their_distances() {
        let mut l = Lagoon::new(&counts(), WORLD_SIZE, 2);
        let wall = SHELTER_RADIUS + 2.0 * HUNTER_RADIUS;
        let spacing = (3.0 * SHELTER_RADIUS).max(2.0 * (SHELTER_RADIUS + HUNTER_RADIUS));
        let within = |p: Vec2, m: f32| {
            (m..=WORLD_WIDTH - m).contains(&p.x) && (m..=WORLD_HEIGHT - m).contains(&p.y)
        };
        for _ in 0..200 {
            l.reset(&counts());
            assert_eq!(l.shelters.len(), SHELTER_COUNT);
            for (i, &s) in l.shelters.iter().enumerate() {
                assert!(within(s, wall), "{s}");
                for &t in &l.shelters[i + 1..] {
                    assert!(s.distance(t) >= spacing, "{s} {t}");
                }
            }
            for h in &l.hunters {
                assert!(within(h.pos, HUNTER_RADIUS), "{}", h.pos);
                for &s in &l.shelters {
                    let keep = SHELTER_RADIUS + HUNTER_RADIUS + HUNTER_START_CLEARANCE;
                    assert!(h.pos.distance(s) >= keep);
                }
            }
            for (i, p) in l.prey.iter().enumerate() {
                assert_eq!(p.pos, l.shelters[i % SHELTER_COUNT]);
            }
        }
    }

    #[test]
    fn a_catch_scores_both_ways_and_moves_the_prey() {
        // The full reef (the hunter where it started, clear of coral), then Task 4's shape.
        let mut full = Lagoon::new(&[1, 1], WORLD_SIZE, 4);
        full.prey[0].pos = full.hunters[0].pos;
        let mut small = scene(1, 1);
        small.prey[0].pos = OPEN;
        small.hunters[0].pos = OPEN + Vec2::X * TOUCH;
        for mut l in [full, small] {
            assert!(!l.is_sheltered(l.prey[0].pos));
            l.prey[0].hunger = 7;
            tick(&mut l);
            let h = &l.hunters[0];
            assert_eq!(
                (h.score, h.catches, h.digesting),
                (HUNT_POINTS, 1, DIGEST_TICKS)
            );
            let p = &l.prey[0];
            assert_eq!((p.score, p.caught, p.hunger), (-CATCH_POINTS, 1, 0));
            assert!(l.shelters.contains(&p.pos), "{}", p.pos);
        }
    }

    #[test]
    fn a_sheltered_prey_is_not_caught() {
        let mut l = scene(1, 1);
        let s = l.shelters[0];
        l.prey[0].pos = s + Vec2::X * (SHELTER_RADIUS - 1.0);
        l.hunters[0].pos = s + Vec2::X * (SHELTER_RADIUS + HUNTER_RADIUS);
        assert!(l.prey[0].pos.distance(l.hunters[0].pos) <= PREY_RADIUS + HUNTER_RADIUS);
        let before = l.prey[0].pos;
        tick(&mut l);
        assert_eq!(
            (l.prey[0].score, l.prey[0].caught, l.prey[0].pos),
            (0, 0, before)
        );
        assert_eq!((l.hunters[0].score, l.hunters[0].catches), (0, 0));
    }

    #[test]
    fn a_caught_prey_does_not_eat() {
        let mut l = scene(1, 1);
        l.clumps = vec![vec![OPEN]];
        l.prey[0].pos = OPEN;
        l.hunters[0].pos = OPEN + Vec2::X * TOUCH;
        tick(&mut l);
        let p = &l.prey[0];
        assert_eq!((p.caught, p.meals, p.score), (1, 0, -CATCH_POINTS));
        assert_eq!(l.clumps, vec![vec![OPEN]]);
    }

    #[test]
    fn the_nearer_hunter_catches() {
        let scores = |near: Vec2, far: Vec2| {
            let mut l = scene(1, 2);
            l.prey[0].pos = OPEN;
            (l.hunters[0].pos, l.hunters[1].pos) = (near, far);
            tick(&mut l);
            assert_eq!(l.prey[0].caught, 1);
            [0, 1].map(|h| (l.hunters[h].score, l.hunters[h].catches))
        };
        let (near, far) = (OPEN + Vec2::X * (TOUCH - 1.0), OPEN - Vec2::X * TOUCH);
        assert_eq!(scores(near, far), [(HUNT_POINTS, 1), (0, 0)]);
        assert_eq!(scores(far, near), [(0, 0), (HUNT_POINTS, 1)]);
        assert_eq!(
            scores(far, OPEN + Vec2::X * TOUCH),
            [(HUNT_POINTS, 1), (0, 0)]
        );

        // One hunter, two prey at equal distances: the lower prey number, wherever it is.
        for side in [1.0, -1.0] {
            let mut l = scene(2, 1);
            l.hunters[0].pos = OPEN;
            l.prey[0].pos = OPEN + Vec2::X * side * TOUCH;
            l.prey[1].pos = OPEN - Vec2::X * side * TOUCH;
            tick(&mut l);
            assert_eq!((l.prey[0].caught, l.prey[1].caught), (1, 0));
            assert_eq!(l.hunters[0].catches, 1);
        }
    }

    #[test]
    fn two_hunters_two_prey_are_paired_nearest_first() {
        let reach = PREY_RADIUS + HUNTER_RADIUS;
        assert!(
            (10.0..18.0).contains(&reach),
            "the scene needs 10 <= {reach} < 18"
        );
        let mut l = scene(2, 2);
        let at = |x: f32| Vec2::new(x, OPEN.y);
        (l.hunters[0].pos, l.hunters[1].pos) = (at(300.0), at(319.0));
        (l.prey[0].pos, l.prey[1].pos) = (at(309.0), at(301.0));
        tick(&mut l);
        // The hunter at 319 reaches only prey 0, so both catching means 300 took prey 1.
        assert_eq!((l.hunters[0].catches, l.hunters[1].catches), (1, 1));
        assert_eq!((l.prey[0].caught, l.prey[1].caught), (1, 1));
    }

    #[test]
    fn the_nearer_prey_eats() {
        let reach = PREY_RADIUS + FOOD_RADIUS;
        let meals = |a: Vec2, b: Vec2| {
            let mut l = scene(2, 0);
            l.clumps = vec![vec![OPEN]];
            (l.prey[0].pos, l.prey[1].pos) = (a, b);
            tick(&mut l);
            [l.prey[0].meals, l.prey[1].meals]
        };
        let (far, near) = (
            OPEN + Vec2::X * (reach - 1.0),
            OPEN - Vec2::X * (reach - 2.0),
        );
        assert_eq!(meals(far, near), [0, 1]);
        assert_eq!(meals(far, OPEN - Vec2::X * (reach - 1.0)), [1, 0]);

        let mut l = scene(1, 0);
        let away = OPEN + Vec2::X * 3.0 * reach;
        l.clumps = vec![vec![OPEN + Vec2::X, away, OPEN - Vec2::X]];
        l.prey[0].pos = OPEN;
        tick(&mut l);
        assert_eq!((l.prey[0].meals, l.prey[0].score), (2, 2 * MEAL_POINTS));
        assert_eq!(l.clumps, vec![vec![away]]);
    }

    #[test]
    fn a_hunter_digests_before_it_catches_again() {
        let mut l = scene(1, 1);
        l.hunters[0].pos = OPEN;
        let mut catches = Vec::new();
        for t in 1..=2 * DIGEST_TICKS + 1 {
            l.prey[0].pos = OPEN + Vec2::X * TOUCH;
            let before = l.hunters[0].catches;
            tick(&mut l);
            if l.hunters[0].catches > before {
                catches.push(t);
            }
        }
        assert_eq!(catches[..2], [1, 1 + DIGEST_TICKS]);
    }

    fn assert_hunters_clear(l: &Lagoon) {
        let slack = 1e-3;
        for h in &l.hunters {
            let m = HUNTER_RADIUS - slack;
            assert!((m..=WORLD_WIDTH - m).contains(&h.pos.x), "{}", h.pos);
            assert!((m..=WORLD_HEIGHT - m).contains(&h.pos.y), "{}", h.pos);
            for &s in &l.shelters {
                let d = h.pos.distance(s);
                assert!(
                    d >= SHELTER_RADIUS + HUNTER_RADIUS - slack,
                    "{} in {s}",
                    h.pos
                );
            }
        }
    }

    #[test]
    fn a_hunter_never_enters_coral_or_leaves_the_water() {
        let mut l = Lagoon::new(&[0, 1], WORLD_SIZE, 5);
        let clear = SHELTER_RADIUS + HUNTER_RADIUS;
        let drive = |l: &mut Lagoon, start: Vec2, heading: f32, turn: f32| {
            (l.hunters[0].pos, l.hunters[0].heading) = (start, heading);
            for _ in 0..120 {
                tick_with(l, &[[1.0, turn]]);
                assert_hunters_clear(l);
            }
        };
        for s in l.shelters.clone() {
            // From 12 directions, aimed at the centre and beside it, straight and turning.
            for k in 0..12 {
                let out = k as f32 * TAU / 12.0;
                let start = s + Vec2::new(out.sin(), out.cos()) * (clear + 2.0 * HUNTER_SPEED);
                for (aim, turn) in [(0.0, 0.0), (0.4, 0.0), (-0.4, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    drive(&mut l, start, out + TAU / 2.0 + aim, turn);
                }
            }
            // Between the coral and the nearest wall, swimming along the gap and into it.
            let walls = [s.x, WORLD_WIDTH - s.x, s.y, WORLD_HEIGHT - s.y];
            let nearest = (0..4)
                .min_by(|&a, &b| walls[a].total_cmp(&walls[b]))
                .unwrap();
            let towards = [-Vec2::X, Vec2::X, -Vec2::Y, Vec2::Y][nearest];
            let gap = s + towards * (clear + walls[nearest] - HUNTER_RADIUS) / 2.0;
            for k in 0..12 {
                for turn in [-1.0, 0.0, 1.0] {
                    drive(&mut l, gap, k as f32 * TAU / 12.0, turn);
                }
            }
            // Set on the centre: out along +x.
            l.hunters[0].pos = s;
            tick(&mut l);
            assert!(l.hunters[0].pos.distance(s + Vec2::X * clear) < 1e-3);
            assert_hunters_clear(&l);
        }
    }

    #[test]
    fn hunger_costs_and_meals_reset_it() {
        let mut l = scene(1, 0);
        l.prey[0].pos = OPEN;
        for _ in 1..HUNGER_TICKS {
            tick(&mut l);
        }
        assert_eq!((l.prey[0].score, l.prey[0].hunger), (0, HUNGER_TICKS - 1));
        tick(&mut l);
        assert_eq!((l.prey[0].score, l.prey[0].hunger), (-HUNGER_POINTS, 0));

        // Charged on a tick, and eats on it.
        l.prey[0].hunger = HUNGER_TICKS - 1;
        l.clumps = vec![vec![OPEN, OPEN + Vec2::Y * 100.0]];
        tick(&mut l);
        let p = &l.prey[0];
        assert_eq!(
            (p.score, p.meals, p.hunger),
            (-2 * HUNGER_POINTS + MEAL_POINTS, 1, 0)
        );

        // A meal zeroes it.
        l.prey[0].hunger = 1;
        l.clumps = vec![vec![OPEN, OPEN + Vec2::Y * 100.0]];
        tick(&mut l);
        assert_eq!(l.prey[0].hunger, 0);

        // A catch zeroes it.
        let mut l = scene(1, 1);
        l.prey[0].pos = OPEN;
        l.prey[0].hunger = 1;
        l.hunters[0].pos = OPEN + Vec2::X * TOUCH;
        tick(&mut l);
        assert_eq!((l.prey[0].caught, l.prey[0].hunger), (1, 0));
    }

    #[test]
    fn a_prey_that_never_moves_ends_on_the_hiding_score() {
        let mut l = Lagoon::new(&counts(), WORLD_SIZE, 6);
        for _ in 0..ROUND_TICKS {
            tick(&mut l);
        }
        let hiding = -((ROUND_TICKS / HUNGER_TICKS) as i32 * HUNGER_POINTS);
        for p in &l.prey {
            assert_eq!(
                (p.score, p.caught, p.sheltered_ticks),
                (hiding, 0, ROUND_TICKS)
            );
        }
    }

    #[test]
    fn fish_turn_then_move_and_do_not_reverse() {
        let mut l = scene(1, 1);
        let (p0, h0) = (OPEN, OPEN + Vec2::X * 200.0);
        (l.prey[0].pos, l.hunters[0].pos) = (p0, h0);
        tick_with(&mut l, &[[1.0, 1.0]; 2]);
        let along = |h: f32| Vec2::new(h.sin(), h.cos());
        assert_eq!(l.prey[0].heading, PREY_TURN);
        assert!(l.prey[0].pos.distance(p0 + along(PREY_TURN) * PREY_SPEED) < 1e-4);
        assert_eq!(l.hunters[0].heading, HUNTER_TURN);
        assert!(
            l.hunters[0]
                .pos
                .distance(h0 + along(HUNTER_TURN) * HUNTER_SPEED)
                < 1e-4
        );

        let (p1, h1) = (l.prey[0].pos, l.hunters[0].pos);
        tick_with(&mut l, &[[-1.0, 0.0]; 2]);
        assert_eq!((l.prey[0].pos, l.hunters[0].pos), (p1, h1));

        // Finite controls beyond the bounds are the bounds.
        let moved = |controls: [f32; CONTROL_COUNT]| {
            let mut l = scene(1, 1);
            (l.prey[0].pos, l.hunters[0].pos) = (p0, h0);
            tick_with(&mut l, &[controls; 2]);
            let (p, h) = (&l.prey[0], &l.hunters[0]);
            (p.pos, p.heading, h.pos, h.heading)
        };
        assert_eq!(moved([7.0, 7.0]), moved([1.0, 1.0]));
        assert_eq!(moved([7.0, -7.0]), moved([1.0, -1.0]));
    }

    #[test]
    fn odd_controls_are_no_control() {
        let fresh = || {
            let mut l = scene(1, 1);
            (l.prey[0].pos, l.hunters[0].pos) = (OPEN, OPEN + Vec2::X * 200.0);
            l
        };
        let fish = |l: &Lagoon| {
            [
                (l.prey[0].pos, l.prey[0].heading),
                (l.hunters[0].pos, l.hunters[0].heading),
            ]
        };
        for odd in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut l = fresh();
            let before = fish(&l);
            tick_with(&mut l, &[[odd, odd]; 2]);
            assert_eq!(fish(&l), before);

            let mut l = fresh();
            tick_with(&mut l, &[[1.0, odd]; 2]);
            for ((pos, heading), (was, was_heading)) in fish(&l).into_iter().zip(before) {
                assert!(pos != was && heading == was_heading);
            }

            let mut l = fresh();
            tick_with(&mut l, &[[odd, 1.0]; 2]);
            for ((pos, heading), (was, was_heading)) in fish(&l).into_iter().zip(before) {
                assert!(pos == was && heading != was_heading);
            }
        }
    }

    #[test]
    fn the_same_seed_plays_the_same_round() {
        let (mut a, mut b) = (
            Lagoon::new(&counts(), WORLD_SIZE, 7),
            Lagoon::new(&counts(), WORLD_SIZE, 7),
        );
        let fish = a.prey.len() + a.hunters.len();
        for t in 0..ROUND_TICKS {
            tick_with(&mut a, &busy(t, fish));
            tick_with(&mut b, &busy(t, fish));
        }
        assert_eq!(
            (&a.prey, &a.hunters, &a.clumps),
            (&b.prey, &b.hunters, &b.clumps)
        );
        // Busy enough to have drawn from the random stream after the start.
        assert!(a.prey.iter().any(|p| p.meals > 0 && p.caught > 0));
    }

    #[test]
    fn other_counts_play_a_round() {
        let mut game = Game::<Lagoon>::new(5);
        game.adopt(vec![
            Population::new(3, PREY_SENSES, CONTROL_COUNT),
            Population::new(2, HUNTER_SENSES, CONTROL_COUNT),
        ])
        .unwrap();
        assert_eq!(game.counts(), [3, 2]);
        assert_eq!((game.world.prey.len(), game.world.hunters.len()), (3, 2));
        let within = |p: Vec2, r: f32| {
            (r..=WORLD_WIDTH - r).contains(&p.x) && (r..=WORLD_HEIGHT - r).contains(&p.y)
        };
        for _ in 0..ROUND_TICKS {
            game.play_tick();
            assert!(game.world.prey.iter().all(|p| within(p.pos, PREY_RADIUS)));
            assert!(
                game.world
                    .hunters
                    .iter()
                    .all(|h| within(h.pos, HUNTER_RADIUS))
            );
        }

        // The round ends on an evolve round: both sides evolve, each at its own size.
        game.generation = EVOLVE_INTERVAL - 1;
        assert!(game.end_round());
        assert_eq!(game.counts(), [3, 2]);
        assert_eq!((game.world.prey.len(), game.world.hunters.len()), (3, 2));
        game.play_tick();
    }

    #[test]
    fn the_reef_takes_other_boards() {
        let (shortest, longest) = BOARD_SIDES;
        for size in [
            Vec2::new(700.0, 600.0),
            Vec2::new(shortest, 1090.0),
            Vec2::new(longest, shortest),
            Vec2::splat(longest),
        ] {
            assert_eq!(Lagoon::check_size(size), Ok(()));
            let mut game = Game::<Lagoon>::start(&[7, 3], size, 5);
            assert_eq!((game.world.size(), game.counts()), (size, vec![7, 3]));
            let within = |p: Vec2, r: f32| p.cmpge(Vec2::splat(r)).all() && p.cmple(size - r).all();
            assert!(game.world.shelters.iter().all(|&s| within(s, SHELTER_WALL)));
            for _ in 0..ROUND_TICKS {
                game.play_tick();
                assert!(game.world.prey.iter().all(|p| within(p.pos, PREY_RADIUS)));
                assert!(
                    game.world
                        .hunters
                        .iter()
                        .all(|h| within(h.pos, HUNTER_RADIUS))
                );
                assert!(
                    game.world
                        .clumps
                        .iter()
                        .flatten()
                        .all(|&f| within(f, FOOD_RADIUS))
                );
            }
            // A new round is laid out on the same board.
            game.end_round();
            assert!(game.world.shelters.iter().all(|&s| within(s, SHELTER_WALL)));
            // A loaded save brings its own counts and keeps the board.
            game.adopt(vec![
                Population::new(2, PREY_SENSES, CONTROL_COUNT),
                Population::new(5, HUNTER_SENSES, CONTROL_COUNT),
            ])
            .unwrap();
            assert_eq!((game.world.size(), game.counts()), (size, vec![2, 5]));
            assert!(
                game.world
                    .hunters
                    .iter()
                    .all(|h| within(h.pos, HUNTER_RADIUS))
            );
        }
    }

    #[test]
    fn the_food_grows_with_the_board_or_the_prey() {
        let prey = Lagoon::SIDES[0].actors;
        assert_eq!(clump_count(WORLD_SIZE, prey), CLUMP_COUNT);
        assert_eq!(clump_count(WORLD_SIZE * 2.0, prey), 4 * CLUMP_COUNT);
        assert_eq!(clump_count(WORLD_SIZE, 5 * prey), 5 * CLUMP_COUNT);
        // Whichever needs more.
        assert_eq!(clump_count(WORLD_SIZE * 2.0, 5 * prey), 5 * CLUMP_COUNT);
        assert_eq!(clump_count(WORLD_SIZE * 3.0, 5 * prey), 9 * CLUMP_COUNT);
        // The nearest whole clump: 8.4 is 8, 8.6 is 9.
        assert_eq!(clump_count(WORLD_SIZE, 42), CLUMP_COUNT);
        assert_eq!(clump_count(WORLD_SIZE, 43), CLUMP_COUNT + 1);
        // 7.1 times the default area: 56.9 clumps, so 57.
        assert_eq!(clump_count(Vec2::new(2560.0, 1440.0), 200), 57);
        // Never fewer than on the default board.
        assert_eq!(clump_count(Vec2::new(700.0, 600.0), 2), CLUMP_COUNT);

        // A new round, after a save with more prey is loaded, lays out the food for them.
        let mut game = Game::<Lagoon>::start(&[prey, 16], WORLD_SIZE * 2.0, 5);
        assert_eq!(game.world.clumps.len(), 4 * CLUMP_COUNT);
        game.adopt(vec![
            Population::new(10 * prey, PREY_SENSES, CONTROL_COUNT),
            Population::new(16, HUNTER_SENSES, CONTROL_COUNT),
        ])
        .unwrap();
        assert_eq!(game.world.clumps.len(), 10 * CLUMP_COUNT);
        assert!(game.world.clumps.iter().all(|c| c.len() == CLUMP_PIECES));
        // And back down with fewer prey.
        game.adopt(vec![
            Population::new(prey, PREY_SENSES, CONTROL_COUNT),
            Population::new(16, HUNTER_SENSES, CONTROL_COUNT),
        ])
        .unwrap();
        assert_eq!(game.world.clumps.len(), 4 * CLUMP_COUNT);
    }

    #[test]
    fn the_reef_refuses_boards_out_of_bounds_or_too_small() {
        let (shortest, longest) = BOARD_SIDES;
        for size in [
            Vec2::new(shortest - 1.0, 1000.0),
            Vec2::new(1000.0, longest + 1.0),
            Vec2::splat(640.0), // in bounds, but six shelters may not fit
        ] {
            assert!(Lagoon::check_size(size).is_err(), "{size}");
        }
        assert_eq!(Lagoon::check_size(WORLD_SIZE), Ok(()));
    }

    #[test]
    fn prey_senses_switch_on_danger() {
        let mut l = scene(1, 1);
        l.prey[0].pos = OPEN; // facing +y: -x is its left
        let left_front = Vec2::new(-1.0, 1.0).normalize();
        let gap = SHELTER_RANGE / 2.0;
        let shelter_at = OPEN + left_front * (PREY_RADIUS + SHELTER_RADIUS + gap);
        l.shelters = vec![shelter_at];
        let s = l.prey_senses(0);
        assert_eq!((s[1], s[4]), (0.0, 0.0), "the parked hunter is out of view");
        assert_eq!((s[2], s[5], s[6]), (0.0, 0.0, 0.0));
        assert_eq!((s[0], s[3], s[7]), (0.0, 0.0, 1.0), "no food in the water");

        // A piece ahead to one side, half the food range away: that eye only, and the constant.
        for (x, seen, blind) in [(-1.0, 0, 3), (1.0, 3, 0)] {
            let ahead = Vec2::new(x, 1.0).normalize();
            l.clumps = vec![vec![
                OPEN + ahead * (PREY_RADIUS + FOOD_RADIUS + FOOD_RANGE / 2.0),
            ]];
            let s = l.prey_senses(0);
            assert!((s[seen] - 0.5).abs() < 1e-6, "{s:?}");
            assert_eq!((s[blind], s[7]), (0.0, 1.0), "{s:?}");
        }
        l.clumps.clear();

        // A hunter ahead and to the right, at two distances.
        let closeness = 1.0 - gap / SHELTER_RANGE;
        let ahead = Vec2::new(30f32.to_radians().sin(), 30f32.to_radians().cos());
        let mut dangers = Vec::new();
        for share in [0.25, 0.5] {
            l.hunters[0].pos = OPEN + ahead * (PREY_RADIUS + HUNTER_RADIUS + DANGER_RANGE * share);
            let s = l.prey_senses(0);
            let danger = s[1].max(s[4]);
            assert!(danger > 0.0);
            assert_eq!(s[5], 0.0);
            assert!((s[2] - closeness * danger).abs() < 1e-6, "{s:?}");
            assert_eq!(s[6], 0.0);
            dangers.push(danger);
        }
        assert_ne!(dangers[0], dangers[1]);

        // Beyond the shelter range, or straight behind: no shelter sense.
        let behind = OPEN - Vec2::Y * (PREY_RADIUS + SHELTER_RADIUS + gap);
        let beyond = OPEN + left_front * (PREY_RADIUS + SHELTER_RADIUS + SHELTER_RANGE + 1.0);
        for shelter in [beyond, behind] {
            l.shelters = vec![shelter];
            let s = l.prey_senses(0);
            assert!(s[1].max(s[4]) > 0.0);
            assert_eq!((s[2], s[5]), (0.0, 0.0));
        }

        // Sheltered: hiding is the danger.
        l.shelters = vec![OPEN + Vec2::X * SHELTER_RADIUS / 2.0];
        let s = l.prey_senses(0);
        assert!(s[1].max(s[4]) > 0.0);
        assert_eq!(s[6], s[1].max(s[4]));
        // Sheltered, the hunter out of view: no hiding sense.
        l.hunters[0].pos = OPEN - Vec2::Y * (DANGER_RANGE + 100.0);
        assert_eq!(l.prey_senses(0)[6], 0.0);
    }

    #[test]
    fn a_hunter_does_not_see_a_sheltered_prey() {
        let mut l = scene(1, 1);
        let s = l.shelters[0];
        l.hunters[0].pos = s + Vec2::X * (SHELTER_RADIUS + HUNTER_RADIUS + 20.0);
        l.hunters[0].heading = -FRAC_PI_2; // facing -x, at the shelter
        l.prey[0].pos = s + Vec2::X * (SHELTER_RADIUS - 1.0);
        assert_eq!(l.hunter_senses(0), [0.0, 0.0, 1.0]);
        l.prey[0].pos = s + Vec2::X * (SHELTER_RADIUS + 1.0);
        let [left, right, constant] = l.hunter_senses(0);
        assert!(left > 0.0 && right > 0.0 && constant == 1.0);
    }

    #[test]
    fn senses_stay_in_range() {
        let mut l = Lagoon::new(&counts(), WORLD_SIZE, 3);
        let fish = l.prey.len() + l.hunters.len();
        for t in 0..500 {
            l.begin_tick();
            for actor in 0..fish {
                let senses = l.senses(actor);
                let s = senses.as_ref();
                let len = if actor < l.prey.len() {
                    PREY_SENSES
                } else {
                    HUNTER_SENSES
                };
                assert_eq!(s.len(), len);
                assert!(s.iter().all(|v| (-1.0..=1.0).contains(v)), "{actor}: {s:?}");
            }
            l.advance(&busy(t, fish));
        }
    }
}
