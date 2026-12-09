use fluffy_penguin::activation::{DEFAULT_ALPHA, isrlu, isru};

#[derive(Clone, Copy)]
pub struct HandBrain<const SENSES: usize, const CONTROLS: usize>(pub [[f32; SENSES]; CONTROLS]);

impl<const SENSES: usize, const CONTROLS: usize> HandBrain<SENSES, CONTROLS> {
    pub fn controls(&self, senses: &[f32]) -> [f32; CONTROLS] {
        assert_eq!(senses.len(), SENSES);
        self.0.map(|row| {
            let sum: f32 = row
                .iter()
                .zip(senses)
                .map(|(w, &sense)| isrlu(sense, DEFAULT_ALPHA) * w)
                .sum();
            isru(sum, DEFAULT_ALPHA)
        })
    }
}

mod tests {
    use super::*;
    use fluffy_penguin::cge::{Allele, Network};

    const SENSES: usize = 4;
    const CONTROLS: usize = 3;

    fn input_weights_and_output_weights(
        network: &Network<f32>,
    ) -> ([[f32; SENSES]; CONTROLS], [f32; CONTROLS]) {
        let (mut inputs, mut outputs) = ([[f32::NAN; SENSES]; CONTROLS], [f32::NAN; CONTROLS]);
        let mut control = 0;
        for node in network.genome() {
            match node.allele() {
                Allele::Neuron { id } => {
                    control = id;
                    outputs[id] = node.weight();
                }
                Allele::Input { label } => inputs[control][label] = node.weight(),
                other => panic!("a fresh network has no {other:?}"),
            }
        }
        (inputs, outputs)
    }

    #[test]
    fn a_hand_brain_computes_what_a_fresh_engine_network_computes() {
        for _ in 0..20 {
            let mut network = Network::new(SENSES, CONTROLS);
            let (inputs, outputs) = input_weights_and_output_weights(&network);
            let brain = HandBrain(inputs);
            for senses in [
                [0.0, 0.0, 0.0, 0.0],
                [1.0, -1.0, 0.5, -0.25],
                [-3.0, 2.0, 0.0, 7.5],
            ] {
                network.update_input(&senses);
                let engine = network.evaluate();
                let hand = brain.controls(&senses);
                let scaled: Vec<f32> = (0..CONTROLS).map(|c| hand[c] * outputs[c]).collect();
                assert_eq!(engine, scaled);
            }
        }
    }

    #[test]
    fn each_control_reads_its_own_row() {
        let isru3 = 3.0 / 10.0_f32.sqrt();
        for control in 0..CONTROLS {
            for sense in 0..SENSES {
                let mut weights = [[0.0; SENSES]; CONTROLS];
                weights[control][sense] = 3.0;
                for lit in 0..SENSES {
                    let mut senses = [0.0; SENSES];
                    senses[lit] = 1.0;
                    let out = HandBrain(weights).controls(&senses);
                    for (i, v) in out.iter().enumerate() {
                        let want = if i == control && lit == sense {
                            isru3
                        } else {
                            0.0
                        };
                        assert!(
                            (v - want).abs() < 1e-5,
                            "control {control} sense {sense} lit {lit} output {i}: {v}"
                        );
                    }
                }
            }
        }
    }
}
