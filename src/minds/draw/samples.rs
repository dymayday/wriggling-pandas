use bevy::math::Vec3;
use fluffy_penguin::genetic_algorithm::Population;

use crate::minds::abyss::{Abyss, BOX, CONTROL_COUNT, FRESH_GENES, SENSE_COUNT};
use crate::minds::angler::AnglerState;
use crate::minds::body::{BodyPlan, Link, Neuron, Shape, Source};
use crate::world::World;

const FIRST_HIDDEN_ID: usize = CONTROL_COUNT;

fn every_sense_to(neuron: usize) -> impl Iterator<Item = (Source, usize, bool)> {
    (0..SENSE_COUNT).map(move |label| (Source::Sensor(label), neuron, false))
}

fn around_hidden(hidden: impl Iterator<Item = (usize, usize, Option<usize>)>) -> Shape {
    let neurons: Vec<_> = [(0, 0, Some(0))]
        .into_iter()
        .chain(hidden)
        .chain([(1, 0, Some(1)), (2, 0, Some(2))])
        .collect();
    Shape {
        sensors: (0..SENSE_COUNT).collect(),
        neurons,
        links: Vec::new(),
    }
}

pub(super) fn neuron_with_id(shape: &Shape, id: usize) -> usize {
    shape
        .neurons
        .iter()
        .position(|&(found, _, _)| found == id)
        .expect("the shape has a neuron of that id")
}

pub(super) fn output(shape: &Shape, control: usize) -> usize {
    shape
        .neurons
        .iter()
        .position(|&(_, _, drives)| drives == Some(control))
        .expect("the shape has a neuron for that control")
}

pub(super) fn links_like(shape: &Shape, from: Source, to: usize, recurrent: bool) -> Vec<usize> {
    shape
        .links
        .iter()
        .enumerate()
        .filter(|&(_, &link)| link == (from, to, recurrent))
        .map(|(index, _)| index)
        .collect()
}

pub(super) fn fresh() -> Shape {
    deep(0)
}

pub(super) fn deep(n: usize) -> Shape {
    let mut shape = around_hidden((1..=n).map(|depth| (FIRST_HIDDEN_ID - 1 + depth, depth, None)));
    let (pitch, thrust) = (n + 1, n + 2);
    shape.links.extend(every_sense_to(0));
    shape
        .links
        .extend((1..=n).map(|depth| (Source::Neuron(depth), depth - 1, false)));
    if n > 0 {
        shape.links.push((Source::Sensor(0), n, false));
    }
    shape.links.extend(every_sense_to(pitch));
    shape.links.extend(every_sense_to(thrust));
    shape
}

pub(super) fn wide(n: usize) -> Shape {
    let mut shape = around_hidden((0..n).map(|nth| (FIRST_HIDDEN_ID + nth, 1, None)));
    let (pitch, thrust) = (n + 1, n + 2);
    shape.links.extend(every_sense_to(0));
    for hidden in 1..=n {
        shape.links.push((Source::Neuron(hidden), 0, false));
        shape
            .links
            .push((Source::Sensor(hidden % SENSE_COUNT), hidden, false));
    }
    shape.links.extend(every_sense_to(pitch));
    shape.links.extend(every_sense_to(thrust));
    shape
}

pub(super) fn tangled() -> Shape {
    let mut shape = around_hidden([(3, 1, None), (4, 2, None)].into_iter());
    let (yaw, near, far, pitch, thrust) = (0, 1, 2, 3, 4);
    shape.links.extend(every_sense_to(yaw));
    shape.links.extend([
        (Source::Neuron(near), yaw, false),
        (Source::Sensor(0), near, false),
        (Source::Neuron(far), near, false),
        (Source::Bias, near, false),
        (Source::Neuron(near), near, true),
        (Source::Sensor(3), far, false),
        (Source::Neuron(near), far, true),
        (Source::Neuron(near), yaw, false),
    ]);
    shape.links.extend(every_sense_to(pitch));
    shape.links.push((Source::Neuron(yaw), pitch, true));
    shape.links.extend(every_sense_to(thrust));
    shape
}

pub(super) fn looped(n: usize) -> Shape {
    let mut shape = deep(n);
    shape.links.push((Source::Neuron(1), 2, true));
    shape
}

pub(super) fn reciprocal() -> Shape {
    let mut shape = fresh();
    let (yaw, thrust) = (output(&shape, 0), output(&shape, 2));
    shape.links.extend([
        (Source::Neuron(yaw), thrust, true),
        (Source::Neuron(thrust), yaw, true),
    ]);
    shape
}

pub(super) fn senseless() -> Shape {
    let mut shape = fresh();
    shape.sensors.clear();
    shape.links = (0..CONTROL_COUNT)
        .map(|control| (Source::Bias, output(&shape, control), false))
        .collect();
    shape
}

pub(super) fn plan(shape: &Shape) -> BodyPlan {
    let roots = shape
        .neurons
        .iter()
        .filter(|(_, _, control)| control.is_some())
        .count();
    BodyPlan {
        genes: shape.links.len() + roots,
        sensors: shape.sensors.clone(),
        neurons: shape
            .neurons
            .iter()
            .map(|&(id, depth, control)| Neuron {
                id,
                depth,
                control,
                weight: 0.5,
                value: 0.5,
            })
            .collect(),
        links: shape
            .links
            .iter()
            .map(|&(from, to, recurrent)| Link {
                from,
                to,
                weight: 0.5,
                recurrent,
            })
            .collect(),
    }
}

pub(super) fn grown(genes: usize, recurrent: usize) -> BodyPlan {
    const LAYERS: usize = 3;
    const GENES_PER_HIDDEN: usize = 2;
    let spare = genes
        .checked_sub(FRESH_GENES + recurrent)
        .filter(|&spare| spare >= LAYERS * GENES_PER_HIDDEN)
        .expect("room for three layers");
    let mut shape = fresh();
    let mut latest = [0; LAYERS + 1];
    let hidden = spare / GENES_PER_HIDDEN;
    for nth in 0..hidden {
        let depth = 1 + nth % LAYERS;
        let neuron = shape.neurons.len();
        let parent = match depth {
            1 => nth % CONTROL_COUNT,
            _ => latest[depth - 1],
        };
        latest[depth] = neuron;
        shape.neurons.push((FIRST_HIDDEN_ID + nth, depth, None));
        shape.links.push((Source::Neuron(neuron), parent, false));
        shape
            .links
            .push((Source::Sensor(nth % SENSE_COUNT), neuron, false));
    }
    if spare % GENES_PER_HIDDEN == 1 {
        shape.links.push((Source::Bias, CONTROL_COUNT, false));
    }
    for nth in 0..recurrent {
        let from = CONTROL_COUNT + nth % hidden;
        let to = CONTROL_COUNT + (7 * nth + 3) % hidden;
        shape.links.push((Source::Neuron(from), to, true));
    }
    let plan = plan(&shape);
    assert_eq!(plan.genes, genes);
    plan
}

pub(super) fn rest(abyss: &mut Abyss) {
    let still = vec![[0.0; CONTROL_COUNT]; abyss.creatures.len()];
    abyss.advance(&still);
}

pub(super) fn strike_that_catches_at_once(abyss: &mut Abyss) {
    for creature in &mut abyss.creatures {
        (creature.pos, creature.vel) = (BOX / 2.0, Vec3::ZERO);
    }
    let prey = &mut abyss.creatures[0];
    (prey.pos, prey.yaw, prey.pitch) = (Vec3::new(952.0, 295.0, 270.0), 0.0, 0.0);
    let [striker, parked] = &mut abyss.anglers[..] else {
        panic!("the abyss has two anglers");
    };
    (striker.pos, striker.yaw, striker.pitch) = (Vec3::new(930.0, 270.0, 270.0), 0.0, 0.0);
    (striker.state, striker.ticks, striker.lunge) = (AnglerState::Cruising, 0, None);
    (parked.pos, parked.state, parked.ticks) =
        (Vec3::new(40.0, 500.0, 40.0), AnglerState::Digesting, 0);
    rest(abyss);
}

pub(super) fn mean_genome(population: &Population<f32>) -> f32 {
    let brains = population.species();
    let genes: usize = brains.iter().map(|brain| brain.ann().genome().len()).sum();
    genes as f32 / brains.len() as f32
}

pub(super) fn grown_population(brains: usize, mean_genes: usize, seed: u64) -> Population<f32> {
    const MOST_EVOLUTIONS: usize = 500;
    let mut population = Population::with_seed(brains, SENSE_COUNT, CONTROL_COUNT, seed);
    let mut evolutions = 0;
    while mean_genome(&population) < mean_genes as f32 {
        assert!(
            evolutions < MOST_EVOLUTIONS,
            "the brains did not reach {mean_genes} genes in {MOST_EVOLUTIONS} evolutions"
        );
        for brain in population.species_mut() {
            brain.fitness = brain.ann().genome().len() as f32;
        }
        population.evolve();
        evolutions += 1;
    }
    population
}
