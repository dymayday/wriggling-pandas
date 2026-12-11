use bevy::prelude::*;

#[derive(Resource, Default, Clone)]
pub struct GaleboneMeshes {
    pub sky_dome: Handle<Mesh>,
    pub ocean_disc: Handle<Mesh>,
    pub sea_stacks: [Handle<Mesh>; 4],
    pub foam_collar: Handle<Mesh>,
    pub waterfall: Handle<Mesh>,
    pub bridge_span: Handle<Mesh>,
    pub lantern: Handle<Mesh>,
    pub piston_buttress: Handle<Mesh>,
    pub piston_core: Handle<Mesh>,
    pub bone_rib: Handle<Mesh>,
    pub crystal_floor: Handle<Mesh>,
    pub crystal_rim: Handle<Mesh>,
    pub louver_blade: Handle<Mesh>,
    pub truss_rod: Handle<Mesh>,
    pub damper_sphere: Handle<Mesh>,
    pub damper_ring: Handle<Mesh>,
    pub damper_tether: Handle<Mesh>,
    pub crown_halo: Handle<Mesh>,
    pub wind_ribbon: Handle<Mesh>,
    pub lightning_bolts: [Handle<Mesh>; 3],
    pub spark: Handle<Mesh>,
    pub debris_chunk: Handle<Mesh>,
    pub splash_puff: Handle<Mesh>,
}

pub fn build_meshes(meshes: &mut Assets<Mesh>) -> GaleboneMeshes {
    let unit = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    GaleboneMeshes {
        sky_dome: unit.clone(),
        ocean_disc: unit.clone(),
        sea_stacks: std::array::from_fn(|_| unit.clone()),
        foam_collar: unit.clone(),
        waterfall: unit.clone(),
        bridge_span: unit.clone(),
        lantern: unit.clone(),
        piston_buttress: unit.clone(),
        piston_core: unit.clone(),
        bone_rib: unit.clone(),
        crystal_floor: unit.clone(),
        crystal_rim: unit.clone(),
        louver_blade: unit.clone(),
        truss_rod: unit.clone(),
        damper_sphere: unit.clone(),
        damper_ring: unit.clone(),
        damper_tether: unit.clone(),
        crown_halo: unit.clone(),
        wind_ribbon: unit.clone(),
        lightning_bolts: std::array::from_fn(|_| unit.clone()),
        spark: unit.clone(),
        debris_chunk: unit.clone(),
        splash_puff: unit,
    }
}
