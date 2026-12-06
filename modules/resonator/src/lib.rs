#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod modal;
mod params;
mod part;
#[cfg(test)]
mod reference;
mod string;
mod tables;
#[cfg(test)]
mod tests;
mod units;

use lp_dsp::math;
use lp_module::{Block, Descriptor, Effect, Init, MAX_SUB_BLOCK, ParamBlock, Status, Stereo};

use mi_plaits_dsp::utils::filter::DcBlocker;
use modal::Modal;
use params::Settings;

use part::{Gate, Model, Part, Performance};

const OUTPUT_DC_BLOCKER_HZ: f32 = 10.0;
const SAMPLE_RATE: f32 = 48_000.0;
const PLATE_TRIM: f32 = 1.5;
const ONE_STRING_TRIM: f32 = 2.24;
const PLATE_OUTPUT: f32 = 0.82;
const STRINGS_OUTPUT: f32 = 0.42;
const ONE_STRING_OUTPUT: f32 = 0.5;
const INAUDIBLE: f32 = 1.0e-5;
const QUIET_FRAMES: f32 = 6_848.0;
const DB_AT_DECAY_TIME: f32 = 60.0;
const PEAKS_OVER_LEVEL_DB: f32 = 20.0;
const SLOWER_THAN_PROMISED: f32 = 1.25;

#[derive(Debug)]
pub struct Resonator {
    part: Part,
    gate: Gate,
    dc_blockers: [DcBlocker; 2],
    level: f32,
    quiet_frames: f32,
    idle: bool,
}

impl Resonator {
    fn process_sub_block(&mut self, params: &ParamBlock, io: &mut Stereo) -> Status {
        let fed = io.l.iter().chain(io.r.iter()).any(|x| *x != 0.0);
        let settings = Settings::read(params.end);
        let (Some(settings), true) = (settings, fed || !self.idle) else {
            io.l.fill(0.0);
            io.r.fill(0.0);
            return Status::Silent;
        };
        self.idle = false;
        let mut buffer = [0.0; MAX_SUB_BLOCK];
        let input = buffer.split_at_mut(io.l.len()).0;
        for (x, (l, r)) in input.iter_mut().zip(io.l.iter().zip(io.r.iter())) {
            *x = f32::midpoint(*l, *r);
        }
        self.gate.process(input);
        let trim = level_trim(settings.performance.model);
        self.part.process(&settings.performance, trim, input, io.l, io.r);
        let [left_blocker, right_blocker] = &mut self.dc_blockers;
        left_blocker.process(io.l);
        right_blocker.process(io.r);
        let peak = widen(settings.width, output_gain(settings.performance.model), io);
        let frames = math::from_usize(io.l.len());
        let decay_frames = slowest_decay_frames(&settings.performance);
        let fall = math::db_to_gain(-DB_AT_DECAY_TIME * frames / decay_frames);
        self.level = peak.max(self.level * fall);
        if fed {
            self.quiet_frames = 0.0;
            return Status::Active;
        }
        self.quiet_frames = if peak < INAUDIBLE { self.quiet_frames + frames } else { 0.0 };
        let still_to_wait = QUIET_FRAMES - self.quiet_frames;
        if still_to_wait <= 0.0 {
            self.reset();
            return Status::Silent;
        }
        let db = 20.0 * math::log10(self.level.max(INAUDIBLE) / INAUDIBLE) + PEAKS_OVER_LEVEL_DB;
        let falling = db / DB_AT_DECAY_TIME * decay_frames * SLOWER_THAN_PROMISED;
        Status::Tail(u32::try_from(math::to_usize(falling + still_to_wait)).unwrap_or(u32::MAX))
    }
}

fn slowest_decay_frames(performance: &Performance) -> f32 {
    match performance.model {
        Model::Modal => {
            Modal::slowest_decay_frames(performance.frequency(), performance.patch.damping)
        }
        Model::Strings | Model::String => (0..performance.model.strings())
            .map(|string| string::String::rt60_frames(performance.string_damping(string)))
            .fold(part::input_blocker_fall_frames(), f32::max),
    }
}

fn level_trim(model: Model) -> f32 {
    match model {
        Model::Modal => PLATE_TRIM,
        Model::Strings => 1.0,
        Model::String => ONE_STRING_TRIM,
    }
}

fn output_gain(model: Model) -> f32 {
    match model {
        Model::Modal => PLATE_OUTPUT,
        Model::Strings => STRINGS_OUTPUT,
        Model::String => ONE_STRING_OUTPUT,
    }
}

fn output_dc_blocker() -> DcBlocker {
    let mut blocker = DcBlocker::default();
    blocker.init(1.0 - OUTPUT_DC_BLOCKER_HZ / SAMPLE_RATE);
    blocker
}

fn widen(width: f32, gain: f32, io: &mut Stereo) -> f32 {
    let mut peak = 0.0_f32;
    for (l, r) in io.l.iter_mut().zip(io.r.iter_mut()) {
        let middle = f32::midpoint(*l, *r);
        let side = (*l - *r) * 0.5 * width;
        *l = (middle + side) * gain;
        *r = (middle - side) * gain;
        peak = peak.max(l.abs()).max(r.abs());
    }
    peak
}

impl Effect for Resonator {
    const DESCRIPTOR: &'static Descriptor = &params::DESCRIPTOR;

    fn build(_init: &Init) -> Self {
        Self {
            part: Part::new(),
            gate: Gate::default(),
            dc_blockers: [output_dc_blocker(), output_dc_blocker()],
            level: 0.0,
            quiet_frames: 0.0,
            idle: true,
        }
    }

    fn reset(&mut self) {
        self.part.init();
        self.gate = Gate::default();
        self.dc_blockers = [output_dc_blocker(), output_dc_blocker()];
        self.level = 0.0;
        self.quiet_frames = 0.0;
        self.idle = true;
    }

    fn process(
        &mut self,
        _ctx: &Block,
        params: &ParamBlock,
        io: &mut Stereo,
        _sidechain: Option<(&[f32], &[f32])>,
    ) -> Status {
        let mut status = Status::Silent;
        for (mut io, params) in io.sub_blocks().zip(params.sub_blocks()) {
            status = self.process_sub_block(&params, &mut io);
        }
        status
    }
}
