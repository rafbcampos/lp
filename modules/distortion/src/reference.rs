// A literal transcription of the single-input path of Warps' Modulator::Process through ALGORITHM_FOLD (SaturatingAmplifier without its noise gate, SampleRateConverter up and down, ProcessXmod, Xmod<ALGORITHM_FOLD>) by Emilie Gillet, Copyright 2014, 2015 Emilie Gillet, MIT licence, with stmlib's SoftLimit, SoftClip and Interpolate; see PROVENANCE.md.

extern crate std;

use std::vec;
use std::vec::Vec;

use crate::fold::mirrored;
use crate::fold_table::BIPOLAR_FOLD;

const K_OVERSAMPLING: usize = 6;
const FILTER_SIZE: usize = 48;
#[expect(
    clippy::unreadable_literal,
    clippy::excessive_precision,
    reason = "the filter as upstream printed it"
)]
const UP_HALF: [f32; 24] = [
    4.357278576e-04,
    -2.297029461e-03,
    -4.703810602e-03,
    -8.774604727e-03,
    -1.433899145e-02,
    -2.112793398e-02,
    -2.853108802e-02,
    -3.552868193e-02,
    -4.069862931e-02,
    -4.228981313e-02,
    -3.836519645e-02,
    -2.700780696e-02,
    -6.569014106e-03,
    2.407089704e-02,
    6.526452513e-02,
    1.164165703e-01,
    1.758932961e-01,
    2.410483237e-01,
    3.083744498e-01,
    3.737697127e-01,
    4.328923682e-01,
    4.815728403e-01,
    5.162355916e-01,
    5.342582974e-01,
];
#[expect(
    clippy::unreadable_literal,
    clippy::excessive_precision,
    reason = "the filter as upstream printed it"
)]
const DOWN_HALF: [f32; 24] = [
    7.262130960e-05,
    -3.828382434e-04,
    -7.839684337e-04,
    -1.462434121e-03,
    -2.389831909e-03,
    -3.521322331e-03,
    -4.755181337e-03,
    -5.921446989e-03,
    -6.783104885e-03,
    -7.048302188e-03,
    -6.394199409e-03,
    -4.501301159e-03,
    -1.094835684e-03,
    4.011816173e-03,
    1.087742085e-02,
    1.940276171e-02,
    2.931554935e-02,
    4.017472062e-02,
    5.139574163e-02,
    6.229495212e-02,
    7.214872804e-02,
    8.026214006e-02,
    8.603926526e-02,
    8.904304957e-02,
];

fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

fn soft_clip(x: f32) -> f32 {
    if x < -3.0 {
        -1.0
    } else if x > 3.0 {
        1.0
    } else {
        soft_limit(x)
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "MAKE_INTEGRAL_FRACTIONAL"
)]
fn interpolate(table_centre: usize, index: f32, size: f32) -> f32 {
    let index = index * size;
    let index_integral = index as i32;
    let index_fractional = index - index_integral as f32;
    let place = |offset: i32| {
        usize::try_from(i32::try_from(table_centre).expect("centre") + offset)
            .expect("in the table")
    };
    let a = BIPOLAR_FOLD[place(index_integral)];
    let b = BIPOLAR_FOLD[place(index_integral + 1)];
    a + (b - a) * index_fractional
}

struct ParameterInterpolator {
    value: f32,
    increment: f32,
}

impl ParameterInterpolator {
    #[expect(clippy::cast_precision_loss, reason = "the C (float) cast of a block size")]
    fn new(state: f32, new_value: f32, size: usize) -> Self {
        Self { value: state, increment: (new_value - state) / size as f32 }
    }

    fn next(&mut self) -> f32 {
        self.value += self.increment;
        self.value
    }
}

#[derive(Default)]
struct SaturatingAmplifier {
    drive: f32,
    post_gain: f32,
    pre_gain: f32,
}

impl SaturatingAmplifier {
    fn process(&mut self, drive: f32, limit: f32, input: &[f32], out: &mut [f32]) {
        out.copy_from_slice(input);
        self.drive = drive;
        let drive_2 = drive * drive;
        let pre_gain_a = drive * 0.5;
        let pre_gain_b = drive_2 * drive_2 * drive * 24.0;
        let pre_gain = pre_gain_a + (pre_gain_b - pre_gain_a) * drive_2;
        let drive_squished = drive * (2.0 - drive);
        let post_gain = 1.0 / soft_clip(0.33 + drive_squished * (pre_gain - 0.33));
        let mut pre_gain_modulation =
            ParameterInterpolator::new(self.pre_gain, pre_gain, out.len());
        let mut post_gain_modulation =
            ParameterInterpolator::new(self.post_gain, post_gain, out.len());
        for sample in out.iter_mut() {
            let pre = pre_gain_modulation.next() * *sample;
            let post = soft_clip(pre) * post_gain_modulation.next();
            *sample = pre + (post - pre) * limit;
        }
        self.pre_gain = pre_gain_modulation.value;
        self.post_gain = post_gain_modulation.value;
    }
}

struct SrcUp {
    x: [f32; FILTER_SIZE / K_OVERSAMPLING],
}

impl SrcUp {
    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        for sample in input {
            self.x.copy_within(..FILTER_SIZE / K_OVERSAMPLING - 1, 1);
            self.x[0] = *sample;
            for remaining in (1..=K_OVERSAMPLING).rev() {
                let h_offset = K_OVERSAMPLING - remaining;
                let mut accumulator = 0.0;
                for i in (0..FILTER_SIZE / K_OVERSAMPLING).rev() {
                    accumulator += self.x[i] * mirrored(&UP_HALF, h_offset + i * K_OVERSAMPLING);
                }
                out.push(accumulator);
            }
        }
    }
}

struct SrcDown {
    x: [f32; 2 * FILTER_SIZE],
}

impl SrcDown {
    fn accumulate(x: &[f32], newest: usize) -> f32 {
        let mut accumulator = 0.0;
        for i in (0..FILTER_SIZE).rev() {
            accumulator += x[newest - i] * mirrored(&DOWN_HALF, i);
        }
        accumulator
    }

    fn process(&mut self, input: &[f32], out: &mut Vec<f32>) {
        assert!(input.len() >= 8 * FILTER_SIZE && input.len().is_multiple_of(K_OVERSAMPLING));
        let n = FILTER_SIZE;
        self.x[n - 1..2 * n - 1].copy_from_slice(&input[..n]);
        let mut consumed = 0;
        for i in (0..n).step_by(K_OVERSAMPLING) {
            out.push(Self::accumulate(&self.x, n - 1 + i));
            consumed += K_OVERSAMPLING;
        }
        while consumed < input.len() {
            out.push(Self::accumulate(input, consumed));
            consumed += K_OVERSAMPLING;
        }
        self.x[..n - 1].copy_from_slice(&input[input.len() - n + 1..]);
    }
}

pub(crate) struct Warps {
    amplifier: SaturatingAmplifier,
    src_up: SrcUp,
    src_down: SrcDown,
    previous_parameter: f32,
}

impl Warps {
    pub(crate) fn init() -> Self {
        Self {
            amplifier: SaturatingAmplifier::default(),
            src_up: SrcUp { x: [0.0; FILTER_SIZE / K_OVERSAMPLING] },
            src_down: SrcDown { x: [0.0; 2 * FILTER_SIZE] },
            previous_parameter: 0.0,
        }
    }

    pub(crate) fn process(
        &mut self,
        channel_drive: f32,
        skewed_parameter: f32,
        input: &[f32],
    ) -> Vec<f32> {
        let size = input.len();
        let mut modulator = vec![0.0; size];
        self.amplifier.process(channel_drive, 1.0, input, &mut modulator);
        let mut oversampled_modulator = Vec::with_capacity(size * K_OVERSAMPLING);
        self.src_up.process(&modulator, &mut oversampled_modulator);
        let mut oversampled_output = Vec::with_capacity(size * K_OVERSAMPLING);
        let oversampled_size = size * K_OVERSAMPLING;
        #[expect(clippy::cast_precision_loss, reason = "the C (float) cast of a block size")]
        let step = 1.0 / oversampled_size as f32;
        let mut parameter = self.previous_parameter;
        let parameter_increment = (skewed_parameter - parameter) * step;
        for x_1 in &oversampled_modulator {
            let x_2 = 0.0;
            let mut sum = 0.0;
            sum += x_1;
            sum += x_2;
            sum += x_1 * x_2 * 0.25;
            sum *= 0.02 + parameter;
            let k_scale = 2048.0 / ((1.0 + 1.0 + 0.25) * 1.02);
            oversampled_output.push(interpolate(2048, sum, k_scale));
            parameter += parameter_increment;
        }
        self.previous_parameter = skewed_parameter;
        let mut main_output = Vec::with_capacity(size);
        self.src_down.process(&oversampled_output, &mut main_output);
        main_output
    }
}
