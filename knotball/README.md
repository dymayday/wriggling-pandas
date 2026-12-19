# Knotball

Play the Apple silicon build by opening `output/knotball/Knotball.app` on macOS. The local build has an ad hoc signature and is not notarized. You can also open `output/knotball/Knotball.html` in a modern browser. Both games run offline and share the same Rust simulation and Fluffy Penguin controllers. The native game runs independently of the repository’s main launcher.

## Watch evolution

Knotball opens on 64 simultaneous head-to-head matches. Every heat puts all 64 blue and 64 red networks on the field exactly once. Each court has a blue player, a red player and its own score. The opponents rotate after each generation. Slot numbers identify players within a generation and can change hands when the next generation is born.

Each match lasts **90 seconds**. After every goal, the same pair serves again on a new peg layout. The score and clock continue. At the buzzer, the higher score wins. If the goals are tied, the ring’s half decides the match. A centered ring leaves a tie intact.

The grid shows 16 live courts per page. Click a court to inspect both networks, their fitness and the actions they request. Use Escape to return. On Mac, B and F jump to the current blue or red leader, Space pauses, + and − adjust speed, and the arrow keys change page or inspect adjacent courts. Both versions start at 1×. Three heats take 4 minutes 30 seconds per generation at real time. The 4× and 8× controls speed up the simulation when the device can keep up.

### Go to a generation

Press **G** or click **Go to gen**. Type a future generation number of up to seven digits and press **Enter**. Use **Backspace** to edit or **Esc** to cancel. For example, from generation 2 you can enter 25 to run through the end of generation 24. When the display reaches 25, its first heat is ready. The most recent champion replay will be for generation 24.

- Click **Next round** or press **E** to fast-forward through the remaining heats to the start of the next generation. The button changes to **Stop** during fast-forward.
- **Esc** or **E** stops fast-forwarding at the current position. **N** stops it and resets the speed to 1×.
- **G** lets you change an active target. Canceling the edit restores the original target.
- To examine a generation before it makes its first move, pause before setting the target. Otherwise normal playback resumes on arrival. Pausing during fast-forward stops the run.

The engine plays all 64 courts and runs selection for every intervening generation. It works in short batches so the controls stay responsive. Large targets can take time. Help, champion replays and challenges suspend progress. In a human challenge **E** still plants a peg.

### Champion replays

Click the hook-rate chart to replay a champion. R opens the latest completed generation. During replay use B or F to switch teams, arrows to change generation, Space to pause or replay, and Escape to return. The browser has the same replay choices under **Generation history**. The replay runs the selected network against its original opponent from the original starting positions. It pauses live training and does not feed its results into selection.

The last 48 generations of results and champion pairs are kept in memory. Closing or reloading starts a fresh experiment. To reproduce a run from the beginning, use the seed in Help. Set `KNOTBALL_SEED=1701` for the native executable or append `#seed=1701` to the browser URL. A seed reproduces initial conditions and random draws, not a saved point in the run. Different targets may diverge numerically.

## What evolves

Each rope has a Fluffy Penguin neural network. Ten times per simulated second it senses 18 values covering relative positions, ring velocity, nearby posts, hook state, tension, body bend, windup and cooldown. Seven outputs control steering in two dimensions, whether to close or release the grip, requests to snap and place a peg, and front and rear curl. The 15 interior joints interpolate those two curl values. The body still has 17 points. The network controls its behavior and evolves its own internal connections.

No motor decisions are provided by a coach. Even a rope that moves away from the ring is following its own controller. The arena enforces contact, one peg per rally, recharge, collisions, windup, scoring and the 90-second clock. A displayed intention can be illegal to execute at that instant.

1. Each pair plays three heats with the same opening layout. The opening peg pattern varies by board and generation. Heat one scores both inherited networks. Heat two tests a blue weight variation against the inherited red network. Heat three tests a red variation against the inherited blue network. This gives each contender one CMA-ES proposal and a comparison against the same opponent.
2. Fitness includes up to 10 for proximity, 10 for first contact with a closed grip, up to 20 for holding, and a signed territorial reward based on the ring’s position. Each goal is worth ±150 and the match result is worth ±50. A rope that never catches the ring keeps its proximity points and any net penalty. It cannot gain positive match credit from the other player’s mistakes. The scoreboard still counts every goal.
3. Each side keeps its better result against the inherited opponent. The hook percentage counts players who caught the ring at least once in their retained run. Snap and brace totals count individual uses across rallies. Fluffy Penguin selects up to 12 diverse parents per side, mutates and crosses network structures, and promotes the winners. Knotball caps offspring at 240 genes by replacing oversized offspring with a copy of that team’s winner. Inexperienced populations can miss the ring for a whole heat or regress when the opponents change.

To measure transfer separately, run `cargo run --locked --release --example measure -- 1701 12` in this directory. The two founders and each subsequent champion pair face the same eight unseen random networks on three layouts, 48 trials per checkpoint. The evaluation never affects training. The CSV’s hook, snap and brace totals describe retained training trials. Wins, losses and draws describe this separate test.

## Challenge a champion

Press C on Mac or use the challenge button in the browser. Live evolution freezes. You steer blue with WASD, arrows or dragging and automatically close your grip on contact. The blue network still curls the body. Red controls all its actions. Pull the ring across the left goal. E plants a peg and Space snaps in your steering direction. Build grip for 0.6 seconds or brace for immediate power. In the human challenge a goal ends the rally. If neither player scores within 90 seconds, the ring’s half decides the point. A centered tie in a human challenge plays on. First to three wins. Return to the population with C or the on-screen control. Challenges do not change the population.

## Native Bevy build

From the `knotball` directory, use Rust stable with a C++ linker and the platform dependencies for Bevy 0.20.1. The desktop version uses keyboard and mouse. Right-click is another way to snap. H opens help, M toggles sound, and R restarts while paused.

```sh
export CARGO_TARGET_DIR="$PWD/../target/knotball-native"
cargo run --locked --release --manifest-path native/Cargo.toml
cargo test --locked --release --manifest-path native/Cargo.toml
cargo clippy --locked --release --manifest-path native/Cargo.toml --all-targets -- -D warnings
KNOTBALL_SHOTS="$PWD/../output/knotball/screenshots" cargo test --locked --release --manifest-path native/Cargo.toml render_match -- --ignored
```

The last command requires a GPU. It captures the spectator, replay and challenge views and checks the camera mapping and audio clips. Run `python3 native/package_macos.py` on macOS to rebuild the app and its ZIP for your machine. The desktop renderer uses textures baked from Knotball’s original canvas art, a deformable rope mesh, synthesized sounds and Barlow Bold under the SIL Open Font License in `native/art/OFL.txt`.

## Browser build and shared tests

From this directory, use Python 3 and Rust stable with the WebAssembly standard library installed. The first build may need network access to fetch the locked dependencies. The build selects rustup’s stable compiler when rustup is available. All random draws in the game come from a seeded population.

```sh
rustup target add --toolchain stable wasm32-unknown-unknown
python3 build.py
CARGO_TARGET_DIR=../target/knotball cargo test --locked --release --lib
CARGO_TARGET_DIR=../target/knotball cargo clippy --locked --lib --tests -- -D warnings
```

The simulation runs at 60 Hz. The renderer samples live court states. The resulting HTML has no remote assets or runtime requests.
