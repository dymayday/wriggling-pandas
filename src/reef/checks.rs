//! The reef's checks: reference fish, coral encounters and the learning report.

use bevy::math::Vec2;
use fluffy_penguin::cge::{Allele, Network};

use crate::game::Game;
use crate::reef::lagoon::{
    CONTROL_COUNT, DANGER_RANGE, HUNGER_POINTS, HUNGER_TICKS, HUNTER_RADIUS, HUNTER_SENSES, Lagoon,
    PREY_RADIUS, PREY_SENSES, SHELTER_RADIUS,
};
use crate::world::{ROUND_TICKS, WORLD_HEIGHT, WORLD_SIZE, WORLD_WIDTH, World};

/// Chosen before the weights; never changed to get a pass.
const SEEDS: [u64; 4] = [20_261_207, 20_261_208, 20_261_209, 20_261_210];

type PreyWeights = [[f32; PREY_SENSES]; CONTROL_COUNT];
type HunterWeights = [[f32; HUNTER_SENSES]; CONTROL_COUNT];

// Prey columns: food L, hunter L, shelter L, food R, hunter R, shelter R, hiding, constant.
const PREY: PreyWeights = [
    // thrust: forward on the constant, held back by hiding
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -10.0, 3.0],
    // turn (positive is right): to food, away from a hunter, to a shelter, a slight drift
    [-6.0, 8.0, -8.0, 6.0, -8.0, 8.0, 0.0, 0.3],
];
// Hunter columns: prey L, prey R, constant.
const HUNTER: HunterWeights = [
    [0.0, 0.0, 3.0],  // thrust: forward on the constant
    [-6.0, 6.0, 0.2], // turn: towards the prey, a slight drift
];

/// A fresh one-layer brain whose neuron weights are 1 and whose input weights are
/// `weights[control][sense]`, control 0 thrust, 1 turn.
fn hand_brain<const SENSES: usize>(weights: &[[f32; SENSES]; CONTROL_COUNT]) -> Network<f32> {
    let mut brain = Network::new_simple(SENSES, CONTROL_COUNT);
    // The genome is `[N0, inputs, N1, inputs]` and `evaluate()` returns `[N1, N0]`, so neuron
    // `id` drives control `CONTROL_COUNT - 1 - id`.
    let mut control = 0;
    for node in &mut brain.genome {
        match node.allele {
            Allele::Neuron { id } => {
                control = CONTROL_COUNT - 1 - id;
                node.w = 1.0;
            }
            Allele::Input { label } => node.w = weights[control][label],
            _ => unreachable!("new_simple builds only neurons and inputs"),
        }
    }
    brain
}

fn without<const SENSES: usize>(
    weights: [[f32; SENSES]; CONTROL_COUNT],
    senses: &[usize],
) -> [[f32; SENSES]; CONTROL_COUNT] {
    let mut w = weights;
    for row in &mut w {
        for &s in senses {
            row[s] = 0.0;
        }
    }
    w
}

/// Totals over the prey and hunters of one round or more.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Totals {
    prey: u32,
    hunters: u32,
    pieces: u32,
    /// The prey's catches suffered, which are the hunters' catches.
    catches: u32,
    prey_score: i32,
    sheltered_ticks: u64,
}

impl Totals {
    fn of(w: &Lagoon) -> Self {
        let caught: u32 = w.prey.iter().map(|p| p.caught).sum();
        let catches: u32 = w.hunters.iter().map(|h| h.catches).sum();
        assert_eq!(caught, catches);
        Totals {
            prey: w.prey.len() as u32,
            hunters: w.hunters.len() as u32,
            pieces: w.prey.iter().map(|p| p.meals).sum(),
            catches,
            prey_score: w.prey.iter().map(|p| p.score).sum(),
            sheltered_ticks: w.prey.iter().map(|p| p.sheltered_ticks as u64).sum(),
        }
    }

    fn add(self, o: Self) -> Self {
        Totals {
            prey: self.prey + o.prey,
            hunters: self.hunters + o.hunters,
            pieces: self.pieces + o.pieces,
            catches: self.catches + o.catches,
            prey_score: self.prey_score + o.prey_score,
            sheltered_ticks: self.sheltered_ticks + o.sheltered_ticks,
        }
    }

    /// `(pieces, catches, prey score)`: what the reference check pins.
    fn pinned(&self) -> (u32, u32, i32) {
        (self.pieces, self.catches, self.prey_score)
    }

    /// Per prey: pieces, times caught, score; the sheltered share of prey-ticks; catches per
    /// hunter.
    fn line(&self) -> String {
        let (prey, hunters) = (self.prey as f32, self.hunters as f32);
        format!(
            "{:>6.2}  {:>6.2}  {:>7.2}  {:>9.3}  {:>7.2}",
            self.pieces as f32 / prey,
            self.catches as f32 / prey,
            self.prey_score as f32 / prey,
            self.sheltered_ticks as f64 / (self.prey as f64 * ROUND_TICKS as f64),
            self.catches as f32 / hunters
        )
    }
}

const HEADER: &str = "pieces  caught    score  sheltered  catches";

/// One full round on `seed`, specimen `i` of each side flown by its side's network `i`.
fn round(seed: u64, prey: &[Network<f32>], hunters: &[Network<f32>]) -> Totals {
    let mut game = Game::<Lagoon>::new(seed);
    for (side, anns) in [prey, hunters].into_iter().enumerate() {
        let species = &mut game.populations[side].species;
        assert_eq!(species.len(), anns.len());
        for (s, ann) in species.iter_mut().zip(anns) {
            s.ann = ann.clone();
        }
    }
    for _ in 0..ROUND_TICKS {
        game.play_tick();
    }
    Totals::of(&game.world)
}

/// Side `side`'s starting count of copies of one network.
fn crowd(side: usize, ann: Network<f32>) -> Vec<Network<f32>> {
    vec![ann; Lagoon::SIDES[side].actors]
}

/// A round on each of `SEEDS`, every prey and every hunter flown by its hand brain.
fn reference_rounds(prey: &PreyWeights, hunters: &HunterWeights) -> Totals {
    let (prey, hunters) = (crowd(0, hand_brain(prey)), crowd(1, hand_brain(hunters)));
    SEEDS
        .iter()
        .map(|&seed| round(seed, &prey, &hunters))
        .fold(Totals::default(), Totals::add)
}

#[test]
fn reference_fish_can_do_what_evolution_is_asked_to() {
    assert!(PREY.iter().flatten().all(|w| w.abs() <= 10.0));
    assert!(HUNTER.iter().flatten().all(|w| w.abs() <= 10.0));

    let reference = reference_rounds(&PREY, &HUNTER);
    let no_food = reference_rounds(&without(PREY, &[0, 3]), &HUNTER);
    let flee_only = reference_rounds(&without(PREY, &[2, 5, 6]), &HUNTER);
    let blind = reference_rounds(&without(PREY, &[1, 2, 4, 5, 6]), &HUNTER);
    let blind_hunters = reference_rounds(&PREY, &without(HUNTER, &[0, 1]));
    println!("{:>13}  {HEADER}", "");
    for (name, t) in [
        ("reference", reference),
        ("no food", no_food),
        ("flee-only", flee_only),
        ("blind", blind),
        ("blind hunters", blind_hunters),
    ] {
        println!("{name:>13}  {}  {:?}", t.line(), t.pinned());
    }
    assert_eq!(
        reference,
        reference_rounds(&PREY, &HUNTER),
        "same seeds, same totals"
    );

    // Prey-rounds and hunter-rounds over the four seeds.
    let (prey, hunters) = (reference.prey, reference.hunters);
    assert!(reference.pieces >= 15 * prey, "{reference:?}");
    assert!(reference.catches >= 3 * hunters, "{reference:?}");
    assert!(no_food.pieces * 3 < reference.pieces, "{no_food:?}");
    assert!(
        blind_hunters.catches * 2 < reference.catches,
        "{blind_hunters:?}"
    );
    // Fleeing pays.
    assert!(
        blind.catches * 10 >= flee_only.catches * 12,
        "{blind:?} {flee_only:?}"
    );
    assert!(blind.prey_score < flee_only.prey_score);
    // Shelters pay.
    assert!(
        flee_only.catches * 100 >= reference.catches * 115,
        "{flee_only:?} {reference:?}"
    );
    assert!(flee_only.prey_score < reference.prey_score);
    // Hiding loses.
    let never_moves = -((ROUND_TICKS / HUNGER_TICKS) as i32 * HUNGER_POINTS);
    assert!(reference.prey_score > never_moves * prey as i32);

    // Exact totals with the engine at fa0e4b0.
    assert_eq!(reference.pinned(), (4888, 436, 9540));
    assert_eq!(no_food.pinned(), (415, 459, -41_930));
    assert_eq!(flee_only.pinned(), (5058, 541, 3130));
    assert_eq!(blind.pinned(), (5328, 761, -12_870));
    assert_eq!(blind_hunters.pinned(), (3702, 65, 25_070));
}

/// The middle of the reef: the scenes' one shelter.
const CORAL: Vec2 = Vec2::new(WORLD_WIDTH / 2.0, WORLD_HEIGHT / 2.0);

/// Where something `gap` from the edge of a fish of `radius` at `pos` is, `deg` degrees right
/// of `heading`, for a thing of `thing_radius`.
fn beside(pos: Vec2, heading: f32, deg: f32, gap: f32, radius: f32, thing_radius: f32) -> Vec2 {
    let a = heading + deg.to_radians();
    pos + Vec2::new(a.sin(), a.cos()) * (radius + thing_radius + gap)
}

/// After each tick of a coral scene.
struct Moment {
    sheltered: bool,
    caught: u32,
    /// The hunter is within the prey's danger range.
    in_danger: bool,
}

/// One prey and one hunter by `CORAL`, stepped straight through `Lagoon` for `ticks`. The prey
/// is flown by `prey`'s weights; the hunter by `hunter`'s, or not at all.
fn coral_scene(
    prey: &PreyWeights,
    hunter: Option<&HunterWeights>,
    (prey_pos, prey_heading): (Vec2, f32),
    (hunter_pos, hunter_heading): (Vec2, f32),
    ticks: u32,
) -> Vec<Moment> {
    let mut l = Lagoon::new(&[1, 1], WORLD_SIZE, SEEDS[0]);
    l.shelters = vec![CORAL];
    l.clumps.clear();
    (l.prey[0].pos, l.prey[0].heading) = (prey_pos, prey_heading);
    (l.hunters[0].pos, l.hunters[0].heading) = (hunter_pos, hunter_heading);
    let mut prey_brain = hand_brain(prey);
    let mut hunter_brain = hunter.map(hand_brain);
    (0..ticks)
        .map(|_| {
            l.begin_tick();
            prey_brain.update_input(l.senses(0).as_ref());
            let p = prey_brain.evaluate().unwrap();
            let h = match &mut hunter_brain {
                Some(brain) => {
                    brain.update_input(l.senses(1).as_ref());
                    let h = brain.evaluate().unwrap();
                    [h[0], h[1]]
                }
                None => [0.0; CONTROL_COUNT],
            };
            l.advance(&[[p[0], p[1]], h]);
            let (prey, hunter) = (&l.prey[0], &l.hunters[0]);
            Moment {
                sheltered: l.is_sheltered(prey.pos),
                caught: prey.caught,
                in_danger: prey.pos.distance(hunter.pos) - PREY_RADIUS - HUNTER_RADIUS
                    < DANGER_RANGE,
            }
        })
        .collect()
}

#[test]
fn a_hunted_prey_swims_into_coral() {
    // The prey faces +y with the coral ahead and to its left, inside its shelter range; the
    // reference hunter is to its right, inside its danger range, facing it.
    let prey = (
        beside(CORAL, 0.0, 150.0, SHELTER_RADIUS + 50.0, 0.0, 0.0),
        0.0,
    );
    let hunter_pos = beside(
        prey.0,
        0.0,
        90.0,
        DANGER_RANGE * 0.8,
        PREY_RADIUS,
        HUNTER_RADIUS,
    );
    let to_prey = prey.0 - hunter_pos;
    let hunter = (hunter_pos, to_prey.x.atan2(to_prey.y));
    assert!(prey.0.distance(CORAL) > SHELTER_RADIUS);
    const WINDOW: u32 = 200;

    let reference = coral_scene(&PREY, Some(&HUNTER), prey, hunter, WINDOW);
    let in_tick = reference.iter().position(|m| m.sheltered && m.in_danger);
    assert_eq!(
        in_tick,
        Some(27),
        "sheltered on tick 28 with the hunter near"
    );
    assert!(reference.iter().all(|m| m.caught == 0));

    let no_shelter_weights = without(PREY, &[2, 5]);
    let control = coral_scene(&no_shelter_weights, Some(&HUNTER), prey, hunter, WINDOW);
    assert!(control.iter().all(|m| !m.sheltered || m.caught > 0));
    // Pinned: never sheltered, and not caught either.
    let sheltered = control.iter().filter(|m| m.sheltered).count();
    assert_eq!((sheltered, control[WINDOW as usize - 1].caught), (0, 0));
}

#[test]
fn a_hidden_prey_stays_in_coral() {
    // Sheltered half-way out along +x, facing out; a still hunter ahead on its left, in view
    // and within its danger range.
    let prey = (CORAL + Vec2::X * SHELTER_RADIUS / 2.0, 90f32.to_radians());
    let hunter_pos = beside(
        prey.0,
        prey.1,
        -30.0,
        DANGER_RANGE * 0.4,
        PREY_RADIUS,
        HUNTER_RADIUS,
    );
    assert!(hunter_pos.distance(CORAL) >= SHELTER_RADIUS + HUNTER_RADIUS);
    const WINDOW: u32 = 600;

    let reference = coral_scene(&PREY, None, prey, (hunter_pos, 0.0), WINDOW);
    assert!(reference.iter().all(|m| m.sheltered && m.in_danger));

    let no_hiding_weight = without(PREY, &[6]);
    let control = coral_scene(&no_hiding_weight, None, prey, (hunter_pos, 0.0), WINDOW);
    let out_tick = control.iter().position(|m| !m.sheltered);
    assert_eq!(out_tick, Some(32), "out of the coral on tick 33");
}

const LEARNING_ROUNDS: usize = 300;
const LATE_ROUNDS: usize = 30;
const _: () = assert!(LEARNING_ROUNDS > LATE_ROUNDS);

#[test]
#[ignore = "plays LEARNING_ROUNDS full rounds and 4 more; run with --ignored --nocapture"]
fn learning_report() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    println!("reef seed {seed}");
    let mut game = Game::<Lagoon>::new(seed);
    let networks = |game: &Game<Lagoon>, side: usize| -> Vec<Network<f32>> {
        game.populations[side]
            .species
            .iter()
            .map(|s| s.ann.clone())
            .collect()
    };
    let (mut first, mut last) = (Vec::new(), Vec::new());
    let mut rounds = Vec::new();
    println!("round  {HEADER}");
    for r in 1..=LEARNING_ROUNDS {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let t = Totals::of(&game.world);
        println!("{r:>5}  {}", t.line());
        rounds.push(t);
        // Copied before the round is ended: ending it may settle, mutate or replace them.
        if r == 1 {
            first = vec![networks(&game, 0), networks(&game, 1)];
        }
        if r == LEARNING_ROUNDS {
            last = vec![networks(&game, 0), networks(&game, 1)];
        }
        game.end_round();
    }

    let late = rounds[LEARNING_ROUNDS - LATE_ROUNDS..]
        .iter()
        .copied()
        .fold(Totals::default(), Totals::add);
    println!(
        "rounds {}-{LEARNING_ROUNDS}: {:.2} pieces per prey per round",
        LEARNING_ROUNDS - LATE_ROUNDS + 1,
        late.pieces as f32 / late.prey as f32
    );

    let (ref_prey, ref_hunters) = (crowd(0, hand_brain(&PREY)), crowd(1, hand_brain(&HUNTER)));
    let first_prey = round(SEEDS[0], &first[0], &ref_hunters);
    let last_prey = round(SEEDS[0], &last[0], &ref_hunters);
    let first_hunters = round(SEEDS[0], &ref_prey, &first[1]);
    let last_hunters = round(SEEDS[0], &ref_prey, &last[1]);
    println!("{:>37}  {HEADER}", format!("on seed {}:", SEEDS[0]));
    for (name, t) in [
        ("round 1 prey vs reference hunters", first_prey),
        ("round 300 prey vs reference hunters", last_prey),
        ("round 1 hunters vs reference prey", first_hunters),
        ("round 300 hunters vs reference prey", last_hunters),
    ] {
        println!("{name:>37}  {}", t.line());
    }

    assert!(
        late.pieces >= 5 * late.prey,
        "late rounds below 5 pieces per prey per round"
    );
    assert!(
        last_prey.pieces > first_prey.pieces,
        "the last prey eat no more than the first against the reference hunters"
    );
    assert!(
        last_prey.prey_score > first_prey.prey_score,
        "the last prey score no higher than the first against the reference hunters"
    );
}
