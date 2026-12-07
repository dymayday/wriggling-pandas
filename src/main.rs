mod actors;
mod color_picker;
mod gameboard;
mod gameboard_controller;

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;
use gameboard::Game;

fn print_instructions() {
    println!();
    println!("{:*<70}", "");
    println!("* {: ^66} *", "Welcome !");
    println!("* {: <66} *", "How to play:");
    for line in gameboard::CONTROLS {
        println!("* {: <66} *", line);
    }
    println!("{:*<70}", "");
    println!();
}

fn main() {
    print_instructions();

    App::new()
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "wriggling-pandas".into(),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: "resources".into(),
                    ..default()
                }),
            FrameTimeDiagnosticsPlugin::default(),
        ))
        .insert_resource(ClearColor(color_picker::BLACK))
        .insert_resource(Time::<Fixed>::from_hz(gameboard::DESIRED_FPS))
        .insert_resource(Game::new(true))
        .add_systems(Startup, gameboard::setup)
        .add_systems(FixedUpdate, gameboard::tick)
        .add_systems(PreUpdate, gameboard::keys.after(bevy::input::InputSystems))
        .add_systems(
            Update,
            (gameboard::fast_forward, (gameboard::draw, gameboard::hud)).chain(),
        )
        .run();
}
