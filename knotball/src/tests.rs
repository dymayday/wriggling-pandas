use super::*;
use glam::{Vec2, vec2};

fn court() -> Court {
    let p = Population::with_seed(2, SENSES, ACTIONS, 9);
    Court::new(p.species()[0].ann(), p.species()[1].ann(), 0)
}

fn tug() -> [Command; 2] {
    [
        Command {
            steer: Vec2::NEG_X,
            ..Default::default()
        },
        Command {
            steer: Vec2::X,
            ..Default::default()
        },
    ]
}

fn contested() -> Court {
    let mut c = court();
    for _ in 0..34 {
        let [r, l] = tug();
        c.step([l, r]);
    }
    assert!(c.ropes.iter().all(|r| r.hooked));
    c
}

#[test]
fn goals_require_the_ring_inside_the_mouth() {
    let mut c = court();
    for (x, side) in [(GOAL_X, 0), (960. - GOAL_X, 1)] {
        c.ring = vec2(x, CENTER.y + HALF_GOAL + 1.);
        assert_eq!(c.goal(), None);
        c.ring.y -= 1.;
        assert_eq!(c.goal(), Some(side));
    }
}

#[test]
fn tied_buzzer_plays_on_until_the_ring_leaves_center() {
    let mut c = court();
    c.tick = BUZZER - 1;
    assert_eq!(c.step([Command::default(); 2]), None);
    c.velocity = Vec2::NEG_X * 70.;
    assert_eq!(c.step([Command::default(); 2]), Some(0));
}

#[test]
fn full_snap_opens_a_slack_window_and_prevents_immediate_recapture() {
    let mut c = contested();
    for _ in 0..36 {
        c.step(tug());
    }
    let mut cmds = tug();
    cmds[0].snap = true;
    c.step(cmds);
    assert_eq!(c.ropes[0].pull, 0.);
    assert!(c.ropes[1].hooked);
    for _ in 0..13 {
        c.step(tug());
    }
    assert!(!c.ropes[1].hooked);
    assert!(c.ropes[1].lockout > 0);
    assert!(c.velocity.x < -200.);
    c.step(cmds);
    assert!(c.ropes[0].cool > 0);
    assert_eq!(c.ropes[0].charge, 0);
}

#[test]
fn simultaneous_snaps_do_not_favor_the_first_team() {
    let mut c = contested();
    let mut cmds = tug();
    for cmd in &mut cmds {
        cmd.snap = true;
    }
    for _ in 0..14 {
        c.step(cmds);
    }
    assert!(c.ropes.iter().all(|r| r.hooked && r.burst > 0));
}

#[test]
fn peg_boosts_snap_and_cannot_be_replanted() {
    let mut a = contested();
    let mut b = contested();
    let mut cmds = tug();
    cmds[0].snap = true;
    a.step(cmds);
    cmds[0].peg = true;
    b.step(cmds);
    let pin = b.pegs[3].unwrap();
    for _ in 0..13 {
        a.step(tug());
        b.step(tug());
    }
    assert!(b.velocity.x < a.velocity.x - 100.);
    assert_eq!(b.ropes[0].brace, 0);
    b.step(cmds);
    assert_eq!(b.pegs[3], Some(pin));
    assert_eq!(b.ropes[0].brace, 0);
}

#[test]
fn wrapping_a_post_weakens_pull_but_a_straight_rope_remains_free() {
    let mut c = contested();
    let mut straight = contested();
    let post = c.pegs[0].unwrap();
    for i in 0..7 {
        let a = i as f32 * 0.51;
        c.ropes[0].pos[5 + i] = post + vec2(a.cos(), a.sin()) * 27.;
        straight.ropes[0].pos[5 + i] = post + vec2((i as f32 - 3.) * 14., 28.);
    }
    c.step(tug());
    straight.step(tug());
    assert!(c.ropes[0].pull < straight.ropes[0].pull * 0.7);
}

#[test]
fn point_freezes_play_until_serve_and_match_finishes_at_three() {
    let mut m = League::new(42).challenge();
    for score in 1..=3 {
        m.court.ring = vec2(100., 270.);
        for _ in 0..5 {
            m.play(Command::default());
        }
        assert_eq!(m.scores, [score, 0]);
        assert_eq!(m.court.tick, 1);
        m.next_rally();
        assert_eq!(m.point, if score == 3 { Some(0) } else { None });
    }
    assert_eq!(m.generation(), 0);
}

#[test]
fn releasing_a_brace_does_not_count_as_wrapping_your_own_peg() {
    for snap in [true, false] {
        let mut c = contested();
        let mut cmds = tug();
        cmds[0].peg = true;
        cmds[0].snap = snap;
        c.step(cmds);
        assert!(c.ropes[0].brace > 0);
        for _ in 0..116 {
            c.step(tug());
            if c.ropes[0].brace == 0 {
                break;
            }
        }
        c.step(tug());
        assert_eq!(c.ropes[0].brace, 0);
        assert!(!c.ropes[0].jammed);
        assert!(c.pegs[3].is_some());
    }
}

#[test]
fn letting_grip_set_beats_an_immediate_yank() {
    fn yank(wait: usize) -> f32 {
        let mut c = contested();
        for _ in 0..wait {
            c.step(tug());
        }
        let mut cmds = tug();
        cmds[0].snap = true;
        c.step(cmds);
        for _ in 0..13 {
            c.step(tug());
        }
        -c.velocity.x
    }
    assert!(yank(36) > yank(0) + 100.);
}

#[test]
fn grip_is_a_choice_even_at_contact() {
    let mut c = contested();
    let mut inputs = tug();
    inputs[0].open = true;
    c.step(inputs);
    assert!(!c.ropes[0].hooked);
    assert!(c.ropes[1].hooked);
    c.ropes[0].pos[0] = c.ring - Vec2::X * 45.;
    c.step(inputs);
    assert!(!c.ropes[0].hooked);
    c.step(tug());
    assert!(c.ropes[0].hooked);
}

#[test]
fn untrained_network_outputs_drive_both_sides_including_an_idle_or_wrong_move() {
    let mut league = League::new(1701);
    let mut negative = [false; ACTIONS];
    let mut positive = [false; ACTIONS];
    for trial in &mut league.trials {
        let c = &mut trial.court;
        let outputs = std::array::from_fn::<_, 2, _>(|team| {
            let mut net = c.ropes[team].net.clone();
            net.update_input(&c.observe(team, [1., -1.][team]));
            net.evaluate()
        });
        c.compete(None);
        for (team, y) in outputs.iter().enumerate() {
            let me = &c.ropes[team];
            assert_eq!(me.intent.steer, vec2(y[0], y[1]) * [1., -1.][team]);
            assert_eq!(me.intent.open, y[2] < 0.);
            assert_eq!(me.intent.snap, y[3] > 0.);
            assert_eq!(me.intent.peg, y[4] > 0.);
            assert_eq!(me.curls[1], y[5].clamp(-1., 1.));
            assert_eq!(me.curls[LINKS - 2], y[6].clamp(-1., 1.));
            for (i, value) in y.iter().enumerate() {
                negative[i] |= *value < 0.;
                positive[i] |= *value > 0.;
            }
        }
    }
    assert!(negative.into_iter().all(|v| v));
    assert!(positive.into_iter().all(|v| v));
}

#[test]
fn selected_weights_replay_exactly_against_the_original_opponents() {
    let mut league = League::new(1701);
    let first: Vec<_> = league.trials.iter().map(|t| t.slots).collect();
    for generation in 1..=2 {
        let mut best = [f32::NEG_INFINITY; 2];
        let mut records = Vec::new();
        let inherited: Vec<_> = league
            .trials
            .iter()
            .map(|t| t.court.ropes.each_ref().map(|r| r.net.clone()))
            .collect();
        for heat in 0..HEATS {
            assert_eq!(league.heat, heat);
            assert_eq!(league.trials.len(), SIDE);
            for (board, t) in league.trials.iter().enumerate() {
                assert_eq!(t.slots[0], board);
                if generation == 2 {
                    assert_ne!(t.slots[1], first[board][1]);
                }
                for team in 0..2 {
                    assert_eq!(
                        t.court.ropes[team].net != inherited[board][team],
                        heat == team + 1
                    );
                }
            }
            league.train(BUZZER);
            for t in &league.trials {
                assert!(t.done());
                for (team, score) in best.iter_mut().enumerate() {
                    if heat == 0 || heat == team + 1 {
                        *score = score.max(t.fitness(team));
                        records.push((team, t.slots, t.fitness(team), t.scores, t.result));
                    }
                }
            }
            league.finish_heat();
        }
        let record = league.history.back().unwrap();
        assert_eq!(record.generation, generation);
        assert_eq!(best, record.best);
        for (team, b) in best.iter().enumerate() {
            let mut replay = record.replay(team);
            assert_eq!(
                replay.court.ropes[1 - team].net,
                inherited[replay.slots[0]][1 - team]
            );
            for _ in 0..BUZZER {
                replay.step()
            }
            assert!(replay.done());
            assert_eq!(replay.fitness(team), *b);
            assert!(records.contains(&(team, replay.slots, *b, replay.scores, replay.result)));
            assert_eq!(league.populations[team].generation(), generation);
            assert!(
                league.populations[team]
                    .species()
                    .iter()
                    .any(|s| s.ann().genome().len() != SENSES * ACTIONS + ACTIONS)
            );
        }
    }
    let mut rerun = league.history[0].replay(0);
    for _ in 0..BUZZER {
        rerun.step()
    }
    assert_eq!(league.history[0].best[0], rerun.fitness(0));
    assert_eq!(league.tick, 0);
    assert_eq!(league.generation(), 3);
}

#[test]
fn every_court_pairs_two_different_population_slots() {
    let league = League::new(1701);
    assert_eq!(league.trials.len(), SIDE);
    for team in 0..2 {
        let population = league.populations[team].species();
        for player in population {
            assert_eq!(
                league
                    .trials
                    .iter()
                    .filter(|t| &t.court.ropes[team].net == player.ann())
                    .count(),
                1
            );
        }
    }
}

#[test]
fn an_early_goal_keeps_the_court_playing_for_ninety_seconds() {
    let mut league = League::new(1701);
    let t = &mut league.trials[0];
    t.court.ring = vec2(100., 270.);
    t.step();
    assert!(!t.done());
    assert_eq!(t.scores, [1, 0]);
    assert_eq!(t.court.ring, CENTER);
    assert_eq!(t.tick, 1);
    assert!(t.fitness(0) < 0.01 && t.fitness(1) < -149.);
    for _ in 1..60 * 90 - 1 {
        t.step();
    }
    assert!(!t.done());
    t.scores = [1, 0];
    t.court.ring = CENTER + Vec2::X * 100.;
    t.step();
    assert!(t.done());
    assert_eq!(t.result, Some(0));
}

#[test]
fn level_match_uses_territory_only_at_the_final_buzzer() {
    let mut l = League::new(1701);
    for (i, winner) in [None, Some(0), Some(1)].into_iter().enumerate() {
        let t = &mut l.trials[i];
        t.scores = [2, 2];
        t.tick = BUZZER - 1;
        t.court.ring.x += [0., -50., 50.][i];
        t.step();
        assert_eq!(t.result, winner);
        assert_eq!(t.scores, [2, 2]);
    }
}

#[test]
fn generation_target_stops_before_any_new_match_tick() {
    let mut l = League::new(1701);
    let last = (BUZZER * HEATS as u32) - 1;
    l.train(17);
    assert!(l.seek(1, 8));
    assert_eq!(l.tick, 17);
    assert!(!l.seek(2, last - 17));
    assert_eq!(l.generation(), 1);
    assert_eq!(l.heat, HEATS - 1);
    assert!(l.seek(2, 8));
    assert_eq!((l.generation(), l.heat, l.tick), (2, 0, 0));
    assert!(l.trials.iter().all(|t| t.tick == 0));
    assert_eq!(l.history.back().unwrap().generation, 1);
    l.train(1);
    assert_eq!(l.tick, 1);
}
