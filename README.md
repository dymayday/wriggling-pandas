# wriggling-pandas

A Rust + Bevy neuroevolution arcade where every creature, fish, bee, bot, starship, and sky-deity is piloted by a small neural network trained by [`fluffy-penguin`](https://github.com/dymayday/fluffy-penguin) (an artificial neural network combined with a genetic algorithm).

The project started as a way to learn Rust and game dev for fun, and grew into one executable housing six distinct 2D and 3D worlds—plus [one nostalgic museum piece](#where-it-all-started-fighter-pre-ai-driven-development) tucked at the bottom.

## Quick Start

### Requirements

- [Rust](https://rustup.rs/) (edition 2024; Bevy 0.20.1 requires Rust 1.97.1+)
- [Bevy](https://bevyengine.org/) 0.20 — on Linux, install [Bevy's Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md)
- [Graphviz](https://graphviz.org/) *(optional)* — pressing `R` exports every brain to `.dot`/`.svg` using `dot`

### Launch the Choosing Menu

Running with no arguments opens the graphical launcher, where you can browse all worlds, tweak Reef and Sumo options before launching, and preview the exact CLI command:

```bash
cargo run --release
```

![Graphical choosing menu with Reef options](docs/screenshots/menu.png)

**Menu controls:** click a card or use `↑`/`↓` (`W`/`S`, `K`/`J`) or `1`–`7` to pick a mode; adjust **Reef** or **Sumo Storm** options with the stepper buttons (`Scale fish` matches default density on Reef, `R` resets options to defaults); press `Enter`, `Space`, or double-click a card to launch; `Esc` quits. Press `M` inside any game to return to the menu (preserving the current mode's Reef or Sumo options).

### Launch a Game Directly

```bash
cargo run --release -- bees                                              # foraging meadow (2D)
cargo run --release -- reef                                              # predator-prey lagoon (2D)
cargo run --release -- reef --prey 150 --hunters 40 --size 1920x1080     # larger lagoon
cargo run --release -- sumo                                              # crumbling sky-ring (3D)
cargo run --release -- sumo --bots 80 --radius 500 --bout 500            # faster, bigger arena
cargo run --release -- brains                                            # Glass Brains (3D)
cargo run --release -- gods                                              # Puppeteer Gods (3D)
cargo run --release -- minds                                             # Glass Minds (3D)
```

Passing an unknown mode name prints all valid modes (`fighter, bees, reef, sumo, brains, gods, minds`) and exits with an error.

## Games at a Glance

| Mode | View | Populations | Configurable CLI Options |
| --- | --- | --- | --- |
| [**Bees**](#bees) | 2D | 48 bees | None |
| [**Reef**](#reef) | 2D | 40 prey / 16 hunters | `--prey`, `--hunters`, `--size` |
| [**Sumo Storm**](#sumo-storm) | 3D | 40 bots | `--bots`, `--radius`, `--bout` |
| [**Glass Brains**](#glass-brains) | 3D | 24 ships | None |
| [**Puppeteer Gods**](#puppeteer-gods) | 3D | 48 mortals / 8 deities | None |
| [**Glass Minds**](#glass-minds) | 3D | 40 creatures (+ 2 anglers) | None |

*(Looking for mode `1`, `fighter`? Scroll down to [Where It All Started](#where-it-all-started-fighter-pre-ai-driven-development).)*

---

## Bees

![Bees gameplay screenshot](docs/screenshots/bees.png)

A sunlit 2D meadow where 48 bees learn to forage. Bees score by gathering nectar from flowers (`+10`) and delivering it back to the central hive (`+50`), hydrate at two ponds (`+1` when thirsty—going 1,200 ticks without water dries a bee out and cuts its top speed to 10%), and avoid two carnivorous traps (`-30` and loss of carried nectar).

**Run:**

```bash
cargo run --release -- bees
```

**Configuration:** `bees` takes no CLI options (fixed `960×540` board, 48 bees, 12 flowers, 2 ponds, 2 traps). Fixed 2D camera.

---

## Reef

![Reef gameplay screenshot](docs/screenshots/reef.png)

A 2D lagoon where two independent populations co-evolve against each other. Agile silver prey graze on glowing plankton clouds (`+10` per piece; each cloud holds 6 pieces), lose points when caught (`-80`, respawning immediately inside a coral clump) or when starving (`-10` per 600 ticks without food), and can hide inside six coral clumps where hunters can neither see nor enter. Bigger, darker hunters are faster in a straight line while prey turn much tighter; each catch scores `+10` and puts the hunter into a 90-tick digestion state (orange belly, unable to catch).

**Run:**

```bash
cargo run --release -- reef
cargo run --release -- reef --prey 150 --hunters 40 --size 1920x1080
```

**Configuration** *(options may appear in any order, or be tuned in the choosing menu)*:

| Option | Default | Allowed Range / Format | Description |
| --- | --- | --- | --- |
| `--prey <count>` | `40` | `2..=200` | Starting prey population |
| `--hunters <count>` | `16` | `2..=200` | Starting hunter population |
| `--size <width>x<height>` | `960x540` | Each side `400..=4000` | Board dimensions (must fit the 6 coral clumps) |

- Without `--size`, `reef` prints copy-pasteable 16:9 board presets from `960x540` up to `3840x2160` with density-matched populations (capped at 200 prey, keeping the default hunter ratio).
- Plankton scales automatically with the lagoon: 8 clouds on `960x540` with 40 prey, increasing with board area or prey count (whichever calls for more—e.g. `1920x1080` spawns 32 clouds; 200 prey get 40).
- Loading a save (`L`) adopts the save's population sizes while keeping the board size you launched with.

---

## Sumo Storm

![Sumo Storm gameplay screenshot](docs/screenshots/sumo.png)

Bumper bots battling across timed bouts on a crumbling stone ring high in the clouds. Each bout starts with a full stone platform that shrinks inward from the rim; any bot whose center passes the edge plunges off until the next bout, and a bout ends when at most one bot remains standing. Collisions always kick bots apart above a minimum speed so crowds never deadlock. A bot can **brace** to sacrifice drive for stronger braking and double collision mass. Scores are averaged per bout across knockouts (`100`, awarded to the last still-standing rival to hit a bot within 90 ticks before it falls), survival share (`50`), and last standing (`50`).

**Run:**

```bash
cargo run --release -- sumo
cargo run --release -- sumo --bots 80 --radius 500
cargo run --release -- sumo --bout 500    # platform crumbles twice as fast
```

**Configuration** *(options may appear in any order, or be tuned in the choosing menu)*:

| Option | Default | Allowed Range | Description |
| --- | --- | --- | --- |
| `--bots <count>` | `40` | `2..=200` | Starting bumper bots |
| `--radius <units>` | `250` | `100..=1000` | Starting platform radius (each bot has radius `10`) |
| `--bout <ticks>` | `1000` | `300..=4940` | Ticks for the platform to crumble completely (max bout length) |

- Fewer `--bout` ticks make the stone ring collapse faster. Bout duration does not scale with `--radius`, so larger platforms recede faster in units per tick.
- A bout starting with fewer ticks remaining in the round is shortened to fit them (a new bout starts only when enough ticks remain for the minimum bout plus break).
- Loading a save (`L`) adopts the save's bot count while keeping the `--radius` and `--bout` you launched with.

**Camera controls:** mouse wheel zooms up to ~4× closer; left-drag pans across the platform; `Z` resets to the full platform view.

---

## Glass Brains

![Glass Brains gameplay screenshot](docs/screenshots/brains.png)

Twenty-four translucent 3D neural-constellation spaceships dogfighting inside a shrinking crystal nebula sphere. Each ship's physical hull is built straight from its live `fluffy-penguin` genome: genome length sets mass and agility, active sensor inputs mount four front crystal dishes, four stern cores drive yaw, pitch, thrust, and the plasma cannon, hidden neurons form an ablative crystal shield shell around the spine, active forward jumpers back up damaged actuator cores, and active recurrent jumpers spin golden gyro-rings that preserve decaying sensor echoes after a dish is lost. Plasma hits shatter individual pods mid-bout—blinding dishes, degrading engines or cannons, or absorbing onto hidden armor pods—and a ship is destroyed after two spine hits or three vital lobotomies. Rounds are split into bouts and scored as the average per bout.

**Run:**

```bash
cargo run --release -- brains
```

**Configuration:** `brains` takes no CLI options (24 ships, 12 senses, 4 controls, shrinking nebula bouts).

**Camera & HUD controls:**
- The custom glassmorphic HUD starts with the controls panel collapsed—press `?` to toggle it.
- **Left-drag:** orbit · **Middle-drag** or **`Shift` + Left-drag:** pan · **Mouse wheel:** zoom (or dolly forward/back while free-flying)
- **Hold Right-click** (temporary) or press **`V`** (toggle): Free-Fly observer mode (`WASD` move, `Q`/`E` descend/ascend, `Shift` speed boost, right-drag or left-drag while toggled to look; `V` or `Esc` exits; `S` and `E` are suppressed while flying)
- **`F`:** cycle through the top 3 leaders (then release) · **`Z`:** reset view

---

## Puppeteer Gods

![Puppeteer Gods gameplay screenshot](docs/screenshots/gods.png)

Two 3D populations co-evolving on a floating emerald archipelago ringed by waterfalls. Forty-eight mortals forage wild and blessed fruit on the central plaza, carry offerings across the canal and arched bridges to outer totem shrines, and can dash out of incoming smite warnings. Eight expressive mask-deities perched on the sky bridge move a ground cursor in their own totem-aligned frame, casting golden **blessing rain** onto the plaza (spawning high-value, speed-boosting fruit) or crimson **smite lightning** anywhere on the island. Mortals earn more by scamming a deity's blessed fruit to a rival shrine; deities score for blessed offerings at their own shrine and for smiting off-plaza scammers carrying their blessed fruit closer to a rival totem, and lose points when scammed or when smiting innocent mortals.

**Run:**

```bash
cargo run --release -- gods
```

**Configuration:** `gods` takes no CLI options (48 mortals, 8 deities).

**Camera controls:**
- **Left-drag:** orbit · **`Shift` + Left-drag** or **Middle-drag:** pan · **Mouse wheel:** zoom
- **Hold Right-click:** free-look + `WASD`/`Q`/`E` free-fly (`Shift` boosts speed; fly keys are suppressed from global shortcuts while flying)
- **Left-click** a mortal or deity, or press **`F`** (toggle), **`Left`/`Right`** (`[`/`]`) to cycle, or **`Tab`** to switch between mortals and deities to follow up close
- **`Z`:** reset to the default overview

---

## Glass Minds

![Glass Minds gameplay screenshot](docs/screenshots/minds.png)

Forty translucent creatures swimming through a 3D deep-water box (`960×540×540`) whose bodies *are* their own live networks: a front tendril for every sense still read, a glowing orb for each hidden neuron, rear fins for the three controls (yaw, pitch clamped to ±70°, thrust), and internal filaments lit by live activation. A larger genome builds a heavier body (mass `1` for a fresh network, growing linearly with genome length), making bloated brains slower to accelerate and turn while pruned ones stay nimble. Golden motes sink through the light shafts (`+10` each). Two scripted anglerfish chase the nearest creature within 350 units (or wander), dangling a glowing lure indistinguishable from a mote to the creatures' senses; getting caught costs `-50` (respawning far from all anglers) and puts the angler into a digestion cooldown. Only the angler body next to the lure reveals the trap.

**Run:**

```bash
cargo run --release -- minds
```

**Configuration:** `minds` takes no CLI options (40 creatures, 2 scripted anglerfish).

**Camera controls:**
- **Left-drag:** orbit · **`Shift` + Left-drag** or **Middle-drag:** pan · **Mouse wheel:** zoom
- **Hold Right-click:** free-look + `WASD`/`Q`/`E` free-fly (`Shift` boosts speed; fly keys are suppressed from global shortcuts while flying)
- **Left-click** a creature, or press **`F`** (toggle) / **`Left`/`Right`** (`[`/`]`) to follow a creature up close and inspect its live neural network (panning, right-click free-fly, `F`, or `Z` releases follow)
- **`Z`:** reset to the default overview

---

## Shared Controls & HUD

These keys work in every mode:

| Key | Action |
| --- | --- |
| `Up` / `Down` | Double or halve simulation speed (`22.5` to `1,440` ticks/sec; default `90`) |
| `N` | Reset to normal speed (also stops fast-forward) |
| `E` | Finish the current round (or stop fast-forward) |
| `G`, digits, `Enter` | Fast-forward to a target generation (`Backspace` edits, `Esc` cancels) |
| `M` | Return to the choosing menu (preserving the current mode's Reef/Sumo options) |
| `Esc` | Cancel generation typing or fast-forward, else quit |
| `S` / `L` | Save the last settled population / load the latest save |
| `T` | Toggle live on-screen scores table, ranked best-first (capped for large populations so every side fits) |
| `R` | Render every brain to `.dot`/`.svg` in `tmp/<mode>/` (or `tmp/<mode>/<side>/` for 2-side modes; requires Graphviz) |
| `P` | Save a screenshot of the active window to `tmp/screenshot.png` |
| `?` | Show or hide the controls panel |

**Top-3 leaders:** The top three positive-scoring actors of each round wear gold, silver, and bronze rings (floating halos above creatures in `minds`, and both island rings for mortals and celestial halos for deities in `gods`). Rings hide while a `sumo` bot is off the platform or a `brains` ship is destroyed. Each specimen's ID in the HUD and `T` table matches the number `R` writes to its brain graph file. Two-side modes (`reef` and `gods`) show separate HUD blocks and `T` score tables per side (`meals`/`catch` in `reef`; `offer`/`bless` in `gods`).

## Evolution & Saves

One generation is one 5,000-tick round: every brain tests perturbed weights and keeps them if it scores at least as well as before. Every 10th round, `fluffy-penguin` keeps the strongest brains, refills the population with children one structural mutation away, and autosaves that settled snapshot.

Saves are stored per mode under `tmp/save/<mode>/`:
- **Single-side modes** (`bees`, `sumo`, `brains`, `minds`, `fighter`): one `.bc` file per save.
- **Two-side modes** (`reef`, `gods`): one timestamped folder holding `prey.bc` + `hunters.bc` or `mortals.bc` + `deities.bc` (`L` loads both or nothing).

`S` saves the last settled population (after the most recent 10th round, or the start/last load if none has settled since; rounds played afterward are not included). Legacy pre-modes fighter saves directly in `tmp/save/` are not loaded.

## Tests & Training Reports

```bash
cargo test --release                                                  # unit & integration tests (rules, senses, loop, app, menu)
cargo test --release learning_check -- --ignored --nocapture          # bees: trains 300 rounds (~minutes)
cargo test --release learning_report -- --ignored --nocapture         # reef: co-evolution & reference replay (~minutes)
cargo test --release sumo_training_report -- --ignored --nocapture    # sumo: 300-round survival & knockout report (~minutes)
cargo test --release brains_training_report -- --ignored --nocapture  # brains: seeded topology & lobotomy benchmark (~minutes)
cargo test --release gods_training_report -- --ignored --nocapture    # gods: 150-round co-evolution & reference replay (~minutes)
cargo test --release minds_training_report -- --ignored --nocapture   # minds: 300-round foraging & genome-length report (~minutes)
```

Note: `learning_check` trains from a fresh clock seed and, with the current weight tuner, passes on some runs and misses on others (mostly on hydration).

## Headless Screenshots

You can capture crisp `2560×1440` off-screen PNGs without opening a window or touching your autosaves (`L` still loads your own last save):

| Environment Variable | Applies To | Description |
| --- | --- | --- |
| `WRIGGLING_PANDAS_SHOT=<path>` | Menu or mode | Render off-screen, write PNG to `<path>`, and exit |
| `WRIGGLING_PANDAS_GEN=<n>` | Direct mode (with `_SHOT`) | Fast-forward to generation `n` before capturing |
| `WRIGGLING_PANDAS_TICKS=<t>` | Direct mode (with `_SHOT`) | Capture on the first frame at or after `t` ticks into the round (default `300`, min `30`) |
| `WRIGGLING_PANDAS_BURST=<k>` | Direct mode (with `_SHOT`) | Capture `k` frames (`1..=100`), spaced 30 ticks apart; `k = 1` writes `<path>`, `k > 1` writes zero-based `<stem>-<i>.<ext>` |
| `WRIGGLING_PANDAS_SEED=<u64>` | Direct mode (with `_SHOT`) | Seed the world and fresh (or loaded) population deterministically |
| `WRIGGLING_PANDAS_LOAD=<file>` | Single-side mode (with `_SHOT`) | Load a `.bc` population file before capturing |
| `WRIGGLING_PANDAS_GEN_LABEL=<n>` | With `_SHOT` + `_LOAD` | Override the starting generation counter (used by the HUD and `_GEN`) |
| `WRIGGLING_PANDAS_BRAINS_VIEW=<v>` | `brains` (with `_SHOT`) | Select shot camera preset: `wide` (default), `hero`, or `impact` |
| `WRIGGLING_PANDAS_MENU_ARGS="<args>"` | Menu only | Preselect a mode and options in the choosing menu |
| `WRIGGLING_PANDAS_MENU_SIZE=<W>x<H>` | Menu only (with `_SHOT`) | Logical capture dimensions for the choosing menu |

All simulation screenshot variables require `WRIGGLING_PANDAS_SHOT`, only apply when launching a mode directly, and are deactivated (cleared along with `_SHOT`) across menu transitions.

```bash
WRIGGLING_PANDAS_SHOT=tmp/reef.png WRIGGLING_PANDAS_GEN=100 cargo run --release -- reef
```

---

## Where It All Started: Fighter (Pre-AI-Driven Development)

Before there were Fresnel crystal starships, floating sky-temples, or bioluminescent abyssal brains, there were thirty-two wireframe circles with sensor sticks politely shooting tiny ring bullets at each other in a dark gray void.

This is what having fun with Rust and neuroevolution looked like **pre-AI-driven development**—and it still lives right here in slot `1` as a humble, playable reminder of where the whole project came from:

![Fighter pre-AI-driven development screenshot](docs/screenshots/fighter.png)

Each of the 32 pandas scores `+33` when one of its bullets hits a rival and loses `77` whenever it takes a hit. No shaders, no 3D camera, no CLI flags—just pure vintage circles and sticks:

```bash
cargo run --release -- fighter
```
