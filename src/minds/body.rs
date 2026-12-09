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
    pub fn from_genes(_genes: &[Gene]) -> Self {
        todo!()
    }

    pub fn of(_network: &Network<f32>) -> Self {
        todo!()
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
