#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

mod analog_kick;
mod analog_snare;
mod clap;
mod decay;
mod hat;
mod params;
mod percussion;
mod random;
#[cfg(test)]
mod reference;
mod synth_kick;
mod synth_snare;
#[cfg(test)]
mod tests;
mod voice;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use params::Settings;
pub use voice::Voice;

#[derive(Debug)]
pub struct Drum;

#[derive(Debug, Clone, Copy)]
pub struct Shared {
    sample_rate: f32,
}

impl Source for Drum {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        Shared { sample_rate: init.sample_rate }
    }

    fn update(_shared: &mut Shared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut Voice, shared: &Shared, note: &NoteOn, params: &ParamBlock) {
        if note.legato {
            voice.move_to(note.pitch);
        } else if let Some(settings) = Settings::read(params.end) {
            voice.hit(note, settings.model, shared.sample_rate);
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
        let Some(settings) = Settings::read(params.end) else { return Status::Silent };
        let mut sounding = false;
        for out in out.sub_blocks() {
            sounding = voice.render(&settings, shared.sample_rate, out.l);
            out.r.copy_from_slice(out.l);
        }
        if sounding { Status::Active } else { Status::Silent }
    }
}
