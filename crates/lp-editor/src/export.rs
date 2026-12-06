use std::sync::Arc;

use lp_engine::reply::{self, Reply};
use lp_engine::{Audio, Control, Engine, Limits, TICK_RATE_DIVISOR};
use lp_model::{PatternId, Project};

use crate::diff::{self, OfflineSong};
use crate::protocol::{ExportStatus, SongId};

const QUANTUM: usize = 128;
const QUANTA_PER_STEP: usize = 64;
const SETTLING_QUANTA: usize = 16;
const REPLY_BYTES: usize = 4_096;
const CHANNELS: u16 = 2;
const BYTES_PER_SAMPLE: u16 = 3;
const HEADER_BYTES_AFTER_SIZE: u32 = 36;
const PCM: u16 = 1;
const FULL_SCALE: f64 = 8_388_607.0;
const WHOLE_NUMBERS_IN_THE_LOW_BITS: f64 = 6_755_399_441_055_744.0;

#[derive(Debug)]
pub(crate) struct Export {
    song: SongId,
    pub(crate) run: u32,
    pub(crate) name: String,
    control: Control,
    audio: Audio,
    song_frames: u64,
    frames: u64,
    ended: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    More(Vec<u8>),
    Finished { bytes: Vec<u8>, header: Vec<u8> },
    TooLong,
}

fn frame_bytes() -> u16 {
    CHANNELS * BYTES_PER_SAMPLE
}

fn data_bytes(frames: u64) -> Option<u32> {
    let bytes = u32::try_from(frames.checked_mul(u64::from(frame_bytes()))?).ok()?;
    bytes.checked_add(HEADER_BYTES_AFTER_SIZE)?;
    Some(bytes)
}

fn song_frames(project: &Project) -> u64 {
    let ticks = u128::from(project.length_ticks());
    let frames = ticks * u128::from(TICK_RATE_DIVISOR) / u128::from(project.tempo_cbpm.max(1));
    u64::try_from(frames).unwrap_or(u64::MAX)
}

fn header(data: u32) -> Vec<u8> {
    let rate = lp_module::SAMPLE_RATE;
    let mut out = b"RIFF".to_vec();
    out.extend((data + HEADER_BYTES_AFTER_SIZE).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(PCM.to_le_bytes());
    out.extend(CHANNELS.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * u32::from(frame_bytes())).to_le_bytes());
    out.extend(frame_bytes().to_le_bytes());
    out.extend((BYTES_PER_SAMPLE * 8).to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out
}

fn pcm24(sample: f32) -> [u8; 3] {
    let scaled = f64::from(sample.clamp(-1.0, 1.0)) * FULL_SCALE;
    let [low, middle, high, ..] = (scaled + WHOLE_NUMBERS_IN_THE_LOW_BITS).to_bits().to_le_bytes();
    [low, middle, high]
}

pub(crate) fn fits(project: &Project) -> bool {
    data_bytes(song_frames(project)).is_some()
}

impl Export {
    pub(crate) fn start(
        song: SongId,
        run: u32,
        name: String,
        doc: &Arc<Project>,
        first: PatternId,
        samples: &[u8],
    ) -> Self {
        let (control, audio) = Engine::new(&Limits::FULL);
        let mut export = Self {
            song,
            run,
            name,
            control,
            audio,
            song_frames: song_frames(doc),
            frames: 0,
            ended: false,
        };
        let OfflineSong { setup, play } = diff::offline_song(doc, first, run);
        export.control.push(samples);
        export.control.push(&setup);
        while !export.control.is_settled() {
            export.quantum();
        }
        for _ in 0..SETTLING_QUANTA {
            export.quantum();
        }
        export.control.push(&play);
        export
    }

    pub(crate) fn status(&self) -> ExportStatus {
        let share = (self.frames.saturating_mul(100) / self.song_frames.max(1)).min(99);
        let percent = if self.ended { 100 } else { u8::try_from(share).unwrap_or(99) };
        ExportStatus::Rendering { song: self.song, percent, ringing: self.ended }
    }

    pub(crate) fn step(&mut self) -> Step {
        let mut bytes = Vec::with_capacity(QUANTA_PER_STEP * QUANTUM * usize::from(frame_bytes()));
        for _ in 0..QUANTA_PER_STEP {
            let (left, right) = self.quantum();
            for (left, right) in left.into_iter().zip(right) {
                bytes.extend(pcm24(left));
                bytes.extend(pcm24(right));
            }
            self.frames += u64::try_from(QUANTUM).unwrap_or(u64::MAX);
            let Some(data) = data_bytes(self.frames) else { return Step::TooLong };
            if self.ended && self.audio.is_silent() {
                return Step::Finished { bytes, header: header(data) };
            }
        }
        Step::More(bytes)
    }

    fn quantum(&mut self) -> ([f32; QUANTUM], [f32; QUANTUM]) {
        let (mut left, mut right) = ([0.0; QUANTUM], [0.0; QUANTUM]);
        self.audio.process(&mut left, &mut right);
        let run = self.run;
        let mut replies = [0; REPLY_BYTES];
        loop {
            let written = self.control.drain(&mut replies);
            if written == 0 {
                return (left, right);
            }
            self.ended |= reply::decode(replies.get(..written).unwrap_or(&[]))
                .any(|reply| matches!(reply, Reply::SongEnded(ended) if { ended.run } == run));
        }
    }
}
