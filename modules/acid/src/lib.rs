#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod envelopes;
mod filters;
mod ladder;
mod oscillator;
mod params;
#[cfg(test)]
mod reference;
mod tables;
#[cfg(test)]
mod tests;
mod voice;
mod wide;

use alloc::boxed::Box;

use lp_module::{Block, Descriptor, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use oscillator::Waves;
use params::Settings;
use tables::WaveTable;
use voice::Moving;
pub use voice::Voice;

#[derive(Debug)]
pub struct Acid;

pub struct Shared {
    sample_rate: f32,
    waves: Box<Waves>,
}

impl Source for Acid {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    type Shared = Shared;
    type Voice = Voice;

    fn build(init: &Init) -> Shared {
        let waves = Waves { saw: WaveTable::saw(), square: WaveTable::square() };
        Shared { sample_rate: init.sample_rate, waves: Box::new(waves) }
    }

    fn update(_shared: &mut Shared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut Voice, shared: &Shared, note: &NoteOn, params: &ParamBlock) {
        if let Some(settings) = Settings::read(params.end) {
            voice.note_on(note, &settings, shared.sample_rate);
        }
    }

    fn note_off(voice: &mut Voice) {
        voice.note_off();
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
        if !voice.is_started() {
            return Status::Silent;
        }
        let mut sounding = false;
        for (out, params) in out.sub_blocks().zip(params.sub_blocks()) {
            let (Some(from), Some(to)) = (Settings::read(params.start), Settings::read(params.end))
            else {
                return Status::Silent;
            };
            let audible = voice.render(&shared.waves, &Moving { from, to }, out.l);
            out.r.copy_from_slice(out.l);
            sounding |= audible;
            if !audible {
                break;
            }
        }
        if sounding { Status::Active } else { Status::Silent }
    }
}
