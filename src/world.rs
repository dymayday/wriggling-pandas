use bevy::math::{Vec2, ops};
use fluffy_penguin::cge::Network;

pub const WORLD_WIDTH: f32 = 960.0;
pub const WORLD_HEIGHT: f32 = 540.0;
/// The board every world is played on, unless it is a reef or a sumo started on another.
pub const WORLD_SIZE: Vec2 = Vec2::new(WORLD_WIDTH, WORLD_HEIGHT);
pub const ROUND_TICKS: u32 = 5_000;

/// One group of actors with its own population of brains.
pub struct Side {
    /// Lower case. Its part of a save's file name and its `R` folder when the world has
    /// several sides, and its word in the HUD and the `T` table.
    pub name: &'static str,
    /// The size of a fresh population. A loaded one may differ.
    pub actors: usize,
    pub senses: usize,
    /// An actor's touch radius: the rings on its top three are sized from it.
    pub radius: f32,
    /// What `tally_of` counts for this side, as the HUD words it.
    pub tally: &'static str,
    /// The same, as the `T` table's last column head: at most 5 letters.
    pub tally_column: &'static str,
}

/// Actors are numbered across the sides in order: with counts `[40, 16]`, actors 0 to 39 are
/// side 0 and 40 to 55 are side 1. `senses`, `advance`, `score`, `position` and `tally_of`
/// take that number.
pub trait World: Send + Sync + 'static {
    /// The mode's word on the command line, and its folder under `tmp/save/`.
    const NAME: &'static str;
    /// At least one.
    const SIDES: &'static [Side];
    /// Every side's actors take this many controls.
    const CONTROLS: usize;
    /// As many values as the actor's side has senses.
    type Senses: AsRef<[f32]>;
    /// `CONTROLS` values.
    type Controls: Default + AsMut<[f32]> + Send;

    /// A world with `counts[s]` actors on side `s` on a `size` board, in the state
    /// `reset(counts)` leaves. Only the reef and sumo can be played on another board than
    /// `WORLD_SIZE`.
    fn new(counts: &[usize], size: Vec2, seed: u64) -> Self;
    /// The board, from (0, 0) to `size()`.
    fn size(&self) -> Vec2 {
        WORLD_SIZE
    }
    /// Start a round over. The random stream goes on, it is not re-seeded.
    fn reset(&mut self, counts: &[usize]);
    fn on_adopt(&mut self, _generation: usize) {}
    /// Updates world state derived from the current round's live networks, in actor order.
    fn sync_brains(&mut self, _brains: &[&Network<f32>]) {}
    /// Whether recurrent network state should be cleared before this tick's evaluation.
    fn reset_brains(&self) -> bool {
        false
    }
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

/// Two eyes, each a wedge from `inner_deg` across the nose to `outer_deg` on its own side.
/// This is the spec's "eye function": a struct, because eight plain parameters trip clippy.
pub struct Eyes {
    pub pos: Vec2,
    pub heading: f32,
    pub radius: f32,
    pub inner_deg: f32,
    pub outer_deg: f32,
}

impl Eyes {
    /// `[left, right]`: the closeness of the nearest of `things` in each eye's wedge and range.
    /// Closeness never rises with centre distance, so the nearest thing has the highest.
    pub fn nearest(
        &self,
        things: impl IntoIterator<Item = Vec2>,
        thing_radius: f32,
        range: f32,
    ) -> [f32; 2] {
        let (sin, cos) = ops::sin_cos(self.heading);
        let (forward, right) = (Vec2::new(sin, cos), Vec2::new(cos, -sin));
        let mut seen = [0.0_f32; 2];
        for t in things {
            let d = t - self.pos;
            let gap = (d.length() - thing_radius - self.radius).max(0.0);
            if gap >= range {
                continue;
            }
            let closeness = 1.0 - gap / range;
            let on_top = d.length() < 1e-3;
            // Positive when `d` points to the viewer's right.
            let deg = ops::atan2(d.dot(right), d.dot(forward)).to_degrees();
            for (eye, wedge) in [
                -self.outer_deg..=self.inner_deg,
                -self.inner_deg..=self.outer_deg,
            ]
            .iter()
            .enumerate()
            {
                if on_top || wedge.contains(&deg) {
                    seen[eye] = seen[eye].max(closeness);
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_see_left_and_right() {
        let eyes = Eyes {
            pos: Vec2::new(300.0, 200.0),
            heading: 0.0, // facing +y; +x is to the right
            radius: 5.0,
            inner_deg: 10.0,
            outer_deg: 90.0,
        };
        let (thing_radius, range) = (3.0, 100.0);
        let at = |deg: f32, dist: f32| {
            let r = deg.to_radians();
            eyes.pos + Vec2::new(r.sin(), r.cos()) * dist
        };
        let see = |p: Vec2| eyes.nearest([p], thing_radius, range);
        let [left, right] = see(at(-30.0, 50.0));
        assert!(left > 0.0 && right == 0.0);
        let [left, right] = see(at(0.0, 50.0));
        assert!(left > 0.0 && right > 0.0);
        assert_eq!(see(at(0.0, 5.0 + thing_radius + range + 1.0)), [0.0, 0.0]);
        let [left, right] = see(at(0.0, 5.0 + thing_radius + range / 2.0));
        assert!((left - 0.5).abs() < 1e-6 && (right - 0.5).abs() < 1e-6);
        assert_eq!(see(eyes.pos), [1.0, 1.0]);
        // The nearest of several wins.
        let [left, _] = eyes.nearest([at(-30.0, 80.0), at(-30.0, 20.0)], thing_radius, range);
        assert_eq!(left, see(at(-30.0, 20.0))[0]);
    }
}
