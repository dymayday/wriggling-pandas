# wriggling-pandas

The project aims at improving my skills in Rust and in game dev just for fun.

## About

The actual videogame is intended to be played by the A.I. engine ([fluffy-penguin](https://github.com/dymayday/fluffy-penguin)), an artificial neural network combined with a genetic algorithm.

It is one program with seven modes, seven games the same engine learns to play. In each, every
actor is flown by a small neural network from the engine, and the engine tunes and reshapes
those networks round after round.

**fighter**: pandas in an arena shoot at each other. A panda scores +33 each time one of its
bullets hits another panda, and loses 77 each time it is hit.

**bees**: a garden where bees learn to forage. A bee scores by carrying nectar from flowers to
the hive and by drinking at a pond when thirsty, and loses its load to a trap.

**reef**: a lagoon where two groups of fish evolve against each other, each group with its own
population of brains. Small silver prey feed on clouds of plankton. Bigger, darker hunters feed
on prey. A prey scores for each piece of plankton it eats, and loses points each time it is
caught (it comes back at once inside a coral) and each time it goes too long without eating. A
hunter scores for each catch, then digests for a moment: its belly shows orange and it cannot
catch. A prey inside a coral clump can be neither seen nor caught, and a hunter cannot swim in.
Hunters are faster in a straight line; prey turn much tighter.

**sumo**: forty bumper bots on a round stone platform in the sky. A round is cut into bouts.
In each, the platform starts whole and shrinks from its rim in; a bot whose centre passes the
rim falls and is out until the next bout, and the bout ends when at most one bot still stands.
Two bots that meet are thrown apart, never slower than a fixed kick however gently they
touched, so a crowd that keeps pushing cannot pile up and stand still. A bot can brace: it then
cannot drive, brakes harder and weighs twice as much in a collision. A bot scores for each
knockout (a rival that falls within moments of its hit; the knockout goes to the last bot to
hit that rival, if it still stands), for the share of each bout it stood and for being the last
one standing. Its score is the average of that per bout.

**brains**: twenty-four translucent 3D neural-constellation spaceships dogfighting inside a
shrinking crystal nebula sphere. Each ship's physical hull is built straight from its live
`fluffy-penguin` genome: genome length sets its mass and agility, active sensor inputs mount
four front crystal dishes, four stern cores drive yaw, pitch, thrust and the plasma cannon,
hidden neurons form an ablative crystal shield shell around the spine, active forward jumpers
back up damaged actuator cores, and active recurrent jumpers spin golden gyro-rings that
preserve decaying sensor echoes after a dish is lost. Plasma hits shatter individual pods
mid-bout—blinding dishes, degrading engines or cannons, or absorbing onto hidden armor pods—and
a ship shatters after two spine hits or three vital lobotomies. A round is cut into bouts and
scored as the average per bout.

**gods**: Puppeteer Gods, drawn in 3D, where two populations evolve against each other on a
floating emerald archipelago. Forty-eight mortals forage wild and blessed fruit on the central
plaza, carry offerings across the canal and arched bridges to outer totem shrines, and can
dash out of incoming smite warnings. Eight floating mask-deities above the sky ring move a
ground cursor in their own totem-aligned frame, casting golden blessing rain onto the plaza to
spawn high-value speed-boosting fruit or crimson smite lightning anywhere on the island. A
mortal earns more by scamming a deity's blessed fruit to a rival shrine; a deity scores for
blessed offerings at its own shrine and for smiting off-plaza scammers carrying its blessed
fruit closer to a rival totem than to its own, and loses points when scammed or when smiting innocent mortals.

**minds**: forty glass creatures in a box of deep water, drawn in 3D, whose bodies are their own
networks: a tendril at the front for each sense the network still reads, an orb for each hidden
neuron, fins at the back for its three controls, and a filament for each link, lit by the
network's live activity. A creature turns left and right, pitches up and down (never past 70
degrees) and thrusts. A bigger network makes a heavier body: its mass is 1 for a fresh network and
grows with the network's length, so a big brain speeds up and turns more slowly, and a pruned one
more quickly. Golden motes sink through the water, and a creature scores 10 for each it eats. Two
scripted anglerfish chase the nearest creature within 350, or wander, each with a lure that looks
exactly like a mote to the creatures' senses. An angler lunges at a creature in front of its
mouth, or at one that touches its lure; a creature it catches loses 50 and comes back at once far
from every angler, and the angler then digests for a while and cannot strike. Only the angler next
to it tells a lure from a mote.

## Requirements

- [Rust](https://rustup.rs/).
- [Bevy](https://bevyengine.org/) is the game engine. On Linux it needs a few system packages,
  see [Bevy's Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).
- [Graphviz](http://www.graphviz.org/), optional: `R` renders the brains and needs Graphviz's `dot`.

## Run

```bash
cargo run --release              # open the choosing menu
cargo run --release -- fighter   # the pandas
cargo run --release -- bees      # the bees
cargo run --release -- reef      # the reef
cargo run --release -- sumo      # the bumper bots
cargo run --release -- brains    # the glass brains
cargo run --release -- gods      # Puppeteer Gods (3D)
cargo run --release -- minds     # the glass creatures
```

With no word, `cargo run --release` opens a graphical choosing menu where you can browse all
seven games (with mouse clicks, arrow keys, or `1`–`7`), configure Reef and Sumo options before
launch, and start with `Enter` or double-click. Any unknown word prints the modes and exits with
an error.

The reef takes options after its word, in any order: `--prey <count>` and `--hunters <count>`
set each population's size at the start, from 2 to 200 fish (40 prey and 16 hunters when not
set), and `--size <width>x<height>` sets the board. Each side must be between 400 and 4000,
and the board must be large enough for the six coral clumps (960x540 when not set). The
fighter, bees, brains, gods and minds take no options.

```bash
cargo run --release -- reef --prey 150 --hunters 40 --size 1920x1080
```

Without `--size`, the reef prints a list of boards in the window's shape, from 960x540 to
3840x2160. Each comes with populations of the default's density, up to 200 prey with the
hunters in the default's ratio. Each line can be copied as it is.

A loaded save brings its own population sizes, and keeps the board the game started with.

The plankton grows with the reef: 8 clouds on the default board with 40 prey, and more on a
bigger board or with more prey, whichever calls for more. A board twice as wide and twice as
high holds 32 clouds; 200 prey get 40.

Sumo takes options after its word too, in any order: `--bots <count>` sets the bots at the
start, from 2 to 200 (40 when not set), `--radius <units>` sets the platform's starting radius,
from 100 to 1000 (250 when not set; a bot's radius is 10), and `--bout <ticks>` sets how many
ticks the platform takes to crumble from its full size to nothing, which is how long a bout
lasts at most, from 300 to 4940 (1000 when not set). The fewer the ticks, the faster the ground
breaks. A bout's length does not depend on the radius, so a bigger platform's rim recedes
faster. With or without `--bout`, a bout that starts with fewer ticks left in the round is
shortened to fit them, so its ground breaks faster. A loaded save brings its own bots, and
keeps the radius and the bout length the game started with.

```bash
cargo run --release -- sumo --bots 80 --radius 500
cargo run --release -- sumo --bout 500    # the ground breaks twice as fast
```

## Keys

The same in every mode:

- Up/Down arrows: double or halve the simulation's speed
- `N`: back to normal speed (also stops fast-forward)
- `E`: finish the current round (or stop fast-forward)
- `G`, digits, `Enter`: fast-forward to a generation
- `M`: return to the choosing menu (preserving Reef/Sumo options)
- `Esc`: cancel the typing or the fast-forward, else quit
- `S`: save the last settled population (the brains as they stood after the last 10th round, or at the start or the last load if there was none since; rounds played after that are not in the save), `L`: load the last save
- `T`: show or hide the round's scores on screen, best first, updated live (for large populations, shows the top ranks of each side so the panel stays on screen)
- `R`: render each brain to dot/svg in `tmp/<mode>/` (needs Graphviz); the reef's go to
  `tmp/reef/prey/` and `tmp/reef/hunters/`, and the gods' go to `tmp/gods/mortals/` and
  `tmp/gods/deities/`
- `P`: screenshot to `tmp/screenshot.png`
- `?`: show or hide the controls panel

In sumo only: the mouse wheel zooms in and out, up to about 4 times closer; holding the left
mouse button and dragging moves the view over the platform; `Z` shows the whole platform again.

In brains only: the mouse wheel zooms from macro close-up out to the crystal canyon (or dollies
forward/back while free-flying); left-dragging orbits the camera; middle-dragging or
`Shift` + left-dragging pans the 3D focus anywhere in the world; holding the right mouse button or
pressing `V` enters Free-Fly observer mode (`WASD` move, `Q`/`E` descend/ascend, `Shift` boosts
speed, drag looks around, `V` or `Esc` exits Free-Fly; `S` and `E` are suppressed while flying);
`F` follows the top 3 leaders; `Z` resets the view. The controls panel starts collapsed and opens
with `?`.

In minds only: left-dragging orbits the camera; `Shift` + left-dragging or middle-dragging pans in
the camera plane; the mouse wheel zooms; holding the right mouse button enables free-look and
`WASD`/`QE` free-fly (`Shift` boosts speed, and `S`/`E` plus physical fly keys are suppressed while
flying); left-clicking a creature or pressing `F` (toggles) / `Left` / `Right` (`[` / `]`) follows a
creature up close to inspect its live network (panning, right-click free-fly, `F`, or `Z` releases
follow); `Z` resets to the default overview.

In gods only: uses the same observer camera controls (left-drag orbits, `Shift` + left-drag or
middle-drag pans, mouse wheel zooms, holding the right mouse button enables free-look and
`WASD`/`QE` free-fly with `Shift` boost); left-clicking a mortal or deity, pressing `F` (toggles),
`Left` / `Right` (`[` / `]`) to cycle, or `Tab` to switch between mortals and deities follows an
actor up close; `Z` resets to the default overview.

The three best-scoring pandas, bees, bots, brains or creatures of the round wear a gold, a silver
and a bronze ring, and the HUD gives their specimen numbers and scores; one whose score is not
above zero wears none. A bot's ring hides while the bot is off the platform, and a brain's ring
hides while the ship is destroyed. A creature's ring is a halo floating above it. A specimen's
number is the one `R` gives its brain's file.

The reef and gods modes show all of this once per group. The reef's HUD has two blocks under the
generation line: the plankton eaten this round and in the best round with the top three prey,
then the prey caught this round and in the best round with the top three hunters. The gods' HUD
shows offerings delivered with the top three mortals and blessed sacrifices with the top three
deities; in 3D, the top three mortals wear rings on the island and the top three deities wear
celestial halos above the sky ring and around their totems. `T` shows one table per group, with
`offer` and `bless` as the last columns in `gods` (`meals` and `catch` in `reef`). A specimen's
number counts within its group.

A generation is one round: every brain tries new weights, and keeps them if it scored at least
as well as before. Every 10th round the engine also keeps the best brains and refills the
population with their children, each one structural change away; the population is saved then.

## Saves

Saves are per mode, in `tmp/save/<mode>/`: `tmp/save/fighter/`, `tmp/save/bees/`,
`tmp/save/reef/`, `tmp/save/sumo/`, `tmp/save/brains/`, `tmp/save/gods/` and `tmp/save/minds/`. A
fighter, bee, sumo, brains or minds save is one file. A reef save is one folder holding `prey.bc`
and `hunters.bc`, and a gods save is one folder holding `mortals.bc` and `deities.bc`; `L` loads
both or nothing. Saves of the old fighter game (before the modes) are not loaded.

## Tests

```bash
cargo test --release                                                  # the rules, the senses, the loop, the app
cargo test --release learning_check -- --ignored --nocapture          # the bees' learning check: trains 300 rounds, minutes
cargo test --release learning_report -- --ignored --nocapture         # the reef's learning report: minutes too
cargo test --release sumo_training_report -- --ignored --nocapture    # the sumo training report: minutes too
cargo test --release brains_training_report -- --ignored --nocapture  # the glass brains training report: minutes too
cargo test --release gods_training_report -- --ignored --nocapture    # the gods training report: minutes too
cargo test --release minds_training_report -- --ignored --nocapture   # the minds training report: minutes too
```

The learning check trains a fresh swarm and asserts that late rounds deliver nectar, drink and
stay hydrated. With the engine's current weight tuner it passes on some runs and misses on
others, mostly on water.

The learning report trains fresh prey and hunters against each other and prints, round by
round, what the prey ate, how often they were caught, how long they hid and what the hunters
caught. It then compares the first and the last round's fish against fixed opponents. It asserts
only that the prey learn to feed: in an arms race nothing else is promised on a given run.

The sumo training report trains fresh bots for 300 rounds and prints, round by round, the lone
falls and the knockouts per bout, how fast the standing bots move in the second half of a bout
and the share of their bouts the bots stood. It then sums up the first and the last 30 rounds,
and asserts only that the bots stand a larger share of their bouts in the last than in the first.

The gods training report trains fresh mortals and deities with seeded populations for 150 rounds
and replays the first and last rounds' networks one side at a time against fixed reference
opponents, asserting that evolved mortals improve against a fixed smiting deity and evolved
deities improve against loyal mortals (the scammer-mortal replay is printed alongside).

The glass brains training report trains 24 seeded brains headless, prints per-round lobotomies,
kills and topology stats, and evaluates frozen generation-0 vs evolved populations against fixed
reference opponents with swapped spawn slots.

The minds training report trains fresh creatures for 300 rounds and prints, round by round, the
motes eaten, the catches, the mean score, the mean, smallest and largest network length, and how
many creatures have a hidden neuron. It asserts only that the mean score is higher in the last 30
rounds than in the first 30.

## Pictures without a hand on the keyboard

- `WRIGGLING_PANDAS_SHOT=<path>`: save a screenshot there, then quit. It is drawn off screen,
  2560 by 1440, and no window shows. Such a run saves no population, so `L` still loads your
  own last save. With no mode word, it captures the choosing menu (optional
  `WRIGGLING_PANDAS_MENU_ARGS="<mode> [options]"` preselects a mode and its options, and
  `WRIGGLING_PANDAS_MENU_SIZE=<width>x<height>` sets the menu's logical capture size).
- `WRIGGLING_PANDAS_GEN=<n>`: fast-forward to generation `n` first (when a mode word is given).
- `WRIGGLING_PANDAS_TICKS=<t>`: take it on the first frame drawn `t` ticks or more into the
  round (default 300, at least 30; when a mode word is given).
- `WRIGGLING_PANDAS_BURST=<k>`: take `k` screenshots, each due 30 ticks after the one
  before was due and taken on the first frame drawn from then on, named `<stem>-<i>.<ext>`
  (when a mode word is given).
- Simulation screenshot variables (`WRIGGLING_PANDAS_GEN`, `_TICKS`, `_BURST`, `_SEED`, `_LOAD`,
  `_GEN_LABEL`) only apply when launching a mode directly and are cleared across menu transitions.

For example `WRIGGLING_PANDAS_SHOT=tmp/reef.png WRIGGLING_PANDAS_GEN=100 cargo run --release -- reef`.
