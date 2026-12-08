//! A Panda is the main actor of the game and is controlled by the A.I. engine.

use super::*;

#[derive(Debug, Clone)]
pub struct Panda {
    // This is this id of our panda.
    pub tag: usize,
    pub color: Color,
    pub pos: Vec2,
    // Where it's facing. Usefull for aiming/shooting/moving.
    facing: f32,
    // Facing representation as a Vec2.
    direction_vector: Vec2,
    // The velocity or 'speed'.
    velocity: Vec2,
    // Field Od Vision length.
    fov_length: f32,
    // Ray Left. It's basically a sensor from a "virtual" left eye.
    pub sensor_left: Sensor,
    // Ray Right. It's basically a sensor from a "virtual" right eye.
    pub sensor_right: Sensor,
    // Time to wait between 2 shots.
    cooldown: f32,
    // The score of our lovely beast. How well it's doing in this harsh world.
    pub score: f32,
    // This array is use to feed the A.I. engine to inform it about the state of one Panda.
    pub input_to_ai: [f32; AI_ENGINE_INPUT_LEN],
}

impl Panda {
    /// Returns a freshly borned panda with name as a usize tag.
    pub fn new(tag: usize, color: Color) -> Self {
        let pos = Vec2::new(
            rand::random_range(0.0..WORLD_WIDTH),
            rand::random_range(0.0..WORLD_HEIGHT),
        );
        let facing = rand::random_range(0.0..360.0);

        Panda {
            tag,
            color,
            pos,
            facing,
            direction_vector: vec_from_angle(facing),
            velocity: Vec2::ZERO,
            fov_length: 0.0,
            sensor_left: Sensor::new(tag, pos, facing + 0.1, color),
            sensor_right: Sensor::new(tag, pos, facing - 0.1, color),
            cooldown: 0.0,
            score: 0.0,
            input_to_ai: [0.0; AI_ENGINE_INPUT_LEN],
        }
    }

    pub fn body(&self) -> Body {
        Body {
            tag: self.tag,
            is_bullet: false,
            pos: self.pos,
            radius: HITBOX_RADIUS,
        }
    }

    /// Updates our panda: cover everything from position to score etc.
    pub fn update(&mut self, body_vec: &[Body], wrap_world: bool, dt: f32) {
        self.velocity = self.velocity.clamp_length_max(MAX_PHYSICS_VEL);
        self.pos += self.velocity * dt;

        if wrap_world {
            self.wrap_position();
        } else {
            self.confine_position();
        }

        self.sensor_left.update(self.pos, body_vec);
        self.sensor_right.update(self.pos, body_vec);
        self.build_output();

        // Here we handle the possibility for a panda to shoot based on its cooldown.
        self.cooldown -= dt;
    }

    /// Draw everything related to our panda.
    pub fn draw(&self, gizmos: &mut Gizmos) {
        // We draw the sensors before the body of a Panda to avoid having the sensors's
        // strait lines cutting the their bodies.
        self.sensor_left.draw(gizmos);
        self.sensor_right.draw(gizmos);

        gizmos.circle_2d(self.pos, HITBOX_RADIUS, self.color);

        // The 'eye' of our panda, a visual indicator of where it's actually looking.
        let eye = Isometry2d::new(
            self.pos + self.direction_vector * HITBOX_RADIUS * (3.0 / 3.5),
            Rot2::radians(-self.facing),
        );
        gizmos.ellipse_2d(eye, Vec2::new(HITBOX_SIZE / 4.0, HITBOX_SIZE / 8.0), BLACK2);
    }

    /// This is where the magic of movement takes place.
    pub fn handle_input(&mut self, input: &InputState, bullet_vector: &mut Vec<Bullet>, dt: f32) {
        let turn = dt * ACTOR_TURN_RATE * input.xaxis;
        self.facing += turn;
        self.direction_vector = vec_from_angle(self.facing);

        // Turn the sensors along the entire body.
        self.sensor_left.facing += turn;
        self.sensor_right.facing += turn;

        if input.yaxis == 0.0 {
            self.velocity = Vec2::ZERO;
        } else if input.yaxis > 0.0 {
            self.velocity += self.direction_vector * ACTOR_THRUST * dt;
        } else {
            self.velocity -= self.direction_vector * ACTOR_THRUST * dt;
        }

        // Freeze all motor functions.
        if input.freeze > 0.0 {
            self.velocity = Vec2::ZERO;
        }

        // FOV input handling part.
        // Now it's used to handle the synchronized left and right Sensor movements.
        let atan_direction_vector = self.direction_vector.y.atan2(self.direction_vector.x);
        let future_fov_turn = dt * SENSOR_TURN_RATE * input.fov_axis;
        let future_fov_vector = vec_from_angle(self.sensor_right.facing + future_fov_turn);
        let tan_diff = atan_direction_vector - future_fov_vector.y.atan2(future_fov_vector.x);

        // Only a test on one of the sensor is enough to check if the next movement is in
        // range of the sensors angle limitation.
        if (-2.0..=-0.01).contains(&tan_diff) {
            // Open or close sensors in sync.
            self.sensor_right.facing += future_fov_turn;
            self.sensor_left.facing -= future_fov_turn;

            let rs_vector = vec_from_angle(self.sensor_right.facing);
            let ls_vector = vec_from_angle(self.sensor_left.facing);
            self.fov_length = rs_vector.y.atan2(rs_vector.x) - ls_vector.y.atan2(ls_vector.x);
        }

        // Here we handle the fire situations.
        if input.fire && self.cooldown < 0.0 {
            self.cooldown = SHOOTING_COOLDOWN;
            bullet_vector.push(Bullet::new(self.tag, self.pos, self.facing, self.color));
        }
    }

    /// This is where we convert the orders from the A.I. engine to a set of commands to a Panda.
    pub fn build_input_from_ai(input: &[f32]) -> InputState {
        InputState {
            // Thruster handler.
            yaxis: input[0].abs() - input[1].abs(),
            // Turn handler.
            xaxis: input[2].abs() - input[3].abs(),
            // Sensor movement handler.
            fov_axis: input[4].abs() - input[5].abs(),
            freeze: 0.0,
            // Handle the firing part based on an arbitrary threshold.
            fire: input[6] > 0.0,
        }
    }

    /// Build the array we need to feed the A.I. engine with from the state of our Panda and its
    /// Sensors.
    fn build_output(&mut self) {
        let can_shoot = if self.cooldown <= 0.0 { 1.0 } else { 0.0 };
        let [l0, l1, l2] = self.sensor_left.output;
        let [r0, r1, r2] = self.sensor_right.output;
        self.input_to_ai = [can_shoot, self.fov_length, l0, l1, l2, r0, r1, r2];
    }

    /// Wraps the position to the bounds of the gameboard, so if it goes off the left
    /// side of the gameboard it will reappear on the right side and so on.
    fn wrap_position(&mut self) {
        let offset: f32 = HITBOX_SIZE * 2.0;

        if self.pos.x < -offset / 2.0 {
            self.pos.x += WORLD_WIDTH + offset;
        } else if self.pos.x > WORLD_WIDTH + offset / 2.0 {
            self.pos.x -= WORLD_WIDTH + offset;
        }

        if self.pos.y < -offset / 2.0 {
            self.pos.y += WORLD_HEIGHT + offset;
        } else if self.pos.y > WORLD_HEIGHT + offset / 2.0 {
            self.pos.y -= WORLD_HEIGHT + offset;
        }
    }

    /// Confine the Panda in the gameboard instead of wrapping its position.
    fn confine_position(&mut self) {
        let offset: f32 = HITBOX_SIZE * 2.0;

        if self.pos.x < -offset / 2.0 {
            self.pos.x = offset;
        } else if self.pos.x > WORLD_WIDTH + offset / 2.0 {
            self.pos.x = WORLD_WIDTH - offset;
        }

        if self.pos.y < -offset / 2.0 {
            self.pos.y = offset;
        } else if self.pos.y > WORLD_HEIGHT + offset / 2.0 {
            self.pos.y = WORLD_HEIGHT - offset;
        }
    }
}
