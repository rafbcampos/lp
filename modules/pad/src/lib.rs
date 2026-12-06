#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod ensemble;
mod params;
mod registration;
#[cfg(test)]
mod tests;
mod voice;

use alloc::boxed::Box;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use ensemble::{Ensemble, Lfo};
use params::Settings;
pub use voice::Voice;

#[derive(Debug)]
pub struct Pad;

#[derive(Debug, Clone)]
pub struct Shared {
    sample_rate: f32,
    lfo: Lfo,
    next_lfo: Lfo,
    ensemble: Box<Ensemble>,
}

impl Source for Pad {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        Shared {
            sample_rate: init.sample_rate,
            lfo: Lfo::default(),
            next_lfo: Lfo::default(),
            ensemble: Box::default(),
        }
    }

    fn update(shared: &mut Shared, ctx: &Block, _params: &ParamBlock) {
        shared.lfo = shared.next_lfo;
        shared.next_lfo = shared.lfo.advanced(ctx.frames);
    }

    fn note_on(voice: &mut Voice, _shared: &Shared, note: &NoteOn, _params: &ParamBlock) {
        if note.legato {
            voice.move_to(note.pitch);
        } else {
            voice.start(note.pitch);
        }
    }

    fn note_off(_voice: &mut Voice) {}

    fn render(
        voice: &mut Voice,
        shared: &Shared,
        _ctx: &Block,
        params: &ParamBlock,
        out: &mut Stereo,
    ) -> Status {
        out.l.fill(0.0);
        out.r.fill(0.0);
        if !voice.is_started() {
            return Status::Silent;
        }
        for (mut out, params) in out.sub_blocks().zip(params.sub_blocks()) {
            let Some(settings) = Settings::read(params.end) else { return Status::Silent };
            voice.render(&settings, shared.sample_rate, &mut out);
        }
        Status::Active
    }

    const POST: bool = true;

    fn post(shared: &mut Shared, _ctx: &Block, params: &ParamBlock, io: &mut Stereo) -> Status {
        let mut lfo = shared.lfo;
        for (piece, params) in io.sub_blocks().zip(params.sub_blocks()) {
            let Some(settings) = Settings::read(params.end) else { return Status::Silent };
            shared.ensemble.process(lfo, settings.ensemble, settings.depth, piece.l, piece.r);
            lfo = lfo.advanced(piece.l.len());
        }
        shared.ensemble.status()
    }
}
