// Ported from Open303 by Robin Schmidt (MIT licence, see PROVENANCE.md and credit.toml).

use lp_dsp::ramp::Ramp;
use lp_module::NoteOn;

use crate::envelopes::{AnalogEnvelope, DecayEnvelope, LeakyIntegrator};
use crate::filters::{Biquad, OnePole, QuarterBand};
use crate::ladder::Ladder;
use crate::oscillator::{BlendOscillator, Waves};
use crate::params::Settings;
use crate::wide;

const OVERSAMPLING: usize = 4;
const OVERSAMPLED: f64 = 4.0;

const ACCENT_VELOCITY: f32 = 100.0 / 127.0;
const ACCENT_DECAY_MS: f64 = 200.0;
const NORMAL_RELEASE_MS: f64 = 1.0;
const ACCENT_RELEASE_MS: f64 = 50.0;
const AMP_DECAY_MS: f64 = 1_230.0;
const AMP_SUSTAIN: f64 = 0.0;
const ACCENT_RC_MS: f64 = 15.0;
const SLIDE_TO_TIME_CONSTANT: f64 = 0.2;
const DECLICKER_HZ: f64 = 200.0;
const DECLICKER_GAIN_DB: f64 = -3.010_299_956_639_812;
const PRE_HIGHPASS_HZ: f64 = 44.486;
const POST_HIGHPASS_HZ: f64 = 24.167;
const ALLPASS_HZ: f64 = 14.008;
const NOTCH_HZ: f64 = 7.516_4;
const NOTCH_OCTAVES: f64 = 4.7;
const ENVELOPE_IN_AMP: f64 = 0.45;
const ACCENT_IN_AMP: f64 = 4.0;
const QUIET: f64 = 1.0e-5;

const LOWEST_NOMINAL_CUTOFF: f64 = 313.815_278_605_926_7;
const HIGHEST_NOMINAL_CUTOFF: f64 = 2_394.411_986_817_546;
const OFFSET_FACTOR: f64 = 0.048_292_930_943_553;
const OFFSET_CONSTANT: f64 = 0.294_391_201_442_418;
const LOW_SCALER_FACTOR: f64 = 3.773_996_325_111_173;
const LOW_SCALER_CONSTANT: f64 = 0.736_965_594_166_206;
const HIGH_SCALER_FACTOR: f64 = 4.194_548_788_411_135;
const HIGH_SCALER_CONSTANT: f64 = 0.864_344_900_642_434;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct CutoffSweep {
    pub(crate) cutoff: f64,
    pub(crate) scaler: f64,
    pub(crate) offset: f64,
}

impl CutoffSweep {
    pub(crate) fn of(settings: &Settings) -> Self {
        let cutoff = f64::from(settings.cutoff_hz);
        let e = f64::from(settings.env_mod_percent) / 100.0;
        let c = wide::ln(cutoff / LOWEST_NOMINAL_CUTOFF)
            / wide::ln(HIGHEST_NOMINAL_CUTOFF / LOWEST_NOMINAL_CUTOFF);
        let low = LOW_SCALER_FACTOR * e + LOW_SCALER_CONSTANT;
        let high = HIGH_SCALER_FACTOR * e + HIGH_SCALER_CONSTANT;
        Self {
            cutoff,
            scaler: (1.0 - c) * low + c * high,
            offset: OFFSET_FACTOR * c + OFFSET_CONSTANT,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Voice {
    started: bool,
    base_rate: f64,
    oscillator_hz: f64,
    accent_gain: f64,
    oscillator: BlendOscillator,
    ladder: Ladder,
    pre_highpass: OnePole,
    anti_alias: QuarterBand,
    allpass: OnePole,
    post_highpass: OnePole,
    notch: Biquad,
    declicker: Biquad,
    amp_envelope: AnalogEnvelope,
    main_envelope: DecayEnvelope,
    pitch_slew: LeakyIntegrator,
    accent_rc: LeakyIntegrator,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Moving {
    pub(crate) from: Settings,
    pub(crate) to: Settings,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    fn wake(&mut self, base_rate: f64) {
        let fast = base_rate * OVERSAMPLED;
        *self = Self {
            started: true,
            base_rate,
            oscillator: BlendOscillator::new(fast),
            ladder: Ladder::new(fast),
            pre_highpass: OnePole::highpass(PRE_HIGHPASS_HZ, fast),
            allpass: OnePole::allpass(ALLPASS_HZ, base_rate),
            post_highpass: OnePole::highpass(POST_HIGHPASS_HZ, base_rate),
            notch: Biquad::band_reject(NOTCH_HZ, NOTCH_OCTAVES, base_rate),
            declicker: Biquad::lowpass(DECLICKER_HZ, DECLICKER_GAIN_DB, base_rate),
            amp_envelope: AnalogEnvelope::new(AMP_DECAY_MS, AMP_SUSTAIN, base_rate),
            ..Self::default()
        };
        self.accent_rc.set_time_constant(ACCENT_RC_MS, base_rate);
    }

    pub(crate) fn note_on(&mut self, note: &NoteOn, settings: &Settings, base_rate: f32) {
        let accented = note.accent > 0.0 || note.velocity > ACCENT_VELOCITY;
        if note.legato && self.started {
            self.slide_to(note.pitch, accented, settings);
        } else {
            self.trigger(note.pitch, accented, settings, f64::from(base_rate));
        }
    }

    fn trigger(&mut self, pitch: f32, accented: bool, settings: &Settings, base_rate: f64) {
        if !self.started {
            self.wake(base_rate);
        }
        self.set_accent(accented, settings);
        self.set_pitch(pitch, settings);
        self.pitch_slew.set_state(self.oscillator_hz);
        self.main_envelope.trigger();
        self.amp_envelope.note_on();
    }

    fn slide_to(&mut self, pitch: f32, accented: bool, settings: &Settings) {
        self.set_pitch(pitch, settings);
        self.set_accent(accented, settings);
    }

    fn set_pitch(&mut self, pitch: f32, settings: &Settings) {
        self.oscillator_hz =
            f64::from(settings.tuning_hz) * wide::exp2((f64::from(pitch) - 69.0) / 12.0);
    }

    fn set_accent(&mut self, accented: bool, settings: &Settings) {
        let (gain, decay, release) = if accented {
            (f64::from(settings.accent), ACCENT_DECAY_MS, ACCENT_RELEASE_MS)
        } else {
            (0.0, f64::from(settings.decay_ms), NORMAL_RELEASE_MS)
        };
        self.accent_gain = gain;
        self.main_envelope.set_time_constant(decay, self.base_rate);
        self.amp_envelope.set_release(release, self.base_rate);
    }

    pub(crate) fn note_off(&mut self) {
        if self.started {
            self.amp_envelope.note_off();
        }
    }

    pub(crate) fn render(&mut self, waves: &Waves, moving: &Moving, out: &mut [f32]) -> bool {
        let Moving { from, to } = moving;
        let frames = out.len();
        let (start, end) = (CutoffSweep::of(from), CutoffSweep::of(to));
        let mut cutoff = Ramp::new(wide::narrow(start.cutoff), wide::narrow(end.cutoff), frames);
        let mut scaler = Ramp::new(wide::narrow(start.scaler), wide::narrow(end.scaler), frames);
        let mut offset = Ramp::new(wide::narrow(start.offset), wide::narrow(end.offset), frames);
        let mut blend = Ramp::new(from.waveform, to.waveform, frames);
        self.ladder.set_resonance(f64::from(to.resonance_percent));
        self.pitch_slew
            .set_time_constant(SLIDE_TO_TIME_CONSTANT * f64::from(to.slide_ms), self.base_rate);
        let mut audible = false;
        for sample in out.iter_mut() {
            let sweep = CutoffSweep {
                cutoff: f64::from(cutoff.advance()),
                scaler: f64::from(scaler.advance()),
                offset: f64::from(offset.advance()),
            };
            let (x, amp) = self.tick(waves, &sweep, f64::from(blend.advance()));
            audible |= amp.abs() > QUIET || self.amp_envelope.level() > QUIET;
            *sample = wide::narrow(x);
        }
        if !audible {
            *self = Self::default();
            out.fill(0.0);
        }
        audible
    }

    fn tick(&mut self, waves: &Waves, sweep: &CutoffSweep, blend: f64) -> (f64, f64) {
        let hz = self.pitch_slew.process(self.oscillator_hz);
        self.oscillator.set_frequency(hz);
        let main = self.main_envelope.process();
        let accent_input = if self.accent_gain > 0.0 { main } else { 0.0 };
        let normal = sweep.scaler * (main - sweep.offset);
        let accent = self.accent_gain * self.accent_rc.process(accent_input);
        let instant_cutoff = sweep.cutoff * wide::single_precision_exp2(normal + accent);
        self.ladder.set_cutoff(instant_cutoff);

        let mut amp = self.amp_envelope.process();
        if self.amp_envelope.is_held() {
            amp += (ENVELOPE_IN_AMP + ACCENT_IN_AMP * self.accent_gain) * main;
        }
        let amp = self.declicker.process(amp);

        for _ in 1..OVERSAMPLING {
            let x = self.oversampled(waves, blend);
            self.anti_alias.push(x);
        }
        let x = self.oversampled(waves, blend);
        let mut x = self.anti_alias.push_and_read(x);
        x = self.allpass.process(x);
        x = self.post_highpass.process(x);
        x = self.notch.process(x);
        (x * amp, amp)
    }

    fn oversampled(&mut self, waves: &Waves, blend: f64) -> f64 {
        let x = -self.oscillator.next(waves, blend);
        let x = self.pre_highpass.process(x);
        self.ladder.process(x)
    }
}
