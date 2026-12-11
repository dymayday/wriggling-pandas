use crate::galebone::storm::StormArena;
use crate::world::World;

#[test]
fn scaffold_world_name_is_galebone() {
    assert_eq!(StormArena::NAME, "galebone");
}
