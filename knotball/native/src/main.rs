mod gallery;
mod hud;
mod play;
mod render;
mod watch;

use bevy::{input::InputSystems, prelude::*, window::WindowResizeConstraints};
use play::Game;

fn main() -> AppExit {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Knotball".into(),
            resolution: (1200, 840).into(),
            resize_constraints: WindowResizeConstraints {
                min_width: 680.,
                min_height: 476.,
                ..default()
            },
            ..default()
        }),
        ..default()
    }));
    let seed = std::env::var("KNOTBALL_SEED")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos()
        });
    gameplay(&mut app, seed.into());
    app.run()
}

fn gameplay(app: &mut App, seed: u64) {
    app.insert_resource(Game::new(seed))
        .insert_resource(ClearColor(Color::srgb_u8(10, 23, 33)))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .add_systems(
            Startup,
            (render::setup, hud::setup, gallery::setup, play::load_sounds),
        )
        .add_systems(PreUpdate, play::input.after(InputSystems))
        .add_systems(FixedUpdate, play::simulate)
        .add_systems(
            Update,
            watch::fast_forward
                .before(render::paint)
                .before(render::bend)
                .before(gallery::update),
        )
        .add_systems(
            Update,
            (render::paint, render::bend, hud::update, gallery::update),
        );
}

#[cfg(test)]
mod tests;
