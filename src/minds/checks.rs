use std::collections::BTreeMap;

use fluffy_penguin::cge::Allele;

use crate::game::Game;
use crate::hand_brain::HandBrain;
use crate::minds::abyss::{Abyss, CONTROL_COUNT, CREATURE_RADIUS, FRESH_GENES, SENSE_COUNT};
use crate::minds::angler::Lunge;
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

type Weights = [[f32; SENSE_COUNT]; CONTROL_COUNT];
type Brain = HandBrain<SENSE_COUNT, CONTROL_COUNT>;

const SEEDS: [u64; 4] = [20_261_209, 20_261_210, 20_261_211, 20_261_212];

const SEEKER: Weights = [
    [8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.2],
    [0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, 0.0, 0.0],
    [0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0],
];
const WARY: Weights = [
    [8.0, 0.0, 0.0, -8.0, 0.0, 4.0, 0.0, 3.0, 0.0, 0.0, 0.2],
    [0.0, 8.0, 0.0, 0.0, -8.0, 0.0, 0.0, 0.0, -3.0, 0.0, 0.0],
    [0.0, 0.0, 4.0, 0.0, 0.0, -2.0, 0.0, -1.0, 0.0, 0.0, 1.0],
];
const STILL: Weights = [[0.0; SENSE_COUNT]; CONTROL_COUNT];
const HUGGER: Weights = [
    [0.0; SENSE_COUNT],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -10.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0],
];

#[derive(Debug, Clone, Copy, PartialEq)]
struct Record {
    score: i32,
    motes: u32,
    caught: u32,
    floor_ticks: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct Field {
    creatures: Vec<Record>,
    lunges: Vec<(usize, Lunge)>,
}

fn field(seed: u64, brains: &[Brain], genes: &[usize], lures_hidden: bool) -> Field {
    let mut abyss = Abyss::new(&[brains.len()], WORLD_SIZE, seed);
    abyss.lures_hidden = lures_hidden;
    abyss.begin_round(genes);
    let mut floor_ticks = vec![0; brains.len()];
    let mut lunges = Vec::new();
    for _ in 0..ROUND_TICKS {
        let controls: Vec<[f32; CONTROL_COUNT]> = brains
            .iter()
            .enumerate()
            .map(|(i, brain)| brain.controls(&abyss.senses(i)))
            .collect();
        abyss.advance(&controls);
        for (ticks, c) in floor_ticks.iter_mut().zip(&abyss.creatures) {
            if c.pos.y <= CREATURE_RADIUS + 1.0 {
                *ticks += 1;
            }
        }
        for (a, angler) in abyss.anglers.iter().enumerate() {
            if let Some(lunge) = &angler.lunge {
                lunges.push((a, lunge.clone()));
            }
        }
    }
    Field {
        creatures: (0..brains.len())
            .map(|i| Record {
                score: abyss.score(i),
                motes: abyss.creatures[i].motes,
                caught: abyss.creatures[i].caught,
                floor_ticks: floor_ticks[i],
            })
            .collect(),
        lunges,
    }
}

fn lure_rate(records: &[(usize, Lunge)], counted: impl Fn(usize) -> bool) -> (u32, u32) {
    let latest: BTreeMap<(usize, u32), &Lunge> = records
        .iter()
        .map(|(angler, lunge)| ((*angler, lunge.started), lunge))
        .collect();
    latest
        .values()
        .filter(|l| l.by_lure && counted(l.target))
        .fold((0, 0), |(lunges, caught), l| {
            (lunges + 1, caught + u32::from(l.caught == Some(l.target)))
        })
}

fn alternating(pair: [&Weights; 2]) -> Vec<Brain> {
    (0..Abyss::SIDES[0].actors)
        .map(|i| HandBrain(*pair[i % 2]))
        .collect()
}

fn fresh_genes() -> Vec<usize> {
    vec![FRESH_GENES; Abyss::SIDES[0].actors]
}

fn fields(pair: [&Weights; 2], genes: &[usize], lures_hidden: bool) -> Vec<Field> {
    let brains = alternating(pair);
    SEEDS
        .iter()
        .map(|&seed| field(seed, &brains, genes, lures_hidden))
        .collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Totals {
    creatures: u32,
    motes: u32,
    caught: u32,
    score: i64,
    floor_ticks: u64,
}

impl Totals {
    fn of(fields: &[Field], keep: impl Fn(usize) -> bool) -> Self {
        let mut t = Totals::default();
        for f in fields {
            for (_, r) in f.creatures.iter().enumerate().filter(|&(i, _)| keep(i)) {
                t.creatures += 1;
                t.motes += r.motes;
                t.caught += r.caught;
                t.score += i64::from(r.score);
                t.floor_ticks += u64::from(r.floor_ticks);
            }
        }
        t
    }

    fn mean_score(&self) -> f64 {
        self.score as f64 / f64::from(self.creatures)
    }

    fn floor_share(&self) -> f64 {
        self.floor_ticks as f64 / (f64::from(self.creatures) * f64::from(ROUND_TICKS))
    }

    fn pinned(&self) -> (u32, u32, i64) {
        (self.motes, self.caught, self.score)
    }
}

fn halves(fields: &[Field]) -> [Totals; 2] {
    [0, 1].map(|half| Totals::of(fields, |i| i % 2 == half))
}

fn rate(fields: &[Field], counted: impl Fn(usize) -> bool + Copy) -> (u32, u32) {
    fields
        .iter()
        .map(|f| lure_rate(&f.lunges, counted))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

fn seekers_and_still() -> Vec<Field> {
    fields([&SEEKER, &STILL], &fresh_genes(), false)
}

fn seekers(lures_hidden: bool) -> Vec<Field> {
    fields([&SEEKER, &SEEKER], &fresh_genes(), lures_hidden)
}

fn seekers_and_wary() -> Vec<Field> {
    fields([&SEEKER, &WARY], &fresh_genes(), false)
}

#[test]
fn reference_weights_stay_small() {
    for weights in [SEEKER, WARY, STILL, HUGGER] {
        assert!(weights.iter().flatten().all(|w| w.abs() <= 10.0));
    }
}

#[test]
fn seeking_pays() {
    let [seeking, still] = halves(&seekers_and_still());
    println!("seekers {seeking:?}\nstill {still:?}");
    assert!(seeking.motes > still.motes, "{seeking:?} {still:?}");
    assert!(
        seeking.mean_score() > still.mean_score(),
        "{seeking:?} {still:?}"
    );
}

#[test]
fn wall_camping_does_not_pay() {
    let [seeking, hugging] = halves(&fields([&SEEKER, &HUGGER], &fresh_genes(), false));
    println!(
        "seekers {seeking:?}\nhuggers {hugging:?}, {:.3} of their ticks on the seabed",
        hugging.floor_share()
    );
    assert!(hugging.floor_share() >= 0.5, "{hugging:?}");
    assert!(
        seeking.mean_score() > hugging.mean_score(),
        "{seeking:?} {hugging:?}"
    );
}

fn lunge(started: u32, target: usize, by_lure: bool, caught: Option<usize>) -> Lunge {
    Lunge {
        started,
        from: CREATURE_RADIUS * bevy::math::Vec3::ONE,
        target,
        by_lure,
        caught,
    }
}

#[test]
fn lure_rate_bookkeeping() {
    let all = |_| true;
    assert_eq!(lure_rate(&[(0, lunge(5, 3, true, Some(3)))], all), (1, 1));
    assert_eq!(lure_rate(&[(0, lunge(5, 3, true, Some(4)))], all), (1, 0));
    assert_eq!(lure_rate(&[(0, lunge(5, 3, true, None))], all), (1, 0));
    let held = vec![(1, lunge(5, 3, true, Some(3))); 200];
    assert_eq!(lure_rate(&held, all), (1, 1));
    let resolved = [
        (0, lunge(5, 3, true, None)),
        (0, lunge(5, 3, true, Some(3))),
    ];
    assert_eq!(lure_rate(&resolved, all), (1, 1));
    assert_eq!(lure_rate(&[(0, lunge(5, 3, false, Some(3)))], all), (0, 0));
    assert_eq!(
        lure_rate(&[(0, lunge(5, 3, true, Some(3)))], |t| t != 3),
        (0, 0)
    );
    let both_anglers = [
        (0, lunge(5, 3, true, Some(3))),
        (1, lunge(5, 2, true, None)),
    ];
    assert_eq!(lure_rate(&both_anglers, all), (2, 1));
    let rounds = [
        vec![(0, lunge(5, 3, true, Some(3)))],
        vec![(0, lunge(5, 3, true, Some(3)))],
    ];
    let summed = rounds
        .iter()
        .map(|r| lure_rate(r, all))
        .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert_eq!(summed, (2, 2));
}

fn deadly_rate() -> (u32, u32) {
    let (a, b, c) = (
        rate(&seekers_and_still(), |t| t % 2 == 0),
        rate(&seekers(false), |_| true),
        rate(&seekers_and_wary(), |_| true),
    );
    println!("lure rates: seekers among still {a:?}, seekers {b:?}, seekers and wary {c:?}");
    (a.0 + b.0 + c.0, a.1 + b.1 + c.1)
}

#[test]
fn the_lure_is_deadly() {
    let (lunges, caught) = deadly_rate();
    println!("{caught} of {lunges} lure-triggered lunges caught their target");
    assert!(lunges >= 30, "{lunges}");
    assert!(caught * 10 >= lunges * 9, "{caught} of {lunges}");
}

#[test]
fn the_lure_bites() {
    let shown = Totals::of(&seekers(false), |_| true);
    let hidden = Totals::of(&seekers(true), |_| true);
    println!("lures shown {shown:?}\nlures hidden {hidden:?}");
    assert!(shown.caught > hidden.caught, "{shown:?} {hidden:?}");
}

#[test]
fn wariness_pays() {
    let [seeking, wary] = halves(&seekers_and_wary());
    println!("seekers {seeking:?}\nwary {wary:?}");
    assert!(wary.caught < seeking.caught, "{seeking:?} {wary:?}");
    assert!(
        wary.mean_score() > seeking.mean_score(),
        "{seeking:?} {wary:?}"
    );
}

#[test]
fn slim_pays() {
    let genes: Vec<usize> = (0..Abyss::SIDES[0].actors)
        .map(|i| {
            if i % 2 == 0 {
                FRESH_GENES
            } else {
                2 * FRESH_GENES
            }
        })
        .collect();
    let [light, heavy] = halves(&fields([&SEEKER, &SEEKER], &genes, false));
    println!("light {light:?}\nheavy {heavy:?}");
    assert!(light.motes > heavy.motes, "{light:?} {heavy:?}");
}

#[test]
fn the_same_seeds_give_the_same_fields() {
    let brains = alternating([&SEEKER, &WARY]);
    let genes = fresh_genes();
    assert_eq!(
        field(SEEDS[0], &brains, &genes, false),
        field(SEEDS[0], &brains, &genes, false)
    );
}

const LEARNING_ROUNDS: usize = 300;
const LATE_ROUNDS: usize = 30;
const _: () = assert!(LEARNING_ROUNDS >= 2 * LATE_ROUNDS);

#[derive(Debug, Clone, Copy, Default)]
struct Round {
    motes: u32,
    catches: u32,
    creatures: u32,
    score: i64,
    genes: u64,
    smallest: usize,
    largest: usize,
    hidden: u32,
}

impl Round {
    fn of(game: &Game<Abyss>) -> Self {
        let lengths: Vec<usize> = game.populations[0]
            .species()
            .iter()
            .map(|s| s.ann().genome().len())
            .collect();
        let hidden = game.populations[0]
            .species()
            .iter()
            .filter(|s| {
                let neurons = s.ann().genome().iter();
                neurons
                    .filter(|g| matches!(g.allele(), Allele::Neuron { .. }))
                    .count()
                    > CONTROL_COUNT
            })
            .count() as u32;
        let creatures = &game.world.creatures;
        Round {
            motes: creatures.iter().map(|c| c.motes).sum(),
            catches: creatures.iter().map(|c| c.caught).sum(),
            creatures: creatures.len() as u32,
            score: (0..creatures.len())
                .map(|i| i64::from(game.world.score(i)))
                .sum(),
            genes: lengths.iter().map(|&l| l as u64).sum(),
            smallest: lengths.iter().copied().min().unwrap_or(0),
            largest: lengths.iter().copied().max().unwrap_or(0),
            hidden,
        }
    }

    fn mean_score(&self) -> f64 {
        self.score as f64 / f64::from(self.creatures)
    }

    fn line(&self) -> String {
        format!(
            "{:>5}  {:>7}  {:>6.1}  {:>6.1}  {:>5}  {:>5}  {:>6}",
            self.motes,
            self.catches,
            self.mean_score(),
            self.genes as f64 / f64::from(self.creatures),
            self.smallest,
            self.largest,
            self.hidden
        )
    }
}

const HEADER: &str = "motes  catches   score   genes  least   most  hidden";

fn summary(rounds: &[Round]) -> String {
    let n = rounds.len() as f64;
    let mean = |f: fn(&Round) -> f64| rounds.iter().map(f).sum::<f64>() / n;
    format!(
        "{:.1} motes, {:.1} catches, mean score {:.1}, mean length {:.1} (smallest {}, largest {}), {:.1} creatures with a hidden neuron, per round",
        mean(|r| f64::from(r.motes)),
        mean(|r| f64::from(r.catches)),
        mean(Round::mean_score),
        mean(|r| r.genes as f64 / f64::from(r.creatures)),
        rounds.iter().map(|r| r.smallest).min().unwrap_or(0),
        rounds.iter().map(|r| r.largest).max().unwrap_or(0),
        mean(|r| f64::from(r.hidden)),
    )
}

#[test]
#[ignore = "plays LEARNING_ROUNDS full rounds; run with --ignored --nocapture"]
fn minds_training_report() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    println!("minds seed {seed}");
    let mut game = Game::<Abyss>::new(seed);
    let mut rounds = Vec::new();
    println!("round  {HEADER}");
    for r in 1..=LEARNING_ROUNDS {
        for _ in 0..ROUND_TICKS {
            game.play_tick();
        }
        let round = Round::of(&game);
        println!("{r:>5}  {}", round.line());
        rounds.push(round);
        game.end_round();
    }
    let (first, late) = (
        &rounds[..LATE_ROUNDS],
        &rounds[LEARNING_ROUNDS - LATE_ROUNDS..],
    );
    println!("rounds 1-{LATE_ROUNDS}: {}", summary(first));
    println!(
        "rounds {}-{LEARNING_ROUNDS}: {}",
        LEARNING_ROUNDS - LATE_ROUNDS + 1,
        summary(late)
    );
    let mean =
        |rounds: &[Round]| rounds.iter().map(Round::mean_score).sum::<f64>() / rounds.len() as f64;
    assert!(
        mean(late) > mean(first),
        "the late rounds score no higher than the first"
    );
}

#[test]
fn pinned_totals() {
    let genes: Vec<usize> = (0..Abyss::SIDES[0].actors)
        .map(|i| {
            if i % 2 == 0 {
                FRESH_GENES
            } else {
                2 * FRESH_GENES
            }
        })
        .collect();
    let still = seekers_and_still();
    let shown = seekers(false);
    let wary = seekers_and_wary();
    let pinned = |fields: &[Field]| halves(fields).map(|t| t.pinned());
    assert_eq!(pinned(&still), [(975, 78, 5850), (4, 42, -2060)]);
    assert_eq!(pinned(&shown), [(797, 66, 4670), (892, 86, 4620)]);
    assert_eq!(pinned(&seekers(true)), [(972, 69, 6270), (995, 62, 6850)]);
    assert_eq!(pinned(&wary), [(800, 114, 2300), (650, 21, 5450)]);
    assert_eq!(
        pinned(&fields([&SEEKER, &HUGGER], &fresh_genes(), false)),
        [(993, 131, 3380), (5, 7, -300)]
    );
    assert_eq!(
        pinned(&fields([&SEEKER, &SEEKER], &genes, false)),
        [(841, 68, 5010), (562, 80, 1620)]
    );
    assert_eq!(rate(&still, |t| t % 2 == 0), (9, 9));
    assert_eq!(rate(&shown, |_| true), (36, 34));
    assert_eq!(rate(&wary, |_| true), (18, 18));
}
