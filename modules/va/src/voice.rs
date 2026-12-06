// The oscillators are the variable-shape and variable-saw oscillators of
// mi-plaits-dsp (MIT, Oliver Rockstedt), a port of Plaits by Emilie Gillet
// (MIT), wired after its virtual analog engine. The supersaw follows Adam
// Szabo, "How to Emulate the Super Saw" (KTH, 2010). See PROVENANCE.md.

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::oversample::Halfband;
use lp_dsp::pitch;
use lp_dsp::ramp::Ramp;
use lp_dsp::svf::Svf;
use lp_module::{MAX_SUB_BLOCK, Stereo};
use mi_plaits_dsp::oscillator::variable_saw_oscillator::VariableSawOscillator;
use mi_plaits_dsp::oscillator::variable_shape_oscillator::VariableShapeOscillator;
use mi_plaits_dsp::utils::parameter_interpolator::ParameterInterpolator;

use crate::params::{
    MAX_COPIES, Member, Oscillators, PARAMS, SUPERSAW_SAWS, Settings, Supersaw, TwoOscillators,
};

const DRIFT_SEMITONES: f32 = 0.2;
const SECOND_DRIFT_SEMITONES: f32 = 0.08;
const DRIFT_SMOOTHING: f32 = 0.0015;
const DRIFT_BLOCKS_PER_TARGET: u16 = 900;
const SEMITONES_TO_LN: f32 = core::f32::consts::LN_2 / 12.0;
const HIGHEST_NOTE: f32 = 150.0;
const NOISE_LEVEL: f32 = 0.6;
const PRE_ROLL_STEPS: u8 = 4;
const COUPLING_POLE: f32 = 0.9995;
const SQUARE: f32 = 1.0;
const HALF: f32 = 0.5;
const NOISE_SALT: u32 = 11;
const SECOND_OSCILLATOR_PHASE: f32 = 0.31;
const SECOND_DRIFT_ROTATION: u32 = 23;
const SECOND_DRIFT_SALT: u32 = 0x5bd1_e995;

const OVERSAMPLING: usize = 2;
const OVERSAMPLING_F: f32 = 2.0;
const FAST: usize = MAX_SUB_BLOCK * OVERSAMPLING;
const HALFBAND_SECTIONS: usize = 8;
const HALFBAND_TRANSITION: f32 = 0.5 - 20_000.0 / 48_000.0;

type Buffer = [f32; MAX_SUB_BLOCK];
type Fast = [f32; FAST];
pub(crate) type Downsampler = Halfband<HALFBAND_SECTIONS>;

pub(crate) fn downsampler() -> Downsampler {
    Halfband::new(HALFBAND_TRANSITION)
}

#[derive(Debug, Clone, Default)]
pub struct Voice {
    started: bool,
    fresh: bool,
    pitch: f32,
    frequency: f32,
    first: [VariableShapeOscillator; MAX_COPIES],
    second: [VariableSawOscillator; MAX_COPIES],
    first_phases: [f32; MAX_COPIES],
    second_phases: [f32; MAX_COPIES],
    saws: [VariableShapeOscillator; SUPERSAW_SAWS],
    saw_phases: [f32; SUPERSAW_SAWS],
    high_pass: [Svf; 2],
    downsamplers: Option<[Downsampler; 2]>,
    coupling: [Coupling; 2],
    sub: VariableShapeOscillator,
    sub_phase: f32,
    sub_frequency: f32,
    noise: Noise,
    drift: Drift,
    second_drift: Drift,
    reading: Option<Reading>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Coupling {
    previous_in: f32,
    previous_out: f32,
}

impl Coupling {
    fn pass(&mut self, x: f32) -> f32 {
        let y = x - self.previous_in + COUPLING_POLE * self.previous_out;
        self.previous_in = x;
        self.previous_out = math::flush(y);
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Drift {
    noise: Noise,
    value: f32,
    target: f32,
    blocks_left: u16,
}

impl Drift {
    fn seeded(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        let value = noise.bipolar();
        Self { noise, value, target: value, blocks_left: 0 }
    }

    fn advance(&mut self) -> f32 {
        if self.blocks_left == 0 {
            self.target = self.noise.bipolar();
            self.blocks_left = DRIFT_BLOCKS_PER_TARGET;
        }
        self.blocks_left -= 1;
        self.value += (self.target - self.value) * DRIFT_SMOOTHING;
        self.value
    }
}

#[derive(Debug, Clone, Copy)]
struct Reading {
    values: [f32; PARAMS],
    settings: Settings,
}

struct Frequencies {
    first: f32,
    second: f32,
}

impl Voice {
    pub(crate) fn is_started(&self) -> bool {
        self.started
    }

    pub(crate) fn start(&mut self, note_pitch: f32, seed: u32, downsampler: &Downsampler) {
        self.downsamplers = Some([*downsampler; 2]);
        let mut phases = Noise::new(seed);
        for oscillator in self.first.iter_mut().chain(self.saws.iter_mut()) {
            oscillator.init();
        }
        for oscillator in &mut self.second {
            oscillator.init();
        }
        for phase in
            self.first_phases.iter_mut().chain(&mut self.saw_phases).chain(&mut self.second_phases)
        {
            *phase = phases.unit();
        }
        let [first_lead, ..] = &mut self.first_phases;
        let [second_lead, ..] = &mut self.second_phases;
        *first_lead = 0.0;
        *second_lead = SECOND_OSCILLATOR_PHASE;
        self.sub.init();
        self.sub_phase = 0.0;
        self.high_pass.iter_mut().for_each(Svf::reset);
        self.coupling = [Coupling::default(); 2];
        self.noise = Noise::new(seed.rotate_left(NOISE_SALT));
        self.drift = Drift::seeded(!seed);
        self.second_drift =
            Drift::seeded(seed.rotate_left(SECOND_DRIFT_ROTATION) ^ SECOND_DRIFT_SALT);
        self.started = true;
        self.fresh = true;
        self.move_to(note_pitch);
    }

    pub(crate) fn move_to(&mut self, note_pitch: f32) {
        self.pitch = note_pitch.min(HIGHEST_NOTE);
        self.frequency = pitch::note_to_hz(self.pitch);
    }

    pub(crate) fn read(&mut self, values: &[f32]) -> Option<Settings> {
        if let Some(reading) = &self.reading
            && math::identical(&reading.values, values)
        {
            return Some(reading.settings);
        }
        let values = <[f32; PARAMS]>::try_from(values).ok()?;
        let settings = Settings::read(&values);
        self.reading = Some(Reading { values, settings });
        Some(settings)
    }

    pub(crate) fn render(
        &mut self,
        sample_rate: f32,
        start: &Settings,
        end: &Settings,
        out: &mut Stereo,
    ) {
        let first_drift = self.drift.advance() * end.drift * DRIFT_SEMITONES;
        let second_drift = self.second_drift.advance() * end.drift * SECOND_DRIFT_SEMITONES;
        let note = self.frequency / sample_rate * small_semitone_ratio(first_drift);
        let fast_note = note / OVERSAMPLING_F;
        let frequencies = Frequencies {
            first: fast_note,
            second: fast_note * small_semitone_ratio(second_drift),
        };
        if self.fresh {
            self.prime(&frequencies, note, end);
            self.fresh = false;
        }
        let frames = out.l.len();
        let (mut fast_left, mut fast_right): (Fast, Fast) = ([0.0; FAST], [0.0; FAST]);
        let mut fast = Stereo {
            l: fast_left.get_mut(..frames * OVERSAMPLING).unwrap_or(&mut []),
            r: fast_right.get_mut(..frames * OVERSAMPLING).unwrap_or(&mut []),
        };
        let supersaw = match (&start.oscillators, &end.oscillators) {
            (Oscillators::Two(from), Oscillators::Two(to)) => {
                self.add_two(&frequencies, (from, to), end, &mut fast);
                false
            }
            (_, Oscillators::Two(to)) => {
                self.add_two(&frequencies, (to, to), end, &mut fast);
                false
            }
            (Oscillators::Super(from), Oscillators::Super(to)) => {
                self.add_supersaw(fast_note, (from, to), end, &mut fast);
                true
            }
            (_, Oscillators::Super(to)) => {
                self.add_supersaw(fast_note, (to, to), end, &mut fast);
                true
            }
        };
        let (mut left, mut right): (Buffer, Buffer) = ([0.0; MAX_SUB_BLOCK], [0.0; MAX_SUB_BLOCK]);
        let left = left.get_mut(..frames).unwrap_or(&mut []);
        let right = right.get_mut(..frames).unwrap_or(&mut []);
        let Some([down_left, down_right]) = &mut self.downsamplers else { return };
        let slow = left.iter_mut().zip(right.iter_mut());
        let pairs = fast.l.as_chunks::<OVERSAMPLING>().0.iter().zip(fast.r.as_chunks().0);
        for ((slow_left, slow_right), (pair_left, pair_right)) in slow.zip(pairs) {
            *slow_left = down_left.down(*pair_left);
            *slow_right = down_right.down(*pair_right);
        }
        if supersaw {
            let [high_left, high_right] = &mut self.high_pass;
            high_left.set(note * sample_rate, 0.0, sample_rate);
            high_right.copy_coefficients(high_left);
            high_left.high_pass_stereo(high_right, left, right);
        }
        let [couple_left, couple_right] = &mut self.coupling;
        let outs = out.l.iter_mut().zip(out.r.iter_mut());
        for ((out_left, out_right), (x_left, x_right)) in outs.zip(left.iter().zip(right.iter())) {
            *out_left += couple_left.pass(*x_left);
            *out_right += couple_right.pass(*x_right);
        }
        self.add_sub(note * end.sub_ratio, start, end, out);
        self.add_noise(start, end, out);
    }

    fn prime(&mut self, frequencies: &Frequencies, note: f32, settings: &Settings) {
        let mut scrap = [0.0];
        let shape = settings.shape;
        let first = frequencies.first;
        let shapes = self.first.iter_mut().zip(self.first_phases);
        for (oscillator, phase) in shapes.chain(self.saws.iter_mut().zip(self.saw_phases)) {
            let step = phase / f32::from(PRE_ROLL_STEPS);
            for _ in 0..PRE_ROLL_STEPS {
                oscillator.render(step, step, HALF, shape.waveshape, 0.0, &mut scrap, true, false);
            }
            let slave = first * settings.sync_ratio;
            oscillator.render(
                first,
                slave,
                shape.pulse_width,
                shape.waveshape,
                0.0,
                &mut scrap,
                true,
                false,
            );
        }
        for (oscillator, phase) in self.second.iter_mut().zip(self.second_phases) {
            let step = phase / f32::from(PRE_ROLL_STEPS);
            for _ in 0..PRE_ROLL_STEPS {
                oscillator.render(step, HALF, 0.0, &mut scrap);
            }
            oscillator.render(frequencies.second, HALF, 0.0, &mut scrap);
        }
        let sub = note * settings.sub_ratio;
        self.sub.render(sub, sub, HALF, SQUARE, 0.0, &mut scrap, false, false);
        self.sub_frequency = sub;
        self.sub_phase = sub;
    }

    fn add_two(
        &mut self,
        frequencies: &Frequencies,
        (from, to): (&TwoOscillators, &TwoOscillators),
        end: &Settings,
        out: &mut Stereo,
    ) {
        let mut wave: Fast = [0.0; FAST];
        let wave = wave.get_mut(..out.l.len()).unwrap_or(&mut []);
        let shape = end.shape;
        let members = from.first.iter().zip(&to.first).take(to.copies);
        for (oscillator, (was, now)) in self.first.iter_mut().zip(members) {
            if is_silent(was, now) {
                continue;
            }
            let master = frequencies.first * now.pitch_ratio;
            let slave = master * end.sync_ratio;
            oscillator.render(
                master,
                slave,
                shape.pulse_width,
                shape.waveshape,
                0.0,
                wave,
                true,
                false,
            );
            remove_offset(wave, shape.offset(slave));
            add_panned(wave, was, now, out);
        }
        let second = to.second_shape;
        let members = from.second.iter().zip(&to.second).take(to.copies);
        for (oscillator, (was, now)) in self.second.iter_mut().zip(members) {
            if is_silent(was, now) {
                continue;
            }
            let frequency = frequencies.second * now.pitch_ratio;
            oscillator.render(frequency, second.pulse_width, second.waveshape, wave);
            remove_offset(wave, second.offset(frequency));
            add_panned(wave, was, now, out);
        }
    }

    fn add_supersaw(
        &mut self,
        note: f32,
        (from, to): (&Supersaw, &Supersaw),
        end: &Settings,
        out: &mut Stereo,
    ) {
        let mut wave: Fast = [0.0; FAST];
        let wave = wave.get_mut(..out.l.len()).unwrap_or(&mut []);
        let shape = end.shape;
        for (oscillator, (was, now)) in self.saws.iter_mut().zip(from.saws.iter().zip(&to.saws)) {
            let frequency = note * now.pitch_ratio;
            oscillator.render(
                frequency,
                frequency,
                shape.pulse_width,
                shape.waveshape,
                0.0,
                wave,
                true,
                false,
            );
            remove_offset(wave, shape.offset(frequency));
            add_panned(wave, was, now, out);
        }
    }

    fn add_sub(&mut self, frequency: f32, start: &Settings, end: &Settings, out: &mut Stereo) {
        if start.sub == 0.0 && end.sub == 0.0 {
            return;
        }
        let frames = out.l.len();
        let mut square: Buffer = [0.0; MAX_SUB_BLOCK];
        let square = square.get_mut(..frames).unwrap_or(&mut []);
        self.sub.render(frequency, frequency, HALF, SQUARE, 0.0, square, false, false);
        let mut sine_frequency =
            ParameterInterpolator::new(&mut self.sub_frequency, frequency, frames);
        let mut level = Ramp::new(start.sub, end.sub, frames);
        let mut tone = Ramp::new(start.sub_tone, end.sub_tone, frames);
        for ((l, r), square) in out.l.iter_mut().zip(out.r.iter_mut()).zip(square.iter()) {
            let sine = -math::sin(math::TAU * self.sub_phase);
            self.sub_phase += sine_frequency.next();
            if self.sub_phase >= 1.0 {
                self.sub_phase -= 1.0;
            }
            let x = math::lerp(sine, *square, tone.advance()) * level.advance();
            *l += x;
            *r += x;
        }
    }

    fn add_noise(&mut self, start: &Settings, end: &Settings, out: &mut Stereo) {
        if start.noise == 0.0 && end.noise == 0.0 {
            return;
        }
        let frames = out.l.len();
        let mut level = Ramp::new(start.noise * NOISE_LEVEL, end.noise * NOISE_LEVEL, frames);
        let mut width = Ramp::new(start.width, end.width, frames);
        for (l, r) in out.l.iter_mut().zip(out.r.iter_mut()) {
            let level = level.advance();
            let middle = self.noise.bipolar() * level;
            let side = self.noise.bipolar() * level * width.advance();
            *l += middle + side;
            *r += middle - side;
        }
    }
}

fn remove_offset(wave: &mut [f32], offset: f32) {
    for x in wave {
        *x -= offset;
    }
}

fn is_silent(was: &Member, now: &Member) -> bool {
    was.pan.left + was.pan.right + now.pan.left + now.pan.right == 0.0
}

fn add_panned(wave: &[f32], was: &Member, now: &Member, out: &mut Stereo) {
    let frames = wave.len();
    let mut left = Ramp::new(was.pan.left, now.pan.left, frames);
    let mut right = Ramp::new(was.pan.right, now.pan.right, frames);
    if let (Some(left), Some(right)) = (left.steady(), right.steady()) {
        for ((l, r), x) in out.l.iter_mut().zip(out.r.iter_mut()).zip(wave) {
            *l += x * left;
            *r += x * right;
        }
        return;
    }
    for ((l, r), x) in out.l.iter_mut().zip(out.r.iter_mut()).zip(wave) {
        *l += x * left.advance();
        *r += x * right.advance();
    }
}

fn small_semitone_ratio(semitones: f32) -> f32 {
    let x = semitones * SEMITONES_TO_LN;
    1.0 + x * (1.0 + x * (0.5 + x / 6.0))
}
