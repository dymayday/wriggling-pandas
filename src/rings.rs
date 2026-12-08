use bevy::prelude::*;

use crate::app::Simulation;
use crate::game::Game;
use crate::world::World;

/// Above every mode's drawing.
const RING_Z: f32 = 7.0;

pub fn plugin<W: World>(app: &mut App) {
    app.init_resource::<RingArt>()
        .add_systems(Startup, setup::<W>)
        .add_systems(Update, sync_rings::<W>.after(Simulation));
}

#[derive(Component)]
struct TopRing(usize); // the ring around the actor ranked i this round

/// The ring mesh and the gold, silver and bronze materials. `Default` gives empty handles, so
/// `sync_rings` can run in a test without asset storage.
#[derive(Resource, Default)]
struct RingArt {
    mesh: Handle<Mesh>,
    colors: [Handle<ColorMaterial>; 3],
}

fn setup<W: World>(
    mut art: ResMut<RingArt>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    art.mesh = meshes.add(Annulus::new(
        1.7 * W::SIDES[0].radius,
        2.1 * W::SIDES[0].radius,
    ));
    art.colors = [(255, 205, 40), (236, 238, 245), (214, 130, 60)]
        .map(|(r, g, b)| materials.add(Color::srgb_u8(r, g, b)));
}

/// Rings the round's three best-scoring actors; a rank nobody holds yet shows no ring.
fn sync_rings<W: World>(
    game: Res<Game<W>>,
    art: Res<RingArt>,
    mut commands: Commands,
    mut rings: Query<(&TopRing, &mut Transform, &mut Visibility)>,
) {
    let top = game.top(0, art.colors.len());
    let place = |rank: usize| match top.get(rank) {
        Some(&specimen) => (
            Transform::from_translation(
                game.world.position(game.actor(0, specimen)).extend(RING_Z),
            ),
            Visibility::Inherited,
        ),
        None => (Transform::default(), Visibility::Hidden),
    };
    if rings.is_empty() {
        for (rank, color) in art.colors.iter().enumerate() {
            let (at, shown) = place(rank);
            commands.spawn((
                TopRing(rank),
                Mesh2d(art.mesh.clone()),
                MeshMaterial2d(color.clone()),
                at,
                shown,
            ));
        }
    }
    for (ring, mut t, mut v) in &mut rings {
        let (at, shown) = place(ring.0);
        *t = at;
        v.set_if_neq(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bees::garden::Garden;

    #[test]
    fn rings_follow_the_top_three() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Game::<Garden>::new(1));
        app.init_resource::<RingArt>();
        app.add_systems(Update, sync_rings::<Garden>);
        app.update();
        let rings = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query::<(&TopRing, &Transform, &Visibility)>();
            let mut found: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, v)| (r.0, t.translation.truncate(), *v))
                .collect();
            found.sort_by_key(|f| f.0);
            found
        };
        // Nobody has scored: three rings, none shown.
        let found = rings(&mut app);
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|f| f.2 == Visibility::Hidden));

        let spots = [
            Vec2::new(50.0, 60.0),
            Vec2::new(700.0, 80.0),
            Vec2::new(300.0, 400.0),
        ];
        {
            let mut game = app.world_mut().resource_mut::<Game<Garden>>();
            for (slot, score, pos) in [(8, 20, spots[1]), (3, 70, spots[0]), (20, 10, spots[2])] {
                game.world.bees[slot].score = score;
                game.world.bees[slot].pos = pos;
            }
        }
        app.update();
        let found = rings(&mut app);
        for (rank, spot) in spots.into_iter().enumerate() {
            assert_eq!(found[rank], (rank, spot, Visibility::Inherited));
        }

        // The third bee loses its points: its ring goes.
        app.world_mut().resource_mut::<Game<Garden>>().world.bees[20].score = 0;
        app.update();
        let found = rings(&mut app);
        assert_eq!(found[1], (1, spots[1], Visibility::Inherited));
        assert_eq!(found[2].2, Visibility::Hidden);
    }
}
