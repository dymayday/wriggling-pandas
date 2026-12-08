use bevy::math::Vec2;

pub const WORLD_WIDTH: f32 = 960.0;
pub const WORLD_HEIGHT: f32 = 540.0;
pub const ROUND_TICKS: u32 = 5_000;

pub trait World: Send + Sync + 'static {
    /// The mode's word on the command line, and its folder under `tmp/save/`.
    const NAME: &'static str;
    const ACTORS: usize;
    const SENSES: usize;
    const CONTROLS: usize;
    /// An actor's touch radius: the rings on the top three are sized from it.
    const ACTOR_RADIUS: f32;
    /// What `tally_of` counts, as the HUD words it.
    const TALLY: &'static str;
    /// The same, as the `T` table's last column head: at most 5 letters.
    const TALLY_COLUMN: &'static str;
    /// `SENSES` values.
    type Senses: AsRef<[f32]>;
    /// `CONTROLS` values.
    type Controls: Default + AsMut<[f32]> + Send;

    /// A world of `actors` actors, in the state `reset(actors)` leaves.
    fn new(actors: usize, seed: u64) -> Self;
    /// Start a round over with `actors` actors. The random stream goes on, it is not re-seeded.
    fn reset(&mut self, actors: usize);
    /// Runs once at the start of every tick, before any `senses`. Does nothing by default.
    fn begin_tick(&mut self) {}
    fn senses(&self, actor: usize) -> Self::Senses;
    /// One tick: actor `i` acts on `controls[i]`.
    fn advance(&mut self, controls: &[Self::Controls]);
    /// Actor `i`'s score this round.
    fn score(&self, actor: usize) -> i32;
    fn position(&self, actor: usize) -> Vec2;
    /// Actor `i`'s part of the round's tally.
    fn tally_of(&self, actor: usize) -> u32;
}
