use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::NoteOn;
use mi_plaits_dsp::fx::overdrive::Overdrive;

use crate::analog_kick::{self, AnalogKick};
use crate::analog_snare::{self, AnalogSnare};
use crate::clap::{self, Clap};
use crate::decay::{Decay, factor};
use crate::hat::{self, Hat};
use crate::params::{Model, Settings};
use crate::percussion::{self, Percussion};
use crate::random::Random;
use crate::synth_kick::{self, SynthKick};
use crate::synth_snare::{self, SynthSnare};

const REFERENCE_PITCH: f32 = 36.0;
const SEMITONES_PER_OCTAVE: f32 = 12.0;
const ONSET_FRAMES: f32 = 24.0;
const PITCH_DROP_SECONDS: f32 = 0.035;
const UNACCENTED: f32 = 0.8;
const CLEAN_DRIVE: f32 = 0.5;
const HIGHEST_F0: f32 = 0.45;
const INAUDIBLE: f32 = 2.0e-5;
const QUIET_SECONDS_BEFORE_THE_END: f32 = 0.05;

#[derive(Debug, Clone, Default)]
pub struct Voice {
    body: Body,
    begins: bool,
    onset: Onset,
    pitch: f32,
    accent: f32,
    pitch_drop: Decay,
    quiet_seconds: f32,
    noise: Noise,
    random: Random,
    overdrive: Overdrive,
}

#[derive(Debug, Clone, Default)]
enum Body {
    #[default]
    Silent,
    AnalogKick(AnalogKick),
    SynthKick(SynthKick),
    AnalogSnare(AnalogSnare),
    SynthSnare(SynthSnare),
    ClosedHat(Hat),
    OpenHat(Hat),
    Clap(Clap),
    Percussion(Percussion),
}

impl Body {
    fn started(model: Model, sample_rate: f32) -> Self {
        match model {
            Model::AnalogKick => Self::AnalogKick(AnalogKick::started(sample_rate)),
            Model::SynthKick => Self::SynthKick(SynthKick::started(sample_rate)),
            Model::AnalogSnare => Self::AnalogSnare(AnalogSnare::started(sample_rate)),
            Model::SynthSnare => Self::SynthSnare(SynthSnare::started(sample_rate)),
            Model::ClosedHat => Self::ClosedHat(Hat::started(sample_rate)),
            Model::OpenHat => Self::OpenHat(Hat::started(sample_rate)),
            Model::Clap => Self::Clap(Clap::default()),
            Model::Percussion => Self::Percussion(Percussion::started()),
        }
    }

    fn base_hz(&self) -> f32 {
        match self {
            Self::Silent | Self::AnalogKick(_) => analog_kick::BASE_HZ,
            Self::SynthKick(_) => synth_kick::BASE_HZ,
            Self::AnalogSnare(_) => analog_snare::BASE_HZ,
            Self::SynthSnare(_) => synth_snare::BASE_HZ,
            Self::ClosedHat(_) | Self::OpenHat(_) => hat::BASE_HZ,
            Self::Clap(_) => clap::BASE_HZ,
            Self::Percussion(_) => percussion::BASE_HZ,
        }
    }

    fn level(&self) -> f32 {
        match self {
            Self::Silent => 0.0,
            Self::AnalogKick(_) => analog_kick::LEVEL,
            Self::SynthKick(_) => synth_kick::LEVEL,
            Self::AnalogSnare(_) => analog_snare::LEVEL,
            Self::SynthSnare(_) => synth_snare::LEVEL,
            Self::ClosedHat(_) => hat::CLOSED.level,
            Self::OpenHat(_) => hat::OPEN.level,
            Self::Clap(_) => clap::LEVEL,
            Self::Percussion(_) => percussion::LEVEL,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Onset {
    risen: f32,
}

impl Onset {
    fn shape(&mut self, out: &mut [f32]) {
        for x in out {
            if self.risen >= 1.0 {
                return;
            }
            *x *= self.risen * self.risen * (3.0 - 2.0 * self.risen);
            self.risen += 1.0 / ONSET_FRAMES;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit<'a> {
    pub(crate) settings: &'a Settings,
    pub(crate) sample_rate: f32,
    pub(crate) begins: bool,
    pub(crate) accent: f32,
    pub(crate) ratio: f32,
}

impl Voice {
    pub(crate) fn hit(&mut self, note: &NoteOn, model: Model, sample_rate: f32) {
        *self = Self {
            body: Body::started(model, sample_rate),
            begins: true,
            noise: Noise::new(note.seed),
            random: Random::seeded(note.seed),
            accent: math::lerp(UNACCENTED, 1.0, note.accent),
            ..Self::default()
        };
        self.overdrive.init();
        self.pitch_drop.restart();
        self.move_to(note.pitch);
    }

    pub(crate) fn move_to(&mut self, pitch: f32) {
        self.pitch = pitch;
    }

    pub(crate) fn render(
        &mut self,
        settings: &Settings,
        sample_rate: f32,
        out: &mut [f32],
    ) -> bool {
        if matches!(self.body, Body::Silent) {
            return false;
        }
        let hit = Hit {
            settings,
            sample_rate,
            begins: self.begins,
            accent: self.accent,
            ratio: self.frequency_ratio(settings),
        };
        self.begins = false;
        let f0 = (self.body.base_hz() * hit.ratio / sample_rate).min(HIGHEST_F0);
        let mut drive = settings.drive;
        match &mut self.body {
            Body::Silent => {}
            Body::AnalogKick(kick) => {
                kick.render(&hit, f0, out);
                drive = drive.max(analog_kick::own_drive(settings.snap, f0));
            }
            Body::SynthKick(kick) => {
                kick.render(&synth_kick::Controls::of(&hit, f0), &mut self.random, out);
            }
            Body::AnalogSnare(snare) => {
                snare.render(&analog_snare::Controls::of(&hit, f0), &mut self.random, out);
            }
            Body::SynthSnare(snare) => {
                snare.render(&synth_snare::Controls::of(&hit, f0), &mut self.random, out);
            }
            Body::ClosedHat(metal) => {
                let controls = hat::Controls::of(&hit, hat::CLOSED, f0);
                metal.render(&hit, &controls, &mut self.random, out);
            }
            Body::OpenHat(metal) => {
                let controls = hat::Controls::of(&hit, hat::OPEN, f0);
                metal.render(&hit, &controls, &mut self.random, out);
            }
            Body::Clap(clap) => clap.render(&hit, &mut self.noise, out),
            Body::Percussion(percussion) => percussion.render(&hit, f0, out),
        }
        let drive = CLEAN_DRIVE + (1.0 - CLEAN_DRIVE) * drive;
        if hit.begins {
            self.overdrive.process(drive, &mut [0.0]);
        }
        self.overdrive.process(drive, out);
        let level = self.body.level();
        for x in out.iter_mut() {
            *x *= level;
        }
        let seconds = math::from_usize(out.len()) / sample_rate;
        self.pitch_drop.advance(factor(PITCH_DROP_SECONDS, 1.0 / seconds));
        self.onset.shape(out);
        self.end_once_inaudible(seconds, out)
    }

    fn frequency_ratio(&self, settings: &Settings) -> f32 {
        let semitones = self.pitch - REFERENCE_PITCH
            + settings.tune_semitones
            + settings.pitch_drop_semitones * self.pitch_drop.level();
        math::exp2(semitones / SEMITONES_PER_OCTAVE)
    }

    fn end_once_inaudible(&mut self, seconds: f32, out: &mut [f32]) -> bool {
        let audible = out.iter().any(|x| x.abs() > INAUDIBLE);
        self.quiet_seconds = if audible { 0.0 } else { self.quiet_seconds + seconds };
        if self.quiet_seconds < QUIET_SECONDS_BEFORE_THE_END {
            return true;
        }
        *self = Self::default();
        out.fill(0.0);
        false
    }
}
