use std::collections::{BTreeSet, HashMap};

use fluffy_penguin::cge::{Allele, Network};

/// One gene as the body plan reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Gene {
    pub allele: Allele,
    pub weight: f32,
    pub value: Option<f32>,
    pub input_count: Option<usize>,
}

/// Where a link comes from: a sense's label, a neuron's index in `BodyPlan::neurons`, or the bias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Sensor(usize),
    Neuron(usize),
    Bias,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Neuron {
    pub id: usize,
    pub depth: usize,
    /// The control it drives, for a root neuron: its place among the roots in genome order.
    pub control: Option<usize>,
    pub weight: f32,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: Source,
    /// The fed neuron's index in `BodyPlan::neurons`.
    pub to: usize,
    pub weight: f32,
    pub recurrent: bool,
}

/// A network read as a body: the senses it still reads, its neurons and its links, in genome
/// order.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyPlan {
    pub genes: usize,
    pub sensors: Vec<usize>,
    pub neurons: Vec<Neuron>,
    pub links: Vec<Link>,
}

/// Everything of a plan but its weights and live values: `neurons` are `(id, depth, control)`,
/// `links` are `(from, to, recurrent)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub sensors: Vec<usize>,
    pub neurons: Vec<(usize, usize, Option<usize>)>,
    pub links: Vec<(Source, usize, bool)>,
}

impl BodyPlan {
    /// Walks `genes` in order with a stack of the neurons still taking inputs. Panics on genes
    /// that do not parse as a network, which the engine never hands out.
    pub fn from_genes(genes: &[Gene]) -> Self {
        let mut neurons: Vec<Neuron> = Vec::new();
        let mut links: Vec<(Result<Source, usize>, usize, f32, bool)> = Vec::new();
        let mut sensors = BTreeSet::new();
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut roots = 0;
        for gene in genes {
            let parent = open.last_mut().map(|(neuron, left)| {
                *left -= 1;
                *neuron
            });
            if let Allele::Neuron { id } = gene.allele {
                let inputs = gene.input_count.expect("a neuron gene has an input count");
                assert!(inputs > 0, "neuron {id} has no input");
                let index = neurons.len();
                let control = parent.is_none().then(|| {
                    roots += 1;
                    roots - 1
                });
                neurons.push(Neuron {
                    id,
                    depth: parent.map_or(0, |p| neurons[p].depth + 1),
                    control,
                    weight: gene.weight,
                    value: gene.value.expect("a neuron gene has a value"),
                });
                if let Some(p) = parent {
                    links.push((Ok(Source::Neuron(index)), p, gene.weight, false));
                }
                open.push((index, inputs));
                continue;
            }
            let to = parent.expect("every leaf gene feeds a neuron");
            let (from, recurrent) = match gene.allele {
                Allele::Input { label } => {
                    sensors.insert(label);
                    (Ok(Source::Sensor(label)), false)
                }
                Allele::Bias => (Ok(Source::Bias), false),
                Allele::JumpForward { source_id } => (Err(source_id), false),
                Allele::JumpRecurrent { source_id } => (Err(source_id), true),
                other => panic!("no body part for {other:?}"),
            };
            links.push((from, to, gene.weight, recurrent));
            while open.last().is_some_and(|&(_, left)| left == 0) {
                open.pop();
            }
        }
        assert!(open.is_empty(), "the genes end inside a neuron");
        let index_of: HashMap<usize, usize> =
            neurons.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let links = links
            .into_iter()
            .map(|(from, to, weight, recurrent)| Link {
                from: from.unwrap_or_else(|id| {
                    Source::Neuron(*index_of.get(&id).expect("a jumper's source is a neuron"))
                }),
                to,
                weight,
                recurrent,
            })
            .collect();
        BodyPlan {
            genes: genes.len(),
            sensors: sensors.into_iter().collect(),
            neurons,
            links,
        }
    }

    pub fn of(network: &Network<f32>) -> Self {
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

    pub fn shape(&self) -> Shape {
        Shape {
            sensors: self.sensors.clone(),
            neurons: self
                .neurons
                .iter()
                .map(|n| (n.id, n.depth, n.control))
                .collect(),
            links: self
                .links
                .iter()
                .map(|l| (l.from, l.to, l.recurrent))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use fluffy_penguin::cge::{Allele, Network};
    use fluffy_penguin::genetic_algorithm::Population;

    use super::*;
    use crate::minds::abyss::{CONTROL_COUNT, FRESH_GENES, SENSE_COUNT};

    fn neuron(id: usize, inputs: usize, weight: f32, value: f32) -> Gene {
        Gene {
            allele: Allele::Neuron { id },
            weight,
            value: Some(value),
            input_count: Some(inputs),
        }
    }

    fn leaf(allele: Allele, weight: f32) -> Gene {
        Gene {
            allele,
            weight,
            value: None,
            input_count: None,
        }
    }

    fn input(label: usize, weight: f32) -> Gene {
        leaf(Allele::Input { label }, weight)
    }

    fn link(from: Source, to: usize, weight: f32, recurrent: bool) -> Link {
        Link {
            from,
            to,
            weight,
            recurrent,
        }
    }

    fn tangled() -> Vec<Gene> {
        vec![
            neuron(0, 3, 0.1, 0.11),
            leaf(Allele::JumpForward { source_id: 7 }, 0.2),
            neuron(7, 3, 0.3, 0.33),
            leaf(Allele::JumpRecurrent { source_id: 7 }, 0.4),
            input(3, 0.5),
            leaf(Allele::Bias, 0.6),
            leaf(Allele::JumpRecurrent { source_id: 8 }, 0.7),
            neuron(8, 2, 0.8, 0.88),
            input(1, 0.9),
            input(3, 1.0),
        ]
    }

    #[test]
    fn a_fresh_network() {
        let plan = BodyPlan::of(&Network::new(SENSE_COUNT, CONTROL_COUNT));
        assert_eq!(plan.genes, FRESH_GENES);
        assert_eq!(plan.sensors, (0..SENSE_COUNT).collect::<Vec<_>>());
        let controls: Vec<_> = plan.neurons.iter().map(|n| (n.depth, n.control)).collect();
        assert_eq!(controls, [(0, Some(0)), (0, Some(1)), (0, Some(2))]);
        assert_eq!(plan.links.len(), CONTROL_COUNT * SENSE_COUNT);
        for (k, l) in plan.links.iter().enumerate() {
            assert_eq!(l.from, Source::Sensor(k % SENSE_COUNT));
            assert_eq!((l.to, l.recurrent), (k / SENSE_COUNT, false));
        }
    }

    #[test]
    fn sparse_root_ids() {
        let plan = BodyPlan::from_genes(&[
            neuron(5, 1, 1.0, 0.0),
            input(0, 1.0),
            neuron(9, 1, 1.0, 0.0),
            input(1, 1.0),
            neuron(2, 1, 1.0, 0.0),
            input(2, 1.0),
        ]);
        let roots: Vec<_> = plan.neurons.iter().map(|n| (n.id, n.control)).collect();
        assert_eq!(roots, [(5, Some(0)), (9, Some(1)), (2, Some(2))]);
        let targets: Vec<_> = plan.links.iter().map(|l| l.to).collect();
        assert_eq!(targets, [0, 1, 2]);
    }

    #[test]
    fn nesting_jumpers_and_bias() {
        let plan = BodyPlan::from_genes(&tangled());
        assert_eq!(plan.genes, 10);
        assert_eq!(plan.sensors, [1, 3]);
        assert_eq!(
            plan.neurons,
            [
                Neuron {
                    id: 0,
                    depth: 0,
                    control: Some(0),
                    weight: 0.1,
                    value: 0.11
                },
                Neuron {
                    id: 7,
                    depth: 1,
                    control: None,
                    weight: 0.3,
                    value: 0.33
                },
                Neuron {
                    id: 8,
                    depth: 0,
                    control: Some(1),
                    weight: 0.8,
                    value: 0.88
                },
            ]
        );
        assert_eq!(
            plan.links,
            [
                link(Source::Neuron(1), 0, 0.2, false),
                link(Source::Neuron(1), 0, 0.3, false),
                link(Source::Neuron(1), 1, 0.4, true),
                link(Source::Sensor(3), 1, 0.5, false),
                link(Source::Bias, 1, 0.6, false),
                link(Source::Neuron(2), 0, 0.7, true),
                link(Source::Sensor(1), 2, 0.9, false),
                link(Source::Sensor(3), 2, 1.0, false),
            ]
        );
    }

    #[test]
    fn sensors_are_sorted_and_unique() {
        let plan = BodyPlan::from_genes(&[
            neuron(0, 4, 1.0, 0.0),
            input(7, 1.0),
            input(2, 1.0),
            input(7, 1.0),
            input(0, 1.0),
        ]);
        assert_eq!(plan.sensors, [0, 2, 7]);
        assert_eq!(plan.links.len(), 4);
    }

    #[test]
    fn a_pruned_sense_drops_its_sensor() {
        let mut genes = vec![neuron(0, SENSE_COUNT - 1, 1.0, 0.0)];
        genes.extend((0..SENSE_COUNT).filter(|&l| l != 4).map(|l| input(l, 1.0)));
        let plan = BodyPlan::from_genes(&genes);
        assert!(!plan.sensors.contains(&4));
        assert_eq!(plan.sensors.len(), SENSE_COUNT - 1);
    }

    #[test]
    fn links_sharing_both_ends_stay_two_links() {
        let plan = BodyPlan::from_genes(&[
            neuron(0, 2, 1.0, 0.0),
            leaf(Allele::JumpForward { source_id: 4 }, 0.5),
            neuron(4, 1, -0.5, 0.0),
            input(0, 1.0),
        ]);
        assert_eq!(
            plan.links[..2],
            [
                link(Source::Neuron(1), 0, 0.5, false),
                link(Source::Neuron(1), 0, -0.5, false),
            ]
        );
    }

    fn depth(plan: &BodyPlan, from: Source) -> usize {
        match from {
            Source::Neuron(n) => plan.neurons[n].depth,
            other => panic!("{other:?} is not a neuron"),
        }
    }

    #[test]
    fn holds_on_engine_grown_networks() {
        let mut population = Population::with_seed(16, SENSE_COUNT, CONTROL_COUNT, 11);
        let grown = |p: &Population<f32>| {
            let genes = || p.species().iter().flat_map(|s| s.ann().genome());
            let hidden = p
                .species()
                .iter()
                .any(|s| s.ann().genome().iter().filter(|g| g.is_neuron()).count() > CONTROL_COUNT);
            let forward = genes().any(|g| matches!(g.allele(), Allele::JumpForward { .. }));
            let recurrent = genes().any(|g| matches!(g.allele(), Allele::JumpRecurrent { .. }));
            hidden && forward && recurrent
        };
        let mut evolutions = 0;
        while !grown(&population) {
            assert!(
                evolutions < 200,
                "the population never grew every kind of link"
            );
            for s in population.species_mut() {
                s.fitness = s.ann().genome().len() as f32;
            }
            population.evolve();
            evolutions += 1;
        }
        let senses: [f32; SENSE_COUNT] = std::array::from_fn(|i| (i as f32 * 0.37).sin());
        for specimen in population.species() {
            let mut network = specimen.ann().clone();
            network.update_input(&senses);
            let outputs = network.evaluate();
            let plan = BodyPlan::of(&network);
            let genome = network.genome();
            let roots = plan.neurons.iter().filter(|n| n.control.is_some()).count();
            assert_eq!(roots, CONTROL_COUNT);
            assert_eq!(plan.genes, genome.len());
            assert_eq!(plan.links.len(), genome.len() - roots);
            let recurrent_genes = genome
                .iter()
                .filter(|g| matches!(g.allele(), Allele::JumpRecurrent { .. }))
                .count();
            assert_eq!(
                plan.links.iter().filter(|l| l.recurrent).count(),
                recurrent_genes
            );
            let (mut links, mut neurons) = (plan.links.iter(), plan.neurons.iter());
            for gene in genome {
                if gene.is_neuron() && neurons.next().unwrap().control.is_some() {
                    continue;
                }
                let l = links.next().unwrap();
                if gene.is_neuron() {
                    assert_eq!(depth(&plan, l.from), plan.neurons[l.to].depth + 1);
                } else if let Allele::JumpForward { .. } = gene.allele() {
                    assert!(depth(&plan, l.from) > plan.neurons[l.to].depth);
                }
            }
            for (k, root) in plan
                .neurons
                .iter()
                .filter(|n| n.control.is_some())
                .enumerate()
            {
                assert_eq!(root.control, Some(k));
                assert_eq!(root.value * root.weight, outputs[k]);
            }
        }
    }

    #[test]
    fn shape_ignores_weights_and_values() {
        let genes = tangled();
        let reweighed: Vec<Gene> = genes
            .iter()
            .map(|g| Gene {
                weight: -g.weight * 3.0,
                value: g.value.map(|v| v - 0.5),
                ..g.clone()
            })
            .collect();
        let shape = BodyPlan::from_genes(&genes).shape();
        assert_eq!(BodyPlan::from_genes(&reweighed).shape(), shape);
        let mut grown = genes.clone();
        grown[7].input_count = Some(3);
        grown.push(input(5, 0.1));
        assert_ne!(BodyPlan::from_genes(&grown).shape(), shape);
    }
}
