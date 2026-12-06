use alloc::sync::Arc;
use alloc::vec::Vec;

/// Most slices one sampler instrument may have.
pub const MAX_SLICES: usize = 64;

/// The note that plays the first slice of a sample in [`SampleMode::Sliced`].
pub const FIRST_SLICE_NOTE: u8 = 36;

/// Recorded audio a source plays: interleaved 32-bit float PCM at the engine
/// rate behind a shared pointer, so a copy costs nothing and every copy reads
/// the same audio. The engine fills the buffer before it wraps it, so the
/// audio a `Sample` holds never changes.
#[derive(Clone)]
pub struct Sample {
    pcm: Arc<Vec<f32>>,
    channels: u8,
}

impl Sample {
    /// Wraps interleaved PCM of one or two channels. Returns `None` for any
    /// other channel count, or when `pcm` does not hold whole frames.
    #[must_use]
    pub fn new(pcm: Arc<Vec<f32>>, channels: u8) -> Option<Self> {
        let whole_frames =
            (1..=2).contains(&channels) && pcm.len().is_multiple_of(usize::from(channels));
        whole_frames.then_some(Self { pcm, channels })
    }

    /// Number of frames.
    #[must_use]
    pub fn frames(&self) -> usize {
        self.pcm.len().checked_div(usize::from(self.channels)).unwrap_or(0)
    }

    /// Number of channels: 1 or 2.
    #[must_use]
    pub fn channels(&self) -> u8 {
        self.channels
    }

    /// The interleaved values, `channels` per frame.
    #[must_use]
    pub fn interleaved(&self) -> &[f32] {
        &self.pcm
    }

    /// The left and right value of frame `index`. A mono sample gives the
    /// same value on both sides; a frame the sample does not have is silence.
    #[must_use]
    pub fn frame(&self, index: usize) -> (f32, f32) {
        let value = |at: Option<usize>| at.and_then(|at| self.pcm.get(at)).copied().unwrap_or(0.0);
        if self.channels == 1 {
            let both = value(Some(index));
            (both, both)
        } else {
            let left = index.checked_mul(2);
            (value(left), value(left.and_then(|left| left.checked_add(1))))
        }
    }

    /// Whether both read the same buffer, so neither holds audio the other
    /// lacks.
    #[must_use]
    pub fn is_same_audio(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.pcm, &other.pcm)
    }
}

impl core::fmt::Debug for Sample {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Sample")
            .field("frames", &self.frames())
            .field("channels", &self.channels)
            .finish_non_exhaustive()
    }
}

/// How a sampler turns notes into playback of its sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleMode {
    /// The note transposes the sample from `root`, the note that plays it at
    /// its recorded pitch, by changing the playback rate. The gate ends the
    /// note, through the shell's envelope.
    Pitched {
        /// MIDI note number that plays the sample as recorded.
        root: u8,
    },
    /// Note [`FIRST_SLICE_NOTE`] + n plays slice n once, to its end,
    /// whatever the gate; other notes are silent. A sample with one slice
    /// is a one-shot on note [`FIRST_SLICE_NOTE`], as a kit row plays it.
    Sliced,
}

impl SampleMode {
    /// Whether a note plays to its end whatever the gate.
    #[must_use]
    pub const fn plays_to_the_end(self) -> bool {
        matches!(self, Self::Sliced)
    }
}

/// What a sampler source plays, handed to it when its shared state is built.
#[derive(Debug, Clone)]
pub struct SampleInit {
    /// The audio.
    pub sample: Sample,
    /// How notes play it.
    pub mode: SampleMode,
    /// Frame at which each slice starts, ascending, at most [`MAX_SLICES`].
    /// A slice ends where the next starts; the last ends with the sample.
    /// Empty means one slice, the whole sample.
    pub slices: Arc<[u32]>,
    /// Bit n set plays slice n backwards, against the source's own
    /// direction, so one slice of a loop can be reversed alone.
    pub reversed: u64,
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    fn pcm(values: &[f32]) -> Arc<Vec<f32>> {
        Arc::new(values.to_vec())
    }

    #[test]
    fn a_sample_holds_whole_frames_of_one_or_two_channels() {
        let six = pcm(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]);
        assert_eq!(Sample::new(six.clone(), 1).map(|sample| sample.frames()), Some(6));
        assert_eq!(Sample::new(six.clone(), 2).map(|sample| sample.frames()), Some(3));
        assert!(Sample::new(six.clone(), 0).is_none());
        assert!(Sample::new(six, 3).is_none());
        assert!(Sample::new(pcm(&[0.1, 0.2, 0.3]), 2).is_none());
        assert_eq!(Sample::new(pcm(&[]), 2).map(|sample| sample.frames()), Some(0));
    }

    #[test]
    fn mono_reads_the_same_on_both_sides_and_stereo_reads_its_own() {
        let four = pcm(&[0.1, 0.2, 0.3, 0.4]);
        let mono = Sample::new(four.clone(), 1).expect("whole frames");
        let stereo = Sample::new(four, 2).expect("whole frames");
        assert_eq!(mono.frame(2), (0.3, 0.3));
        assert_eq!(stereo.frame(1), (0.3, 0.4));
    }

    #[test]
    fn a_frame_the_sample_does_not_have_is_silence() {
        let four = pcm(&[0.1, 0.2, 0.3, 0.4]);
        let mono = Sample::new(four.clone(), 1).expect("whole frames");
        let stereo = Sample::new(four, 2).expect("whole frames");
        for index in [4, 5, usize::MAX / 2, usize::MAX] {
            assert_eq!(mono.frame(index), (0.0, 0.0), "{index}");
            assert_eq!(stereo.frame(index), (0.0, 0.0), "{index}");
        }
        assert_eq!(stereo.frame(2), (0.0, 0.0));
    }

    #[test]
    fn copies_share_one_buffer_and_know_it() {
        let eight = Arc::new(vec![0.5; 8]);
        let sample = Sample::new(eight.clone(), 2).expect("whole frames");
        let copy = sample.clone();
        assert!(copy.is_same_audio(&sample));
        assert!(!copy.is_same_audio(&Sample::new(pcm(&[0.5; 8]), 2).expect("whole frames")));
        assert_eq!(Arc::strong_count(&eight), 3);
        drop((sample, copy));
        assert_eq!(Arc::strong_count(&eight), 1);
    }

    #[test]
    fn only_slices_play_to_their_end() {
        assert!(SampleMode::Sliced.plays_to_the_end());
        assert!(!SampleMode::Pitched { root: 60 }.plays_to_the_end());
    }
}
