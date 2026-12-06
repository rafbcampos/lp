use lp_dsp::math;
use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

pub(crate) const PARAMS: usize = 15;
pub(crate) const MAX_COPIES: usize = 5;
pub(crate) const SUPERSAW_SAWS: usize = 7;
const PAN_OF_A_LONE_COPY: f32 = 0.7;

const TUNE_STEPS: u16 = 49;
const SYNC_REACH_SEMITONES: f32 = 48.0;
const SECOND_SHAPE_REACH: f32 = 0.85;

const SAW_SHAPE: f32 = 1.0 / 3.0;
const SQUARE_SHAPE: f32 = 0.66;
const PULSE_WIDTH_PER_SHAPE: f32 = 1.46;
const SECOND_SAW: f32 = 0.5;
const SECOND_HOLLOW: f32 = 0.3;

const SUPERSAW_OFFSETS: [f32; SUPERSAW_SAWS] =
    [-0.110_023_13, -0.062_884_39, -0.019_523_56, 0.0, 0.019_912_21, 0.062_165_38, 0.107_452_42];
const SUPERSAW_PANS: [f32; SUPERSAW_SAWS] = [-1.0, 0.66, -0.33, 0.0, 0.33, -0.66, 1.0];
const SUPERSAW_LEVEL: f32 = 0.62;

const SHAPE: ParamId = ParamId(0);
const SECOND_SHAPE: ParamId = ParamId(1);
const RETIRED_PULSE_WIDTH: ParamId = ParamId(2);

const fn percent(id: u16, name: &'static str, help: &'static str, page: u8) -> Param {
    Param {
        id: ParamId(id),
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default: 0.0,
        steps: None,
        labels: &[],
        page,
        main: false,
        visual: Visual::Level,
        help,
    }
}

const TUNE_B: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: -24.0, max: 24.0 },
    default: 0.5,
    steps: Some(TUNE_STEPS),
    visual: Visual::Waveform,
    ..percent(3, "Second pitch", "tune_b", 0)
};

const DETUNE: Param = Param {
    default: 0.25,
    main: true,
    visual: Visual::Modulation,
    ..percent(4, "Detune", "detune", 0)
};

const TWO_OSCILLATOR_DETUNE_SEMITONES: f32 = 0.5;

const SUB_OCTAVE: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    steps: Some(2),
    labels: &["One octave down", "Two octaves down"],
    ..percent(8, "Sub depth", "sub_octave", 1)
};

const UNISON: Param = Param {
    unit: Unit::None,
    range: Range { min: 1.0, max: 5.0 },
    default: 0.0,
    steps: Some(5),
    labels: &["One", "Two", "Three", "Four", "Five"],
    visual: Visual::Modulation,
    ..percent(10, "Copies", "unison", 2)
};

const THICKNESS: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: 0.0, max: 0.5 },
    default: 0.3,
    visual: Visual::Modulation,
    ..percent(11, "Thickness", "thickness", 2)
};

const MODE: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 1.0 },
    steps: Some(2),
    labels: &["Two oscillators", "Supersaw"],
    visual: Visual::Waveform,
    ..percent(15, "Oscillators", "oscillators", 0)
};

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.va",
    name: "Subtractive",
    kind: Kind::Source,
    version: 2,
    migrations: &[Migration { from: 1, apply: from_first_version }],
    teaches: "subtractive synthesis",
    flags: Flags::NONE,
    gain: 0.135,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Oscillators" }, Page { name: "Mixer" }, Page { name: "Width" }],
    params: &[
        Param {
            default: SAW_SHAPE,
            main: true,
            visual: Visual::Waveform,
            ..percent(0, "Shape", "shape", 0)
        },
        Param {
            default: SECOND_SAW,
            visual: Visual::Waveform,
            ..percent(1, "Second shape", "shape_b", 0)
        },
        TUNE_B,
        DETUNE,
        Param { default: 0.5, main: true, ..percent(5, "Mix", "balance", 1) },
        Param { main: true, ..percent(6, "Sub", "sub", 1) },
        Param { visual: Visual::Waveform, ..percent(7, "Sub tone", "sub_tone", 1) },
        SUB_OCTAVE,
        percent(9, "Noise", "noise", 1),
        UNISON,
        THICKNESS,
        Param { default: 0.4, visual: Visual::Modulation, ..percent(12, "Width", "spread", 2) },
        Param { default: 0.15, visual: Visual::Modulation, ..percent(13, "Drift", "drift", 2) },
        Param { visual: Visual::Waveform, ..percent(14, "Sync", "sync", 0) },
        MODE,
    ],
};

const FIRST_VERSION_PULSE_WIDTH_DEFAULT: f32 = 1.0;
const FIRST_VERSION_NARROWEST_DUTY: f32 = 0.05;
const FIRST_VERSION_WIDEST_DUTY: f32 = 0.5;

fn from_first_version(values: &mut dyn StoredValues) {
    let width = values.get(RETIRED_PULSE_WIDTH).unwrap_or(FIRST_VERSION_PULSE_WIDTH_DEFAULT);
    values.remove(RETIRED_PULSE_WIDTH);
    if let Some(saw_to_pulse) = values.get(SHAPE) {
        let duty = math::lerp(
            FIRST_VERSION_NARROWEST_DUTY,
            FIRST_VERSION_WIDEST_DUTY,
            width.clamp(0.0, 1.0),
        );
        let pulse = SQUARE_SHAPE + (FIRST_VERSION_WIDEST_DUTY - duty) / PULSE_WIDTH_PER_SHAPE;
        values.set(SHAPE, math::lerp(SAW_SHAPE, pulse, saw_to_pulse.clamp(0.0, 1.0)));
    }
    if let Some(second) = values.get(SECOND_SHAPE) {
        values.set(SECOND_SHAPE, SECOND_SAW + SECOND_HOLLOW * second.clamp(0.0, 1.0));
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pan {
    pub(crate) left: f32,
    pub(crate) right: f32,
}

impl Pan {
    fn at(position: f32, gain: f32) -> Self {
        Self {
            left: gain * math::sqrt((1.0 - position).max(0.0)),
            right: gain * math::sqrt((1.0 + position).max(0.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Member {
    pub(crate) pitch_ratio: f32,
    pub(crate) pan: Pan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VariableShape {
    pub(crate) waveshape: f32,
    pub(crate) pulse_width: f32,
}

const WIDEST_FREQUENCY: f32 = 0.25;
const NOTCH_DEPTH: f32 = 0.2;

fn pulse_width_at(pulse_width: f32, frequency: f32) -> f32 {
    if frequency >= WIDEST_FREQUENCY {
        0.5
    } else {
        pulse_width.clamp(frequency * 2.0, 1.0 - 2.0 * frequency)
    }
}

impl VariableShape {
    pub(crate) fn offset(self, frequency: f32) -> f32 {
        let square = (self.waveshape - 0.5).max(0.0) * 2.0;
        (1.0 - 2.0 * pulse_width_at(self.pulse_width, frequency)) * square
    }

    fn of(shape: f32) -> Self {
        Self {
            waveshape: (1.5 * shape).clamp(0.0, 1.0),
            pulse_width: (0.5 + (shape - SQUARE_SHAPE) * PULSE_WIDTH_PER_SHAPE).clamp(0.5, 0.995),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VariableSaw {
    pub(crate) pulse_width: f32,
    pub(crate) waveshape: f32,
}

impl VariableSaw {
    pub(crate) fn offset(self, frequency: f32) -> f32 {
        let width = pulse_width_at(self.pulse_width, frequency);
        let notch = width * width / 2.0 + (1.0 + NOTCH_DEPTH) * (1.0 - width);
        let mean = (1.0 - self.waveshape) * notch + self.waveshape * 0.5;
        (2.0 * mean - 1.0) / (1.0 + NOTCH_DEPTH)
    }

    fn of(knob: f32) -> Self {
        let morph = knob.clamp(0.0, 1.0) * SECOND_SHAPE_REACH;
        let width = if morph < 0.5 { morph + 0.5 } else { 1.0 - (morph - 0.5) * 2.0 };
        Self {
            pulse_width: (width * 1.1).clamp(0.005, 1.0),
            waveshape: (10.0 - 21.0 * morph).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TwoOscillators {
    pub(crate) first: [Member; MAX_COPIES],
    pub(crate) second: [Member; MAX_COPIES],
    pub(crate) copies: usize,
    pub(crate) second_shape: VariableSaw,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Supersaw {
    pub(crate) saws: [Member; SUPERSAW_SAWS],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Oscillators {
    Two(TwoOscillators),
    Super(Supersaw),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) oscillators: Oscillators,
    pub(crate) shape: VariableShape,
    pub(crate) sync_ratio: f32,
    pub(crate) sub: f32,
    pub(crate) sub_tone: f32,
    pub(crate) sub_ratio: f32,
    pub(crate) noise: f32,
    pub(crate) width: f32,
    pub(crate) drift: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32; PARAMS]) -> Self {
        let &[
            shape,
            second_shape,
            tune_b,
            detune,
            mix,
            sub,
            sub_tone,
            sub_octave,
            noise,
            unison,
            thickness,
            width,
            drift,
            sync,
            mode,
        ] = values;
        let oscillators = if MODE.position(mode) == 0 {
            Oscillators::Two(two_oscillators(
                TUNE_B.range.min + f32::from(TUNE_B.position(tune_b)),
                detune * TWO_OSCILLATOR_DETUNE_SEMITONES / 2.0,
                mix,
                &Crowd {
                    copies: usize::from(UNISON.position(unison)) + 1,
                    thickness: THICKNESS.linear_value(thickness),
                    width,
                },
                second_shape,
            ))
        } else {
            Oscillators::Super(supersaw(detune, mix, width))
        };
        let sync = sync.clamp(0.0, 1.0);
        Self {
            oscillators,
            shape: VariableShape::of(shape),
            sync_ratio: math::exp2(SYNC_REACH_SEMITONES * sync * sync / 12.0),
            sub,
            sub_tone,
            sub_ratio: if SUB_OCTAVE.position(sub_octave) == 0 { 0.5 } else { 0.25 },
            noise,
            width,
            drift,
        }
    }
}

fn two_oscillators(
    second_semitones: f32,
    half_detune: f32,
    mix: f32,
    crowd: &Crowd,
    second_shape: f32,
) -> TwoOscillators {
    TwoOscillators {
        first: crowd.copies_of(-half_detune, -1.0, 1.0 - mix),
        second: crowd.copies_of(second_semitones + half_detune, 1.0, mix),
        copies: crowd.copies,
        second_shape: VariableSaw::of(second_shape),
    }
}

pub(crate) fn supersaw_detune(knob: f32) -> f32 {
    const COEFFICIENTS: [f32; 12] = [
        10_028.731,
        -50_818.867,
        111_363.48,
        -138_150.67,
        106_649.67,
        -53_046.965,
        17_019.951,
        -3_425.083_7,
        404.270_4,
        -24.187_883,
        0.671_741_8,
        0.003_011_559_6,
    ];
    let x = f64::from(knob.clamp(0.0, 1.0));
    let y = COEFFICIENTS.iter().fold(0.0, |sum, coefficient| sum * x + f64::from(*coefficient));
    #[expect(clippy::cast_possible_truncation, reason = "a detune share between 0 and 1")]
    let y = y.clamp(0.0, 1.0) as f32;
    y
}

pub(crate) fn supersaw_levels(mix: f32) -> (f32, f32) {
    let x = mix.clamp(0.0, 1.0);
    (-0.553_66 * x + 0.997_85, -0.737_64 * x * x + 1.284_1 * x + 0.044_372)
}

fn supersaw(detune: f32, mix: f32, width: f32) -> Supersaw {
    let spread = supersaw_detune(detune);
    let (centre, side) = supersaw_levels(mix);
    let mut saws = [Member::default(); SUPERSAW_SAWS];
    for ((saw, offset), pan) in saws.iter_mut().zip(SUPERSAW_OFFSETS).zip(SUPERSAW_PANS) {
        let level = if offset == 0.0 { centre } else { side } * SUPERSAW_LEVEL;
        *saw = Member { pitch_ratio: 1.0 + offset * spread, pan: Pan::at(pan * width, level) };
    }
    Supersaw { saws }
}

struct Crowd {
    copies: usize,
    thickness: f32,
    width: f32,
}

impl Crowd {
    fn copies_of(&self, semitones: f32, pan_sign: f32, power: f32) -> [Member; MAX_COPIES] {
        let count = math::from_usize(self.copies);
        let last = (count - 1.0).max(1.0);
        let lone_pan = PAN_OF_A_LONE_COPY / count;
        let gain = math::sqrt(power.max(0.0) / count);
        let mut copies = [Member::default(); MAX_COPIES];
        for (index, copy) in copies.iter_mut().enumerate().take(self.copies) {
            let offset =
                if self.copies > 1 { 2.0 * math::from_usize(index) / last - 1.0 } else { 0.0 };
            let pan = pan_sign * (lone_pan + offset * (1.0 - lone_pan)) * self.width;
            *copy = Member {
                pitch_ratio: math::exp2((semitones + offset * self.thickness) / 12.0),
                pan: Pan::at(pan, gain),
            };
        }
        copies
    }
}
