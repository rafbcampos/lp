// A literal transcription of TapeDelay2::processReplacing, with the regeneration lines of PitchDelay::processReplacing, by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

extern crate std;

use std::vec;
use std::vec::Vec;

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the C floor() of a tape position, positive and inside the tape"
)]
fn floor(x: f64) -> usize {
    x.floor() as usize
}

#[expect(clippy::cast_possible_truncation, reason = "the C float output")]
fn float(x: f64) -> f32 {
    x as f32
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Parameters {
    pub(crate) a: f32,
    pub(crate) b: f32,
    pub(crate) c: f32,
    pub(crate) d: f32,
    pub(crate) e: f32,
    pub(crate) f: f32,
}

pub(crate) struct Reference {
    d_l: Vec<f64>,
    prev_sample_l: f64,
    regen_sample_l: f64,
    delay_l: f64,
    sweep_l: f64,
    regen_filter_l: [f64; 9],
    out_filter_l: [f64; 9],
    last_ref_l: [f64; 10],
    d_r: Vec<f64>,
    prev_sample_r: f64,
    regen_sample_r: f64,
    delay_r: f64,
    sweep_r: f64,
    regen_filter_r: [f64; 9],
    out_filter_r: [f64; 9],
    last_ref_r: [f64; 10],
    cycle: i32,
    fpd_l: u32,
    fpd_r: u32,
}

impl Reference {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self {
            d_l: vec![0.0; 88211],
            prev_sample_l: 0.0,
            regen_sample_l: 0.0,
            delay_l: 0.0,
            sweep_l: 0.0,
            regen_filter_l: [0.0; 9],
            out_filter_l: [0.0; 9],
            last_ref_l: [0.0; 10],
            d_r: vec![0.0; 88211],
            prev_sample_r: 0.0,
            regen_sample_r: 0.0,
            delay_r: 0.0,
            sweep_r: 0.0,
            regen_filter_r: [0.0; 9],
            out_filter_r: [0.0; 9],
            last_ref_r: [0.0; 10],
            cycle: 0,
            fpd_l,
            fpd_r,
        }
    }

    #[expect(
        clippy::too_many_lines,
        clippy::many_single_char_names,
        clippy::manual_midpoint,
        reason = "one literal transcription of the upstream loop"
    )]
    pub(crate) fn process_replacing(
        &mut self,
        p: Parameters,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [f32],
        out2: &mut [f32],
    ) {
        let (a, b, c, d, e, f) = (
            f64::from(p.a),
            f64::from(p.b),
            f64::from(p.c),
            f64::from(p.d),
            f64::from(p.e),
            f64::from(p.f),
        );
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= 48000.0;
        #[expect(clippy::cast_possible_truncation, reason = "the C int of floor()")]
        let cycle_end = (f64::floor(overallscale) as i32).clamp(1, 4);
        if self.cycle > cycle_end - 1 {
            self.cycle = cycle_end - 1;
        }

        let base_speed = (a.powi(4) * 25.0) + 1.0;
        let feedback_l = b * (3.0 - (self.regen_sample_l * 2.0).abs());
        let feedback_r = b * (3.0 - (self.regen_sample_r * 2.0).abs());

        self.regen_filter_l[0] = (c.powi(3) * 0.4) + 0.0001;
        self.regen_filter_r[0] = self.regen_filter_l[0];
        self.regen_filter_l[1] = d.powi(2) + 0.01;
        self.regen_filter_r[1] = self.regen_filter_l[1];
        let k = (core::f64::consts::PI * self.regen_filter_r[0]).tan();
        let norm = 1.0 / (1.0 + k / self.regen_filter_r[1] + k * k);
        self.regen_filter_l[2] = k / self.regen_filter_r[1] * norm;
        self.regen_filter_r[2] = self.regen_filter_l[2];
        self.regen_filter_l[4] = -self.regen_filter_r[2];
        self.regen_filter_r[4] = self.regen_filter_l[4];
        self.regen_filter_l[5] = 2.0 * (k * k - 1.0) * norm;
        self.regen_filter_r[5] = self.regen_filter_l[5];
        self.regen_filter_l[6] = (1.0 - k / self.regen_filter_r[1] + k * k) * norm;
        self.regen_filter_r[6] = self.regen_filter_l[6];

        self.out_filter_l[0] = self.regen_filter_r[0];
        self.out_filter_r[0] = self.out_filter_l[0];
        self.out_filter_l[1] = self.regen_filter_r[1] * core::f64::consts::GOLDEN_RATIO;
        self.out_filter_r[1] = self.out_filter_l[1];
        let k = (core::f64::consts::PI * self.out_filter_r[0]).tan();
        let norm = 1.0 / (1.0 + k / self.out_filter_r[1] + k * k);
        self.out_filter_l[2] = k / self.out_filter_r[1] * norm;
        self.out_filter_r[2] = self.out_filter_l[2];
        self.out_filter_l[4] = -self.out_filter_r[2];
        self.out_filter_r[4] = self.out_filter_l[4];
        self.out_filter_l[5] = 2.0 * (k * k - 1.0) * norm;
        self.out_filter_r[5] = self.out_filter_l[5];
        self.out_filter_l[6] = (1.0 - k / self.out_filter_r[1] + k * k) * norm;
        self.out_filter_r[6] = self.out_filter_l[6];

        let vib_speed = e.powi(5) * base_speed * ((self.regen_filter_r[0] * 0.09) + 0.025);
        let wet = (f * 2.0).clamp(0.0, 1.0);
        let dry = (2.0 - f * 2.0).clamp(0.0, 1.0);

        for frame in 0..in1.len() {
            let mut input_sample_l = f64::from(in1[frame]);
            let mut input_sample_r = f64::from(in2[frame]);
            if input_sample_l.abs() < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if input_sample_r.abs() < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }
            let mut dry_sample_l = input_sample_l;
            let mut dry_sample_r = input_sample_r;

            self.cycle += 1;
            if self.cycle == cycle_end {
                let speed_l = base_speed + (vib_speed * (self.sweep_l.sin() + 1.0));
                let speed_r = base_speed + (vib_speed * (self.sweep_r.sin() + 1.0));
                self.sweep_l += 0.05 * input_sample_l * input_sample_l;
                if self.sweep_l > core::f64::consts::TAU {
                    self.sweep_l -= core::f64::consts::TAU;
                }
                self.sweep_r += 0.05 * input_sample_r * input_sample_r;
                if self.sweep_r > core::f64::consts::TAU {
                    self.sweep_r -= core::f64::consts::TAU;
                }

                let mut pos = floor(self.delay_l);
                let mut new_sample = input_sample_l + (self.regen_sample_l * feedback_l);
                let rf = &mut self.regen_filter_l;
                let mut temp_sample = (new_sample * rf[2]) + rf[7];
                rf[7] = -(temp_sample * rf[5]) + rf[8];
                rf[8] = (new_sample * rf[4]) - (temp_sample * rf[6]);
                new_sample = temp_sample;

                self.delay_l -= speed_l;
                if self.delay_l < 0.0 {
                    self.delay_l += 88200.0;
                }
                let mut increment = (new_sample - self.prev_sample_l) / speed_l;
                self.d_l[pos] = self.prev_sample_l;
                while pos != floor(self.delay_l) {
                    self.d_l[pos] = self.prev_sample_l;
                    self.prev_sample_l += increment;
                    if pos == 0 {
                        pos = 88200;
                    }
                    pos -= 1;
                }
                self.prev_sample_l = new_sample;
                pos = floor(self.delay_l);
                input_sample_l = self.d_l[pos];
                self.regen_sample_l = input_sample_l.sin();
                let of = &mut self.out_filter_l;
                temp_sample = (input_sample_l * of[2]) + of[7];
                of[7] = -(temp_sample * of[5]) + of[8];
                of[8] = (input_sample_l * of[4]) - (temp_sample * of[6]);
                input_sample_l = temp_sample;

                pos = floor(self.delay_r);
                new_sample = input_sample_r + (self.regen_sample_r * feedback_r);
                let rf = &mut self.regen_filter_r;
                temp_sample = (new_sample * rf[2]) + rf[7];
                rf[7] = -(temp_sample * rf[5]) + rf[8];
                rf[8] = (new_sample * rf[4]) - (temp_sample * rf[6]);
                new_sample = temp_sample;

                self.delay_r -= speed_r;
                if self.delay_r < 0.0 {
                    self.delay_r += 88200.0;
                }
                increment = (new_sample - self.prev_sample_r) / speed_r;
                self.d_r[pos] = self.prev_sample_r;
                while pos != floor(self.delay_r) {
                    self.d_r[pos] = self.prev_sample_r;
                    self.prev_sample_r += increment;
                    if pos == 0 {
                        pos = 88200;
                    }
                    pos -= 1;
                }
                self.prev_sample_r = new_sample;
                pos = floor(self.delay_r);
                input_sample_r = self.d_r[pos];
                self.regen_sample_r = input_sample_r.sin();
                let of = &mut self.out_filter_r;
                temp_sample = (input_sample_r * of[2]) + of[7];
                of[7] = -(temp_sample * of[5]) + of[8];
                of[8] = (input_sample_r * of[4]) - (temp_sample * of[6]);
                input_sample_r = temp_sample;

                let (l, r) = (&mut self.last_ref_l, &mut self.last_ref_r);
                if cycle_end == 4 {
                    l[0] = l[4];
                    l[2] = (l[0] + input_sample_l) / 2.0;
                    l[1] = (l[0] + l[2]) / 2.0;
                    l[3] = (l[2] + input_sample_l) / 2.0;
                    l[4] = input_sample_l;
                    r[0] = r[4];
                    r[2] = (r[0] + input_sample_r) / 2.0;
                    r[1] = (r[0] + r[2]) / 2.0;
                    r[3] = (r[2] + input_sample_r) / 2.0;
                    r[4] = input_sample_r;
                }
                if cycle_end == 3 {
                    l[0] = l[3];
                    l[2] = (l[0] + l[0] + input_sample_l) / 3.0;
                    l[1] = (l[0] + input_sample_l + input_sample_l) / 3.0;
                    l[3] = input_sample_l;
                    r[0] = r[3];
                    r[2] = (r[0] + r[0] + input_sample_r) / 3.0;
                    r[1] = (r[0] + input_sample_r + input_sample_r) / 3.0;
                    r[3] = input_sample_r;
                }
                if cycle_end == 2 {
                    l[0] = l[2];
                    l[1] = (l[0] + input_sample_l) / 2.0;
                    l[2] = input_sample_l;
                    r[0] = r[2];
                    r[1] = (r[0] + input_sample_r) / 2.0;
                    r[2] = input_sample_r;
                }
                if cycle_end == 1 {
                    l[0] = input_sample_l;
                    r[0] = input_sample_r;
                }
                self.cycle = 0;
                input_sample_l = self.last_ref_l[0];
                input_sample_r = self.last_ref_r[0];
            } else {
                let cycle = usize::try_from(self.cycle).expect("a cycle");
                input_sample_l = self.last_ref_l[cycle];
                input_sample_r = self.last_ref_r[cycle];
            }
            let (l, r) = (&mut self.last_ref_l, &mut self.last_ref_r);
            if cycle_end >= 4 {
                l[8] = input_sample_l;
                input_sample_l = (input_sample_l + l[7]) * 0.5;
                l[7] = l[8];
                r[8] = input_sample_r;
                input_sample_r = (input_sample_r + r[7]) * 0.5;
                r[7] = r[8];
            }
            if cycle_end >= 3 {
                l[8] = input_sample_l;
                input_sample_l = (input_sample_l + l[6]) * 0.5;
                l[6] = l[8];
                r[8] = input_sample_r;
                input_sample_r = (input_sample_r + r[6]) * 0.5;
                r[6] = r[8];
            }
            if cycle_end >= 2 {
                l[8] = input_sample_l;
                input_sample_l = (input_sample_l + l[5]) * 0.5;
                l[5] = l[8];
                r[8] = input_sample_r;
                input_sample_r = (input_sample_r + r[5]) * 0.5;
                r[5] = r[8];
            }

            if wet < 1.0 {
                input_sample_l *= wet;
                input_sample_r *= wet;
            }
            if dry < 1.0 {
                dry_sample_l *= dry;
                dry_sample_r *= dry;
            }
            input_sample_l += dry_sample_l;
            input_sample_r += dry_sample_r;

            let expon = exponent_of(float(input_sample_l));
            self.fpd_l ^= self.fpd_l << 13;
            self.fpd_l ^= self.fpd_l >> 17;
            self.fpd_l ^= self.fpd_l << 5;
            input_sample_l += (f64::from(self.fpd_l) - f64::from(0x7fff_ffff_u32))
                * 5.5e-36
                * 2.0_f64.powi(expon + 62);
            let expon = exponent_of(float(input_sample_r));
            self.fpd_r ^= self.fpd_r << 13;
            self.fpd_r ^= self.fpd_r >> 17;
            self.fpd_r ^= self.fpd_r << 5;
            input_sample_r += (f64::from(self.fpd_r) - f64::from(0x7fff_ffff_u32))
                * 5.5e-36
                * 2.0_f64.powi(expon + 62);

            out1[frame] = float(input_sample_l);
            out2[frame] = float(input_sample_r);
        }
    }
}

fn exponent_of(x: f32) -> i32 {
    if x == 0.0 || !x.is_finite() {
        return 0;
    }
    let biased = (x.to_bits() >> 23) & 0xFF;
    if biased == 0 {
        let mantissa = x.to_bits() & 0x7F_FFFF;
        return -126 - i32::try_from(mantissa.leading_zeros()).unwrap_or(0) + 9;
    }
    i32::try_from(biased).unwrap_or(0) - 126
}
