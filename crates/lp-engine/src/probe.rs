use lp_module::{Block, Init, NoteOn, ParamBlock, Status, Stereo};

use crate::SUB_BLOCK;
use crate::frames::Pair;
use crate::instrument::{SAMPLE_RATE, ShellSettings, ShellValues};
use crate::module_number;
use crate::params::SHELL;
use crate::registry::{Effect, Shared, Voice};
use crate::shell_filter::ShellFilter;

const TEMPO_CBPM: u32 = 12_000;

fn block(frames: usize) -> Block {
    Block { frames, tempo_cbpm: TEMPO_CBPM, tick: 0, playing: true }
}

fn init() -> Init {
    Init::at(SAMPLE_RATE)
}

pub struct EffectProbe {
    effect: Effect,
}

impl EffectProbe {
    #[must_use]
    pub fn new(id: &str) -> Option<Self> {
        let number = module_number(id)?;
        let mut effect = Effect::build(number, &init())?;
        effect.reset();
        Some(Self { effect })
    }

    pub fn process(&mut self, values: &[f32], left: &mut [f32], right: &mut [f32]) {
        let params = ParamBlock { start: values, end: values };
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let mut io = Stereo { l, r };
            let frames = io.l.len();
            self.effect.process(&block(frames), &params, &mut io, None);
        }
    }
}

pub struct SourceProbe {
    shared: Shared,
    voice: Voice,
    sounding: bool,
}

impl SourceProbe {
    #[must_use]
    pub fn new(id: &str, values: &[f32]) -> Option<Self> {
        let number = module_number(id)?;
        let mut shared = Shared::build(number, &init())?;
        shared.update(&block(SUB_BLOCK), &ParamBlock { start: values, end: values });
        let mut voice = Voice::default();
        voice.reset(&shared);
        Some(Self { shared, voice, sounding: false })
    }

    pub fn strike(&mut self, pitch: f32, velocity: f32, values: &[f32]) {
        let note = NoteOn { pitch, velocity, accent: 0.0, legato: false, seed: 1 };
        self.voice.note_on(&self.shared, &note, &ParamBlock { start: values, end: values });
        self.sounding = true;
    }

    pub fn release(&mut self) {
        self.voice.note_off(&self.shared);
    }

    pub fn render(&mut self, values: &[f32], left: &mut [f32], right: &mut [f32]) {
        let params = ParamBlock { start: values, end: values };
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            l.fill(0.0);
            r.fill(0.0);
            if !self.sounding {
                continue;
            }
            let frames = l.len();
            self.shared.update(&block(frames), &params);
            let mut io = Stereo { l, r };
            let status = self.voice.render(&self.shared, &block(frames), &params, &mut io);
            self.sounding = status != Status::Silent;
        }
    }
}

pub struct ShellFilterProbe {
    filter: ShellFilter,
}

impl Default for ShellFilterProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellFilterProbe {
    #[must_use]
    pub fn new() -> Self {
        Self { filter: ShellFilter::new() }
    }

    pub fn process(&mut self, values: &[f32], pitch: f32, signal: &mut [f32]) {
        let mut shell: ShellValues = core::array::from_fn(|index| {
            SHELL.params.get(index).map_or(0.0, |param| param.default)
        });
        for (stored, value) in shell.iter_mut().zip(values) {
            *stored = *value;
        }
        let settings = ShellSettings::new(&shell);
        for chunk in signal.chunks_mut(SUB_BLOCK) {
            let mut pair = Pair::SILENT;
            for (into, x) in pair.left.iter_mut().zip(chunk.iter()) {
                *into = *x;
            }
            pair.right = pair.left;
            self.filter.process(&settings, pitch, &mut pair);
            for (out, y) in chunk.iter_mut().zip(pair.left.iter()) {
                *out = *y;
            }
        }
    }
}
