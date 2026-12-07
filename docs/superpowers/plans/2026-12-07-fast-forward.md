# Fast-forward Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `E` finishes the current round by simulating every remaining tick; `G`+digits+`Enter` fast-forwards to generation N; both stay responsive and cancellable; controls are listed on screen.

**Architecture:** `Game` holds an optional target generation. A new `Update` system calls `Game::run_fast_forward(15 ms)`, which runs `step()` until the budget is spent or the target is reached. Keys and HUD drive/show that state. One `CONTROLS` list feeds both the terminal banner and an on-screen panel.

**Tech Stack:** Rust 2024, Bevy 0.20, fluffy-penguin.

**Spec:** `docs/superpowers/specs/2026-12-07-fast-forward-design.md`

## Global Constraints
- Same `step()` / `dt` as normal play; no physics change, no partial-score round end.
- Forward only; no snapshots.
- No new dependencies (`std::time::{Duration, Instant}` only).
- All changes in `src/gameboard.rs`, `src/main.rs`, `README.md`.

## Review Focus
- Holding `Esc` to cancel must not quit; holding `E` must not chain rounds (Task 2: skip `event.repeat` for both).
- `Enter` on empty / overflowing / ≤ current-generation input → leave typing mode, no jump, no panic (Task 2).
- Letter keys typed while in `G` input mode must not trigger save/load/etc. (Task 2).
- AZERTY: digits read from physical keys, so `G 1 2 Enter` works on any layout (Task 2).
- Crossing generation 50 during a jump: save + render still happen; one-frame stall accepted (Task 2 manual check).

Rejected review points: X11 focus-change Esc re-press while held (platform quirk, needs release tracking; out of scope). Shared-layout rework for <330 px windows (out of scope). Fixed ticks that run after the target is reached within the same frame are normal play, not overshoot.

---

### Task 1: Fast-forward core + `E` finishes round

**Files:**
- Modify: `src/gameboard.rs` (Game struct/new, new method, new system, `"e"` arm, tests module)
- Modify: `src/main.rs:71` (register system)

**Interfaces:**
- Produces: `Game.fast_forward: Option<usize>`; `fn run_fast_forward(&mut self, budget: Duration)`; `pub fn fast_forward(mut state: ResMut<Game>)` system.

- [ ] **Step 1: Write failing test** in `#[cfg(test)] mod tests { use super::*; ... }` at end of `src/gameboard.rs`:

```rust
#[test]
fn finishing_a_round_runs_it_to_the_next_generation() {
    let mut game = Game::new(true);
    game.fast_forward = Some(game.generation + 1);
    game.run_fast_forward(Duration::MAX);
    assert_eq!(game.generation, 1);
    assert_eq!(game.fast_forward, None);
    assert_eq!(game.countdown, COUNTDOWN);
}
```

- [ ] **Step 2:** `cargo test finishing_a_round` → FAIL (no field/method).
- [ ] **Step 3: Implement.** Field init `None`. `run_fast_forward`: `let Some(target) = self.fast_forward else { return };` then `let start = Instant::now();` loop `while self.generation < target && start.elapsed() < budget { self.step() }`; if `self.generation >= target` → set `None`, `info!` it. System `fast_forward` calls it with `FAST_FORWARD_BUDGET` (`const FAST_FORWARD_BUDGET: Duration = Duration::from_millis(15);` next to `DESIRED_FPS`). In `main.rs`: `.add_systems(Update, (gameboard::fast_forward, (gameboard::draw, gameboard::hud)).chain())`. Replace the `"e"` arm body with: if `fast_forward.is_none()` set `Some(generation + 1)` + `info!("Finishing round...")` (drop the old evolve/exploration/exploitation code).
- [ ] **Step 4:** `cargo test` → PASS; `cargo clippy` clean.
- [ ] **Step 5:** Commit `:sparkles: Finish current round with E by fast-forwarding remaining ticks`.

### Task 2: Jump to generation, Esc cancel, HUD, on-screen controls

**Files:**
- Modify: `src/gameboard.rs` (`gen_input` field, `CONTROLS`, `keys`, `hud`, `setup`, `HUD_HEADER_LINES`, load path)
- Modify: `src/main.rs` (`print_instructions` iterates `CONTROLS`)
- Modify: `README.md` (tick the fast-forward TODO)

**Interfaces:**
- Consumes: `Game.fast_forward`, `Game.generation` from Task 1.
- Produces: `Game.gen_input: Option<String>`; `pub const CONTROLS: &[&str]`.

- [ ] **Step 1: Keys.** Reborrow once (`let state = &mut *state;`). Order inside the loop, after the `Pressed` filter:
  1. If the event is a repeat and the logical key is `Key::Escape` or the character `e`/`E` → `continue`.
  2. **Input mode first** (before the existing logical-key string mapping, so numpad keys with NumLock off aren't dropped): if `gen_input.is_some()`, then
     - digit from the **physical** `event.key_code` (`Digit0..=9` / `Numpad0..=9` via a `[(KeyCode, KeyCode); 10]` table) → push;
     - else match `event.logical_key` directly: `Key::Backspace` → pop; `Key::Escape` → `gen_input = None`; `Key::Enter` → parse the buffer first (`let parsed = buf.parse::<usize>();`), then `gen_input = None`, then `Ok(n) if n > generation` → `fast_forward = Some(n)` + `info!`, otherwise `warn!` and ignore;
     - anything else ignored; `continue`.
  3. Existing mapping/match otherwise unchanged, plus: `"g"` → `gen_input = Some(String::new())`; `"escape"` → if `fast_forward.take().is_some()` `info!("Fast-forward cancelled.")` else exit.
  Update the `keys` doc comment (Esc/E repeats skipped; digits read from physical keys).
  In `reload_population_from_last_saved_game`, `Ok` branch: `self.fast_forward = None` (not in `reset_board`, which `evolve` calls mid-jump).
- [ ] **Step 2: HUD.** `HUD_HEADER_LINES = 5`; arms: `0` fps, `1` countdown, `2` generation, `3` status, `4` `"Scores :\n"`. Status (each ends with `\n`; typing wins over running): `Go to generation: {buf}_`, else `Fast-forward → gen {t} (now gen {generation}, {countdown + 1} ticks to next gen)` (`step()` runs one more tick at countdown 0), else just `"\n"` (keeps score lines from shifting).
- [ ] **Step 3: On-screen controls.** `pub const CONTROLS: &[&str]` in `gameboard.rs`, each line ≤ 66 chars:
  `PageUp/PageDown: change the simulation's speed`, `N: reset the speed`, `E: finish the current round (fully simulated)`, `G + digits + Enter: fast-forward to a generation`, `Esc: cancel fast-forward or typing, else quit`, `W: parametric mutation (connection weights)`, `S: save population, L: load last save`, `R: render each ANN to dot/svg in tmp/`, `P: screenshot to tmp/screenshot.png`.
  `setup` spawns one more `Text(CONTROLS.join("\n"))` with the same font, `TextColor(WHITE)`, `Node { position_type: Absolute, bottom: px(5), right: px(10) }` (bottom-right: away from the status line; overlap only below ~330 px window width, accepted). `print_instructions` prints the banner with a `for line in CONTROLS` loop (`"* {: <66} *"`). README: tick the fast-forward TODO.
- [ ] **Step 4:** `cargo test && cargo clippy` clean; `cargo run --release` manual check: controls visible bottom-right; HUD fps stays reasonable during a jump (lower `FAST_FORWARD_BUDGET` if it drops to ~30); E finishes a round in seconds; holding E runs one round; G 3 Enter reaches gen 3; G 0 Enter and G Enter ignored; holding Esc mid-jump cancels without quitting; `s` typed during input does nothing; a jump across gen 50 writes the save + render and only stalls one frame.
- [ ] **Step 5:** Commit `:sparkles: Jump to a generation with G, show controls on screen`.
