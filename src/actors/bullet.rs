//! This implement the bullet system that is used as a score function.

use super::*;

#[derive(Debug, Clone)]
pub struct Bullet {
    // The tag of the shooter.
    pub tag: usize,
    // The position of the bullet through space.
    pub pos: Vec2,
    pub velocity: Vec2,
    // Store if a bullet should be removed from the gameboard next frame in case it's outside of
    // the gameboard or it touched a panda.
    pub to_remove: bool,
    // The color of the panda that fired this bullet.
    color: Color,
}

impl Bullet {
    pub fn new(tag: usize, pos: Vec2, facing: f32, color: Color) -> Self {
        Bullet {
            tag,
            pos,
            velocity: vec_from_angle(facing) * ACTOR_THRUST,
            to_remove: false,
            color,
        }
    }

    pub fn body(&self) -> Body {
        Body {
            tag: self.tag,
            is_bullet: true,
            pos: self.pos,
            radius: BULLET_RADIUS,
        }
    }

    /// Updates the position of a bullet.
    pub fn update(&mut self, dt: f32) {
        self.velocity = self.velocity.clamp_length_max(MAX_PHYSICS_VEL);
        self.pos += self.velocity * dt * BULLET_SPEED_FACTOR;

        // Checks wether we should remove this bullet from the gameboard if it goes out of scope.
        self.to_remove = !self.in_bbox();
    }

    /// Draw the bullet on the gameboard.
    pub fn draw(&self, gizmos: &mut Gizmos) {
        gizmos.circle_2d(self.pos, BULLET_RADIUS, self.color);
    }

    /// Tells us if the bullet is inside the gameboard.
    pub fn in_bbox(&self) -> bool {
        (0.0..=WORLD_WIDTH).contains(&self.pos.x) && (0.0..=WORLD_HEIGHT).contains(&self.pos.y)
    }
}
