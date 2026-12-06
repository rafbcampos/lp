use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use lp_mod_string::PhysicalModel;
use lp_module::{Block, Init, NoteOn, ParamBlock, Source, Stereo};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

#[test]
fn playing_never_allocates() {
    let positions = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0];
    let mut shared = PhysicalModel::build(&Init::at(48_000.0));
    let mut voice = <PhysicalModel as Source>::Voice::default();
    let (mut l, mut r) = ([0.0; 16], [0.0; 16]);
    let ctx = Block { frames: 16, tempo_cbpm: 12_000, tick: 0, playing: true };
    for position in positions {
        let values = vec![position; PhysicalModel::DESCRIPTOR.params.len()];
        assert_no_alloc(|| {
            let params = ParamBlock { start: &values, end: &values };
            for legato in [false, true] {
                let note = NoteOn { pitch: 48.0, velocity: 1.0, accent: 0.5, legato, seed: 1 };
                PhysicalModel::note_on(&mut voice, &shared, &note, &params);
                for _ in 0..500 {
                    PhysicalModel::update(&mut shared, &ctx, &params);
                    let mut out = Stereo { l: &mut l, r: &mut r };
                    PhysicalModel::render(&mut voice, &shared, &ctx, &params, &mut out);
                }
                PhysicalModel::note_off(&mut voice);
            }
        });
    }
}
