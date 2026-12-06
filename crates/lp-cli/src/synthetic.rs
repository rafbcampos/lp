use lp_engine::command::{self, Command, SampleBegin, SampleId, SampleReady};
use lp_engine::log::CommandLog;

const LOUDEST: f32 = 0.9;
const LOWEST_STEP: f32 = 0.004;
const STEP_BETWEEN_BURSTS: f32 = 0.0015;
const DECAY_OVER_A_BURST: f32 = 1.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Bursts {
    pub channels: u8,
    pub pcm: Vec<f32>,
    pub starts: Vec<u32>,
}

fn wave(phase: f32) -> f32 {
    4.0 * phase * (1.0 - phase.abs())
}

fn turned(phase: f32, step: f32) -> f32 {
    let next = phase + step;
    if next >= 1.0 { next - 2.0 } else { next }
}

#[must_use]
pub fn bursts(count: u16, frames: u16, stereo: bool) -> Bursts {
    let fall = 1.0 - DECAY_OVER_A_BURST / f32::from(frames.max(1));
    let mut pcm = Vec::new();
    for burst in 0..count {
        let step = LOWEST_STEP + STEP_BETWEEN_BURSTS * f32::from(burst);
        let (mut left, mut right, mut level) = (0.0, 0.5, LOUDEST);
        for _ in 0..frames {
            pcm.push(level * wave(left));
            if stereo {
                pcm.push(level * wave(right));
            }
            left = turned(left, step);
            right = turned(right, step);
            level *= fall;
        }
    }
    let starts = (0..count).map(|burst| u32::from(burst) * u32::from(frames)).collect();
    Bursts { channels: if stereo { 2 } else { 1 }, pcm, starts }
}

impl Bursts {
    pub fn load(&self, log: &mut CommandLog, frame: u64, sample: SampleId) {
        let per_frame = usize::from(self.channels);
        let frames = u32::try_from(self.pcm.len() / per_frame).unwrap_or(u32::MAX);
        let begin = SampleBegin { sample, frames, channels: self.channels };
        log.at(frame, &[Command::SampleBegin(begin)]);
        let chunks = self.pcm.chunks(command::SAMPLE_CHUNK_FRAMES * per_frame);
        for (first, chunk) in (0..frames).step_by(command::SAMPLE_CHUNK_FRAMES).zip(chunks) {
            let mut record = Vec::new();
            command::sample_chunk(&mut record, sample, first, self.channels, chunk);
            log.records_at(frame, record);
        }
        log.at(frame, &[Command::SampleReady(SampleReady { sample })]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rising_crossings(signal: &[f32]) -> usize {
        signal.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
    }

    #[test]
    fn each_burst_is_higher_than_the_one_before_and_dies_away() {
        let made = bursts(4, 4_800, false);
        assert_eq!((made.channels, made.pcm.len()), (1, 19_200));
        assert_eq!(made.starts, [0, 4_800, 9_600, 14_400]);
        assert!(made.pcm.iter().all(|x| x.abs() <= LOUDEST));
        let cycles: Vec<usize> = made.pcm.chunks(4_800).map(rising_crossings).collect();
        assert!(cycles.windows(2).all(|pair| pair[1] > pair[0] + 2), "{cycles:?}");
        for burst in made.pcm.chunks(4_800) {
            let peak = |part: &[f32]| part.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
            assert!(peak(&burst[..600]) > 0.8 && peak(&burst[4_200..]) < 0.3);
        }
    }

    #[test]
    fn the_two_sides_of_a_stereo_burst_differ() {
        let made = bursts(1, 1_000, true);
        assert_eq!((made.channels, made.pcm.len()), (2, 2_000));
        assert!(made.pcm.chunks(2).any(|frame| (frame[0] - frame[1]).abs() > 0.5));
    }

    #[test]
    fn a_sample_is_logged_in_records_small_enough_for_one_web_batch() {
        let made = bursts(3, 2_000, true);
        let mut log = CommandLog::new(0);
        made.load(&mut log, 7, SampleId(4));
        assert!(log.entries().iter().all(|entry| entry.frame == 7 && entry.records.len() <= 8_188));
        let mut whole = Vec::new();
        command::sample(&mut whole, SampleId(4), 2, &made.pcm);
        let logged: Vec<u8> =
            log.entries().iter().flat_map(|entry| entry.records.clone()).collect();
        assert_eq!(logged, whole);
    }
}
