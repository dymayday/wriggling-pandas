//! This is where all our actors will be stored.

mod bullet;
mod panda;
mod sensor;

pub use self::bullet::*;
pub use self::panda::*;
pub use self::sensor::*;

use crate::color_picker::BLACK2;
use crate::gameboard_controller::InputState;
use bevy::prelude::*;

// The size of the gameboard in world units. The camera scales it to fit the window.
pub const WORLD_WIDTH: f32 = 960.0;
pub const WORLD_HEIGHT: f32 = 540.0;
// The area around a panda that trigger some score.
const HITBOX_SIZE: f32 = 5.0;
// The radius of the hitbox.
const HITBOX_RADIUS: f32 = HITBOX_SIZE / 2.0;
// The maximum velocity our stuff can reach.
const MAX_PHYSICS_VEL: f32 = 250.0;
// Acceleration in pixels per second.
const ACTOR_THRUST: f32 = 2000.0;
// Rotation in radians per second.
const ACTOR_TURN_RATE: f32 = 1.0;
// Turn rate of the sensor, it also define how close the sensor can get with each other.
const SENSOR_TURN_RATE: f32 = 1.0;
// The value of nothingness from a sensor.
const NOTHINGNESS: f32 = 999.0;
// The distance a Sensor / eye can 'see'.
const SENSOR_MAX_DIST: f32 = HITBOX_SIZE * 50.0;
// The radius of a bullet hitbox.
const BULLET_RADIUS: f32 = HITBOX_RADIUS / 1.5;
// Bullet speed factor.
const BULLET_SPEED_FACTOR: f32 = 3.00;
// Time to wait between 2 shots in second.
const SHOOTING_COOLDOWN: f32 = 1.0;
// Number of output from each Sensor.
const SENSOR_OUTPUT_LEN: usize = 3;
// The length of the output array that will be passed to the A.I. engine.
pub const AI_ENGINE_INPUT_LEN: usize = 8;
// The length of the output computed from the A.I. engine.
// It correspond to the range of instructions a Panda
// can receive from its 'brain'.
pub const AI_ENGINE_OUTPUT_LEN: usize = 7;

/// Create a unit vector representing the given angle (in radians).
fn vec_from_angle(angle: f32) -> Vec2 {
    Vec2::new(angle.sin(), angle.cos())
}

/// A circle other actors can collide with or cast a ray upon.
#[derive(Debug, Clone)]
pub struct Body {
    // This is the tag of a Panda or its bullet.
    pub tag: usize,
    // Tells us if it's a bullet or not in order to prioritize bullets over anything else.
    pub is_bullet: bool,
    pub pos: Vec2,
    pub radius: f32,
}

impl Body {
    /// Returns if 2 bodies are in contact with each other.
    pub fn in_contact(&self, body: &Body) -> bool {
        self.pos.distance(body.pos) <= self.radius + body.radius
    }

    /// Time of impact along `origin + t * dir` with this body, 0 if the origin is inside it.
    pub fn ray_toi(&self, origin: Vec2, dir: Vec2) -> Option<f32> {
        let oc = origin - self.pos;
        let a = dir.length_squared();
        let b = oc.dot(dir);
        let c = oc.length_squared() - self.radius * self.radius;
        if c <= 0.0 {
            return Some(0.0);
        }
        let disc = b * b - a * c;
        if b > 0.0 || disc < 0.0 {
            return None;
        }
        Some((-b - disc.sqrt()) / a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_and_contact() {
        let body = Body {
            tag: 0,
            is_bullet: false,
            pos: Vec2::new(10.0, 0.0),
            radius: 2.0,
        };
        assert_eq!(body.ray_toi(Vec2::ZERO, Vec2::X), Some(8.0));
        assert_eq!(body.ray_toi(Vec2::ZERO, -Vec2::X), None);
        assert_eq!(body.ray_toi(Vec2::ZERO, Vec2::Y), None);
        assert_eq!(body.ray_toi(Vec2::new(9.0, 0.0), Vec2::Y), Some(0.0));

        // Grazing hit where the f32 direction isn't exactly unit length.
        let grazed = Body {
            pos: Vec2::new(302.13846, 209.75555),
            radius: HITBOX_RADIUS,
            ..body.clone()
        };
        let toi = grazed.ray_toi(Vec2::new(100.0, 100.0), vec_from_angle(1.0625));
        assert!(toi.is_some_and(|t| (t - 230.0).abs() < 1.0), "{toi:?}");

        let other = Body {
            pos: Vec2::new(13.0, 0.0),
            radius: 1.0,
            ..body.clone()
        };
        assert!(body.in_contact(&other));
        let far = Body {
            pos: Vec2::new(13.1, 0.0),
            ..other
        };
        assert!(!body.in_contact(&far));
    }
}
