use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_mod_acid::Acid;
use lp_module::{Block, Init, NoteOn, ParamBlock, Source, Stereo};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn playing_never_allocates() {
    let positions = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    let mut shared = Acid::build(&Init::at(48_000.0));
    let mut voice = <Acid as Source>::Voice::default();
    let (mut l, mut r) = ([0.0; 16], [0.0; 16]);
    let ctx = Block { frames: 16, tempo_cbpm: 12_000, tick: 0, playing: true };
    for position in positions {
        let values = vec![position; Acid::DESCRIPTOR.params.len()];
        assert_no_alloc(|| {
            let params = ParamBlock { start: &values, end: &values };
            for (legato, velocity) in [(false, 0.6), (true, 1.0)] {
                let note = NoteOn { pitch: 36.0, velocity, accent: 0.0, legato, seed: 1 };
                Acid::note_on(&mut voice, &shared, &note, &params);
                for _ in 0..500 {
                    Acid::update(&mut shared, &ctx, &params);
                    let mut out = Stereo { l: &mut l, r: &mut r };
                    Acid::render(&mut voice, &shared, &ctx, &params, &mut out);
                }
                Acid::note_off(&mut voice);
            }
        });
    }
}
