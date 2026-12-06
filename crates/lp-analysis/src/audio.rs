pub const SAMPLE_RATE: u32 = 48_000;
pub const MAX_FRAMES: usize = 60 * 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channels {
    Mono,
    Stereo,
}

impl Channels {
    #[must_use]
    pub const fn count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }

    pub(crate) const fn count_byte(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }

    pub(crate) const fn of(count: usize) -> Option<Self> {
        match count {
            1 => Some(Self::Mono),
            2 => Some(Self::Stereo),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaggedFrames;

#[derive(Clone, Debug, PartialEq)]
pub struct Audio {
    channels: Channels,
    samples: Vec<f32>,
}

impl Audio {
    pub fn new(channels: Channels, interleaved: Vec<f32>) -> Result<Self, RaggedFrames> {
        if interleaved.len().is_multiple_of(channels.count()) {
            Ok(Self { channels, samples: interleaved })
        } else {
            Err(RaggedFrames)
        }
    }

    #[must_use]
    pub fn channels(&self) -> Channels {
        self.channels
    }

    #[must_use]
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    #[must_use]
    pub fn into_samples(self) -> Vec<f32> {
        self.samples
    }

    #[must_use]
    pub fn frame_count(&self) -> usize {
        self.samples.len() / self.channels.count()
    }

    pub(crate) fn frames(&self) -> impl ExactSizeIterator<Item = &[f32]> {
        self.samples.chunks_exact(self.channels.count())
    }
}
