use alloc::boxed::Box;
use alloc::vec::Vec;

use lp_module::{Block, Init, Limits, NoteOn, ParamBlock, SAMPLE_RATE, Source, Status, Stereo};

use crate::SUB_BLOCK;
use crate::frames::{Frames, peak};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Free,
    Held,
    Released,
    Fading,
}

#[derive(Debug, Clone, Copy)]
struct Queued {
    velocity: u8,
}

struct Slot<S: Source> {
    voice: S::Voice,
    state: State,
    pitch: u8,
    started: u64,
    level: f32,
    queued: Option<Queued>,
}

impl<S: Source> Slot<S> {
    fn steal_rank(&self, pitch: u8) -> (u8, u64) {
        if self.state == State::Free {
            (1, 0)
        } else if self.pitch == pitch {
            (0, 0)
        } else if self.state == State::Released {
            (2, u64::from(self.level.to_bits()))
        } else {
            (3, self.started)
        }
    }
}

pub(crate) struct Voices<S: Source> {
    shared: S::Shared,
    slots: Box<[Slot<S>]>,
    params: Box<[f32]>,
    next_start: u64,
}

impl<S: Source> Voices<S> {
    pub(crate) fn new(limits: Limits) -> Self {
        let sample_rate = f32::from(u16::try_from(SAMPLE_RATE / 1000).unwrap_or(48)) * 1000.0;
        let slots: Vec<Slot<S>> = (0..limits.voices)
            .map(|_| Slot {
                voice: S::Voice::default(),
                state: State::Free,
                pitch: 0,
                started: 0,
                level: 0.0,
                queued: None,
            })
            .collect();
        Self {
            shared: S::build(&Init::at(sample_rate)),
            slots: slots.into_boxed_slice(),
            params: S::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            next_start: 0,
        }
    }

    pub(crate) fn note_on(&mut self, pitch: u8, velocity: u8) {
        let Some(slot) = self.slots.iter_mut().min_by_key(|slot| slot.steal_rank(pitch)) else {
            return;
        };
        slot.pitch = pitch;
        if slot.state == State::Free {
            let params = ParamBlock { start: &self.params, end: &self.params };
            start(slot, &self.shared, velocity, &params, &mut self.next_start);
        } else {
            slot.state = State::Fading;
            slot.queued = Some(Queued { velocity });
        }
    }

    pub(crate) fn note_off(&mut self, pitch: u8) {
        for slot in self.slots.iter_mut().filter(|slot| slot.pitch == pitch) {
            match slot.state {
                State::Held => {
                    S::note_off(&mut slot.voice);
                    slot.state = State::Released;
                }
                State::Fading => slot.queued = None,
                State::Free | State::Released => {}
            }
        }
    }

    pub(crate) fn active(&self) -> u32 {
        let active = self.slots.iter().filter(|slot| slot.state != State::Free).count();
        u32::try_from(active).unwrap_or(u32::MAX)
    }

    pub(crate) fn render(&mut self, ctx: &Block, mix_left: &mut Frames, mix_right: &mut Frames) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        S::update(&mut self.shared, ctx, &params);
        let gain = S::DESCRIPTOR.gain;
        for slot in self.slots.iter_mut().filter(|slot| slot.state != State::Free) {
            let mut left = [0.0; SUB_BLOCK];
            let mut right = [0.0; SUB_BLOCK];
            let status = S::render(
                &mut slot.voice,
                &self.shared,
                ctx,
                &params,
                &mut Stereo { l: &mut left, r: &mut right },
            );
            if slot.state == State::Fading {
                fade_out(&mut left);
                fade_out(&mut right);
            }
            slot.level = peak(&left).max(peak(&right));
            add(mix_left, &left, gain);
            add(mix_right, &right, gain);

            if slot.state == State::Fading {
                slot.voice = S::Voice::default();
                slot.state = State::Free;
                if let Some(queued) = slot.queued.take() {
                    start(slot, &self.shared, queued.velocity, &params, &mut self.next_start);
                }
            } else if status == Status::Silent {
                slot.state = State::Free;
            }
        }
    }
}

fn start<S: Source>(
    slot: &mut Slot<S>,
    shared: &S::Shared,
    velocity: u8,
    params: &ParamBlock,
    next_start: &mut u64,
) {
    let note = NoteOn {
        pitch: f32::from(slot.pitch),
        velocity: f32::from(velocity) / 127.0,
        accent: 0.0,
        legato: false,
        seed: u32::try_from(*next_start % (1 << 32)).unwrap_or(0),
    };
    S::note_on(&mut slot.voice, shared, &note, params);
    slot.state = State::Held;
    slot.started = *next_start;
    *next_start += 1;
}

fn fade_out(frames: &mut Frames) {
    let step = 1.0 / f32::from(u8::try_from(SUB_BLOCK).unwrap_or(u8::MAX));
    let mut gain = 1.0;
    for sample in frames {
        gain -= step;
        *sample *= gain;
    }
}

fn add(mix: &mut Frames, voice: &Frames, gain: f32) {
    for (out, sample) in mix.iter_mut().zip(voice) {
        *out += sample * gain;
    }
}
