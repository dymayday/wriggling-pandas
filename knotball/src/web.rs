use crate::{ARENAS, League, Match, court::*};
use glam::vec2;
use std::cell::RefCell;

struct Session {
    league: League,
    duel: Option<Match>,
    playback: Option<(usize, usize, crate::Trial)>,
    data: Vec<f32>,
}

thread_local! {static SESSION:RefCell<Option<Session>>=const{RefCell::new(None)};}

fn using<R>(f: impl FnOnce(&mut Session) -> R) -> R {
    SESSION.with_borrow_mut(|s| f(s.as_mut().expect("start first")))
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn start(seed: u32) {
    SESSION.with_borrow_mut(|s| {
        *s = Some(Session {
            league: League::new(seed.into()),
            duel: None,
            playback: None,
            data: Vec::with_capacity(320),
        })
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn train(steps: u32) {
    using(|s| s.league.train(steps))
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn seek(target: u32, steps: u32) -> bool {
    using(|s| s.league.seek(target as usize, steps))
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn challenge() {
    using(|s| s.duel = Some(s.league.challenge()))
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn advance(x: f32, y: f32, snap: bool, peg: bool) {
    using(|s| {
        if let Some(d) = &mut s.duel {
            d.play(Command {
                steer: vec2(x, y),
                snap,
                peg,
                open: false,
            })
        }
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn serve() {
    using(|s| {
        if let Some(d) = &mut s.duel {
            d.next_rally()
        }
    })
}

fn encode(
    d: &mut Vec<f32>,
    court: &Court,
    scores: [u32; 2],
    winner: Option<usize>,
    generation: usize,
    genes: usize,
) {
    d.clear();
    d.extend([
        court.ring.x,
        court.ring.y,
        scores[0] as f32,
        scores[1] as f32,
        winner.map_or(-1., |v| v as f32),
        generation as f32,
        genes as f32,
        court.tick as f32,
    ]);
    for peg in court.pegs {
        d.extend(peg.unwrap_or(vec2(-500., -500.)).to_array())
    }
    for r in &court.ropes {
        d.extend([
            r.hooked as u8 as f32,
            r.lockout as f32,
            r.charge as f32,
            r.cool as f32,
            r.brace as f32,
            r.burst as f32,
            r.pull,
            r.held as f32,
        ]);
        for (p, c) in r.pos.iter().zip(r.curls) {
            d.extend([p.x, p.y, c]);
        }
    }
    d.extend(court.ropes.iter().map(|r| r.jammed as u8 as f32));
    d.push(court.ropes[0].can_brace(0, court.ring, &court.pegs) as u8 as f32);
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn snapshot() -> *const f32 {
    using(|s| {
        let m = s.duel.get_or_insert_with(|| s.league.challenge());
        encode(
            &mut s.data,
            m.court(),
            m.scores(),
            m.point(),
            m.generation(),
            m.genes(),
        );
        s.data.as_ptr()
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn arena(index: u32) -> *const f32 {
    using(|s| {
        let t = &s.league.trials[index as usize % ARENAS];
        let d = &mut s.data;
        encode(
            d,
            &t.court,
            t.scores,
            t.result,
            s.league.generation(),
            t.genes(0),
        );
        d[7] = t.tick as f32;
        for (team, r) in t.court.ropes.iter().enumerate() {
            d.extend([
                t.slots[team] as f32,
                t.fitness(team),
                t.neurons(team) as f32,
                t.genes(team) as f32,
                !r.intent.open as u8 as f32,
                r.intent.snap as u8 as f32,
                r.intent.peg as u8 as f32,
            ]);
        }
        d.as_ptr()
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn stats() -> *const f32 {
    using(|s| {
        let l = &s.league;
        let d = &mut s.data;
        let count = l.counts();
        d.clear();
        d.extend(
            [
                l.generation(),
                l.heat,
                l.tick as usize,
                BUZZER as usize,
                l.leader(0),
                l.leader(1),
                l.champion_genes(0),
                l.champion_genes(1),
                count.hooks as usize,
                count.snaps as usize,
                count.braces as usize,
                l.trials
                    .iter()
                    .map(|t| t.scores.iter().sum::<u32>() as usize)
                    .sum(),
                ARENAS,
                l.history.len(),
                l.champion_neurons(0),
                l.champion_neurons(1),
            ]
            .map(|n| n as f32),
        );
        for r in &l.history {
            d.extend([
                r.generation as f32,
                r.best[0],
                r.best[1],
                r.counts.percent(),
                r.counts.snaps as f32,
                r.counts.braces as f32,
            ]);
        }
        d.as_ptr()
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn replay(generation: u32, team: u32) -> bool {
    using(|s| {
        s.playback = s
            .league
            .history
            .iter()
            .find(|r| r.generation == generation as usize)
            .map(|r| (r.generation, team as usize % 2, r.replay(team as usize % 2)));
        s.playback.is_some()
    })
}

#[cfg_attr(target_arch = "wasm32", unsafe(no_mangle))]
pub extern "C" fn roll(ticks: u32) -> *const f32 {
    using(|s| {
        let Some((gen_id, team, t)) = &mut s.playback else {
            return std::ptr::null();
        };
        for _ in 0..ticks.min(BUZZER) {
            if t.done() {
                break;
            }
            t.step()
        }
        encode(
            &mut s.data,
            &t.court,
            t.scores,
            t.result,
            *gen_id,
            t.genes(*team),
        );
        s.data[7] = t.tick as f32;
        s.data.extend([t.fitness(*team), t.done() as u8 as f32]);
        s.data.as_ptr()
    })
}
