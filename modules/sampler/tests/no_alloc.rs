use std::sync::Arc;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_mod_sampler::Sampler;
use lp_module::{Block, Init, NoteOn, ParamBlock, Sample, SampleInit, SampleMode, Source, Stereo};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

fn init(mode: SampleMode, channels: u8) -> Init {
    let pcm: Vec<f32> = (0..8_000_u16).map(|value| f32::from(value % 200) / 100.0 - 1.0).collect();
    let sample = Sample::new(Arc::new(pcm), channels).expect("whole frames");
    let slices: Arc<[u32]> = Arc::from([0, 900, 2_000]);
    Init { sample_rate: 48_000.0, sample: Some(SampleInit { sample, mode, slices, reversed: 0 }) }
}

#[test]
fn playing_never_allocates_in_any_mode() {
    let positions = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    let modes = [SampleMode::Pitched { root: 60 }, SampleMode::Sliced, SampleMode::Sliced];
    let (mut l, mut r) = ([0.0; 16], [0.0; 16]);
    let ctx = Block { frames: 16, tempo_cbpm: 12_000, tick: 0, playing: true };
    for (mode, channels) in modes.into_iter().zip([1, 2, 2]) {
        let mut shared = Sampler::build(&init(mode, channels));
        let mut voice = <Sampler as Source>::Voice::default();
        let mut sounded = false;
        for position in positions {
            let values = vec![position; Sampler::DESCRIPTOR.params.len()];
            assert_no_alloc(|| {
                let params = ParamBlock { start: &values, end: &values };
                for legato in [false, true] {
                    let note = NoteOn { pitch: 37.0, velocity: 1.0, accent: 0.5, legato, seed: 1 };
                    Sampler::note_on(&mut voice, &shared, &note, &params);
                    for _ in 0..500 {
                        Sampler::update(&mut shared, &ctx, &params);
                        let mut out = Stereo { l: &mut l, r: &mut r };
                        Sampler::render(&mut voice, &shared, &ctx, &params, &mut out);
                        sounded |= l.iter().any(|x| *x != 0.0);
                    }
                    Sampler::note_off(&mut voice);
                }
            });
        }
        assert!(sounded, "{mode:?} was measured in silence");
    }
}
