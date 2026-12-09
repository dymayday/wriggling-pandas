use fluffy_penguin::genetic_algorithm::Population;

use crate::brains::arena::{DEFAULT_SHIPS, EventKind, Nebula};
use crate::brains::topology::{BrainHull, CONTROL_COUNT, SENSE_COUNT};
use crate::game::Game;
use crate::hand_brain::HandBrain;
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

type Weights = [[f32; SENSE_COUNT]; CONTROL_COUNT];
type Brain = HandBrain<SENSE_COUNT, CONTROL_COUNT>;

const SEEDS: [u64; 4] = [20_261_211, 20_261_212, 20_261_213, 20_261_214];

const HUNTER: Weights = [
    [9.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 9.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 4.5, 0.0, 0.0, 1.5],
    [0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, -1.2],
];

const CAMPER: Weights = [[0.0; SENSE_COUNT]; CONTROL_COUNT];

const CENTER_SEEKER: Weights = [
    [0.0, 0.0, 0.0, -4.0, 0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, -4.0, 0.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 1.2],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -4.0],
];

const SPINNER: Weights = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0],
];

const TARGET_SENSES: [usize; 3] = [0, 1, 2];
const ARENA_SENSES: [usize; 3] = [6, 7, 8];

fn without(weights: Weights, senses: &[usize]) -> Weights {
    let mut w = weights;
    for row in &mut w {
        for &s in senses {
            row[s] = 0.0;
        }
    }
    w
}

#[derive(Debug, Default, Clone, Copy)]
struct SideSummary {
    score_sum: i64,
    lobotomies: u32,
    kills: u32,
    survival_sum: f64,
    actors: u32,
}

impl SideSummary {
    fn mean_score(self) -> f64 {
        self.score_sum as f64 / f64::from(self.actors.max(1))
    }

    fn mean_survival(self) -> f64 {
        self.survival_sum / f64::from(self.actors.max(1))
    }
}

fn play_reference_match(pair: [&Weights; 2]) -> [SideSummary; 2] {
    let mut totals = [SideSummary::default(); 2];
    for &seed in &SEEDS {
        for swap in [false, true] {
            let brains: Vec<Brain> = (0..DEFAULT_SHIPS)
                .map(|i| {
                    let group = if (i % 2 == 0) ^ swap { 0 } else { 1 };
                    HandBrain(*pair[group])
                })
                .collect();
            let mut n = Nebula::new(&[DEFAULT_SHIPS], WORLD_SIZE, seed);
            for _ in 0..ROUND_TICKS {
                n.begin_tick();
                let controls: Vec<[f32; CONTROL_COUNT]> = brains
                    .iter()
                    .enumerate()
                    .map(|(i, b)| b.controls(&n.senses(i)))
                    .collect();
                n.advance(&controls);
            }
            for i in 0..DEFAULT_SHIPS {
                let group = if (i % 2 == 0) ^ swap { 0 } else { 1 };
                totals[group].score_sum += i64::from(n.score(i));
                totals[group].lobotomies += n.tally_of(i);
                totals[group].kills += n.ships[i].kills;
                totals[group].survival_sum += f64::from(n.ships[i].survival_banked);
                totals[group].actors += 1;
            }
        }
    }
    totals
}

#[test]
fn target_senses_matter() {
    let [seeing, blind] = play_reference_match([&HUNTER, &without(HUNTER, &TARGET_SENSES)]);
    assert!(
        seeing.mean_score() > blind.mean_score(),
        "seeing {seeing:?} vs blind {blind:?}"
    );
    assert!(
        seeing.lobotomies > blind.lobotomies,
        "seeing {seeing:?} vs blind {blind:?}"
    );
}

#[test]
fn arena_senses_matter() {
    let [aware, blind] = play_reference_match([&HUNTER, &without(HUNTER, &ARENA_SENSES)]);
    assert!(
        aware.mean_survival() > blind.mean_survival(),
        "aware {aware:?} vs blind {blind:?}"
    );
    assert!(
        aware.mean_score() > blind.mean_score(),
        "aware {aware:?} vs blind {blind:?}"
    );
}

#[test]
fn hunter_beats_camper_center_seeker_and_spinner() {
    for (name, foe) in [
        ("camper", &CAMPER),
        ("center_seeker", &CENTER_SEEKER),
        ("spinner", &SPINNER),
    ] {
        let [hunters, foes] = play_reference_match([&HUNTER, foe]);
        assert!(
            hunters.mean_score() > foes.mean_score() * 1.5,
            "hunter vs {name}: {hunters:?} vs {foes:?}"
        );
        assert!(
            hunters.lobotomies > foes.lobotomies,
            "hunter vs {name}: {hunters:?} vs {foes:?}"
        );
    }
}

#[test]
fn lean_vs_armored_hull_tradeoff_and_pruned_mass_reduction() {
    let lean = BrainHull::synthetic(34, [6, 6, 6, 4], &[], Vec::new(), Vec::new());
    let base = BrainHull::baseline();
    let armored = BrainHull::synthetic(76, [12, 12, 12, 8], &[1.0; 6], Vec::new(), Vec::new());

    assert!(lean.mass < base.mass && base.mass < armored.mass);
    assert!(lean.turn_scale > base.turn_scale && base.turn_scale > armored.turn_scale);
    assert!(lean.accel_scale > base.accel_scale && base.accel_scale > armored.accel_scale);
    assert!(lean.bounding_radius < base.bounding_radius);

    let mut lean_vital_hits = 0_u32;
    let mut armored_vital_hits = 0_u32;
    let mut armored_absorbs = 0_u32;
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    for i in 0..32 {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / 32.0;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let az = golden * i as f32;
        let dir = bevy::math::Vec3::new(az.cos() * r, y, az.sin() * r);
        for (is_armored, hull) in [(false, &lean), (true, &armored)] {
            let mut n = Nebula::new(&[2], WORLD_SIZE, 500 + i as u64);
            n.ships[0].pos = bevy::math::Vec3::new(150.0, 0.0, 0.0);
            n.set_hull_for_test(1, hull.clone());
            n.ships[1].pos = bevy::math::Vec3::ZERO;
            n.ships[1].yaw = 0.0;
            n.ships[1].pitch = 0.0;
            n.bolts.push(crate::brains::arena::Bolt {
                id: 1,
                owner: 0,
                pos: dir * 24.0,
                vel: -dir * 30.0,
                ttl: 5,
            });
            n.advance(&[[0.0; CONTROL_COUNT]; 2]);
            let vital = u32::from(n.ships[1].vital_lost + n.ships[1].core_hits);
            if is_armored {
                armored_vital_hits += vital;
                if n.ships[1].hidden_alive.iter().any(|&a| !a) {
                    armored_absorbs += 1;
                }
            } else {
                lean_vital_hits += vital;
            }
        }
    }
    assert!(
        armored_vital_hits < lean_vital_hits && armored_absorbs > 0,
        "armored vital {armored_vital_hits} (absorbs {armored_absorbs}) vs lean vital {lean_vital_hits}"
    );
}

fn eval_population_against_fixed(pop: &Population<f32>) -> (f64, u32, u32) {
    let fixed_foes = [
        HandBrain(CAMPER),
        HandBrain(CENTER_SEEKER),
        HandBrain(SPINNER),
    ];
    let half = DEFAULT_SHIPS / 2;
    let mut score_sum = 0_i64;
    let mut lobotomies = 0_u32;
    let mut kills = 0_u32;
    let mut samples = 0_u32;

    for &seed in &SEEDS {
        for swap in [false, true] {
            let mut clones: Vec<_> = pop.species().iter().take(half).cloned().collect();
            let mut n = Nebula::new(&[DEFAULT_SHIPS], WORLD_SIZE, seed);
            for (slot_idx, spec) in clones.iter().enumerate() {
                let actor = if swap { slot_idx * 2 + 1 } else { slot_idx * 2 };
                n.set_hull_for_test(actor, BrainHull::from_network(spec.ann()));
            }
            for _ in 0..ROUND_TICKS {
                n.begin_tick();
                let reset = n.reset_brains();
                let mut controls = vec![[0.0; CONTROL_COUNT]; DEFAULT_SHIPS];
                for actor in 0..DEFAULT_SHIPS {
                    let is_eval = (actor % 2 == 0) ^ swap;
                    let senses = n.senses(actor);
                    if is_eval {
                        let s = &mut clones[actor / 2];
                        if reset {
                            s.reset_state();
                        }
                        s.update_input(&senses);
                        let out = s.evaluate();
                        controls[actor].copy_from_slice(&out[..CONTROL_COUNT]);
                    } else {
                        controls[actor] =
                            fixed_foes[(actor / 2) % fixed_foes.len()].controls(&senses);
                    }
                }
                n.advance(&controls);
            }
            for actor in 0..DEFAULT_SHIPS {
                if (actor % 2 == 0) ^ swap {
                    score_sum += i64::from(n.score(actor));
                    lobotomies += n.tally_of(actor);
                    kills += n.ships[actor].kills;
                    samples += 1;
                }
            }
        }
    }
    (score_sum as f64 / f64::from(samples), lobotomies, kills)
}

#[test]
#[ignore]
fn brains_training_report() {
    let mut game = Game::<Nebula>::start(&[DEFAULT_SHIPS], WORLD_SIZE, 20_261_208);
    let seeded = Population::with_seed(DEFAULT_SHIPS, SENSE_COUNT, CONTROL_COUNT, 20_261_208);
    game.adopt(vec![seeded]).unwrap();
    let initial_pop = game.populations[0].clone();

    println!("gen  bouts  lobs  kills  mean_genes  hidden  fwd  rec");
    for round in 0..120 {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let lobs = game.tally(0);
        let kills: u32 = game.world.ships.iter().map(|s| s.kills).sum();
        let mean_genes = game
            .world
            .ships
            .iter()
            .map(|s| s.hull.gene_count as f32)
            .sum::<f32>()
            / DEFAULT_SHIPS as f32;
        let hidden: usize = game
            .world
            .ships
            .iter()
            .map(|s| s.hull.hidden_pods.len())
            .sum();
        let fwd: usize = game
            .world
            .ships
            .iter()
            .map(|s| s.hull.forward_links.len())
            .sum();
        let rec: usize = game
            .world
            .ships
            .iter()
            .map(|s| s.hull.recurrent_links.len())
            .sum();
        if round % 10 == 0 || round == 119 {
            println!(
                "{round:3}  {:5}  {:4}  {:5}  {:10.1}  {:6}  {:3}  {:3}",
                game.world.bouts, lobs, kills, mean_genes, hidden, fwd, rec
            );
        }
        game.end_round();
    }

    let final_pop = game.settled[0].clone();
    let (early_score, early_lobs, early_kills) = eval_population_against_fixed(&initial_pop);
    let (late_score, late_lobs, late_kills) = eval_population_against_fixed(&final_pop);
    println!(
        "held-out vs fixed foes -> gen 0: score {early_score:.1}, lobs {early_lobs}, kills {early_kills} | final: score {late_score:.1}, lobs {late_lobs}, kills {late_kills}"
    );
    assert!(
        late_score > early_score && late_lobs > early_lobs,
        "expected evolved brains to beat gen 0 against fixed foes"
    );
}

#[test]
#[ignore]
fn export_visual_bench_population() {
    let mut game = Game::<Nebula>::start(&[DEFAULT_SHIPS], WORLD_SIZE, 7);
    let seeded = Population::with_seed(DEFAULT_SHIPS, SENSE_COUNT, CONTROL_COUNT, 7);
    game.adopt(vec![seeded]).unwrap();

    for _ in 0..120 {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        game.end_round();
    }

    let dir = std::path::Path::new("tmp/brains-bench");
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join("gen120.bc");
    game.settled[0].save_to_file(&file).unwrap();

    let max_hidden = game
        .world
        .ships
        .iter()
        .map(|s| s.hull.hidden_pods.len())
        .max()
        .unwrap_or(0);
    let max_gyros = game
        .world
        .ships
        .iter()
        .map(|s| s.hull.gyros.len())
        .max()
        .unwrap_or(0);
    let max_forward = game
        .world
        .ships
        .iter()
        .map(|s| s.hull.forward_links.len())
        .max()
        .unwrap_or(0);
    println!(
        "gen120 morphology -> max_hidden: {max_hidden}, max_gyros: {max_gyros}, max_forward: {max_forward}"
    );

    let mut sim = Game::<Nebula>::start(&[DEFAULT_SHIPS], WORLD_SIZE, 42);
    let mut loaded = Population::<f32>::load_from_file(&file).unwrap();
    loaded.set_seed(43);
    sim.adopt(vec![loaded]).unwrap();

    let mut core_ticks = Vec::new();
    let mut destroy_ticks = Vec::new();
    let mut vital_ticks = Vec::new();

    for _ in 0..400 {
        sim.play_tick();
        let tick = sim.world.tick;
        for ev in sim.world.events.iter().filter(|e| e.tick == tick) {
            match ev.kind {
                EventKind::Core => core_ticks.push(ev.tick),
                EventKind::Destroy => destroy_ticks.push(ev.tick),
                EventKind::Vital => vital_ticks.push(ev.tick),
                EventKind::Absorb => {}
            }
        }
    }

    println!("seed 42 events (ticks 1..=400):");
    println!("  Destroy ticks: {destroy_ticks:?}");
    println!("  Core ticks:    {core_ticks:?}");
    println!("  Vital ticks:   {vital_ticks:?}");
}
