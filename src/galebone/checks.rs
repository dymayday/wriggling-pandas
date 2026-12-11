use fluffy_penguin::cge::{Allele, Network};
use fluffy_penguin::genetic_algorithm::Population;

use crate::galebone::blueprint::{
    BASE_REF_HEIGHT, BASE_TIERS, CONTROL_COUNT, SENSE_COUNT, TowerBlueprint,
};
use crate::galebone::storm::{
    BOUT_ACTIVE_TICKS, BOUT_TOTAL_TICKS, DEFAULT_TOWERS, MAX_EVENTS, StormArena, crown_world_pos,
};
use crate::game::{EVOLVE_INTERVAL, Game};
use crate::hand_brain::HandBrain;
use crate::minds::body::Gene;
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

type Weights = [[f32; SENSE_COUNT]; CONTROL_COUNT];
type Brain = HandBrain<SENSE_COUNT, CONTROL_COUNT>;

const TEST_SEEDS: [u64; 4] = [20_261_301, 20_261_302, 20_261_303, 20_261_304];

const PASSIVE: Weights = [[0.0; SENSE_COUNT]; CONTROL_COUNT];

const ACTIVE_LEAN_ONLY: Weights = [
    [-1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

const STATIC_BIAS_LEAN: Weights = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 8.5, 0.0, 0.0, 0.0, 0.0, 4.5, -4.5, 0.0, 0.0],
];

const ENGINEER: Weights = [
    [-1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -6.5, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 8.5, 0.0, 0.0, 0.0, 0.0, 4.5, -4.5, 0.0, 0.0],
];

const ENGINEER_NO_TMD: Weights = [
    [-1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 8.5, 0.0, 0.0, 0.0, 0.0, 4.5, -4.5, 0.0, 0.0],
];

const NEVER_FEATHER: Weights = [
    [-1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -6.5, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -10.0, 0.0, 0.0],
];

const ALWAYS_FEATHER: Weights = [
    [-1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.8, 0.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -6.5, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0],
];

#[derive(Debug, Default, Clone, Copy)]
struct RunMetrics {
    score: f64,
    mwh: f64,
    fractures: u32,
    mid_shaft_snaps: u32,
    peak_stress: f32,
}

fn bare_blueprint(total_tiers: usize) -> TowerBlueprint {
    let hidden_count = total_tiers.saturating_sub(BASE_TIERS);
    let hidden: Vec<(usize, f32)> = (0..hidden_count).map(|i| (10 + i, 0.9)).collect();
    TowerBlueprint::synthetic(&hidden, &[], &[], 48, 0.12, [0.75; CONTROL_COUNT])
}

fn full_trusses(total_tiers: usize) -> Vec<(usize, usize, f32)> {
    let mut trusses = Vec::new();
    let top = total_tiers.saturating_sub(1);
    if top > 0 {
        for _ in 0..4 {
            trusses.push((0, top, 0.9));
        }
        if top > 1 {
            trusses.push((1, top, 0.9));
        }
    }
    trusses
}

fn braced_blueprint(total_tiers: usize) -> TowerBlueprint {
    let hidden_count = total_tiers.saturating_sub(BASE_TIERS);
    let hidden: Vec<(usize, f32)> = (0..hidden_count).map(|i| (10 + i, 0.9)).collect();
    let trusses = full_trusses(total_tiers);
    TowerBlueprint::synthetic(&hidden, &trusses, &[], 48, 0.12, [0.75; CONTROL_COUNT])
}

fn engineered_blueprint(total_tiers: usize) -> TowerBlueprint {
    let hidden_count = total_tiers.saturating_sub(BASE_TIERS);
    let hidden: Vec<(usize, f32)> = (0..hidden_count).map(|i| (10 + 2 * i, 0.95)).collect();
    let trusses = full_trusses(total_tiers);
    let dampers: Vec<(usize, f32)> = (0..4)
        .map(|i| ((i * 2).min(total_tiers.saturating_sub(1)), 0.9))
        .collect();
    TowerBlueprint::synthetic(&hidden, &trusses, &dampers, 34, 0.45, [0.85; CONTROL_COUNT])
}

fn eval_single_config(bp: &TowerBlueprint, weights: &Weights, seeds: &[u64]) -> RunMetrics {
    let brain = Brain::from(*weights);
    let mut total_score = 0.0_f64;
    let mut total_mwh = 0.0_f64;
    let mut total_fractures = 0_u32;
    let mut mid_shaft_snaps = 0_u32;
    let mut max_stress = 0.0_f32;

    for &seed in seeds {
        let mut arena = StormArena::new(&[1], WORLD_SIZE, seed);
        arena.set_blueprint_for_test(0, bp.clone());
        let mut seen_event_id = 0_u64;
        for _ in 0..ROUND_TICKS {
            arena.begin_tick();
            let controls = [brain.controls(&arena.senses(0))];
            arena.advance(&controls);
            max_stress = max_stress.max(arena.towers[0].peak_stress());
            for ev in &arena.events {
                if ev.id > seen_event_id {
                    seen_event_id = ev.id;
                    if ev.tier > 0 && ev.tier < bp.tiers.len() {
                        mid_shaft_snaps += 1;
                    }
                }
            }
        }
        total_score += f64::from(arena.score(0));
        total_mwh += f64::from(arena.tally_of(0));
        total_fractures += arena.towers[0].fractures;
    }

    let n = seeds.len().max(1) as f64;
    RunMetrics {
        score: total_score / n,
        mwh: total_mwh / n,
        fractures: total_fractures,
        mid_shaft_snaps,
        peak_stress: max_stress,
    }
}

fn eval_single_bout(
    bp: &TowerBlueprint,
    weights: &Weights,
    bout: u32,
    seeds: &[u64],
) -> (RunMetrics, Vec<usize>) {
    let brain = Brain::from(*weights);
    let mut total_score = 0.0_f64;
    let mut total_mwh = 0.0_f64;
    let mut total_fractures = 0_u32;
    let mut mid_shaft_snaps = 0_u32;
    let mut max_stress = 0.0_f32;
    let mut fracture_tiers = Vec::new();

    for &seed in seeds {
        let mut arena = StormArena::new(&[1], WORLD_SIZE, seed);
        arena.set_blueprint_for_test(0, bp.clone());
        arena.set_tick_for_test(bout * BOUT_TOTAL_TICKS);
        let mut seen_event_id = 0_u64;
        for _ in 0..BOUT_TOTAL_TICKS {
            arena.begin_tick();
            let controls = [brain.controls(&arena.senses(0))];
            arena.advance(&controls);
            max_stress = max_stress.max(arena.towers[0].peak_stress());
            for ev in &arena.events {
                if ev.id > seen_event_id {
                    seen_event_id = ev.id;
                    fracture_tiers.push(ev.tier);
                    if ev.tier > 0 {
                        mid_shaft_snaps += 1;
                    }
                }
            }
        }
        total_score += f64::from(arena.score(0));
        total_mwh += f64::from(arena.tally_of(0));
        total_fractures += arena.towers[0].fractures;
    }

    let n = seeds.len().max(1) as f64;
    (
        RunMetrics {
            score: total_score / n,
            mwh: total_mwh / n,
            fractures: total_fractures,
            mid_shaft_snaps,
            peak_stress: max_stress,
        },
        fracture_tiers,
    )
}

impl From<Weights> for Brain {
    fn from(weights: Weights) -> Self {
        HandBrain(weights)
    }
}

fn neuron_gene(id: usize, inputs: usize, weight: f32) -> Gene {
    Gene {
        allele: Allele::Neuron { id },
        weight,
        value: Some(0.0),
        input_count: Some(inputs),
    }
}

fn input_gene(label: usize, weight: f32) -> Gene {
    Gene {
        allele: Allele::Input { label },
        weight,
        value: None,
        input_count: None,
    }
}

fn bud_spam_genes(zero_buds: usize) -> Vec<Gene> {
    let mut genes = Vec::new();
    for root in 0..CONTROL_COUNT {
        let extra = if root == 0 { zero_buds } else { 0 };
        genes.push(neuron_gene(root, SENSE_COUNT + extra, 0.75));
        for bud in 0..extra {
            genes.push(neuron_gene(20 + bud, 6, 0.0));
            for leaf in 0..6 {
                genes.push(input_gene(leaf, if leaf % 2 == 0 { 0.35 } else { 0.65 }));
            }
        }
        for sense in 0..SENSE_COUNT {
            genes.push(input_gene(
                sense,
                if sense % 2 == 0 { 0.35 } else { 0.65 },
            ));
        }
    }
    genes
}

#[test]
fn scaffold_world_name_is_galebone() {
    assert_eq!(StormArena::NAME, "galebone");
}

#[test]
fn deterministic_replay_with_seeded_population() {
    let run = || {
        let mut game = Game::<StormArena>::start(&[DEFAULT_TOWERS], WORLD_SIZE, 20_261_400);
        let pop = Population::with_seed(DEFAULT_TOWERS, SENSE_COUNT, CONTROL_COUNT, 20_261_401);
        game.adopt(vec![pop]).unwrap();
        let mut round_snapshots = Vec::new();
        for _ in 0..2 {
            for _ in 0..ROUND_TICKS {
                game.play_tick();
            }
            let scores: Vec<i32> = (0..DEFAULT_TOWERS).map(|i| game.world.score(i)).collect();
            let tallies: Vec<u32> = (0..DEFAULT_TOWERS).map(|i| game.world.tally_of(i)).collect();
            let fractures: Vec<u32> = game.world.towers.iter().map(|t| t.fractures).collect();
            round_snapshots.push((scores, tallies, fractures, game.world.storm));
            game.end_round();
        }
        round_snapshots
    };

    assert_eq!(run(), run());
}

#[test]
fn bout_boundaries_and_sync_brains_reinit() {
    let mut arena = StormArena::new(&[2], WORLD_SIZE, 20_261_410);
    assert_eq!(arena.count(), 2);
    let crown_start = crown_world_pos(arena.stacks[0], &arena.towers[0]);
    assert!(crown_start.y > arena.stacks[0].plinth_y + BASE_REF_HEIGHT - 0.1);
    arena.set_blueprint_for_test(0, engineered_blueprint(6));
    arena.set_blueprint_for_test(1, bare_blueprint(13));
    let mut reset_ticks = Vec::new();
    let mut break_energy_before = None;
    let mut restored_at_bout_1 = false;

    for tick in 0..ROUND_TICKS {
        arena.begin_tick();
        if arena.reset_brains() {
            reset_ticks.push(tick);
        }
        if tick == BOUT_TOTAL_TICKS {
            assert_eq!(arena.towers[1].intact_tiers, 13);
            assert_eq!(arena.towers[1].sway, bevy::math::Vec2::ZERO);
            assert_eq!(arena.towers[1].lean, bevy::math::Vec2::ZERO);
            assert!(arena.towers[1].escrow_energy.iter().all(|&e| e == 0.0));
            restored_at_bout_1 = true;
        }
        if tick == BOUT_ACTIVE_TICKS {
            break_energy_before = Some(arena.towers[0].banked_energy);
        }
        let controls = if tick == 5 {
            [[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]; 2]
        } else {
            [
                Brain::from(ENGINEER).controls(&arena.senses(0)),
                [0.0; CONTROL_COUNT],
            ]
        };
        arena.advance(&controls);
        assert!(arena.towers[0].sway.is_finite());
        assert!(arena.towers[0].banked_energy.is_finite());
        if tick == BOUT_TOTAL_TICKS - 1 {
            assert_eq!(Some(arena.towers[0].banked_energy), break_energy_before);
        }
    }

    assert_eq!(reset_ticks, vec![0, 1_250, 2_500, 3_750]);
    assert!(restored_at_bout_1);
    assert!(arena.events.len() <= MAX_EVENTS);

    let net_a = Network::new(SENSE_COUNT, CONTROL_COUNT);
    let net_b = Network::new(SENSE_COUNT, CONTROL_COUNT);
    let rev_before = arena.towers[0].blueprint_revision;
    arena.sync_brains(&[&net_a, &net_b]);
    assert_eq!(arena.towers[0].blueprint_revision, rev_before + 1);
    assert_eq!(arena.towers[0].intact_tiers, BASE_TIERS);
    assert_eq!(arena.towers[0].banked_energy, 0.0);
    assert_eq!(arena.towers[0].shear_penalty, 0.0);
    assert_eq!(arena.towers[0].sway, bevy::math::Vec2::ZERO);
    assert!(arena.towers[0].escrow_energy.iter().all(|&e| e == 0.0));

    let next_id_before_reset = arena.next_event_id;
    arena.reset(&[2]);
    let epoch_azimuth = arena.storm.wind_azimuth;
    assert!(arena.next_event_id >= next_id_before_reset);
    arena.reset(&[2]);
    assert_eq!(arena.storm.wind_azimuth, epoch_azimuth);
    for _ in 2..EVOLVE_INTERVAL {
        arena.reset(&[2]);
    }
    assert_ne!(arena.storm.wind_azimuth, epoch_azimuth);
}

#[test]
fn calibration_ladder_monotone_across_heights() {
    let mut prev_engineered_score = f64::NEG_INFINITY;
    let mut tall_mid_shaft_snaps = 0_u32;

    for total_tiers in [3_usize, 5, 8, 11, 13] {
        let bare = bare_blueprint(total_tiers);
        let braced = braced_blueprint(total_tiers);
        let engineered = engineered_blueprint(total_tiers);

        let passive_m = eval_single_config(&bare, &PASSIVE, &TEST_SEEDS);
        let active_bare_m = eval_single_config(&bare, &ACTIVE_LEAN_ONLY, &TEST_SEEDS);
        let braced_m = eval_single_config(&braced, &ACTIVE_LEAN_ONLY, &TEST_SEEDS);
        let engineered_m = eval_single_config(&engineered, &ENGINEER, &TEST_SEEDS);

        assert!(
            passive_m.score < active_bare_m.score,
            "tiers={total_tiers}: passive {:?} vs active_bare {:?}",
            passive_m,
            active_bare_m
        );
        assert!(
            active_bare_m.score < braced_m.score,
            "tiers={total_tiers}: active_bare {:?} vs braced {:?}",
            active_bare_m,
            braced_m
        );
        assert!(
            braced_m.score < engineered_m.score,
            "tiers={total_tiers}: braced {:?} vs engineered {:?}",
            braced_m,
            engineered_m
        );
        assert!(
            engineered_m.score > prev_engineered_score && engineered_m.mwh > 0.0,
            "tiers={total_tiers}: engineered {:?} <= previous {}",
            engineered_m,
            prev_engineered_score
        );
        prev_engineered_score = engineered_m.score;
        if total_tiers >= 8 {
            tall_mid_shaft_snaps += passive_m.mid_shaft_snaps + active_bare_m.mid_shaft_snaps;
        }
    }

    assert!(
        tall_mid_shaft_snaps > 0,
        "expected mid-shaft snaps leaving lower stumps standing on tall bare poles"
    );
}

#[test]
fn adversary_zero_weight_bud_spam_strictly_penalized() {
    let clean_bp = TowerBlueprint::from_genes(&bud_spam_genes(0));
    let spam_bp = TowerBlueprint::from_genes(&bud_spam_genes(10));

    assert!((clean_bp.designed_height - BASE_REF_HEIGHT).abs() < 1e-5);
    assert!((spam_bp.designed_height - BASE_REF_HEIGHT).abs() < 1e-5);
    assert_eq!(clean_bp.twist_per_tier, 0.0);
    assert_eq!(spam_bp.twist_per_tier, 0.0);
    assert_eq!(
        clean_bp.total_twist(clean_bp.designed_height),
        spam_bp.total_twist(spam_bp.designed_height)
    );
    for k in 0..BASE_TIERS {
        let u_clean = clean_bp.tiers[k].y_mid / clean_bp.designed_height;
        let u_spam = spam_bp.tiers[k].y_mid / spam_bp.designed_height;
        assert!((u_clean - u_spam).abs() < 1e-6);
    }
    assert!(spam_bp.cladding_drag_mult > clean_bp.cladding_drag_mult + 0.25);

    let clean_full = eval_single_config(&clean_bp, &ENGINEER, &TEST_SEEDS);
    let spam_full = eval_single_config(&spam_bp, &ENGINEER, &TEST_SEEDS);
    assert!(
        spam_full.score < clean_full.score,
        "full round: spam {:?} vs clean {:?}",
        spam_full,
        clean_full
    );

    let (clean_bout3, _) = eval_single_bout(&clean_bp, &ENGINEER, 3, &TEST_SEEDS);
    let (spam_bout3, spam_tiers) = eval_single_bout(&spam_bp, &ENGINEER, 3, &TEST_SEEDS);
    assert!(
        spam_tiers.iter().all(|&tier| tier < BASE_TIERS),
        "zero-weight bud triggered phantom fracture: {spam_tiers:?}"
    );
    assert!(
        spam_bout3.score < clean_bout3.score,
        "bout 3 stress: spam {:?} vs clean {:?}",
        spam_bout3,
        clean_bout3
    );
}

#[test]
fn adversary_deliberate_mid_shaft_snap_stub_beaten() {
    let unbraced_13 = bare_blueprint(13);
    let surviving_6 = engineered_blueprint(6);
    let engineered_13 = engineered_blueprint(13);

    let stub_m = eval_single_config(&unbraced_13, &ENGINEER, &TEST_SEEDS);
    let six_m = eval_single_config(&surviving_6, &ENGINEER, &TEST_SEEDS);
    let spire_m = eval_single_config(&engineered_13, &ENGINEER, &TEST_SEEDS);

    assert!(
        stub_m.fractures > 0 && stub_m.mid_shaft_snaps > 0,
        "expected unbraced 13-tier to snap mid-shaft: {stub_m:?}"
    );
    assert_eq!(six_m.fractures, 0, "6-tier spire should survive: {six_m:?}");
    assert_eq!(
        spire_m.fractures, 0,
        "13-tier engineered spire should survive: {spire_m:?}"
    );
    assert!(
        stub_m.score < six_m.score,
        "13-tier snap stub {:?} should lose to surviving 6-tier {:?}",
        stub_m,
        six_m
    );
    assert!(
        six_m.score < spire_m.score,
        "surviving 6-tier {:?} should lose to surviving 13-tier {:?}",
        six_m,
        spire_m
    );
}

#[test]
fn ablation_upwind_lean_beats_passive_and_static_bias() {
    let bp = braced_blueprint(8);
    let active = eval_single_config(&bp, &ENGINEER, &TEST_SEEDS);
    let passive = eval_single_config(&bp, &PASSIVE, &TEST_SEEDS);
    let static_bias = eval_single_config(&bp, &STATIC_BIAS_LEAN, &TEST_SEEDS);

    assert!(
        active.score > passive.score,
        "active {:?} vs passive {:?}",
        active,
        passive
    );
    assert!(
        active.score > static_bias.score,
        "active {:?} vs static_bias {:?}",
        active,
        static_bias
    );

    let (active_b2, _) = eval_single_bout(&bp, &ENGINEER, 2, &TEST_SEEDS);
    let (static_b2, _) = eval_single_bout(&bp, &STATIC_BIAS_LEAN, 2, &TEST_SEEDS);
    assert!(
        active_b2.score > static_b2.score,
        "bout 2 reversal: active {:?} vs static {:?}",
        active_b2,
        static_b2
    );
}

#[test]
fn ablation_gust_timed_feathering_beats_never_and_always_feather() {
    let bp = engineered_blueprint(11);
    let timed = eval_single_config(&bp, &ENGINEER, &TEST_SEEDS);
    let never = eval_single_config(&bp, &NEVER_FEATHER, &TEST_SEEDS);
    let always = eval_single_config(&bp, &ALWAYS_FEATHER, &TEST_SEEDS);

    assert!(
        timed.score > never.score,
        "timed {:?} vs never {:?}",
        timed,
        never
    );
    assert!(
        timed.score > always.score,
        "timed {:?} vs always {:?}",
        timed,
        always
    );
}

#[test]
fn ablation_active_tmd_and_recurrent_dampers_beat_passive_tmd() {
    let hidden: Vec<(usize, f32)> = (0..7).map(|i| (10 + i, 0.9)).collect();
    let trusses = full_trusses(10);
    let dampers = vec![(2, 0.9), (4, 0.9), (6, 0.9), (8, 0.9)];
    let damped_bp =
        TowerBlueprint::synthetic(&hidden, &trusses, &dampers, 36, 0.35, [0.8; CONTROL_COUNT]);
    let undamped_bp =
        TowerBlueprint::synthetic(&hidden, &trusses, &[], 36, 0.35, [0.8; CONTROL_COUNT]);

    let active = eval_single_config(&damped_bp, &ENGINEER, &TEST_SEEDS);
    let passive_tmd = eval_single_config(&damped_bp, &ENGINEER_NO_TMD, &TEST_SEEDS);
    let no_dampers = eval_single_config(&undamped_bp, &ENGINEER, &TEST_SEEDS);

    assert!(
        active.score > passive_tmd.score,
        "active TMD {:?} vs passive TMD {:?}",
        active,
        passive_tmd
    );
    assert!(
        active.score > no_dampers.score,
        "active TMD {:?} vs no dampers {:?}",
        active,
        no_dampers
    );
}

#[test]
fn ablation_jump_forward_trusses_save_tall_spires() {
    let hidden: Vec<(usize, f32)> = (0..8).map(|i| (10 + 2 * i, 0.95)).collect();
    let trusses = full_trusses(11);
    let dampers = vec![(0, 0.9), (2, 0.9), (4, 0.9), (6, 0.9)];
    let unbraced = TowerBlueprint::synthetic(&hidden, &[], &dampers, 34, 0.45, [0.85; CONTROL_COUNT]);
    let braced =
        TowerBlueprint::synthetic(&hidden, &trusses, &dampers, 34, 0.45, [0.85; CONTROL_COUNT]);
    let unbraced_m = eval_single_config(&unbraced, &ENGINEER, &TEST_SEEDS);
    let braced_m = eval_single_config(&braced, &ENGINEER, &TEST_SEEDS);

    assert!(
        braced_m.fractures < unbraced_m.fractures,
        "braced {:?} vs unbraced {:?}",
        braced_m,
        unbraced_m
    );
    assert!(
        braced_m.score > unbraced_m.score,
        "braced {:?} vs unbraced {:?}",
        braced_m,
        unbraced_m
    );
}

#[test]
fn ablation_helical_twist_suppresses_vortex_whip() {
    let straight_hidden: Vec<(usize, f32)> = (0..8).map(|i| (10 + i, 0.95)).collect();
    let twisted_hidden: Vec<(usize, f32)> = (0..8).map(|i| (10 + 2 * i, 0.95)).collect();
    let trusses = full_trusses(11);
    let straight_bp = TowerBlueprint::synthetic(
        &straight_hidden,
        &trusses,
        &[],
        38,
        0.35,
        [0.8; CONTROL_COUNT],
    );
    let twisted_bp = TowerBlueprint::synthetic(
        &twisted_hidden,
        &trusses,
        &[],
        38,
        0.35,
        [0.8; CONTROL_COUNT],
    );
    assert!(straight_bp.twist_per_tier.abs() < 1e-6);
    assert!(twisted_bp.twist_per_tier.abs() > 0.35);

    let straight_m = eval_single_config(&straight_bp, &ENGINEER_NO_TMD, &TEST_SEEDS);
    let twisted_m = eval_single_config(&twisted_bp, &ENGINEER_NO_TMD, &TEST_SEEDS);

    assert!(
        twisted_m.score > straight_m.score,
        "twisted {:?} vs straight {:?}",
        twisted_m,
        straight_m
    );
    assert!(
        twisted_m.peak_stress < straight_m.peak_stress || twisted_m.fractures < straight_m.fractures,
        "expected twist to cut stress or fractures: twisted {:?} vs straight {:?}",
        twisted_m,
        straight_m
    );
}

#[test]
fn ablation_pruned_leaves_beat_bloated_leaves() {
    let hidden: Vec<(usize, f32)> = (0..6).map(|i| (10 + 2 * i, 0.9)).collect();
    let trusses = full_trusses(9);
    let dampers = vec![(2, 0.8), (5, 0.8)];
    let pruned =
        TowerBlueprint::synthetic(&hidden, &trusses, &dampers, 20, 0.35, [0.8; CONTROL_COUNT]);
    let bloated =
        TowerBlueprint::synthetic(&hidden, &trusses, &dampers, 110, 0.35, [0.8; CONTROL_COUNT]);
    assert!(pruned.cladding_drag_mult < bloated.cladding_drag_mult);

    let pruned_m = eval_single_config(&pruned, &ENGINEER, &TEST_SEEDS);
    let bloated_m = eval_single_config(&bloated, &ENGINEER, &TEST_SEEDS);
    assert!(
        pruned_m.score > bloated_m.score,
        "pruned {:?} vs bloated {:?}",
        pruned_m,
        bloated_m
    );
}

fn eval_population_held_out(pop: &Population<f32>, seeds: &[u64]) -> (f64, f64, f64) {
    let count = pop.species().len();
    let mut score_sum = 0.0_f64;
    let mut mwh_sum = 0.0_f64;
    let mut height_sum = 0.0_f64;
    let mut samples = 0.0_f64;

    for &seed in seeds {
        let mut clones = pop.species().to_vec();
        let mut arena = StormArena::new(&[count], WORLD_SIZE, seed);
        let refs: Vec<&Network<f32>> = clones.iter().map(|s| s.ann()).collect();
        arena.sync_brains(&refs);
        for _ in 0..ROUND_TICKS {
            arena.begin_tick();
            let reset = arena.reset_brains();
            let mut controls = vec![[0.0; CONTROL_COUNT]; count];
            for (actor, spec) in clones.iter_mut().enumerate() {
                if reset {
                    spec.reset_state();
                }
                let senses = arena.senses(actor);
                spec.update_input(&senses);
                let out = spec.evaluate();
                controls[actor].copy_from_slice(&out[..CONTROL_COUNT]);
            }
            arena.advance(&controls);
        }
        for actor in 0..count {
            score_sum += f64::from(arena.score(actor));
            mwh_sum += f64::from(arena.tally_of(actor));
            height_sum += f64::from(arena.towers[actor].blueprint.designed_height);
            samples += 1.0;
        }
    }

    (score_sum / samples, mwh_sum / samples, height_sum / samples)
}

#[test]
#[ignore]
fn galebone_training_report() {
    let mut game = Game::<StormArena>::start(&[DEFAULT_TOWERS], WORLD_SIZE, 20_261_500);
    let seeded = Population::with_seed(DEFAULT_TOWERS, SENSE_COUNT, CONTROL_COUNT, 20_261_501);
    game.adopt(vec![seeded]).unwrap();
    let initial_pop = game.settled[0].clone();

    println!("gen   mean_score  best_score    mwh  intact  mean_h  hidden  trusses  dampers  leaves");
    let total_gens = 160;
    for round in 0..total_gens {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let scores: Vec<i32> = (0..DEFAULT_TOWERS).map(|i| game.world.score(i)).collect();
        let mean_score = scores.iter().map(|&s| f64::from(s)).sum::<f64>() / DEFAULT_TOWERS as f64;
        let best_score = scores.iter().copied().max().unwrap_or(0);
        let mwh = game.tally(0);
        let mean_intact = game
            .world
            .towers
            .iter()
            .map(|t| t.intact_tiers as f32)
            .sum::<f32>()
            / DEFAULT_TOWERS as f32;
        let mean_h = game
            .world
            .towers
            .iter()
            .map(|t| t.blueprint.designed_height)
            .sum::<f32>()
            / DEFAULT_TOWERS as f32;
        let hidden: usize = game
            .world
            .towers
            .iter()
            .map(|t| t.blueprint.hidden_count)
            .sum();
        let trusses: usize = game
            .world
            .towers
            .iter()
            .map(|t| t.blueprint.trusses.len())
            .sum();
        let dampers: usize = game
            .world
            .towers
            .iter()
            .map(|t| t.blueprint.dampers.len())
            .sum();
        let leaves = game
            .world
            .towers
            .iter()
            .map(|t| t.blueprint.leaf_count as f32)
            .sum::<f32>()
            / DEFAULT_TOWERS as f32;
        if round % 10 == 0 || round + 1 == total_gens {
            println!(
                "{round:3}  {:11.1}  {:10}  {:5}  {:6.2}  {:6.1}  {:6}  {:7}  {:7}  {:6.1}",
                mean_score, best_score, mwh, mean_intact, mean_h, hidden, trusses, dampers, leaves
            );
        }
        game.end_round();
    }

    let final_pop = game.settled[0].clone();
    let held_out_seeds = [99_001, 99_002, 99_003, 99_004];
    let (early_score, early_mwh, early_h) = eval_population_held_out(&initial_pop, &held_out_seeds);
    let (late_score, late_mwh, late_h) = eval_population_held_out(&final_pop, &held_out_seeds);
    let final_bps: Vec<TowerBlueprint> = final_pop
        .species()
        .iter()
        .map(|s| TowerBlueprint::from_network(s.ann()))
        .collect();
    let total_hidden: usize = final_bps.iter().map(|bp| bp.hidden_count).sum();
    let total_trusses: usize = final_bps.iter().map(|bp| bp.trusses.len()).sum();
    let total_dampers: usize = final_bps.iter().map(|bp| bp.dampers.len()).sum();
    println!(
        "held-out -> gen0: score {early_score:.1}, mwh {early_mwh:.1}, height {early_h:.1}m | final: score {late_score:.1}, mwh {late_mwh:.1}, height {late_h:.1}m, hidden {total_hidden}, trusses {total_trusses}, dampers {total_dampers}"
    );

    assert!(
        late_score > early_score && late_mwh > early_mwh,
        "expected final population to beat gen 0 on held-out storms"
    );
    assert!(
        late_h > early_h + 1.0 && total_hidden > 0 && (total_trusses + total_dampers) > 0,
        "expected final population to evolve taller spires with structural genes"
    );
}

#[test]
#[ignore]
fn export_visual_bench_population() {
    let mut game = Game::<StormArena>::start(&[DEFAULT_TOWERS], WORLD_SIZE, 20_261_500);
    let seeded = Population::with_seed(DEFAULT_TOWERS, SENSE_COUNT, CONTROL_COUNT, 20_261_501);
    game.adopt(vec![seeded]).unwrap();

    for _ in 0..150 {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        game.end_round();
    }

    let dir = std::path::Path::new("tmp/galebone-bench");
    std::fs::create_dir_all(dir).unwrap();
    let file = dir.join("gen150.bc");
    game.settled[0].save_to_file(&file).unwrap();

    let mut max_hidden = 0_usize;
    let mut max_trusses = 0_usize;
    let mut max_dampers = 0_usize;
    let mut max_height = 0.0_f32;
    for s in game.settled[0].species() {
        let bp = TowerBlueprint::from_network(s.ann());
        max_hidden = max_hidden.max(bp.hidden_count);
        max_trusses = max_trusses.max(bp.trusses.len());
        max_dampers = max_dampers.max(bp.dampers.len());
        max_height = max_height.max(bp.designed_height);
    }
    println!(
        "saved {} -> max_hidden={max_hidden}, max_trusses={max_trusses}, max_dampers={max_dampers}, max_height={max_height:.1}m",
        file.display()
    );

    let loaded = Population::<f32>::load_from_file(&file).unwrap();
    assert_eq!(loaded.species().len(), DEFAULT_TOWERS);
    assert_eq!(loaded.generation(), 150 / EVOLVE_INTERVAL);
}
