use alloc::boxed::Box;

use lp_dsp::math;
use lp_module::{Descriptor, Param, ParamBlock, ParamId};

use crate::command::{TRACKS, TrackId};

const SMOOTHING: f32 = 0.2;
const SETTLED: f32 = 1.0e-5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LockValue {
    pub(crate) value: f32,
    pub(crate) relative: bool,
}

impl LockValue {
    pub(crate) fn over(self, base: f32) -> f32 {
        if self.relative { (base + self.value).clamp(0.0, 1.0) } else { self.value }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Lock {
    pub(crate) here: LockValue,
    pub(crate) toward: Option<LockValue>,
    pub(crate) progress: f32,
    pub(crate) order: u64,
}

impl Lock {
    fn over(self, base: f32) -> f32 {
        let here = self.here.over(base);
        self.toward.map_or(here, |toward| math::lerp(here, toward.over(base), self.progress))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holding {
    Added,
    Replaced,
    Refused,
}

type LockOfEachTrack = [Option<Lock>; TRACKS];

pub(crate) struct Bank {
    params: &'static [Param],
    base: Box<[f32]>,
    held: Box<[LockOfEachTrack]>,
    newest: Box<[Option<Lock>]>,
    start: Box<[f32]>,
    end: Box<[f32]>,
}

impl Bank {
    pub(crate) fn lockable(descriptor: &'static Descriptor) -> Self {
        let none = [None; TRACKS];
        let held = descriptor.params.iter().map(|_| none).collect();
        Self { held, ..Self::new(descriptor) }
    }

    pub(crate) fn new(descriptor: &'static Descriptor) -> Self {
        let base: Box<[f32]> = descriptor.params.iter().map(|param| param.default).collect();
        Self {
            params: descriptor.params,
            held: Box::default(),
            newest: base.iter().map(|_| None).collect(),
            start: base.clone(),
            end: base.clone(),
            base,
        }
    }

    pub(crate) fn index(&self, id: ParamId) -> Option<usize> {
        self.params.iter().position(|param| param.id == id)
    }

    pub(crate) fn set(&mut self, id: ParamId, value: f32) {
        if let Some(base) = self.index(id).and_then(|index| self.base.get_mut(index)) {
            *base = value;
        }
    }

    pub(crate) fn lock(&mut self, id: ParamId, track: TrackId, lock: Lock) -> Holding {
        let Some(index) = self.index(id) else { return Holding::Refused };
        let place = self.held.get_mut(index).and_then(|held| held.get_mut(track.index()));
        let Some(place) = place else { return Holding::Refused };
        let replaced = place.replace(lock).is_some();
        self.choose_newest(index);
        if replaced { Holding::Replaced } else { Holding::Added }
    }

    pub(crate) fn unlock(&mut self, id: ParamId, track: TrackId) {
        let Some(index) = self.index(id) else { return };
        let place = self.held.get_mut(index).and_then(|held| held.get_mut(track.index()));
        if place.and_then(Option::take).is_some() {
            self.choose_newest(index);
        }
    }

    pub(crate) fn move_along(&mut self, id: ParamId, track: TrackId, progress: f32) {
        let Some(index) = self.index(id) else { return };
        let place = self.held.get_mut(index).and_then(|held| held.get_mut(track.index()));
        if let Some(lock) = place.and_then(Option::as_mut) {
            lock.progress = progress;
            self.choose_newest(index);
        }
    }

    fn choose_newest(&mut self, index: usize) {
        if let (Some(held), Some(newest)) = (self.held.get(index), self.newest.get_mut(index)) {
            *newest = held.iter().flatten().copied().max_by_key(|lock| lock.order);
        }
    }

    pub(crate) fn advance(&mut self, snap: bool) {
        let targets = self.base.iter().zip(&self.newest).zip(self.params);
        for (((base, lock), param), (start, end)) in
            targets.zip(self.start.iter_mut().zip(self.end.iter_mut()))
        {
            let target = lock.map_or(*base, |lock| lock.over(*base));
            if snap || param.steps.is_some() || (target - *end).abs() < SETTLED {
                *start = if snap || param.steps.is_some() { target } else { *end };
                *end = target;
            } else {
                *start = *end;
                *end += (target - *end) * SMOOTHING;
            }
        }
    }

    pub(crate) fn block(&self) -> ParamBlock<'_> {
        ParamBlock { start: &self.start, end: &self.end }
    }

    pub(crate) fn value(&self, index: usize) -> f32 {
        self.end.get(index).copied().unwrap_or(0.0)
    }

    pub(crate) fn ramp(&self, index: usize) -> (f32, f32) {
        (self.start.get(index).copied().unwrap_or(0.0), self.value(index))
    }

    pub(crate) fn len(&self) -> usize {
        self.params.len()
    }
}
