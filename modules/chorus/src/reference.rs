// A literal transcription of Junologue chorus (MODFX_INIT, MODFX_PROCESS without the sub path, MODFX_PARAM, updateTimeParam) by Peter Allwin, Copyright 2020 Peter Allwin, MIT licence, with the logue SDK's DelayLine, SimpleLFO and BiQuad, Copyright (c) 2018 KORG INC., BSD 3-Clause licence; see PROVENANCE.md.

extern crate std;

use std::vec;
use std::vec::Vec;

const SAMPLERATE: f32 = 48000.0;
const DB0: f32 = 1.0;
const DB3: f32 = core::f32::consts::FRAC_1_SQRT_2;
const DBINF: f32 = 0.0;

#[derive(Clone, Copy)]
struct Pair {
    a: f32,
    b: f32,
}

#[derive(Clone, Copy)]
struct RangeT {
    min: f32,
    max: f32,
}

const DELAY_GAINS: [Pair; 3] =
    [Pair { a: DB0, b: DBINF }, Pair { a: DB3, b: DB3 }, Pair { a: DBINF, b: DB0 }];
const MODE_COUNT: usize = 3;
const DELAY_TIMES: [RangeT; 2] =
    [RangeT { min: 0.00154, max: 0.00515 }, RangeT { min: 0.00151, max: 0.00540 }];
const RATES: [f32; 2] = [0.513, 0.863];
const PRE_LPF_CUTOFF: RangeT = RangeT { min: 2000.0, max: 23500.0 };
const POST_LPF_CUTOFF: RangeT = RangeT { min: 6000.0, max: 23500.0 };

fn nextpow2_u32_constexpr(mut x: u32) -> u32 {
    x -= 1;
    x |= x >> 1;
    x |= x >> 2;
    x |= x >> 4;
    x |= x >> 8;
    x |= x >> 16;
    x + 1
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the C casts")]
fn delay_size() -> u32 {
    nextpow2_u32_constexpr((DELAY_TIMES[0].max.max(DELAY_TIMES[1].max) * SAMPLERATE) as u32 + 1)
}

fn fastsqrt(number: f32) -> f32 {
    let x2 = number * 0.5;
    let mut y = number;
    let mut i = y.to_bits().cast_signed();
    i = 0x5f37_59df - (i >> 1);
    y = f32::from_bits(i.cast_unsigned());
    y *= 1.5 - (x2 * y * y);
    y *= 1.5 - (x2 * y * y);
    1.0 / y.abs()
}

fn soft_limit(x: f32) -> f32 {
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

fn linintf(fr: f32, x0: f32, x1: f32) -> f32 {
    x0 + fr * (x1 - x0)
}

fn fx_tanpif(x: f32) -> f32 {
    (core::f32::consts::PI * x).tan()
}

#[expect(clippy::cast_possible_truncation, reason = "the C (q31_t) cast")]
fn f32_to_q31(f: f32) -> i32 {
    (f * 2_147_483_647.0_f32) as i32
}

#[expect(
    clippy::cast_precision_loss,
    clippy::excessive_precision,
    reason = "the C (float) cast and the SDK constant as printed"
)]
fn q31_to_f32(q: i32) -> f32 {
    q as f32 * 4.656_612_873_077_39e-10
}

#[expect(clippy::struct_field_names, reason = "the SDK's member names")]
struct DelayLine {
    m_line: Vec<f32>,
    m_mask: u32,
    m_write_idx: u32,
}

impl DelayLine {
    fn new(size: u32) -> Self {
        Self { m_line: vec![0.0; size as usize], m_mask: size - 1, m_write_idx: 0 }
    }

    fn write(&mut self, s: f32) {
        self.m_line[(self.m_write_idx & self.m_mask) as usize] = s;
        self.m_write_idx = self.m_write_idx.wrapping_sub(1);
    }

    fn read(&self, pos: u32) -> f32 {
        self.m_line[(self.m_write_idx.wrapping_add(pos) & self.m_mask) as usize]
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the C cast")]
    #[expect(clippy::cast_precision_loss, reason = "the C cast")]
    fn read_frac(&self, pos: f32) -> f32 {
        let base = pos as u32;
        let frac = pos - base as f32;
        let s0 = self.read(base);
        let s1 = self.read(base + 1);
        linintf(frac, s0, s1)
    }
}

struct SimpleLfo {
    phi0: i32,
    w0: i32,
}

impl SimpleLfo {
    fn new() -> Self {
        Self { phi0: i32::MIN, w0: 0 }
    }

    fn cycle(&mut self) {
        self.phi0 = self.phi0.wrapping_add(self.w0);
    }

    fn set_f0(&mut self, f0: f32, fsrecip: f32) {
        self.w0 = f32_to_q31(2.0 * f0 * fsrecip);
    }

    fn triangle_uni(&self) -> f32 {
        q31_to_f32(self.phi0).abs()
    }
}

#[derive(Clone, Copy, Default)]
struct Coeffs {
    ff0: f32,
    ff1: f32,
    fb1: f32,
}

impl Coeffs {
    fn set_folp(&mut self, k: f32) {
        let kp1 = k + 1.0;
        let km1 = k - 1.0;
        self.ff0 = k / kp1;
        self.ff1 = self.ff0;
        self.fb1 = km1 / kp1;
    }
}

#[derive(Clone, Copy, Default)]
struct BiQuad {
    m_coeffs: Coeffs,
    m_z1: f32,
}

impl BiQuad {
    fn process_fo(&mut self, xn: f32) -> f32 {
        let acc = self.m_coeffs.ff0 * xn + self.m_z1;
        self.m_z1 = self.m_coeffs.ff1 * xn;
        self.m_z1 -= self.m_coeffs.fb1 * acc;
        acc
    }
}

pub(crate) struct Reference {
    main_delay: DelayLine,
    lfo_1: SimpleLfo,
    lfo_2: SimpleLfo,
    main_pre_lpf: BiQuad,
    main_post_lpf_l: BiQuad,
    main_post_lpf_r: BiQuad,
    delay_gain: Pair,
    dry_gain: f32,
    wet_gain: f32,
}

impl Reference {
    pub(crate) fn modfx_init() -> Self {
        let mut reference = Self {
            main_delay: DelayLine::new(delay_size()),
            lfo_1: SimpleLfo::new(),
            lfo_2: SimpleLfo::new(),
            main_pre_lpf: BiQuad::default(),
            main_post_lpf_l: BiQuad::default(),
            main_post_lpf_r: BiQuad::default(),
            delay_gain: DELAY_GAINS[0],
            dry_gain: DB3,
            wet_gain: DB3,
        };
        reference.lfo_1.set_f0(RATES[0], 1.0 / SAMPLERATE);
        reference.lfo_2.set_f0(RATES[1], 1.0 / SAMPLERATE);
        reference.set_lpf_cutoff(0.5);
        reference
    }

    fn set_lpf_cutoff(&mut self, fr: f32) {
        self.main_pre_lpf.m_coeffs.set_folp(fx_tanpif(linintf(
            fr * fr,
            PRE_LPF_CUTOFF.min / SAMPLERATE,
            PRE_LPF_CUTOFF.max / SAMPLERATE,
        )));
        self.main_post_lpf_l.m_coeffs.set_folp(fx_tanpif(linintf(
            fr * fr,
            POST_LPF_CUTOFF.min / SAMPLERATE,
            POST_LPF_CUTOFF.max / SAMPLERATE,
        )));
        self.main_post_lpf_r.m_coeffs = self.main_post_lpf_l.m_coeffs;
    }

    fn read_delay(delay: &DelayLine, t: RangeT, p: f32) -> f32 {
        delay.read_frac((t.min + ((t.max - t.min) * p)) * SAMPLERATE)
    }

    fn read_delays(delay: &DelayLine, p: f32) -> Pair {
        Pair {
            a: Self::read_delay(delay, DELAY_TIMES[0], p),
            b: Self::read_delay(delay, DELAY_TIMES[1], 1.0 - p),
        }
    }

    #[expect(clippy::similar_names, reason = "the upstream names")]
    pub(crate) fn modfx_process(&mut self, main_xn: &[(f32, f32)], main_yn: &mut [(f32, f32)]) {
        for (input, output) in main_xn.iter().zip(main_yn.iter_mut()) {
            let reduced = input.0 + input.1;
            self.main_delay.write(self.main_pre_lpf.process_fo(soft_limit(reduced)));
            self.lfo_1.cycle();
            self.lfo_2.cycle();
            let lfo_val1 = self.lfo_1.triangle_uni();
            let lfo_val2 = self.lfo_2.triangle_uni();
            let one = Self::read_delays(&self.main_delay, lfo_val1);
            let two = Self::read_delays(&self.main_delay, lfo_val2);
            let main = Pair {
                a: one.a * self.delay_gain.a + two.a * self.delay_gain.b,
                b: one.b * self.delay_gain.a + two.b * self.delay_gain.b,
            };
            let filtered = Pair {
                a: self.main_post_lpf_l.process_fo(main.a),
                b: self.main_post_lpf_r.process_fo(main.b),
            };
            *output = (
                input.0 * self.dry_gain + filtered.a * self.wet_gain,
                input.1 * self.dry_gain + filtered.b * self.wet_gain,
            );
        }
    }

    fn interpolate_gain(fr: f32, x: usize, y: usize) -> Pair {
        Pair {
            a: linintf(fr, DELAY_GAINS[x].a, DELAY_GAINS[y].a),
            b: linintf(fr, DELAY_GAINS[x].b, DELAY_GAINS[y].b),
        }
    }

    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the C cast")]
    #[expect(clippy::cast_precision_loss, reason = "the C cast")]
    pub(crate) fn update_time_param(&mut self, value: f32) {
        let value_scaled = value * (MODE_COUNT as f32 - 0.0001);
        let mode = value_scaled as usize;
        let mode_frac = value_scaled - mode as f32;
        if mode_frac < 0.1 && mode > 0 {
            let fr = 0.5 + (mode_frac * 5.0);
            self.delay_gain = Self::interpolate_gain(fr, mode - 1, mode);
            self.set_lpf_cutoff(1.0 - fr);
        } else if mode_frac > 0.9 && mode < MODE_COUNT - 1 {
            let fr = (mode_frac - 0.9) * 5.0;
            self.delay_gain = Self::interpolate_gain(fr, mode, mode + 1);
            self.set_lpf_cutoff(1.0 - fr);
        } else {
            self.delay_gain = DELAY_GAINS[mode];
            self.set_lpf_cutoff(((mode_frac - 0.1) * 1.25).clamp(0.0, 1.0));
        }
    }

    pub(crate) fn update_depth_param(&mut self, valf: f32) {
        self.dry_gain = fastsqrt(1.0 - valf);
        self.wet_gain = fastsqrt(valf);
    }
}
