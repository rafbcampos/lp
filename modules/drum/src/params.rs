use lp_module::{
    Curve, Descriptor, Flags, Kind, Migration, Page, Param, ParamId, Range, StoredValues, Unit,
    Visual,
};

const fn percent(id: u16, name: &'static str, help: &'static str) -> Param {
    Param {
        id: ParamId(id),
        name,
        unit: Unit::Percent,
        range: Range { min: 0.0, max: 100.0 },
        curve: Curve::Linear,
        default: 0.0,
        steps: None,
        labels: &[],
        page: 0,
        main: false,
        visual: Visual::Level,
        help,
    }
}

const MODELS: [Model; 8] = [
    Model::AnalogKick,
    Model::SynthKick,
    Model::AnalogSnare,
    Model::SynthSnare,
    Model::ClosedHat,
    Model::OpenHat,
    Model::Clap,
    Model::Percussion,
];

const MODEL: Param = Param {
    unit: Unit::None,
    range: Range { min: 0.0, max: 7.0 },
    steps: Some(8),
    labels: &[
        "Analog kick",
        "Synth kick",
        "Analog snare",
        "Synth snare",
        "Closed hat",
        "Open hat",
        "Clap",
        "Percussion",
    ],
    visual: Visual::Waveform,
    ..percent(0, "Model", "model")
};

const TUNE: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: -36.0, max: 36.0 },
    default: 0.5,
    main: true,
    visual: Visual::Waveform,
    ..percent(1, "Tune", "tune")
};

const PITCH_DROP: Param = Param {
    unit: Unit::Semitones,
    range: Range { min: 0.0, max: 24.0 },
    visual: Visual::Envelope,
    ..percent(5, "Pitch drop", "pitch_drop")
};

const MODEL_ID: ParamId = MODEL.id;
const TUNE_ID: ParamId = TUNE.id;
const TONE_ID: ParamId = ParamId(3);
const SNAP_ID: ParamId = ParamId(4);
const GRIT_ID: ParamId = ParamId(6);

pub(crate) static DESCRIPTOR: Descriptor = Descriptor {
    id: "lp.drum",
    name: "Drum",
    kind: Kind::Source,
    version: 3,
    migrations: &[
        Migration { from: 1, apply: from_first_version },
        Migration { from: 2, apply: from_second_version },
    ],
    teaches: "drum synthesis",
    flags: Flags::SELF_ENVELOPED.with(Flags::ONE_SHOT),
    gain: 0.22,
    cost: lp_module::Cost::Heavy,
    pages: &[Page { name: "Hit" }],
    params: &[
        MODEL,
        TUNE,
        Param {
            default: 0.5,
            main: true,
            visual: Visual::Envelope,
            ..percent(2, "Decay", "decay")
        },
        Param { default: 0.5, main: true, visual: Visual::Response, ..percent(3, "Tone", "tone") },
        Param { default: 0.5, main: true, visual: Visual::Envelope, ..percent(4, "Snap", "snap") },
        PITCH_DROP,
        Param { visual: Visual::Waveform, ..percent(GRIT_ID.0, "Grit", "grit") },
        Param { visual: Visual::Waveform, ..percent(7, "Drive", "drive") },
    ],
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FirstVersionModel {
    Kick,
    Snare,
    ClosedHat,
    OpenHat,
    Clap,
    Percussion,
}

const FIRST_VERSION_LAST_MODEL: f32 = 5.0;
const FIRST_VERSION_MODELS: [FirstVersionModel; 6] = [
    FirstVersionModel::Kick,
    FirstVersionModel::Snare,
    FirstVersionModel::ClosedHat,
    FirstVersionModel::OpenHat,
    FirstVersionModel::Clap,
    FirstVersionModel::Percussion,
];
const FIRST_VERSION_MOSTLY_NOISE: f32 = 0.5;
const FIRST_VERSION_ONE_PARTIAL: f32 = 0.25;
const FIRST_VERSION_PERCUSSION_OVER_KICK_SEMITONES: f32 = 24.0;

fn first_version_model(value: f32) -> FirstVersionModel {
    let mut position = 0;
    while position + 1 < FIRST_VERSION_MODELS.len()
        && value.clamp(0.0, 1.0) * FIRST_VERSION_LAST_MODEL
            >= lp_dsp::math::from_usize(position) + 0.5
    {
        position += 1;
    }
    FIRST_VERSION_MODELS.get(position).copied().unwrap_or(FirstVersionModel::Kick)
}

fn model_value(model: Model) -> f32 {
    let position = MODELS.iter().position(|known| *known == model).unwrap_or(0);
    lp_dsp::math::from_usize(position) / MODEL.range.max
}

fn tune_value_raised_by(value: f32, semitones: f32) -> Option<f32> {
    let raised = value + semitones / (TUNE.range.max - TUNE.range.min);
    (raised <= 1.0).then_some(raised)
}

fn from_first_version(values: &mut dyn StoredValues) {
    let model = values.get(MODEL_ID).map_or(FirstVersionModel::Kick, first_version_model);
    let noise = values.get(GRIT_ID).unwrap_or(0.0);
    let tone = values.get(TONE_ID).unwrap_or(0.5);
    let raised_to_a_kick = tune_value_raised_by(
        values.get(TUNE_ID).unwrap_or(TUNE.default),
        FIRST_VERSION_PERCUSSION_OVER_KICK_SEMITONES,
    );
    let now = match model {
        FirstVersionModel::Kick => Model::AnalogKick,
        FirstVersionModel::Snare => Model::AnalogSnare,
        FirstVersionModel::ClosedHat => Model::ClosedHat,
        FirstVersionModel::OpenHat => Model::OpenHat,
        FirstVersionModel::Clap => Model::Clap,
        FirstVersionModel::Percussion if noise >= FIRST_VERSION_MOSTLY_NOISE => {
            values.set(SNAP_ID, noise);
            values.remove(GRIT_ID);
            values.remove(TONE_ID);
            Model::SynthSnare
        }
        FirstVersionModel::Percussion => match raised_to_a_kick {
            Some(raised) if tone < FIRST_VERSION_ONE_PARTIAL => {
                values.set(TUNE_ID, raised);
                Model::AnalogKick
            }
            _ => Model::Percussion,
        },
    };
    values.set(MODEL_ID, model_value(now));
}

const SECOND_VERSION_MODELS_WITHOUT_NOISE: [Model; 4] =
    [Model::AnalogKick, Model::AnalogSnare, Model::SynthSnare, Model::Percussion];

fn from_second_version(values: &mut dyn StoredValues) {
    let Some(model) =
        values.get(MODEL_ID).and_then(|value| MODELS.get(usize::from(MODEL.position(value))))
    else {
        return;
    };
    if SECOND_VERSION_MODELS_WITHOUT_NOISE.contains(model) && values.get(GRIT_ID).is_some() {
        values.set(GRIT_ID, 0.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    AnalogKick,
    SynthKick,
    AnalogSnare,
    SynthSnare,
    ClosedHat,
    OpenHat,
    Clap,
    Percussion,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    pub(crate) model: Model,
    pub(crate) tune_semitones: f32,
    pub(crate) decay: f32,
    pub(crate) tone: f32,
    pub(crate) snap: f32,
    pub(crate) pitch_drop_semitones: f32,
    pub(crate) grit: f32,
    pub(crate) drive: f32,
}

impl Settings {
    pub(crate) fn read(values: &[f32]) -> Option<Self> {
        let &[model, tuning, decay, tone, snap, pitch_drop, grit, drive] = values else {
            return None;
        };
        Some(Self {
            model: MODELS.get(usize::from(MODEL.position(model))).copied()?,
            tune_semitones: TUNE.linear_value(tuning),
            decay: decay.clamp(0.0, 1.0),
            tone: tone.clamp(0.0, 1.0),
            snap: snap.clamp(0.0, 1.0),
            pitch_drop_semitones: PITCH_DROP.linear_value(pitch_drop),
            grit: grit.clamp(0.0, 1.0),
            drive: drive.clamp(0.0, 1.0),
        })
    }
}
