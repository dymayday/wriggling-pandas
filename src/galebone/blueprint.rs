use bevy::math::ops;
use fluffy_penguin::cge::{Allele, Network};

use crate::minds::body::{BodyPlan, Gene, Source};

pub const SENSE_COUNT: usize = 12;
pub const CONTROL_COUNT: usize = 4;
pub const BASE_GENES: usize = CONTROL_COUNT * (1 + SENSE_COUNT);
pub const BASE_TIERS: usize = 3;
pub const MAX_HIDDEN_TIERS: usize = 10;
pub const MAX_TIERS: usize = BASE_TIERS + MAX_HIDDEN_TIERS;
pub const TIER_HEIGHT: f32 = 7.2;
pub const BASE_REF_HEIGHT: f32 = BASE_TIERS as f32 * TIER_HEIGHT;
pub const VISUAL_BUD_MIN_HEIGHT: f32 = 0.85;
pub const MAX_RENDER_TRUSSES: usize = 24;
pub const MAX_RENDER_DAMPERS: usize = 8;
pub const JUMPER_WEIGHT_FLOOR: f32 = 0.02;
pub const JUMPER_WEIGHT_SPAN: f32 = 0.48;

pub fn sanitize_weight(weight: f32) -> f32 {
    if weight.is_finite() { weight } else { 0.0 }
}

pub fn gene_effectiveness(weight: f32) -> f32 {
    ((sanitize_weight(weight).abs() - JUMPER_WEIGHT_FLOOR) / JUMPER_WEIGHT_SPAN).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TierSpec {
    pub index: usize,
    pub source_neuron: Option<usize>,
    pub depth: usize,
    pub height: f32,
    pub visual_height: f32,
    pub y_bottom: f32,
    pub y_mid: f32,
    pub visual_y_bottom: f32,
    pub radius: f32,
    pub mass: f32,
    pub bay_strength: f32,
    pub brace_yield_mult: f32,
    pub brace_stiff_mult: f32,
    pub weight: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrussSpec {
    pub lower_tier: usize,
    pub upper_tier: usize,
    pub strength: f32,
    pub weight: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamperSpec {
    pub anchor_tier: usize,
    pub strength: f32,
    pub weight: f32,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralKey {
    pub gene_count: usize,
    pub tier_neuron_ids: Vec<Option<usize>>,
    pub render_truss_spans: Vec<(usize, usize)>,
    pub render_damper_anchors: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TowerBlueprint {
    pub gene_count: usize,
    pub leaf_count: usize,
    pub hidden_count: usize,
    pub root_weights: [f32; CONTROL_COUNT],
    pub base_radius: f32,
    pub wall_thickness: f32,
    pub taper_ratio: f32,
    pub twist_per_tier: f32,
    pub designed_height: f32,
    pub visual_total_height: f32,
    pub cladding_drag_mult: f32,
    pub parasitic_core_inertia: f32,
    pub tiers: Vec<TierSpec>,
    pub trusses: Vec<TrussSpec>,
    pub render_trusses: Vec<TrussSpec>,
    pub dampers: Vec<DamperSpec>,
    pub render_dampers: Vec<DamperSpec>,
}

struct HiddenTierInput {
    neuron_id: usize,
    depth: usize,
    weight: f32,
}

struct BlueprintInputs {
    gene_count: usize,
    leaf_count: usize,
    leaf_mag_std: f32,
    root_weights: [f32; CONTROL_COUNT],
    hidden: Vec<HiddenTierInput>,
    trusses: Vec<TrussSpec>,
    dampers: Vec<DamperSpec>,
}

impl TowerBlueprint {
    pub fn baseline() -> Self {
        Self::build(BlueprintInputs {
            gene_count: BASE_GENES,
            leaf_count: CONTROL_COUNT * SENSE_COUNT,
            leaf_mag_std: 0.2,
            root_weights: [0.5; CONTROL_COUNT],
            hidden: Vec::new(),
            trusses: Vec::new(),
            dampers: Vec::new(),
        })
    }

    pub fn from_genes(genes: &[Gene]) -> Self {
        if genes.is_empty() {
            return Self::baseline();
        }
        let plan = BodyPlan::from_genes(genes);
        let mut root_weights = [0.0_f32; CONTROL_COUNT];
        let mut hidden_raw: Vec<(usize, usize, usize, f32)> = Vec::new();
        for (plan_idx, neuron) in plan.neurons.iter().enumerate() {
            let weight = sanitize_weight(neuron.weight);
            if let Some(control) = neuron.control {
                if control < CONTROL_COUNT {
                    root_weights[control] = weight;
                }
            } else {
                hidden_raw.push((neuron.depth, plan_idx, neuron.id, weight));
            }
        }
        hidden_raw.sort_by_key(|&(depth, plan_idx, _, _)| (depth, plan_idx));
        hidden_raw.truncate(MAX_HIDDEN_TIERS);

        let mut neuron_tier: Vec<Option<usize>> = vec![None; plan.neurons.len()];
        for (plan_idx, neuron) in plan.neurons.iter().enumerate() {
            if let Some(control) = neuron.control {
                neuron_tier[plan_idx] = Some(control % BASE_TIERS);
            }
        }
        let mut hidden = Vec::with_capacity(hidden_raw.len());
        for (slot, &(depth, plan_idx, neuron_id, weight)) in hidden_raw.iter().enumerate() {
            neuron_tier[plan_idx] = Some(BASE_TIERS + slot);
            hidden.push(HiddenTierInput {
                neuron_id,
                depth,
                weight,
            });
        }

        let mut leaf_mags: Vec<f32> = Vec::new();
        let mut trusses: Vec<TrussSpec> = Vec::new();
        let mut dampers: Vec<DamperSpec> = Vec::new();
        let mut link_iter = plan.links.iter();
        let mut neuron_cursor = 0_usize;

        for gene in genes {
            if matches!(gene.allele, Allele::Neuron { .. }) {
                let is_root = plan
                    .neurons
                    .get(neuron_cursor)
                    .is_some_and(|n| n.control.is_some());
                neuron_cursor += 1;
                if is_root {
                    continue;
                }
            }
            let Some(link) = link_iter.next() else {
                break;
            };
            let weight = sanitize_weight(gene.weight);
            match gene.allele {
                Allele::Input { .. } | Allele::Bias => {
                    leaf_mags.push(weight.abs());
                }
                Allele::JumpForward { .. } => {
                    if let Source::Neuron(src) = link.from
                        && let (Some(src_tier), Some(dst_tier)) = (
                            neuron_tier.get(src).copied().flatten(),
                            neuron_tier.get(link.to).copied().flatten(),
                        )
                    {
                        let lower_tier = src_tier.min(dst_tier);
                        let upper_tier = src_tier.max(dst_tier);
                        if lower_tier < upper_tier {
                            trusses.push(TrussSpec {
                                lower_tier,
                                upper_tier,
                                strength: gene_effectiveness(weight),
                                weight,
                            });
                        }
                    }
                }
                Allele::JumpRecurrent { .. } => {
                    if let Some(anchor_tier) = neuron_tier.get(link.to).copied().flatten() {
                        dampers.push(DamperSpec {
                            anchor_tier,
                            strength: gene_effectiveness(weight),
                            weight,
                        });
                    }
                }
                _ => {}
            }
        }

        let leaf_count = leaf_mags.len();
        let leaf_mag_std = if leaf_mags.is_empty() {
            0.0
        } else {
            let count = leaf_mags.len() as f32;
            let mean = leaf_mags.iter().sum::<f32>() / count;
            let variance = leaf_mags
                .iter()
                .map(|&m| {
                    let diff = m - mean;
                    diff * diff
                })
                .sum::<f32>()
                / count;
            ops::sqrt(variance.max(0.0))
        };

        Self::build(BlueprintInputs {
            gene_count: plan.genes,
            leaf_count,
            leaf_mag_std,
            root_weights,
            hidden,
            trusses,
            dampers,
        })
    }

    pub fn from_network(network: &Network<f32>) -> Self {
        let genes: Vec<Gene> = network
            .genome()
            .iter()
            .map(|node| Gene {
                allele: node.allele(),
                weight: node.weight(),
                value: node.value(),
                input_count: node.input_count(),
            })
            .collect();
        Self::from_genes(&genes)
    }

    #[cfg(test)]
    pub fn synthetic(
        hidden: &[(usize, f32)],
        trusses: &[(usize, usize, f32)],
        dampers: &[(usize, f32)],
        leaf_count: usize,
        leaf_mag_std: f32,
        root_weights: [f32; CONTROL_COUNT],
    ) -> Self {
        let hidden_inputs: Vec<HiddenTierInput> = hidden
            .iter()
            .take(MAX_HIDDEN_TIERS)
            .enumerate()
            .map(|(slot, &(neuron_id, weight))| HiddenTierInput {
                neuron_id,
                depth: 1 + slot / 2,
                weight: sanitize_weight(weight),
            })
            .collect();
        let total_tiers = BASE_TIERS + hidden_inputs.len();
        let truss_specs: Vec<TrussSpec> = trusses
            .iter()
            .filter_map(|&(a, b, weight)| {
                let lower_tier = a.min(b);
                let upper_tier = a.max(b);
                let w = sanitize_weight(weight);
                (lower_tier < upper_tier && upper_tier < total_tiers).then_some(TrussSpec {
                    lower_tier,
                    upper_tier,
                    strength: gene_effectiveness(w),
                    weight: w,
                })
            })
            .collect();
        let damper_specs: Vec<DamperSpec> = dampers
            .iter()
            .filter_map(|&(anchor_tier, weight)| {
                let w = sanitize_weight(weight);
                (anchor_tier < total_tiers).then_some(DamperSpec {
                    anchor_tier,
                    strength: gene_effectiveness(w),
                    weight: w,
                })
            })
            .collect();
        let gene_count =
            CONTROL_COUNT + leaf_count + hidden_inputs.len() + truss_specs.len() + damper_specs.len();
        Self::build(BlueprintInputs {
            gene_count,
            leaf_count,
            leaf_mag_std: if leaf_mag_std.is_finite() {
                leaf_mag_std.max(0.0)
            } else {
                0.0
            },
            root_weights: root_weights.map(sanitize_weight),
            hidden: hidden_inputs,
            trusses: truss_specs,
            dampers: damper_specs,
        })
    }

    fn build(inputs: BlueprintInputs) -> Self {
        let hidden_count = inputs.hidden.len();
        let total_tiers = BASE_TIERS + hidden_count;

        let mut designed_height = BASE_REF_HEIGHT;
        let mut visual_total_height = BASE_REF_HEIGHT;
        for h in &inputs.hidden {
            let phys = TIER_HEIGHT * gene_effectiveness(h.weight);
            designed_height += phys;
            visual_total_height += phys.max(VISUAL_BUD_MIN_HEIGHT);
        }

        let height_base_scale = ops::powf((designed_height / BASE_REF_HEIGHT).max(1.0), 0.42);
        let root_mag = inputs
            .root_weights
            .iter()
            .map(|w| sanitize_weight(*w).abs())
            .sum::<f32>()
            / CONTROL_COUNT as f32;
        let root_stance = ops::tanh(0.60 * root_mag);
        let base_radius = (4.4 + 0.9 * root_stance) * height_base_scale;
        let wall_thickness = ops::powf(height_base_scale, 1.10);
        let taper_ratio = 0.88 - 0.38 * ops::tanh(1.8 * inputs.leaf_mag_std.max(0.0));

        let twist_per_tier = if hidden_count == 0 {
            0.0
        } else {
            let eff_sum: f32 = inputs
                .hidden
                .iter()
                .map(|h| gene_effectiveness(h.weight))
                .sum();
            let chiral_sum: f32 = inputs
                .hidden
                .iter()
                .map(|h| {
                    let sign = if h.neuron_id.is_multiple_of(2) {
                        1.0
                    } else {
                        -1.0
                    };
                    sign * sanitize_weight(h.weight)
                })
                .sum();
            let chiral = chiral_sum / ops::sqrt(eff_sum.max(1.0));
            0.42 * ops::tanh(0.85 * chiral)
        };

        let mut bay_strength = vec![0.0_f32; total_tiers];
        for truss in &inputs.trusses {
            let end = truss.upper_tier.min(total_tiers);
            for slot in bay_strength.iter_mut().take(end).skip(truss.lower_tier) {
                *slot += truss.strength;
            }
        }

        let mut tiers = Vec::with_capacity(total_tiers);
        let mut y_bottom = 0.0_f32;
        let mut visual_y_bottom = 0.0_f32;
        let height_denom = designed_height.max(1.0);
        for (k, &bs) in bay_strength.iter().enumerate() {
            let (source_neuron, depth, weight, height, visual_height) = if k < BASE_TIERS {
                (
                    None,
                    0,
                    sanitize_weight(inputs.root_weights[k % CONTROL_COUNT]),
                    TIER_HEIGHT,
                    TIER_HEIGHT,
                )
            } else {
                let h = &inputs.hidden[k - BASE_TIERS];
                let w = sanitize_weight(h.weight);
                let phys = TIER_HEIGHT * gene_effectiveness(w);
                (
                    Some(h.neuron_id),
                    h.depth,
                    w,
                    phys,
                    phys.max(VISUAL_BUD_MIN_HEIGHT),
                )
            };
            let radius = base_radius * (1.0 - (1.0 - taper_ratio) * (y_bottom / height_denom));
            let mass = 0.35 * radius * radius * wall_thickness * (height / TIER_HEIGHT);
            let brace_curve = 1.0 - ops::exp(-0.75 * bs);
            let brace_yield_mult = 1.0 + 1.25 * brace_curve;
            let brace_stiff_mult = 1.0 + 0.50 * brace_curve;
            tiers.push(TierSpec {
                index: k,
                source_neuron,
                depth,
                height,
                visual_height,
                y_bottom,
                y_mid: y_bottom + 0.5 * height,
                visual_y_bottom,
                radius,
                mass,
                bay_strength: bs,
                brace_yield_mult,
                brace_stiff_mult,
                weight,
            });
            y_bottom += height;
            visual_y_bottom += visual_height;
        }

        let render_trusses = inputs
            .trusses
            .iter()
            .take(MAX_RENDER_TRUSSES)
            .copied()
            .collect();
        let render_dampers = inputs
            .dampers
            .iter()
            .take(MAX_RENDER_DAMPERS)
            .copied()
            .collect();
        let parasitic_core_inertia = 0.02 * inputs.dampers.len() as f32;
        let cladding_drag_mult =
            (0.78 + 0.0055 * inputs.leaf_count as f32 + 0.015 * inputs.trusses.len() as f32)
                .clamp(0.78, 1.65);

        Self {
            gene_count: inputs.gene_count,
            leaf_count: inputs.leaf_count,
            hidden_count,
            root_weights: inputs.root_weights,
            base_radius,
            wall_thickness,
            taper_ratio,
            twist_per_tier,
            designed_height,
            visual_total_height,
            cladding_drag_mult,
            parasitic_core_inertia,
            tiers,
            trusses: inputs.trusses,
            render_trusses,
            dampers: inputs.dampers,
            render_dampers,
        }
    }

    #[cfg(test)]
    pub fn structural_key(&self) -> StructuralKey {
        StructuralKey {
            gene_count: self.gene_count,
            tier_neuron_ids: self.tiers.iter().map(|t| t.source_neuron).collect(),
            render_truss_spans: self
                .render_trusses
                .iter()
                .map(|t| (t.lower_tier, t.upper_tier))
                .collect(),
            render_damper_anchors: self.render_dampers.iter().map(|d| d.anchor_tier).collect(),
        }
    }

    pub fn intact_height(&self, intact_tiers: usize) -> f32 {
        self.tiers
            .iter()
            .take(intact_tiers)
            .map(|t| t.height)
            .sum()
    }

    #[cfg(test)]
    pub fn visual_height_up_to(&self, intact_tiers: usize) -> f32 {
        self.tiers
            .iter()
            .take(intact_tiers)
            .map(|t| t.visual_height)
            .sum()
    }

    pub fn total_twist(&self, intact_height: f32) -> f32 {
        self.twist_per_tier * ((intact_height / TIER_HEIGHT) - 1.0).max(0.0)
    }

    pub fn vortex_suppression(&self, intact_height: f32) -> f32 {
        let total = self.total_twist(intact_height).abs();
        1.0 - 0.38 * (total / 2.2).clamp(0.0, 1.0)
    }

    pub fn active_damper_strength(&self, intact_tiers: usize) -> f32 {
        self.dampers
            .iter()
            .filter(|d| d.anchor_tier < intact_tiers)
            .map(|d| d.strength)
            .sum()
    }

    pub fn crown_sq(&self, intact_tiers: usize) -> f32 {
        let h = self.intact_height(intact_tiers) / 20.0;
        ops::powf(h, 2.0)
    }
}

#[cfg(test)]
mod tests {
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;

    fn neuron_gene(id: usize, inputs: usize, weight: f32) -> Gene {
        Gene {
            allele: Allele::Neuron { id },
            weight,
            value: Some(0.0),
            input_count: Some(inputs),
        }
    }

    fn leaf_gene(allele: Allele, weight: f32) -> Gene {
        Gene {
            allele,
            weight,
            value: None,
            input_count: None,
        }
    }

    fn input_gene(label: usize, weight: f32) -> Gene {
        leaf_gene(Allele::Input { label }, weight)
    }

    #[test]
    fn fresh_network_matches_baseline_structure() {
        let net = Network::new(SENSE_COUNT, CONTROL_COUNT);
        let bp = TowerBlueprint::from_network(&net);
        let base = TowerBlueprint::baseline();
        assert_eq!(bp.structural_key(), base.structural_key());
        assert_eq!(bp.gene_count, BASE_GENES);
        assert_eq!(bp.leaf_count, CONTROL_COUNT * SENSE_COUNT);
        assert_eq!(bp.hidden_count, 0);
        assert_eq!(bp.tiers.len(), BASE_TIERS);
        assert!((bp.designed_height - BASE_REF_HEIGHT).abs() < 1e-5);
        assert!((bp.visual_total_height - BASE_REF_HEIGHT).abs() < 1e-5);
        assert!((bp.visual_height_up_to(BASE_TIERS) - BASE_REF_HEIGHT).abs() < 1e-5);
        assert_eq!(bp.twist_per_tier, 0.0);
        assert!(bp.trusses.is_empty());
        assert!(bp.dampers.is_empty());
        assert_eq!(bp.parasitic_core_inertia, 0.0);
        assert!((bp.wall_thickness - 1.0).abs() < 1e-5);
    }

    #[test]
    fn overflow_hidden_neurons_truncate_and_skip_orphaned_jumpers() {
        let mut genes = Vec::new();
        let hidden_total = MAX_HIDDEN_TIERS + 4;
        genes.push(neuron_gene(0, hidden_total + 3, 0.7));
        genes.push(leaf_gene(
            Allele::JumpForward {
                source_id: 100 + MAX_HIDDEN_TIERS + 2,
            },
            0.9,
        ));
        genes.push(leaf_gene(
            Allele::JumpForward { source_id: 100 },
            0.8,
        ));
        genes.push(leaf_gene(
            Allele::JumpRecurrent { source_id: 100 },
            0.7,
        ));
        for i in 0..hidden_total {
            let id = 100 + i;
            if i == MAX_HIDDEN_TIERS + 2 {
                genes.push(neuron_gene(id, 2, 0.8));
                genes.push(leaf_gene(Allele::JumpRecurrent { source_id: id }, 0.9));
                genes.push(input_gene(i % SENSE_COUNT, 0.3));
            } else {
                genes.push(neuron_gene(id, 1, 0.8));
                genes.push(input_gene(i % SENSE_COUNT, 0.3));
            }
        }
        for root in 1..CONTROL_COUNT {
            genes.push(neuron_gene(root, 1, 0.5));
            genes.push(input_gene(root, 0.4));
        }

        let bp = TowerBlueprint::from_genes(&genes);
        assert_eq!(bp.hidden_count, MAX_HIDDEN_TIERS);
        assert_eq!(bp.tiers.len(), MAX_TIERS);
        assert_eq!(bp.trusses.len(), 1);
        assert_eq!(
            (bp.trusses[0].lower_tier, bp.trusses[0].upper_tier),
            (0, BASE_TIERS)
        );
        assert_eq!(bp.dampers.len(), 1);
        assert_eq!(bp.dampers[0].anchor_tier, 0);
    }

    #[test]
    fn jump_forward_normalizes_endpoints_and_caps_render_trusses() {
        let mut genes = Vec::new();
        let extra_trusses = MAX_RENDER_TRUSSES + 6;
        genes.push(neuron_gene(0, extra_trusses + 3, 0.6));
        genes.push(leaf_gene(Allele::JumpForward { source_id: 3 }, 0.9));
        genes.push(leaf_gene(Allele::JumpForward { source_id: 2 }, 0.8));
        for _ in 0..extra_trusses {
            genes.push(leaf_gene(Allele::JumpForward { source_id: 10 }, 0.6));
        }
        genes.push(neuron_gene(10, 2, 0.9));
        genes.push(leaf_gene(Allele::JumpForward { source_id: 11 }, 0.7));
        genes.push(neuron_gene(11, 1, 0.9));
        genes.push(input_gene(0, 0.5));
        genes.push(neuron_gene(1, 1, 0.6));
        genes.push(input_gene(1, 0.5));
        genes.push(neuron_gene(2, 1, 0.6));
        genes.push(input_gene(2, 0.5));
        genes.push(neuron_gene(3, 1, 0.6));
        genes.push(input_gene(3, 0.5));

        let bp = TowerBlueprint::from_genes(&genes);
        assert_eq!(bp.trusses.len(), extra_trusses + 2);
        assert_eq!(bp.render_trusses.len(), MAX_RENDER_TRUSSES);
        for truss in &bp.trusses {
            assert!(truss.lower_tier < truss.upper_tier);
        }
        assert_eq!(
            (bp.trusses[0].lower_tier, bp.trusses[0].upper_tier),
            (0, 2)
        );
        let last = bp.trusses.last().unwrap();
        assert_eq!((last.lower_tier, last.upper_tier), (BASE_TIERS, BASE_TIERS + 1));
        assert!(bp.tiers[0].bay_strength > 25.0);
        assert!(bp.tiers[0].brace_yield_mult > 2.24);
        assert!(bp.tiers[0].brace_stiff_mult > 1.49);
        assert!(bp.tiers[BASE_TIERS].bay_strength > 0.99);
        assert_eq!(bp.tiers[BASE_TIERS + 1].bay_strength, 0.0);
    }

    #[test]
    fn jump_recurrent_anchors_by_target_and_caps_render_dampers() {
        let mut genes = Vec::new();
        let root_dampers = MAX_RENDER_DAMPERS + 3;
        genes.push(neuron_gene(0, root_dampers + 1, 0.5));
        for _ in 0..root_dampers {
            genes.push(leaf_gene(Allele::JumpRecurrent { source_id: 2 }, 0.6));
        }
        genes.push(neuron_gene(12, 2, 0.8));
        genes.push(leaf_gene(Allele::JumpRecurrent { source_id: 12 }, 0.5));
        genes.push(input_gene(0, 0.4));
        genes.push(neuron_gene(1, 1, 0.5));
        genes.push(input_gene(1, 0.4));
        genes.push(neuron_gene(2, 1, 0.5));
        genes.push(input_gene(2, 0.4));
        genes.push(neuron_gene(3, 2, 0.5));
        genes.push(leaf_gene(Allele::JumpRecurrent { source_id: 12 }, 0.0));
        genes.push(input_gene(3, 0.4));

        let bp = TowerBlueprint::from_genes(&genes);
        assert_eq!(bp.dampers.len(), root_dampers + 2);
        assert_eq!(bp.render_dampers.len(), MAX_RENDER_DAMPERS);
        assert_eq!(bp.dampers[0].anchor_tier, 0);
        assert_eq!(bp.dampers[root_dampers].anchor_tier, BASE_TIERS);
        assert_eq!(bp.dampers[root_dampers + 1].anchor_tier, 0);
        assert_eq!(bp.dampers[root_dampers + 1].strength, 0.0);
        assert!(
            (bp.parasitic_core_inertia - 0.02 * (root_dampers + 2) as f32).abs() < 1e-6
        );
        assert!(
            bp.active_damper_strength(BASE_TIERS + 1) > bp.active_damper_strength(BASE_TIERS)
        );
    }

    #[test]
    fn zero_weight_buds_add_no_height_mass_or_twist_but_pay_drag() {
        let make_genome = |zero_buds: usize| -> Vec<Gene> {
            let mut genes = vec![
                neuron_gene(0, 3 + zero_buds, 0.6),
                neuron_gene(10, 2, 0.8),
                input_gene(0, 0.3),
                input_gene(1, 0.7),
            ];
            for b in 0..zero_buds {
                genes.push(neuron_gene(20 + b, 6, 0.0));
                for l in 0..6 {
                    genes.push(input_gene(l, if l % 2 == 0 { 0.3 } else { 0.7 }));
                }
            }
            genes.push(input_gene(2, 0.3));
            genes.push(input_gene(3, 0.7));
            for r in 1..CONTROL_COUNT {
                genes.push(neuron_gene(r, 2, 0.6));
                genes.push(input_gene(r, 0.3));
                genes.push(input_gene(r + 4, 0.7));
            }
            genes
        };

        let clean = TowerBlueprint::from_genes(&make_genome(0));
        let spammed = TowerBlueprint::from_genes(&make_genome(5));

        assert!((clean.designed_height - spammed.designed_height).abs() < 1e-5);
        assert!((clean.twist_per_tier - spammed.twist_per_tier).abs() < 1e-5);
        assert!(
            (clean.total_twist(clean.designed_height)
                - spammed.total_twist(spammed.designed_height))
            .abs()
                < 1e-5
        );
        assert!((clean.base_radius - spammed.base_radius).abs() < 1e-5);
        assert!((clean.wall_thickness - spammed.wall_thickness).abs() < 1e-5);
        for k in 0..clean.tiers.len() {
            assert!((clean.tiers[k].height - spammed.tiers[k].height).abs() < 1e-5);
            assert!((clean.tiers[k].mass - spammed.tiers[k].mass).abs() < 1e-5);
        }
        for bud in &spammed.tiers[clean.tiers.len()..] {
            assert_eq!(bud.height, 0.0);
            assert_eq!(bud.mass, 0.0);
            assert!((bud.visual_height - VISUAL_BUD_MIN_HEIGHT).abs() < 1e-5);
        }
        assert!(spammed.cladding_drag_mult > clean.cladding_drag_mult + 0.15);
    }

    #[test]
    fn taper_is_sign_invariant_and_height_parameterized() {
        let build = |sign: f32, spread: f32| -> TowerBlueprint {
            let mut genes = Vec::new();
            for r in 0..CONTROL_COUNT {
                genes.push(neuron_gene(r, 3, 0.6));
                genes.push(input_gene(0, sign * (0.5 - spread)));
                genes.push(input_gene(1, -sign * (0.5 + spread)));
                genes.push(leaf_gene(Allele::Bias, sign * 0.5));
            }
            TowerBlueprint::from_genes(&genes)
        };

        let pos = build(1.0, 0.4);
        let neg = build(-1.0, 0.4);
        let flat = build(1.0, 0.0);
        assert!((pos.taper_ratio - neg.taper_ratio).abs() < 1e-6);
        assert_eq!(pos.tiers, neg.tiers);
        assert!(pos.taper_ratio < flat.taper_ratio);
        assert!((0.50..=0.88).contains(&pos.taper_ratio));
    }

    #[test]
    fn chiral_twist_is_insertion_stable_and_zero_bud_invariant() {
        let single = TowerBlueprint::synthetic(&[(10, 0.9)], &[], &[], 48, 0.2, [0.5; 4]);
        let with_buds = TowerBlueprint::synthetic(
            &[(10, 0.9), (11, 0.0), (13, 0.0), (14, 0.0)],
            &[],
            &[],
            48,
            0.2,
            [0.5; 4],
        );
        let opposite = TowerBlueprint::synthetic(&[(11, 0.9)], &[], &[], 48, 0.2, [0.5; 4]);
        let cancelled =
            TowerBlueprint::synthetic(&[(10, 0.9), (11, 0.9)], &[], &[], 48, 0.2, [0.5; 4]);

        assert!(single.twist_per_tier > 0.2);
        assert!((single.twist_per_tier - with_buds.twist_per_tier).abs() < 1e-6);
        assert!((single.twist_per_tier + opposite.twist_per_tier).abs() < 1e-6);
        assert!(cancelled.twist_per_tier.abs() < 1e-6);
        assert!(
            single.vortex_suppression(single.designed_height)
                < cancelled.vortex_suppression(cancelled.designed_height)
        );
    }

    #[test]
    fn leaf_pruning_reduces_drag_and_structural_key_ignores_weights() {
        let full = TowerBlueprint::synthetic(&[(10, 0.8)], &[(0, 3, 0.7)], &[(3, 0.6)], 48, 0.2, [0.5; 4]);
        let reweighted = TowerBlueprint::synthetic(
            &[(10, -0.3)],
            &[(0, 3, -0.1)],
            &[(3, 0.0)],
            48,
            0.5,
            [-1.2; 4],
        );
        let pruned = TowerBlueprint::synthetic(&[(10, 0.8)], &[(0, 3, 0.7)], &[(3, 0.6)], 24, 0.2, [0.5; 4]);

        assert_eq!(full.structural_key(), reweighted.structural_key());
        assert!(pruned.cladding_drag_mult < full.cladding_drag_mult);
        assert_ne!(full.structural_key(), pruned.structural_key());
    }

    #[test]
    fn holds_on_engine_grown_networks_and_sanitizes_non_finite_weights() {
        let mut pop = Population::with_seed(16, SENSE_COUNT, CONTROL_COUNT, 17);
        let has_all_genes = |p: &Population<f32>| {
            let mut hidden = false;
            let mut forward = false;
            let mut recurrent = false;
            for s in p.species() {
                let g = s.ann().genome();
                if g.iter().filter(|n| n.is_neuron()).count() > CONTROL_COUNT {
                    hidden = true;
                }
                if g.iter().any(|n| matches!(n.allele(), Allele::JumpForward { .. })) {
                    forward = true;
                }
                if g.iter().any(|n| matches!(n.allele(), Allele::JumpRecurrent { .. })) {
                    recurrent = true;
                }
            }
            hidden && forward && recurrent
        };
        let mut step = 0;
        while !has_all_genes(&pop) {
            assert!(step < 250, "population never grew all structural alleles");
            for s in pop.species_mut() {
                s.fitness = s.ann().genome().len() as f32;
            }
            pop.evolve();
            step += 1;
        }
        for s in pop.species() {
            let bp = TowerBlueprint::from_network(s.ann());
            assert!(bp.tiers.len() >= BASE_TIERS && bp.tiers.len() <= MAX_TIERS);
            assert!(bp.render_trusses.len() <= MAX_RENDER_TRUSSES);
            assert!(bp.render_dampers.len() <= MAX_RENDER_DAMPERS);
            assert!(bp.designed_height.is_finite() && bp.designed_height >= BASE_REF_HEIGHT);
            assert!(bp.base_radius.is_finite() && bp.base_radius > 0.0);
            assert!(bp.twist_per_tier.is_finite());
            for truss in &bp.trusses {
                assert!(truss.lower_tier < truss.upper_tier && truss.upper_tier < bp.tiers.len());
            }
            for damper in &bp.dampers {
                assert!(damper.anchor_tier < bp.tiers.len());
            }
        }

        let nan_genes = vec![
            neuron_gene(0, 2, f32::NAN),
            neuron_gene(10, 1, f32::INFINITY),
            input_gene(0, f32::NEG_INFINITY),
            input_gene(1, 0.5),
            neuron_gene(1, 1, 0.5),
            input_gene(2, 0.5),
            neuron_gene(2, 1, 0.5),
            input_gene(3, 0.5),
            neuron_gene(3, 1, 0.5),
            input_gene(4, 0.5),
        ];
        let bp = TowerBlueprint::from_genes(&nan_genes);
        assert!(bp.designed_height.is_finite());
        assert!(bp.base_radius.is_finite());
        assert!(bp.taper_ratio.is_finite());
        assert!(bp.twist_per_tier.is_finite());
        assert_eq!(bp.tiers[BASE_TIERS].height, 0.0);
    }
}
