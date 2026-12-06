use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::mem::size_of;

use lp_module::{Limits, Sample};

use crate::command::{SampleBegin, SampleChunk};
use crate::ids::SampleId;
use crate::reply::RefusedBecause;

enum Slot {
    Empty,
    Filling { pcm: Vec<f32>, channels: u8, values: usize, generation: u32 },
    Ready { pcm: Arc<Vec<f32>>, sample: Sample, generation: u32 },
}

impl Slot {
    fn values(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Filling { values, .. } => *values,
            Self::Ready { pcm, .. } => pcm.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Audio {
    pub(crate) sample: SampleId,
    pub(crate) generation: u32,
}

pub(crate) struct Pool {
    slots: Box<[Slot]>,
    released: Vec<Arc<Vec<f32>>>,
    longest: usize,
    most_values: usize,
    generations: u32,
}

fn size(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

impl Pool {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            slots: (0..limits.samples).map(|_| Slot::Empty).collect(),
            released: Vec::new(),
            longest: size(limits.sample_frames),
            most_values: size(limits.sample_pool_bytes) / size_of::<f32>(),
            generations: 0,
        }
    }

    fn release(&mut self, slot: Slot) {
        if let Slot::Ready { pcm, sample, .. } = slot {
            drop(sample);
            if Arc::strong_count(&pcm) > 1 {
                self.released.push(pcm);
            }
        }
    }

    pub(crate) fn forget_unheard(&mut self) {
        self.released.retain(|pcm| Arc::strong_count(pcm) > 1);
    }

    fn in_slots(&self) -> usize {
        self.slots.iter().map(Slot::values).sum()
    }

    fn still_heard(&self) -> usize {
        self.released.iter().map(|pcm| pcm.len()).sum()
    }

    pub(crate) fn begin(&mut self, begin: SampleBegin) -> Result<(), RefusedBecause> {
        let index = begin.sample.index();
        let old = self.slots.get_mut(index).map(|slot| core::mem::replace(slot, Slot::Empty));
        let Some(old) = old else { return Err(RefusedBecause::NoSuchSlot) };
        self.release(old);
        self.forget_unheard();
        let frames = size(begin.frames);
        if !(1..=self.longest).contains(&frames) {
            return Err(RefusedBecause::TooLong);
        }
        let values = frames.saturating_mul(usize::from(begin.channels));
        let in_slots = self.in_slots().saturating_add(values);
        let alive = in_slots.saturating_add(self.still_heard());
        if in_slots > self.most_values || alive > self.most_values.saturating_mul(2) {
            return Err(RefusedBecause::PoolFull);
        }
        let mut pcm = Vec::new();
        if pcm.try_reserve_exact(values).is_err() {
            return Err(RefusedBecause::OutOfMemory);
        }
        self.generations = self.generations.wrapping_add(1);
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = Slot::Filling {
                pcm,
                channels: begin.channels,
                values,
                generation: self.generations,
            };
        }
        Ok(())
    }

    pub(crate) fn write(&mut self, chunk: &SampleChunk) {
        let Some(Slot::Filling { pcm, channels, values, .. }) =
            self.slots.get_mut(chunk.sample.index())
        else {
            return;
        };
        let per_frame = usize::from(*channels);
        let next_frame = pcm.len() / per_frame;
        let in_order = usize::try_from(chunk.first_frame).is_ok_and(|first| first == next_frame);
        let fits = pcm.len().checked_add(chunk.len()).is_some_and(|after| after <= *values);
        if in_order && fits && chunk.len().is_multiple_of(per_frame) {
            pcm.extend(chunk.values().map(|value| if value.is_finite() { value } else { 0.0 }));
        }
    }

    pub(crate) fn finish(&mut self, sample: SampleId) -> Result<Audio, RefusedBecause> {
        let Some(slot) = self.slots.get_mut(sample.index()) else {
            return Err(RefusedBecause::NoSuchSlot);
        };
        let Slot::Filling { pcm, channels, values, generation } = slot else {
            return Err(RefusedBecause::Incomplete);
        };
        let (channels, generation) = (*channels, *generation);
        if pcm.len() != *values {
            *slot = Slot::Empty;
            return Err(RefusedBecause::Incomplete);
        }
        let pcm = Arc::new(core::mem::take(pcm));
        let Some(made) = Sample::new(pcm.clone(), channels) else {
            *slot = Slot::Empty;
            return Err(RefusedBecause::Incomplete);
        };
        *slot = Slot::Ready { pcm, sample: made, generation };
        Ok(Audio { sample, generation })
    }

    pub(crate) fn free(&mut self, sample: SampleId) {
        let old =
            self.slots.get_mut(sample.index()).map(|slot| core::mem::replace(slot, Slot::Empty));
        if let Some(old) = old {
            self.release(old);
        }
    }

    pub(crate) fn ready(&self, sample: SampleId) -> Option<(Sample, Audio)> {
        match self.slots.get(sample.index())? {
            Slot::Ready { sample: made, generation, .. } => {
                Some((made.clone(), Audio { sample, generation: *generation }))
            }
            Slot::Empty | Slot::Filling { .. } => None,
        }
    }
}
