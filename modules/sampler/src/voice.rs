use lp_dsp::math;
use lp_dsp::ramp::Ramp;
use lp_module::{FIRST_SLICE_NOTE, Sample, SampleInit, SampleMode, Stereo};

use crate::kernel::Kernel;
use crate::params::Settings;

pub(crate) const FADE_FRAMES: u16 = 48;
const FRACTION_BITS: u32 = 32;
const FRACTION_MASK: i64 = (1 << FRACTION_BITS) - 1;
const ONE_FRAME: f64 = 4_294_967_296.0;
const MOST_FRAMES: usize = 1 << 30;
const SEMITONES_PER_OCTAVE: f32 = 12.0;
const WIDEST_TRANSPOSE: f32 = 120.0;
const KEYS: f32 = 128.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Tail {
    #[default]
    NotReached,
    FadingOut,
    CrossingIntoTheNextLap,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Voice {
    playing: bool,
    first: u32,
    frames: u32,
    reverse: bool,
    loops: bool,
    travelled: u64,
    age: u16,
    transpose: f32,
    tail: Tail,
}

fn frames_of(sample: &Sample) -> u32 {
    u32::try_from(sample.frames().min(MOST_FRAMES)).unwrap_or(0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share of a region, between 0 and its length"
)]
fn frames_into(share: f32, frames: u32) -> u32 {
    (f64::from(share) * f64::from(frames)) as u32
}

fn trimmed((first, frames): (u32, u32), settings: &Settings) -> (u32, u32) {
    let from = frames_into(settings.start, frames).min(frames.saturating_sub(1));
    let to = frames_into(settings.end, frames).clamp(from.saturating_add(1), frames.max(1));
    (first.saturating_add(from), to - from)
}

fn turned_back(reversed: u64, number: usize) -> bool {
    u32::try_from(number)
        .ok()
        .and_then(|number| reversed.checked_shr(number))
        .is_some_and(|bits| bits & 1 == 1)
}

fn slice_number(pitch: f32) -> Option<usize> {
    let key = math::floor(pitch + 0.5) - f32::from(FIRST_SLICE_NOTE);
    (0.0..KEYS).contains(&key).then(|| math::to_usize(key))
}

fn slice(pitch: f32, slices: &[u32], frames: u32) -> Option<(u32, u32)> {
    let number = slice_number(pitch)?;
    if slices.is_empty() {
        return (number == 0).then_some((0, frames));
    }
    let last = frames.saturating_sub(1);
    let first = (*slices.get(number)?).min(last);
    let end = slices.get(number + 1).copied().unwrap_or(frames);
    Some((first, end.saturating_sub(first).clamp(1, frames - first)))
}

fn ratio(semitones: f32) -> f32 {
    let semitones = if semitones.is_finite() {
        semitones.clamp(-WIDEST_TRANSPOSE, WIDEST_TRANSPOSE)
    } else {
        0.0
    };
    math::exp2(semitones / SEMITONES_PER_OCTAVE)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a rate of at most ten octaves either way, in 32.32 fixed point"
)]
fn fixed(rate: f32) -> u64 {
    (f64::from(rate) * ONE_FRAME) as u64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a share between 0 and 1"
)]
fn share(part: u64, whole: u64) -> f32 {
    (part as f64 / whole.max(1) as f64).min(1.0) as f32
}

fn fraction(position: i64) -> f32 {
    let bits = usize::try_from((position & FRACTION_MASK) >> 8).unwrap_or(0);
    math::from_usize(bits) / 16_777_216.0
}

fn read(kernel: &Kernel, sample: &Sample, position: i64, rate: f32) -> (f32, f32) {
    kernel.read(sample, position >> FRACTION_BITS, fraction(position), rate)
}

impl Voice {
    pub(crate) fn start(&mut self, pitch: f32, playing: &SampleInit, settings: &Settings) {
        *self = Self::default();
        let frames = frames_of(&playing.sample);
        if frames == 0 {
            return;
        }
        let (part, transpose, turned) = match playing.mode {
            SampleMode::Pitched { root } => (Some((0, frames)), pitch - f32::from(root), false),
            SampleMode::Sliced => (
                slice(pitch, &playing.slices, frames),
                0.0,
                slice_number(pitch).is_some_and(|number| turned_back(playing.reversed, number)),
            ),
        };
        if let Some(part) = part {
            let (first, frames) = trimmed(part, settings);
            *self = Self {
                playing: true,
                first,
                frames,
                reverse: settings.reverse != turned,
                loops: !playing.mode.plays_to_the_end(),
                transpose,
                ..Self::default()
            };
        }
    }

    pub(crate) fn move_to(&mut self, pitch: f32, mode: SampleMode) {
        if let SampleMode::Pitched { root } = mode
            && self.playing
        {
            self.transpose = pitch - f32::from(root);
        }
    }

    pub(crate) fn render(
        &mut self,
        kernel: &Kernel,
        sample: &Sample,
        from: &Settings,
        to: &Settings,
        out: &mut Stereo,
    ) -> bool {
        let frames = frames_of(sample);
        if !self.playing || frames == 0 {
            *self = Self::default();
            return false;
        }
        self.first = self.first.min(frames - 1);
        self.frames = self.frames.clamp(1, frames - self.first);
        let length = u64::from(self.frames) << FRACTION_BITS;
        let looped = to.looped && self.loops;
        let mut rate = Ramp::new(self.rate(from), self.rate(to), out.l.len());
        for (left, right) in out.l.iter_mut().zip(out.r.iter_mut()) {
            let now = rate.advance();
            let step = fixed(now);
            let fade = u64::from(FADE_FRAMES).saturating_mul(step).clamp(1, length / 4);
            let body = length - fade;
            self.reach_tail(body, looped);
            if self.travelled >= length {
                if self.tail != Tail::CrossingIntoTheNextLap {
                    *self = Self::default();
                    return false;
                }
                let past_the_end = self.travelled - length;
                self.travelled = fade + past_the_end.checked_rem(body).unwrap_or(0);
                self.tail = Tail::NotReached;
                self.reach_tail(body, looped);
            }
            let (mut l, mut r) = read(kernel, sample, self.position(self.travelled), now);
            let mut gain = self.rise();
            match self.tail {
                Tail::NotReached => {}
                Tail::FadingOut => gain *= share(length - self.travelled, fade),
                Tail::CrossingIntoTheNextLap => {
                    let into_next = self.travelled.saturating_sub(body);
                    let (next_l, next_r) = read(kernel, sample, self.position(into_next), now);
                    let along = share(into_next, fade);
                    l = math::lerp(l, next_l, along);
                    r = math::lerp(r, next_r, along);
                }
            }
            *left = l * gain;
            *right = r * gain;
            self.travelled = self.travelled.saturating_add(step);
        }
        true
    }

    pub(crate) fn position_now(&self) -> Option<u32> {
        if !self.playing {
            return None;
        }
        let along =
            u32::try_from(self.travelled >> FRACTION_BITS).unwrap_or(u32::MAX).min(self.frames);
        Some(if self.reverse {
            self.first.saturating_add(self.frames.saturating_sub(along).saturating_sub(1))
        } else {
            self.first.saturating_add(along)
        })
    }

    fn rate(&self, settings: &Settings) -> f32 {
        ratio(self.transpose + settings.pitch_semitones)
    }

    fn reach_tail(&mut self, body: u64, looped: bool) {
        if self.tail == Tail::NotReached && self.travelled >= body {
            self.tail = if looped { Tail::CrossingIntoTheNextLap } else { Tail::FadingOut };
        }
    }

    fn rise(&mut self) -> f32 {
        if self.age >= FADE_FRAMES {
            return 1.0;
        }
        self.age += 1;
        f32::from(self.age) / f32::from(FADE_FRAMES)
    }

    fn position(&self, travelled: u64) -> i64 {
        let travelled = i64::try_from(travelled).unwrap_or(i64::MAX);
        let first = i64::from(self.first) << FRACTION_BITS;
        if self.reverse {
            let last = first + ((i64::from(self.frames) - 1) << FRACTION_BITS);
            last.saturating_sub(travelled)
        } else {
            first.saturating_add(travelled)
        }
    }
}
