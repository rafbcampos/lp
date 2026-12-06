// Port of the one-voice audio-input path of rings/dsp/part.cc, rings/dsp/limiter.h and the input noise gate of rings/rings.cc, Copyright 2015 Emilie Gillet, MIT licence; see PROVENANCE.md.

use alloc::boxed::Box;
use alloc::vec::Vec;

use lp_dsp::math;
use mi_plaits_dsp::utils::filter::{DcBlocker, FilterMode, FrequencyApproximation, Svf};
use mi_plaits_dsp::utils::soft_limit;

use crate::modal::{Modal, Patch};
use crate::string::{Strike, String};
use crate::tables::{CHORD_TABLE, CHORDS, STRINGS};
use crate::units::{Random, semitones_to_ratio};

const SAMPLE_RATE: f32 = 48_000.0;
const A3: f32 = 440.0 / SAMPLE_RATE;
const INPUT_DC_BLOCKER_HZ: f32 = 10.0;
const EXCITATION_Q: f32 = 0.8;
const NOISE_GATE_THRESHOLD: f32 = 0.000_03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    Modal,
    Strings,
    String,
}

impl Model {
    fn gain(self) -> f32 {
        match self {
            Self::Modal | Self::String => 1.4,
            Self::Strings => 1.0,
        }
    }

    pub(crate) fn strings(self) -> usize {
        match self {
            Self::Modal => 0,
            Self::Strings => STRINGS,
            Self::String => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Performance {
    pub(crate) model: Model,
    pub(crate) note: f32,
    pub(crate) chord_control: f32,
    pub(crate) patch: Patch,
}

impl Performance {
    pub(crate) fn frequency(&self) -> f32 {
        note_frequency(self.note)
    }

    pub(crate) fn dispersion(&self) -> f32 {
        let structure = self.patch.structure;
        if structure < 0.24 {
            (structure - 0.24) * 4.166
        } else if structure > 0.26 {
            (structure - 0.26) * 1.351_35
        } else {
            0.0
        }
    }

    pub(crate) fn string_damping(&self, string: usize) -> f32 {
        let index = math::from_usize(string) / math::from_usize(self.model.strings().max(1));
        self.patch.damping + index * (0.95 - self.patch.damping)
    }
}

pub(crate) fn input_blocker_fall_frames() -> f32 {
    core::f32::consts::LN_10 * 3.0 * SAMPLE_RATE / INPUT_DC_BLOCKER_HZ
}

pub(crate) fn note_frequency(note: f32) -> f32 {
    semitones_to_ratio(note - 69.0) * A3
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Gate {
    level: f32,
}

impl Gate {
    pub(crate) fn process(&mut self, block: &mut [f32]) {
        for x in block {
            let error = *x * *x - self.level;
            self.level += error * if error > 0.0 { 0.1 } else { 0.0001 };
            let gain = if self.level <= NOISE_GATE_THRESHOLD {
                (1.0 / NOISE_GATE_THRESHOLD) * self.level
            } else {
                1.0
            };
            *x *= gain;
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Limiter {
    peak: f32,
}

impl Limiter {
    const RESTING: Self = Self { peak: 0.5 };

    fn process(&mut self, l: &mut [f32], r: &mut [f32], pre_gain: f32) {
        for (l, r) in l.iter_mut().zip(r) {
            let l_pre = *l * pre_gain;
            let r_pre = *r * pre_gain;
            let peak = l_pre.abs().max(r_pre.abs()).max((r_pre - l_pre).abs());
            let error = peak - self.peak;
            self.peak += if error > 0.0 { 0.05 } else { 0.000_02 } * error;
            let gain = if self.peak <= 1.0 { 1.0 } else { 1.0 / self.peak };
            *l = soft_limit(l_pre * gain * 0.8);
            *r = soft_limit(r_pre * gain * 0.8);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ChordChooser {
    chord: usize,
}

impl ChordChooser {
    fn choose(&mut self, control: f32) -> usize {
        let last = math::from_usize(CHORDS - 1);
        let chord = control.clamp(0.0, 1.0) * last;
        let hysteresis = if chord - math::from_usize(self.chord) > 0.0 { -0.1 } else { 0.1 };
        self.chord = math::to_usize(chord + hysteresis + 0.5).min(CHORDS - 1);
        self.chord
    }
}

#[derive(Debug)]
pub(crate) struct Part {
    configured: Option<Model>,
    modal: Modal,
    strings: Box<[String]>,
    excitation_filter: Svf,
    dc_blocker: DcBlocker,
    limiter: Limiter,
    chords: ChordChooser,
    random: Random,
}

impl Part {
    pub(crate) fn new() -> Self {
        let strings: Vec<String> = (0..STRINGS).map(|_| String::new()).collect();
        let mut part = Self {
            configured: None,
            modal: Modal::new(),
            strings: strings.into_boxed_slice(),
            excitation_filter: Svf::default(),
            dc_blocker: DcBlocker::default(),
            limiter: Limiter::RESTING,
            chords: ChordChooser { chord: 0 },
            random: Random::default(),
        };
        part.init();
        part
    }

    pub(crate) fn init(&mut self) {
        self.configured = None;
        self.excitation_filter.init();
        self.dc_blocker.init(1.0 - INPUT_DC_BLOCKER_HZ / SAMPLE_RATE);
        self.limiter = Limiter::RESTING;
        self.chords = ChordChooser { chord: 0 };
        self.random = Random::default();
        self.modal.init();
        for string in &mut self.strings {
            string.init(false);
        }
    }

    fn configure(&mut self, model: Model) {
        if self.configured == Some(model) {
            return;
        }
        match model {
            Model::Modal => self.modal.init(),
            Model::Strings | Model::String => {
                for string in &mut self.strings {
                    string.init(model == Model::String);
                }
            }
        }
        self.configured = Some(model);
    }

    pub(crate) fn process(
        &mut self,
        performance: &Performance,
        trim: f32,
        input: &mut [f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        self.configure(performance.model);
        let chord = self.chords.choose(performance.chord_control);
        let cutoff = performance.patch.brightness * (2.0 - performance.patch.brightness);
        let filter_cutoff = (0.4 * semitones_to_ratio((cutoff - 1.0) * 108.0)).min(0.499);
        self.excitation_filter.set_f_q(filter_cutoff, EXCITATION_Q, FrequencyApproximation::Dirty);
        out.fill(0.0);
        aux.fill(0.0);
        match performance.model {
            Model::Modal => self.render_modal(performance, input, out, aux),
            Model::Strings | Model::String => {
                self.render_strings(performance, chord, input, out, aux);
            }
        }
        self.limiter.process(out, aux, performance.model.gain() * trim);
    }

    fn render_modal(
        &mut self,
        performance: &Performance,
        input: &mut [f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        low_pass(&mut self.excitation_filter, input);
        let patch = Patch {
            brightness: performance.patch.brightness * performance.patch.brightness,
            ..performance.patch
        };
        self.modal.process(performance.frequency(), &patch, input, out, aux);
    }

    fn render_strings(
        &mut self,
        performance: &Performance,
        chord: usize,
        input: &mut [f32],
        out: &mut [f32],
        aux: &mut [f32],
    ) {
        let strings = performance.model.strings();
        let gain = 1.0 / math::sqrt(math::from_usize(strings) * 2.0);
        for x in input.iter_mut() {
            *x *= gain;
        }
        low_pass(&mut self.excitation_filter, input);
        self.dc_blocker.process(input);
        let chord = match performance.model {
            Model::Strings => CHORD_TABLE.get(chord).copied(),
            Model::Modal | Model::String => None,
        };
        let dispersion = performance.dispersion();
        for (index, string) in self.strings.iter_mut().take(strings).enumerate() {
            let interval = chord.and_then(|chord| chord.get(index).copied()).unwrap_or(0.0);
            let strike = Strike {
                frequency: note_frequency(performance.note + interval),
                dispersion,
                brightness: performance.patch.brightness,
                damping: performance.string_damping(index),
                position: performance.patch.position,
            };
            string.process(&strike, &mut self.random, input, out, aux);
        }
    }
}

fn low_pass(filter: &mut Svf, block: &mut [f32]) {
    for x in block {
        *x = filter.process(*x, FilterMode::LowPass);
    }
}
