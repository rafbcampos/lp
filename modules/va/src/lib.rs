#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod params;
#[cfg(test)]
mod tests;
mod voice;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, Source, Status, Stereo};

pub use voice::Voice;

#[derive(Debug)]
pub struct Va;

#[derive(Debug, Clone, Copy)]
pub struct Shared {
    sample_rate: f32,
    downsampler: voice::Downsampler,
}

impl Source for Va {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        Shared { sample_rate: init.sample_rate, downsampler: voice::downsampler() }
    }

    fn update(_shared: &mut Shared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut Voice, shared: &Shared, note: &NoteOn, _params: &ParamBlock) {
        if note.legato {
            voice.move_to(note.pitch);
        } else {
            voice.start(note.pitch, note.seed, &shared.downsampler);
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
        let (Some(start), Some(end)) = (voice.read(params.start), voice.read(params.end)) else {
            return Status::Silent;
        };
        let mut from = &start;
        for mut out in out.sub_blocks() {
            voice.render(shared.sample_rate, from, &end, &mut out);
            from = &end;
        }
        Status::Active
    }
}
