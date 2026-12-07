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
    println!(
        "* {: <66} *",
        "PageUp/PageDown to modify the simulation's speed."
    );
    println!("* {: <66} *", "N to reset the game's speed.");
    println!(
        "* {: <66} *",
        "E to trigger the evolution process of the A.I. engine"
    );
    println!("* {: <66} *", "W to manually trigger a parametric mutation");
    println!(
        "* {: <66} *",
        " (this only apply on the weights of connection for each ANN)."
    );
    println!(
        "* {: <66} *",
        "S to save the population, L to load the last save."
    );
    println!(
        "* {: <66} *",
        "R to render the ANN of each specimens in dot/svg files"
    );
    println!("* {: <66} *", " (default path is 'tmp/').");
    println!(
        "* {: <66} *",
        "P to take a screenshot (tmp/screenshot.png), Esc to quit."
    );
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
        .add_systems(Update, (gameboard::draw, gameboard::hud))
        .run();
}
