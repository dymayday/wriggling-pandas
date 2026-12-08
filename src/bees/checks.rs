use fluffy_penguin::cge::{Allele, Network};

use crate::bees::garden::{Bee, CONTROL_COUNT, Garden, ROUND_TICKS, SENSE_COUNT};
use crate::game::Game;

/// One round's totals over all bees.
struct RoundStats {
    bees: u32,
    pickups: u32,
    deliveries: u32,
    scoring_drinks: u32,
    trap_touches: u32,
    dry_ticks: u64,
    hydrated_deliveries: u32, // deliveries made by bees that are hydrated this round
}

impl RoundStats {
    /// `total / bees`, for printing.
    fn per_bee(&self, total: u32) -> f32 {
        total as f32 / self.bees as f32
    }

    /// `dry_ticks / (bees * ROUND_TICKS)`, for printing.
    fn dry_share(&self) -> f32 {
        self.dry_ticks as f32 / (self.bees as u64 * ROUND_TICKS as u64) as f32
    }
}

/// Drank for points at least once and was dry for at most a quarter of the round.
fn hydrated(bee: &Bee) -> bool {
    bee.scoring_drinks >= 1 && bee.dry_ticks * 4 <= ROUND_TICKS
}

fn round_stats(garden: &Garden) -> RoundStats {
    let bees = &garden.bees;
    let sum = |f: fn(&Bee) -> u32| bees.iter().map(f).sum::<u32>();
    RoundStats {
        bees: bees.len() as u32,
        pickups: sum(|b| b.pickups),
        deliveries: sum(|b| b.deliveries),
        scoring_drinks: sum(|b| b.scoring_drinks),
        trap_touches: sum(|b| b.trap_touches),
        dry_ticks: bees.iter().map(|b| b.dry_ticks as u64).sum(),
        hydrated_deliveries: bees
            .iter()
            .filter(|b| hydrated(b))
            .map(|b| b.deliveries)
            .sum(),
    }
}

/// A fresh one-layer brain whose three neuron weights are 1 and whose input weights are
/// `weights[control][sense]`, with control 0 thrust, 1 turn, 2 sidestep.
fn hand_brain(weights: &[[f32; SENSE_COUNT]; CONTROL_COUNT]) -> Network<f32> {
    let mut brain = Network::new_simple(SENSE_COUNT, CONTROL_COUNT);
    // The genome is `[N0, inputs, N1, inputs, N2, inputs]` and `evaluate()` returns
    // `[N2, N1, N0]`, so neuron `id` drives control `CONTROL_COUNT - 1 - id`.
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

/// Play one full round with every bee using `weights`, without ending the round.
fn reference_round(weights: &[[f32; SENSE_COUNT]; CONTROL_COUNT]) -> RoundStats {
    let mut game = Game::<Garden>::new(REFERENCE_SEED);
    for s in &mut game.populations[0].species {
        s.ann = hand_brain(weights);
    }
    for _ in 0..ROUND_TICKS {
        game.play_tick();
    }
    round_stats(&game.world)
}

const REFERENCE_SEED: u64 = 20_261_207; // chosen before the weights; never changed to get a pass

// Columns are the 12 senses.
const REFERENCE: [[f32; SENSE_COUNT]; CONTROL_COUNT] = [
    // thrust: always forward
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
    // turn: towards flowers and ponds, away from the traps, towards the hive, slight right
    // drift so a bee facing a wall or seeing nothing comes round
    [
        -6.0, -6.0, 6.0, 6.0, 6.0, -6.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.3,
    ],
    // sidestep: unused
    [0.0; SENSE_COUNT],
];

fn without(senses: &[usize]) -> [[f32; SENSE_COUNT]; CONTROL_COUNT] {
    let mut w = REFERENCE;
    for row in &mut w {
        for &s in senses {
            row[s] = 0.0;
        }
    }
    w
}

fn water_floors_met(s: &RoundStats) -> bool {
    s.scoring_drinks >= 2 * s.bees
        && s.dry_ticks * 4 <= (s.bees * ROUND_TICKS) as u64
        && s.hydrated_deliveries * 2 > s.deliveries
}

#[test]
fn reference_bee_can_do_what_evolution_is_asked_to() {
    assert!(REFERENCE.iter().flatten().all(|w| w.abs() <= 10.0));
    let reference = reference_round(&REFERENCE);
    assert_eq!(
        reference.deliveries,
        reference_round(&REFERENCE).deliveries,
        "same seed, same round"
    );
    assert!(
        reference.deliveries >= 3 * reference.bees,
        "deliveries {}",
        reference.deliveries
    );
    assert!(
        water_floors_met(&reference),
        "drinks {} dry {} hydrated {}/{}",
        reference.scoring_drinks,
        reference.dry_share(),
        reference.hydrated_deliveries,
        reference.deliveries
    );

    let no_homing = reference_round(&without(&[6, 7]));
    assert!(no_homing.deliveries * 2 < reference.deliveries);

    let no_ponds = reference_round(&without(&[1, 4]));
    assert!(!water_floors_met(&no_ponds));

    // Exact totals, measured in bumbling-bees at f714a70 with the engine at 59b54fc.
    let totals = |s: &RoundStats| {
        (
            s.pickups,
            s.deliveries,
            s.scoring_drinks,
            s.trap_touches,
            s.dry_ticks,
            s.hydrated_deliveries,
        )
    };
    assert_eq!(totals(&reference), (346, 326, 154, 1, 34_598, 294));
    assert_eq!(totals(&no_homing), (82, 35, 176, 1, 14_057, 32));
    assert_eq!(totals(&no_ponds), (144, 125, 13, 0, 164_750, 0));
}

#[test]
fn hand_brain_wires_each_sense_to_each_control() {
    let isru3 = 3.0 / 10.0_f32.sqrt(); // the neuron's squashing of a sum of 3
    for control in 0..CONTROL_COUNT {
        for sense in 0..SENSE_COUNT {
            let mut weights = [[0.0; SENSE_COUNT]; CONTROL_COUNT];
            weights[control][sense] = 3.0;
            let mut brain = hand_brain(&weights);
            for lit in 0..SENSE_COUNT {
                let mut input = [0.0; SENSE_COUNT];
                input[lit] = 1.0;
                brain.update_input(&input);
                let out = brain.evaluate().unwrap();
                assert_eq!(out.len(), CONTROL_COUNT);
                for (i, v) in out.iter().enumerate() {
                    let want = if i == control && lit == sense {
                        isru3
                    } else {
                        0.0
                    };
                    assert!(
                        (v - want).abs() < 1e-5,
                        "control {control} sense {sense} lit {lit} output {i}: {v}"
                    );
                }
            }
        }
    }
}

#[test]
fn only_hydrated_bees_deliveries_count_as_hydrated() {
    let mut g = Garden::new(3, 1);
    let limit = ROUND_TICKS / 4; // a bee may be dry for at most a quarter of the round
    g.bees[0] = Bee {
        deliveries: 2,
        scoring_drinks: 1,
        dry_ticks: limit,
        trap_touches: 1,
        ..g.bees[0].clone()
    };
    g.bees[1] = Bee {
        deliveries: 3,
        scoring_drinks: 0,
        pickups: 4,
        ..g.bees[1].clone()
    }; // never drank
    g.bees[2] = Bee {
        deliveries: 4,
        scoring_drinks: 5,
        dry_ticks: limit + 1,
        ..g.bees[2].clone()
    }; // too dry
    let s = round_stats(&g);
    assert_eq!(
        (
            s.bees,
            s.pickups,
            s.deliveries,
            s.scoring_drinks,
            s.trap_touches
        ),
        (3, 4, 9, 6, 1)
    );
    assert_eq!(
        (s.dry_ticks, s.hydrated_deliveries),
        (2 * limit as u64 + 1, 2)
    );
}

const LEARNING_ROUNDS: usize = 300; // tunable (spec starting values table)
const LATE_ROUNDS: usize = 10; // fixed by the spec
const _: () = assert!(LEARNING_ROUNDS > LATE_ROUNDS); // the untrained round stays out of "late"

#[test]
#[ignore = "plays LEARNING_ROUNDS full rounds; run with --ignored --nocapture"]
fn learning_check() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    println!("garden seed {seed}");
    let mut game = Game::<Garden>::new(seed);
    let mut rounds: Vec<RoundStats> = Vec::new();
    println!("round  pickups  deliveries  drinks  traps  dry   hydrated-deliveries");
    for round in 0..LEARNING_ROUNDS {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let s = round_stats(&game.world);
        let share = match s.deliveries {
            0 => "-".to_string(),
            total => format!("{:.2}", s.hydrated_deliveries as f32 / total as f32),
        };
        println!(
            "{round:>5}  {:>7.2}  {:>10.2}  {:>6.2}  {:>5.2}  {:>4.2}  {share}",
            s.per_bee(s.pickups),
            s.per_bee(s.deliveries),
            s.per_bee(s.scoring_drinks),
            s.per_bee(s.trap_touches),
            s.dry_share()
        );
        rounds.push(s);
        game.end_round();
    }

    // Exact whole-number totals: `untrained` is round 0, `late` the last LATE_ROUNDS rounds.
    let untrained = &rounds[0];
    let late = &rounds[LEARNING_ROUNDS - LATE_ROUNDS..];
    let n = LATE_ROUNDS as u64;
    let bees = untrained.bees as u64;
    let sum = |f: fn(&RoundStats) -> u64| late.iter().map(f).sum::<u64>();
    let deliveries = sum(|s| s.deliveries as u64);
    let drinks = sum(|s| s.scoring_drinks as u64);
    let traps = sum(|s| s.trap_touches as u64);
    let dry = sum(|s| s.dry_ticks);
    let by_hydrated = sum(|s| s.hydrated_deliveries as u64);
    let per = |total: u64, rounds: u64| total as f64 / (bees * rounds) as f64;
    println!(
        "untrained: deliveries {:.2} drinks {:.2} traps {:.2} dry {:.2}",
        per(untrained.deliveries as u64, 1),
        per(untrained.scoring_drinks as u64, 1),
        per(untrained.trap_touches as u64, 1),
        untrained.dry_share()
    );
    println!(
        "late:      deliveries {:.2} drinks {:.2} traps {:.2} dry {:.2} hydrated {by_hydrated}/{deliveries}",
        per(deliveries, n),
        per(drinks, n),
        per(traps, n),
        dry as f64 / (bees * n * ROUND_TICKS as u64) as f64
    );

    assert!(
        deliveries >= 3 * bees * n,
        "late deliveries below 3 per bee per round"
    );
    assert!(
        deliveries >= 3 * untrained.deliveries as u64 * n,
        "late deliveries below 3 times untrained"
    );
    assert!(
        drinks >= 2 * bees * n,
        "late scoring drinks below 2 per bee per round"
    );
    assert!(
        dry * 4 <= bees * n * ROUND_TICKS as u64,
        "late dry share above 0.25"
    );
    assert!(
        dry * 2 <= untrained.dry_ticks * n,
        "late dry share above half the untrained share"
    );
    assert!(
        by_hydrated * 2 > deliveries,
        "half or fewer of late deliveries by hydrated bees"
    );
}
