// A literal transcription of the processReplacing loops of ToTape9, Tube2 and Mackity by Chris Johnson, Copyright (c) 2016 airwindows, MIT licence; see PROVENANCE.md.

extern crate std;

#[expect(clippy::cast_possible_truncation, reason = "the C (int) cast")]
fn int(x: f64) -> i32 {
    x as i32
}

fn at(index: i32) -> usize {
    usize::try_from(index).expect("a valid C index")
}

#[expect(clippy::cast_possible_truncation, reason = "the C float output")]
fn float(x: f64) -> f32 {
    x as f32
}

fn xorshift(fpd: &mut u32) {
    *fpd ^= *fpd << 13;
    *fpd ^= *fpd >> 17;
    *fpd ^= *fpd << 5;
}

fn frexpf_exponent(x: f32) -> i32 {
    if x == 0.0 {
        return 0;
    }
    i32::try_from((x.to_bits() >> 23) & 0xff).expect("an exponent") - 126
}

fn dither(sample: &mut f64, fpd: &mut u32) {
    let expon = frexpf_exponent(float(*sample));
    xorshift(fpd);
    *sample += (f64::from(*fpd) - f64::from(0x7fff_ffff_u32)) * 5.5e-36 * 2.0_f64.powi(expon + 62);
}

#[expect(clippy::struct_excessive_bools, reason = "the upstream state")]
pub(crate) struct ToTape9 {
    pub(crate) a: f32,
    pub(crate) b: f32,
    pub(crate) c: f32,
    pub(crate) d: f32,
    pub(crate) e: f32,
    pub(crate) f: f32,
    pub(crate) g: f32,
    pub(crate) h: f32,
    pub(crate) i: f32,
    iir_enc_l: f64,
    iir_dec_l: f64,
    comp_enc_l: f64,
    comp_dec_l: f64,
    avg_enc_l: f64,
    avg_dec_l: f64,
    iir_enc_r: f64,
    iir_dec_r: f64,
    comp_enc_r: f64,
    comp_dec_r: f64,
    avg_enc_r: f64,
    avg_dec_r: f64,
    d_l: [f64; 1002],
    d_r: [f64; 1002],
    sweep_l: f64,
    sweep_r: f64,
    nextmax_l: f64,
    nextmax_r: f64,
    gcount: i32,
    gslew: [f64; 27],
    hysteresis_l: f64,
    hysteresis_r: f64,
    head_bump_l: f64,
    head_bump_r: f64,
    hdb_a: [f64; 11],
    hdb_b: [f64; 11],
    avg32_l: [f64; 33],
    avg32_r: [f64; 33],
    avg16_l: [f64; 17],
    avg16_r: [f64; 17],
    avg8_l: [f64; 9],
    avg8_r: [f64; 9],
    avg4_l: [f64; 5],
    avg4_r: [f64; 5],
    avg2_l: [f64; 3],
    avg2_r: [f64; 3],
    post32_l: [f64; 33],
    post32_r: [f64; 33],
    post16_l: [f64; 17],
    post16_r: [f64; 17],
    post8_l: [f64; 9],
    post8_r: [f64; 9],
    post4_l: [f64; 5],
    post4_r: [f64; 5],
    post2_l: [f64; 3],
    post2_r: [f64; 3],
    last_dark_l: f64,
    last_dark_r: f64,
    avg_pos: i32,
    last_sample_l: f64,
    intermediate_l: [f64; 18],
    slew_l: [f64; 34],
    was_pos_clip_l: bool,
    was_neg_clip_l: bool,
    last_sample_r: f64,
    intermediate_r: [f64; 18],
    slew_r: [f64; 34],
    was_pos_clip_r: bool,
    was_neg_clip_r: bool,
    fpd_l: u32,
    fpd_r: u32,
}

const HDB_FREQ: usize = 0;
const HDB_RESO: usize = 1;
const HDB_A0: usize = 2;
const HDB_A1: usize = 3;
const HDB_A2: usize = 4;
const HDB_B1: usize = 5;
const HDB_B2: usize = 6;
const HDB_SL1: usize = 7;
const HDB_SL2: usize = 8;
const HDB_SR1: usize = 9;
const HDB_SR2: usize = 10;
const THRESHOLD1: usize = 2;
const GSLEW_TOTAL: usize = 27;

impl ToTape9 {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self {
            a: 0.5,
            b: 0.5,
            c: 0.5,
            d: 0.5,
            e: 0.5,
            f: 0.5,
            g: 0.5,
            h: 0.5,
            i: 0.5,
            iir_enc_l: 0.0,
            iir_dec_l: 0.0,
            comp_enc_l: 1.0,
            comp_dec_l: 1.0,
            avg_enc_l: 0.0,
            avg_dec_l: 0.0,
            iir_enc_r: 0.0,
            iir_dec_r: 0.0,
            comp_enc_r: 1.0,
            comp_dec_r: 1.0,
            avg_enc_r: 0.0,
            avg_dec_r: 0.0,
            d_l: [0.0; 1002],
            d_r: [0.0; 1002],
            sweep_l: core::f64::consts::PI,
            sweep_r: core::f64::consts::PI,
            nextmax_l: 0.5,
            nextmax_r: 0.5,
            gcount: 0,
            gslew: [0.0; 27],
            hysteresis_l: 0.0,
            hysteresis_r: 0.0,
            head_bump_l: 0.0,
            head_bump_r: 0.0,
            hdb_a: [0.0; 11],
            hdb_b: [0.0; 11],
            avg32_l: [0.0; 33],
            avg32_r: [0.0; 33],
            avg16_l: [0.0; 17],
            avg16_r: [0.0; 17],
            avg8_l: [0.0; 9],
            avg8_r: [0.0; 9],
            avg4_l: [0.0; 5],
            avg4_r: [0.0; 5],
            avg2_l: [0.0; 3],
            avg2_r: [0.0; 3],
            post32_l: [0.0; 33],
            post32_r: [0.0; 33],
            post16_l: [0.0; 17],
            post16_r: [0.0; 17],
            post8_l: [0.0; 9],
            post8_r: [0.0; 9],
            post4_l: [0.0; 5],
            post4_r: [0.0; 5],
            post2_l: [0.0; 3],
            post2_r: [0.0; 3],
            last_dark_l: 0.0,
            last_dark_r: 0.0,
            avg_pos: 0,
            last_sample_l: 0.0,
            intermediate_l: [0.0; 18],
            slew_l: [0.0; 34],
            was_pos_clip_l: false,
            was_neg_clip_l: false,
            last_sample_r: 0.0,
            intermediate_r: [0.0; 18],
            slew_r: [0.0; 34],
            was_pos_clip_r: false,
            was_neg_clip_r: false,
            fpd_l,
            fpd_r,
        }
    }

    #[expect(
        clippy::too_many_lines,
        clippy::many_single_char_names,
        clippy::manual_clamp,
        clippy::excessive_precision,
        clippy::approx_constant,
        clippy::float_cmp,
        reason = "a literal transcription of one C function, with its names, constants and tests"
    )]
    pub(crate) fn process_replacing(
        &mut self,
        sample_rate: f64,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [f32],
        out2: &mut [f32],
    ) {
        let (a, b, c, d, e, f, g, h, i) = (
            f64::from(self.a),
            f64::from(self.b),
            f64::from(self.c),
            f64::from(self.d),
            f64::from(self.e),
            f64::from(self.f),
            f64::from(self.g),
            f64::from(self.h),
            f64::from(self.i),
        );
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= sample_rate;

        let mut spacing = int(overallscale.floor());
        if spacing < 1 {
            spacing = 1;
        }
        if spacing > 16 {
            spacing = 16;
        }
        let mut slewsing = int((overallscale * 2.0).floor());
        if slewsing < 2 {
            slewsing = 2;
        }
        if slewsing > 32 {
            slewsing = 32;
        }

        let input_gain = (a * 2.0).powf(2.0);

        let dubly_amount = b * 2.0;
        let mut outly_amount = (1.0 - b) * -2.0;
        if outly_amount < -1.0 {
            outly_amount = -1.0;
        }
        let iir_enc_freq = (1.0 - c) / overallscale;
        let iir_dec_freq = c / overallscale;

        let mut flut_depth = d.powf(6.0) * overallscale * 50.0;
        if flut_depth > 498.0 {
            flut_depth = 498.0;
        }
        let flut_frequency = (0.02 * e.powf(3.0)) / overallscale;
        let bias = (f * 2.0) - 1.0;
        let mut under_bias = (bias.powf(4.0) * 0.25) / overallscale;
        let mut over_bias = (1.0 - bias).powf(3.0) / overallscale;
        if bias > 0.0 {
            under_bias = 0.0;
        }
        if bias < 0.0 {
            over_bias = 1.0 / overallscale;
        }

        for threshold in (0..9).rev() {
            self.gslew[THRESHOLD1 + 3 * threshold] = over_bias;
            over_bias *= 1.618_033_988_749_894_848_204_586;
        }

        let head_bump_drive = (g * 0.1) / overallscale;
        let head_bump_mix = g * 0.5;

        self.hdb_a[HDB_FREQ] = (((h * h) * 175.0) + 25.0) / sample_rate;
        self.hdb_b[HDB_FREQ] = self.hdb_a[HDB_FREQ] * 0.9375;
        self.hdb_a[HDB_RESO] = 0.618_033_988_749_894_848_204_586;
        self.hdb_b[HDB_RESO] = self.hdb_a[HDB_RESO];
        self.hdb_a[HDB_A1] = 0.0;
        self.hdb_b[HDB_A1] = 0.0;

        for hdb in [&mut self.hdb_a, &mut self.hdb_b] {
            let k = (core::f64::consts::PI * hdb[HDB_FREQ]).tan();
            let norm = 1.0 / (1.0 + k / hdb[HDB_RESO] + k * k);
            hdb[HDB_A0] = k / hdb[HDB_RESO] * norm;
            hdb[HDB_A2] = -hdb[HDB_A0];
            hdb[HDB_B1] = 2.0 * (k * k - 1.0) * norm;
            hdb[HDB_B2] = (1.0 - k / hdb[HDB_RESO] + k * k) * norm;
        }

        let output_gain = i * 2.0;
        let spacing_u = at(spacing);

        for frame in 0..in1.len() {
            let mut input_sample_l = f64::from(in1[frame]);
            let mut input_sample_r = f64::from(in2[frame]);
            if input_sample_l.abs() < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if input_sample_r.abs() < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }

            if input_gain != 1.0 {
                input_sample_l *= input_gain;
                input_sample_r *= input_gain;
            }

            self.iir_enc_l =
                (self.iir_enc_l * (1.0 - iir_enc_freq)) + (input_sample_l * iir_enc_freq);
            let mut high_part = (input_sample_l - self.iir_enc_l) * 2.848;
            high_part += self.avg_enc_l;
            self.avg_enc_l = (input_sample_l - self.iir_enc_l) * 1.152;
            high_part = high_part.clamp(-1.0, 1.0);
            let mut dubly = high_part.abs();
            if dubly > 0.0 {
                let adjust = (1.0 + (255.0 * dubly)).ln() / 2.408_239_965_31;
                if adjust > 0.0 {
                    dubly /= adjust;
                }
                self.comp_enc_l = (self.comp_enc_l * (1.0 - iir_enc_freq)) + (dubly * iir_enc_freq);
                input_sample_l += (high_part * self.comp_enc_l) * dubly_amount;
            }
            self.iir_enc_r =
                (self.iir_enc_r * (1.0 - iir_enc_freq)) + (input_sample_r * iir_enc_freq);
            high_part = (input_sample_r - self.iir_enc_r) * 2.848;
            high_part += self.avg_enc_r;
            self.avg_enc_r = (input_sample_r - self.iir_enc_r) * 1.152;
            high_part = high_part.clamp(-1.0, 1.0);
            dubly = high_part.abs();
            if dubly > 0.0 {
                let adjust = (1.0 + (255.0 * dubly)).ln() / 2.408_239_965_31;
                if adjust > 0.0 {
                    dubly /= adjust;
                }
                self.comp_enc_r = (self.comp_enc_r * (1.0 - iir_enc_freq)) + (dubly * iir_enc_freq);
                input_sample_r += (high_part * self.comp_enc_r) * dubly_amount;
            }

            if flut_depth > 0.0 {
                if self.gcount < 0 || self.gcount > 999 {
                    self.gcount = 999;
                }
                self.d_l[at(self.gcount)] = input_sample_l;
                let mut count = self.gcount;
                let mut offset = flut_depth + (flut_depth * self.sweep_l.sin());
                self.sweep_l += self.nextmax_l * flut_frequency;
                if self.sweep_l > (core::f64::consts::PI * 2.0) {
                    self.sweep_l -= core::f64::consts::PI * 2.0;
                    let flut_a = 0.24 + (f64::from(self.fpd_l) / f64::from(u32::MAX) * 0.74);
                    xorshift(&mut self.fpd_l);
                    let flut_b = 0.24 + (f64::from(self.fpd_l) / f64::from(u32::MAX) * 0.74);
                    let target = (self.sweep_r + self.nextmax_r).sin();
                    self.nextmax_l = if (flut_a - target).abs() < (flut_b - target).abs() {
                        flut_a
                    } else {
                        flut_b
                    };
                }
                count += int(offset.floor());
                input_sample_l = self.d_l[at(count - if count > 999 { 1000 } else { 0 })]
                    * (1.0 - (offset - offset.floor()));
                input_sample_l += self.d_l[at(count + 1 - if count + 1 > 999 { 1000 } else { 0 })]
                    * (offset - offset.floor());
                self.d_r[at(self.gcount)] = input_sample_r;
                count = self.gcount;
                offset = flut_depth + (flut_depth * self.sweep_r.sin());
                self.sweep_r += self.nextmax_r * flut_frequency;
                if self.sweep_r > (core::f64::consts::PI * 2.0) {
                    self.sweep_r -= core::f64::consts::PI * 2.0;
                    let flut_a = 0.24 + (f64::from(self.fpd_r) / f64::from(u32::MAX) * 0.74);
                    xorshift(&mut self.fpd_r);
                    let flut_b = 0.24 + (f64::from(self.fpd_r) / f64::from(u32::MAX) * 0.74);
                    let target = (self.sweep_l + self.nextmax_l).sin();
                    self.nextmax_r = if (flut_a - target).abs() < (flut_b - target).abs() {
                        flut_a
                    } else {
                        flut_b
                    };
                }
                count += int(offset.floor());
                input_sample_r = self.d_r[at(count - if count > 999 { 1000 } else { 0 })]
                    * (1.0 - (offset - offset.floor()));
                input_sample_r += self.d_r[at(count + 1 - if count + 1 > 999 { 1000 } else { 0 })]
                    * (offset - offset.floor());
                self.gcount -= 1;
            }

            if bias.abs() > 0.001 {
                for x in (0..GSLEW_TOTAL).step_by(3) {
                    if under_bias > 0.0 {
                        let mut stuck =
                            (input_sample_l - (self.gslew[x] / 0.975)).abs() / under_bias;
                        if stuck < 1.0 {
                            input_sample_l = (input_sample_l * stuck)
                                + ((self.gslew[x] / 0.975) * (1.0 - stuck));
                        }
                        stuck = (input_sample_r - (self.gslew[x + 1] / 0.975)).abs() / under_bias;
                        if stuck < 1.0 {
                            input_sample_r = (input_sample_r * stuck)
                                + ((self.gslew[x + 1] / 0.975) * (1.0 - stuck));
                        }
                    }
                    if (input_sample_l - self.gslew[x]) > self.gslew[x + 2] {
                        input_sample_l = self.gslew[x] + self.gslew[x + 2];
                    }
                    if -(input_sample_l - self.gslew[x]) > self.gslew[x + 2] {
                        input_sample_l = self.gslew[x] - self.gslew[x + 2];
                    }
                    self.gslew[x] = input_sample_l * 0.975;
                    if (input_sample_r - self.gslew[x + 1]) > self.gslew[x + 2] {
                        input_sample_r = self.gslew[x + 1] + self.gslew[x + 2];
                    }
                    if -(input_sample_r - self.gslew[x + 1]) > self.gslew[x + 2] {
                        input_sample_r = self.gslew[x + 1] - self.gslew[x + 2];
                    }
                    self.gslew[x + 1] = input_sample_r * 0.975;
                }
            }

            let mut apply_hysteresis =
                (1.0 - input_sample_l.abs()) * (1.0 - input_sample_l.abs()) * 0.012;
            self.hysteresis_l = (self.hysteresis_l + (input_sample_l * input_sample_l.abs()))
                .clamp(-0.011_449, 0.011_449)
                * 0.999;
            input_sample_l += self.hysteresis_l * apply_hysteresis;
            apply_hysteresis = (1.0 - input_sample_r.abs()) * (1.0 - input_sample_r.abs()) * 0.012;
            self.hysteresis_r = (self.hysteresis_r + (input_sample_r * input_sample_r.abs()))
                .clamp(-0.011_449, 0.011_449)
                * 0.999;
            input_sample_r += self.hysteresis_r * apply_hysteresis;

            let mut dark_sample_l = input_sample_l;
            let mut dark_sample_r = input_sample_r;
            if self.avg_pos > 31 {
                self.avg_pos = 0;
            }
            let pos = at(self.avg_pos);
            Self::averages(
                slewsing,
                pos,
                &mut dark_sample_l,
                &mut dark_sample_r,
                [
                    (&mut self.avg32_l[..], &mut self.avg32_r[..]),
                    (&mut self.avg16_l[..], &mut self.avg16_r[..]),
                    (&mut self.avg8_l[..], &mut self.avg8_r[..]),
                    (&mut self.avg4_l[..], &mut self.avg4_r[..]),
                    (&mut self.avg2_l[..], &mut self.avg2_r[..]),
                ],
            );
            let mut avg_slew_l =
                ((self.last_dark_l - input_sample_l).abs() * 0.12 * overallscale).min(1.0);
            avg_slew_l = 1.0 - (1.0 - avg_slew_l * 1.0 - avg_slew_l);
            input_sample_l = (input_sample_l * (1.0 - avg_slew_l)) + (dark_sample_l * avg_slew_l);
            self.last_dark_l = dark_sample_l;
            let mut avg_slew_r =
                ((self.last_dark_r - input_sample_r).abs() * 0.12 * overallscale).min(1.0);
            avg_slew_r = 1.0 - (1.0 - avg_slew_r * 1.0 - avg_slew_r);
            input_sample_r = (input_sample_r * (1.0 - avg_slew_r)) + (dark_sample_r * avg_slew_r);
            self.last_dark_r = dark_sample_r;

            for sample in [&mut input_sample_l, &mut input_sample_r] {
                *sample = sample.clamp(-2.305_929_007_734_908, 2.305_929_007_734_908);
                let addtwo = *sample * *sample;
                let mut empower = *sample * addtwo;
                *sample -= empower / 6.0;
                empower *= addtwo;
                *sample += empower / 69.0;
                empower *= addtwo;
                *sample -= empower / 2530.08;
                empower *= addtwo;
                *sample += empower / 224_985.6;
                empower *= addtwo;
                *sample -= empower / f64::from(9_979_200.0_f32);
            }

            dark_sample_l = input_sample_l;
            dark_sample_r = input_sample_r;
            if self.avg_pos > 31 {
                self.avg_pos = 0;
            }
            let pos = at(self.avg_pos);
            Self::averages(
                slewsing,
                pos,
                &mut dark_sample_l,
                &mut dark_sample_r,
                [
                    (&mut self.post32_l[..], &mut self.post32_r[..]),
                    (&mut self.post16_l[..], &mut self.post16_r[..]),
                    (&mut self.post8_l[..], &mut self.post8_r[..]),
                    (&mut self.post4_l[..], &mut self.post4_r[..]),
                    (&mut self.post2_l[..], &mut self.post2_r[..]),
                ],
            );
            self.avg_pos += 1;
            input_sample_l = (input_sample_l * (1.0 - avg_slew_l)) + (dark_sample_l * avg_slew_l);
            input_sample_r = (input_sample_r * (1.0 - avg_slew_r)) + (dark_sample_r * avg_slew_r);

            let mut head_bump_sample_l = 0.0;
            let mut head_bump_sample_r = 0.0;
            if head_bump_mix > 0.0 {
                self.head_bump_l += input_sample_l * head_bump_drive;
                self.head_bump_l -= self.head_bump_l
                    * self.head_bump_l
                    * self.head_bump_l
                    * (0.0618 / overallscale.sqrt());
                self.head_bump_r += input_sample_r * head_bump_drive;
                self.head_bump_r -= self.head_bump_r
                    * self.head_bump_r
                    * self.head_bump_r
                    * (0.0618 / overallscale.sqrt());
                let head_biq_sample_l =
                    (self.head_bump_l * self.hdb_a[HDB_A0]) + self.hdb_a[HDB_SL1];
                self.hdb_a[HDB_SL1] = (self.head_bump_l * self.hdb_a[HDB_A1])
                    - (head_biq_sample_l * self.hdb_a[HDB_B1])
                    + self.hdb_a[HDB_SL2];
                self.hdb_a[HDB_SL2] = (self.head_bump_l * self.hdb_a[HDB_A2])
                    - (head_biq_sample_l * self.hdb_a[HDB_B2]);
                head_bump_sample_l = (head_biq_sample_l * self.hdb_b[HDB_A0]) + self.hdb_b[HDB_SL1];
                self.hdb_b[HDB_SL1] = (head_biq_sample_l * self.hdb_b[HDB_A1])
                    - (head_bump_sample_l * self.hdb_b[HDB_B1])
                    + self.hdb_b[HDB_SL2];
                self.hdb_b[HDB_SL2] = (head_biq_sample_l * self.hdb_b[HDB_A2])
                    - (head_bump_sample_l * self.hdb_b[HDB_B2]);
                let head_biq_sample_r =
                    (self.head_bump_r * self.hdb_a[HDB_A0]) + self.hdb_a[HDB_SR1];
                self.hdb_a[HDB_SR1] = (self.head_bump_r * self.hdb_a[HDB_A1])
                    - (head_biq_sample_r * self.hdb_a[HDB_B1])
                    + self.hdb_a[HDB_SR2];
                self.hdb_a[HDB_SR2] = (self.head_bump_r * self.hdb_a[HDB_A2])
                    - (head_biq_sample_r * self.hdb_a[HDB_B2]);
                head_bump_sample_r = (head_biq_sample_r * self.hdb_b[HDB_A0]) + self.hdb_b[HDB_SR1];
                self.hdb_b[HDB_SR1] = (head_biq_sample_r * self.hdb_b[HDB_A1])
                    - (head_bump_sample_r * self.hdb_b[HDB_B1])
                    + self.hdb_b[HDB_SR2];
                self.hdb_b[HDB_SR2] = (head_biq_sample_r * self.hdb_b[HDB_A2])
                    - (head_bump_sample_r * self.hdb_b[HDB_B2]);
            }

            input_sample_l += head_bump_sample_l * head_bump_mix;
            input_sample_r += head_bump_sample_r * head_bump_mix;

            self.iir_dec_l =
                (self.iir_dec_l * (1.0 - iir_dec_freq)) + (input_sample_l * iir_dec_freq);
            high_part = (input_sample_l - self.iir_dec_l) * 2.628;
            high_part += self.avg_dec_l;
            self.avg_dec_l = (input_sample_l - self.iir_dec_l) * 1.372;
            high_part = high_part.clamp(-1.0, 1.0);
            dubly = high_part.abs();
            if dubly > 0.0 {
                let adjust = (1.0 + (255.0 * dubly)).ln() / 2.408_239_965_31;
                if adjust > 0.0 {
                    dubly /= adjust;
                }
                self.comp_dec_l = (self.comp_dec_l * (1.0 - iir_dec_freq)) + (dubly * iir_dec_freq);
                input_sample_l += (high_part * self.comp_dec_l) * outly_amount;
            }
            self.iir_dec_r =
                (self.iir_dec_r * (1.0 - iir_dec_freq)) + (input_sample_r * iir_dec_freq);
            high_part = (input_sample_r - self.iir_dec_r) * 2.628;
            high_part += self.avg_dec_r;
            self.avg_dec_r = (input_sample_r - self.iir_dec_r) * 1.372;
            high_part = high_part.clamp(-1.0, 1.0);
            dubly = high_part.abs();
            if dubly > 0.0 {
                let adjust = (1.0 + (255.0 * dubly)).ln() / 2.408_239_965_31;
                if adjust > 0.0 {
                    dubly /= adjust;
                }
                self.comp_dec_r = (self.comp_dec_r * (1.0 - iir_dec_freq)) + (dubly * iir_dec_freq);
                input_sample_r += (high_part * self.comp_dec_r) * outly_amount;
            }

            if output_gain != 1.0 {
                input_sample_l *= output_gain;
                input_sample_r *= output_gain;
            }

            input_sample_l = clip_only3(
                input_sample_l,
                self.fpd_l,
                spacing_u,
                &mut self.last_sample_l,
                &mut self.was_pos_clip_l,
                &mut self.was_neg_clip_l,
                &mut self.slew_l,
                &mut self.intermediate_l,
            );
            input_sample_r = clip_only3(
                input_sample_r,
                self.fpd_r,
                spacing_u,
                &mut self.last_sample_r,
                &mut self.was_pos_clip_r,
                &mut self.was_neg_clip_r,
                &mut self.slew_r,
                &mut self.intermediate_r,
            );

            dither(&mut input_sample_l, &mut self.fpd_l);
            dither(&mut input_sample_r, &mut self.fpd_r);

            out1[frame] = float(input_sample_l);
            out2[frame] = float(input_sample_r);
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "the C division by a small count")]
    fn averages(
        slewsing: i32,
        pos: usize,
        dark_l: &mut f64,
        dark_r: &mut f64,
        stages: [(&mut [f64], &mut [f64]); 5],
    ) {
        let lengths = [32_usize, 16, 8, 4, 2];
        let gates = [31, 15, 7, 3, 1];
        for (((left, right), length), gate) in stages.into_iter().zip(lengths).zip(gates) {
            if slewsing > gate {
                left[pos % length] = *dark_l;
                right[pos % length] = *dark_r;
                *dark_l = 0.0;
                *dark_r = 0.0;
                for x in 0..length {
                    *dark_l += left[x];
                    *dark_r += right[x];
                }
                *dark_l /= length as f64;
                *dark_r /= length as f64;
            }
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "the upstream state of one channel")]
#[expect(clippy::cast_precision_loss, reason = "the C division by a small count")]
fn clip_only3(
    mut input_sample: f64,
    fpd: u32,
    spacing: usize,
    last_sample: &mut f64,
    was_pos_clip: &mut bool,
    was_neg_clip: &mut bool,
    slew: &mut [f64; 34],
    intermediate: &mut [f64; 18],
) -> f64 {
    let noise = 1.0 - ((f64::from(fpd) / f64::from(u32::MAX)) * 0.076);
    if *was_pos_clip {
        if input_sample < *last_sample {
            *last_sample = (0.908_509_7 * noise) + (input_sample * (1.0 - noise));
        } else {
            *last_sample = 0.94;
        }
    }
    *was_pos_clip = false;
    if input_sample > 0.908_509_7 {
        *was_pos_clip = true;
        input_sample = (0.908_509_7 * noise) + (*last_sample * (1.0 - noise));
    }
    if *was_neg_clip {
        if input_sample > *last_sample {
            *last_sample = (-0.908_509_7 * noise) + (input_sample * (1.0 - noise));
        } else {
            *last_sample = -0.94;
        }
    }
    *was_neg_clip = false;
    if input_sample < -0.908_509_7 {
        *was_neg_clip = true;
        input_sample = (-0.908_509_7 * noise) + (*last_sample * (1.0 - noise));
    }
    slew[spacing * 2] = (*last_sample - input_sample).abs();
    for x in (1..=spacing * 2).rev() {
        slew[x - 1] = slew[x];
    }
    intermediate[spacing] = input_sample;
    input_sample = *last_sample;
    for x in (1..=spacing).rev() {
        intermediate[x - 1] = intermediate[x];
    }
    *last_sample = intermediate[0];
    if *was_pos_clip || *was_neg_clip {
        for x in (1..=spacing).rev() {
            *last_sample += intermediate[x];
        }
        *last_sample /= spacing as f64;
    }
    let mut final_slew = 0.0;
    for x in (0..=spacing * 2).rev() {
        if final_slew < slew[x] {
            final_slew = slew[x];
        }
    }
    let postclip = 0.94 / (1.0 + (final_slew * 1.398_601_3));
    if input_sample > postclip {
        input_sample = postclip;
    }
    if input_sample < -postclip {
        input_sample = -postclip;
    }
    input_sample
}

pub(crate) struct Tube2 {
    pub(crate) a: f32,
    pub(crate) b: f32,
    previous_sample_a: f64,
    previous_sample_b: f64,
    previous_sample_c: f64,
    previous_sample_d: f64,
    previous_sample_e: f64,
    previous_sample_f: f64,
    fpd_l: u32,
    fpd_r: u32,
}

impl Tube2 {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self {
            a: 0.5,
            b: 0.5,
            previous_sample_a: 0.0,
            previous_sample_b: 0.0,
            previous_sample_c: 0.0,
            previous_sample_d: 0.0,
            previous_sample_e: 0.0,
            previous_sample_f: 0.0,
            fpd_l,
            fpd_r,
        }
    }

    #[expect(clippy::too_many_lines, reason = "a literal transcription of one C function")]
    pub(crate) fn process_replacing(
        &mut self,
        sample_rate: f64,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [f32],
        out2: &mut [f32],
    ) {
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= sample_rate;

        let input_pad = f64::from(self.a);
        let iterations = 1.0 - f64::from(self.b);
        let powerfactor = int((9.0 * iterations) + 1.0);
        let asym_pad = f64::from(powerfactor);
        let gainscaling = 1.0 / f64::from(powerfactor + 1);
        let outputscaling = 1.0 + (1.0 / f64::from(powerfactor));

        for frame in 0..in1.len() {
            let mut input_sample_l = f64::from(in1[frame]);
            let mut input_sample_r = f64::from(in2[frame]);
            if input_sample_l.abs() < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if input_sample_r.abs() < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }

            if input_pad < 1.0 {
                input_sample_l *= input_pad;
                input_sample_r *= input_pad;
            }

            if overallscale > 1.9 {
                let mut stored = input_sample_l;
                input_sample_l += self.previous_sample_a;
                self.previous_sample_a = stored;
                input_sample_l *= 0.5;
                stored = input_sample_r;
                input_sample_r += self.previous_sample_b;
                self.previous_sample_b = stored;
                input_sample_r *= 0.5;
            }

            input_sample_l = input_sample_l.clamp(-1.0, 1.0);
            input_sample_r = input_sample_r.clamp(-1.0, 1.0);

            for sample in [&mut input_sample_l, &mut input_sample_r] {
                *sample /= asym_pad;
                let mut sharpen = -*sample;
                if sharpen > 0.0 {
                    sharpen = 1.0 + sharpen.sqrt();
                } else {
                    sharpen = 1.0 - (-sharpen).sqrt();
                }
                *sample -= *sample * sample.abs() * sharpen * 0.25;
                *sample *= asym_pad;
            }

            for sample in [&mut input_sample_l, &mut input_sample_r] {
                let mut factor = *sample;
                for _ in 0..powerfactor {
                    factor *= *sample;
                }
                if (powerfactor % 2 == 1) && (*sample != 0.0) {
                    factor = (factor / *sample) * sample.abs();
                }
                factor *= gainscaling;
                *sample -= factor;
                *sample *= outputscaling;
            }

            if overallscale > 1.9 {
                let mut stored = input_sample_l;
                input_sample_l += self.previous_sample_c;
                self.previous_sample_c = stored;
                input_sample_l *= 0.5;
                stored = input_sample_r;
                input_sample_r += self.previous_sample_d;
                self.previous_sample_d = stored;
                input_sample_r *= 0.5;
            }

            let mut slew = self.previous_sample_e - input_sample_l;
            if overallscale > 1.9 {
                let stored = input_sample_l;
                input_sample_l += self.previous_sample_e;
                self.previous_sample_e = stored;
                input_sample_l *= 0.5;
            } else {
                self.previous_sample_e = input_sample_l;
            }
            if slew > 0.0 {
                slew = 1.0 + (slew.sqrt() * 0.5);
            } else {
                slew = 1.0 - ((-slew).sqrt() * 0.5);
            }
            input_sample_l -= input_sample_l * input_sample_l.abs() * slew * gainscaling;
            input_sample_l = input_sample_l.clamp(-0.52, 0.52);
            input_sample_l *= 1.923_076_923_076_923;

            slew = self.previous_sample_f - input_sample_r;
            if overallscale > 1.9 {
                let stored = input_sample_r;
                input_sample_r += self.previous_sample_f;
                self.previous_sample_f = stored;
                input_sample_r *= 0.5;
            } else {
                self.previous_sample_f = input_sample_r;
            }
            if slew > 0.0 {
                slew = 1.0 + (slew.sqrt() * 0.5);
            } else {
                slew = 1.0 - ((-slew).sqrt() * 0.5);
            }
            input_sample_r -= input_sample_r * input_sample_r.abs() * slew * gainscaling;
            input_sample_r = input_sample_r.clamp(-0.52, 0.52);
            input_sample_r *= 1.923_076_923_076_923;

            dither(&mut input_sample_l, &mut self.fpd_l);
            dither(&mut input_sample_r, &mut self.fpd_r);

            out1[frame] = float(input_sample_l);
            out2[frame] = float(input_sample_r);
        }
    }
}

pub(crate) struct Mackity {
    pub(crate) a: f32,
    pub(crate) b: f32,
    iir_sample_al: f64,
    iir_sample_bl: f64,
    iir_sample_ar: f64,
    iir_sample_br: f64,
    biquad_a: [f64; 15],
    biquad_b: [f64; 15],
    fpd_l: u32,
    fpd_r: u32,
}

impl Mackity {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self {
            a: 0.1,
            b: 1.0,
            iir_sample_al: 0.0,
            iir_sample_bl: 0.0,
            iir_sample_ar: 0.0,
            iir_sample_br: 0.0,
            biquad_a: [0.0; 15],
            biquad_b: [0.0; 15],
            fpd_l,
            fpd_r,
        }
    }

    #[expect(clippy::float_cmp, reason = "the upstream tests for a unity gain")]
    pub(crate) fn process_replacing(
        &mut self,
        sample_rate: f64,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [f32],
        out2: &mut [f32],
    ) {
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= sample_rate;

        let mut in_trim = f64::from(self.a) * 10.0;
        let out_pad = f64::from(self.b);
        in_trim *= in_trim;

        let iir_amount_a = 0.001_860_867 / overallscale;
        let iir_amount_b = 0.000_287_496 / overallscale;

        self.biquad_a[0] = 19160.0 / sample_rate;
        self.biquad_b[0] = self.biquad_a[0];
        self.biquad_a[1] = 0.431_684_981_684_982;
        self.biquad_b[1] = 1.158_229_8;

        for biquad in [&mut self.biquad_a, &mut self.biquad_b] {
            let k = (core::f64::consts::PI * biquad[0]).tan();
            let norm = 1.0 / (1.0 + k / biquad[1] + k * k);
            biquad[2] = k * k * norm;
            biquad[3] = 2.0 * biquad[2];
            biquad[4] = biquad[2];
            biquad[5] = 2.0 * (k * k - 1.0) * norm;
            biquad[6] = (1.0 - k / biquad[1] + k * k) * norm;
        }

        for frame in 0..in1.len() {
            let mut input_sample_l = f64::from(in1[frame]);
            let mut input_sample_r = f64::from(in2[frame]);
            if input_sample_l.abs() < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if input_sample_r.abs() < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }

            if self.iir_sample_al.abs() < 1.18e-37 {
                self.iir_sample_al = 0.0;
            }
            self.iir_sample_al =
                (self.iir_sample_al * (1.0 - iir_amount_a)) + (input_sample_l * iir_amount_a);
            input_sample_l -= self.iir_sample_al;
            if self.iir_sample_ar.abs() < 1.18e-37 {
                self.iir_sample_ar = 0.0;
            }
            self.iir_sample_ar =
                (self.iir_sample_ar * (1.0 - iir_amount_a)) + (input_sample_r * iir_amount_a);
            input_sample_r -= self.iir_sample_ar;

            if in_trim != 1.0 {
                input_sample_l *= in_trim;
                input_sample_r *= in_trim;
            }

            input_sample_l = Self::df1(&mut self.biquad_a, 7, input_sample_l);
            input_sample_r = Self::df1(&mut self.biquad_a, 11, input_sample_r);

            input_sample_l = input_sample_l.clamp(-1.0, 1.0);
            input_sample_l -= input_sample_l.powf(5.0) * 0.1768;
            input_sample_r = input_sample_r.clamp(-1.0, 1.0);
            input_sample_r -= input_sample_r.powf(5.0) * 0.1768;

            input_sample_l = Self::df1(&mut self.biquad_b, 7, input_sample_l);
            input_sample_r = Self::df1(&mut self.biquad_b, 11, input_sample_r);

            if self.iir_sample_bl.abs() < 1.18e-37 {
                self.iir_sample_bl = 0.0;
            }
            self.iir_sample_bl =
                (self.iir_sample_bl * (1.0 - iir_amount_b)) + (input_sample_l * iir_amount_b);
            input_sample_l -= self.iir_sample_bl;
            if self.iir_sample_br.abs() < 1.18e-37 {
                self.iir_sample_br = 0.0;
            }
            self.iir_sample_br =
                (self.iir_sample_br * (1.0 - iir_amount_b)) + (input_sample_r * iir_amount_b);
            input_sample_r -= self.iir_sample_br;

            if out_pad != 1.0 {
                input_sample_l *= out_pad;
                input_sample_r *= out_pad;
            }

            dither(&mut input_sample_l, &mut self.fpd_l);
            dither(&mut input_sample_r, &mut self.fpd_r);

            out1[frame] = float(input_sample_l);
            out2[frame] = float(input_sample_r);
        }
    }

    fn df1(biquad: &mut [f64; 15], state: usize, input: f64) -> f64 {
        let out = biquad[2] * input + biquad[3] * biquad[state] + biquad[4] * biquad[state + 1]
            - biquad[5] * biquad[state + 2]
            - biquad[6] * biquad[state + 3];
        biquad[state + 1] = biquad[state];
        biquad[state] = input;
        biquad[state + 3] = biquad[state + 2];
        biquad[state + 2] = out;
        out
    }
}
