# wriggling-pandas

The project aims at improving my skills in Rust and in game dev just for fun.

## About

The actual videogame is intended to be played by the A.I. engine ([fluffy-penguin](https://github.com/dymayday/fluffy-penguin)), an artificial neural network combined with a genetic algorithm.

It is one program with two modes, two games the same engine learns to play. In each, every
actor is flown by a small neural network from the engine, and the engine tunes and reshapes
those networks round after round.

**fighter**: pandas in an arena shoot at each other. A panda scores +33 each time one of its
bullets hits another panda, and loses 77 each time it is hit.

**bees**: a garden where bees learn to forage. A bee scores by carrying nectar from flowers to
the hive and by drinking at a pond when thirsty, and loses its load to a trap.

## Requirements

- [Rust](https://rustup.rs/).
- [Bevy](https://bevyengine.org/) is the game engine. On Linux it needs a few system packages,
  see [Bevy's Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).
- [Graphviz](http://www.graphviz.org/), optional: `R` renders the brains and needs Graphviz's `dot`.

## Run

```bash
cargo run --release -- fighter   # the pandas
cargo run --release -- bees      # the bees
```

With no word, `cargo run --release` starts the fighters. Any other word prints the modes and
exits with an error.

## Keys

The same in both modes:

- Up/Down arrows: double or halve the simulation's speed
- `N`: back to normal speed
- `E`: finish the current round
- `G`, digits, `Enter`: fast-forward to a generation
- `Esc`: cancel the typing or the fast-forward, else quit
- `S`: save the last settled population (the brains as the engine last kept them, not the weights on trial this round), `L`: load the last save
- `T`: print the round's scores to the terminal, best first
- `R`: render each brain to dot/svg in `tmp/` (needs Graphviz)
- `P`: screenshot to `tmp/screenshot.png`
- `?`: show or hide the controls panel

The three best-scoring pandas or bees of the round wear a gold, a silver and a bronze ring, and
the HUD gives their specimen numbers and scores; one whose score is not above zero wears none. A
specimen's number is the one `R` gives its brain's file.

A generation is one round: every brain tries new weights, and keeps them if it scored at least
as well as before. Every 10th round the engine also keeps the best brains and refills the
population with their children, each one structural change away; the population is saved then.

## Saves

Saves are per mode, in `tmp/save/<mode>/`: `tmp/save/fighter/` and `tmp/save/bees/`. Saves of
the old fighter game (before the modes) are not loaded.

## Tests

```bash
cargo test --release                            # the rules, the senses, the loop, the app
cargo test --release -- --ignored --nocapture   # the bees' learning check: trains 300 rounds, minutes
```

The learning check trains a fresh swarm and asserts that late rounds deliver nectar, drink and
stay hydrated. With the engine's current weight tuner it passes on some runs and misses on
others, mostly on water.

## Pictures without a hand on the keyboard

- `WRIGGLING_PANDAS_SHOT=<path>`: save a screenshot there, then quit. It is drawn off screen,
  2560 by 1440, and no window shows.
- `WRIGGLING_PANDAS_GEN=<n>`: fast-forward to generation `n` first.
- `WRIGGLING_PANDAS_TICKS=<t>`: take it `t` ticks into the round (default 300, at least 30).
- `WRIGGLING_PANDAS_BURST=<k>`: take `k` screenshots 30 ticks apart, named `<stem>-<i>.<ext>`.

For example `WRIGGLING_PANDAS_SHOT=tmp/bees.png cargo run --release -- bees`.
