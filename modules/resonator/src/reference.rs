// A literal transcription of Rings' audio-input path (rings/rings.cc FillBuffer, rings/dsp/part.cc, resonator.cc, string.cc, limiter.h) by Emilie Gillet, Copyright 2015 Emilie Gillet, MIT licence; see PROVENANCE.md.

extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use mi_plaits_dsp::utils::cosine_oscillator::{CosineOscillator, CosineOscillatorMode};
use mi_plaits_dsp::utils::delay_line::DelayLine;
use mi_plaits_dsp::utils::filter::{DcBlocker, FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::soft_limit;
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::tables::{CHORD_TABLE, FOUR_DECADES, STIFFNESS, SVF_SHIFT};

const K_SAMPLE_RATE: f32 = 48_000.0;
const A3: f32 = 440.0 / K_SAMPLE_RATE;
pub(crate) const K_MAX_BLOCK_SIZE: usize = 24;
const K_MAX_MODES: usize = 64;
const K_NUM_STRINGS: usize = 8;
const K_DELAY_LINE_SIZE: usize = 2048;
const K_NUM_CHORDS: i32 = 11;
const K_NOISE_GATE_THRESHOLD: f32 = 0.000_03;

#[expect(clippy::cast_possible_truncation, reason = "the C (int32_t) cast it transcribes")]
fn int(x: f32) -> i32 {
    x as i32
}

#[expect(clippy::cast_precision_loss, reason = "the C (float) cast of a small int32_t")]
fn float_of(x: i32) -> f32 {
    x as f32
}

#[expect(clippy::cast_sign_loss, reason = "the C index of a non-negative int32_t")]
fn index(x: i32) -> usize {
    x.max(0) as usize
}

#[expect(clippy::cast_precision_loss, reason = "the C (float) cast of a small count")]
fn float(x: usize) -> f32 {
    x as f32
}

fn interpolate(table: &[f32], index_value: f32, size: f32) -> f32 {
    let scaled = index_value * size;
    let integral = int(scaled);
    let fractional = scaled - float_of(integral);
    let a = table[index(integral)];
    let b = table.get(index(integral + 1)).copied().unwrap_or(0.0);
    a + (b - a) * fractional
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ReferenceModel {
    Modal,
    SympatheticStringQuantized,
    String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ReferencePatch {
    pub(crate) structure: f32,
    pub(crate) brightness: f32,
    pub(crate) damping: f32,
    pub(crate) position: f32,
}

struct Resonator {
    frequency: f32,
    structure: f32,
    brightness: f32,
    position: f32,
    previous_position: f32,
    damping: f32,
    resolution: usize,
    f: Vec<Svf>,
}

impl Resonator {
    fn new() -> Self {
        let mut r = Self {
            frequency: 0.0,
            structure: 0.0,
            brightness: 0.0,
            position: 0.0,
            previous_position: 0.0,
            damping: 0.0,
            resolution: 0,
            f: (0..K_MAX_MODES).map(|_| Svf::default()).collect(),
        };
        r.init();
        r
    }

    fn init(&mut self) {
        for f in &mut self.f {
            f.init();
        }
        self.frequency = 220.0 / K_SAMPLE_RATE;
        self.structure = 0.25;
        self.brightness = 0.5;
        self.damping = 0.3;
        self.position = 0.999;
        self.previous_position = 0.0;
        self.resolution = K_MAX_MODES;
    }

    fn set_resolution(&mut self, resolution: usize) {
        let resolution = resolution - (resolution & 1);
        self.resolution = resolution.min(K_MAX_MODES);
    }

    fn compute_filters(&mut self) -> usize {
        let mut stiffness = interpolate(&STIFFNESS, self.structure, 256.0);
        let mut harmonic = self.frequency;
        let mut stretch_factor = 1.0;
        let mut q = 500.0 * interpolate(&FOUR_DECADES, self.damping, 256.0);
        let mut brightness_attenuation = 1.0 - self.structure;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        brightness_attenuation *= brightness_attenuation;
        let brightness = self.brightness * (1.0 - 0.2 * brightness_attenuation);
        let mut q_loss = brightness * (2.0 - brightness) * 0.85 + 0.15;
        let q_loss_damping_rate = self.structure * (2.0 - self.structure) * 0.1;
        let mut num_modes = 0;
        for i in 0..K_MAX_MODES.min(self.resolution) {
            let mut partial_frequency = harmonic * stretch_factor;
            if partial_frequency >= 0.49 {
                partial_frequency = 0.49;
            } else {
                num_modes = i + 1;
            }
            self.f[i].set_f_q(
                partial_frequency,
                1.0 + partial_frequency * q,
                FrequencyApproximation::Fast,
            );
            stretch_factor += stiffness;
            if stiffness < 0.0 {
                stiffness *= 0.93;
            } else {
                stiffness *= 0.98;
            }
            q_loss += q_loss_damping_rate * (1.0 - q_loss);
            harmonic += self.frequency;
            q *= q_loss;
        }
        num_modes
    }

    fn process(&mut self, input: &[f32], out: &mut [f32], aux: &mut [f32]) {
        let num_modes = self.compute_filters();
        let size = input.len();
        let mut position_value = self.previous_position;
        let position_increment = (self.position - self.previous_position) / float(size);
        for n in 0..size {
            let mut amplitudes = CosineOscillator::new();
            position_value += position_increment;
            amplitudes.init(position_value, CosineOscillatorMode::Approximate);
            let x = input[n] * 0.125;
            let mut odd = 0.0;
            let mut even = 0.0;
            let mut i = 0;
            while i < num_modes {
                odd += amplitudes.next() * self.f[i].process(x, FilterMode::BandPass);
                i += 1;
                even += amplitudes.next() * self.f[i].process(x, FilterMode::BandPass);
                i += 1;
            }
            out[n] = odd;
            aux[n] = even;
        }
        self.previous_position = position_value;
    }
}

#[derive(Default)]
struct DampingFilter {
    x: f32,
    x_: f32,
    brightness: f32,
    brightness_increment: f32,
    damping: f32,
    damping_increment: f32,
}

impl DampingFilter {
    fn configure(&mut self, damping: f32, brightness: f32, size: usize) {
        let step = 1.0 / float(size);
        self.damping_increment = (damping - self.damping) * step;
        self.brightness_increment = (brightness - self.brightness) * step;
    }

    fn process(&mut self, x: f32) -> f32 {
        let h0 = f32::midpoint(1.0, self.brightness);
        let h1 = (1.0 - self.brightness) * 0.25;
        let y = self.damping * (h0 * self.x + h1 * (x + self.x_));
        self.x_ = self.x;
        self.x = x;
        self.brightness += self.brightness_increment;
        self.damping += self.damping_increment;
        y
    }
}

struct RingsString {
    frequency: f32,
    dispersion: f32,
    brightness: f32,
    damping: f32,
    position: f32,
    delay: f32,
    clamped_position: f32,
    previous_dispersion: f32,
    previous_damping_compensation: f32,
    enable_dispersion: bool,
    dispersion_noise: f32,
    src_phase: f32,
    out_sample: [f32; 2],
    aux_sample: [f32; 2],
    curved_bridge: f32,
    string: Box<DelayLine<f32, K_DELAY_LINE_SIZE>>,
    stretch: Box<DelayLine<f32, { K_DELAY_LINE_SIZE / 2 }>>,
    fir_damping_filter: DampingFilter,
    iir_damping_filter: Svf,
    dc_blocker: DcBlocker,
}

impl RingsString {
    fn new() -> Self {
        Self {
            frequency: 0.0,
            dispersion: 0.0,
            brightness: 0.0,
            damping: 0.0,
            position: 0.0,
            delay: 0.0,
            clamped_position: 0.0,
            previous_dispersion: 0.0,
            previous_damping_compensation: 0.0,
            enable_dispersion: false,
            dispersion_noise: 0.0,
            src_phase: 0.0,
            out_sample: [0.0; 2],
            aux_sample: [0.0; 2],
            curved_bridge: 0.0,
            string: Box::new(DelayLine::new()),
            stretch: Box::new(DelayLine::new()),
            fir_damping_filter: DampingFilter::default(),
            iir_damping_filter: Svf::default(),
            dc_blocker: DcBlocker::default(),
        }
    }

    fn init(&mut self, enable_dispersion: bool) {
        self.enable_dispersion = enable_dispersion;
        self.string.init();
        self.stretch.init();
        self.fir_damping_filter = DampingFilter::default();
        self.iir_damping_filter.init();
        self.frequency = 220.0 / K_SAMPLE_RATE;
        self.dispersion = 0.25;
        self.brightness = 0.5;
        self.damping = 0.3;
        self.position = 0.8;
        self.delay = 1.0 / self.frequency;
        self.clamped_position = 0.0;
        self.previous_dispersion = 0.0;
        self.dispersion_noise = 0.0;
        self.curved_bridge = 0.0;
        self.previous_damping_compensation = 0.0;
        self.out_sample = [0.0; 2];
        self.aux_sample = [0.0; 2];
        self.dc_blocker.init(1.0 - 20.0 / K_SAMPLE_RATE);
    }

    #[expect(clippy::too_many_lines, reason = "String::ProcessInternal, transcribed whole")]
    fn process(&mut self, rng: &mut u32, input: &[f32], out: &mut [f32], aux: &mut [f32]) {
        let size = input.len();
        let mut delay = 1.0 / self.frequency;
        delay = delay.clamp(4.0, float(K_DELAY_LINE_SIZE) - 4.0);
        let mut src_ratio = delay * self.frequency;
        if src_ratio >= 0.9999 {
            self.src_phase = 1.0;
            src_ratio = 1.0;
        }
        let clamped_position = 0.5 - 0.98 * (self.position - 0.5).abs();
        let mut delay_value = self.delay;
        let delay_increment = (delay - self.delay) / float(size);
        let mut position_value = self.clamped_position;
        let position_increment = (clamped_position - self.clamped_position) / float(size);
        let mut dispersion_value = self.previous_dispersion;
        let dispersion_increment = (self.dispersion - self.previous_dispersion) / float(size);

        let lf_damping = self.damping * (2.0 - self.damping);
        let rt60 = 0.07 * semitones_to_ratio(lf_damping * 96.0) * K_SAMPLE_RATE;
        let rt60_base_2_12 = (-120.0 * delay / src_ratio / rt60).max(-127.0);
        let mut damping_coefficient = semitones_to_ratio(rt60_base_2_12);
        let mut brightness = self.brightness * self.brightness;
        let noise_filter = semitones_to_ratio((self.brightness - 1.0) * 48.0);
        let mut damping_cutoff =
            (24.0 + self.damping * self.damping * 48.0 + self.brightness * self.brightness * 24.0)
                .min(84.0);
        let mut damping_f = (self.frequency * semitones_to_ratio(damping_cutoff)).min(0.499);
        if self.damping >= 0.95 {
            let to_infinite = 20.0 * (self.damping - 0.95);
            damping_coefficient += to_infinite * (1.0 - damping_coefficient);
            brightness += to_infinite * (1.0 - brightness);
            damping_f += to_infinite * (0.4999 - damping_f);
            damping_cutoff += to_infinite * (128.0 - damping_cutoff);
        }
        self.fir_damping_filter.configure(damping_coefficient, brightness, size);
        self.iir_damping_filter.set_f_q(damping_f, 0.5, FrequencyApproximation::Accurate);
        let mut compensation_value = self.previous_damping_compensation;
        let compensation_increment = (1.0
            - interpolate(&SVF_SHIFT, damping_cutoff, 1.0)
            - self.previous_damping_compensation)
            / float(size);

        for n in 0..size {
            self.src_phase += src_ratio;
            if self.src_phase > 1.0 {
                self.src_phase -= 1.0;
                delay_value += delay_increment;
                let mut delay = delay_value;
                position_value += position_increment;
                let comb_delay = delay * position_value;
                compensation_value += compensation_increment;
                delay *= compensation_value;
                delay -= 1.0;
                let mut s;
                if self.enable_dispersion {
                    *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    #[expect(clippy::cast_precision_loss, reason = "the C (float) cast")]
                    let random = *rng as f32 / 4_294_967_296.0;
                    let mut noise = 2.0 * random - 1.0;
                    noise *= 1.0 / (0.2 + noise_filter);
                    self.dispersion_noise += noise_filter * (noise - self.dispersion_noise);
                    dispersion_value += dispersion_increment;
                    let dispersion = dispersion_value;
                    let stretch_point = if dispersion <= 0.0 {
                        0.0
                    } else {
                        dispersion * (2.0 - dispersion) * 0.475
                    };
                    let mut noise_amount =
                        if dispersion > 0.75 { 4.0 * (dispersion - 0.75) } else { 0.0 };
                    let mut bridge_curving = if dispersion < 0.0 { -dispersion } else { 0.0 };
                    noise_amount = noise_amount * noise_amount * 0.025;
                    let ac_blocking_amount = bridge_curving;
                    bridge_curving = bridge_curving * bridge_curving * 0.01;
                    let ap_gain = -0.618 * dispersion / (0.15 + dispersion.abs());
                    let mut delay_fm = 1.0;
                    delay_fm += self.dispersion_noise * noise_amount;
                    delay_fm -= self.curved_bridge * bridge_curving;
                    delay *= delay_fm;
                    let ap_delay = delay * stretch_point;
                    let main_delay = delay - ap_delay;
                    if ap_delay >= 4.0 && main_delay >= 4.0 {
                        s = self.string.read_hermite(main_delay);
                        s = self.stretch.allpass(s, index(int(ap_delay)), ap_gain);
                    } else {
                        s = self.string.read_hermite(delay);
                    }
                    let mut s_ac = [s];
                    self.dc_blocker.process(&mut s_ac);
                    s += ac_blocking_amount * (s_ac[0] - s);
                    let value = s.abs() - 0.025;
                    let sign = if s > 0.0 { 1.0 } else { -1.5 };
                    self.curved_bridge = (value.abs() + value) * sign;
                } else {
                    s = self.string.read_hermite(delay);
                }
                s += input[n];
                s = self.fir_damping_filter.process(s);
                s = self.iir_damping_filter.process(s, FilterMode::LowPass);
                self.string.write(s);
                self.out_sample[1] = self.out_sample[0];
                self.aux_sample[1] = self.aux_sample[0];
                self.out_sample[0] = s;
                self.aux_sample[0] = self.string.read_with_delay_frac(comb_delay);
            }
            out[n] +=
                self.out_sample[1] + (self.out_sample[0] - self.out_sample[1]) * self.src_phase;
            aux[n] +=
                self.aux_sample[1] + (self.aux_sample[0] - self.aux_sample[1]) * self.src_phase;
        }
        self.delay = delay_value;
        self.clamped_position = position_value;
        self.previous_dispersion = dispersion_value;
        self.previous_damping_compensation = compensation_value;
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Knobs {
    pub(crate) model: ReferenceModel,
    pub(crate) tonic: f32,
    pub(crate) structure_knob: f32,
    pub(crate) patch: ReferencePatch,
}

pub(crate) struct Reference {
    model: Option<ReferenceModel>,
    resonator: Resonator,
    strings: Vec<RingsString>,
    excitation_filter: Svf,
    dc_blocker: DcBlocker,
    limiter_peak: f32,
    chord: i32,
    in_level: f32,
    rng: u32,
}

impl Reference {
    pub(crate) fn new() -> Self {
        let mut excitation_filter = Svf::default();
        excitation_filter.init();
        let mut dc_blocker = DcBlocker::default();
        dc_blocker.init(1.0 - 10.0 / K_SAMPLE_RATE);
        let mut strings: Vec<RingsString> =
            (0..K_NUM_STRINGS).map(|_| RingsString::new()).collect();
        for string in &mut strings {
            string.init(false);
        }
        Self {
            model: None,
            resonator: Resonator::new(),
            strings,
            excitation_filter,
            dc_blocker,
            limiter_peak: 0.5,
            chord: 0,
            in_level: 0.0,
            rng: 0x21,
        }
    }

    fn configure(&mut self, model: ReferenceModel) {
        if let Some(configured) = self.model
            && core::mem::discriminant(&configured) == core::mem::discriminant(&model)
        {
            return;
        }
        match model {
            ReferenceModel::Modal => {
                self.resonator.init();
                self.resonator.set_resolution(64 - 4);
            }
            ReferenceModel::SympatheticStringQuantized | ReferenceModel::String => {
                let has_dispersion = matches!(model, ReferenceModel::String);
                for string in &mut self.strings {
                    string.init(has_dispersion);
                }
            }
        }
        self.model = Some(model);
    }

    #[expect(clippy::too_many_lines, reason = "FillBuffer and Part::Process, transcribed whole")]
    pub(crate) fn fill_buffer(
        &mut self,
        knobs: &Knobs,
        input: &[f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let Knobs { model, tonic, structure_knob, patch } = *knobs;
        let size = input.len();
        let chord = structure_knob * float(index(K_NUM_CHORDS - 1));
        let hysteresis = if chord - float_of(self.chord) > 0.0 { -0.1 } else { 0.1 };
        self.chord = int(chord + hysteresis + 0.5).clamp(0, K_NUM_CHORDS - 1);

        let mut gated = [0.0; K_MAX_BLOCK_SIZE];
        for i in 0..size {
            let in_sample = input[i];
            let error = in_sample * in_sample - self.in_level;
            self.in_level += error * if error > 0.0 { 0.1 } else { 0.0001 };
            let gain = if self.in_level <= K_NOISE_GATE_THRESHOLD {
                (1.0 / K_NOISE_GATE_THRESHOLD) * self.in_level
            } else {
                1.0
            };
            gated[i] = gain * in_sample;
        }

        self.configure(model);
        out.fill(0.0);
        aux.fill(0.0);
        let cutoff = patch.brightness * (2.0 - patch.brightness);
        let note = tonic;
        let frequency = semitones_to_ratio(note - 69.0) * A3;
        let filter_cutoff_range = 0.4 * semitones_to_ratio((cutoff - 1.0) * 108.0);
        let filter_cutoff = filter_cutoff_range.min(0.499);
        let filter_q = 0.8;
        self.excitation_filter.set_f_q(filter_cutoff, filter_q, FrequencyApproximation::Dirty);
        let mut resonator_input = [0.0; K_MAX_BLOCK_SIZE];
        resonator_input[..size].copy_from_slice(&gated[..size]);
        let resonator_input = &mut resonator_input[..size];
        let mut out_buffer = [0.0; K_MAX_BLOCK_SIZE];
        let mut aux_buffer = [0.0; K_MAX_BLOCK_SIZE];
        let out_buffer = &mut out_buffer[..size];
        let aux_buffer = &mut aux_buffer[..size];

        match model {
            ReferenceModel::Modal => {
                for x in resonator_input.iter_mut() {
                    *x = self.excitation_filter.process(*x, FilterMode::LowPass);
                }
                let r = &mut self.resonator;
                r.frequency = frequency;
                r.structure = patch.structure;
                r.brightness = patch.brightness * patch.brightness;
                r.position = patch.position;
                r.damping = patch.damping;
                r.process(resonator_input, out_buffer, aux_buffer);
            }
            ReferenceModel::SympatheticStringQuantized | ReferenceModel::String => {
                let quantized = matches!(model, ReferenceModel::SympatheticStringQuantized);
                let num_strings = if quantized { 2 * 4 } else { 1 };
                let mut frequencies = [0.0; K_NUM_STRINGS];
                if quantized {
                    let chord_row = CHORD_TABLE[index(self.chord)];
                    for i in 0..num_strings {
                        frequencies[i] = chord_row[i] + note;
                    }
                    for f in frequencies.iter_mut().take(num_strings) {
                        *f = semitones_to_ratio(*f - 69.0) * A3;
                    }
                } else {
                    frequencies[0] = frequency;
                }
                let gain = 1.0 / (float(num_strings) * 2.0).sqrt();
                for x in resonator_input.iter_mut() {
                    *x *= gain;
                }
                for x in resonator_input.iter_mut() {
                    *x = self.excitation_filter.process(*x, FilterMode::LowPass);
                }
                self.dc_blocker.process(resonator_input);
                out_buffer.fill(0.0);
                aux_buffer.fill(0.0);
                let structure = patch.structure;
                let dispersion = if structure < 0.24 {
                    (structure - 0.24) * 4.166
                } else if structure > 0.26 {
                    (structure - 0.26) * 1.351_35
                } else {
                    0.0
                };
                for string in 0..num_strings {
                    let s = &mut self.strings[string];
                    let string_index = float(string) / float(num_strings);
                    s.dispersion = dispersion;
                    s.frequency += frequencies[string] - s.frequency;
                    s.brightness = patch.brightness;
                    s.position = patch.position;
                    s.damping = patch.damping + string_index * (0.95 - patch.damping);
                    s.process(&mut self.rng, resonator_input, out_buffer, aux_buffer);
                }
            }
        }
        for i in 0..size {
            out[i] += out_buffer[i];
            aux[i] += aux_buffer[i];
        }
        let pre_gain = match model {
            ReferenceModel::Modal | ReferenceModel::String => 1.4,
            ReferenceModel::SympatheticStringQuantized => 1.0,
        };
        for i in 0..size {
            let l_pre = out[i] * pre_gain;
            let r_pre = aux[i] * pre_gain;
            let peak = l_pre.abs().max(r_pre.abs()).max((r_pre - l_pre).abs());
            let error = peak - self.limiter_peak;
            self.limiter_peak += (if error > 0.0 { 0.05 } else { 0.000_02 }) * error;
            let gain = if self.limiter_peak <= 1.0 { 1.0 } else { 1.0 / self.limiter_peak };
            out[i] = soft_limit(l_pre * gain * 0.8);
            aux[i] = soft_limit(r_pre * gain * 0.8);
        }
    }
}
