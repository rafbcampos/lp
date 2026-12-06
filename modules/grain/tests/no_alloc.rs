use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_mod_grain::Grain;
use lp_module::{Block, Effect, Init, ParamBlock, Stereo};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn processing_and_resetting_never_allocate() {
    let mut effect = Grain::build(&Init::at(48_000.0));
    for (position, playing) in [(0.0, true), (0.3, false), (0.7, true), (1.0, false)] {
        let ctx = Block { frames: 16, tempo_cbpm: 12_000, tick: 0, playing };
        let values = vec![position; Grain::DESCRIPTOR.params.len()];
        assert_no_alloc(|| {
            let params = ParamBlock { start: &values, end: &values };
            for block in 0..30_000 {
                let input = if block < 3_000 { 0.5 } else { 0.0 };
                let (mut l, mut r) = ([input; 16], [-input; 16]);
                let mut io = Stereo { l: &mut l, r: &mut r };
                effect.process(&ctx, &params, &mut io, None);
            }
            effect.reset();
        });
    }
}
