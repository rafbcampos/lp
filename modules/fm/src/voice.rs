// The operator wiring follows `fm_engine.rs` of mi-plaits-dsp (MIT, Oliver
// Rockstedt), itself a port of `plaits/dsp/engine/fm_engine.cc`, Copyright 2016
// Emilie Gillet, MIT licence. See PROVENANCE.md.

use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_module::Stereo;
use mi_plaits_dsp::downsampler::Downsampler;
use mi_plaits_dsp::engine::note_to_frequency;
use mi_plaits_dsp::oscillator::sine_oscillator::sine_pm;
use mi_plaits_dsp::resources::fm::LUT_FM_FREQUENCY_QUANTIZER;
use mi_plaits_dsp::utils::parameter_interpolator::ParameterInterpolator;
use mi_plaits_dsp::utils::{interpolate, one_pole};

use crate::params::Settings;

pub(crate) const A0_HZ: f32 = 55.0;

const OVERSAMPLING: usize = 4;
const OVERSAMPLING_SEMITONES: f32 = 24.0;
const RATIO_TABLE_SPAN: f32 = 128.0;
const TAMING_FROM_NOTE: f32 = 62.0;
const TAMING_PER_SEMITONE: f32 = 0.025;
const FEEDBACK_SMOOTHING: f32 = 0.05;
const SUB_MODULATION: f32 = 0.25;
const ROUGHNESS_DEPTH: f32 = 0.25;
const CHAOS_DEPTH: f32 = 0.5;
const PHASE_SPAN: f32 = 4_294_967_296.0;
const HIGHEST_NOTE: f32 = 140.0;
const COUPLING_POLE: f32 = 0.9995;
const SPREAD_RATIO: f32 = 1.005_793;
const QUARTER_CYCLE: u32 = 1 << 30;

#[derive(Debug, Clone, Copy, Default)]
pub struct Voice {
    started: bool,
    fresh: bool,
    pitch: f32,
    velocity: f32,
    carrier_phase: u32,
    modulator_phase: u32,
    sub_phase: u32,
    previous_carrier_frequency: f32,
    previous_modulator_frequency: f32,
    previous_amount: f32,
    previous_roughness: f32,
    previous_chaos: f32,
    previous_sample: f32,
    carrier_fir: f32,
    sub_fir: f32,
    wide: Wide,
    coupling: [Coupling; 2],
}

#[derive(Debug, Clone, Copy, Default)]
struct Coupling {
    previous_in: f32,
    previous_out: f32,
}

impl Coupling {
    fn pass(&mut self, x: f32) -> f32 {
        let y = x - self.previous_in + COUPLING_POLE * self.previous_out;
        self.previous_in = x;
        self.previous_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Wide {
    sounding: bool,
    phase: u32,
    fir: f32,
}

struct Targets {
    carrier_frequency: f32,
    modulator_frequency: f32,
    amount: f32,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    pub(crate) fn start(&mut self, pitch: f32, velocity: f32) {
        *self = Self { started: true, fresh: true, velocity, ..Self::default() };
        self.move_to(pitch);
    }

    pub(crate) fn move_to(&mut self, pitch: f32) {
        self.pitch = pitch.min(HIGHEST_NOTE);
    }

    fn targets(&self, a0: f32, settings: &Settings) -> Targets {
        let note = self.pitch - OVERSAMPLING_SEMITONES;
        let ratio =
            interpolate(&LUT_FM_FREQUENCY_QUANTIZER, settings.ratio_position, RATIO_TABLE_SPAN);
        let modulator_note = note + ratio;
        let modulator_frequency = note_to_frequency(modulator_note, a0).clamp(0.0, 0.5);
        let taming =
            (1.0 - (modulator_note - TAMING_FROM_NOTE) * TAMING_PER_SEMITONE).clamp(0.0, 1.0);
        let timbre = settings.amount * (1.0 - settings.touch * (1.0 - self.velocity));
        Targets {
            carrier_frequency: note_to_frequency(note, a0),
            modulator_frequency,
            amount: 2.0 * timbre * timbre * taming * taming,
        }
    }

    pub(crate) fn render(&mut self, a0: f32, start: &Settings, end: &Settings, out: &mut Stereo) {
        let frames = out.l.len();
        let targets = self.targets(a0, end);
        if self.fresh {
            self.previous_carrier_frequency = targets.carrier_frequency;
            self.previous_modulator_frequency = targets.modulator_frequency;
            self.previous_amount = targets.amount;
            self.previous_roughness = start.roughness;
            self.previous_chaos = start.chaos;
            self.fresh = false;
        }
        let wide = start.width > 0.0 || end.width > 0.0;
        if wide && !self.wide.sounding {
            let phase = self.carrier_phase.wrapping_add(QUARTER_CYCLE);
            self.wide = Wide { sounding: true, phase, fir: self.carrier_fir };
        }
        self.wide.sounding = wide;
        let mut carrier_frequency = ParameterInterpolator::new(
            &mut self.previous_carrier_frequency,
            targets.carrier_frequency,
            frames,
        );
        let mut modulator_frequency = ParameterInterpolator::new(
            &mut self.previous_modulator_frequency,
            targets.modulator_frequency,
            frames,
        );
        let mut amount =
            ParameterInterpolator::new(&mut self.previous_amount, targets.amount, frames);
        let mut roughness =
            ParameterInterpolator::new(&mut self.previous_roughness, end.roughness, frames);
        let mut chaos = ParameterInterpolator::new(&mut self.previous_chaos, end.chaos, frames);
        let mut sub_level = Ramp::new(start.sub, end.sub, frames);
        let mut side = Ramp::new(start.width, end.width, frames);
        let mut balance = Ramp::new(balance(start.width), balance(end.width), frames);
        let mut carrier_out = Downsampler::new(&mut self.carrier_fir);
        let mut sub_out = Downsampler::new(&mut self.sub_fir);
        let mut wide_out = Downsampler::new(&mut self.wide.fir);
        for (l, r) in out.l.iter_mut().zip(out.r.iter_mut()) {
            let amount = amount.next();
            let roughness = roughness.next();
            let chaos = chaos.next();
            let phase_feedback = CHAOS_DEPTH * chaos * chaos;
            let modulator_feedback = ROUGHNESS_DEPTH * roughness * roughness;
            let frequency = carrier_frequency.next();
            let modulator_frequency = modulator_frequency.next();
            let carrier_increment = increment(frequency);
            let wide_increment = increment(frequency * SPREAD_RATIO);
            for j in 0..OVERSAMPLING {
                self.modulator_phase = self.modulator_phase.wrapping_add(increment(
                    modulator_frequency * (1.0 + self.previous_sample * phase_feedback),
                ));
                self.carrier_phase = self.carrier_phase.wrapping_add(carrier_increment);
                self.sub_phase = self.sub_phase.wrapping_add(carrier_increment >> 1);
                let modulator =
                    sine_pm(self.modulator_phase, modulator_feedback * self.previous_sample);
                let carrier = sine_pm(self.carrier_phase, amount * modulator);
                let sub = sine_pm(self.sub_phase, amount * carrier * SUB_MODULATION);
                one_pole(&mut self.previous_sample, carrier, FEEDBACK_SMOOTHING);
                carrier_out.accumulate(j, carrier);
                sub_out.accumulate(j, sub);
                if wide {
                    self.wide.phase = self.wide.phase.wrapping_add(wide_increment);
                    wide_out.accumulate(j, sine_pm(self.wide.phase, amount * modulator));
                }
            }
            let sub = sub_out.read() * sub_level.advance();
            let carrier = carrier_out.read();
            let [left, right] = &mut self.coupling;
            if wide {
                let side = side.advance() * wide_out.read();
                let balance = balance.advance();
                *l = left.pass((carrier + side) * balance + sub);
                *r = right.pass((carrier - side) * balance + sub);
            } else {
                *l = left.pass(carrier + sub);
                *r = *l;
            }
        }
        drop((carrier_out, wide_out));
        if !wide {
            let [left, right] = &mut self.coupling;
            *right = *left;
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a phase increment is a share of one cycle, between 0 and 1, scaled to 32 bits"
)]
fn increment(frequency: f32) -> u32 {
    (PHASE_SPAN * frequency) as u32
}

fn balance(width: f32) -> f32 {
    1.0 / math::sqrt(1.0 + width * width)
}
