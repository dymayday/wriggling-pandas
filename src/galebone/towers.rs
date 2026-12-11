use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::app::Simulation;
use crate::game::Game;
use crate::galebone::blueprint::{MAX_RENDER_DAMPERS, MAX_RENDER_TRUSSES, MAX_TIERS, TIER_HEIGHT};
use crate::galebone::materials::{stress_bucket, truss_bucket, TowerMaterialPalette};
use crate::galebone::meshes::GaleboneMeshes;
use crate::galebone::storm::{
    sea_stack_pose, SeaStackPose, StormArena, StormState, tier_world_pose, TierWorldPose, Tower,
};

const HALO_RANKS: usize = 3;
const RIBS_PER_TIER: usize = 6;

#[derive(Resource, Default)]
struct TowerVisualPool {
    slots: Vec<TowerSlot>,
    halos: Vec<Entity>,
}

#[derive(Default)]
struct TowerSlot {
    pistons: Vec<Entity>,
    ribs: Vec<Entity>,
    floors: Vec<Entity>,
    rims: Vec<Entity>,
    louvers: Vec<Entity>,
    rods: Vec<Entity>,
    dampers: Vec<Entity>,
}

impl TowerSlot {
    fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.pistons
            .iter()
            .chain(self.ribs.iter())
            .chain(self.floors.iter())
            .chain(self.rims.iter())
            .chain(self.louvers.iter())
            .chain(self.rods.iter())
            .chain(self.dampers.iter())
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<TowerVisualPool>()
        .add_systems(Update, sync_towers.after(Simulation));
}

pub fn segment_transform(p0: Vec3, p1: Vec3, radius: f32) -> Transform {
    let delta = p1 - p0;
    let len = delta.length();
    if len < 1e-5 {
        return Transform::from_translation(p0).with_scale(Vec3::splat(radius.max(1e-4)));
    }
    let dir = delta / len;
    let rotation = if dir.dot(Vec3::Y) < -0.999_999 {
        Quat::from_axis_angle(Vec3::X, PI)
    } else {
        Quat::from_rotation_arc(Vec3::Y, dir)
    };
    Transform::from_translation(p0)
        .with_rotation(rotation)
        .with_scale(Vec3::new(radius, len, radius))
}

fn spawn_part(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    translucent: bool,
) -> Entity {
    let mut entity = commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::default(),
        Visibility::Hidden,
    ));
    if translucent {
        entity.insert(NotShadowCaster);
    }
    entity.id()
}

fn spawn_slot(
    commands: &mut Commands,
    meshes: &GaleboneMeshes,
    palette: &TowerMaterialPalette,
) -> TowerSlot {
    let mut slot = TowerSlot::default();
    for _ in 0..4 {
        slot.pistons.push(spawn_part(
            commands,
            meshes.piston_buttress.clone(),
            palette.piston_bone.clone(),
            false,
        ));
        slot.pistons.push(spawn_part(
            commands,
            meshes.piston_core.clone(),
            palette.piston_core.clone(),
            false,
        ));
    }
    for _ in 0..MAX_TIERS * RIBS_PER_TIER {
        slot.ribs.push(spawn_part(
            commands,
            meshes.bone_rib.clone(),
            palette.stress_ribs[0].clone(),
            false,
        ));
    }
    for _ in 0..MAX_TIERS {
        slot.floors.push(spawn_part(
            commands,
            meshes.crystal_floor.clone(),
            palette.stress_floors[0].clone(),
            true,
        ));
        slot.rims.push(spawn_part(
            commands,
            meshes.crystal_rim.clone(),
            palette.stress_rims[0].clone(),
            true,
        ));
    }
    for _ in 0..MAX_TIERS * 4 {
        slot.louvers.push(spawn_part(
            commands,
            meshes.louver_blade.clone(),
            palette.louver.clone(),
            true,
        ));
    }
    for _ in 0..MAX_RENDER_TRUSSES * 2 {
        slot.rods.push(spawn_part(
            commands,
            meshes.truss_rod.clone(),
            palette.truss_tiers[0].clone(),
            true,
        ));
    }
    for _ in 0..MAX_RENDER_DAMPERS {
        slot.dampers.push(spawn_part(
            commands,
            meshes.damper_sphere.clone(),
            palette.damper_gold.clone(),
            false,
        ));
        slot.dampers.push(spawn_part(
            commands,
            meshes.damper_ring.clone(),
            palette.damper_gold.clone(),
            false,
        ));
        slot.dampers.push(spawn_part(
            commands,
            meshes.damper_tether.clone(),
            palette.damper_tether.clone(),
            true,
        ));
    }
    slot
}

fn place(
    parts: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    entity: Entity,
    visible: bool,
    material: &Handle<StandardMaterial>,
    transform: Transform,
) {
    if let Ok((mut t, mut v, mut m)) = parts.get_mut(entity) {
        if !visible {
            if *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
            return;
        }
        if *t != transform {
            *t = transform;
        }
        if *v != Visibility::Visible {
            *v = Visibility::Visible;
        }
        if m.0 != *material {
            m.0 = material.clone();
        }
    }
}

fn hide_slot(
    parts: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    slot: &TowerSlot,
) {
    for entity in slot.entities() {
        if let Ok((_, mut v, _)) = parts.get_mut(*entity) {
            if *v != Visibility::Hidden {
                *v = Visibility::Hidden;
            }
        }
    }
}

fn crown_flare_factors(tier: usize, _intact: usize, total: usize) -> (f32, f32) {
    if total >= 3 {
        let tall_blend = ((total as f32 - 3.0) / 4.0).clamp(0.0, 1.0);
        let profile = |u: f32| -> f32 {
            let waist = -0.16 * (0.45 + 0.55 * tall_blend) * (PI * u).sin().max(0.0).powf(1.4);
            let bell_t = ((u - 0.55) / 0.45).clamp(0.0, 1.0);
            let trumpet = (0.20 + 0.22 * tall_blend) * bell_t * bell_t * (2.0 - bell_t);
            1.0 + waist + trumpet
        };
        (profile(tier as f32 / total as f32), profile((tier + 1) as f32 / total as f32))
    } else {
        (1.0, 1.0)
    }
}

fn update_tower(
    parts: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    slot: &TowerSlot,
    tower: &Tower,
    stack: SeaStackPose,
    storm: &StormState,
    palette: &TowerMaterialPalette,
    tick: u32,
) {
    let bp = &tower.blueprint;
    let tier_count = bp.tiers.len().min(MAX_TIERS);
    let intact = tower.intact_tiers.min(tier_count);
    let mut poses: [Option<TierWorldPose>; MAX_TIERS] = [None; MAX_TIERS];
    for k in 0..intact {
        let mut pose = tier_world_pose(stack, tower, k);
        let (bot_m, top_m) = crown_flare_factors(k, intact, tier_count);
        pose.radius_bottom *= bot_m;
        pose.radius_top *= top_m;
        poses[k] = Some(pose);
    }

    let base_len = bp
        .tiers
        .first()
        .map_or(TIER_HEIGHT, |s| s.visual_height)
        .max(2.4)
        * 0.95;
    let strut_scale = bp.base_radius * 0.46;
    for p in 0..4 {
        let angle = TAU * p as f32 / 4.0 + PI / 4.0;
        let (sin, cos) = angle.sin_cos();
        let dir = Vec3::new(cos, 0.0, sin);
        let spread = bp.base_radius * 0.86;
        let base = Vec3::new(
            stack.pos.x + dir.x * spread,
            stack.plinth_y,
            stack.pos.y + dir.z * spread,
        );
        place(
            parts,
            slot.pistons[p * 2],
            true,
            &palette.piston_bone,
            Transform {
                translation: base,
                rotation: Quat::from_rotation_y(-angle),
                scale: Vec3::new(strut_scale, base_len, strut_scale),
            },
        );
        let pulse = (tower.lean.dot(Vec2::new(cos, sin)) * 1.8 + bp.root_weights[p].abs())
            .clamp(0.15, 1.8);
        let core = base + dir * (strut_scale * 0.32);
        let core_scale = 0.85 + pulse * 0.50;
        place(
            parts,
            slot.pistons[p * 2 + 1],
            true,
            &palette.piston_core,
            Transform::from_translation(core)
                .with_scale(Vec3::new(core_scale, base_len * 0.82, core_scale)),
        );
    }

    for k in 0..MAX_TIERS {
        let bucket = stress_bucket(tower.tier_stress[k.min(MAX_TIERS - 1)]);
        for j in 0..RIBS_PER_TIER {
            let entity = slot.ribs[k * RIBS_PER_TIER + j];
            if let Some(pose) = poses[k] {
                let next_twist =
                    pose.twist_rad + bp.twist_per_tier * (bp.tiers[k].visual_height / TIER_HEIGHT);
                let a0 = TAU * j as f32 / RIBS_PER_TIER as f32 + pose.twist_rad;
                let a1 = TAU * j as f32 / RIBS_PER_TIER as f32 + next_twist;
                let p0 = pose.bottom_pos
                    + pose.tilt_quat * Vec3::new(a0.cos(), 0.0, a0.sin()) * pose.radius_bottom;
                let p1 =
                    pose.top_pos + pose.tilt_quat * Vec3::new(a1.cos(), 0.0, a1.sin()) * pose.radius_top;
                let rib_radius = ((0.74 + 0.20 * bp.wall_thickness)
                    * (pose.radius_bottom / 4.8).clamp(0.78, 1.30))
                    .min(1.28);
                let seg_dir = (p1 - p0).normalize_or(Vec3::Y);
                let pad = seg_dir * 0.34;
                place(
                    parts,
                    entity,
                    true,
                    &palette.stress_ribs[bucket],
                    segment_transform(p0 - pad, p1 + pad, rib_radius),
                );
            } else {
                place(
                    parts,
                    entity,
                    false,
                    &palette.stress_ribs[bucket],
                    Transform::default(),
                );
            }
        }
        if let Some(pose) = poses[k] {
            let next_twist =
                pose.twist_rad + bp.twist_per_tier * (bp.tiers[k].visual_height / TIER_HEIGHT);
            let rotation = pose.tilt_quat * Quat::from_rotation_y(next_twist);
            let xz = pose.radius_top * (if bp.tiers[k].height <= 0.0 { 0.78 } else { 0.96 });
            let transform = Transform {
                translation: pose.top_pos,
                rotation,
                scale: Vec3::new(xz, 1.0, xz),
            };
            place(
                parts,
                slot.floors[k],
                true,
                &palette.stress_floors[bucket],
                transform,
            );
            place(
                parts,
                slot.rims[k],
                true,
                &palette.stress_rims[bucket],
                transform,
            );
        } else {
            place(
                parts,
                slot.floors[k],
                false,
                &palette.stress_floors[bucket],
                Transform::default(),
            );
            place(
                parts,
                slot.rims[k],
                false,
                &palette.stress_rims[bucket],
                Transform::default(),
            );
        }
        for f in 0..4 {
            let entity = slot.louvers[k * 4 + f];
            if let Some(pose) = poses[k] {
                let angle = TAU * f as f32 / 4.0 + PI / 4.0 + pose.twist_rad;
                let (sin, cos) = angle.sin_cos();
                let mid = 0.5 * (pose.radius_bottom + pose.radius_top) * 0.96;
                let radial = pose.tilt_quat * Vec3::new(cos, 0.0, sin);
                let position = pose.center_pos + radial * mid;
                let rotation = pose.tilt_quat
                    * Quat::from_rotation_y(-angle + PI * 0.5)
                    * Quat::from_rotation_x(tower.feather * 1.15);
                place(
                    parts,
                    entity,
                    true,
                    &palette.louver,
                    Transform {
                        translation: position,
                        rotation,
                        scale: Vec3::new(mid * 0.54, mid * 0.24, mid * 0.24),
                    },
                );
            } else {
                place(
                    parts,
                    entity,
                    false,
                    &palette.louver,
                    Transform::default(),
                );
            }
        }
    }

    for t in 0..MAX_RENDER_TRUSSES {
        let rod_a = slot.rods[t * 2];
        let rod_b = slot.rods[t * 2 + 1];
        let mut placed = false;
        if let Some(truss) = bp
            .render_trusses
            .get(t)
            .filter(|truss| truss.upper_tier < intact)
        {
            let lo = truss.lower_tier.min(tier_count.saturating_sub(1));
            let up = truss.upper_tier.min(tier_count.saturating_sub(1));
            if let (Some(pose_lo), Some(pose_up)) = (poses[lo], poses[up]) {
                let face = (t % RIBS_PER_TIER) as f32;
                let next_face = ((t + 1) % RIBS_PER_TIER) as f32;
                let extra_twist = bp.twist_per_tier * (bp.tiers[up].visual_height / TIER_HEIGHT);
                let radius = 0.19 + 0.15 * truss.strength;
                let hi = up.min(MAX_TIERS - 1);
                let bay_stress = tower.tier_stress[lo.min(hi)..=hi]
                    .iter()
                    .copied()
                    .fold(0.0, f32::max);
                let material = &palette.truss_tiers[truss_bucket(truss.strength, bay_stress)];
                let a_lo_0 = TAU * face / RIBS_PER_TIER as f32 + pose_lo.twist_rad;
                let a_lo_1 = TAU * next_face / RIBS_PER_TIER as f32 + pose_lo.twist_rad;
                let a_up_0 = TAU * face / RIBS_PER_TIER as f32 + pose_up.twist_rad + extra_twist;
                let a_up_1 = TAU * next_face / RIBS_PER_TIER as f32 + pose_up.twist_rad + extra_twist;
                let p_lo_0 = pose_lo.bottom_pos
                    + pose_lo.tilt_quat * Vec3::new(a_lo_0.cos(), 0.0, a_lo_0.sin())
                        * pose_lo.radius_bottom;
                let p_lo_1 = pose_lo.bottom_pos
                    + pose_lo.tilt_quat * Vec3::new(a_lo_1.cos(), 0.0, a_lo_1.sin())
                        * pose_lo.radius_bottom;
                let p_up_0 = pose_up.top_pos
                    + pose_up.tilt_quat * Vec3::new(a_up_0.cos(), 0.0, a_up_0.sin())
                        * pose_up.radius_top;
                let p_up_1 = pose_up.top_pos
                    + pose_up.tilt_quat * Vec3::new(a_up_1.cos(), 0.0, a_up_1.sin())
                        * pose_up.radius_top;
                place(
                    parts,
                    rod_a,
                    true,
                    material,
                    segment_transform(p_lo_0, p_up_1, radius),
                );
                place(
                    parts,
                    rod_b,
                    true,
                    material,
                    segment_transform(p_lo_1, p_up_0, radius),
                );
                placed = true;
            }
        }
        if !placed {
            place(
                parts,
                rod_a,
                false,
                &palette.truss_tiers[0],
                Transform::default(),
            );
            place(
                parts,
                rod_b,
                false,
                &palette.truss_tiers[0],
                Transform::default(),
            );
        }
    }

    let w_perp = Vec3::new(-storm.wind_azimuth.sin(), 0.0, storm.wind_azimuth.cos());
    let render_len = MAX_RENDER_DAMPERS.min(bp.render_dampers.len());
    for d in 0..MAX_RENDER_DAMPERS {
        let sphere = slot.dampers[d * 3];
        let ring = slot.dampers[d * 3 + 1];
        let tether = slot.dampers[d * 3 + 2];
        let mut placed = false;
        if let Some(damper) = bp
            .render_dampers
            .get(d)
            .filter(|damper| damper.anchor_tier < intact)
        {
            let tier = damper.anchor_tier.min(tier_count.saturating_sub(1));
            if let Some(pose) = poses[tier] {
                let mut same_total = 0;
                let mut same_rank = 0;
                for (j, other) in bp.render_dampers[..render_len].iter().enumerate() {
                    if other.anchor_tier < intact
                        && other.anchor_tier.min(tier_count.saturating_sub(1)) == tier
                    {
                        same_total += 1;
                        if j < d {
                            same_rank += 1;
                        }
                    }
                }
                let anchor_pos = if same_total > 1 {
                    let frac = (same_rank as f32 + 1.0) / (same_total as f32 + 1.0);
                    pose.bottom_pos.lerp(pose.top_pos, frac)
                } else {
                    pose.center_pos
                };
                let pos = anchor_pos + w_perp * (tower.tmd_pos * pose.radius_bottom * 0.32);
                let sphere_scale = (pose.radius_bottom * (0.48 + 0.14 * damper.strength))
                    .clamp(1.6, 3.8)
                    * (1.0 / (1.0 + 0.22 * (same_total - 1) as f32));
                place(
                    parts,
                    sphere,
                    true,
                    &palette.damper_gold,
                    Transform::from_translation(pos).with_scale(Vec3::splat(sphere_scale)),
                );
                let ring_scale = sphere_scale * 0.86;
                let rotation = pose.tilt_quat
                    * Quat::from_rotation_y(tick as f32 * 0.09 + d as f32 * 0.7)
                    * Quat::from_rotation_z(0.42);
                place(
                    parts,
                    ring,
                    true,
                    &palette.damper_gold,
                    Transform {
                        translation: pos,
                        rotation,
                        scale: Vec3::splat(ring_scale),
                    },
                );
                let mut tether_transform = segment_transform(pose.top_pos, pos, 2.4);
                tether_transform.translation = (pose.top_pos + pos) * 0.5;
                place(parts, tether, true, &palette.damper_tether, tether_transform);
                placed = true;
            }
        }
        if !placed {
            place(
                parts,
                sphere,
                false,
                &palette.damper_gold,
                Transform::default(),
            );
            place(
                parts,
                ring,
                false,
                &palette.damper_gold,
                Transform::default(),
            );
            place(
                parts,
                tether,
                false,
                &palette.damper_tether,
                Transform::default(),
            );
        }
    }
}

fn update_halos(
    parts: &mut Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
    pool: &TowerVisualPool,
    game: &Game<StormArena>,
    palette: &TowerMaterialPalette,
) {
    let tops = game.top(0, HALO_RANKS);
    let tick = game.world.tick as f32;
    for (rank, halo) in pool.halos.iter().enumerate() {
        let mut transform = Transform::default();
        let mut visible = false;
        if let Some(&tower_idx) = tops.get(rank) {
            if let Some(tower) = game.world.towers.get(tower_idx) {
                let tier_count = tower.blueprint.tiers.len().min(MAX_TIERS);
                let intact = tower.intact_tiers.min(tier_count);
                if intact > 0 {
                    let stack = game
                        .world
                        .stacks
                        .get(tower_idx)
                        .copied()
                        .unwrap_or_else(|| sea_stack_pose(tower_idx));
                    let mut pose = tier_world_pose(stack, tower, intact - 1);
                    let (_, top_m) = crown_flare_factors(intact - 1, intact, tier_count);
                    pose.radius_top *= top_m;
                    transform = Transform {
                        translation: pose.top_pos + pose.tilt_quat * Vec3::Y * 0.72,
                        rotation: pose.tilt_quat
                            * Quat::from_rotation_y(tick * 0.018 + rank as f32),
                        scale: Vec3::new(pose.radius_top * 1.40, 1.95, pose.radius_top * 1.40),
                    };
                    visible = true;
                }
            }
        }
        place(parts, *halo, visible, &palette.crowns[rank], transform);
    }
}

fn sync_towers(
    mut commands: Commands,
    mut pool: ResMut<TowerVisualPool>,
    meshes: Res<GaleboneMeshes>,
    palette: Res<TowerMaterialPalette>,
    game: Res<Game<StormArena>>,
    mut parts: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if pool.halos.is_empty() {
        for rank in 0..HALO_RANKS {
            pool.halos.push(spawn_part(
                &mut commands,
                meshes.crown_halo.clone(),
                palette.crowns[rank].clone(),
                true,
            ));
        }
    }
    let want = game.world.towers.len();
    while pool.slots.len() < want {
        pool.slots.push(spawn_slot(&mut commands, &meshes, &palette));
    }
    let tick = game.world.tick;
    for (i, slot) in pool.slots.iter().enumerate() {
        if i >= want {
            hide_slot(&mut parts, slot);
            continue;
        }
        let tower = &game.world.towers[i];
        let stack = game
            .world
            .stacks
            .get(i)
            .copied()
            .unwrap_or_else(|| sea_stack_pose(i));
        update_tower(
            &mut parts,
            slot,
            tower,
            stack,
            &game.world.storm,
            &palette,
            tick,
        );
    }
    update_halos(&mut parts, &pool, &game, &palette);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galebone::blueprint::{CONTROL_COUNT, SENSE_COUNT, TrussSpec};
    use fluffy_penguin::genetic_algorithm::Population;

    fn tower_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<GaleboneMeshes>();
        app.init_resource::<TowerMaterialPalette>();
        app.init_resource::<TowerVisualPool>();
        app.insert_resource(Game::<StormArena>::new(7));
        app.add_systems(Update, sync_towers);
        app
    }

    #[test]
    fn segment_transform_aims_and_falls_back() {
        let up = segment_transform(Vec3::ZERO, Vec3::Y * 5.0, 0.3);
        assert_eq!(up.translation, Vec3::ZERO);
        assert_eq!(up.scale, Vec3::new(0.3, 5.0, 0.3));
        assert!((up.rotation * Vec3::Y - Vec3::Y).length() < 1e-5);
        assert!((up.rotation * Vec3::X - Vec3::X).length() < 1e-5);

        let slanted = segment_transform(Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 6.0, 3.0), 0.2);
        assert_eq!(slanted.translation, Vec3::new(1.0, 2.0, 3.0));
        assert!((slanted.scale.y - 5.0).abs() < 1e-5);
        assert!((slanted.scale.x - 0.2).abs() < 1e-5);
        let aimed = slanted.rotation * Vec3::Y;
        assert!((aimed - Vec3::new(0.6, 0.8, 0.0)).length() < 1e-5);

        let down = segment_transform(Vec3::Y * 4.0, Vec3::ZERO, 0.25);
        assert_eq!(down.translation, Vec3::Y * 4.0);
        assert!((down.scale.y - 4.0).abs() < 1e-5);
        assert!((down.rotation * Vec3::Y - Vec3::NEG_Y).length() < 1e-5);

        let degenerate = segment_transform(Vec3::new(2.0, 3.0, 1.0), Vec3::new(2.0, 3.0, 1.0), 0.4);
        assert_eq!(degenerate.translation, Vec3::new(2.0, 3.0, 1.0));
        assert!(degenerate.scale.x.is_finite() && degenerate.scale.x > 0.0);
        assert!(degenerate.scale.y.is_finite() && degenerate.scale.y > 0.0);
        assert!(degenerate.scale.z.is_finite() && degenerate.scale.z > 0.0);
        assert!(degenerate.rotation.x.is_finite());
        assert!(degenerate.rotation.w.is_finite());
    }

    #[test]
    fn pool_resizes_with_the_arena() {
        let mut app = tower_app();
        app.update();
        app.update();
        {
            let pool = app.world().resource::<TowerVisualPool>();
            assert_eq!(pool.slots.len(), 24);
            assert_eq!(pool.halos.len(), 3);
            assert_eq!(pool.slots[0].entities().count(), 236);
            let vis = |e: Entity| *app.world().get::<Visibility>(e).unwrap();
            let intact = app
                .world()
                .resource::<Game<StormArena>>()
                .world
                .towers[0]
                .intact_tiers
                .min(MAX_TIERS);
            assert!(pool.slots[0]
                .pistons
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[0].ribs[..intact * RIBS_PER_TIER]
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[0].ribs[intact * RIBS_PER_TIER..]
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
            assert!(pool.slots[0].floors[..intact]
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[0].floors[intact..]
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
            assert!(pool.slots[0].louvers[..intact * 4]
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[0].louvers[intact * 4..]
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
            assert!(pool.slots[0]
                .rods
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
            assert!(pool.slots[0]
                .dampers
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
            assert!(pool
                .halos
                .iter()
                .all(|e| vis(*e) == Visibility::Hidden));
        }

        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.towers.truncate(6);
            game.world.stacks.truncate(6);
            for population in &mut game.populations {
                *population = Population::new(6, SENSE_COUNT, CONTROL_COUNT);
            }
        }
        app.update();
        {
            let pool = app.world().resource::<TowerVisualPool>();
            assert_eq!(pool.slots.len(), 24);
            let vis = |e: Entity| *app.world().get::<Visibility>(e).unwrap();
            assert!(pool.slots[5]
                .pistons
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[6..]
                .iter()
                .all(|slot| slot.entities().all(|e| vis(*e) == Visibility::Hidden)));
        }

        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            let extra: Vec<Tower> = (0..6).map(|i| game.world.towers[i].clone()).collect();
            game.world.towers.extend(extra);
            game.world.stacks.extend((6..12).map(sea_stack_pose));
            for population in &mut game.populations {
                *population = Population::new(12, SENSE_COUNT, CONTROL_COUNT);
            }
        }
        app.update();
        {
            let pool = app.world().resource::<TowerVisualPool>();
            let vis = |e: Entity| *app.world().get::<Visibility>(e).unwrap();
            assert!(pool.slots[6]
                .pistons
                .iter()
                .all(|e| vis(*e) == Visibility::Visible));
            assert!(pool.slots[12..]
                .iter()
                .all(|slot| slot.entities().all(|e| vis(*e) == Visibility::Hidden)));
        }
    }

    #[test]
    fn truss_rods_cross_the_face_diagonally() {
        let mut app = tower_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            let tower = &mut game.world.towers[0];
            tower.lean = Vec2::ZERO;
            tower.sway = Vec2::ZERO;
            tower.blueprint.twist_per_tier = 0.0;
            for tier in &mut tower.blueprint.tiers {
                tier.radius = 4.8;
            }
            tower.blueprint.render_trusses.clear();
            tower.blueprint.render_trusses.push(TrussSpec {
                lower_tier: 0,
                upper_tier: 0,
                strength: 0.5,
                weight: 1.0,
            });
        }
        app.update();
        {
            let pool = app.world().resource::<TowerVisualPool>();
            let endpoints = |entity: Entity| {
                let t = *app.world().get::<Transform>(entity).unwrap();
                let start = t.translation;
                (start, start + t.rotation * (Vec3::Y * t.scale.y))
            };
            assert_eq!(
                *app.world().get::<Visibility>(pool.slots[0].rods[0]).unwrap(),
                Visibility::Visible
            );
            let (a0, a1) = endpoints(pool.slots[0].rods[0]);
            let (b0, b1) = endpoints(pool.slots[0].rods[1]);
            let w_bot = a0.distance(b0);
            let w_top = a1.distance(b1);
            let t = w_bot / (w_bot + w_top);
            assert!(
                a0.lerp(a1, t).distance(b0.lerp(b1, t)) < 1e-2,
                "the two rods must cross at the trapezoid diagonal intersection"
            );
            assert!(t > 0.2 && t < 0.8);
            let dir_a = (a1 - a0).normalize();
            let dir_b = (b1 - b0).normalize();
            assert!(
                dir_a.dot(dir_b) < 0.6,
                "the rods must cross, not run parallel"
            );
            assert!(dir_a.distance(dir_b) > 0.5);
        }
    }

    #[test]
    fn crown_halo_seats_on_the_tilted_spire() {
        let mut app = tower_app();
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Game<StormArena>>();
            game.world.towers[0].banked_energy = 120.0;
            game.world.towers[0].shear_penalty = 0.0;
        }
        app.update();
        {
            let game = app.world().resource::<Game<StormArena>>();
            let tower = &game.world.towers[0];
            let stack = game
                .world
                .stacks
                .get(0)
                .copied()
                .unwrap_or_else(|| sea_stack_pose(0));
            let tier_count = tower.blueprint.tiers.len().min(MAX_TIERS);
            let intact = tower.intact_tiers.min(tier_count);
            let pose = tier_world_pose(stack, tower, intact - 1);
            let (_, top_m) = crown_flare_factors(intact - 1, intact, tier_count);
            let seat_radius = pose.radius_top * top_m;
            let tops = game.top(0, HALO_RANKS);
            let rank = tops
                .iter()
                .position(|&i| i == 0)
                .expect("a scoring tower must hold a crown halo rank");
            let pool = app.world().resource::<TowerVisualPool>();
            let halo = pool.halos[rank];
            assert_eq!(
                *app.world().get::<Visibility>(halo).unwrap(),
                Visibility::Visible
            );
            let t = *app.world().get::<Transform>(halo).unwrap();
            let expected_rotation =
                pose.tilt_quat * Quat::from_rotation_y(game.world.tick as f32 * 0.018 + rank as f32);
            assert!((t.rotation * Vec3::Y - pose.tilt_quat * Vec3::Y).length() < 1e-5);
            assert!((t.rotation - expected_rotation).length() < 1e-5);
            assert!(
                (t.translation - (pose.top_pos + pose.tilt_quat * Vec3::Y * 0.72)).length() < 1e-5
            );
            assert!(
                (t.scale - Vec3::new(seat_radius * 1.40, 1.95, seat_radius * 1.40)).length()
                    < 1e-5
            );
        }
    }

    #[test]
    fn spire_profile_is_continuous_and_fracture_invariant() {
        assert_eq!(crown_flare_factors(0, 3, 3).0, 1.0);
        assert_eq!(crown_flare_factors(0, 7, 7).0, 1.0);
        assert_eq!(crown_flare_factors(1, 2, 2), (1.0, 1.0));
        assert_eq!(crown_flare_factors(2, 4, 5), crown_flare_factors(2, 5, 5));
        assert_eq!(crown_flare_factors(3, 4, 7), crown_flare_factors(3, 7, 7));
        let (_, three_top) = crown_flare_factors(2, 3, 3);
        assert!((three_top - 1.20).abs() < 1e-4);
        let (_, tall_top) = crown_flare_factors(6, 7, 7);
        assert!((tall_top - 1.42).abs() < 1e-4);
        let (waist_lo, waist_hi) = crown_flare_factors(3, 7, 7);
        assert!(waist_lo > 0.83 && waist_lo < 0.86);
        assert!(waist_hi > 0.83 && waist_hi < 0.86);
        for total in [3usize, 5, 7] {
            let (_, mut prev_top) = crown_flare_factors(0, total, total);
            for tier in 1..total {
                let (bot_m, top_m) = crown_flare_factors(tier, total, total);
                assert!((bot_m - prev_top).abs() < 1e-6);
                prev_top = top_m;
            }
        }
    }
}
