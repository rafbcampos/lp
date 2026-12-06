// A literal transcription of Open303::getSample and the objects it drives (rosic_Open303,
// rosic_TeeBeeFilter in mode TB_303, rosic_BlendOscillator, rosic_MipMappedWaveTable,
// rosic_AnalogEnvelope, rosic_DecayEnvelope, rosic_LeakyIntegrator, rosic_OnePoleFilter,
// rosic_BiquadFilter, rosic_EllipticQuarterBandFilter) by Robin Schmidt, Copyright (c) 2009
// Robin Schmidt, MIT licence, at the commit PROVENANCE.md names. Ooura's FFT is replaced by a
// direct DFT with the same packing and normalisation; the sequencer and the note list are left
// out, since the tests call triggerNote, slideToNote and releaseNote as noteOn would.

extern crate std;

use std::f64::consts::{PI, SQRT_2};
use std::vec;
use std::vec::Vec;

const TINY: f64 = f32::MIN_POSITIVE as f64;
const ONE_OVER_SQRT2: f64 = std::f64::consts::FRAC_1_SQRT_2;
const TABLE_LENGTH: usize = 2048;
const NUM_TABLES: usize = 12;
const OVERSAMPLING: usize = 4;

fn db2amp(db: f64) -> f64 {
    (db * 0.115_129_254_649_702_28).exp()
}

fn amp2db(amp: f64) -> f64 {
    8.685_889_638_065_037 * amp.ln()
}

fn pitch_to_freq(pitch: f64, master_tune_a4: f64) -> f64 {
    master_tune_a4 * 0.018_581_361_171_917_516 * (0.057_762_265_046_662_11 * pitch).exp()
}

fn lin_to_lin(input: f64, in_min: f64, in_max: f64, out_min: f64, out_max: f64) -> f64 {
    let mut tmp = (input - in_min) / (in_max - in_min);
    tmp *= out_max - out_min;
    tmp += out_min;
    tmp
}

fn exp_to_lin(input: f64, in_min: f64, in_max: f64, out_min: f64, out_max: f64) -> f64 {
    let tmp = (input / in_min).ln() / (in_max / in_min).ln();
    out_min + tmp * (out_max - out_min)
}

#[expect(clippy::cast_possible_truncation, reason = "the C (int) cast")]
fn round_to_int(x: f64) -> i32 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor as i32 + 1 } else { floor as i32 }
}

#[expect(clippy::cast_possible_truncation, reason = "the C (int) cast")]
fn floor_int(x: f64) -> i32 {
    x.floor() as i32
}

fn expofdbl(value: f64) -> i32 {
    i32::try_from((value.to_bits() & 0x7FFF_FFFF_FFFF_FFFF) >> 52).expect("an exponent") - 1023
}

fn at(index: i32) -> usize {
    usize::try_from(index).expect("a valid C index")
}

#[expect(clippy::cast_precision_loss, reason = "small C integers")]
fn dbl(x: usize) -> f64 {
    x as f64
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Saw303,
    Square303,
}

struct MipMappedWaveTable {
    table_set: Vec<Vec<f64>>,
}

impl MipMappedWaveTable {
    fn new(waveform: Shape) -> Self {
        let mut prototype = vec![0.0; TABLE_LENGTH];
        let n = i32::try_from(TABLE_LENGTH).expect("a table length");
        let k = 0.5;
        let n1 = round_to_int(k * f64::from(n - 1)).clamp(1, n - 1);
        let n2 = n - n1;
        let s1 = 1.0 / f64::from(n1 - 1);
        let s2 = 1.0 / f64::from(n2);
        for i in 0..n1 {
            prototype[at(i)] = s1 * f64::from(i);
        }
        for i in n1..n {
            prototype[at(i)] = -1.0 + s2 * f64::from(i - n1);
        }
        if waveform == Shape::Square303 {
            let tanh_shaper_factor = db2amp(36.9);
            let tanh_shaper_offset = 4.37;
            let square_phase_shift = 180.0;
            for x in &mut prototype {
                *x = -(tanh_shaper_factor * *x + tanh_shaper_offset).tanh();
            }
            let shift = round_to_int(f64::from(n) * square_phase_shift / 360.0);
            prototype.rotate_right(at(shift));
        }
        let mut table = Self { table_set: vec![vec![0.0; TABLE_LENGTH + 4]; NUM_TABLES] };
        table.generate_mip_map(&prototype);
        table
    }

    fn generate_mip_map(&mut self, prototype: &[f64]) {
        self.table_set[0][..TABLE_LENGTH].copy_from_slice(prototype);
        guard(&mut self.table_set[0]);
        let mut spectrum = transform_real_signal(prototype);
        spectrum[0] = 0.0;
        spectrum[1] = 0.0;
        for (t, table) in self.table_set.iter_mut().enumerate().skip(1) {
            let low_bin = TABLE_LENGTH >> t;
            let high_bin = TABLE_LENGTH >> (t - 1);
            for value in &mut spectrum[low_bin..high_bin] {
                *value = 0.0;
            }
            let signal = transform_symmetric_spectrum(&spectrum);
            table[..TABLE_LENGTH].copy_from_slice(&signal);
            guard(table);
        }
    }

    fn get_value_linear(&self, integer_part: i32, fractional_part: f64, table_index: i32) -> f64 {
        let table_index = if table_index <= 0 {
            0
        } else if table_index > i32::try_from(NUM_TABLES).expect("a count") {
            11
        } else {
            table_index
        };
        let table = &self.table_set[at(table_index)];
        (1.0 - fractional_part) * table[at(integer_part)]
            + fractional_part * table[at(integer_part + 1)]
    }
}

fn guard(table: &mut [f64]) {
    for i in 0..4 {
        table[TABLE_LENGTH + i] = table[i];
    }
}

fn transform_real_signal(signal: &[f64]) -> Vec<f64> {
    let mut packed = vec![0.0; TABLE_LENGTH];
    for k in 0..=TABLE_LENGTH / 2 {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in signal.iter().enumerate() {
            let angle = 2.0 * PI * dbl((k * n) % TABLE_LENGTH) / dbl(TABLE_LENGTH);
            re += x * angle.cos();
            im -= x * angle.sin();
        }
        match k {
            0 => packed[0] = re,
            k if k == TABLE_LENGTH / 2 => packed[1] = re,
            k => {
                packed[2 * k] = re;
                packed[2 * k + 1] = im;
            }
        }
    }
    packed
}

fn transform_symmetric_spectrum(packed: &[f64]) -> Vec<f64> {
    let scale = 1.0 / dbl(TABLE_LENGTH);
    (0..TABLE_LENGTH)
        .map(|n| {
            let nyquist = if n % 2 == 0 { packed[1] } else { -packed[1] };
            let mut sum = packed[0] + nyquist;
            for k in 1..TABLE_LENGTH / 2 {
                let (re, im) = (packed[2 * k], packed[2 * k + 1]);
                if re == 0.0 && im == 0.0 {
                    continue;
                }
                let angle = 2.0 * PI * dbl((k * n) % TABLE_LENGTH) / dbl(TABLE_LENGTH);
                sum += 2.0 * (re * angle.cos() - im * angle.sin());
            }
            sum * scale
        })
        .collect()
}

struct BlendOscillator {
    table_length_dbl: f64,
    sample_rate_rec: f64,
    freq: f64,
    increment: f64,
    phase_index: f64,
    start_index: f64,
    blend: f64,
    wave_table1: MipMappedWaveTable,
    wave_table2: MipMappedWaveTable,
}

impl BlendOscillator {
    fn new() -> Self {
        Self {
            table_length_dbl: dbl(TABLE_LENGTH),
            sample_rate_rec: 1.0 / 44_100.0,
            freq: 440.0,
            increment: dbl(TABLE_LENGTH) * 440.0 / 44_100.0,
            phase_index: 0.0,
            start_index: 0.0,
            blend: 0.0,
            wave_table1: MipMappedWaveTable::new(Shape::Saw303),
            wave_table2: MipMappedWaveTable::new(Shape::Square303),
        }
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.sample_rate_rec = 1.0 / new_sample_rate;
        self.increment = self.table_length_dbl * self.freq * self.sample_rate_rec;
    }

    fn set_frequency(&mut self, new_frequency: f64) {
        if new_frequency > 0.0 && new_frequency < 20_000.0 {
            self.freq = new_frequency;
        }
    }

    fn calculate_increment(&mut self) {
        self.increment = self.table_length_dbl * self.freq * self.sample_rate_rec;
    }

    fn reset_phase(&mut self) {
        self.phase_index = self.start_index;
    }

    fn get_sample(&mut self) -> f64 {
        let mut table_number = expofdbl(self.increment);
        table_number += 2;
        while self.phase_index >= self.table_length_dbl {
            self.phase_index -= self.table_length_dbl;
        }
        let int_index = floor_int(self.phase_index);
        let frac = self.phase_index - f64::from(int_index);
        let out1 =
            (1.0 - self.blend) * self.wave_table1.get_value_linear(int_index, frac, table_number);
        let mut out2 =
            self.blend * self.wave_table2.get_value_linear(int_index, frac, table_number);
        out2 *= 0.5;
        self.phase_index += self.increment;
        out1 + out2
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OnePoleMode {
    Highpass,
    Allpass,
}

struct OnePoleFilter {
    mode: OnePoleMode,
    cutoff: f64,
    sample_rate_rec: f64,
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl OnePoleFilter {
    fn new(mode: OnePoleMode) -> Self {
        let mut filter = Self {
            mode,
            cutoff: 20_000.0,
            sample_rate_rec: 1.0 / 44_100.0,
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            x1: 0.0,
            y1: 0.0,
        };
        filter.calc_coeffs();
        filter
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.sample_rate_rec = 1.0 / new_sample_rate;
        self.calc_coeffs();
    }

    fn set_cutoff(&mut self, new_cutoff: f64) {
        self.cutoff =
            if new_cutoff > 0.0 && new_cutoff <= 20_000.0 { new_cutoff } else { 20_000.0 };
        self.calc_coeffs();
    }

    fn calc_coeffs(&mut self) {
        match self.mode {
            OnePoleMode::Highpass => {
                let x = (-2.0 * PI * self.cutoff * self.sample_rate_rec).exp();
                self.b0 = f64::midpoint(1.0, x);
                self.b1 = -0.5 * (1.0 + x);
                self.a1 = x;
            }
            OnePoleMode::Allpass => {
                let t = (PI * self.cutoff * self.sample_rate_rec).tan();
                let x = (t - 1.0) / (t + 1.0);
                self.b0 = x;
                self.b1 = 1.0;
                self.a1 = -x;
            }
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn get_sample(&mut self, input: f64) -> f64 {
        self.y1 = self.b0 * input + self.b1 * self.x1 + self.a1 * self.y1 + TINY;
        self.x1 = input;
        self.y1
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BiquadMode {
    Lowpass12,
    Bandreject,
}

struct BiquadFilter {
    mode: BiquadMode,
    frequency: f64,
    gain: f64,
    bandwidth: f64,
    sample_rate: f64,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadFilter {
    fn new(mode: BiquadMode) -> Self {
        let mut filter = Self {
            mode,
            frequency: 1_000.0,
            gain: 0.0,
            bandwidth: 2.0 * (1.0 / 2.0_f64.sqrt()).asinh() / 2.0_f64.ln(),
            sample_rate: 44_100.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        filter.calc_coeffs();
        filter
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.sample_rate = new_sample_rate;
        self.calc_coeffs();
    }

    fn set_frequency(&mut self, new_frequency: f64) {
        self.frequency = new_frequency;
        self.calc_coeffs();
    }

    fn set_gain(&mut self, new_gain: f64) {
        self.gain = new_gain;
        self.calc_coeffs();
    }

    fn set_bandwidth(&mut self, new_bandwidth: f64) {
        self.bandwidth = new_bandwidth;
        self.calc_coeffs();
    }

    fn calc_coeffs(&mut self) {
        let w = 2.0 * PI * self.frequency / self.sample_rate;
        let (s, c) = w.sin_cos();
        match self.mode {
            BiquadMode::Lowpass12 => {
                let q = db2amp(self.gain);
                let alpha = s / (2.0 * q);
                let scale = 1.0 / (1.0 + alpha);
                self.a1 = 2.0 * c * scale;
                self.a2 = (alpha - 1.0) * scale;
                self.b1 = (1.0 - c) * scale;
                self.b0 = 0.5 * self.b1;
                self.b2 = self.b0;
            }
            BiquadMode::Bandreject => {
                let alpha = s * (0.5 * 2.0_f64.ln() * self.bandwidth * w / s).sinh();
                let scale = 1.0 / (1.0 + alpha);
                self.a1 = 2.0 * c * scale;
                self.a2 = (alpha - 1.0) * scale;
                self.b0 = scale;
                self.b1 = -2.0 * c * scale;
                self.b2 = scale;
            }
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn get_sample(&mut self, input: f64) -> f64 {
        let y = self.b0 * input
            + self.b1 * self.x1
            + self.b2 * self.x2
            + self.a1 * self.y1
            + self.a2 * self.y2
            + TINY;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

struct TeeBeeFilter {
    b0: f64,
    y1: f64,
    y2: f64,
    y3: f64,
    y4: f64,
    k: f64,
    g: f64,
    cutoff: f64,
    resonance_skewed: f64,
    two_pi_over_sample_rate: f64,
    feedback_highpass: OnePoleFilter,
}

impl TeeBeeFilter {
    fn new() -> Self {
        let mut feedback_highpass = OnePoleFilter::new(OnePoleMode::Highpass);
        feedback_highpass.set_cutoff(150.0);
        let mut filter = Self {
            b0: 0.0,
            y1: 0.0,
            y2: 0.0,
            y3: 0.0,
            y4: 0.0,
            k: 0.0,
            g: 1.0,
            cutoff: 1_000.0,
            resonance_skewed: 0.0,
            two_pi_over_sample_rate: 2.0 * PI / 44_100.0,
            feedback_highpass,
        };
        filter.calculate_coefficients_approx4();
        filter
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.two_pi_over_sample_rate = 2.0 * PI / new_sample_rate;
        self.feedback_highpass.set_sample_rate(new_sample_rate);
        self.calculate_coefficients_approx4();
    }

    fn set_cutoff(&mut self, new_cutoff: f64) {
        if new_cutoff.to_bits() != self.cutoff.to_bits() {
            self.cutoff = new_cutoff.clamp(200.0, 20_000.0);
            self.calculate_coefficients_approx4();
        }
    }

    fn set_resonance(&mut self, new_resonance: f64) {
        let resonance_raw = 0.01 * new_resonance;
        self.resonance_skewed = (1.0 - (-3.0 * resonance_raw).exp()) / (1.0 - (-3.0_f64).exp());
        self.calculate_coefficients_approx4();
    }

    fn calculate_coefficients_approx4(&mut self) {
        let wc = self.two_pi_over_sample_rate * self.cutoff;
        let r = self.resonance_skewed;
        let fx = wc * ONE_OVER_SQRT2 / (2.0 * PI);
        self.b0 = (0.000_455_223_46 + 6.192_218_9 * fx)
            / (1.0 + 12.358_354 * fx + 4.415_634_5 * (fx * fx));
        self.k = fx
            * (fx
                * (fx * (fx * (fx * (fx + 7_198.699_7) - 5_837.791_7) - 476.473_08) + 614.956_11)
                + 213.871_26)
            + 16.998_792;
        self.g = self.k * 0.058_823_529_411_764_705;
        self.g = (self.g - 1.0) * r + 1.0;
        self.g *= 1.0 + r;
        self.k *= r;
    }

    fn shape(x: f64) -> f64 {
        let r6 = 1.0 / 6.0;
        let x = x.clamp(-SQRT_2, SQRT_2);
        x - r6 * x * x * x
    }

    fn reset(&mut self) {
        self.feedback_highpass.reset();
        self.y1 = 0.0;
        self.y2 = 0.0;
        self.y3 = 0.0;
        self.y4 = 0.0;
    }

    fn get_sample(&mut self, input: f64) -> f64 {
        let y0 = input - self.feedback_highpass.get_sample(self.k * Self::shape(self.y4));
        self.y1 += 2.0 * self.b0 * (y0 - self.y1 + self.y2);
        self.y2 += self.b0 * (self.y1 - 2.0 * self.y2 + self.y3);
        self.y3 += self.b0 * (self.y2 - 2.0 * self.y3 + self.y4);
        self.y4 += self.b0 * (self.y3 - 2.0 * self.y4);
        2.0 * self.g * self.y4
    }
}

struct AnalogEnvelope {
    sample_rate: f64,
    start_level: f64,
    attack_time: f64,
    peak_level: f64,
    hold_time: f64,
    decay_time: f64,
    sustain_level: f64,
    release_time: f64,
    end_level: f64,
    time: f64,
    time_scale: f64,
    increment: f64,
    tau_scale: f64,
    peak_scale: f64,
    attack_coeff: f64,
    decay_coeff: f64,
    release_coeff: f64,
    att_plus_hld: f64,
    att_plus_hld_plus_dec: f64,
    previous_output: f64,
    note_is_on: bool,
}

impl AnalogEnvelope {
    fn new() -> Self {
        let mut envelope = Self {
            sample_rate: 44_100.0,
            start_level: 0.0,
            attack_time: 0.0,
            peak_level: 1.0,
            hold_time: 0.0,
            decay_time: 0.1,
            sustain_level: 0.5,
            release_time: 0.01,
            end_level: 0.0,
            time: 0.0,
            time_scale: 1.0,
            increment: 1_000.0 / 44_100.0,
            tau_scale: 1.0,
            peak_scale: 1.0,
            attack_coeff: 1.0,
            decay_coeff: 1.0,
            release_coeff: 1.0,
            att_plus_hld: 0.0,
            att_plus_hld_plus_dec: 0.0,
            previous_output: 0.0,
            note_is_on: false,
        };
        envelope.set_attack(envelope.attack_time);
        envelope.set_decay(envelope.decay_time);
        envelope.set_release(envelope.release_time);
        envelope
    }

    fn coefficient(&self, time: f64) -> f64 {
        let tau = (self.sample_rate * 0.001 * time) * self.tau_scale / self.time_scale;
        1.0 - (-1.0 / tau).exp()
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.sample_rate = new_sample_rate;
        self.increment = 1_000.0 * self.time_scale / self.sample_rate;
        self.set_attack(self.attack_time);
        self.set_decay(self.decay_time);
        self.set_release(self.release_time);
    }

    fn set_attack(&mut self, new_attack_time: f64) {
        if new_attack_time > 0.0 {
            self.attack_time = new_attack_time;
            self.attack_coeff = self.coefficient(new_attack_time);
        } else {
            self.attack_time = 0.0;
            self.attack_coeff = 1.0;
        }
        self.calculate_accumulated_times();
    }

    fn set_decay(&mut self, new_decay_time: f64) {
        if new_decay_time > 0.0 {
            self.decay_time = new_decay_time;
            self.decay_coeff = self.coefficient(new_decay_time);
        } else {
            self.decay_time = 0.0;
            self.decay_coeff = 1.0;
        }
        self.calculate_accumulated_times();
    }

    fn set_release(&mut self, new_release_time: f64) {
        if new_release_time > 0.0 {
            self.release_time = new_release_time;
            self.release_coeff = self.coefficient(new_release_time);
        } else {
            self.release_time = 0.0;
            self.release_coeff = 1.0;
        }
        self.calculate_accumulated_times();
    }

    fn set_sustain_level(&mut self, new_sustain_level: f64) {
        self.sustain_level = new_sustain_level;
    }

    fn set_tau_scale(&mut self, new_tau_scale: f64) {
        self.tau_scale = new_tau_scale;
        self.set_attack(self.attack_time);
        self.set_decay(self.decay_time);
        self.set_release(self.release_time);
    }

    fn calculate_accumulated_times(&mut self) {
        self.att_plus_hld = self.attack_time + self.hold_time;
        self.att_plus_hld_plus_dec = self.att_plus_hld + self.decay_time;
    }

    fn note_on(&mut self, start_from_current_level: bool) {
        if !start_from_current_level {
            self.previous_output = self.start_level;
        }
        self.time = 0.0;
        self.note_is_on = true;
    }

    fn note_off(&mut self) {
        self.note_is_on = false;
        self.time = self.attack_time + self.hold_time + self.decay_time + self.increment;
    }

    fn is_note_on(&self) -> bool {
        self.note_is_on
    }

    fn get_sample(&mut self) -> f64 {
        let out;
        if self.time <= self.att_plus_hld {
            out = self.previous_output
                + self.attack_coeff * (self.peak_scale * self.peak_level - self.previous_output);
            self.time += self.increment;
        } else if self.time <= self.att_plus_hld_plus_dec {
            out = self.previous_output
                + self.decay_coeff * (self.sustain_level - self.previous_output);
            self.time += self.increment;
        } else if self.note_is_on {
            out = self.previous_output
                + self.decay_coeff * (self.sustain_level - self.previous_output);
        } else {
            out =
                self.previous_output + self.release_coeff * (self.end_level - self.previous_output);
            self.time += self.increment;
        }
        self.previous_output = out;
        out
    }
}

struct DecayEnvelope {
    c: f64,
    y: f64,
    y_init: f64,
    tau: f64,
    fs: f64,
}

impl DecayEnvelope {
    fn new() -> Self {
        let mut envelope = Self { c: 1.0, y: 1.0, y_init: 1.0, tau: 200.0, fs: 44_100.0 };
        envelope.calculate_coefficient();
        envelope
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.fs = new_sample_rate;
        self.calculate_coefficient();
    }

    fn set_decay_time_constant(&mut self, new_time_constant: f64) {
        if new_time_constant > 0.001 {
            self.tau = new_time_constant;
            self.calculate_coefficient();
        }
    }

    fn trigger(&mut self) {
        self.y = self.y_init;
    }

    fn calculate_coefficient(&mut self) {
        self.c = (-1.0 / (0.001 * self.tau * self.fs)).exp();
        self.y_init = 1.0 / self.c;
    }

    fn get_sample(&mut self) -> f64 {
        self.y *= self.c;
        self.y
    }
}

struct LeakyIntegrator {
    coeff: f64,
    y1: f64,
    sample_rate: f64,
    tau: f64,
}

impl LeakyIntegrator {
    fn new() -> Self {
        let mut integrator = Self { coeff: 0.0, y1: 0.0, sample_rate: 44_100.0, tau: 10.0 };
        integrator.calculate_coefficient();
        integrator
    }

    fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.sample_rate = new_sample_rate;
        self.calculate_coefficient();
    }

    fn set_time_constant(&mut self, new_time_constant: f64) {
        if new_time_constant >= 0.0 && new_time_constant.to_bits() != self.tau.to_bits() {
            self.tau = new_time_constant;
            self.calculate_coefficient();
        }
    }

    fn set_state(&mut self, state: f64) {
        self.y1 = state;
    }

    fn calculate_coefficient(&mut self) {
        self.coeff =
            if self.tau > 0.0 { (-1.0 / (self.sample_rate * 0.001 * self.tau)).exp() } else { 0.0 };
    }

    fn get_sample(&mut self, input: f64) -> f64 {
        self.y1 = input + self.coeff * (self.y1 - input);
        self.y1
    }
}

#[derive(Default)]
struct EllipticQuarterBandFilter {
    w: [f64; 12],
}

impl EllipticQuarterBandFilter {
    fn reset(&mut self) {
        self.w = [0.0; 12];
    }

    fn get_sample(&mut self, input: f64) -> f64 {
        let a01 = -9.189_160_465_218_947;
        let a02 = 40.177_553_696_870_5;
        let a03 = -110.116_366_617_711_78;
        let a04 = 210.185_066_120_781_95;
        let a05 = -293.847_447_719_032_4;
        let a06 = 308.163_455_583_592_34;
        let a07 = -244.067_867_803_842_43;
        let a08 = 144.818_779_113_927_38;
        let a09 = -62.770_692_151_724_2;
        let a10 = 18.867_762_095_902_137;
        let a11 = -3.532_709_423_055_184_8;
        let a12 = 0.311_831_892_752_031_5;

        let b00 = 0.000_136_717_320_999_456_28;
        let b01 = -0.000_555_385_012_656_063_8;
        let b02 = 0.001_368_188_763_629_638_7;
        let b03 = -0.002_215_856_649_071_185_2;
        let b04 = 0.002_832_009_100_727_832_2;
        let b05 = -0.002_977_693_315_109_041_3;
        let b06 = 0.003_028_362_824_351_499;
        let b07 = -0.002_977_693_315_109_041_3;
        let b08 = 0.002_832_009_100_727_833;
        let b09 = -0.002_215_856_649_071_186;
        let b10 = 0.001_368_188_763_629_639_3;
        let b11 = -0.000_555_385_012_656_063_8;
        let b12 = 0.000_136_717_320_999_456_36;

        let w = &self.w;
        let tmp = (input + TINY)
            - ((a01 * w[0] + a02 * w[1]) + (a03 * w[2] + a04 * w[3]))
            - ((a05 * w[4] + a06 * w[5]) + (a07 * w[6] + a08 * w[7]))
            - ((a09 * w[8] + a10 * w[9]) + (a11 * w[10] + a12 * w[11]));

        let y = b00 * tmp
            + ((b01 * w[0] + b02 * w[1]) + (b03 * w[2] + b04 * w[3]))
            + ((b05 * w[4] + b06 * w[5]) + (b07 * w[6] + b08 * w[7]))
            + ((b09 * w[8] + b10 * w[9]) + (b11 * w[10] + b12 * w[11]));

        self.w.copy_within(0..11, 1);
        self.w[0] = tmp;
        y
    }
}

pub(crate) struct Open303 {
    tuning: f64,
    amp_scaler: f64,
    osc_freq: f64,
    accent: f64,
    cutoff: f64,
    env_mod: f64,
    env_offset: f64,
    env_scaler: f64,
    normal_decay: f64,
    accent_decay: f64,
    normal_amp_release: f64,
    accent_amp_release: f64,
    accent_gain: f64,
    pitch_wheel_factor: f64,
    n1: f64,
    n2: f64,
    idle: bool,
    oscillator: BlendOscillator,
    filter: TeeBeeFilter,
    amp_env: AnalogEnvelope,
    main_env: DecayEnvelope,
    pitch_slew_limiter: LeakyIntegrator,
    amp_de_clicker: BiquadFilter,
    rc1: LeakyIntegrator,
    rc2: LeakyIntegrator,
    highpass1: OnePoleFilter,
    highpass2: OnePoleFilter,
    allpass: OnePoleFilter,
    notch: BiquadFilter,
    anti_alias_filter: EllipticQuarterBandFilter,
}

impl Open303 {
    pub(crate) fn new() -> Self {
        let mut synth = Self {
            tuning: 440.0,
            amp_scaler: 1.0,
            osc_freq: 440.0,
            accent: 0.0,
            cutoff: 1_000.0,
            env_mod: 25.0,
            env_offset: 0.0,
            env_scaler: 0.0,
            normal_decay: 1_000.0,
            accent_decay: 200.0,
            normal_amp_release: 1.0,
            accent_amp_release: 50.0,
            accent_gain: 0.0,
            pitch_wheel_factor: 1.0,
            n1: 1.0,
            n2: 1.0,
            idle: true,
            oscillator: BlendOscillator::new(),
            filter: TeeBeeFilter::new(),
            amp_env: AnalogEnvelope::new(),
            main_env: DecayEnvelope::new(),
            pitch_slew_limiter: LeakyIntegrator::new(),
            amp_de_clicker: BiquadFilter::new(BiquadMode::Lowpass12),
            rc1: LeakyIntegrator::new(),
            rc2: LeakyIntegrator::new(),
            highpass1: OnePoleFilter::new(OnePoleMode::Highpass),
            highpass2: OnePoleFilter::new(OnePoleMode::Highpass),
            allpass: OnePoleFilter::new(OnePoleMode::Allpass),
            notch: BiquadFilter::new(BiquadMode::Bandreject),
            anti_alias_filter: EllipticQuarterBandFilter::default(),
        };
        synth.set_volume(-12.0);
        synth.set_env_mod(25.0);
        synth.amp_env.set_attack(0.0);
        synth.amp_env.set_decay(1_230.0);
        synth.amp_env.set_sustain_level(0.0);
        synth.amp_env.set_release(0.5);
        synth.amp_env.set_tau_scale(1.0);
        synth.pitch_slew_limiter.set_time_constant(60.0);
        synth.amp_de_clicker.set_gain(amp2db(0.5_f64.sqrt()));
        synth.amp_de_clicker.set_frequency(200.0);
        synth.rc1.set_time_constant(0.0);
        synth.rc2.set_time_constant(15.0);
        synth.set_sample_rate(44_100.0);
        synth.highpass1.set_cutoff(44.486);
        synth.highpass2.set_cutoff(24.167);
        synth.allpass.set_cutoff(14.008);
        synth.notch.set_frequency(7.516_4);
        synth.notch.set_bandwidth(4.7);
        synth.filter.feedback_highpass.set_cutoff(150.0);
        synth
    }

    pub(crate) fn set_sample_rate(&mut self, new_sample_rate: f64) {
        self.main_env.set_sample_rate(new_sample_rate);
        self.amp_env.set_sample_rate(new_sample_rate);
        self.pitch_slew_limiter.set_sample_rate(new_sample_rate);
        self.amp_de_clicker.set_sample_rate(new_sample_rate);
        self.rc1.set_sample_rate(new_sample_rate);
        self.rc2.set_sample_rate(new_sample_rate);
        self.highpass2.set_sample_rate(new_sample_rate);
        self.allpass.set_sample_rate(new_sample_rate);
        self.notch.set_sample_rate(new_sample_rate);
        let oversampled = dbl(OVERSAMPLING) * new_sample_rate;
        self.highpass1.set_sample_rate(oversampled);
        self.oscillator.set_sample_rate(oversampled);
        self.filter.set_sample_rate(oversampled);
    }

    pub(crate) fn set_waveform(&mut self, new_waveform: f64) {
        self.oscillator.blend = new_waveform;
    }

    pub(crate) fn set_tuning(&mut self, new_tuning: f64) {
        self.tuning = new_tuning;
    }

    pub(crate) fn set_cutoff(&mut self, new_cutoff: f64) {
        self.cutoff = new_cutoff;
        self.calculate_env_mod_scaler_and_offset();
    }

    pub(crate) fn set_resonance(&mut self, new_resonance: f64) {
        self.filter.set_resonance(new_resonance);
    }

    pub(crate) fn set_env_mod(&mut self, new_env_mod: f64) {
        self.env_mod = new_env_mod;
        self.calculate_env_mod_scaler_and_offset();
    }

    pub(crate) fn set_decay(&mut self, new_decay: f64) {
        self.normal_decay = new_decay;
    }

    pub(crate) fn set_accent(&mut self, new_accent: f64) {
        self.accent = 0.01 * new_accent;
    }

    pub(crate) fn set_volume(&mut self, new_level: f64) {
        self.amp_scaler = db2amp(new_level);
    }

    pub(crate) fn set_slide_time(&mut self, new_slide_time: f64) {
        if new_slide_time >= 0.0 {
            self.pitch_slew_limiter.set_time_constant(0.2 * new_slide_time);
        }
    }

    pub(crate) fn trigger_note(&mut self, note_number: i32, has_accent: bool) {
        if self.idle {
            self.oscillator.reset_phase();
            self.filter.reset();
            self.highpass1.reset();
            self.highpass2.reset();
            self.allpass.reset();
            self.notch.reset();
            self.anti_alias_filter.reset();
            self.amp_de_clicker.reset();
        }
        self.set_accent_of_note(has_accent);
        self.osc_freq = pitch_to_freq(f64::from(note_number), self.tuning);
        self.pitch_slew_limiter.set_state(self.osc_freq);
        self.main_env.trigger();
        self.amp_env.note_on(true);
        self.idle = false;
    }

    pub(crate) fn slide_to_note(&mut self, note_number: i32, has_accent: bool) {
        self.osc_freq = pitch_to_freq(f64::from(note_number), self.tuning);
        self.set_accent_of_note(has_accent);
        self.idle = false;
    }

    pub(crate) fn release_note(&mut self) {
        self.amp_env.note_off();
    }

    fn set_accent_of_note(&mut self, has_accent: bool) {
        if has_accent {
            self.accent_gain = self.accent;
            self.set_main_env_decay(self.accent_decay);
            self.amp_env.set_release(self.accent_amp_release);
        } else {
            self.accent_gain = 0.0;
            self.set_main_env_decay(self.normal_decay);
            self.amp_env.set_release(self.normal_amp_release);
        }
    }

    fn set_main_env_decay(&mut self, new_decay: f64) {
        self.main_env.set_decay_time_constant(new_decay);
        self.n1 = 1.0;
        self.n2 = 1.0;
    }

    fn calculate_env_mod_scaler_and_offset(&mut self) {
        let c0 = 3.138_152_786_059_267e2;
        let c1 = 2.394_411_986_817_546e3;
        let o_f = 0.048_292_930_943_553;
        let o_c = 0.294_391_201_442_418;
        let s_lo_f = 3.773_996_325_111_173;
        let s_lo_c = 0.736_965_594_166_206;
        let s_hi_f = 4.194_548_788_411_135;
        let s_hi_c = 0.864_344_900_642_434;
        let e = lin_to_lin(self.env_mod, 0.0, 100.0, 0.0, 1.0);
        let c = exp_to_lin(self.cutoff, c0, c1, 0.0, 1.0);
        let s_lo = s_lo_f * e + s_lo_c;
        let s_hi = s_hi_f * e + s_hi_c;
        self.env_scaler = (1.0 - c) * s_lo + c * s_hi;
        self.env_offset = o_f * c + o_c;
    }

    pub(crate) fn get_sample(&mut self) -> f64 {
        if self.idle {
            return 0.0;
        }
        let inst_freq = self.pitch_slew_limiter.get_sample(self.osc_freq);
        self.oscillator.set_frequency(inst_freq * self.pitch_wheel_factor);
        self.oscillator.calculate_increment();

        let main_env_out = self.main_env.get_sample();
        let mut tmp1 = self.n1 * self.rc1.get_sample(main_env_out);
        let mut tmp2 = 0.0;
        if self.accent_gain > 0.0 {
            tmp2 = main_env_out;
        }
        tmp2 = self.n2 * self.rc2.get_sample(tmp2);
        tmp1 = self.env_scaler * (tmp1 - self.env_offset);
        tmp2 *= self.accent_gain;
        let inst_cutoff = self.cutoff * 2.0_f64.powf(tmp1 + tmp2);
        self.filter.set_cutoff(inst_cutoff);

        let mut amp_env_out = self.amp_env.get_sample();
        if self.amp_env.is_note_on() {
            amp_env_out += (0.45 + 4.0 * self.accent_gain) * main_env_out;
        }
        amp_env_out = self.amp_de_clicker.get_sample(amp_env_out);

        let mut tmp = 0.0;
        for _ in 1..=OVERSAMPLING {
            tmp = -self.oscillator.get_sample();
            tmp = self.highpass1.get_sample(tmp);
            tmp = self.filter.get_sample(tmp);
            tmp = self.anti_alias_filter.get_sample(tmp);
        }

        tmp = self.allpass.get_sample(tmp);
        tmp = self.highpass2.get_sample(tmp);
        tmp = self.notch.get_sample(tmp);
        tmp *= amp_env_out;
        tmp *= self.amp_scaler;
        self.idle = false;
        tmp
    }
}
