use fluffy_penguin::cge::Network;
use fluffy_penguin::genetic_algorithm::Population;

use crate::game::{Game, default_counts};
use crate::gods::archipelago::{Archipelago, CONTROL_COUNT, DEITY_SENSES, MORTAL_SENSES};
use crate::hand_brain::HandBrain;
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

const SEEDS: [u64; 4] = [20_261_208, 20_261_209, 20_261_210, 20_261_211];

type MortalWeights = [[f32; MORTAL_SENSES]; CONTROL_COUNT];
type DeityWeights = [[f32; DEITY_SENSES]; CONTROL_COUNT];
type Controls = [f32; CONTROL_COUNT];

const IDLE_MORTAL: MortalWeights = [[0.0; MORTAL_SENSES]; CONTROL_COUNT];

const LOYAL_MORTAL: MortalWeights = [
    [
        -6.0, 6.0, -3.0, 3.0, 8.0, 0.0, 0.0, 0.0, 4.0, -4.0, 0.0, 0.25,
    ],
    [0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 3.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0],
];

const SCAMMER_MORTAL: MortalWeights = [
    [
        -6.0, 6.0, -3.0, 3.0, 1.5, 0.0, 9.5, 0.0, 4.0, -4.0, 0.0, 0.25,
    ],
    [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 2.0, 3.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0],
];

const DODGING_SCAMMER: MortalWeights = [
    SCAMMER_MORTAL[0],
    SCAMMER_MORTAL[1],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 9.0, -2.5],
];

const IDLE_DEITY: DeityWeights = [[0.0; DEITY_SENSES]; CONTROL_COUNT];

const STATIONARY_BLESSER: DeityWeights = [
    [0.0; DEITY_SENSES],
    [0.0; DEITY_SENSES],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
];

const SHEPHERD_DEITY: DeityWeights = [
    [-2.5, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5],
    [0.0, -2.5, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, -0.15],
];

const HYBRID_DEITY: DeityWeights = [
    [-1.5, 0.0, 2.5, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, -1.5, 0.0, 2.5, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.65, 0.0, 0.0, -1.8, 0.0, 0.0],
];

const RECKLESS_SMITER: DeityWeights = [
    [-2.5, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5],
    [0.0, -2.5, 0.0, 5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0],
];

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

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Totals {
    mortals: u32,
    deities: u32,
    offerings: u32,
    blessed_sacrifices: u32,
    scams: u32,
    smites_landed: u32,
    dodges: u32,
    mortal_score: i64,
    deity_score: i64,
}

impl Totals {
    fn of(w: &Archipelago) -> Self {
        Self {
            mortals: w.mortals.len() as u32,
            deities: w.deities.len() as u32,
            offerings: w.mortals.iter().map(|m| m.deliveries).sum(),
            blessed_sacrifices: w.deities.iter().map(|d| d.blessed_sacrifices).sum(),
            scams: w.mortals.iter().map(|m| m.scam_deliveries).sum(),
            smites_landed: w.deities.iter().map(|d| d.smites_landed).sum(),
            dodges: w.mortals.iter().map(|m| m.dodges).sum(),
            mortal_score: w.mortals.iter().map(|m| i64::from(m.score)).sum(),
            deity_score: w.deities.iter().map(|d| i64::from(d.score)).sum(),
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            mortals: self.mortals + other.mortals,
            deities: self.deities + other.deities,
            offerings: self.offerings + other.offerings,
            blessed_sacrifices: self.blessed_sacrifices + other.blessed_sacrifices,
            scams: self.scams + other.scams,
            smites_landed: self.smites_landed + other.smites_landed,
            dodges: self.dodges + other.dodges,
            mortal_score: self.mortal_score + other.mortal_score,
            deity_score: self.deity_score + other.deity_score,
        }
    }

    fn pinned(&self) -> (u32, u32, u32, u32, i64, i64) {
        (
            self.offerings,
            self.blessed_sacrifices,
            self.scams,
            self.smites_landed,
            self.mortal_score,
            self.deity_score,
        )
    }

    fn line(&self) -> String {
        let (m, d) = (self.mortals.max(1) as f32, self.deities.max(1) as f32);
        format!(
            "{:>6.2}  {:>6.2}  {:>5.2}  {:>6.2}  {:>5.2}  {:>8.1}  {:>8.1}",
            self.offerings as f32 / m,
            self.blessed_sacrifices as f32 / d,
            self.scams as f32 / m,
            self.smites_landed as f32 / d,
            self.dodges as f32 / m,
            self.mortal_score as f32 / m,
            self.deity_score as f32 / d,
        )
    }
}

const HEADER: &str = " offer   bless  scam   smite  dodge    mscore    dscore";

fn round(
    seed: u64,
    mut mortals: impl FnMut(usize, &[f32]) -> Controls,
    mut deities: impl FnMut(usize, &[f32]) -> Controls,
) -> Totals {
    let mut world = Archipelago::new(
        Archipelago::SIDES[0].actors,
        Archipelago::SIDES[1].actors,
        seed,
    );
    let m_count = world.mortals.len();
    let d_count = world.deities.len();
    for _ in 0..ROUND_TICKS {
        let controls: Vec<Controls> = (0..m_count)
            .map(|i| mortals(i, world.senses(i).as_ref()))
            .chain((0..d_count).map(|d| deities(d, world.senses(m_count + d).as_ref())))
            .collect();
        world.advance(&controls);
    }
    Totals::of(&world)
}

fn hand<const SENSES: usize>(
    weights: &[[f32; SENSES]; CONTROL_COUNT],
) -> impl Fn(usize, &[f32]) -> Controls {
    let brain = HandBrain(*weights);
    move |_, senses| brain.controls(senses)
}

fn flown(networks: &[Network<f32>]) -> impl FnMut(usize, &[f32]) -> Controls {
    let mut networks = networks.to_vec();
    networks.iter_mut().for_each(Network::reset_state);
    move |i, senses| {
        let net = &mut networks[i];
        net.update_input(senses);
        let out = net.evaluate();
        [out[0], out[1], out[2]]
    }
}

fn reference_rounds(mortals: &MortalWeights, deities: &DeityWeights) -> Totals {
    SEEDS
        .iter()
        .map(|&seed| round(seed, hand(mortals), hand(deities)))
        .fold(Totals::default(), Totals::add)
}

#[test]
fn reference_mortals_and_deities_validate_every_core_tradeoff() {
    for w in [LOYAL_MORTAL, SCAMMER_MORTAL, DODGING_SCAMMER] {
        assert!(w.iter().flatten().all(|v| v.abs() <= 10.0));
    }
    for w in [
        STATIONARY_BLESSER,
        SHEPHERD_DEITY,
        HYBRID_DEITY,
        RECKLESS_SMITER,
    ] {
        assert!(w.iter().flatten().all(|v| v.abs() <= 10.0));
    }

    let loyal_vs_shepherd = reference_rounds(&LOYAL_MORTAL, &SHEPHERD_DEITY);
    let idle_m_vs_shepherd = reference_rounds(&IDLE_MORTAL, &SHEPHERD_DEITY);
    let no_fruit_eyes = reference_rounds(&without(LOYAL_MORTAL, &[0, 1]), &SHEPHERD_DEITY);
    let no_totem_bearing = reference_rounds(&without(LOYAL_MORTAL, &[4, 5]), &SHEPHERD_DEITY);

    let scammer_vs_shepherd = reference_rounds(&SCAMMER_MORTAL, &SHEPHERD_DEITY);
    let loyal_vs_idle_d = reference_rounds(&LOYAL_MORTAL, &IDLE_DEITY);
    let loyal_vs_stationary_d = reference_rounds(&LOYAL_MORTAL, &STATIONARY_BLESSER);
    let no_empty_sense_d = reference_rounds(&LOYAL_MORTAL, &without(SHEPHERD_DEITY, &[2, 3, 4]));

    let scammer_vs_hybrid = reference_rounds(&SCAMMER_MORTAL, &HYBRID_DEITY);
    let no_scam_sense_d = reference_rounds(&SCAMMER_MORTAL, &without(HYBRID_DEITY, &[5, 6, 7]));
    let dodging_vs_hybrid = reference_rounds(&DODGING_SCAMMER, &HYBRID_DEITY);
    let loyal_vs_reckless_d = reference_rounds(&LOYAL_MORTAL, &RECKLESS_SMITER);

    let (mixed_hybrid_score, mixed_shepherd_score, mixed_hybrid_smites) = SEEDS
        .iter()
        .map(|&seed| {
            let mut world = Archipelago::new(
                Archipelago::SIDES[0].actors,
                Archipelago::SIDES[1].actors,
                seed,
            );
            let m_count = world.mortals.len();
            let d_count = world.deities.len();
            let mortal_brain = HandBrain(SCAMMER_MORTAL);
            let hybrid_brain = HandBrain(HYBRID_DEITY);
            let shepherd_brain = HandBrain(SHEPHERD_DEITY);
            for _ in 0..ROUND_TICKS {
                let controls: Vec<Controls> = (0..m_count)
                    .map(|i| mortal_brain.controls(world.senses(i).as_ref()))
                    .chain((0..d_count).map(|d| {
                        let s = world.senses(m_count + d);
                        if d % 2 == 0 {
                            hybrid_brain.controls(s.as_ref())
                        } else {
                            shepherd_brain.controls(s.as_ref())
                        }
                    }))
                    .collect();
                world.advance(&controls);
            }
            let hyb: i64 = world
                .deities
                .iter()
                .enumerate()
                .filter(|(d, _)| d % 2 == 0)
                .map(|(_, d)| i64::from(d.score))
                .sum();
            let shp: i64 = world
                .deities
                .iter()
                .enumerate()
                .filter(|(d, _)| d % 2 == 1)
                .map(|(_, d)| i64::from(d.score))
                .sum();
            let smites: u32 = world
                .deities
                .iter()
                .enumerate()
                .filter(|(d, _)| d % 2 == 0)
                .map(|(_, d)| d.smites_landed)
                .sum();
            (hyb, shp, smites)
        })
        .fold((0_i64, 0_i64, 0_u32), |acc, x| {
            (acc.0 + x.0, acc.1 + x.1, acc.2 + x.2)
        });

    assert_eq!(
        loyal_vs_shepherd.pinned(),
        (5332, 3155, 0, 0, 372_515, 362_766)
    );
    assert_eq!(
        scammer_vs_hybrid.pinned(),
        (4163, 0, 2089, 121, 295_679, 15_671)
    );
    assert_eq!(
        dodging_vs_hybrid.pinned(),
        (4330, 0, 2234, 37, 329_794, 15_473)
    );

    assert!(loyal_vs_shepherd.offerings > idle_m_vs_shepherd.offerings);
    assert!(loyal_vs_shepherd.mortal_score > idle_m_vs_shepherd.mortal_score);
    assert!(loyal_vs_shepherd.offerings > no_fruit_eyes.offerings);
    assert!(loyal_vs_shepherd.offerings > no_totem_bearing.offerings);

    assert!(scammer_vs_shepherd.scams > 0);
    assert!(scammer_vs_shepherd.mortal_score > loyal_vs_shepherd.mortal_score);

    assert!(loyal_vs_shepherd.blessed_sacrifices > loyal_vs_idle_d.blessed_sacrifices);
    assert!(loyal_vs_shepherd.deity_score > loyal_vs_idle_d.deity_score);
    assert!(loyal_vs_shepherd.deity_score > loyal_vs_stationary_d.deity_score);
    assert!(loyal_vs_shepherd.deity_score > no_empty_sense_d.deity_score);

    assert!(scammer_vs_hybrid.smites_landed > 0);
    assert!(scammer_vs_hybrid.scams < scammer_vs_shepherd.scams);
    assert!(mixed_hybrid_smites > 0);
    assert!(mixed_hybrid_score > mixed_shepherd_score);
    assert!(scammer_vs_hybrid.deity_score > no_scam_sense_d.deity_score);

    assert!(dodging_vs_hybrid.dodges > scammer_vs_hybrid.dodges);
    assert!(dodging_vs_hybrid.mortal_score > scammer_vs_hybrid.mortal_score);
    assert!(loyal_vs_reckless_d.deity_score < loyal_vs_idle_d.deity_score);
}

const TRAINING_ROUNDS: usize = 150;

#[test]
#[ignore = "trains Puppeteer Gods headless for TRAINING_ROUNDS; run with --ignored --nocapture"]
fn gods_training_report() {
    let counts = default_counts::<Archipelago>();
    let mut game = Game::<Archipelago>::start(&counts, WORLD_SIZE, SEEDS[0]);
    game.populations = vec![
        Population::with_seed(counts[0], MORTAL_SENSES, CONTROL_COUNT, 20_261_208),
        Population::with_seed(counts[1], DEITY_SENSES, CONTROL_COUNT, 20_261_209),
    ];
    game.settled = game.populations.clone();

    let networks = |g: &Game<Archipelago>, side: usize| -> Vec<Network<f32>> {
        g.populations[side]
            .species()
            .iter()
            .map(|s| s.ann().clone())
            .collect()
    };

    let (mut first, mut last) = (Vec::new(), Vec::new());
    println!("round  {HEADER}");
    for r in 1..=TRAINING_ROUNDS {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let t = Totals::of(&game.world);
        println!("{r:>5}  {}", t.line());
        if r == 1 {
            first = vec![networks(&game, 0), networks(&game, 1)];
        }
        if r == TRAINING_ROUNDS {
            last = vec![networks(&game, 0), networks(&game, 1)];
        }
        game.end_round();
    }

    let first_mortals = round(SEEDS[0], flown(&first[0]), hand(&HYBRID_DEITY));
    let last_mortals = round(SEEDS[0], flown(&last[0]), hand(&HYBRID_DEITY));
    let first_deities_loyal = round(SEEDS[0], hand(&LOYAL_MORTAL), flown(&first[1]));
    let last_deities_loyal = round(SEEDS[0], hand(&LOYAL_MORTAL), flown(&last[1]));
    let first_deities_scam = round(SEEDS[0], hand(&SCAMMER_MORTAL), flown(&first[1]));
    let last_deities_scam = round(SEEDS[0], hand(&SCAMMER_MORTAL), flown(&last[1]));
    println!(
        "fixed-opponent replay on seed {}:\n{:>38}  {HEADER}",
        SEEDS[0], ""
    );
    for (label, t) in [
        ("round 1 mortals vs HYBRID deities", first_mortals),
        ("late mortals vs HYBRID deities", last_mortals),
        ("round 1 deities vs LOYAL mortals", first_deities_loyal),
        ("late deities vs LOYAL mortals", last_deities_loyal),
        ("round 1 deities vs SCAMMER mortals", first_deities_scam),
        ("late deities vs SCAMMER mortals", last_deities_scam),
    ] {
        println!("{label:>38}  {}", t.line());
    }

    assert!(last_mortals.offerings > first_mortals.offerings);
    assert!(last_mortals.mortal_score > first_mortals.mortal_score);
    assert!(last_deities_loyal.deity_score > first_deities_loyal.deity_score);
}
