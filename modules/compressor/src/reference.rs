// A literal transcription of Pressure6::processReplacing by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

use core::f64::consts::FRAC_PI_2;

const M_PI_2: f64 = FRAC_PI_2;

fn fabs(x: f64) -> f64 {
    x.abs()
}

fn fmax(a: f64, b: f64) -> f64 {
    a.max(b)
}

fn fmin(a: f64, b: f64) -> f64 {
    a.min(b)
}

fn sin(x: f64) -> f64 {
    x.sin()
}

fn pow(x: f64, y: f64) -> f64 {
    x.powf(y)
}

fn frexpf_exponent(x: f32) -> i32 {
    let bits = x.to_bits();
    let biased = i32::try_from((bits >> 23) & 0xFF).unwrap_or(0);
    if x == 0.0 || biased == 0 { 0 } else { biased - 126 }
}

#[expect(clippy::cast_possible_truncation, reason = "the C (float) cast")]
fn float(x: f64) -> f32 {
    x as f32
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Parameters {
    pub(crate) a: f64,
    pub(crate) b: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Frame {
    pub(crate) dry: f64,
    pub(crate) compressed: f64,
    pub(crate) out: f32,
}

pub(crate) struct Reference {
    mu_comp: f64,
    mu_spd: f64,
    fpd_l: u32,
    fpd_r: u32,
    sample_rate: f64,
}

impl Reference {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self { mu_comp: 1.0, mu_spd: 100.0, fpd_l, fpd_r, sample_rate: 48_000.0 }
    }

    pub(crate) fn process_replacing(
        &mut self,
        parameters: Parameters,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [Frame],
        out2: &mut [Frame],
    ) {
        let Parameters { a, b } = parameters;
        let mut overallscale = 1.0;
        overallscale /= 44_100.0;
        overallscale *= self.sample_rate;

        let threshold = 1.0 - pow(a * 0.9, 3.0);
        let adj_spd = ((a * 92.0) + 92.0) * overallscale;
        let wet = b * 0.9;

        for (((in1, in2), out1), out2) in in1.iter().zip(in2).zip(out1).zip(out2) {
            let mut input_sample_l = f64::from(*in1);
            let mut input_sample_r = f64::from(*in2);
            if fabs(input_sample_l) < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if fabs(input_sample_r) < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }
            let dry_sample_l = input_sample_l;
            let dry_sample_r = input_sample_r;

            let mut input_sample = fabs(input_sample_l);
            if fabs(input_sample_r) > input_sample {
                input_sample = fabs(input_sample_r);
            }

            input_sample *= self.mu_comp / threshold;
            input_sample_l *= self.mu_comp / threshold;
            input_sample_r *= self.mu_comp / threshold;
            if fabs(input_sample) > threshold {
                self.mu_comp *= self.mu_spd;
                if threshold / fabs(input_sample) < threshold {
                    self.mu_comp += threshold * fabs(input_sample);
                } else {
                    self.mu_comp -= threshold / fabs(input_sample);
                }
                self.mu_comp /= self.mu_spd;
            } else {
                self.mu_comp *= self.mu_spd * self.mu_spd;
                self.mu_comp += (1.1 + threshold) - fabs(input_sample);
                self.mu_comp /= self.mu_spd * self.mu_spd;
            }
            self.mu_comp = fmax(fmin(self.mu_comp, 1.0), threshold);
            input_sample *= self.mu_comp * self.mu_comp;
            input_sample_l *= self.mu_comp * self.mu_comp;
            input_sample_r *= self.mu_comp * self.mu_comp;
            self.mu_spd = fmax(
                fmin(
                    ((self.mu_spd * (self.mu_spd - 1.0)) + (fabs(input_sample * adj_spd)))
                        / self.mu_spd,
                    adj_spd * 2.0,
                ),
                adj_spd,
            );
            let compressed_l = input_sample_l;
            let compressed_r = input_sample_r;

            input_sample_l = (dry_sample_l * (1.0 - (wet * 1.1)))
                + (sin(fmax(fmin(input_sample_l * wet, M_PI_2), -M_PI_2)) * wet);
            input_sample_r = (dry_sample_r * (1.0 - (wet * 1.1)))
                + (sin(fmax(fmin(input_sample_r * wet, M_PI_2), -M_PI_2)) * wet);

            let expon = frexpf_exponent(float(input_sample_l));
            self.fpd_l ^= self.fpd_l << 13;
            self.fpd_l ^= self.fpd_l >> 17;
            self.fpd_l ^= self.fpd_l << 5;
            input_sample_l += (f64::from(self.fpd_l) - f64::from(0x7fff_ffff_u32))
                * 5.5e-36
                * pow(2.0, f64::from(expon + 62));
            let expon = frexpf_exponent(float(input_sample_r));
            self.fpd_r ^= self.fpd_r << 13;
            self.fpd_r ^= self.fpd_r >> 17;
            self.fpd_r ^= self.fpd_r << 5;
            input_sample_r += (f64::from(self.fpd_r) - f64::from(0x7fff_ffff_u32))
                * 5.5e-36
                * pow(2.0, f64::from(expon + 62));

            *out1 =
                Frame { dry: dry_sample_l, compressed: compressed_l, out: float(input_sample_l) };
            *out2 =
                Frame { dry: dry_sample_r, compressed: compressed_r, out: float(input_sample_r) };
        }
    }
}
