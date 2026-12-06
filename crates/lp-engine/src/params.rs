use lp_dsp::math;
use lp_module::{Curve, Descriptor, Flags, Kind, Page, Param, ParamId, Range, Unit, Visual};

#[must_use]
pub fn real_value(param: &Param, normalised: f32) -> f32 {
    let last = param.steps.map_or(0, |steps| steps.saturating_sub(1));
    let at =
        if last > 0 { f32::from(param.position(normalised)) / f32::from(last) } else { normalised };
    match param.curve {
        Curve::Linear => param.linear_value(at),
        Curve::Exponential => math::exponential(at, param.range.min, param.range.max),
    }
}

const fn param(id: u16, name: &'static str, help: &'static str) -> Param {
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

const fn built_in(
    id: &'static str,
    name: &'static str,
    teaches: &'static str,
    pages: &'static [Page],
    params: &'static [Param],
) -> Descriptor {
    Descriptor {
        id,
        name,
        kind: Kind::Effect,
        version: 1,
        migrations: &[],
        teaches,
        flags: Flags::NONE,
        gain: 1.0,
        cost: lp_module::Cost::Light,
        pages,
        params,
    }
}

pub const FILTER_MODE: ParamId = ParamId(0);
pub const CUTOFF: ParamId = ParamId(1);
pub const RESONANCE: ParamId = ParamId(2);
pub const KEY_TRACK: ParamId = ParamId(3);
pub const ATTACK: ParamId = ParamId(4);
pub const DECAY: ParamId = ParamId(5);
pub const SUSTAIN: ParamId = ParamId(6);
pub const RELEASE: ParamId = ParamId(7);
pub const VELOCITY: ParamId = ParamId(8);
pub const GLIDE: ParamId = ParamId(9);
pub const VOICE_MODE: ParamId = ParamId(10);
pub const LEVEL: ParamId = ParamId(11);
pub const DRIVE: ParamId = ParamId(12);

pub const FILTER_LADDER: u16 = 3;

pub const MAX_GLIDE: f32 = 1.0;

pub static SHELL: Descriptor = built_in(
    "lp.shell",
    "Shape",
    "filter and loudness over time",
    &[Page { name: "Filter" }, Page { name: "Envelope" }, Page { name: "Voice" }],
    &[
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 3.0 },
            steps: Some(4),
            labels: &["Low-pass", "High-pass", "Band-pass", "Ladder low-pass"],
            visual: Visual::Response,
            ..param(0, "Filter", "filter_mode")
        },
        Param {
            unit: Unit::Hertz,
            range: Range { min: 20.0, max: 20_000.0 },
            curve: Curve::Exponential,
            default: 1.0,
            main: true,
            visual: Visual::Response,
            ..param(1, "Cutoff", "cutoff")
        },
        Param { main: true, visual: Visual::Response, ..param(2, "Resonance", "resonance") },
        Param { visual: Visual::Response, ..param(3, "Key track", "key_track") },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.001, max: 5.0 },
            curve: Curve::Exponential,
            default: 0.1,
            page: 1,
            main: true,
            visual: Visual::Envelope,
            ..param(4, "Attack", "attack")
        },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.005, max: 5.0 },
            curve: Curve::Exponential,
            default: 0.6,
            page: 1,
            visual: Visual::Envelope,
            ..param(5, "Decay", "decay")
        },
        Param { default: 0.8, page: 1, visual: Visual::Envelope, ..param(6, "Sustain", "sustain") },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.005, max: 10.0 },
            curve: Curve::Exponential,
            default: 0.45,
            page: 1,
            main: true,
            visual: Visual::Envelope,
            ..param(7, "Release", "release")
        },
        Param { default: 0.7, page: 2, ..param(8, "Velocity", "velocity") },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.0, max: MAX_GLIDE },
            page: 2,
            visual: Visual::Modulation,
            ..param(9, "Glide", "glide")
        },
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 2.0 },
            steps: Some(3),
            labels: &["Poly", "Mono", "Legato"],
            page: 2,
            ..param(10, "Voices", "voice_mode")
        },
        Param {
            unit: Unit::Decibels,
            range: Range { min: -48.0, max: 12.0 },
            default: 0.8,
            page: 2,
            ..param(11, "Level", "level")
        },
        Param { visual: Visual::Waveform, ..param(12, "Drive", "drive") },
    ],
);

pub const LFO_SHAPE: ParamId = ParamId(0);
pub const LFO_RATE: ParamId = ParamId(1);
pub const LFO_SYNC: ParamId = ParamId(2);
pub const LFO_AMOUNT: ParamId = ParamId(3);

pub const LFO_PERIODS_IN_TICKS: [u32; 8] = [0, 15_360, 7_680, 3_840, 1_920, 960, 480, 240];

const fn amount(id: u16, visual: Visual) -> Param {
    Param {
        range: Range { min: -100.0, max: 100.0 },
        default: 0.5,
        main: true,
        visual,
        ..param(id, "Amount", "amount")
    }
}

pub static LFO: Descriptor = built_in(
    "lp.lfo",
    "LFO",
    "a slow wave that moves another control",
    &[Page { name: "LFO" }],
    &[
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 4.0 },
            steps: Some(5),
            labels: &["Sine", "Triangle", "Saw", "Square", "Random"],
            main: true,
            visual: Visual::Modulation,
            ..param(0, "Shape", "shape")
        },
        Param {
            unit: Unit::Hertz,
            range: Range { min: 0.05, max: 40.0 },
            curve: Curve::Exponential,
            default: 0.5,
            main: true,
            visual: Visual::Modulation,
            ..param(1, "Rate", "rate")
        },
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 7.0 },
            steps: Some(8),
            labels: &[
                "Free",
                "16 beats",
                "8 beats",
                "4 beats",
                "2 beats",
                "1 beat",
                "Half a beat",
                "Quarter of a beat",
            ],
            main: true,
            visual: Visual::Modulation,
            ..param(2, "Sync", "sync")
        },
        amount(3, Visual::Modulation),
    ],
);

pub const ENV_ATTACK: ParamId = ParamId(0);
pub const ENV_DECAY: ParamId = ParamId(1);
pub const ENV_SUSTAIN: ParamId = ParamId(2);
pub const ENV_RELEASE: ParamId = ParamId(3);
pub const ENV_AMOUNT: ParamId = ParamId(4);

pub static ENVELOPE: Descriptor = built_in(
    "lp.envelope",
    "Envelope",
    "a shape each note draws on another control",
    &[Page { name: "Envelope" }],
    &[
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.001, max: 5.0 },
            curve: Curve::Exponential,
            main: true,
            visual: Visual::Envelope,
            ..param(0, "Attack", "attack")
        },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.005, max: 5.0 },
            curve: Curve::Exponential,
            default: 0.5,
            main: true,
            visual: Visual::Envelope,
            ..param(1, "Decay", "decay")
        },
        Param { main: true, visual: Visual::Envelope, ..param(2, "Sustain", "sustain") },
        Param {
            unit: Unit::Seconds,
            range: Range { min: 0.005, max: 10.0 },
            curve: Curve::Exponential,
            default: 0.45,
            visual: Visual::Envelope,
            ..param(3, "Release", "release")
        },
        amount(4, Visual::Envelope),
    ],
);

pub const STEP_CHANCE: ParamId = ParamId(0);
pub const STEP_NUDGE: ParamId = ParamId(1);

pub static STEP: Descriptor = built_in(
    "lp.step",
    "Step",
    "when and how often one step plays",
    &[Page { name: "Step" }],
    &[
        Param {
            range: Range { min: 1.0, max: 100.0 },
            default: 1.0,
            steps: Some(100),
            main: true,
            ..param(0, "Chance", "chance")
        },
        Param {
            range: Range { min: -50.0, max: 50.0 },
            default: 0.5,
            main: true,
            visual: Visual::Modulation,
            ..param(1, "Nudge", "nudge")
        },
    ],
);

pub const COMMAND_FIRST: ParamId = ParamId(0);
pub const COMMAND_SECOND: ParamId = ParamId(1);

pub const BEND_REACH_SEMITONES: f32 = 48.0;
pub const MOST_RETRIG_HITS: u16 = 16;

pub static GLIDE_COMMAND: Descriptor = built_in(
    "lp.glide",
    "Glide",
    "sliding into a note from the one before",
    &[Page { name: "Glide" }],
    &[Param {
        unit: Unit::Seconds,
        range: Range { min: 0.0, max: MAX_GLIDE },
        default: 0.1,
        main: true,
        visual: Visual::Modulation,
        ..param(0, "Time", "time")
    }],
);

pub static BEND_COMMAND: Descriptor = built_in(
    "lp.bend",
    "Bend",
    "moving a note's pitch while it sounds",
    &[Page { name: "Bend" }],
    &[
        Param {
            unit: Unit::Semitones,
            range: Range { min: -BEND_REACH_SEMITONES, max: BEND_REACH_SEMITONES },
            default: 50.0 / 96.0,
            steps: Some(97),
            main: true,
            visual: Visual::Modulation,
            ..param(0, "Distance", "distance")
        },
        Param {
            default: 0.5,
            main: true,
            visual: Visual::Modulation,
            ..param(1, "Curve", "curve")
        },
    ],
);

pub static VIBRATO_COMMAND: Descriptor = built_in(
    "lp.vibrato",
    "Vibrato",
    "a small steady waver in pitch",
    &[Page { name: "Vibrato" }],
    &[
        Param {
            unit: Unit::Hertz,
            range: Range { min: 1.0, max: 12.0 },
            curve: Curve::Exponential,
            default: 0.6,
            main: true,
            visual: Visual::Modulation,
            ..param(0, "Rate", "rate")
        },
        Param {
            unit: Unit::Semitones,
            range: Range { min: 0.0, max: 1.0 },
            default: 0.3,
            main: true,
            visual: Visual::Modulation,
            ..param(1, "Depth", "depth")
        },
    ],
);

pub static RETRIG_COMMAND: Descriptor = built_in(
    "lp.retrig",
    "Retrigger",
    "striking one step several times",
    &[Page { name: "Retrigger" }],
    &[
        Param {
            unit: Unit::None,
            range: Range { min: 1.0, max: 16.0 },
            default: 1.0 / 15.0,
            steps: Some(MOST_RETRIG_HITS),
            main: true,
            ..param(0, "Hits", "hits")
        },
        Param {
            range: Range { min: -100.0, max: 100.0 },
            default: 0.5,
            main: true,
            ..param(1, "Ramp", "ramp")
        },
    ],
);

pub static ARP_COMMAND: Descriptor = built_in(
    "lp.arp",
    "Arp",
    "playing a chord one note at a time",
    &[Page { name: "Arp" }],
    &[
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 4.0 },
            steps: Some(5),
            labels: &["Up", "Down", "Up and down", "As played", "Random"],
            main: true,
            ..param(0, "Order", "order")
        },
        Param {
            unit: Unit::None,
            range: Range { min: 0.0, max: 4.0 },
            default: 0.5,
            steps: Some(5),
            labels: &["1/8", "1/8 triplet", "1/16", "1/16 triplet", "1/32"],
            main: true,
            ..param(1, "Rate", "rate")
        },
    ],
);

pub const MIX_LEVEL: ParamId = ParamId(0);
pub const MIX_PAN: ParamId = ParamId(1);
pub const MIX_SEND_A: ParamId = ParamId(2);
pub const MIX_SEND_B: ParamId = ParamId(3);

pub static MIX: Descriptor = built_in(
    "lp.mix",
    "Mix",
    "balance and space",
    &[Page { name: "Mix" }],
    &[
        Param {
            unit: Unit::Decibels,
            range: Range { min: -60.0, max: 6.0 },
            default: 60.0 / 66.0,
            main: true,
            ..param(0, "Level", "mix_level")
        },
        Param {
            range: Range { min: -100.0, max: 100.0 },
            default: 0.5,
            main: true,
            ..param(1, "Pan", "mix_pan")
        },
        Param { main: true, ..param(2, "Send A", "mix_send_a") },
        Param { main: true, ..param(3, "Send B", "mix_send_b") },
    ],
);

pub const EQ_BANDS: usize = 4;

pub const EQ_BAND_PARAMS: usize = 3;

const fn eq_freq(id: u16, name: &'static str, default: f32) -> Param {
    Param {
        unit: Unit::Hertz,
        range: Range { min: 20.0, max: 20_000.0 },
        curve: Curve::Exponential,
        default,
        visual: Visual::Response,
        ..param(id, name, "eq_frequency")
    }
}

const fn eq_gain(id: u16, name: &'static str) -> Param {
    Param {
        unit: Unit::Decibels,
        range: Range { min: -18.0, max: 18.0 },
        default: 0.5,
        main: true,
        visual: Visual::Response,
        ..param(id, name, "eq_gain")
    }
}

const fn eq_width(id: u16, name: &'static str) -> Param {
    Param {
        unit: Unit::None,
        range: Range { min: 0.3, max: 6.0 },
        curve: Curve::Exponential,
        default: 0.3,
        visual: Visual::Response,
        ..param(id, name, "eq_width")
    }
}

pub static EQ: Descriptor = built_in(
    "lp.eq",
    "EQ",
    "tone balance",
    &[Page { name: "EQ" }],
    &[
        eq_freq(0, "Low freq", 0.25),
        eq_gain(1, "Low"),
        eq_width(2, "Low width"),
        eq_freq(3, "Low-mid freq", 0.4),
        eq_gain(4, "Low-mid"),
        eq_width(5, "Low-mid width"),
        eq_freq(6, "High-mid freq", 0.7),
        eq_gain(7, "High-mid"),
        eq_width(8, "High-mid width"),
        eq_freq(9, "High freq", 0.87),
        eq_gain(10, "High"),
        eq_width(11, "High width"),
    ],
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_descriptors_follow_the_rules_for_modules() {
        for descriptor in [
            &SHELL,
            &MIX,
            &EQ,
            &LFO,
            &ENVELOPE,
            &STEP,
            &GLIDE_COMMAND,
            &BEND_COMMAND,
            &VIBRATO_COMMAND,
            &RETRIG_COMMAND,
            &ARP_COMMAND,
        ] {
            assert_eq!(descriptor.check(), Ok(()), "{}", descriptor.id);
        }
    }

    #[test]
    fn built_in_parameters_are_listed_in_id_order() {
        for descriptor in [
            &SHELL,
            &MIX,
            &EQ,
            &LFO,
            &ENVELOPE,
            &STEP,
            &GLIDE_COMMAND,
            &BEND_COMMAND,
            &VIBRATO_COMMAND,
            &RETRIG_COMMAND,
            &ARP_COMMAND,
        ] {
            for (index, param) in descriptor.params.iter().enumerate() {
                assert_eq!(usize::from(param.id.0), index, "{}", descriptor.id);
            }
        }
    }
}
