use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::pitch;
use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::physical_modelling::resonator::{MAX_NUM_MODES, Resonator, ResonatorSvf};
use mi_plaits_dsp::physical_modelling::string::String as KarplusString;
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::limiter::Limiter;
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::params::{Model, Settings};

const HIGHEST_NOTE: f32 = 127.0;
const ACCENT_BOOST: f32 = 0.25;
const INAUDIBLE: f32 = 2.0e-5;
const QUIET_SECONDS_BEFORE_THE_END: f32 = 0.05;
const LIMITER_PRE_GAIN: f32 = 1.0;
const STRING_LEVEL: f32 = 1.5;
const BAR_LEVEL: f32 = 0.65;
const BOW_SHARE: f32 = 0.4;

#[derive(Debug, Clone, Default)]
pub struct Voice {
    model: Option<Model>,
    held: bool,
    hz: f32,
    accent: f32,
    noise: Noise,
    string: StringBody,
    bar: BarBody,
    limiter: Limiter,
    quiet_seconds: f32,
}

#[derive(Debug, Clone, Copy)]
struct Touch {
    f0: f32,
    accent: f32,
    bow: f32,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.model.is_some()
    }

    pub(crate) fn start(
        &mut self,
        note_pitch: f32,
        velocity: f32,
        seed: u32,
        settings: &Settings,
        sample_rate: f32,
    ) {
        *self = Self {
            model: Some(settings.model),
            held: true,
            accent: accent_of(velocity),
            noise: Noise::new(seed),
            ..Self::default()
        };
        self.limiter.init();
        self.move_to(note_pitch);
        let f0 = self.hz / sample_rate;
        match settings.model {
            Model::String => self.string.pluck(f0, settings, self.accent, sample_rate),
            Model::Bar => self.bar.strike(settings.position),
        }
    }

    pub(crate) fn move_to(&mut self, note_pitch: f32) {
        self.hz = pitch::note_to_hz(note_pitch.min(HIGHEST_NOTE));
    }

    pub(crate) fn release(&mut self) {
        self.held = false;
    }

    pub(crate) fn render(
        &mut self,
        settings: &Settings,
        sample_rate: f32,
        out: &mut [f32],
    ) -> bool {
        let Some(model) = self.model else {
            return false;
        };
        let touch = Touch {
            f0: self.hz / sample_rate,
            accent: self.accent,
            bow: if self.held { settings.bow } else { 0.0 },
        };
        out.fill(0.0);
        match model {
            Model::String => self.string.render(&touch, settings, &mut self.noise, out),
            Model::Bar => self.bar.render(&touch, settings, &mut self.noise, out),
        }
        self.limiter.process(LIMITER_PRE_GAIN, out);
        let level = match model {
            Model::String => STRING_LEVEL,
            Model::Bar => BAR_LEVEL,
        };
        for x in out.iter_mut() {
            *x *= level;
        }
        let seconds = math::from_usize(out.len()) / sample_rate;
        self.end_once_inaudible(touch.bow > 0.0, seconds, out)
    }

    fn end_once_inaudible(&mut self, bowed: bool, seconds: f32, out: &mut [f32]) -> bool {
        let audible = bowed || out.iter().any(|x| x.abs() > INAUDIBLE);
        self.quiet_seconds = if audible { 0.0 } else { self.quiet_seconds + seconds };
        if self.quiet_seconds < QUIET_SECONDS_BEFORE_THE_END {
            return true;
        }
        *self = Self::default();
        out.fill(0.0);
        false
    }
}

fn accent_of(velocity: f32) -> f32 {
    let level = velocity.clamp(0.0, 1.0);
    (1.3 * level / (0.3 + level)).clamp(0.0, 1.0)
}

fn struck(value: f32, accent: f32) -> f32 {
    value + ACCENT_BOOST * accent * (1.0 - value)
}

fn exciter_cutoff(f: f32, brightness: f32, range: f32) -> f32 {
    (f * semitones_to_ratio((brightness * (2.0 - brightness) - 0.5) * range)).min(0.499)
}

fn dust(noise: &mut Noise, frequency: f32) -> f32 {
    let u = noise.unit();
    if u < frequency { u / frequency } else { 0.0 }
}

fn dust_frequency(brightness: f32) -> f32 {
    let density = brightness * brightness;
    0.00005 + 0.99995 * density * density
}

#[derive(Debug, Clone, Default)]
struct StringBody {
    pluck_filter: Svf,
    bow_filter: Svf,
    string: KarplusString,
    burst_left: usize,
}

const STRING_EXCITER_RANGE: f32 = 72.0;
const STRING_EXCITER_OCTAVES_UP: f32 = 4.0;
const STRING_PLUCK_Q: f32 = 0.5;
const STRING_BOW_Q: f32 = 1.0;

impl StringBody {
    fn pluck(&mut self, f0: f32, settings: &Settings, accent: f32, sample_rate: f32) {
        self.pluck_filter.init();
        self.bow_filter.init();
        self.string.init(sample_rate);
        let brightness = struck(string_brightness(settings), accent);
        let cutoff =
            exciter_cutoff(STRING_EXCITER_OCTAVES_UP * f0, brightness, STRING_EXCITER_RANGE);
        self.pluck_filter.set_f_q(cutoff, STRING_PLUCK_Q, FrequencyApproximation::Dirty);
        self.burst_left = math::to_usize(1.0 / f0);
    }

    fn render(&mut self, touch: &Touch, settings: &Settings, noise: &mut Noise, out: &mut [f32]) {
        let frames = out.len();
        let mut burst = [0.0; MAX_SUB_BLOCK];
        let mut excitation = [0.0; MAX_SUB_BLOCK];
        let mut bowing = [0.0; MAX_SUB_BLOCK];
        let (Some(burst), Some(excitation), Some(bowing)) =
            (burst.get_mut(..frames), excitation.get_mut(..frames), bowing.get_mut(..frames))
        else {
            return;
        };
        let bare_brightness = string_brightness(settings);
        let brightness = struck(bare_brightness, touch.accent);
        let damping = struck(settings.damping, touch.accent);

        let burst_frames = self.burst_left.min(frames);
        self.burst_left -= burst_frames;
        for x in burst.iter_mut().take(burst_frames) {
            *x = noise.bipolar();
        }
        self.pluck_filter.process_buffer(burst, excitation, FilterMode::LowPass);

        if touch.bow > 0.0 {
            let cutoff = exciter_cutoff(
                STRING_EXCITER_OCTAVES_UP * touch.f0,
                brightness,
                STRING_EXCITER_RANGE,
            );
            self.bow_filter.set_f_q(cutoff, STRING_BOW_Q, FrequencyApproximation::Dirty);
            let frequency = dust_frequency(bare_brightness);
            for x in burst.iter_mut() {
                *x = dust(noise, frequency) * (8.0 - frequency * 6.0) * touch.accent;
            }
        } else {
            burst.fill(0.0);
        }
        self.bow_filter.process_buffer(burst, bowing, FilterMode::LowPass);
        for (x, bowed) in excitation.iter_mut().zip(bowing.iter()) {
            *x += touch.bow * BOW_SHARE * bowed;
        }

        let structure = settings.string_structure();
        let non_linearity = if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.351_35
        } else {
            0.0
        };
        self.string.process(touch.f0, non_linearity, brightness, damping, excitation, out);
    }
}

fn string_brightness(settings: &Settings) -> f32 {
    settings.brightness * settings.brightness
}

#[derive(Debug, Clone, Default)]
struct BarBody {
    pluck_filter: ResonatorSvf<1>,
    bow_filter: ResonatorSvf<1>,
    resonator: Resonator,
    strike_pending: bool,
}

const BAR_STRIKE_RANGE: f32 = 60.0;
const BAR_STRIKE_OCTAVES_UP: f32 = 2.0;
const BAR_STRIKE_Q: f32 = 1.5;
const BAR_BOW_RANGE: f32 = 36.0;
const BAR_BOW_OCTAVES_UP: f32 = 4.0;
const BAR_BOW_Q: f32 = 0.7;

impl BarBody {
    fn strike(&mut self, position: f32) {
        self.pluck_filter.init();
        self.bow_filter.init();
        self.resonator.init(position, MAX_NUM_MODES);
        self.strike_pending = true;
    }

    fn render(&mut self, touch: &Touch, settings: &Settings, noise: &mut Noise, out: &mut [f32]) {
        let frames = out.len();
        let mut strike = [0.0; MAX_SUB_BLOCK];
        let mut excitation = [0.0; MAX_SUB_BLOCK];
        let mut bowing = [0.0; MAX_SUB_BLOCK];
        let (Some(strike), Some(excitation), Some(bowing)) =
            (strike.get_mut(..frames), excitation.get_mut(..frames), bowing.get_mut(..frames))
        else {
            return;
        };
        let bare_brightness = settings.brightness;
        let brightness = struck(bare_brightness, touch.accent);
        let damping = struck(settings.damping, touch.accent);

        let cutoff = exciter_cutoff(BAR_STRIKE_OCTAVES_UP * touch.f0, brightness, BAR_STRIKE_RANGE);
        if self.strike_pending
            && let Some(first) = strike.first_mut()
        {
            let attenuation = 1.0 - damping * 0.5;
            let amplitude = (0.12 + 0.08 * touch.accent) * attenuation;
            *first = amplitude * semitones_to_ratio(cutoff * cutoff * 24.0) / cutoff;
            self.strike_pending = false;
        }
        self.pluck_filter.process(
            &[cutoff],
            &[BAR_STRIKE_Q],
            &[1.0],
            strike,
            excitation,
            FilterMode::LowPass,
            false,
        );

        let bow_cutoff = exciter_cutoff(BAR_BOW_OCTAVES_UP * touch.f0, brightness, BAR_BOW_RANGE);
        if touch.bow > 0.0 {
            let frequency = dust_frequency(bare_brightness);
            for x in strike.iter_mut() {
                *x = dust(noise, frequency) * (4.0 - frequency * 3.0) * touch.accent;
            }
        } else {
            strike.fill(0.0);
        }
        self.bow_filter.process(
            &[bow_cutoff],
            &[BAR_BOW_Q],
            &[1.0],
            strike,
            bowing,
            FilterMode::LowPass,
            false,
        );
        for (x, bowed) in excitation.iter_mut().zip(bowing.iter()) {
            *x += touch.bow * BOW_SHARE * bowed;
        }

        self.resonator.process(
            touch.f0,
            settings.bar_structure(),
            brightness,
            damping,
            excitation,
            out,
        );
    }
}
