use crate::minds::abyss::{CONTROL_COUNT, SENSE_COUNT};
use crate::minds::body::{Shape, Source};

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
