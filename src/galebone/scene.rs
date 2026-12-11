use bevy::prelude::*;

use crate::observer::{ObserverConfig, ObserverPose};

pub const EYE: Vec3 = Vec3::new(-38.0, 34.0, 148.0);
pub const AIM: Vec3 = Vec3::new(-12.0, 53.0, -18.0);
pub const FIELD_OF_VIEW: f32 = 45.0_f32.to_radians();
pub const VORTEX_DIR: Vec3 = Vec3::new(0.52, 0.30, -0.80);
pub const FOG_COLOR_RGB: [f32; 3] = [0.028, 0.046, 0.088];
#[allow(dead_code)]
pub const FOG_START: f32 = 240.0;
pub const FOG_END: f32 = 1450.0;
pub const FAR: f32 = 3200.0;
pub const OCEAN_FLOOR_Y: f32 = 6.0;
pub const MAX_ROAM: f32 = 600.0;
pub const SKY_RADIUS: f32 = 2400.0;
pub const OCEAN_RADIUS: f32 = 1600.0;

#[derive(Component)]
pub struct SkyDome;

#[derive(Component)]
pub struct OceanSurface;

#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Observer {
    pub pose: ObserverPose,
    pub follow: Option<usize>,
}

impl Default for Observer {
    fn default() -> Self {
        let cfg = default_observer_config(|_| OCEAN_FLOOR_Y);
        Self {
            pose: ObserverPose::from_config(&cfg),
            follow: None,
        }
    }
}

pub const fn default_observer_config(floor_y: fn(Vec2) -> f32) -> ObserverConfig {
    ObserverConfig {
        eye: EYE,
        aim: AIM,
        floor_y,
        min_floor_y: OCEAN_FLOOR_Y,
        max_roam: MAX_ROAM,
        min_distance: 24.0,
        max_distance: 620.0,
        fly_pivot_min: 60.0,
        orbit_sensitivity: 0.005,
        look_sensitivity: 0.004,
        zoom_per_line: 1.12,
        fly_speed: 210.0,
        fly_boost: 2.5,
        max_fly_dt: 0.1,
    }
}
