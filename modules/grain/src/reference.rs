// A literal transcription of the granular path of Clouds (clouds/dsp/granular_processor.cc, granular_sample_player.h, grain.h, audio_buffer.h, fx/fx_engine.h, fx/diffuser.h, fx/reverb.h) by Emilie Gillet, Copyright 2014 Emilie Gillet, MIT licence; see PROVENANCE.md.

extern crate std;

use std::vec;
use std::vec::Vec;

use mi_plaits_dsp::utils::cosine_oscillator::{CosineOscillator, CosineOscillatorMode};
use mi_plaits_dsp::utils::filter::{FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::rsqrt::fast_rsqrt_carmack;
use mi_plaits_dsp::utils::soft_limit;
use mi_plaits_dsp::utils::units::semitones_to_ratio;

use crate::tables::GRAIN_SIZE;

pub(crate) const K_MAX_BLOCK_SIZE: usize = 32;
const K_MAX_NUM_GRAINS: usize = 64;
const K_CROSS_FADE_SIZE: i32 = 256;
const K_INTERPOLATION_TAIL: i32 = 8;
const SAMPLE_RATE: f32 = 32_000.0;
const SMALL_BUFFER_BYTES: i32 = 65_536 - 128;
pub(crate) const BUFFER_SAMPLES: i32 = SMALL_BUFFER_BYTES >> 1;

#[expect(clippy::cast_possible_truncation, reason = "the C (int32_t) cast it transcribes")]
fn int(x: f32) -> i32 {
    x as i32
}

#[expect(clippy::cast_precision_loss, reason = "the C (float) cast of an int32_t")]
fn float_of(x: i32) -> f32 {
    x as f32
}

#[expect(clippy::cast_sign_loss, reason = "the C index of a non-negative int32_t")]
fn index(x: i32) -> usize {
    x.max(0) as usize
}

#[expect(clippy::cast_possible_truncation, reason = "the C (int32_t) cast of a small index")]
#[expect(clippy::cast_possible_wrap, reason = "the C (int32_t) cast of a small index")]
fn int_of(x: usize) -> i32 {
    x as i32
}

fn clip16(x: i32) -> i16 {
    i16::try_from(x.clamp(-32_768, 32_767)).unwrap_or(0)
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
struct Random {
    rng_state: u32,
}

impl Random {
    fn get_float(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        #[expect(clippy::cast_precision_loss, reason = "static_cast<float>(uint32_t)")]
        let word = self.rng_state as f32;
        word / 4_294_967_296.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InterpolationMethod {
    Linear,
    Hermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum GrainQuality {
    Medium,
    High,
}

fn interpolation_method(quality: GrainQuality) -> InterpolationMethod {
    match quality {
        GrainQuality::Medium => InterpolationMethod::Linear,
        GrainQuality::High => InterpolationMethod::Hermite,
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Parameters {
    pub(crate) position: f32,
    pub(crate) size: f32,
    pub(crate) pitch: f32,
    pub(crate) density: f32,
    pub(crate) texture: f32,
    pub(crate) stereo_spread: f32,
    pub(crate) feedback: f32,
    pub(crate) reverb: f32,
    pub(crate) freeze: bool,
    granular_overlap: f32,
    granular_window_shape: f32,
    granular_use_deterministic_seed: bool,
}

struct AudioBuffer {
    s16: Vec<i16>,
    size: i32,
    write_head: i32,
    tail: Vec<i16>,
    crossfade_counter: i32,
}

impl AudioBuffer {
    fn init(size: i32) -> Self {
        Self {
            s16: vec![0; index(size)],
            size: size - K_INTERPOLATION_TAIL,
            write_head: 0,
            tail: vec![0; 256],
            crossfade_counter: 0,
        }
    }

    fn write(&mut self, input: f32) {
        self.s16[index(self.write_head)] = clip16(int(input * 32_768.0));
        if self.write_head < K_INTERPOLATION_TAIL {
            self.s16[index(self.write_head + self.size)] = self.s16[index(self.write_head)];
        }
        self.write_head += 1;
        if self.write_head >= self.size {
            self.write_head = 0;
        }
    }

    fn write_fade(&mut self, input: &[f32], offset: usize, size: i32, stride: usize, write: bool) {
        let mut at = offset;
        let mut size = size;
        if !write {
            if self.crossfade_counter < K_CROSS_FADE_SIZE {
                while size > 0 {
                    size -= 1;
                    if self.crossfade_counter < K_CROSS_FADE_SIZE {
                        self.tail[index(self.crossfade_counter)] =
                            clip16(int(input[at] * 32_767.0));
                        self.crossfade_counter += 1;
                        at += stride;
                    }
                }
            }
        } else if write
            && self.crossfade_counter == 0
            && self.write_head >= K_INTERPOLATION_TAIL
            && self.write_head < (self.size - size)
        {
            while size > 0 {
                size -= 1;
                self.s16[index(self.write_head)] = clip16(int(input[at] * 32_767.0));
                self.write_head += 1;
                at += stride;
            }
        } else {
            while size > 0 {
                size -= 1;
                let mut sample = input[at];
                if self.crossfade_counter != 0 {
                    self.crossfade_counter -= 1;
                    let tail_sample = self
                        .tail
                        .get(index(K_CROSS_FADE_SIZE - self.crossfade_counter))
                        .map_or(0.0, |x| f32::from(*x));
                    let gain =
                        float_of(self.crossfade_counter) * (1.0 / float_of(K_CROSS_FADE_SIZE));
                    sample += (tail_sample / 32_768.0 - sample) * gain;
                }
                self.write(sample);
                at += stride;
            }
        }
    }

    fn read(&self, method: InterpolationMethod, integral: i32, fractional: u16) -> f32 {
        match method {
            InterpolationMethod::Linear => self.read_linear(integral, fractional),
            InterpolationMethod::Hermite => self.read_hermite(integral, fractional),
        }
    }

    fn read_linear(&self, integral: i32, fractional: u16) -> f32 {
        let mut integral = integral;
        if integral >= self.size {
            integral -= self.size;
        }
        let t = f32::from(fractional) / 65_536.0;
        let x0 = f32::from(self.s16[index(integral)]);
        let x1 = f32::from(self.s16[index(integral + 1)]);
        (x0 + (x1 - x0) * t) * (1.0 / 32_768.0)
    }

    #[expect(clippy::many_single_char_names, reason = "ReadHermite, transcribed with its names")]
    fn read_hermite(&self, integral: i32, fractional: u16) -> f32 {
        let mut integral = integral;
        if integral >= self.size {
            integral -= self.size;
        }
        let t = f32::from(fractional) / 65_536.0;
        let xm1 = f32::from(self.s16[index(integral)]);
        let x0 = f32::from(self.s16[index(integral + 1)]);
        let x1 = f32::from(self.s16[index(integral + 2)]);
        let x2 = f32::from(self.s16[index(integral + 3)]);
        let c = (x1 - xm1) * 0.5;
        let v = x0 - x1;
        let w = c + v;
        let a = w + v + (x2 - x0) * 0.5;
        let b_neg = w + a;
        ((((a * t) - b_neg) * t + c) * t + x0) * (1.0 / 32_768.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct Grain {
    first_sample: i32,
    phase: i32,
    phase_increment: i32,
    pre_delay: i32,
    envelope_smoothness: f32,
    envelope_slope: f32,
    envelope_phase: f32,
    envelope_phase_increment: f32,
    gain_l: f32,
    gain_r: f32,
    active: bool,
    recommended_quality: GrainQuality,
}

impl Grain {
    fn init() -> Self {
        Self {
            first_sample: 0,
            phase: 0,
            phase_increment: 0,
            pre_delay: 0,
            envelope_smoothness: 0.0,
            envelope_slope: 0.0,
            envelope_phase: 2.0,
            envelope_phase_increment: 0.0,
            gain_l: 0.0,
            gain_r: 0.0,
            active: false,
            recommended_quality: GrainQuality::High,
        }
    }

    #[expect(clippy::too_many_arguments, reason = "Grain::Start, transcribed whole")]
    fn start(
        &mut self,
        pre_delay: i32,
        buffer_size: i32,
        start: i32,
        width: i32,
        phase_increment: i32,
        window_shape: f32,
        gain_l: f32,
        gain_r: f32,
        recommended_quality: GrainQuality,
    ) {
        self.pre_delay = pre_delay;
        self.first_sample = (start + buffer_size) % buffer_size;
        self.phase_increment = phase_increment;
        self.phase = 0;
        self.envelope_phase = 0.0;
        self.envelope_phase_increment = 2.0 / float_of(width);
        if window_shape >= 0.5 {
            self.envelope_smoothness = (window_shape - 0.5) * 2.0;
            self.envelope_slope = 0.0;
        } else {
            self.envelope_smoothness = 0.0;
            self.envelope_slope = 0.5 / (window_shape + 0.01);
        }
        self.active = true;
        self.gain_l = gain_l;
        self.gain_r = gain_r;
        self.recommended_quality = recommended_quality;
    }

    fn render_envelope(
        &mut self,
        use_lut_for_envelope: bool,
        lut_window: &[f32],
        destination: &mut [f32],
        size: usize,
    ) {
        let quality = self.recommended_quality;
        let increment = self.envelope_phase_increment;
        let smoothness = self.envelope_smoothness;
        let slope = self.envelope_slope;
        let mut phase = self.envelope_phase;
        let mut at = 0;
        let mut size = size;
        while size > 0 {
            size -= 1;
            let mut gain = phase;
            gain = if gain >= 1.0 { 2.0 - gain } else { gain };
            if use_lut_for_envelope {
                if quality == GrainQuality::High {
                    let window = interpolate(lut_window, gain, 4_096.0);
                    gain += smoothness * (window - gain);
                }
            } else if quality >= GrainQuality::Medium {
                gain *= slope;
                if gain >= 1.0 {
                    gain = 1.0;
                }
            }
            phase += increment;
            if phase >= 2.0 {
                destination[at] = -1.0;
                break;
            }
            destination[at] = gain;
            at += 1;
        }
        self.envelope_phase = phase;
    }

    #[expect(clippy::float_cmp, reason = "the C sentinel test gain == -1.0f")]
    fn overlap_add(
        &mut self,
        buffer: &[AudioBuffer; 2],
        lut_window: &[f32],
        destination: &mut [f32],
        envelope: &mut [f32],
        size: usize,
    ) {
        if !self.active {
            return;
        }
        let mut out = 0;
        let mut size = size;
        while self.pre_delay != 0 && size != 0 {
            out += 2;
            size -= 1;
            self.pre_delay -= 1;
        }
        let use_lut = self.envelope_smoothness != 0.0;
        self.render_envelope(use_lut, lut_window, envelope, size);
        let method = interpolation_method(self.recommended_quality);
        let phase_increment = self.phase_increment;
        let first_sample = self.first_sample;
        let gain_l = self.gain_l;
        let gain_r = self.gain_r;
        let mut phase = self.phase;
        let mut e = 0;
        while size > 0 {
            size -= 1;
            let sample_index = first_sample + (phase >> 16);
            let gain = envelope[e];
            e += 1;
            if gain == -1.0 {
                self.active = false;
                break;
            }
            let fractional = u16::try_from(phase & 65_535).unwrap_or(0);
            let l = buffer[0].read(method, sample_index, fractional) * gain;
            let r = buffer[1].read(method, sample_index, fractional) * gain;
            destination[out] += l * gain_l + r * (1.0 - gain_r);
            destination[out + 1] += r * gain_r + l * (1.0 - gain_l);
            out += 2;
            phase += phase_increment;
        }
        self.phase = phase;
    }
}

struct GranularSamplePlayer {
    max_num_grains: i32,
    num_midfi_grains: i32,
    num_grains: f32,
    gain_normalization: f32,
    grain_size_hint: f32,
    grain_rate_phasor: f32,
    grains: [Grain; K_MAX_NUM_GRAINS],
    available_grains: [i32; K_MAX_NUM_GRAINS],
    envelope_buffer: [f32; K_MAX_BLOCK_SIZE],
}

impl GranularSamplePlayer {
    fn init(max_num_grains: i32) -> Self {
        Self {
            max_num_grains,
            num_midfi_grains: 3 * max_num_grains / 4,
            num_grains: 0.0,
            gain_normalization: 1.0,
            grain_size_hint: 1_024.0,
            grain_rate_phasor: 0.0,
            grains: [Grain::init(); K_MAX_NUM_GRAINS],
            available_grains: [0; K_MAX_NUM_GRAINS],
            envelope_buffer: [0.0; K_MAX_BLOCK_SIZE],
        }
    }

    fn play(
        &mut self,
        random: &mut Random,
        buffer: &[AudioBuffer; 2],
        lut_window: &[f32],
        parameters: &Parameters,
        out: &mut [f32],
        size: usize,
    ) {
        let mut overlap = parameters.granular_overlap;
        overlap = overlap * overlap * overlap;
        let target_num_grains = float_of(self.max_num_grains) * overlap;
        let mut p = target_num_grains / self.grain_size_hint;
        let space_between_grains = self.grain_size_hint / target_num_grains;
        if parameters.granular_use_deterministic_seed {
            p = -1.0;
        } else {
            self.grain_rate_phasor = -1_000.0;
        }

        let mut num_available_grains = self.fill_available_grains_list();

        for t in 0..size {
            self.grain_rate_phasor += 1.0;
            let seed_probabilistic = random.get_float() < p && target_num_grains > self.num_grains;
            let seed_deterministic = self.grain_rate_phasor >= space_between_grains;
            let seed = seed_probabilistic || seed_deterministic;
            if num_available_grains != 0 && seed {
                num_available_grains -= 1;
                let grain_index = self.available_grains[index(num_available_grains)];
                let quality = if num_available_grains < self.num_midfi_grains {
                    GrainQuality::Medium
                } else {
                    GrainQuality::High
                };
                self.schedule_grain(
                    random,
                    index(grain_index),
                    parameters,
                    int_of(t),
                    buffer[0].size,
                    buffer[0].write_head - int_of(size) + int_of(t),
                    quality,
                );
                self.grain_rate_phasor = 0.0;
            }
        }

        out[..size * 2].fill(0.0);
        for i in 0..index(self.max_num_grains) {
            self.grains[i].overlap_add(buffer, lut_window, out, &mut self.envelope_buffer, size);
        }

        let active_grains = self.max_num_grains - num_available_grains;
        let error = float_of(active_grains) - self.num_grains;
        self.num_grains += if error > 0.0 { 0.9 } else { 0.2 } * error;

        let mut gain_normalization =
            if self.num_grains > 2.0 { fast_rsqrt_carmack(self.num_grains - 1.0) } else { 1.0 };
        let window_gain = (1.0 + 2.0 * parameters.granular_window_shape).clamp(1.0, 2.0);
        gain_normalization *= 1.0 + (window_gain - 1.0) * parameters.granular_overlap;

        for t in 0..size {
            self.gain_normalization += 0.01 * (gain_normalization - self.gain_normalization);
            out[2 * t] *= self.gain_normalization;
            out[2 * t + 1] *= self.gain_normalization;
        }
    }

    fn fill_available_grains_list(&mut self) -> i32 {
        let mut num_available_grains = 0;
        for i in 0..self.max_num_grains {
            if !self.grains[index(i)].active {
                self.available_grains[index(num_available_grains)] = i;
                num_available_grains += 1;
            }
        }
        num_available_grains
    }

    #[expect(clippy::too_many_arguments, reason = "ScheduleGrain, transcribed whole")]
    fn schedule_grain(
        &mut self,
        random: &mut Random,
        grain: usize,
        parameters: &Parameters,
        pre_delay: i32,
        buffer_size: i32,
        buffer_head: i32,
        quality: GrainQuality,
    ) {
        let position = parameters.position;
        let pitch = parameters.pitch;
        let window_shape = parameters.granular_window_shape;
        let mut grain_size = interpolate(&GRAIN_SIZE, parameters.size, 256.0);
        let pitch_ratio = semitones_to_ratio(pitch);
        let inv_pitch_ratio = semitones_to_ratio(-pitch);
        let pan = 0.5 + parameters.stereo_spread * (random.get_float() - 0.5);
        let (gain_l, gain_r) = if pan < 0.5 { (1.0, 2.0 * pan) } else { (2.0 * (1.0 - pan), 1.0) };

        if pitch_ratio > 1.0 {
            grain_size = grain_size.min(float_of(buffer_size) * 0.25 * inv_pitch_ratio);
        }

        let eaten_by_play_head = grain_size * pitch_ratio;
        let eaten_by_recording_head = grain_size;

        let mut available = 0.0;
        available += float_of(buffer_size);
        available -= eaten_by_play_head;
        available -= eaten_by_recording_head;

        let size = int(grain_size) & !1;
        let start = buffer_head - int(position * available + eaten_by_play_head);
        self.grains[grain].start(
            pre_delay,
            buffer_size,
            start,
            size,
            int(pitch_ratio * 65_536.0),
            window_shape,
            gain_l,
            gain_r,
            quality,
        );
        self.grain_size_hint += 0.1 * (grain_size - self.grain_size_hint);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    TwelveBit,
    ThirtyTwoBit,
}

impl Format {
    fn store(self, value: f32) -> f32 {
        match self {
            Self::TwelveBit => f32::from(clip16(int(value * 4_096.0))) / 4_096.0,
            Self::ThirtyTwoBit => value,
        }
    }
}

struct FxEngine {
    buffer: Vec<f32>,
    size: i32,
    format: Format,
    write_ptr: i32,
    lfo: [CosineOscillator; 2],
}

struct Context {
    accumulator: f32,
    previous_read: f32,
    lfo_value: [f32; 2],
    write_ptr: i32,
}

#[derive(Debug, Clone, Copy)]
struct DelayLine {
    base: i32,
    length: i32,
}

const TAIL: i32 = -1;

fn delay_lines<const N: usize>(lengths: [i32; N]) -> [DelayLine; N] {
    let mut base = 0;
    lengths.map(|length| {
        let line = DelayLine { base, length };
        base += length + 1;
        line
    })
}

impl FxEngine {
    fn init(size: i32, format: Format) -> Self {
        Self {
            buffer: vec![0.0; index(size)],
            size,
            format,
            write_ptr: 0,
            lfo: [CosineOscillator::default(), CosineOscillator::default()],
        }
    }

    fn set_lfo_frequency(&mut self, lfo: usize, frequency: f32) {
        self.lfo[lfo].init(frequency * 32.0, CosineOscillatorMode::Approximate);
    }

    #[expect(clippy::verbose_bit_mask, reason = "the C test (write_ptr_ & 31) == 0")]
    fn start(&mut self) -> Context {
        self.write_ptr -= 1;
        if self.write_ptr < 0 {
            self.write_ptr += self.size;
        }
        let lfo_value = if (self.write_ptr & 31) == 0 {
            [self.lfo[0].next(), self.lfo[1].next()]
        } else {
            [self.lfo[0].value(), self.lfo[1].value()]
        };
        Context { accumulator: 0.0, previous_read: 0.0, lfo_value, write_ptr: self.write_ptr }
    }

    fn cell(&self, c: &Context, at: i32) -> usize {
        index((c.write_ptr + at) & (self.size - 1))
    }

    fn write(&mut self, c: &mut Context, d: DelayLine, offset: i32, scale: f32) {
        let w = self.format.store(c.accumulator);
        let at = if offset == -1 { d.base + d.length - 1 } else { d.base + offset };
        let cell = self.cell(c, at);
        self.buffer[cell] = w;
        c.accumulator *= scale;
    }

    fn write_all_pass(&mut self, c: &mut Context, d: DelayLine, offset: i32, scale: f32) {
        self.write(c, d, offset, scale);
        c.accumulator += c.previous_read;
    }

    fn read(&self, c: &mut Context, d: DelayLine, offset: i32, scale: f32) {
        let at = if offset == -1 { d.base + d.length - 1 } else { d.base + offset };
        let r = self.buffer[self.cell(c, at)];
        c.previous_read = r;
        c.accumulator += r * scale;
    }

    #[expect(clippy::many_single_char_names, reason = "Context::Interpolate, transcribed")]
    fn interpolate(
        &self,
        c: &mut Context,
        d: DelayLine,
        offset: f32,
        lfo: usize,
        amplitude: f32,
        scale: f32,
    ) {
        let offset = offset + amplitude * c.lfo_value[lfo];
        let offset_integral = int(offset);
        let offset_fractional = offset - float_of(offset_integral);
        let a = self.buffer[self.cell(c, offset_integral + d.base)];
        let b = self.buffer[self.cell(c, offset_integral + d.base + 1)];
        let x = a + (b - a) * offset_fractional;
        c.previous_read = x;
        c.accumulator += x * scale;
    }
}

fn lp(c: &mut Context, state: &mut f32, coefficient: f32) {
    *state += coefficient * (c.accumulator - *state);
    c.accumulator = *state;
}

struct Diffuser {
    engine: FxEngine,
    amount: f32,
}

impl Diffuser {
    #[expect(clippy::similar_names, reason = "the delay line names of diffuser.h")]
    fn process(&mut self, in_out: &mut [f32], size: usize) {
        let [apl1, apl2, apl3, apl4, apr1, apr2, apr3, apr4] =
            delay_lines([126, 180, 269, 444, 151, 205, 245, 405]);
        let kap = 0.625;
        let e = &mut self.engine;
        for frame in 0..size {
            let mut c = e.start();
            c.accumulator += in_out[2 * frame];
            for line in [apl1, apl2, apl3, apl4] {
                e.read(&mut c, line, TAIL, kap);
                e.write_all_pass(&mut c, line, 0, -kap);
            }
            let wet = c.accumulator;
            c.accumulator *= 0.0;
            in_out[2 * frame] += self.amount * (wet - in_out[2 * frame]);

            c.accumulator += in_out[2 * frame + 1];
            for line in [apr1, apr2, apr3, apr4] {
                e.read(&mut c, line, TAIL, kap);
                e.write_all_pass(&mut c, line, 0, -kap);
            }
            let wet = c.accumulator;
            c.accumulator *= 0.0;
            in_out[2 * frame + 1] += self.amount * (wet - in_out[2 * frame + 1]);
        }
    }
}

#[expect(clippy::struct_field_names, reason = "the members of reverb.h")]
struct Reverb {
    engine: FxEngine,
    amount: f32,
    input_gain: f32,
    reverb_time: f32,
    diffusion: f32,
    lp: f32,
    lp_decay_1: f32,
    lp_decay_2: f32,
}

impl Reverb {
    fn init(format: Format) -> Self {
        let mut engine = FxEngine::init(16_384, format);
        engine.set_lfo_frequency(0, 0.5 / 32_000.0);
        engine.set_lfo_frequency(1, 0.3 / 32_000.0);
        Self {
            engine,
            amount: 0.0,
            input_gain: 0.0,
            reverb_time: 0.0,
            diffusion: 0.625,
            lp: 0.7,
            lp_decay_1: 0.0,
            lp_decay_2: 0.0,
        }
    }

    #[expect(
        clippy::similar_names,
        clippy::almost_swapped,
        reason = "Reverb::Process, transcribed with its names and its Write(apout) then Load(apout)"
    )]
    fn process(&mut self, in_out: &mut [f32], size: usize) {
        let [ap1, ap2, ap3, ap4, dap1a, dap1b, del1, dap2a, dap2b, del2] =
            delay_lines([113, 162, 241, 399, 1653, 2038, 3411, 1913, 1663, 4782]);
        let kap = self.diffusion;
        let klp = self.lp;
        let krt = self.reverb_time;
        let amount = self.amount;
        let gain = self.input_gain;
        let mut lp_1 = self.lp_decay_1;
        let mut lp_2 = self.lp_decay_2;
        let e = &mut self.engine;
        for frame in 0..size {
            let mut c = e.start();

            e.interpolate(&mut c, ap1, 10.0, 0, 60.0, 1.0);
            e.write(&mut c, ap1, 100, 0.0);

            c.accumulator += (in_out[2 * frame] + in_out[2 * frame + 1]) * gain;

            for line in [ap1, ap2, ap3, ap4] {
                e.read(&mut c, line, TAIL, kap);
                e.write_all_pass(&mut c, line, 0, -kap);
            }
            let apout = c.accumulator;

            c.accumulator = apout;
            e.interpolate(&mut c, del2, 4_680.0, 1, 100.0, krt);
            lp(&mut c, &mut lp_1, klp);
            e.read(&mut c, dap1a, TAIL, -kap);
            e.write_all_pass(&mut c, dap1a, 0, kap);
            e.read(&mut c, dap1b, TAIL, kap);
            e.write_all_pass(&mut c, dap1b, 0, -kap);
            e.write(&mut c, del1, 0, 2.0);
            let wet = c.accumulator;
            c.accumulator *= 0.0;

            in_out[2 * frame] += (wet - in_out[2 * frame]) * amount;

            c.accumulator = apout;
            e.read(&mut c, del1, TAIL, krt);
            lp(&mut c, &mut lp_2, klp);
            e.read(&mut c, dap2a, TAIL, kap);
            e.write_all_pass(&mut c, dap2a, 0, -kap);
            e.read(&mut c, dap2b, TAIL, -kap);
            e.write_all_pass(&mut c, dap2b, 0, kap);
            e.write(&mut c, del2, 0, 2.0);
            let wet = c.accumulator;
            c.accumulator *= 0.0;

            in_out[2 * frame + 1] += (wet - in_out[2 * frame + 1]) * amount;
        }
        self.lp_decay_1 = lp_1;
        self.lp_decay_2 = lp_2;
    }
}

pub(crate) struct GranularProcessor {
    freeze_lp: f32,
    random: Random,
    lut_window: Vec<f32>,
    player: GranularSamplePlayer,
    diffuser: Diffuser,
    reverb: Reverb,
    fb_filter: [Svf; 2],
    buffer_16: [AudioBuffer; 2],
    in_: [f32; 2 * K_MAX_BLOCK_SIZE],
    out: [f32; 2 * K_MAX_BLOCK_SIZE],
    fb: [f32; 2 * K_MAX_BLOCK_SIZE],
    pub(crate) parameters: Parameters,
}

fn window_table() -> Vec<f32> {
    (0..=4_096)
        .map(|step| {
            let t = f64::from(step) / 4_096.0;
            #[expect(clippy::cast_possible_truncation, reason = "the float table of resources.cc")]
            #[expect(clippy::manual_midpoint, reason = "the formula of lookup_tables.py")]
            let value = (1.0 - ((t * core::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
            value
        })
        .collect()
}

impl GranularProcessor {
    pub(crate) fn new(reverb_format: Format) -> Self {
        let mut fb_filter = [Svf::default(), Svf::default()];
        for filter in &mut fb_filter {
            filter.init();
        }
        Self {
            freeze_lp: 0.0,
            random: Random { rng_state: 0x21 },
            lut_window: window_table(),
            player: GranularSamplePlayer::init((32 * 16) >> 4),
            diffuser: Diffuser { engine: FxEngine::init(2_048, Format::ThirtyTwoBit), amount: 0.0 },
            reverb: Reverb::init(reverb_format),
            fb_filter,
            buffer_16: [AudioBuffer::init(BUFFER_SAMPLES), AudioBuffer::init(BUFFER_SAMPLES)],
            in_: [0.0; 2 * K_MAX_BLOCK_SIZE],
            out: [0.0; 2 * K_MAX_BLOCK_SIZE],
            fb: [0.0; 2 * K_MAX_BLOCK_SIZE],
            parameters: Parameters::default(),
        }
    }

    fn process_granular(&mut self, size: usize) {
        for i in 0..2 {
            self.buffer_16[i].write_fade(&self.in_, i, int_of(size), 2, !self.parameters.freeze);
        }

        let parameters = &mut self.parameters;
        parameters.granular_use_deterministic_seed = parameters.density < 0.5;
        if parameters.density >= 0.53 {
            parameters.granular_overlap = (parameters.density - 0.53) * 2.12;
        } else if parameters.density <= 0.47 {
            parameters.granular_overlap = (0.47 - parameters.density) * 2.12;
        } else {
            parameters.granular_overlap = 0.0;
        }
        parameters.granular_window_shape =
            if parameters.texture < 0.75 { parameters.texture * 1.333 } else { 1.0 };

        let parameters = self.parameters;
        self.player.play(
            &mut self.random,
            &self.buffer_16,
            &self.lut_window,
            &parameters,
            &mut self.out,
            size,
        );
    }

    pub(crate) fn process(&mut self, input: &[i16], output: &mut [f32], size: usize) {
        for i in 0..size {
            self.in_[2 * i] = f32::from(input[2 * i]) / 32_768.0;
            self.in_[2 * i + 1] = f32::from(input[2 * i + 1]) / 32_768.0;
        }

        let freeze_target = if self.parameters.freeze { 1.0 } else { 0.0 };
        self.freeze_lp += 0.0005 * (freeze_target - self.freeze_lp);
        let feedback = self.parameters.feedback;
        let cutoff = (20.0 + 100.0 * feedback * feedback) / SAMPLE_RATE;
        self.fb_filter[0].set_f_q(cutoff, 1.0, FrequencyApproximation::Fast);
        let [first, second] = &mut self.fb_filter;
        second.set(first);
        for i in 0..size {
            self.fb[2 * i] = self.fb_filter[0].process(self.fb[2 * i], FilterMode::HighPass);
        }
        for i in 0..size {
            self.fb[2 * i + 1] =
                self.fb_filter[1].process(self.fb[2 * i + 1], FilterMode::HighPass);
        }
        let fb_gain = feedback * (1.0 - self.freeze_lp);
        for i in 0..size {
            self.in_[2 * i] += fb_gain
                * (soft_limit(fb_gain * 1.4 * self.fb[2 * i] + self.in_[2 * i]) - self.in_[2 * i]);
            self.in_[2 * i + 1] += fb_gain
                * (soft_limit(fb_gain * 1.4 * self.fb[2 * i + 1] + self.in_[2 * i + 1])
                    - self.in_[2 * i + 1]);
        }

        self.process_granular(size);

        let texture = self.parameters.texture;
        let diffusion = if texture > 0.75 { (texture - 0.75) * 4.0 } else { 0.0 };
        self.diffuser.amount = diffusion;
        self.diffuser.process(&mut self.out, size);

        self.fb[..2 * size].copy_from_slice(&self.out[..2 * size]);

        let mut reverb_amount = self.parameters.reverb * 0.95;
        reverb_amount += feedback * (2.0 - feedback) * self.freeze_lp;
        reverb_amount = reverb_amount.clamp(0.0, 1.0);

        self.reverb.amount = reverb_amount * 0.54;
        self.reverb.diffusion = 0.7;
        self.reverb.reverb_time = 0.35 + 0.63 * reverb_amount;
        self.reverb.input_gain = 0.2;
        self.reverb.lp = 0.6 + 0.37 * feedback;
        self.reverb.process(&mut self.out, size);

        output[..2 * size].copy_from_slice(&self.out[..2 * size]);
    }
}
