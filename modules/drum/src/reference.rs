extern crate std;

use std::sync::{Mutex, PoisonError};
use std::vec;
use std::vec::Vec;

use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::drums::analog_snare_drum::AnalogSnareDrum;
use mi_plaits_dsp::drums::hihat::{Hihat, NoiseType, VcaType};
use mi_plaits_dsp::drums::synthetic_bass_drum::SyntheticBassDrum;
use mi_plaits_dsp::drums::synthetic_snare_drum::SyntheticSnareDrum;
use mi_plaits_dsp::utils::random;

use crate::analog_snare::{self, AnalogSnare};
use crate::hat::{self, Hat};
use crate::random::Random;
use crate::synth_kick::{self, SynthKick};
use crate::synth_snare::{self, SynthSnare};

const FS: f32 = 48_000.0;
const FRAMES: usize = 24_000;
const SEED: u32 = 0x5EED;

static SHARED_GENERATOR: Mutex<()> = Mutex::new(());

fn block_lengths() -> impl Iterator<Item = usize> {
    (0..).map(|block| 1 + (block * 7) % MAX_SUB_BLOCK)
}

fn in_blocks(mut render: impl FnMut(bool, &mut [f32])) -> Vec<f32> {
    let mut out = vec![0.0; FRAMES];
    let mut from = 0;
    for length in block_lengths() {
        if from >= FRAMES {
            break;
        }
        let to = (from + length).min(FRAMES);
        render(from == 0, &mut out[from..to]);
        from = to;
    }
    out
}

fn with_the_source_generator_at(state: u32, render: impl FnOnce() -> Vec<f32>) -> Vec<f32> {
    let _only_user = SHARED_GENERATOR.lock().unwrap_or_else(PoisonError::into_inner);
    random::seed(state);
    render()
}

fn assert_identical(ours: &[f32], source: &[f32], what: &str) {
    assert!(source.iter().any(|x| x.abs() > 1.0e-3), "{what}: the source is silent");
    let first = ours.iter().zip(source).position(|(a, b)| a.to_bits() != b.to_bits());
    assert_eq!(first, None, "{what}: first difference at frame {first:?}");
}

const SETTINGS: [[f32; 4]; 6] = [
    [0.0, 0.0, 0.0, 0.0],
    [0.5, 0.5, 0.5, 0.5],
    [1.0, 1.0, 1.0, 1.0],
    [0.2, 0.9, 0.7, 0.1],
    [0.8, 0.3, 0.05, 0.95],
    [0.65, 0.7, 0.4, 0.6],
];
const F0S: [f32; 3] = [40.0 / FS, 185.0 / FS, 1_200.0 / FS];

#[test]
fn the_synth_kick_renders_the_source_bass_drum_to_the_bit() {
    for [tone, decay, dirtiness, harmonics] in SETTINGS {
        for f0 in F0S {
            let controls = |trigger| synth_kick::Controls {
                trigger,
                accent: 0.8,
                f0,
                tone,
                decay,
                dirtiness,
                fm_envelope_amount: (harmonics * 2.0).min(1.0),
                fm_envelope_decay: (harmonics * 2.0 - 1.0).max(0.0),
            };
            let mut ours = SynthKick::started(FS);
            let mut generator = Random::seeded(SEED);
            let state = generator.state();
            let ours_out = in_blocks(|trigger, out| {
                ours.render(&controls(trigger), &mut generator, out);
            });
            let source_out = with_the_source_generator_at(state, || {
                let mut source = SyntheticBassDrum::new();
                source.init(FS);
                in_blocks(|trigger, out| {
                    let c = controls(trigger);
                    source.render(
                        false,
                        c.trigger,
                        c.accent,
                        c.f0,
                        c.tone,
                        c.decay,
                        c.dirtiness,
                        c.fm_envelope_amount,
                        c.fm_envelope_decay,
                        out,
                    );
                })
            });
            assert_identical(&ours_out, &source_out, "synth kick");
        }
    }
}

#[test]
fn the_analog_snare_renders_the_source_snare_drum_to_the_bit() {
    for [tone, decay, snappy, _] in SETTINGS {
        for f0 in F0S {
            let controls = |trigger| analog_snare::Controls {
                trigger,
                accent: 0.8,
                f0,
                tone,
                decay,
                snappy,
                grit: 0.0,
            };
            let mut ours = AnalogSnare::started(FS);
            let mut generator = Random::seeded(SEED);
            let state = generator.state();
            let ours_out = in_blocks(|trigger, out| {
                ours.render(&controls(trigger), &mut generator, out);
            });
            let source_out = with_the_source_generator_at(state, || {
                let mut source = AnalogSnareDrum::new();
                source.init(FS);
                in_blocks(|trigger, out| {
                    let c = controls(trigger);
                    source.render(false, c.trigger, c.accent, c.f0, c.tone, c.decay, c.snappy, out);
                })
            });
            assert_identical(&ours_out, &source_out, "analog snare");
        }
    }
}

#[test]
fn the_synth_snare_renders_the_source_snare_drum_to_the_bit() {
    for [fm_amount, decay, snappy, _] in SETTINGS {
        for f0 in F0S {
            let controls = |trigger| synth_snare::Controls {
                trigger,
                accent: 0.8,
                f0,
                fm_amount,
                decay,
                snappy,
                grit: 0.0,
            };
            let mut ours = SynthSnare::started(FS);
            let mut generator = Random::seeded(SEED);
            let state = generator.state();
            let ours_out = in_blocks(|trigger, out| {
                ours.render(&controls(trigger), &mut generator, out);
            });
            let source_out = with_the_source_generator_at(state, || {
                let mut source = SyntheticSnareDrum::new();
                source.init(FS);
                in_blocks(|trigger, out| {
                    let c = controls(trigger);
                    source.render(
                        false,
                        c.trigger,
                        c.accent,
                        c.f0,
                        c.fm_amount,
                        c.decay,
                        c.snappy,
                        out,
                    );
                })
            });
            assert_identical(&ours_out, &source_out, "synth snare");
        }
    }
}

#[test]
fn the_hat_renders_the_source_hi_hat_to_the_bit() {
    for [tone, decay, noisiness, _] in SETTINGS {
        for f0 in F0S {
            let controls =
                |trigger| hat::Controls { trigger, accent: 0.8, f0, tone, decay, noisiness };
            let mut ours = Hat::started(FS);
            let mut generator = Random::seeded(SEED);
            let state = generator.state();
            let ours_out = in_blocks(|trigger, out| {
                ours.render_metal(&controls(trigger), &mut generator, out);
            });
            let source_out = with_the_source_generator_at(state, || {
                let mut source = Hihat::new();
                source.init(FS);
                let (mut scratch_1, mut scratch_2) = ([0.0; MAX_SUB_BLOCK], [0.0; MAX_SUB_BLOCK]);
                in_blocks(|trigger, out| {
                    let c = controls(trigger);
                    let frames = out.len();
                    source.render(
                        false,
                        c.trigger,
                        c.accent,
                        c.f0,
                        c.tone,
                        c.decay,
                        c.noisiness,
                        &mut scratch_1[..frames],
                        &mut scratch_2[..frames],
                        out,
                        NoiseType::Square,
                        VcaType::Swing,
                        true,
                        false,
                    );
                })
            });
            assert_identical(&ours_out, &source_out, "hat");
        }
    }
}
