use alloc::boxed::Box;

use lp_dsp::biquad::{Biquad, Coefficients, process_stereo};
use lp_module::{Block, Init, Param, Status, Stereo};

use crate::bank::Bank;
use crate::frames::{FRAMES, Pair};
use crate::ids::{ModuleNumber, TrackId};
use crate::instrument::SAMPLE_RATE;
use crate::params::{EQ, EQ_BAND_PARAMS, EQ_BANDS, real_value};
use crate::registry::Effect;
use crate::reply::{CHAIN_STAGE_EQ, CHAIN_STAGE_IN, CHAIN_STAGES};

const BYPASS_FADE_SUB_BLOCKS: f32 = 15.0;
const FLAT: f32 = 0.5;

pub(crate) struct Processor {
    effect: Effect,
    bank: Bank,
    silent: bool,
}

impl Processor {
    pub(crate) fn build(module: ModuleNumber) -> Option<Self> {
        let effect = Effect::build(module, &Init::at(SAMPLE_RATE))?;
        Some(Self { bank: Bank::lockable(effect.descriptor()), effect, silent: true })
    }

    fn reset(&mut self) {
        self.effect.reset();
        self.silent = true;
    }
}

pub(crate) type Removed = Option<Box<Processor>>;

enum Swap {
    None,
    To(Option<Box<Processor>>),
}

pub(crate) struct Slot {
    current: Option<Box<Processor>>,
    swap: Swap,
    wet: f32,
    bypass: bool,
    mix: f32,
    sidechain: TrackId,
    quiet: bool,
}

impl Slot {
    fn new() -> Self {
        Self {
            current: None,
            swap: Swap::None,
            wet: 1.0,
            bypass: false,
            mix: 0.0,
            sidechain: TrackId::NONE,
            quiet: true,
        }
    }

    pub(crate) fn insert(&mut self, next: Option<Box<Processor>>) -> Removed {
        self.wet = 1.0;
        self.bypass = false;
        self.sidechain = TrackId::NONE;
        if self.mix <= 0.0 && matches!(self.swap, Swap::None) {
            return core::mem::replace(&mut self.current, next);
        }
        match core::mem::replace(&mut self.swap, Swap::To(next)) {
            Swap::None => None,
            Swap::To(replaced) => replaced,
        }
    }

    pub(crate) fn set_mix(&mut self, bypass: bool, wet: f32) {
        self.bypass = bypass;
        self.wet = wet;
    }

    pub(crate) fn listen_to(&mut self, source: TrackId) {
        self.sidechain = source;
    }

    pub(crate) fn bank(&mut self) -> Option<&mut Bank> {
        let processor = match &mut self.swap {
            Swap::None => self.current.as_mut(),
            Swap::To(next) => next.as_mut(),
        };
        processor.map(|processor| &mut processor.bank)
    }

    fn finish_swap(&mut self) -> Removed {
        match core::mem::replace(&mut self.swap, Swap::None) {
            Swap::None => None,
            Swap::To(next) => core::mem::replace(&mut self.current, next),
        }
    }

    fn process(&mut self, ctx: &Block, io: &mut Pair, tracks: &[Pair]) -> Removed {
        let was_quiet = core::mem::replace(&mut self.quiet, io.is_silent());
        let settled = was_quiet && self.is_silent();
        let removed = if settled { self.finish_swap() } else { None };
        let target = match self.swap {
            Swap::To(_) => 0.0,
            Swap::None if self.bypass => 0.0,
            Swap::None => self.wet,
        };
        if self.mix <= 0.0 && target <= 0.0 {
            return removed.or_else(|| self.finish_swap());
        }
        let was_dry = self.mix <= 0.0;
        let from = if settled { target } else { self.mix };
        let step = 1.0 / BYPASS_FADE_SUB_BLOCKS;
        let to = if target > from { (from + step).min(target) } else { (from - step).max(target) };
        self.mix = to;
        let heard = tracks.get(self.sidechain.index());
        let Some(processor) = self.current.as_mut() else { return removed };
        processor.bank.advance(processor.silent);
        if was_dry {
            processor.reset();
        }
        if processor.silent && io.is_silent() && heard.is_none_or(Pair::is_silent) {
            return removed;
        }
        let mut wet = *io;
        let status = processor.effect.process(
            ctx,
            &processor.bank.block(),
            &mut Stereo { l: &mut wet.left, r: &mut wet.right },
            heard.map(|heard| (heard.left.as_slice(), heard.right.as_slice())),
        );
        processor.silent = status == Status::Silent;
        blend(&mut io.left, &wet.left, from, to);
        blend(&mut io.right, &wet.right, from, to);
        removed
    }

    fn is_silent(&self) -> bool {
        self.mix <= 0.0 || self.current.as_ref().is_none_or(|processor| processor.silent)
    }

    pub(crate) fn meter(&self) -> Option<f32> {
        let heard = self.mix > 0.0 && matches!(self.swap, Swap::None);
        self.current.as_ref().filter(|_| heard)?.effect.meter()
    }
}

fn blend(dry: &mut [f32], wet: &[f32], from: f32, to: f32) {
    let step = (to - from) / FRAMES;
    let mut mix = from;
    for (dry, wet) in dry.iter_mut().zip(wet) {
        mix += step;
        *dry += (wet - *dry) * mix;
    }
}

pub(crate) struct Eq {
    pub(crate) bank: Bank,
    coefficients: [Coefficients; EQ_BANDS],
    left: [Biquad; EQ_BANDS],
    right: [Biquad; EQ_BANDS],
    ringing: bool,
    quiet: bool,
}

fn real(params: &[Param], bank: &Bank, index: usize) -> f32 {
    let Some(param) = params.get(index) else { return 0.0 };
    real_value(param, bank.value(index))
}

impl Eq {
    fn new() -> Self {
        let mut eq = Self {
            bank: Bank::lockable(&EQ),
            coefficients: core::array::from_fn(|_| {
                Coefficients::peak(1_000.0, 0.0, 1.0, SAMPLE_RATE)
            }),
            left: core::array::from_fn(|_| Biquad::default()),
            right: core::array::from_fn(|_| Biquad::default()),
            ringing: false,
            quiet: true,
        };
        eq.design();
        eq
    }

    fn design(&mut self) {
        for (band, coefficients) in self.coefficients.iter_mut().enumerate() {
            let value = |offset| real(EQ.params, &self.bank, band * EQ_BAND_PARAMS + offset);
            let (hz, gain, width) = (value(0), value(1), value(2));
            *coefficients = if band == 0 {
                Coefficients::low_shelf(hz, gain, width, SAMPLE_RATE)
            } else if band + 1 == EQ_BANDS {
                Coefficients::high_shelf(hz, gain, width, SAMPLE_RATE)
            } else {
                Coefficients::peak(hz, gain, width, SAMPLE_RATE)
            };
        }
    }

    fn is_flat(&self) -> bool {
        (0..EQ_BANDS).all(|band| {
            let (from, to) = self.bank.ramp(band * EQ_BAND_PARAMS + 1);
            (from - FLAT).abs() <= f32::EPSILON && (to - FLAT).abs() <= f32::EPSILON
        })
    }

    fn reset(&mut self) {
        self.left.iter_mut().chain(self.right.iter_mut()).for_each(Biquad::reset);
        self.ringing = false;
    }

    fn process(&mut self, io: &mut Pair) {
        let silent = io.is_silent();
        let was_quiet = core::mem::replace(&mut self.quiet, silent);
        self.bank.advance((silent || was_quiet) && !self.ringing);
        if self.is_flat() {
            if self.ringing {
                self.reset();
            }
            return;
        }
        if silent && !self.ringing {
            return;
        }
        let moving = (0..self.bank.len()).any(|index| {
            let (from, to) = self.bank.ramp(index);
            from.to_bits() != to.to_bits()
        });
        if moving || !self.ringing {
            self.design();
        }
        for ((left, right), coefficients) in
            self.left.iter_mut().zip(&mut self.right).zip(&self.coefficients)
        {
            process_stereo(left, right, coefficients, &mut io.left, &mut io.right);
        }
        self.ringing = !(silent && io.is_silent());
    }
}

pub(crate) type ChainLevels = [f32; CHAIN_STAGES];

fn hold(levels: &mut Option<&mut ChainLevels>, stage: usize, io: &Pair) {
    if let Some(level) = levels.as_mut().and_then(|levels| levels.get_mut(stage)) {
        *level = level.max(io.peak());
    }
}

pub(crate) struct Chain {
    pub(crate) slots: Box<[Slot]>,
    pub(crate) eq: Eq,
}

impl Chain {
    pub(crate) fn new(inserts: u16) -> Self {
        Self { slots: (0..inserts).map(|_| Slot::new()).collect(), eq: Eq::new() }
    }

    pub(crate) fn process(
        &mut self,
        ctx: &Block,
        io: &mut Pair,
        tracks: &[Pair],
        mut levels: Option<&mut ChainLevels>,
        mut removed: impl FnMut(Box<Processor>),
    ) {
        hold(&mut levels, CHAIN_STAGE_IN, io);
        for (slot, stage) in self.slots.iter_mut().zip(CHAIN_STAGE_IN + 1..CHAIN_STAGE_EQ) {
            if let Some(processor) = slot.process(ctx, io, tracks) {
                removed(processor);
            }
            hold(&mut levels, stage, io);
        }
        self.eq.process(io);
        hold(&mut levels, CHAIN_STAGE_EQ, io);
    }

    pub(crate) fn is_silent(&self) -> bool {
        !self.eq.ringing && self.slots.iter().all(Slot::is_silent)
    }

    pub(crate) fn reset(&mut self) {
        for processor in self.slots.iter_mut().filter_map(|slot| slot.current.as_mut()) {
            processor.reset();
        }
        self.eq.reset();
    }
}

pub(crate) use crate::limiter::Limiter;
