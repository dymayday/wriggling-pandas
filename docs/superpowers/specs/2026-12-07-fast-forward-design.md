# Fast-forward: finish round & jump to generation

## Intent
Watching every 5,000-tick round in real time (~55 s) is slow. The user wants to
finish the current round instantly and to jump forward to an arbitrary generation,
with results equivalent to having watched every tick.

## Goals
- `E` finishes the current round by simulating all remaining ticks (same `dt`), then evolves normally.
- `G`, type digits, `Enter` → simulate until generation N is reached.
- Window stays responsive; HUD shows progress; `Esc` cancels.

## Non-goals / anti-goals
- No going back / snapshots / replay.
- No change to physics or to what a round means. Ending a round early on partial
  scores (old `E` behavior) is the failure mode to avoid.
- No speed-multiplier control (possible later reuse of the same loop).

## Approaches
- **A. Blocking loop** in one frame: tiny, but freezes the window for long jumps, no progress, no cancel.
- **B. Time-budgeted fast-forward** (picked by user): each frame run as many `step()`s as fit in ~15 ms, then draw.

## Design (B)
- `Game` gains `fast_forward: Option<usize>` (target generation) and `gen_input: Option<String>` (digits being typed).
- `Game::run_fast_forward(&mut self, budget: Duration)`: while target is set and budget not spent, `step()`;
  clear target once `generation >= target`. Called from a new `Update` system with 15 ms.
  The normal `FixedUpdate` tick keeps running; it's the same `step()`.
- Keys:
  - `E` → target = generation + 1 (no-op if already fast-forwarding). Old double-mutation code removed.
  - `G` → start typing. While typing: digits append, `Backspace` deletes, `Enter` sets target if
    N > generation (else warn and ignore), `Esc` cancels typing. Other keys ignored while typing.
  - `Esc` → cancels fast-forward if active, else quits.
- HUD: one extra header line: empty normally, `Go to generation: 12_` while typing,
  `Fast-forward → gen N (gen X, Y ticks left)` while running.
- Every-50-generations save/render keeps happening during a jump (unchanged `evolve`); that frame stalls, accepted.
- A successful `L` load cancels any fast-forward.
- Held keys: OS repeats of `Esc` and `E` are ignored (hold-to-cancel must never quit).
- **Controls on screen** (added by user): the key list is shown permanently in the bottom-right corner,
  from the same list `print_instructions` prints to the terminal.
- README TODO ticked.

## Check
One unit test: `Game::new` + target `generation + 1` + unlimited budget → generation is 1,
target cleared, countdown reset to `COUNTDOWN`.

## Left to the builder
Exact HUD wording.
