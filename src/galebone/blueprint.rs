use bevy::math::ops;
use fluffy_penguin::cge::Network;

use crate::minds::body::Gene;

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

impl TowerBlueprint {
    pub fn baseline() -> Self {
        let mut tiers = Vec::with_capacity(BASE_TIERS);
        let base_radius = 4.85;
        let taper_ratio = 0.76;
        let designed_height = BASE_REF_HEIGHT;
        for k in 0..BASE_TIERS {
            let y_bottom = k as f32 * TIER_HEIGHT;
            let radius = base_radius * (1.0 - (1.0 - taper_ratio) * (y_bottom / designed_height));
            tiers.push(TierSpec {
                index: k,
                source_neuron: None,
                depth: 0,
                height: TIER_HEIGHT,
                visual_height: TIER_HEIGHT,
                y_bottom,
                y_mid: y_bottom + 0.5 * TIER_HEIGHT,
                visual_y_bottom: y_bottom,
                radius,
                mass: 0.35 * radius * radius,
                bay_strength: 0.0,
                brace_yield_mult: 1.0,
                brace_stiff_mult: 1.0,
                weight: 0.5,
            });
        }
        Self {
            gene_count: BASE_GENES,
            leaf_count: CONTROL_COUNT * SENSE_COUNT,
            hidden_count: 0,
            root_weights: [0.5; CONTROL_COUNT],
            base_radius,
            wall_thickness: 1.0,
            taper_ratio,
            twist_per_tier: 0.0,
            designed_height,
            visual_total_height: designed_height,
            cladding_drag_mult: 0.78 + 0.0055 * (CONTROL_COUNT * SENSE_COUNT) as f32,
            parasitic_core_inertia: 0.0,
            tiers,
            trusses: Vec::new(),
            render_trusses: Vec::new(),
            dampers: Vec::new(),
            render_dampers: Vec::new(),
        }
    }

    pub fn from_genes(_genes: &[Gene]) -> Self {
        Self::baseline()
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
