use std::f32::consts::PI;

use bevy::math::{Vec3, ops};
use fluffy_penguin::cge::{Allele, Network};

pub const SENSE_COUNT: usize = 12;
pub const CONTROL_COUNT: usize = 4;
pub const DISH_COUNT: usize = 4;
pub const BASE_GENES: usize = CONTROL_COUNT * (1 + SENSE_COUNT);

pub const CORE_RADIUS: f32 = 3.0;
pub const OUTPUT_RADIUS: f32 = 1.9;
pub const HIDDEN_RADIUS: f32 = 2.2;
pub const SHELL_RADIUS: f32 = 6.6;
pub const DISH_BASE_RADIUS: f32 = 1.3;
pub const DISH_RADIUS_PER_INPUT: f32 = 0.055;
pub const DISH_INPUT_CAP: usize = 20;
pub const MAX_HIDDEN_PODS: usize = 16;
pub const MAX_SYNAPSE_EDGES: usize = 36;
pub const MAX_GYROS: usize = 10;

pub const JUMPER_WEIGHT_FLOOR: f32 = 0.05;
pub const JUMPER_WEIGHT_SPAN: f32 = 0.45;
pub const FORWARD_BACKUP_PER_STRENGTH: f32 = 0.18;
pub const MAX_FORWARD_BACKUP: f32 = 0.50;
pub const ECHO_BASE_DECAY: f32 = 0.80;
pub const ECHO_DECAY_PER_STRENGTH: f32 = 0.04;
pub const MAX_ECHO_STRENGTH: f32 = 3.5;

pub const MASS_PER_GENE: f32 = 0.012;
pub const MASS_PER_HIDDEN_POD: f32 = 0.04;
pub const MIN_MASS: f32 = 0.65;
pub const MAX_MASS: f32 = 2.3;

pub const MUZZLE_LOCAL: Vec3 = Vec3::new(0.0, 0.0, -14.5);

pub const DISH_POSITIONS: [Vec3; DISH_COUNT] = [
    Vec3::new(-3.8, 3.6, -11.5),
    Vec3::new(3.8, 3.6, -11.5),
    Vec3::new(-3.8, -3.6, -11.5),
    Vec3::new(3.8, -3.6, -11.5),
];

pub const OUTPUT_POSITIONS: [Vec3; CONTROL_COUNT] = [
    Vec3::new(-5.2, 0.0, 10.8),
    Vec3::new(0.0, 5.4, 10.6),
    Vec3::new(0.0, 0.0, 12.2),
    Vec3::new(0.0, -5.2, 10.8),
];

const SHELL_RINGS_DEG: [(f32, [f32; 4]); 4] = [
    (14.0, [0.0, 90.0, 180.0, 270.0]),
    (-14.0, [45.0, 135.0, 225.0, 315.0]),
    (51.0, [45.0, 135.0, 225.0, 315.0]),
    (-51.0, [0.0, 90.0, 180.0, 270.0]),
];

pub fn vec_len(v: Vec3) -> f32 {
    ops::sqrt(v.length_squared())
}

pub fn unit_or_zero(v: Vec3) -> Vec3 {
    let length = vec_len(v);
    if length > 1e-6 {
        v / length
    } else {
        Vec3::ZERO
    }
}

pub fn dish_for_sense(label: usize) -> Option<usize> {
    match label {
        0..=2 => Some(0),
        3..=5 => Some(1),
        6..=8 => Some(2),
        9..=10 => Some(3),
        _ => None,
    }
}

pub fn dish_radius(input_count: usize) -> f32 {
    if input_count == 0 {
        0.0
    } else {
        DISH_BASE_RADIUS + DISH_RADIUS_PER_INPUT * input_count.min(DISH_INPUT_CAP) as f32
    }
}

pub fn hidden_slot_position(slot: usize) -> Vec3 {
    let ring = slot / 4;
    let index = slot % 4;
    let (lat_deg, azimuths) = SHELL_RINGS_DEG[ring];
    let (sin_lat, cos_lat) = ops::sin_cos(lat_deg * PI / 180.0);
    let (sin_az, cos_az) = ops::sin_cos(azimuths[index] * PI / 180.0);
    Vec3::new(
        SHELL_RADIUS * cos_lat * cos_az,
        SHELL_RADIUS * sin_lat,
        SHELL_RADIUS * cos_lat * sin_az,
    )
}

pub fn jumper_effectiveness(weight: f32) -> f32 {
    ((weight.abs() - JUMPER_WEIGHT_FLOOR) / JUMPER_WEIGHT_SPAN).clamp(0.0, 1.0)
}

pub fn hidden_shock_ticks(weight: f32) -> u32 {
    5 + (weight.abs().min(2.0) * 4.0) as u32
}

/// Which shootable physical pod anchors a jumper's source neuron.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourcePod {
    Output(usize),
    Hidden(usize),
}

impl SourcePod {
    pub fn is_alive(self, output_alive: &[bool; CONTROL_COUNT], hidden_alive: &[bool]) -> bool {
        match self {
            SourcePod::Output(slot) => output_alive.get(slot).copied().unwrap_or(false),
            SourcePod::Hidden(slot) => hidden_alive.get(slot).copied().unwrap_or(false),
        }
    }
}

/// Visual endpoint for schematic synaptic struts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endpoint {
    Dish(usize),
    Output(usize),
    Hidden(usize),
    Spine,
}

impl Endpoint {
    pub fn is_alive(
        self,
        dish_alive: &[bool; DISH_COUNT],
        output_alive: &[bool; CONTROL_COUNT],
        hidden_alive: &[bool],
    ) -> bool {
        match self {
            Endpoint::Dish(slot) => dish_alive[slot],
            Endpoint::Output(slot) => output_alive[slot],
            Endpoint::Hidden(slot) => hidden_alive.get(slot).copied().unwrap_or(false),
            Endpoint::Spine => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HiddenPod {
    pub neuron_id: usize,
    pub local_pos: Vec3,
    pub radius: f32,
    pub shock_ticks: u32,
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JumperLink {
    pub source: SourcePod,
    pub strength: f32,
    pub weight: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SynapseStrut {
    pub from: Endpoint,
    pub to: Endpoint,
    pub weight: f32,
    pub is_forward_jumper: bool,
}

/// Structural identity of a hull, independent of synaptic weights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralKey {
    pub gene_count: usize,
    pub dish_inputs: [usize; DISH_COUNT],
    pub hidden_ids: Vec<usize>,
    pub forward_sources: Vec<SourcePod>,
    pub recurrent_sources: Vec<SourcePod>,
}

/// Physical 3D ship hull constructed from a network's public CGE genome.
#[derive(Debug, Clone, PartialEq)]
pub struct BrainHull {
    pub gene_count: usize,
    pub mass: f32,
    pub turn_scale: f32,
    pub accel_scale: f32,
    pub bounding_radius: f32,
    pub dish_inputs: [usize; DISH_COUNT],
    pub dish_radii: [f32; DISH_COUNT],
    pub output_weights: [f32; CONTROL_COUNT],
    pub hidden_pods: Vec<HiddenPod>,
    pub forward_links: Vec<JumperLink>,
    pub recurrent_links: Vec<JumperLink>,
    pub synapses: Vec<SynapseStrut>,
    pub gyros: Vec<JumperLink>,
}

impl BrainHull {
    pub fn baseline() -> Self {
        Self::build(
            BASE_GENES,
            [12, 12, 12, 8],
            [0.5; DISH_COUNT],
            [1.0; CONTROL_COUNT],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    pub fn from_network(network: &Network<f32>) -> Self {
        let genome = network.genome();
        let mut dish_inputs = [0_usize; DISH_COUNT];
        let mut dish_weight_peak = [0.0_f32; DISH_COUNT];
        let mut output_weights = [0.0_f32; CONTROL_COUNT];
        let mut hidden_raw: Vec<(usize, f32)> = Vec::new();
        let mut forward_raw: Vec<(usize, f32)> = Vec::new();
        let mut recurrent_raw: Vec<(usize, f32)> = Vec::new();

        for node in genome {
            let weight = if node.weight().is_finite() {
                node.weight()
            } else {
                0.0
            };
            match node.allele() {
                Allele::Neuron { id } => {
                    if id < CONTROL_COUNT {
                        output_weights[id] = weight;
                    } else if hidden_raw.len() < MAX_HIDDEN_PODS
                        && !hidden_raw.iter().any(|&(seen, _)| seen == id)
                    {
                        hidden_raw.push((id, weight));
                    }
                }
                Allele::Input { label } => {
                    if let Some(dish) = dish_for_sense(label) {
                        dish_inputs[dish] += 1;
                        if weight.abs() > dish_weight_peak[dish].abs() {
                            dish_weight_peak[dish] = weight;
                        }
                    }
                }
                Allele::JumpForward { source_id } => forward_raw.push((source_id, weight)),
                Allele::JumpRecurrent { source_id } => recurrent_raw.push((source_id, weight)),
                Allele::Bias => {}
                _ => {}
            }
        }

        let map_source = |source_id: usize| -> Option<SourcePod> {
            if source_id < CONTROL_COUNT {
                Some(SourcePod::Output(source_id))
            } else {
                hidden_raw
                    .iter()
                    .position(|&(id, _)| id == source_id)
                    .map(SourcePod::Hidden)
            }
        };

        let hidden_pods: Vec<HiddenPod> = hidden_raw
            .iter()
            .enumerate()
            .map(|(slot, &(neuron_id, weight))| HiddenPod {
                neuron_id,
                local_pos: hidden_slot_position(slot),
                radius: HIDDEN_RADIUS,
                shock_ticks: hidden_shock_ticks(weight),
                weight,
            })
            .collect();

        let forward_links: Vec<JumperLink> = forward_raw
            .into_iter()
            .filter_map(|(source_id, weight)| {
                Some(JumperLink {
                    source: map_source(source_id)?,
                    strength: jumper_effectiveness(weight),
                    weight,
                })
            })
            .collect();

        let recurrent_links: Vec<JumperLink> = recurrent_raw
            .into_iter()
            .filter_map(|(source_id, weight)| {
                Some(JumperLink {
                    source: map_source(source_id)?,
                    strength: jumper_effectiveness(weight),
                    weight,
                })
            })
            .collect();

        Self::build(
            genome.len(),
            dish_inputs,
            dish_weight_peak,
            output_weights,
            hidden_pods,
            forward_links,
            recurrent_links,
        )
    }

    #[cfg(test)]
    pub fn synthetic(
        gene_count: usize,
        dish_inputs: [usize; DISH_COUNT],
        hidden_weights: &[f32],
        forward_links: Vec<JumperLink>,
        recurrent_links: Vec<JumperLink>,
    ) -> Self {
        let hidden_pods = hidden_weights
            .iter()
            .take(MAX_HIDDEN_PODS)
            .enumerate()
            .map(|(slot, &weight)| HiddenPod {
                neuron_id: CONTROL_COUNT + slot,
                local_pos: hidden_slot_position(slot),
                radius: HIDDEN_RADIUS,
                shock_ticks: hidden_shock_ticks(weight),
                weight,
            })
            .collect();
        Self::build(
            gene_count,
            dish_inputs,
            [0.5; DISH_COUNT],
            [1.0; CONTROL_COUNT],
            hidden_pods,
            forward_links,
            recurrent_links,
        )
    }

    fn build(
        gene_count: usize,
        dish_inputs: [usize; DISH_COUNT],
        dish_weight_peak: [f32; DISH_COUNT],
        output_weights: [f32; CONTROL_COUNT],
        hidden_pods: Vec<HiddenPod>,
        forward_links: Vec<JumperLink>,
        recurrent_links: Vec<JumperLink>,
    ) -> Self {
        let dish_radii = dish_inputs.map(dish_radius);
        let mass = (1.0
            + MASS_PER_GENE * (gene_count as f32 - BASE_GENES as f32)
            + MASS_PER_HIDDEN_POD * hidden_pods.len() as f32)
            .clamp(MIN_MASS, MAX_MASS);
        let turn_scale = ops::powf(mass, -0.5);
        let accel_scale = ops::powf(mass, -0.6);

        let mut bounding_radius = CORE_RADIUS;
        for (slot, &r) in dish_radii.iter().enumerate() {
            if r > 0.0 {
                bounding_radius = bounding_radius.max(vec_len(DISH_POSITIONS[slot]) + r);
            }
        }
        for &pos in &OUTPUT_POSITIONS {
            bounding_radius = bounding_radius.max(vec_len(pos) + OUTPUT_RADIUS);
        }
        for pod in &hidden_pods {
            bounding_radius = bounding_radius.max(vec_len(pod.local_pos) + pod.radius);
        }

        let mut synapses = Vec::new();
        for link in &forward_links {
            let from = match link.source {
                SourcePod::Output(slot) => Endpoint::Output(slot),
                SourcePod::Hidden(slot) => Endpoint::Hidden(slot),
            };
            synapses.push(SynapseStrut {
                from,
                to: Endpoint::Spine,
                weight: link.weight,
                is_forward_jumper: true,
            });
        }
        for (slot, &count) in dish_inputs.iter().enumerate() {
            if count > 0 {
                synapses.push(SynapseStrut {
                    from: Endpoint::Dish(slot),
                    to: Endpoint::Spine,
                    weight: dish_weight_peak[slot],
                    is_forward_jumper: false,
                });
            }
        }
        for (slot, &weight) in output_weights.iter().enumerate() {
            synapses.push(SynapseStrut {
                from: Endpoint::Spine,
                to: Endpoint::Output(slot),
                weight,
                is_forward_jumper: false,
            });
        }
        for (slot, pod) in hidden_pods.iter().enumerate() {
            synapses.push(SynapseStrut {
                from: Endpoint::Hidden(slot),
                to: Endpoint::Spine,
                weight: pod.weight,
                is_forward_jumper: false,
            });
            synapses.push(SynapseStrut {
                from: Endpoint::Hidden(slot),
                to: Endpoint::Output(slot % CONTROL_COUNT),
                weight: pod.weight,
                is_forward_jumper: false,
            });
        }
        synapses.truncate(MAX_SYNAPSE_EDGES);

        let mut gyros = recurrent_links.clone();
        gyros.truncate(MAX_GYROS);

        Self {
            gene_count,
            mass,
            turn_scale,
            accel_scale,
            bounding_radius,
            dish_inputs,
            dish_radii,
            output_weights,
            hidden_pods,
            forward_links,
            recurrent_links,
            synapses,
            gyros,
        }
    }

    pub fn structural_key(&self) -> StructuralKey {
        StructuralKey {
            gene_count: self.gene_count,
            dish_inputs: self.dish_inputs,
            hidden_ids: self.hidden_pods.iter().map(|p| p.neuron_id).collect(),
            forward_sources: self.forward_links.iter().map(|l| l.source).collect(),
            recurrent_sources: self.recurrent_links.iter().map(|l| l.source).collect(),
        }
    }

    pub fn dish_mounted(&self, dish: usize) -> bool {
        self.dish_inputs[dish] > 0
    }

    pub fn endpoint_pos(&self, endpoint: Endpoint) -> Vec3 {
        match endpoint {
            Endpoint::Dish(slot) => DISH_POSITIONS[slot],
            Endpoint::Output(slot) => OUTPUT_POSITIONS[slot],
            Endpoint::Hidden(slot) => self
                .hidden_pods
                .get(slot)
                .map_or(Vec3::ZERO, |p| p.local_pos),
            Endpoint::Spine => Vec3::ZERO,
        }
    }

    pub fn source_pos(&self, source: SourcePod) -> Vec3 {
        match source {
            SourcePod::Output(slot) => OUTPUT_POSITIONS[slot],
            SourcePod::Hidden(slot) => self
                .hidden_pods
                .get(slot)
                .map_or(Vec3::ZERO, |p| p.local_pos),
        }
    }

    pub fn active_forward_backup(
        &self,
        output_alive: &[bool; CONTROL_COUNT],
        hidden_alive: &[bool],
    ) -> f32 {
        let strength: f32 = self
            .forward_links
            .iter()
            .filter(|link| link.source.is_alive(output_alive, hidden_alive))
            .map(|link| link.strength)
            .sum();
        (strength * FORWARD_BACKUP_PER_STRENGTH).min(MAX_FORWARD_BACKUP)
    }

    pub fn active_echo_decay(
        &self,
        output_alive: &[bool; CONTROL_COUNT],
        hidden_alive: &[bool],
    ) -> Option<f32> {
        let strength: f32 = self
            .recurrent_links
            .iter()
            .filter(|link| link.source.is_alive(output_alive, hidden_alive))
            .map(|link| link.strength)
            .sum();
        (strength > 0.0)
            .then(|| ECHO_BASE_DECAY + ECHO_DECAY_PER_STRENGTH * strength.min(MAX_ECHO_STRENGTH))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluffy_penguin::genetic_algorithm::Population;

    fn ray_sphere_hit(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
        let oc = origin - center;
        let b = oc.dot(dir);
        let c = oc.length_squared() - radius * radius;
        let disc = b * b - c;
        if disc < 0.0 {
            return None;
        }
        let t = -b - ops::sqrt(disc);
        (t >= 0.0).then_some(t)
    }

    #[test]
    fn baseline_matches_fresh_engine_network() {
        let net = Network::new(SENSE_COUNT, CONTROL_COUNT);
        let from_net = BrainHull::from_network(&net);
        let baseline = BrainHull::baseline();
        assert_eq!(from_net.structural_key(), baseline.structural_key());
        assert_eq!(from_net.gene_count, BASE_GENES);
        assert_eq!(from_net.dish_inputs, [12, 12, 12, 8]);
        assert!((from_net.dish_radii[0] - 1.96).abs() < 1e-5);
        assert!((from_net.dish_radii[3] - 1.74).abs() < 1e-5);
        assert_eq!(from_net.hidden_pods.len(), 0);
        assert!((from_net.mass - 1.0).abs() < 1e-6);
    }

    #[test]
    fn all_twenty_five_pod_spheres_keep_minimum_clearance() {
        let hull = BrainHull::synthetic(
            BASE_GENES + 40,
            [DISH_INPUT_CAP; DISH_COUNT],
            &[1.0; MAX_HIDDEN_PODS],
            Vec::new(),
            Vec::new(),
        );
        let mut spheres: Vec<(&str, Vec3, f32)> = vec![("spine", Vec3::ZERO, CORE_RADIUS)];
        for slot in 0..DISH_COUNT {
            spheres.push(("dish", DISH_POSITIONS[slot], hull.dish_radii[slot]));
        }
        for &pos in &OUTPUT_POSITIONS {
            spheres.push(("output", pos, OUTPUT_RADIUS));
        }
        for pod in &hull.hidden_pods {
            spheres.push(("hidden", pod.local_pos, pod.radius));
        }
        assert_eq!(spheres.len(), 25);
        let mut min_gap = f32::MAX;
        for i in 0..spheres.len() {
            for j in i + 1..spheres.len() {
                let gap = vec_len(spheres[i].1 - spheres[j].1) - (spheres[i].2 + spheres[j].2);
                min_gap = min_gap.min(gap);
                assert!(
                    gap >= 1.35,
                    "pair ({}, {}) gap {gap:.4} < 1.35",
                    spheres[i].0,
                    spheres[j].0
                );
            }
        }
        assert!((1.35..1.37).contains(&min_gap), "min_gap={min_gap}");
        assert!(
            (hull.bounding_radius - 15.035).abs() < 0.02,
            "bounding_radius={}",
            hull.bounding_radius
        );
        for slot in 0..DISH_COUNT {
            let muzzle_gap = vec_len(MUZZLE_LOCAL - DISH_POSITIONS[slot]) - hull.dish_radii[slot];
            assert!(muzzle_gap > 3.5, "dish {slot} muzzle gap {muzzle_gap}");
        }
        for pod in &hull.hidden_pods {
            let muzzle_gap = vec_len(MUZZLE_LOCAL - pod.local_pos) - pod.radius;
            assert!(muzzle_gap > 5.5, "hidden pod muzzle gap {muzzle_gap}");
        }
    }

    #[test]
    fn fibonacci_ray_occlusion_matches_design_series_and_aft_counterexample() {
        let bolt_r = 1.6_f32;
        let golden = PI * (3.0 - ops::sqrt(5.0));
        let count_shielded = |dish_inputs: [usize; DISH_COUNT], hidden_count: usize| -> usize {
            let hull = BrainHull::synthetic(
                BASE_GENES,
                dish_inputs,
                &vec![1.0; hidden_count],
                Vec::new(),
                Vec::new(),
            );
            let mut shielded = 0;
            for i in 0..64 {
                let y = 1.0 - 2.0 * (i as f32 + 0.5) / 64.0;
                let r = ops::sqrt(1.0 - y * y);
                let (s, c) = ops::sin_cos(golden * i as f32);
                let dir = Vec3::new(c * r, y, s * r);
                let origin = dir * 100.0;
                let ray_dir = -dir;
                let mut best: Option<(f32, bool)> =
                    ray_sphere_hit(origin, ray_dir, Vec3::ZERO, CORE_RADIUS + bolt_r)
                        .map(|t| (t, false));
                for slot in 0..DISH_COUNT {
                    if hull.dish_mounted(slot)
                        && let Some(t) = ray_sphere_hit(
                            origin,
                            ray_dir,
                            DISH_POSITIONS[slot],
                            hull.dish_radii[slot] + bolt_r,
                        )
                        && best.is_none_or(|(bt, _)| t < bt)
                    {
                        best = Some((t, false));
                    }
                }
                for &pos in &OUTPUT_POSITIONS {
                    if let Some(t) = ray_sphere_hit(origin, ray_dir, pos, OUTPUT_RADIUS + bolt_r)
                        && best.is_none_or(|(bt, _)| t < bt)
                    {
                        best = Some((t, false));
                    }
                }
                for pod in &hull.hidden_pods {
                    if let Some(t) =
                        ray_sphere_hit(origin, ray_dir, pod.local_pos, pod.radius + bolt_r)
                        && best.is_none_or(|(bt, _)| t < bt)
                    {
                        best = Some((t, true));
                    }
                }
                if best.is_some_and(|(_, is_hidden)| is_hidden) {
                    shielded += 1;
                }
            }
            shielded
        };

        assert_eq!(
            [0, 4, 8, 16].map(|k| count_shielded([DISH_INPUT_CAP; DISH_COUNT], k)),
            [0, 14, 27, 53]
        );
        assert_eq!(
            [0, 4, 8, 16].map(|k| count_shielded([12, 12, 12, 8], k)),
            [0, 15, 28, 55]
        );

        let full = BrainHull::synthetic(
            BASE_GENES,
            [DISH_INPUT_CAP; DISH_COUNT],
            &[1.0; MAX_HIDDEN_PODS],
            Vec::new(),
            Vec::new(),
        );
        let origin = Vec3::new(0.0, 0.0, 100.0);
        let ray_dir = Vec3::new(0.0, 0.0, -1.0);
        let thrust_t =
            ray_sphere_hit(origin, ray_dir, OUTPUT_POSITIONS[2], OUTPUT_RADIUS + bolt_r).unwrap();
        for pod in &full.hidden_pods {
            if let Some(t) = ray_sphere_hit(origin, ray_dir, pod.local_pos, pod.radius + bolt_r) {
                assert!(
                    thrust_t < t,
                    "dead-astern shot must hit Output Core 2 first"
                );
            }
        }
    }

    #[test]
    fn zero_weight_jumpers_give_no_perks_and_hidden_pods_pay_mass() {
        let zero_jumper = BrainHull::synthetic(
            BASE_GENES + 4,
            [12, 12, 12, 8],
            &[0.0, 0.0],
            vec![JumperLink {
                source: SourcePod::Hidden(0),
                strength: jumper_effectiveness(0.0),
                weight: 0.0,
            }],
            vec![JumperLink {
                source: SourcePod::Output(0),
                strength: jumper_effectiveness(0.0),
                weight: 0.0,
            }],
        );
        let outputs = [true; CONTROL_COUNT];
        let hidden = [true, true];
        assert_eq!(zero_jumper.active_forward_backup(&outputs, &hidden), 0.0);
        assert_eq!(zero_jumper.active_echo_decay(&outputs, &hidden), None);
        assert!(zero_jumper.mass > BrainHull::baseline().mass + 0.08);

        let tuned = BrainHull::synthetic(
            BASE_GENES + 4,
            [12, 12, 12, 8],
            &[0.8, 0.8],
            vec![
                JumperLink {
                    source: SourcePod::Hidden(0),
                    strength: jumper_effectiveness(0.6),
                    weight: 0.6,
                },
                JumperLink {
                    source: SourcePod::Hidden(1),
                    strength: jumper_effectiveness(0.6),
                    weight: 0.6,
                },
            ],
            vec![JumperLink {
                source: SourcePod::Output(0),
                strength: jumper_effectiveness(0.7),
                weight: 0.7,
            }],
        );
        assert!((tuned.active_forward_backup(&outputs, &hidden) - 0.36).abs() < 1e-5);
        assert!((tuned.active_forward_backup(&outputs, &[false, true]) - 0.18).abs() < 1e-5);
        assert!(tuned.active_echo_decay(&outputs, &hidden).is_some());
        assert_eq!(
            tuned.active_echo_decay(&[false, true, true, true], &hidden),
            None
        );
    }

    #[test]
    fn structural_key_ignores_weight_changes_and_tracks_evolved_topologies() {
        let mut pop = Population::with_seed(12, SENSE_COUNT, CONTROL_COUNT, 77);
        let initial_keys: Vec<StructuralKey> = pop
            .species()
            .iter()
            .map(|s| BrainHull::from_network(s.ann()).structural_key())
            .collect();
        for s in pop.species_mut() {
            s.fitness = 1.0;
        }
        pop.exploitation();
        let after_weights: Vec<StructuralKey> = pop
            .species()
            .iter()
            .map(|s| BrainHull::from_network(s.ann()).structural_key())
            .collect();
        assert_eq!(initial_keys, after_weights);

        for _ in 0..25 {
            for (i, s) in pop.species_mut().iter_mut().enumerate() {
                s.fitness = (i as f32) * 0.5;
            }
            pop.evolve();
        }
        assert!(pop.species().iter().any(|s| {
            let hull = BrainHull::from_network(s.ann());
            !hull.hidden_pods.is_empty()
                || !hull.forward_links.is_empty()
                || !hull.recurrent_links.is_empty()
        }));
    }

    #[test]
    fn pruning_reduces_mass_and_shrinking_front_dishes_reduces_bounding_radius() {
        let full = BrainHull::baseline();
        let pruned_one_dish =
            BrainHull::synthetic(BASE_GENES - 10, [2, 12, 12, 8], &[], Vec::new(), Vec::new());
        assert!(pruned_one_dish.mass < full.mass);
        assert!(pruned_one_dish.turn_scale > full.turn_scale);
        assert!(pruned_one_dish.accel_scale > full.accel_scale);

        let pruned_all_front =
            BrainHull::synthetic(BASE_GENES - 20, [2, 2, 2, 2], &[], Vec::new(), Vec::new());
        assert!(pruned_all_front.bounding_radius < full.bounding_radius);
    }
}
