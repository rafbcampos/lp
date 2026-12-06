// A literal transcription of Verbity2::processReplacing by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see PROVENANCE.md.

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
}

const A: usize = 0;
const B: usize = 1;
const C: usize = 2;
const D: usize = 3;
const E: usize = 4;
const F: usize = 5;
const G: usize = 6;
const H: usize = 7;
const I: usize = 8;
const J: usize = 9;
const K: usize = 10;
const L: usize = 11;
const M: usize = 12;
const N: usize = 13;
const O: usize = 14;
const P: usize = 15;
const Q: usize = 16;
const R: usize = 17;
const S: usize = 18;
const T: usize = 19;
const U: usize = 20;
const V: usize = 21;
const W: usize = 22;
const X: usize = 23;
const Y: usize = 24;
const LINES: usize = 25;

const SIZES: [usize; LINES] = [
    5005, 4351, 3325, 2143, 679, 4953, 4159, 2793, 1813, 645, 4921, 3931, 2769, 1735, 441, 4801,
    3531, 2391, 1173, 351, 4753, 3331, 2349, 789, 283,
];

pub(crate) struct Reference {
    iir_al: f64,
    iir_bl: f64,
    iir_ar: f64,
    iir_br: f64,
    al: Vec<Vec<f64>>,
    ar: Vec<Vec<f64>>,
    feedback_l: [f64; 5],
    feedback_r: [f64; 5],
    previous_l: [f64; 5],
    previous_r: [f64; 5],
    last_ref_l: [f64; 7],
    last_ref_r: [f64; 7],
    count: [i32; LINES],
    delay: [i32; LINES],
    cycle: i32,
    fpd_l: u32,
    fpd_r: u32,
}

impl Reference {
    pub(crate) fn new(fpd_l: u32, fpd_r: u32) -> Self {
        Self {
            iir_al: 0.0,
            iir_bl: 0.0,
            iir_ar: 0.0,
            iir_br: 0.0,
            al: SIZES.iter().map(|size| vec![0.0; *size]).collect(),
            ar: SIZES.iter().map(|size| vec![0.0; *size]).collect(),
            feedback_l: [0.0; 5],
            feedback_r: [0.0; 5],
            previous_l: [0.0; 5],
            previous_r: [0.0; 5],
            last_ref_l: [0.0; 7],
            last_ref_r: [0.0; 7],
            count: [1; LINES],
            delay: [0; LINES],
            cycle: 0,
            fpd_l,
            fpd_r,
        }
    }

    fn put(&mut self, line: usize, left: f64, right: f64) {
        let count = at(self.count[line]);
        self.al[line][count] = left;
        self.ar[line][count] = right;
    }

    fn step(&mut self, line: usize) {
        self.count[line] += 1;
        if self.count[line] < 0 || self.count[line] > self.delay[line] {
            self.count[line] = 0;
        }
    }

    fn out(&self, line: usize) -> (f64, f64) {
        let count = self.count[line];
        let delay = self.delay[line];
        let index = at(count - if count > delay { delay + 1 } else { 0 });
        (self.al[line][index], self.ar[line][index])
    }

    #[expect(
        clippy::too_many_lines,
        clippy::similar_names,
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
        let (a, b, c, d) = (f64::from(p.a), f64::from(p.b), f64::from(p.c), f64::from(p.d));
        let mut overallscale = 1.0;
        overallscale /= 44100.0;
        overallscale *= 48000.0;
        let mut cycle_end = int(f64::floor(overallscale));
        cycle_end = cycle_end.clamp(1, 4);
        if self.cycle > cycle_end - 1 {
            self.cycle = cycle_end - 1;
        }

        let size = (a.powf(2.0) * 0.9) + 0.1;
        let regen = (1.0 - (1.0 - b).powf(3.0)) * 0.00032;
        let mulch_setting = c;
        let lowpass = (1.0 - (mulch_setting * 0.75)) / f64::sqrt(overallscale);
        let highpass = (0.007 + (mulch_setting * 0.022)) / f64::sqrt(overallscale);
        let interpolate_max = 0.07 + (mulch_setting * 0.4);
        let wet = (d * 2.0).clamp(0.0, 1.0);
        let dry = (2.0 - d * 2.0).clamp(0.0, 1.0);

        let lengths: [f64; LINES] = [
            5003.0, 4349.0, 3323.0, 2141.0, 677.0, 4951.0, 4157.0, 2791.0, 1811.0, 643.0, 4919.0,
            3929.0, 2767.0, 1733.0, 439.0, 4799.0, 3529.0, 2389.0, 1171.0, 349.0, 4751.0, 3329.0,
            2347.0, 787.0, 281.0,
        ];
        for (delay, length) in self.delay.iter_mut().zip(lengths) {
            *delay = int(length * size);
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
            let mut dry_sample_l = input_sample_l;
            let mut dry_sample_r = input_sample_r;

            if self.iir_al.abs() < 1.18e-37 {
                self.iir_al = 0.0;
            }
            self.iir_al = (self.iir_al * (1.0 - highpass)) + (input_sample_l * highpass);
            input_sample_l -= self.iir_al;
            if self.iir_ar.abs() < 1.18e-37 {
                self.iir_ar = 0.0;
            }
            self.iir_ar = (self.iir_ar * (1.0 - highpass)) + (input_sample_r * highpass);
            input_sample_r -= self.iir_ar;

            let interpolate_l =
                interpolate_max + (interpolate_max * (f64::from(self.fpd_l) / f64::from(u32::MAX)));
            let interpolate_r =
                interpolate_max + (interpolate_max * (f64::from(self.fpd_r) / f64::from(u32::MAX)));

            self.cycle += 1;
            if self.cycle == cycle_end {
                for x in 0..5 {
                    self.feedback_l[x] = (self.feedback_l[x] * (1.0 - interpolate_l))
                        + (self.previous_l[x] * interpolate_l);
                    self.previous_l[x] = self.feedback_l[x];
                }
                for x in 0..5 {
                    self.feedback_r[x] = (self.feedback_r[x] * (1.0 - interpolate_r))
                        + (self.previous_r[x] * interpolate_r);
                    self.previous_r[x] = self.feedback_r[x];
                }

                let fl = self.feedback_l;
                let fr = self.feedback_r;
                let regenerate =
                    |feedback: f64| feedback * (regen * (1.0 - (feedback * regen).abs()));
                for (x, line) in [A, B, C, D, E].into_iter().enumerate() {
                    self.put(
                        line,
                        input_sample_l + regenerate(fl[x]),
                        input_sample_r + regenerate(fr[x]),
                    );
                }
                for line in [A, B, C, D, E] {
                    self.step(line);
                }
                let (out_al, out_ar) = self.out(A);
                let (out_bl, out_br) = self.out(B);
                let (out_cl, out_cr) = self.out(C);
                let (out_dl, out_dr) = self.out(D);
                let (out_el, out_er) = self.out(E);

                self.put(
                    F,
                    (out_al * 3.0) - ((out_bl + out_cl + out_dl + out_el) * 2.0),
                    (out_ar * 3.0) - ((out_br + out_cr + out_dr + out_er) * 2.0),
                );
                self.put(
                    G,
                    (out_bl * 3.0) - ((out_al + out_cl + out_dl + out_el) * 2.0),
                    (out_br * 3.0) - ((out_ar + out_cr + out_dr + out_er) * 2.0),
                );
                self.put(
                    H,
                    (out_cl * 3.0) - ((out_al + out_bl + out_dl + out_el) * 2.0),
                    (out_cr * 3.0) - ((out_ar + out_br + out_dr + out_er) * 2.0),
                );
                self.put(
                    I,
                    (out_dl * 3.0) - ((out_al + out_bl + out_cl + out_el) * 2.0),
                    (out_dr * 3.0) - ((out_ar + out_br + out_cr + out_er) * 2.0),
                );
                self.put(
                    J,
                    (out_el * 3.0) - ((out_al + out_bl + out_cl + out_dl) * 2.0),
                    (out_er * 3.0) - ((out_ar + out_br + out_cr + out_dr) * 2.0),
                );
                for line in [F, G, H, I, J] {
                    self.step(line);
                }
                let (out_fl, out_fr) = self.out(F);
                let (out_gl, out_gr) = self.out(G);
                let (out_hl, out_hr) = self.out(H);
                let (out_il, out_ir) = self.out(I);
                let (out_jl, out_jr) = self.out(J);

                self.put(
                    K,
                    (out_fl * 3.0) - ((out_gl + out_hl + out_il + out_jl) * 2.0),
                    (out_fr * 3.0) - ((out_gr + out_hr + out_ir + out_jr) * 2.0),
                );
                self.put(
                    L,
                    (out_gl * 3.0) - ((out_fl + out_hl + out_il + out_jl) * 2.0),
                    (out_gr * 3.0) - ((out_fr + out_hr + out_ir + out_jr) * 2.0),
                );
                self.put(
                    M,
                    (out_hl * 3.0) - ((out_fl + out_gl + out_il + out_jl) * 2.0),
                    (out_hr * 3.0) - ((out_fr + out_gr + out_ir + out_jr) * 2.0),
                );
                self.put(
                    N,
                    (out_il * 3.0) - ((out_fl + out_gl + out_hl + out_jl) * 2.0),
                    (out_ir * 3.0) - ((out_fr + out_gr + out_hr + out_jr) * 2.0),
                );
                self.put(
                    O,
                    (out_jl * 3.0) - ((out_fl + out_gl + out_hl + out_il) * 2.0),
                    (out_jr * 3.0) - ((out_fr + out_gr + out_hr + out_ir) * 2.0),
                );
                for line in [K, L, M, N, O] {
                    self.step(line);
                }
                let (out_kl, out_kr) = self.out(K);
                let (out_ll, out_lr) = self.out(L);
                let (out_ml, out_mr) = self.out(M);
                let (out_nl, out_nr) = self.out(N);
                let (out_ol, out_or) = self.out(O);

                self.put(
                    P,
                    (out_kl * 3.0) - ((out_ll + out_ml + out_nl + out_ol) * 2.0),
                    (out_kr * 3.0) - ((out_lr + out_mr + out_nr + out_or) * 2.0),
                );
                self.put(
                    Q,
                    (out_ll * 3.0) - ((out_kl + out_ml + out_nl + out_ol) * 2.0),
                    (out_lr * 3.0) - ((out_kr + out_mr + out_nr + out_or) * 2.0),
                );
                self.put(
                    R,
                    (out_ml * 3.0) - ((out_kl + out_ll + out_nl + out_ol) * 2.0),
                    (out_mr * 3.0) - ((out_kr + out_lr + out_nr + out_or) * 2.0),
                );
                self.put(
                    S,
                    (out_nl * 3.0) - ((out_kl + out_ll + out_ml + out_ol) * 2.0),
                    (out_nr * 3.0) - ((out_kr + out_lr + out_mr + out_or) * 2.0),
                );
                self.put(
                    T,
                    (out_ol * 3.0) - ((out_kl + out_ll + out_ml + out_nl) * 2.0),
                    (out_or * 3.0) - ((out_kr + out_lr + out_mr + out_nr) * 2.0),
                );
                for line in [P, Q, R, S, T] {
                    self.step(line);
                }
                let (out_pl, out_pr) = self.out(P);
                let (out_ql, out_qr) = self.out(Q);
                let (out_rl, out_rr) = self.out(R);
                let (out_sl, out_sr) = self.out(S);
                let (out_tl, out_tr) = self.out(T);

                self.put(
                    U,
                    (out_pl * 3.0) - ((out_ql + out_rl + out_sl + out_tl) * 2.0),
                    (out_pr * 3.0) - ((out_qr + out_rr + out_sr + out_tr) * 2.0),
                );
                self.put(
                    V,
                    (out_ql * 3.0) - ((out_pl + out_rl + out_sl + out_tl) * 2.0),
                    (out_qr * 3.0) - ((out_pr + out_rr + out_sr + out_tr) * 2.0),
                );
                self.put(
                    W,
                    (out_rl * 3.0) - ((out_pl + out_ql + out_sl + out_tl) * 2.0),
                    (out_rr * 3.0) - ((out_pr + out_qr + out_sr + out_tr) * 2.0),
                );
                self.put(
                    X,
                    (out_sl * 3.0) - ((out_pl + out_ql + out_rl + out_tl) * 2.0),
                    (out_sr * 3.0) - ((out_pr + out_qr + out_rr + out_tr) * 2.0),
                );
                self.put(
                    Y,
                    (out_tl * 3.0) - ((out_pl + out_ql + out_rl + out_sl) * 2.0),
                    (out_tr * 3.0) - ((out_pr + out_qr + out_rr + out_sr) * 2.0),
                );
                for line in [U, V, W, X, Y] {
                    self.step(line);
                }
                let (out_ul, out_ur) = self.out(U);
                let (out_vl, out_vr) = self.out(V);
                let (out_wl, out_wr) = self.out(W);
                let (out_xl, out_xr) = self.out(X);
                let (out_yl, out_yr) = self.out(Y);

                self.feedback_r[0] = (out_ul * 3.0) - ((out_vl + out_wl + out_xl + out_yl) * 2.0);
                self.feedback_l[1] = (out_vl * 3.0) - ((out_ul + out_wl + out_xl + out_yl) * 2.0);
                self.feedback_r[2] = (out_wl * 3.0) - ((out_ul + out_vl + out_xl + out_yl) * 2.0);
                self.feedback_l[3] = (out_xl * 3.0) - ((out_ul + out_vl + out_wl + out_yl) * 2.0);
                self.feedback_r[4] = (out_yl * 3.0) - ((out_ul + out_vl + out_wl + out_xl) * 2.0);

                self.feedback_l[0] = (out_ur * 3.0) - ((out_vr + out_wr + out_xr + out_yr) * 2.0);
                self.feedback_r[1] = (out_vr * 3.0) - ((out_ur + out_wr + out_xr + out_yr) * 2.0);
                self.feedback_l[2] = (out_wr * 3.0) - ((out_ur + out_vr + out_xr + out_yr) * 2.0);
                self.feedback_r[3] = (out_xr * 3.0) - ((out_ur + out_vr + out_wr + out_yr) * 2.0);
                self.feedback_l[4] = (out_yr * 3.0) - ((out_ur + out_vr + out_wr + out_xr) * 2.0);

                input_sample_l = (out_ul + out_vl + out_wl + out_xl + out_yl) * 0.0016;
                input_sample_r = (out_ur + out_vr + out_wr + out_xr + out_yr) * 0.0016;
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
                input_sample_l = self.last_ref_l[at(self.cycle)];
                input_sample_r = self.last_ref_r[at(self.cycle)];
            } else {
                input_sample_l = self.last_ref_l[at(self.cycle)];
                input_sample_r = self.last_ref_r[at(self.cycle)];
            }

            if self.iir_bl.abs() < 1.18e-37 {
                self.iir_bl = 0.0;
            }
            self.iir_bl = (self.iir_bl * (1.0 - lowpass)) + (input_sample_l * lowpass);
            input_sample_l = self.iir_bl;
            if self.iir_br.abs() < 1.18e-37 {
                self.iir_br = 0.0;
            }
            self.iir_br = (self.iir_br * (1.0 - lowpass)) + (input_sample_r * lowpass);
            input_sample_r = self.iir_br;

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
