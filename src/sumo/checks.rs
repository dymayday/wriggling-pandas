use fluffy_penguin::cge::{Allele, Network};

use crate::game::Game;
use crate::sumo::platform::{CONTROL_COUNT, Phase, Platform, SENSE_COUNT, TOP_SPEED};
use crate::world::{ROUND_TICKS, WORLD_SIZE, World};

type Weights = [[f32; SENSE_COUNT]; CONTROL_COUNT];

const SEEDS: [u64; 4] = [20_261_208, 20_261_209, 20_261_210, 20_261_211];

const PUSHER: Weights = [
    [0.0, 8.0, 0.0, 0.0, -6.0, 6.0, 0.0, 0.0, 0.0, 0.2],
    [-2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0],
];
const GUARD: Weights = [
    PUSHER[0],
    PUSHER[1],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 8.0, 0.0, 0.0, -1.5],
];
const CAMPER: Weights = [
    [0.0; SENSE_COUNT],
    [0.0; SENSE_COUNT],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
];
const RIM_SENSES: [usize; 4] = [0, 1, 2, 3];

fn hand_brain(weights: &Weights) -> Network<f32> {
    let mut brain = Network::new_simple(SENSE_COUNT, CONTROL_COUNT);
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

fn without(weights: Weights, senses: &[usize]) -> Weights {
    let mut w = weights;
    for row in &mut w {
        for &s in senses {
            row[s] = 0.0;
        }
    }
    w
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Record {
    score: i32,
    survival: f32,
    knockouts: u32,
    wins: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Field {
    bots: Vec<Record>,
    bouts: u32,
    speed_sum: f64,
    speed_ticks: u32,
}

fn late_bout_speed(p: &Platform) -> Option<f32> {
    let Phase::Bout { played, length } = p.phase else {
        return None;
    };
    let speeds: Vec<f32> = p
        .bots
        .iter()
        .filter(|b| b.fell_at.is_none())
        .map(|b| b.vel.length())
        .collect();
    (2 * played > length && speeds.len() >= 2)
        .then(|| speeds.iter().sum::<f32>() / speeds.len() as f32)
}

impl Field {
    fn watch(&mut self, p: &Platform) {
        if let Some(speed) = late_bout_speed(p) {
            self.speed_sum += f64::from(speed);
            self.speed_ticks += 1;
        }
    }

    fn settle(mut self, p: &Platform) -> Self {
        self.bots = p
            .bots
            .iter()
            .enumerate()
            .map(|(i, b)| Record {
                score: p.score(i),
                survival: b.survival,
                knockouts: b.knockouts,
                wins: b.wins,
            })
            .collect();
        self.bouts = p.bouts;
        self
    }

    fn totals(&self, keep: impl Fn(usize) -> bool) -> Totals {
        let kept: Vec<&Record> = (0..self.bots.len())
            .filter(|&i| keep(i))
            .map(|i| &self.bots[i])
            .collect();
        Totals {
            bouts: self.bouts,
            bots: kept.len() as u32,
            bot_bouts: kept.len() as u32 * self.bouts,
            score: kept.iter().map(|r| i64::from(r.score)).sum(),
            survival: kept.iter().map(|r| f64::from(r.survival)).sum(),
            knockouts: kept.iter().map(|r| r.knockouts).sum(),
            wins: kept.iter().map(|r| r.wins).sum(),
            speed_sum: self.speed_sum,
            speed_ticks: self.speed_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Totals {
    bouts: u32,
    bots: u32,
    bot_bouts: u32,
    score: i64,
    survival: f64,
    knockouts: u32,
    wins: u32,
    speed_sum: f64,
    speed_ticks: u32,
}

impl Totals {
    fn add(self, o: Self) -> Self {
        Totals {
            bouts: self.bouts + o.bouts,
            bots: self.bots + o.bots,
            bot_bouts: self.bot_bouts + o.bot_bouts,
            score: self.score + o.score,
            survival: self.survival + o.survival,
            knockouts: self.knockouts + o.knockouts,
            wins: self.wins + o.wins,
            speed_sum: self.speed_sum + o.speed_sum,
            speed_ticks: self.speed_ticks + o.speed_ticks,
        }
    }

    fn falls(&self) -> u32 {
        self.bot_bouts - self.wins
    }

    fn lone_falls(&self) -> u32 {
        self.falls() - self.knockouts
    }

    fn share_stood(&self) -> f64 {
        self.survival / f64::from(self.bot_bouts)
    }

    fn mean_score(&self) -> f64 {
        self.score as f64 / f64::from(self.bots)
    }

    fn speed_of_top(&self) -> Option<f64> {
        (self.speed_ticks > 0)
            .then(|| self.speed_sum / f64::from(self.speed_ticks) / f64::from(TOP_SPEED))
    }

    fn per_bout(&self, count: u32) -> f64 {
        f64::from(count) / f64::from(self.bouts)
    }

    fn line(&self) -> String {
        let speed = self
            .speed_of_top()
            .map_or_else(|| "-".to_string(), |s| format!("{s:.3}"));
        format!(
            "{:>9.2}  {:>8.2}  {speed:>5}  {:>5.3}",
            self.per_bout(self.lone_falls()),
            self.per_bout(self.knockouts),
            self.share_stood()
        )
    }

    fn summary(&self) -> String {
        format!(
            "{:.2} lone falls and {:.2} knockouts per bout, {:.3} of falls knocked out, \
             speed {:.3} of top over {} ticks, {:.3} of bouts stood",
            self.per_bout(self.lone_falls()),
            self.per_bout(self.knockouts),
            f64::from(self.knockouts) / f64::from(self.falls()),
            self.speed_of_top().unwrap_or(0.0),
            self.speed_ticks,
            self.share_stood()
        )
    }
}

const HEADER: &str = "lone/bout  KOs/bout  speed  stood";

fn round(seed: u64, brains: &[Network<f32>]) -> Field {
    let mut p = Platform::new(&[brains.len()], WORLD_SIZE, seed);
    let mut brains = brains.to_vec();
    let mut field = Field::default();
    for _ in 0..ROUND_TICKS {
        p.begin_tick();
        let controls: Vec<[f32; CONTROL_COUNT]> = brains
            .iter_mut()
            .enumerate()
            .map(|(i, brain)| {
                brain.update_input(&p.senses(i));
                let out = brain.evaluate().unwrap();
                std::array::from_fn(|c| out[c])
            })
            .collect();
        p.advance(&controls);
        field.watch(&p);
    }
    field.settle(&p)
}

fn alternating(pair: [&Weights; 2]) -> Vec<Network<f32>> {
    (0..Platform::SIDES[0].actors)
        .map(|i| hand_brain(pair[i % 2]))
        .collect()
}

fn fields(pair: [&Weights; 2]) -> Vec<Field> {
    let brains = alternating(pair);
    SEEDS.iter().map(|&seed| round(seed, &brains)).collect()
}

fn pooled(fields: &[Field], keep: impl Fn(usize) -> bool + Copy) -> Totals {
    fields
        .iter()
        .map(|f| f.totals(keep))
        .fold(Totals::default(), Totals::add)
}

fn halves(fields: &[Field]) -> [Totals; 2] {
    [0, 1].map(|half| pooled(fields, |i| i % 2 == half))
}

#[test]
fn a_hand_brain_drives_each_control() {
    for control in 0..CONTROL_COUNT {
        let mut weights = [[0.0; SENSE_COUNT]; CONTROL_COUNT];
        weights[control][SENSE_COUNT - 1] = 3.0;
        let mut brain = hand_brain(&weights);
        let mut senses = [0.0; SENSE_COUNT];
        senses[SENSE_COUNT - 1] = 1.0;
        brain.update_input(&senses);
        let out = brain.evaluate().unwrap();
        for (i, value) in out.iter().enumerate() {
            assert_eq!(*value > 0.9, i == control, "{out:?}");
        }
    }
}

#[test]
fn reference_weights_stay_small() {
    for weights in [PUSHER, GUARD, CAMPER] {
        assert!(weights.iter().flatten().all(|w| w.abs() <= 10.0));
    }
}

#[test]
fn the_rim_senses_matter() {
    let [pushers, blind] = halves(&fields([&PUSHER, &without(PUSHER, &RIM_SENSES)]));
    let (seeing, not) = (pushers.share_stood(), blind.share_stood());
    println!("share of bouts stood: pushers {seeing:.3}, blind pushers {not:.3}");
    assert!(seeing > not, "{pushers:?} {blind:?}");
}

#[test]
fn rim_aware_bots_keep_fighting() {
    let all = pooled(&fields([&PUSHER, &PUSHER]), |_| true);
    let speed = all.speed_of_top().unwrap();
    let (knockouts, falls) = (all.knockouts, all.falls());
    println!(
        "late speed {speed:.3} of top over {} ticks; {knockouts} knockouts of {falls} falls ({:.3})",
        all.speed_ticks,
        f64::from(knockouts) / f64::from(falls)
    );
    assert!(speed >= 0.25, "{all:?}");
    assert!(knockouts * 2 >= falls, "{all:?}");
}

#[test]
fn pushing_pays() {
    let [pushers, campers] = halves(&fields([&PUSHER, &CAMPER]));
    let (pushing, camping) = (pushers.mean_score(), campers.mean_score());
    println!("mean score: pushers {pushing:.1}, campers {camping:.1}");
    assert!(pushing > camping, "{pushers:?} {campers:?}");
}

#[test]
fn a_timed_brace_pays() {
    let [pushers, guards] = halves(&fields([&PUSHER, &GUARD]));
    let (pushing, guarding) = (pushers.mean_score(), guards.mean_score());
    println!("mean score: pushers {pushing:.1}, guards {guarding:.1}");
    assert!(guarding > pushing, "{pushers:?} {guards:?}");
}

#[test]
fn the_same_seeds_give_the_same_fields() {
    let pushers = alternating([&PUSHER, &PUSHER]);
    assert_eq!(round(SEEDS[0], &pushers), round(SEEDS[0], &pushers));
}

const LEARNING_ROUNDS: usize = 300;
const LATE_ROUNDS: usize = 30;
const _: () = assert!(LEARNING_ROUNDS >= 2 * LATE_ROUNDS);

#[test]
#[ignore = "plays LEARNING_ROUNDS full rounds; run with --ignored --nocapture"]
fn sumo_training_report() {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    println!("sumo seed {seed}");
    let mut game = Game::<Platform>::new(seed);
    let mut rounds = Vec::new();
    println!("round  {HEADER}");
    for r in 1..=LEARNING_ROUNDS {
        let mut field = Field::default();
        for _ in 0..ROUND_TICKS {
            game.play_tick();
            field.watch(&game.world);
        }
        let t = field.settle(&game.world).totals(|_| true);
        println!("{r:>5}  {}", t.line());
        rounds.push(t);
        game.end_round();
    }

    let pool = |from: usize| {
        rounds[from..from + LATE_ROUNDS]
            .iter()
            .copied()
            .fold(Totals::default(), Totals::add)
    };
    let (first, late) = (pool(0), pool(LEARNING_ROUNDS - LATE_ROUNDS));
    println!("rounds 1-{LATE_ROUNDS}: {}", first.summary());
    println!(
        "rounds {}-{LEARNING_ROUNDS}: {}",
        LEARNING_ROUNDS - LATE_ROUNDS + 1,
        late.summary()
    );
    assert!(
        late.share_stood() > first.share_stood(),
        "the late rounds stand no larger share of their bouts than the first"
    );
}
