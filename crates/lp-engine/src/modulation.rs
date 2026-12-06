use lp_dsp::math;
use lp_module::ParamId;

use crate::bank::Bank;
use crate::chance;
use crate::frames::FRAMES;
use crate::ids::ModSlotId;
use crate::instrument::SAMPLE_RATE;
use crate::params::{
    ENV_AMOUNT, ENV_ATTACK, ENV_DECAY, ENV_RELEASE, ENV_SUSTAIN, ENVELOPE, LFO, LFO_AMOUNT,
    LFO_PERIODS_IN_TICKS, LFO_RATE, LFO_SHAPE, LFO_SYNC, real_value,
};

pub const MOD_SLOTS: usize = 4;

pub(crate) const SLOT_PARAMS: usize = 5;

const SILENT_LEVEL: f32 = 1.0e-4;
const LN_OF_SILENT_LEVEL: f32 = -9.210_34;
const BLOCKS_PER_SECOND: f32 = SAMPLE_RATE / FRAMES;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModKind {
    #[default]
    None,
    Lfo,
    Envelope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModTarget {
    Source(ParamId),
    Shell(ParamId),
    Slot(ModSlotId, ParamId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    Source(usize),
    Shell(usize),
    Slot(usize, usize),
}

pub(crate) type SlotValues = [f32; SLOT_PARAMS];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Motion {
    Still,
    Lfo { shape: u16, phase_step: f32, period_ticks: u32 },
    Envelope { attack_step: f32, decay: f32, sustain: f32, release: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SlotSettings {
    motion: Motion,
    pub(crate) amount: f32,
}

impl SlotSettings {
    const STILL: Self = Self { motion: Motion::Still, amount: 0.0 };

    pub(crate) fn read(kind: ModKind, values: &SlotValues) -> Self {
        let descriptor = match kind {
            ModKind::None => return Self::STILL,
            ModKind::Lfo => &LFO,
            ModKind::Envelope => &ENVELOPE,
        };
        let param = |id: ParamId| descriptor.params.get(usize::from(id.0));
        let value = |id: ParamId| values.get(usize::from(id.0)).copied().unwrap_or(0.0);
        let real = |id: ParamId| param(id).map_or(0.0, |param| real_value(param, value(id)));
        let position = |id: ParamId| param(id).map_or(0, |param| param.position(value(id)));
        let bipolar = |id: ParamId| 2.0 * value(id) - 1.0;
        match kind {
            ModKind::None => Self::STILL,
            ModKind::Lfo => Self {
                motion: Motion::Lfo {
                    shape: position(LFO_SHAPE),
                    phase_step: real(LFO_RATE) / BLOCKS_PER_SECOND,
                    period_ticks: LFO_PERIODS_IN_TICKS
                        .get(usize::from(position(LFO_SYNC)))
                        .copied()
                        .unwrap_or(0),
                },
                amount: bipolar(LFO_AMOUNT),
            },
            ModKind::Envelope => Self {
                motion: Motion::Envelope {
                    attack_step: 1.0 / (real(ENV_ATTACK) * BLOCKS_PER_SECOND).max(1.0),
                    decay: fall(real(ENV_DECAY)),
                    sustain: real(ENV_SUSTAIN) / 100.0,
                    release: fall(real(ENV_RELEASE)),
                },
                amount: bipolar(ENV_AMOUNT),
            },
        }
    }
}

fn fall(seconds: f32) -> f32 {
    math::exp(LN_OF_SILENT_LEVEL / (seconds * BLOCKS_PER_SECOND).max(1.0))
}

pub(crate) struct ModSlot {
    kind: ModKind,
    target: Option<ModTarget>,
    pub(crate) aim: Option<Aim>,
    lfo: Bank,
    envelope: Bank,
    pub(crate) settings: SlotSettings,
}

impl ModSlot {
    pub(crate) fn new() -> Self {
        Self {
            kind: ModKind::None,
            target: None,
            aim: None,
            lfo: Bank::new(&LFO),
            envelope: Bank::new(&ENVELOPE),
            settings: SlotSettings::STILL,
        }
    }

    pub(crate) fn set(&mut self, kind: ModKind, target: ModTarget) {
        self.kind = kind;
        self.target = Some(target);
        self.settings = SlotSettings::read(kind, &self.values());
    }

    pub(crate) fn target(&self) -> Option<ModTarget> {
        self.target
    }

    pub(crate) fn kind(&self) -> ModKind {
        self.kind
    }

    pub(crate) fn is_moving(&self) -> bool {
        self.kind != ModKind::None && self.aim.is_some()
    }

    pub(crate) fn bank(&mut self) -> Option<&mut Bank> {
        match self.kind {
            ModKind::None => None,
            ModKind::Lfo => Some(&mut self.lfo),
            ModKind::Envelope => Some(&mut self.envelope),
        }
    }

    pub(crate) fn index(&self, id: ParamId) -> Option<usize> {
        match self.kind {
            ModKind::None => None,
            ModKind::Lfo => self.lfo.index(id),
            ModKind::Envelope => self.envelope.index(id),
        }
    }

    pub(crate) fn can_be_moved(&self, index: usize) -> bool {
        let descriptor = match self.kind {
            ModKind::None => return false,
            ModKind::Lfo => &LFO,
            ModKind::Envelope => &ENVELOPE,
        };
        descriptor.params.get(index).is_some_and(|param| param.steps.is_none())
    }

    pub(crate) fn values(&self) -> SlotValues {
        let bank = match self.kind {
            ModKind::None => return [0.0; SLOT_PARAMS],
            ModKind::Lfo => &self.lfo,
            ModKind::Envelope => &self.envelope,
        };
        core::array::from_fn(|index| bank.value(index))
    }

    pub(crate) fn advance(&mut self, idle: bool) {
        let before = self.values().map(f32::to_bits);
        if let Some(bank) = self.bank() {
            bank.advance(idle);
        }
        let values = self.values();
        if before != values.map(f32::to_bits) {
            self.settings = SlotSettings::read(self.kind, &values);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Span {
    pub(crate) from: f64,
    pub(crate) to: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Mover {
    started: bool,
    stage: Stage,
    phase: f32,
    cycle: u32,
    level: f32,
    pub(crate) from: f32,
    pub(crate) signal: f32,
    pub(crate) amount: f32,
}

impl Mover {
    pub(crate) fn strike(&mut self) {
        *self = Self { stage: Stage::Attack, level: self.level, ..Self::default() };
    }

    pub(crate) fn restart(&mut self) {
        *self = Self { stage: Stage::Attack, ..Self::default() };
    }

    pub(crate) fn let_go(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }

    pub(crate) fn rest(&mut self) {
        *self = Self { amount: 0.0, from: 0.0, signal: 0.0, ..*self };
    }

    pub(crate) fn advance(&mut self, settings: &SlotSettings, span: Span, seed: u32) {
        self.amount = settings.amount;
        match settings.motion {
            Motion::Still => {
                self.from = 0.0;
                self.signal = 0.0;
            }
            Motion::Lfo { shape, phase_step, period_ticks } => {
                if !self.started {
                    let at =
                        if period_ticks == 0 { (0.0, 0) } else { beat(span.from, period_ticks) };
                    self.signal = wave(shape, at, seed);
                }
                let at = if period_ticks == 0 {
                    self.phase += phase_step;
                    if self.phase >= 1.0 {
                        self.phase -= math::floor(self.phase);
                        self.cycle = self.cycle.wrapping_add(1);
                    }
                    (self.phase, self.cycle)
                } else {
                    beat(span.to, period_ticks)
                };
                self.from = self.signal;
                self.signal = wave(shape, at, seed);
            }
            Motion::Envelope { attack_step, decay, sustain, release } => {
                self.from = self.level;
                match self.stage {
                    Stage::Idle => {}
                    Stage::Attack => {
                        self.level += attack_step;
                        if self.level >= 1.0 {
                            self.level = 1.0;
                            self.stage = Stage::Decay;
                        }
                    }
                    Stage::Decay => self.level = sustain + (self.level - sustain) * decay,
                    Stage::Release => {
                        self.level *= release;
                        if self.level < SILENT_LEVEL {
                            self.level = 0.0;
                            self.stage = Stage::Idle;
                        }
                    }
                }
                self.signal = self.level;
            }
        }
        self.started = true;
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "a position in a song is far inside both ranges, and never negative"
)]
fn beat(position: f64, period_ticks: u32) -> (f32, u32) {
    let cycles = position.max(0.0) / f64::from(period_ticks);
    let whole = cycles as u64;
    ((cycles - whole as f64) as f32, whole as u32)
}

fn wave(shape: u16, (phase, cycle): (f32, u32), seed: u32) -> f32 {
    match shape {
        0 => math::sin(math::TAU * phase),
        1 => {
            let shifted = phase + 0.25;
            let shifted = shifted - math::floor(shifted);
            1.0 - 4.0 * (shifted - 0.5).abs()
        }
        2 => 1.0 - 2.0 * phase,
        3 => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        _ => chance::bipolar(chance::mix(seed, cycle)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mover: &mut Mover, settings: &SlotSettings, blocks: usize) -> f32 {
        for _ in 0..blocks {
            mover.advance(settings, Span { from: 0.0, to: 0.0 }, 1);
        }
        mover.signal
    }

    fn envelope(attack: f32, decay: f32, sustain: f32, release: f32) -> SlotSettings {
        SlotSettings::read(ModKind::Envelope, &[attack, decay, sustain, release, 1.0])
    }

    #[test]
    fn an_envelope_rises_falls_to_its_sustain_and_dies_after_release() {
        let settings = envelope(0.5, 0.5, 0.25, 0.3);
        let mut mover = Mover::default();
        mover.restart();
        let half_the_attack = 106;
        assert!((run(&mut mover, &settings, half_the_attack) - 0.5).abs() < 0.05);
        assert!((run(&mut mover, &settings, half_the_attack) - 1.0).abs() < 0.05);
        assert!((run(&mut mover, &settings, 3_000) - 0.25).abs() < 0.001);
        mover.let_go();
        assert_eq!(run(&mut mover, &settings, 3_000), 0.0);
    }

    #[test]
    fn every_wave_stays_inside_one_and_starts_where_it_says() {
        for shape in 0..5 {
            for step in 0_u8..100 {
                let value = wave(shape, (f32::from(step) / 100.0, 3), 9);
                assert!((-1.0..=1.0).contains(&value), "{shape} {step} {value}");
            }
        }
        assert_eq!(wave(0, (0.0, 0), 0), 0.0);
        assert_eq!(wave(1, (0.0, 0), 0), 0.0);
        assert_eq!(wave(1, (0.25, 0), 0), 1.0);
        assert_eq!(wave(2, (0.0, 0), 0), 1.0);
        assert_eq!(wave(3, (0.0, 0), 0), 1.0);
    }

    #[test]
    fn a_random_wave_holds_for_a_cycle_and_differs_between_cycles_and_notes() {
        assert_eq!(wave(4, (0.1, 5), 7), wave(4, (0.9, 5), 7));
        assert_ne!(wave(4, (0.1, 5), 7), wave(4, (0.1, 6), 7));
        assert_ne!(wave(4, (0.1, 5), 7), wave(4, (0.1, 5), 8));
    }

    #[test]
    fn a_synced_wave_is_placed_by_the_beat() {
        assert_eq!(beat(960.0 * 2.5, 960), (0.5, 2));
        assert_eq!(beat(-4.0, 960), (0.0, 0));
    }
}
