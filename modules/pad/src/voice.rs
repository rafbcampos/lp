use lp_dsp::pitch;
use lp_module::{MAX_SUB_BLOCK, Stereo};
use mi_plaits_dsp::oscillator::string_synth_oscillator::StringSynthOscillator;
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, NaiveSvf};
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::params::Settings;
use crate::registration::amplitudes;

const HIGHEST_NOTE: f32 = 127.0;
const UPSTREAM_DETUNE: f32 = 0.998;
const NOTE_GAIN: f32 = 0.25;
const CUTOFF_OVER_PITCH: f32 = 2.2;
const SECOND_SIDE_CUTOFF: f32 = 1.5;
const FILTER_Q: f32 = 1.0;
const OWN_SIDE: f32 = 0.66;
const OTHER_SIDE: f32 = 0.33;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Side {
    #[default]
    Left,
    Right,
}

#[derive(Debug, Clone, Default)]
pub struct Voice {
    started: bool,
    hz: f32,
    side: Side,
    oscillator: StringSynthOscillator,
    filter: NaiveSvf,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    pub(crate) fn start(&mut self, note_pitch: f32) {
        *self = Self { started: true, ..Self::default() };
        self.oscillator.init();
        self.filter.init();
        self.move_to(note_pitch);
    }

    pub(crate) fn move_to(&mut self, note_pitch: f32) {
        let pitch = note_pitch.clamp(0.0, HIGHEST_NOTE);
        self.hz = pitch::note_to_hz(pitch);
        self.side = if lp_dsp::math::to_usize(pitch + 0.5).is_multiple_of(2) {
            Side::Left
        } else {
            Side::Right
        };
    }

    pub(crate) fn render(&mut self, settings: &Settings, sample_rate: f32, out: &mut Stereo) {
        let frames = out.l.len().min(out.r.len());
        let mut tone = [0.0; MAX_SUB_BLOCK];
        let Some(tone) = tone.get_mut(..frames) else {
            return;
        };
        let f0 = self.hz / sample_rate * UPSTREAM_DETUNE;
        let divide_down_gain = (4.0 - f0 * 32.0).clamp(0.0, 1.0);
        self.oscillator.render(
            f0,
            &amplitudes(settings.registration),
            NOTE_GAIN * divide_down_gain,
            tone,
        );

        let side_cutoff = match self.side {
            Side::Left => 1.0,
            Side::Right => SECOND_SIDE_CUTOFF,
        };
        let cutoff =
            CUTOFF_OVER_PITCH * f0 * semitones_to_ratio(settings.cutoff_semitones) * side_cutoff;
        self.filter.set_f_q(cutoff, FILTER_Q, FrequencyApproximation::Dirty);
        let (own, other) = match self.side {
            Side::Left => (&mut *out.l, &mut *out.r),
            Side::Right => (&mut *out.r, &mut *out.l),
        };
        for ((x, own), other) in tone.iter().zip(own.iter_mut()).zip(other.iter_mut()) {
            let filtered = self.filter.process(*x, FilterMode::LowPass);
            *own = OWN_SIDE * filtered;
            *other = OTHER_SIDE * filtered;
        }
    }
}
