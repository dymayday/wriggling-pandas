//! The fighter mode's look: the old background, pandas, sensors and bullets drawn with gizmos,
//! and the coloured score list under the shared HUD.

use bevy::prelude::*;

use crate::app::Simulation;
use crate::fighter::arena::Arena;
use crate::fighter::colors::BLACK;
use crate::game::Game;

const FONT_SIZE: f32 = 12.0;

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(BLACK))
        .init_resource::<ScoreFont>()
        .add_systems(Startup, load_font)
        .add_systems(Update, (draw, sync_score_list).after(Simulation));
}

/// The text block of the score list.
#[derive(Component)]
struct ScoreList;
/// The row of the panda in slot i.
#[derive(Component)]
struct ScoreRow(usize);
/// The list's font. `Default` gives an empty handle, so `sync_score_list` can run in a test
/// without asset storage.
#[derive(Resource, Default)]
struct ScoreFont(TextFont);

fn load_font(mut font: ResMut<ScoreFont>, asset_server: Res<AssetServer>) {
    font.0 = TextFont {
        font: asset_server.load("FiraSans-Regular.ttf").into(),
        font_size: FontSize::Px(FONT_SIZE),
        ..default()
    };
}

/// The old `gameboard::draw`.
fn draw(game: Res<Game<Arena>>, mut gizmos: Gizmos) {
    for panda in &game.world.pandas {
        panda.draw(&mut gizmos);
    }
    for bullet in &game.world.bullets {
        bullet.draw(&mut gizmos);
    }
}

fn row_text(game: &Game<Arena>, slot: usize) -> String {
    format!("{slot:3} : {:4}\n", game.world.pandas[slot].score)
}

/// One row per live panda, in slot order, in the panda's colour. Only a row whose score
/// changed is written: a changed span makes Bevy lay the whole block out again.
fn sync_score_list(
    game: Res<Game<Arena>>,
    font: Res<ScoreFont>,
    mut commands: Commands,
    blocks: Query<Entity, With<ScoreList>>,
    mut rows: Query<(Entity, &ScoreRow, &mut TextSpan)>,
) {
    let block = match blocks.single() {
        Ok(block) => block,
        Err(_) => commands
            .spawn((
                ScoreList,
                Text::default(),
                font.0.clone(),
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                Node {
                    position_type: PositionType::Absolute,
                    top: px(80),
                    left: px(10),
                    padding: UiRect::all(px(4)),
                    ..default()
                },
            ))
            .id(),
    };
    let pandas = game.world.pandas.len();
    let mut shown = 0;
    for (row, ScoreRow(slot), mut span) in &mut rows {
        if *slot >= pandas {
            commands.entity(row).despawn();
            continue;
        }
        shown += 1;
        let text = row_text(&game, *slot);
        if span.0 != text {
            span.0 = text;
        }
    }
    // The rows shown are always slots 0.., so the missing ones go at the end, in order.
    for slot in shown..pandas {
        commands.spawn((
            ScoreRow(slot),
            TextSpan(row_text(&game, slot)),
            font.0.clone(),
            TextColor(game.world.pandas[slot].color),
            ChildOf(block),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;
    use fluffy_penguin::genetic_algorithm::Population;

    /// The rows as shown: the children of the one score block, top to bottom.
    fn rows(app: &mut App) -> Vec<(usize, String)> {
        // Exactly one block, even one left without rows.
        let mut blocks = app
            .world_mut()
            .query_filtered::<Entity, (With<ScoreList>, With<Text>)>();
        let block = blocks.single(app.world()).unwrap();
        let children: Vec<Entity> = app.world().get::<Children>(block).unwrap().to_vec();
        children
            .into_iter()
            .map(|row| {
                let slot = app.world().get::<ScoreRow>(row).unwrap().0;
                (slot, app.world().get::<TextSpan>(row).unwrap().0.clone())
            })
            .collect()
    }

    #[test]
    fn the_score_list_follows_the_pandas() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Game::<Arena>::new(1));
        app.init_resource::<ScoreFont>();
        app.add_systems(Update, sync_score_list);
        app.update();
        let list = rows(&mut app);
        assert_eq!(list.len(), Arena::SIDES[0].actors);
        assert_eq!(list[0], (0, "  0 :    0\n".to_string()));
        assert_eq!(list[4], (4, "  4 :    0\n".to_string()));
        // A score that changes later shows.
        app.world_mut().resource_mut::<Game<Arena>>().world.pandas[4].score = -77;
        app.update();
        assert_eq!(rows(&mut app)[4], (4, "  4 :  -77\n".to_string()));

        // A loaded swarm of another size: the arena and the list have exactly that many pandas.
        for pandas in [5, 40] {
            let saved = Population::new(pandas, Arena::SIDES[0].senses, Arena::CONTROLS);
            app.world_mut()
                .resource_mut::<Game<Arena>>()
                .adopt(vec![saved])
                .unwrap();
            app.update();
            app.update();
            assert_eq!(
                app.world().resource::<Game<Arena>>().world.pandas.len(),
                pandas
            );
            let slots: Vec<usize> = rows(&mut app).into_iter().map(|row| row.0).collect();
            assert_eq!(slots, (0..pandas).collect::<Vec<_>>());
        }
    }
}
