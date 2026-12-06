use lp_dsp::math;
use lp_dsp::phasor::Phasor;
use lp_dsp::pitch;
use lp_module::{Block, Descriptor, Flags, Init, Kind, NoteOn, ParamBlock, Source, Status, Stereo};

const ATTACK_SECONDS: f32 = 0.003;

const RELEASE_SECONDS: f32 = 0.04;

const SILENCE: f32 = 1.0e-4;

#[derive(Debug)]
pub(crate) struct Tone;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ToneShared {
    sample_rate: f32,
    attack_step: f32,
    release_factor: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Sustain,
    Release,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ToneVoice {
    phasor: Phasor,
    increment: f32,
    level: f32,
    envelope: f32,
    stage: Stage,
}

impl ToneVoice {
    fn advance_envelope(&mut self, shared: &ToneShared) {
        match self.stage {
            Stage::Idle | Stage::Sustain => {}
            Stage::Attack => {
                self.envelope += shared.attack_step;
                if self.envelope >= 1.0 {
                    self.envelope = 1.0;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Release => {
                self.envelope *= shared.release_factor;
                if self.envelope < SILENCE {
                    self.envelope = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
    }
}

impl Source for Tone {
    const DESCRIPTOR: &'static Descriptor = &Descriptor {
        id: "lp.tone",
        name: "Tone",
        kind: Kind::Source,
        version: 1,
        migrations: &[],
        teaches: "sine",
        flags: Flags::SELF_ENVELOPED,
        gain: 0.25,
        cost: lp_module::Cost::Light,
        pages: &[],
        params: &[],
    };

    type Shared = ToneShared;
    type Voice = ToneVoice;

    fn build(init: &Init) -> ToneShared {
        ToneShared {
            sample_rate: init.sample_rate,
            attack_step: 1.0 / (ATTACK_SECONDS * init.sample_rate),
            release_factor: math::exp(-1.0 / (RELEASE_SECONDS * init.sample_rate)),
        }
    }

    fn update(_shared: &mut ToneShared, _ctx: &Block, _params: &ParamBlock) {}

    fn note_on(voice: &mut ToneVoice, shared: &ToneShared, note: &NoteOn, _params: &ParamBlock) {
        voice.increment = Phasor::increment(pitch::note_to_hz(note.pitch), shared.sample_rate);
        voice.level = note.velocity;
        if !(note.legato && voice.stage != Stage::Idle) {
            voice.phasor.reset();
            voice.envelope = 0.0;
        }
        voice.stage = Stage::Attack;
    }

    fn note_off(voice: &mut ToneVoice) {
        if voice.stage != Stage::Idle {
            voice.stage = Stage::Release;
        }
    }

    fn render(
        voice: &mut ToneVoice,
        shared: &ToneShared,
        _ctx: &Block,
        _params: &ParamBlock,
        out: &mut Stereo,
    ) -> Status {
        for (left, right) in out.l.iter_mut().zip(out.r.iter_mut()) {
            voice.advance_envelope(shared);
            let sample = if voice.stage == Stage::Idle {
                0.0
            } else {
                math::sin(math::TAU * voice.phasor.tick(voice.increment))
                    * voice.envelope
                    * voice.level
            };
            *left = sample;
            *right = sample;
        }
        if voice.stage == Stage::Idle { Status::Silent } else { Status::Active }
    }
}
