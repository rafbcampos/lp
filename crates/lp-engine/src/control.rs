use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::sync::Arc;
use alloc::vec::Vec;

use lp_module::{Flags, Init, Limits, MAX_SLICES, SampleInit, SampleMode};
use rtrb::{Consumer, Producer};

use crate::MESSAGE_QUEUE;
use crate::chain::Processor;
use crate::clip::{ClipBuilder, ClipData};
use crate::command::{
    self, ChainPlace, ClipId, Command, InstrumentId, ModuleNumber, Record, SampleId, SamplerBegin,
    SlotId,
};
use crate::instrument::{Instrument, SAMPLE_RATE};
use crate::pool::{Audio, Pool};
use crate::rack::Garbage;
use crate::registry::{self, Shared};
use crate::reply::{Reply, SampleRefused};

const INSERTS_IN_FLIGHT: usize = 8;

pub(crate) enum Message {
    Command(Command),
    Instrument(InstrumentId, Option<Box<Instrument>>),
    Shared { instrument: InstrumentId, shared: Box<Shared>, plays_to_the_end: bool },
    Insert { chain: ChainPlace, slot: SlotId, next: Option<Box<Processor>> },
    Clip(ClipId, Option<Box<ClipData>>),
}

#[derive(Clone, Copy)]
enum Pending {
    Command(Command),
    SampleReady { audio: Audio, from: usize },
}

struct Binding {
    sample: SampleId,
    mode: SampleMode,
    slices: Vec<u32>,
    reversed: u64,
}

struct Seat {
    module: ModuleNumber,
    binding: Option<Binding>,
    heard: Option<Audio>,
}

pub struct Control {
    inserts_in_flight: usize,
    messages: Producer<Message>,
    replies: Consumer<Reply>,
    own_replies: VecDeque<Reply>,
    garbage: Consumer<Garbage>,
    backlog: VecDeque<Pending>,
    waiting: Option<Message>,
    clip: ClipBuilder,
    pool: Pool,
    seats: Box<[Seat]>,
    told: Option<(InstrumentId, Binding)>,
}

impl core::fmt::Debug for Control {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Control").field("backlog", &self.backlog.len()).finish_non_exhaustive()
    }
}

impl Control {
    pub(crate) fn new(
        limits: &Limits,
        messages: Producer<Message>,
        replies: Consumer<Reply>,
        garbage: Consumer<Garbage>,
    ) -> Self {
        Self {
            inserts_in_flight: 0,
            messages,
            replies,
            own_replies: VecDeque::new(),
            garbage,
            backlog: VecDeque::new(),
            waiting: None,
            clip: ClipBuilder::default(),
            pool: Pool::new(limits),
            seats: (0..limits.instruments)
                .map(|_| Seat { module: ModuleNumber::NONE, binding: None, heard: None })
                .collect(),
            told: None,
        }
    }

    pub fn push(&mut self, records: &[u8]) {
        self.take_garbage();
        for record in command::records(records) {
            match record {
                Record::SampleChunk(chunk) => self.pool.write(&chunk),
                Record::Command(Command::SampleBegin(begin)) => {
                    if let Err(because) = self.pool.begin(begin) {
                        self.refuse(begin.sample, because);
                    }
                }
                Record::Command(Command::SampleReady(ready)) => {
                    match self.pool.finish(ready.sample) {
                        Ok(audio) => {
                            self.backlog.push_back(Pending::SampleReady { audio, from: 0 });
                        }
                        Err(because) => self.refuse(ready.sample, because),
                    }
                }
                Record::Command(Command::SampleFree(free)) => {
                    let freed = free.sample;
                    self.pool.free(freed);
                    for seat in &mut self.seats {
                        if seat.binding.as_ref().is_some_and(|bound| bound.sample == freed) {
                            seat.binding = None;
                        }
                    }
                }
                Record::Command(command) => self.backlog.push_back(Pending::Command(command)),
            }
        }
        self.flush();
    }

    fn refuse(&mut self, sample: SampleId, because: crate::reply::RefusedBecause) {
        self.own_replies.push_back(Reply::SampleRefused(SampleRefused::new(sample, because)));
    }

    pub fn drain(&mut self, out: &mut [u8]) -> usize {
        self.flush();
        let mut written = 0;
        while let Some(reply) = self.own_replies.front() {
            let Some(size) = out.get_mut(written..).and_then(|rest| reply.write(rest)) else {
                return written;
            };
            written += size;
            self.own_replies.pop_front();
        }
        while let Ok(reply) = self.replies.peek() {
            let Some(size) = out.get_mut(written..).and_then(|rest| reply.write(rest)) else {
                break;
            };
            written += size;
            if self.replies.pop().is_err() {
                break;
            }
        }
        written
    }

    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.backlog.is_empty() && self.waiting.is_none() && self.messages.slots() == MESSAGE_QUEUE
    }

    fn take_garbage(&mut self) {
        while let Ok(garbage) = self.garbage.pop() {
            match garbage {
                Garbage::Instrument(instrument) => drop(instrument),
                Garbage::Shared(shared) => drop(shared),
                Garbage::Processor(processor) => drop(processor),
                Garbage::Clip(clip) => drop(clip),
            }
        }
        self.pool.forget_unheard();
    }

    fn flush(&mut self) {
        self.take_garbage();
        if self.messages.slots() == MESSAGE_QUEUE {
            self.inserts_in_flight = 0;
        }
        loop {
            let next_is_insert =
                matches!(self.backlog.front(), Some(Pending::Command(Command::SetInsert(_))));
            if self.waiting.is_none()
                && next_is_insert
                && self.inserts_in_flight == INSERTS_IN_FLIGHT
            {
                return;
            }
            let message = match self.waiting.take() {
                Some(message) => message,
                None => match self.backlog.pop_front() {
                    Some(pending) => match self.prepare(pending) {
                        Some(message) => message,
                        None => continue,
                    },
                    None => return,
                },
            };
            if let Err(rtrb::PushError::Full(message)) = self.messages.push(message) {
                self.waiting = Some(message);
                return;
            }
        }
    }

    fn prepare(&mut self, pending: Pending) -> Option<Message> {
        match pending {
            Pending::Command(command) => self.prepare_command(command),
            Pending::SampleReady { audio, from } => {
                let waits = |seat: &Seat| {
                    seat.heard.is_none()
                        && seat.binding.as_ref().is_some_and(|bound| bound.sample == audio.sample)
                };
                let next = from + self.seats.iter().skip(from).position(waits)?;
                self.backlog.push_front(Pending::SampleReady { audio, from: next + 1 });
                self.shared_for(InstrumentId::from_index(next)?)
            }
        }
    }

    fn prepare_command(&mut self, command: Command) -> Option<Message> {
        match command {
            Command::SetInstrument(set) => {
                let built = Instrument::build(set.module).map(Box::new);
                if let Some(seat) = self.seats.get_mut(set.instrument.index()) {
                    seat.module = if built.is_some() { set.module } else { ModuleNumber::NONE };
                    seat.binding = None;
                    seat.heard = None;
                }
                Some(Message::Instrument(set.instrument, built))
            }
            Command::SetInsert(set) => {
                self.inserts_in_flight += 1;
                Some(Message::Insert {
                    chain: set.chain,
                    slot: set.slot,
                    next: Processor::build(set.module).map(Box::new),
                })
            }
            Command::ClipBegin(begin) => {
                self.clip.begin(begin);
                None
            }
            Command::ClipStep(step) => {
                self.clip.step(step);
                None
            }
            Command::ClipNote(note) => {
                self.clip.note(note);
                None
            }
            Command::ClipCommand(command) => {
                self.clip.command(command);
                None
            }
            Command::ClipLock(lock) => {
                self.clip.lock(lock);
                None
            }
            Command::ClipEnd => {
                self.clip.end().map(|(number, clip)| Message::Clip(number, Some(Box::new(clip))))
            }
            Command::ClipRemove(remove) => Some(Message::Clip(remove.clip, None)),
            Command::SamplerBegin(SamplerBegin { instrument, sample, mode }) => {
                self.told =
                    Some((instrument, Binding { sample, mode, slices: Vec::new(), reversed: 0 }));
                None
            }
            Command::SamplerSlice(slice) => {
                if let Some((_, binding)) = &mut self.told {
                    let ascends = binding.slices.last().is_none_or(|last| *last < slice.frame);
                    if ascends && binding.slices.len() < MAX_SLICES {
                        binding.slices.push(slice.frame);
                    }
                }
                None
            }
            Command::SamplerReverse(reverse) => {
                if let Some((_, binding)) = &mut self.told {
                    binding.reversed |= 1_u64.checked_shl(u32::from(reverse.slice)).unwrap_or(0);
                }
                None
            }
            Command::SamplerEnd => {
                let (instrument, binding) = self.told.take()?;
                self.seats.get_mut(instrument.index())?.binding = Some(binding);
                self.shared_for(instrument)
            }
            other => Some(Message::Command(other)),
        }
    }

    fn shared_for(&mut self, instrument: InstrumentId) -> Option<Message> {
        let seat = self.seats.get(instrument.index())?;
        if !registry::descriptor(seat.module)?.flags.contains(Flags::SAMPLED) {
            return None;
        }
        let binding = seat.binding.as_ref()?;
        let (sample, audio) = self.pool.ready(binding.sample)?;
        if seat.heard.is_some_and(|heard| heard != audio) {
            return None;
        }
        let mode = binding.mode;
        let init = Init {
            sample_rate: SAMPLE_RATE,
            sample: Some(SampleInit {
                sample,
                mode,
                slices: Arc::from(binding.slices.as_slice()),
                reversed: binding.reversed,
            }),
        };
        let shared = Shared::build(seat.module, &init)?;
        self.seats.get_mut(instrument.index())?.heard = Some(audio);
        Some(Message::Shared {
            instrument,
            shared: Box::new(shared),
            plays_to_the_end: mode.plays_to_the_end(),
        })
    }
}
