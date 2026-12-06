use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_mod_compressor::Compressor;
use lp_module::{Block, Effect, Init, ParamBlock, Stereo};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn processing_and_resetting_never_allocate() {
    let mut effect = Compressor::build(&Init::at(48_000.0));
    let ctx = Block { frames: 16, tempo_cbpm: 12_000, tick: 0, playing: true };
    for position in [0.0, 0.3, 0.7, 1.0] {
        let values = vec![position; Compressor::DESCRIPTOR.params.len()];
        assert_no_alloc(|| {
            let params = ParamBlock { start: &values, end: &values };
            for block in 0..2000 {
                let input = if block < 100 { 0.5 } else { 0.0 };
                let (mut l, mut r) = ([input; 16], [input; 16]);
                let mut io = Stereo { l: &mut l, r: &mut r };
                effect.process(&ctx, &params, &mut io, Some((&[0.4; 16], &[0.1; 16])));
            }
            effect.reset();
        });
    }
}
