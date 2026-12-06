#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod params;
#[cfg(test)]
mod tests;
mod voice;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use params::Settings;
pub use voice::Voice;

#[derive(Debug)]
pub struct Fm;

#[derive(Debug, Clone, Copy)]
pub struct Shared {
    a0: f32,
}

impl Source for Fm {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        Shared { a0: voice::A0_HZ / init.sample_rate }
    }

    fn update(_shared: &mut Shared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut Voice, _shared: &Shared, note: &NoteOn, _params: &ParamBlock) {
        if note.legato {
            voice.move_to(note.pitch);
        } else {
            voice.start(note.pitch, note.velocity);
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
            let (Some(start), Some(end)) =
                (Settings::read(params.start), Settings::read(params.end))
            else {
                return Status::Silent;
            };
            voice.render(shared.a0, &start, &end, &mut out);
        }
        Status::Active
    }
}
