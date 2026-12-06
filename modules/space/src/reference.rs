// A literal transcription of Galactic3::processReplacing by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

extern crate std;

use std::vec;
use std::vec::Vec;

#[expect(
    clippy::cast_possible_truncation,
    reason = "the C (int) cast of a positive value well inside i32"
)]
fn int(x: f64) -> i32 {
    x as i32
}

fn at(index: i32) -> usize {
    usize::try_from(index).expect("a valid C index")
}

fn double(x: i32) -> f64 {
    f64::from(x)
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
}

pub(crate) struct Reference {
    iir_al: f64,
    iir_bl: f64,
    a_il: Vec<f64>,
    a_jl: Vec<f64>,
    a_kl: Vec<f64>,
    a_ll: Vec<f64>,
    a_al: Vec<f64>,
    a_bl: Vec<f64>,
    a_cl: Vec<f64>,
    a_dl: Vec<f64>,
    a_el: Vec<f64>,
    a_fl: Vec<f64>,
    a_gl: Vec<f64>,
    a_hl: Vec<f64>,
    a_ml: Vec<f64>,
    a_mr: Vec<f64>,
    old_fpd: f64,
    feedback_al: f64,
    feedback_bl: f64,
    feedback_cl: f64,
    feedback_dl: f64,
    iir_ar: f64,
    iir_br: f64,
    a_ir: Vec<f64>,
    a_jr: Vec<f64>,
    a_kr: Vec<f64>,
    a_lr: Vec<f64>,
    a_ar: Vec<f64>,
    a_br: Vec<f64>,
    a_cr: Vec<f64>,
    a_dr: Vec<f64>,
    a_er: Vec<f64>,
    a_fr: Vec<f64>,
    a_gr: Vec<f64>,
    a_hr: Vec<f64>,
    feedback_ar: f64,
    feedback_br: f64,
    feedback_cr: f64,
    feedback_dr: f64,
    count_a: i32,
    count_b: i32,
    count_c: i32,
    count_d: i32,
    count_e: i32,
    count_f: i32,
    count_g: i32,
    count_h: i32,
    count_i: i32,
    count_j: i32,
    count_k: i32,
    count_l: i32,
    count_m: i32,
    vib_m: f64,
    bez: [f64; BEZ_TOTAL],
    fpd_l: u32,
    fpd_r: u32,
}

const BEZ_AL: usize = 0;
const BEZ_AR: usize = 1;
const BEZ_BL: usize = 2;
const BEZ_BR: usize = 3;
const BEZ_CL: usize = 4;
const BEZ_CR: usize = 5;
const BEZ_IN_L: usize = 6;
const BEZ_IN_R: usize = 7;
const BEZ_UN_IN_L: usize = 8;
const BEZ_UN_IN_R: usize = 9;
const BEZ_SAMP_L: usize = 10;
const BEZ_SAMP_R: usize = 11;
const BEZ_CYCLE: usize = 12;
const BEZ_TOTAL: usize = 13;

impl Reference {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        let mut bez = [0.0; BEZ_TOTAL];
        bez[BEZ_CYCLE] = 1.0;
        Self {
            iir_al: 0.0,
            iir_bl: 0.0,
            a_il: vec![0.0; 6480],
            a_jl: vec![0.0; 3660],
            a_kl: vec![0.0; 1720],
            a_ll: vec![0.0; 680],
            a_al: vec![0.0; 9700],
            a_bl: vec![0.0; 6000],
            a_cl: vec![0.0; 2320],
            a_dl: vec![0.0; 940],
            a_el: vec![0.0; 15220],
            a_fl: vec![0.0; 8460],
            a_gl: vec![0.0; 4540],
            a_hl: vec![0.0; 3200],
            a_ml: vec![0.0; 3111],
            a_mr: vec![0.0; 3111],
            old_fpd: 429_496.729_5,
            feedback_al: 0.0,
            feedback_bl: 0.0,
            feedback_cl: 0.0,
            feedback_dl: 0.0,
            iir_ar: 0.0,
            iir_br: 0.0,
            a_ir: vec![0.0; 6480],
            a_jr: vec![0.0; 3660],
            a_kr: vec![0.0; 1720],
            a_lr: vec![0.0; 680],
            a_ar: vec![0.0; 9700],
            a_br: vec![0.0; 6000],
            a_cr: vec![0.0; 2320],
            a_dr: vec![0.0; 940],
            a_er: vec![0.0; 15220],
            a_fr: vec![0.0; 8460],
            a_gr: vec![0.0; 4540],
            a_hr: vec![0.0; 3200],
            feedback_ar: 0.0,
            feedback_br: 0.0,
            feedback_cr: 0.0,
            feedback_dr: 0.0,
            count_a: 1,
            count_b: 1,
            count_c: 1,
            count_d: 1,
            count_e: 1,
            count_f: 1,
            count_g: 1,
            count_h: 1,
            count_i: 1,
            count_j: 1,
            count_k: 1,
            count_l: 1,
            count_m: 1,
            vib_m: 3.0,
            bez,
            fpd_l,
            fpd_r,
        }
    }

    #[expect(
        clippy::too_many_lines,
        clippy::similar_names,
        clippy::many_single_char_names,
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
        let (a, b, c, d, e) =
            (f64::from(p.a), f64::from(p.b), f64::from(p.c), f64::from(p.d), f64::from(p.e));
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= 48000.0;

        let regen = 0.0625 + ((1.0 - a) * 0.0625);
        let attenuate = (1.0 - (regen / 0.125)) * 1.333;
        let lowpass = (1.00001 - (1.0 - b)).powf(2.0) / f64::sqrt(overallscale);
        let drift = c.powi(3) * 0.001;
        let derez = (d / overallscale).clamp(0.0005, 1.0);
        let derez = 1.0 / double(int(1.0 / derez));
        let size = (e * 1.77) + 0.1;

        let delay_i = int(3407.0 * size);
        let delay_j = int(1823.0 * size);
        let delay_k = int(859.0 * size);
        let delay_l = int(331.0 * size);
        let delay_a = int(4801.0 * size);
        let delay_b = int(2909.0 * size);
        let delay_c = int(1153.0 * size);
        let delay_d = int(461.0 * size);
        let delay_e = int(7607.0 * size);
        let delay_f = int(4217.0 * size);
        let delay_g = int(2269.0 * size);
        let delay_h = int(1597.0 * size);
        let delay_m = 256;

        for frame in 0..in1.len() {
            let mut input_sample_l = f64::from(in1[frame]);
            let mut input_sample_r = f64::from(in2[frame]);
            if input_sample_l.abs() < 1.18e-23 {
                input_sample_l = f64::from(self.fpd_l) * 1.18e-17;
            }
            if input_sample_r.abs() < 1.18e-23 {
                input_sample_r = f64::from(self.fpd_r) * 1.18e-17;
            }

            self.vib_m += self.old_fpd * drift;
            if self.vib_m > (core::f64::consts::PI * 2.0) {
                self.vib_m = 0.0;
                self.old_fpd = 0.429_496_729_5 + (f64::from(self.fpd_l) * 0.000_000_000_061_8);
            }

            self.a_ml[at(self.count_m)] = input_sample_l * attenuate;
            self.a_mr[at(self.count_m)] = input_sample_r * attenuate;
            self.count_m += 1;
            if self.count_m < 0 || self.count_m > delay_m {
                self.count_m = 0;
            }

            let offset_ml = (self.vib_m.sin() + 1.0) * 127.0;
            let offset_mr = ((self.vib_m + (core::f64::consts::PI / 2.0)).sin() + 1.0) * 127.0;
            let working_ml = int(double(self.count_m) + offset_ml);
            let working_mr = int(double(self.count_m) + offset_mr);
            let wrap = |w: i32| if w > delay_m { delay_m + 1 } else { 0 };
            let mut interpol_ml = self.a_ml[at(working_ml - wrap(working_ml))]
                * (1.0 - (offset_ml - offset_ml.floor()));
            interpol_ml += self.a_ml[at(working_ml + 1 - wrap(working_ml + 1))]
                * (offset_ml - offset_ml.floor());
            let mut interpol_mr = self.a_mr[at(working_mr - wrap(working_mr))]
                * (1.0 - (offset_mr - offset_mr.floor()));
            interpol_mr += self.a_mr[at(working_mr + 1 - wrap(working_mr + 1))]
                * (offset_mr - offset_mr.floor());
            input_sample_l = interpol_ml;
            input_sample_r = interpol_mr;

            self.iir_al = (self.iir_al * (1.0 - lowpass)) + (input_sample_l * lowpass);
            input_sample_l = self.iir_al;
            self.iir_ar = (self.iir_ar * (1.0 - lowpass)) + (input_sample_r * lowpass);
            input_sample_r = self.iir_ar;

            let bez = &mut self.bez;
            bez[BEZ_CYCLE] += derez;
            bez[BEZ_SAMP_L] += (input_sample_l + bez[BEZ_IN_L]) * derez;
            bez[BEZ_SAMP_R] += (input_sample_r + bez[BEZ_IN_R]) * derez;
            bez[BEZ_IN_L] = input_sample_l;
            bez[BEZ_IN_R] = input_sample_r;
            if bez[BEZ_CYCLE] > 1.0 {
                bez[BEZ_CYCLE] = 0.0;

                let in_l = bez[BEZ_SAMP_L] + bez[BEZ_UN_IN_L];
                self.a_il[at(self.count_i)] = in_l + (self.feedback_ar * regen);
                self.a_jl[at(self.count_j)] = in_l + (self.feedback_br * regen);
                self.a_kl[at(self.count_k)] = in_l + (self.feedback_cr * regen);
                self.a_ll[at(self.count_l)] = in_l + (self.feedback_dr * regen);
                bez[BEZ_UN_IN_L] = bez[BEZ_SAMP_L];

                let in_r = bez[BEZ_SAMP_R] + bez[BEZ_UN_IN_R];
                self.a_ir[at(self.count_i)] = in_r + (self.feedback_al * regen);
                self.a_jr[at(self.count_j)] = in_r + (self.feedback_bl * regen);
                self.a_kr[at(self.count_k)] = in_r + (self.feedback_cl * regen);
                self.a_lr[at(self.count_l)] = in_r + (self.feedback_dl * regen);
                bez[BEZ_UN_IN_R] = bez[BEZ_SAMP_R];

                let advance = |count: &mut i32, delay: i32| {
                    *count += 1;
                    if *count < 0 || *count > delay {
                        *count = 0;
                    }
                };
                let read = |line: &[f64], count: i32, delay: i32| {
                    line[at(count - if count > delay { delay + 1 } else { 0 })]
                };

                advance(&mut self.count_i, delay_i);
                advance(&mut self.count_j, delay_j);
                advance(&mut self.count_k, delay_k);
                advance(&mut self.count_l, delay_l);

                let out_il = read(&self.a_il, self.count_i, delay_i);
                let out_jl = read(&self.a_jl, self.count_j, delay_j);
                let out_kl = read(&self.a_kl, self.count_k, delay_k);
                let out_ll = read(&self.a_ll, self.count_l, delay_l);
                let out_ir = read(&self.a_ir, self.count_i, delay_i);
                let out_jr = read(&self.a_jr, self.count_j, delay_j);
                let out_kr = read(&self.a_kr, self.count_k, delay_k);
                let out_lr = read(&self.a_lr, self.count_l, delay_l);

                self.a_al[at(self.count_a)] = out_il - (out_jl + out_kl + out_ll);
                self.a_bl[at(self.count_b)] = out_jl - (out_il + out_kl + out_ll);
                self.a_cl[at(self.count_c)] = out_kl - (out_il + out_jl + out_ll);
                self.a_dl[at(self.count_d)] = out_ll - (out_il + out_jl + out_kl);
                self.a_ar[at(self.count_a)] = out_ir - (out_jr + out_kr + out_lr);
                self.a_br[at(self.count_b)] = out_jr - (out_ir + out_kr + out_lr);
                self.a_cr[at(self.count_c)] = out_kr - (out_ir + out_jr + out_lr);
                self.a_dr[at(self.count_d)] = out_lr - (out_ir + out_jr + out_kr);

                advance(&mut self.count_a, delay_a);
                advance(&mut self.count_b, delay_b);
                advance(&mut self.count_c, delay_c);
                advance(&mut self.count_d, delay_d);

                let out_al = read(&self.a_al, self.count_a, delay_a);
                let out_bl = read(&self.a_bl, self.count_b, delay_b);
                let out_cl = read(&self.a_cl, self.count_c, delay_c);
                let out_dl = read(&self.a_dl, self.count_d, delay_d);
                let out_ar = read(&self.a_ar, self.count_a, delay_a);
                let out_br = read(&self.a_br, self.count_b, delay_b);
                let out_cr = read(&self.a_cr, self.count_c, delay_c);
                let out_dr = read(&self.a_dr, self.count_d, delay_d);

                self.a_el[at(self.count_e)] = out_al - (out_bl + out_cl + out_dl);
                self.a_fl[at(self.count_f)] = out_bl - (out_al + out_cl + out_dl);
                self.a_gl[at(self.count_g)] = out_cl - (out_al + out_bl + out_dl);
                self.a_hl[at(self.count_h)] = out_dl - (out_al + out_bl + out_cl);
                self.a_er[at(self.count_e)] = out_ar - (out_br + out_cr + out_dr);
                self.a_fr[at(self.count_f)] = out_br - (out_ar + out_cr + out_dr);
                self.a_gr[at(self.count_g)] = out_cr - (out_ar + out_br + out_dr);
                self.a_hr[at(self.count_h)] = out_dr - (out_ar + out_br + out_cr);

                advance(&mut self.count_e, delay_e);
                advance(&mut self.count_f, delay_f);
                advance(&mut self.count_g, delay_g);
                advance(&mut self.count_h, delay_h);

                let out_el = read(&self.a_el, self.count_e, delay_e);
                let out_fl = read(&self.a_fl, self.count_f, delay_f);
                let out_gl = read(&self.a_gl, self.count_g, delay_g);
                let out_hl = read(&self.a_hl, self.count_h, delay_h);
                let out_er = read(&self.a_er, self.count_e, delay_e);
                let out_fr = read(&self.a_fr, self.count_f, delay_f);
                let out_gr = read(&self.a_gr, self.count_g, delay_g);
                let out_hr = read(&self.a_hr, self.count_h, delay_h);

                self.feedback_al = out_el - (out_fl + out_gl + out_hl);
                self.feedback_bl = out_fl - (out_el + out_gl + out_hl);
                self.feedback_cl = out_gl - (out_el + out_fl + out_hl);
                self.feedback_dl = out_hl - (out_el + out_fl + out_gl);
                self.feedback_ar = out_er - (out_fr + out_gr + out_hr);
                self.feedback_br = out_fr - (out_er + out_gr + out_hr);
                self.feedback_cr = out_gr - (out_er + out_fr + out_hr);
                self.feedback_dr = out_hr - (out_er + out_fr + out_gr);

                input_sample_l = (out_el + out_fl + out_gl + out_hl) / 8.0;
                input_sample_r = (out_er + out_fr + out_gr + out_hr) / 8.0;

                let bez = &mut self.bez;
                bez[BEZ_CL] = bez[BEZ_BL];
                bez[BEZ_BL] = bez[BEZ_AL];
                bez[BEZ_AL] = input_sample_l;
                bez[BEZ_SAMP_L] = 0.0;

                bez[BEZ_CR] = bez[BEZ_BR];
                bez[BEZ_BR] = bez[BEZ_AR];
                bez[BEZ_AR] = input_sample_r;
                bez[BEZ_SAMP_R] = 0.0;
            }
            let bez = &self.bez;
            let cbl = (bez[BEZ_CL] * (1.0 - bez[BEZ_CYCLE])) + (bez[BEZ_BL] * bez[BEZ_CYCLE]);
            let cbr = (bez[BEZ_CR] * (1.0 - bez[BEZ_CYCLE])) + (bez[BEZ_BR] * bez[BEZ_CYCLE]);
            let bal = (bez[BEZ_BL] * (1.0 - bez[BEZ_CYCLE])) + (bez[BEZ_AL] * bez[BEZ_CYCLE]);
            let bar = (bez[BEZ_BR] * (1.0 - bez[BEZ_CYCLE])) + (bez[BEZ_AR] * bez[BEZ_CYCLE]);
            let cbal =
                (bez[BEZ_BL] + (cbl * (1.0 - bez[BEZ_CYCLE])) + (bal * bez[BEZ_CYCLE])) * 0.125;
            let cbar =
                (bez[BEZ_BR] + (cbr * (1.0 - bez[BEZ_CYCLE])) + (bar * bez[BEZ_CYCLE])) * 0.125;
            input_sample_l = cbal;
            input_sample_r = cbar;

            self.iir_bl = (self.iir_bl * (1.0 - lowpass)) + (input_sample_l * lowpass);
            input_sample_l = self.iir_bl;
            self.iir_br = (self.iir_br * (1.0 - lowpass)) + (input_sample_r * lowpass);
            input_sample_r = self.iir_br;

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
