use bevy::prelude::*;

use crate::app::Simulation;
use crate::game::Game;
use crate::world::World;

/// Above every mode's drawing.
const RING_Z: f32 = 7.0;
/// Gold, silver, bronze.
pub const RING_COLORS: [(u8, u8, u8); 3] = [(255, 205, 40), (236, 238, 245), (214, 130, 60)];

pub fn plugin<W: World>(app: &mut App) {
    app.init_resource::<RingArt>()
        .add_systems(Startup, setup::<W>)
        .add_systems(Update, sync_rings::<W>.after(Simulation));
}

/// The ring around the specimen ranked `rank` this round on side `side`.
#[derive(Component)]
struct TopRing {
    side: usize,
    rank: usize,
}

/// The ring mesh, for a radius of 1 (each ring is scaled by its side's radius), and the gold,
/// silver and bronze materials. `Default` gives empty handles, so `sync_rings` can run in a test
/// without asset storage.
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
    art.mesh = meshes.add(Annulus::new(1.7, 2.1));
    art.colors = RING_COLORS.map(|(r, g, b)| materials.add(Color::srgb_u8(r, g, b)));
}

/// Rings each side's three best-scoring specimens; a rank nobody holds yet shows no ring.
fn sync_rings<W: World>(
    game: Res<Game<W>>,
    art: Res<RingArt>,
    mut commands: Commands,
    mut rings: Query<(&TopRing, &mut Transform, &mut Visibility)>,
) {
    let tops: Vec<Vec<usize>> = (0..W::SIDES.len())
        .map(|side| game.top(side, art.colors.len()))
        .collect();
    let place = |side: usize, rank: usize| {
        let radius = W::SIDES[side].radius;
        let sized = Transform::from_scale(Vec3::new(radius, radius, 1.0));
        match tops[side].get(rank) {
            Some(&specimen) => (
                sized.with_translation(
                    game.world
                        .position(game.actor(side, specimen))
                        .extend(RING_Z),
                ),
                Visibility::Inherited,
            ),
            None => (sized, Visibility::Hidden),
        }
    };
    if rings.is_empty() {
        for side in 0..W::SIDES.len() {
            for (rank, color) in art.colors.iter().enumerate() {
                let (at, shown) = place(side, rank);
                commands.spawn((
                    TopRing { side, rank },
                    Mesh2d(art.mesh.clone()),
                    MeshMaterial2d(color.clone()),
                    at,
                    shown,
                ));
            }
        }
    }
    for (ring, mut t, mut v) in &mut rings {
        let (at, shown) = place(ring.side, ring.rank);
        *t = at;
        v.set_if_neq(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bees::garden::{BEE_RADIUS, Garden};
    use crate::pair::Pair;
    use fluffy_penguin::genetic_algorithm::Population;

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
                .map(|(r, t, v)| (r.rank, t.translation.truncate(), *v))
                .collect();
            found.sort_by_key(|f| f.0);
            found
        };
        // Nobody has scored: three rings, none shown.
        let found = rings(&mut app);
        assert_eq!(found.len(), 3);
        assert!(found.iter().all(|f| f.2 == Visibility::Hidden));
        let scales: Vec<Vec3> = app
            .world_mut()
            .query::<(&TopRing, &Transform)>()
            .iter(app.world())
            .map(|(_, t)| t.scale)
            .collect();
        assert_eq!(scales, [Vec3::new(BEE_RADIUS, BEE_RADIUS, 1.0); 3]);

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

    #[test]
    fn each_side_wears_its_own_rings() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        let mut game = Game::<Pair>::new(1);
        game.world.scores = vec![5, -1, 9, 7, 2];
        app.insert_resource(game);
        app.init_resource::<RingArt>();
        app.add_systems(Update, sync_rings::<Pair>);
        app.update();
        // By (side, rank): where, how big, shown.
        let rings = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query::<(&TopRing, &Transform, &Visibility)>();
            let mut found: Vec<_> = q
                .iter(app.world())
                .map(|(r, t, v)| ((r.side, r.rank), (t.translation.truncate(), t.scale.x, *v)))
                .collect();
            found.sort_by_key(|f| f.0);
            found
        };
        let found = rings(&mut app);
        assert_eq!(found.len(), 6);
        let shown = Visibility::Inherited;
        assert_eq!(found[3], ((1, 0), (Vec2::new(300.0, 50.0), 10.0, shown)));
        assert_eq!(found[0], ((0, 0), (Vec2::new(200.0, 50.0), 4.0, shown)));
        assert_eq!(found[2].1.2, Visibility::Hidden); // only two left scores above zero
        // Hidden or not, a ring is sized from its side's radius.
        assert!(
            found
                .iter()
                .all(|&((side, _), (_, scale, _))| scale == [4.0, 10.0][side])
        );

        app.world_mut().resource_mut::<Game<Pair>>().world.scores[3..].fill(0);
        app.update();
        let found = rings(&mut app);
        assert!(found[3..].iter().all(|f| f.1.2 == Visibility::Hidden));

        {
            let mut game = app.world_mut().resource_mut::<Game<Pair>>();
            game.adopt(vec![Population::new(5, 2, 1), Population::new(2, 1, 1)])
                .unwrap();
            game.world.scores[5] = 7;
        }
        app.update();
        let found = rings(&mut app);
        assert_eq!(found[3], ((1, 0), (Vec2::new(500.0, 50.0), 10.0, shown)));
    }
}
