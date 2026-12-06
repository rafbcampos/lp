#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod kernel;
mod params;
#[cfg(test)]
mod tests;
mod voice;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, SampleInit, Source, Status, Stereo};

use kernel::Kernel;
use params::Settings;
pub use voice::Voice;

#[derive(Debug)]
pub struct Sampler;

#[derive(Clone)]
pub struct Shared {
    playing: Option<SampleInit>,
    kernel: Kernel,
}

impl core::fmt::Debug for Shared {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Shared").field("playing", &self.playing).finish_non_exhaustive()
    }
}

impl Source for Sampler {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        Shared { playing: init.sample.clone(), kernel: Kernel::new() }
    }

    fn update(_shared: &mut Shared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut Voice, shared: &Shared, note: &NoteOn, params: &ParamBlock) {
        let (Some(playing), Some(settings)) = (&shared.playing, Settings::read(params.end)) else {
            *voice = Voice::default();
            return;
        };
        if note.legato {
            voice.move_to(note.pitch, playing.mode);
        } else {
            voice.start(note.pitch, playing, &settings);
        }
    }

    fn note_off(_voice: &mut Voice) {}

    fn position(voice: &Voice) -> Option<u32> {
        voice.position_now()
    }

    fn render(
        voice: &mut Voice,
        shared: &Shared,
        _ctx: &Block,
        params: &ParamBlock,
        out: &mut Stereo,
    ) -> Status {
        out.l.fill(0.0);
        out.r.fill(0.0);
        let settings = (Settings::read(params.start), Settings::read(params.end));
        let (Some(playing), (Some(start), Some(end))) = (&shared.playing, settings) else {
            *voice = Voice::default();
            return Status::Silent;
        };
        if voice.render(&shared.kernel, &playing.sample, &start, &end, out) {
            Status::Active
        } else {
            Status::Silent
        }
    }
}
