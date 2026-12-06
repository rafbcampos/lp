use lp_dsp::math;
use lp_dsp::svf::Svf;

use crate::params::{Settings, Times};

pub(crate) const OCTAVES_PER_DB: f32 = 0.166_096_4;
const DB_PER_OCTAVE: f32 = 6.020_6;
const QUIETEST: f32 = 1.0e-6;
const FLAT: f32 = 0.0;
const OPEN_HZ: f32 = 20.5;
const AVERAGE_SECONDS: f32 = 0.015;
const AT_REST_DB: f32 = 1.0e-5;
const AT_REST_POWER: f32 = 1.0e-20;

#[derive(Debug, Default, Clone, Copy)]
struct Pole {
    seconds: f32,
    keep: f32,
}

impl Pole {
    fn tune(&mut self, seconds: f32, sample_rate: f32) {
        if self.seconds.to_bits() != seconds.to_bits() {
            self.seconds = seconds;
            self.keep = math::exp(-1.0 / (seconds * sample_rate));
        }
    }

    fn towards(self, now: f32, target: f32) -> f32 {
        self.keep * now + (1.0 - self.keep) * target
    }
}

fn settled(value: f32, target: f32) -> f32 {
    if value < AT_REST_DB && target < value { 0.0 } else { value }
}

#[derive(Debug, Default)]
struct Poles {
    attack: Pole,
    release: Pole,
    sustained: Pole,
    average: Pole,
}

#[derive(Debug, Default)]
pub(crate) struct Detector {
    left: Svf,
    right: Svf,
    tuned_hz: f32,
    poles: Poles,
    power: f32,
    peak: f32,
    sustained: f32,
    reduction: f32,
}

impl Detector {
    pub(crate) fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.power = 0.0;
        self.peak = 0.0;
        self.sustained = 0.0;
        self.reduction = 0.0;
    }

    pub(crate) fn reduction_db(&self) -> f32 {
        self.reduction
    }

    pub(crate) fn is_at_rest(&self) -> bool {
        self.reduction == 0.0 && self.peak == 0.0 && self.sustained == 0.0
    }

    pub(crate) fn frames_to_rest(&self, times: &Times, sample_rate: f32) -> f32 {
        let held = self.reduction.max(self.peak).max(self.sustained);
        let slowest = times.release_seconds + times.attack_seconds;
        slowest
            * sample_rate
            * math::log2(held.max(AT_REST_DB) / AT_REST_DB)
            * core::f32::consts::LN_2
    }

    pub(crate) fn tune(&mut self, settings: &Settings, sample_rate: f32) {
        let times = &settings.times;
        self.poles.attack.tune(times.attack_seconds, sample_rate);
        self.poles.release.tune(times.fast_release_seconds(), sample_rate);
        self.poles.sustained.tune(times.release_seconds, sample_rate);
        self.poles.average.tune(AVERAGE_SECONDS, sample_rate);
        if self.tuned_hz.to_bits() != settings.low_cut_hz.to_bits() {
            self.tuned_hz = settings.low_cut_hz;
            self.left.set(settings.low_cut_hz, FLAT, sample_rate);
            self.right.copy_coefficients(&self.left);
        }
    }

    fn level(&mut self, settings: &Settings, l: f32, r: f32) -> f32 {
        let (l, r) = if settings.low_cut_hz > OPEN_HZ {
            (self.left.process(l).high, self.right.process(r).high)
        } else {
            (l, r)
        };
        let power = self.poles.average.towards(self.power, (l * l).max(r * r));
        self.power = if power < AT_REST_POWER { 0.0 } else { power };
        let peak = l.abs().max(r.abs());
        math::lerp(peak, math::sqrt(self.power), settings.average)
    }

    pub(crate) fn follow(
        &mut self,
        settings: &Settings,
        left: &[f32],
        right: &[f32],
        reductions: &mut [f32],
    ) {
        let auto = settings.times.auto;
        for ((l, r), out) in left.iter().zip(right).zip(reductions) {
            let level_db = DB_PER_OCTAVE * math::log2(self.level(settings, *l, *r).max(QUIETEST));
            let wanted = settings.curve.reduction_db(level_db);
            let peak = wanted.max(self.poles.release.towards(self.peak, wanted));
            self.peak = settled(peak, wanted);
            let sustained = self.poles.sustained.towards(self.sustained, wanted);
            self.sustained = if auto { settled(sustained, wanted) } else { 0.0 };
            let held = self.peak.max(self.sustained);
            self.reduction = settled(self.poles.attack.towards(self.reduction, held), held);
            *out = self.reduction;
        }
    }
}
