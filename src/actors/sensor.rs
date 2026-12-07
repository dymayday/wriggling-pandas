//! Represents a sensor (like a field of vision) using ray casting.

use super::*;

#[derive(Debug, Clone)]
pub struct Sensor {
    // The tag of the panda owning this sensor.
    tag: usize,
    // The distance from the origin of the ray.
    // NOTHINGNESS means seeing nothing.
    pub distance: f32,
    // Is it an actor we are seeing right now ?
    pub is_panda: f32,
    // Or is it a bullet ?
    pub is_bullet: f32,
    // The position from where the ray is casted.
    pub pos: Vec2,
    // The direction where the ray is fired.
    pub facing: f32,
    // The color of the panda owning this sensor.
    pub color: Color,
    // This array is use to feed the A.I. engine to inform it about what a Panda 'sense'.
    pub output: [f32; SENSOR_OUTPUT_LEN],
}

impl Sensor {
    /// Returns a new sensor init from a position and an angle.
    pub fn new(tag: usize, pos: Vec2, angle: f32, color: Color) -> Self {
        Sensor {
            tag,
            distance: -NOTHINGNESS,
            is_panda: 0.0,
            is_bullet: 0.0,
            pos,
            facing: angle,
            color,
            output: [0.0; SENSOR_OUTPUT_LEN],
        }
    }

    /// Updates the state of the sensor (position, facing angle, etc.)
    pub fn update(&mut self, pos: Vec2, body_vec: &[Body]) {
        self.pos = pos;
        self.sens(body_vec);
        self.build_output();
    }

    /// Draws a shorter version of the ray for a cleaner gameboard.
    pub fn draw(&self, gizmos: &mut Gizmos) {
        let end = self.pos + vec_from_angle(self.facing) * SENSOR_MAX_DIST / 20.0;
        gizmos.line_2d(self.pos, end, self.color);
    }

    /// Updates the distance of the closest actor the sensor 'sees', or nothing otherwise.
    pub fn sens(&mut self, body_vec: &[Body]) {
        self.distance = NOTHINGNESS;
        self.is_panda = 0.0;
        self.is_bullet = 0.0;
        let dir = vec_from_angle(self.facing);
        // Here we iter through all body we can possibly interact with and get the distance from it
        // if the ray casting encounter it.
        for body in body_vec {
            // We need to filter the objects belonging to a panda to not interact with them.
            if body.tag == self.tag {
                continue;
            }
            let dist = body.ray_toi(self.pos, dir).unwrap_or(NOTHINGNESS);
            if dist <= SENSOR_MAX_DIST && dist <= self.distance {
                self.distance = dist;
                if body.is_bullet {
                    self.is_bullet = 10.0;
                    self.is_panda = 0.0;
                } else {
                    self.is_bullet = 0.0;
                    self.is_panda = 1.0;
                }
            }
        }
        // This is a tweak to help the ANN to better precess distances.
        if self.distance == NOTHINGNESS {
            self.distance *= -1.0;
        } else {
            // Here we change the distance value of the object we 'see' to be inversely
            // proportionnate to its actual value so a closer object will have a higher
            // positive value than a distant one.
            self.distance = SENSOR_MAX_DIST - self.distance;
        }
    }

    /// Build the output of the Sensor that correspond to its state. It's use to feed the A.I.
    /// engine.
    fn build_output(&mut self) {
        self.output = [self.is_bullet, self.is_panda, self.distance];
    }
}
