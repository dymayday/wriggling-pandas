use fluffy_penguin::genetic_algorithm::Population;
use knotball::{
    League, Trial,
    court::{ACTIONS, BUZZER, SENSES},
};

fn evaluate(league: &League, opponents: &Population<f32>) -> [usize; 3] {
    let mut counts = [0; 3];
    for team in 0..2 {
        let champ = league.champion(team);
        for opponent in opponents.species() {
            for layout in 0..3 {
                let mut trial = if team == 0 {
                    Trial::new(champ, opponent.ann(), [0; 2], layout)
                } else {
                    Trial::new(opponent.ann(), champ, [0; 2], layout)
                };
                for _ in 0..BUZZER {
                    trial.step();
                }
                counts[match trial.result {
                    Some(w) if w == team => 0,
                    Some(_) => 1,
                    None => 2,
                }] += 1;
            }
        }
    }
    counts
}

fn main() {
    let seed = std::env::args().nth(1).map_or(1701, |v| v.parse().unwrap());
    let generations = std::env::args().nth(2).map_or(12, |v| v.parse().unwrap());
    let mut l = League::new(seed);
    let opponents = Population::with_seed(8, SENSES, ACTIONS, 58201);
    println!("generation,hooked,snaps,braces,blue_genes,red_genes,wins,losses,draws");
    let [w, b, d] = evaluate(&l, &opponents);
    println!(
        "0,,,,{},{},{w},{b},{d}",
        l.champion_genes(0),
        l.champion_genes(1)
    );
    for g in 1..=generations {
        while l.generation() == g {
            l.train(1)
        }
        let row = l.history.back().unwrap();
        let [w, b, d] = evaluate(&l, &opponents);
        println!(
            "{g},{},{},{},{},{},{w},{b},{d}",
            row.counts.hooks, row.counts.snaps, row.counts.braces, row.genes[0], row.genes[1]
        );
    }
}
