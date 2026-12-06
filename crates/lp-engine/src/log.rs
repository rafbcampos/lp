use alloc::vec;
use alloc::vec::Vec;

use lp_module::Limits;

use crate::Engine;
use crate::command::Command;

const MAGIC: [u8; 4] = *b"LPCL";
const VERSION: u16 = 1;

pub const QUANTUM: usize = 128;

const REPLY_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub frame: u64,
    pub records: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandLog {
    pub frames: u64,
    entries: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogError {
    NotALog,
    UnsupportedVersion(u16),
    Truncated,
    OutOfOrder,
}

impl core::fmt::Display for LogError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotALog => f.write_str("not a command log"),
            Self::UnsupportedVersion(version) => {
                write!(f, "command log version {version} is not supported")
            }
            Self::Truncated => f.write_str("command log is cut short"),
            Self::OutOfOrder => f.write_str("command log entries are out of order"),
        }
    }
}

impl core::error::Error for LogError {}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rendered {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub replies: Vec<u8>,
}

impl CommandLog {
    #[must_use]
    pub fn new(frames: u64) -> Self {
        Self { frames, entries: Vec::new() }
    }

    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn at(&mut self, frame: u64, commands: &[Command]) -> &mut Self {
        let mut records = Vec::new();
        for command in commands {
            command.encode(&mut records);
        }
        self.records_at(frame, records)
    }

    pub fn records_at(&mut self, frame: u64, records: Vec<u8>) -> &mut Self {
        let index = self.entries.partition_point(|entry| entry.frame <= frame);
        self.entries.insert(index, Entry { frame, records });
        self
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&0_u16.to_le_bytes());
        bytes.extend_from_slice(&self.frames.to_le_bytes());
        for entry in &self.entries {
            let Ok(len) = u32::try_from(entry.records.len()) else { continue };
            bytes.extend_from_slice(&entry.frame.to_le_bytes());
            bytes.extend_from_slice(&len.to_le_bytes());
            bytes.extend_from_slice(&entry.records);
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, LogError> {
        let (magic, rest) = bytes.split_first_chunk::<4>().ok_or(LogError::Truncated)?;
        if *magic != MAGIC {
            return Err(LogError::NotALog);
        }
        let (version, rest) = rest.split_first_chunk::<2>().ok_or(LogError::Truncated)?;
        let version = u16::from_le_bytes(*version);
        if version != VERSION {
            return Err(LogError::UnsupportedVersion(version));
        }
        let (_reserved, rest) = rest.split_first_chunk::<2>().ok_or(LogError::Truncated)?;
        let (frames, mut rest) = rest.split_first_chunk::<8>().ok_or(LogError::Truncated)?;
        let mut log = Self::new(u64::from_le_bytes(*frames));
        while !rest.is_empty() {
            let (frame, after) = rest.split_first_chunk::<8>().ok_or(LogError::Truncated)?;
            let (len, after) = after.split_first_chunk::<4>().ok_or(LogError::Truncated)?;
            let len = usize::try_from(u32::from_le_bytes(*len)).map_err(|_| LogError::Truncated)?;
            let (records, after) = after.split_at_checked(len).ok_or(LogError::Truncated)?;
            let frame = u64::from_le_bytes(*frame);
            if log.entries.last().is_some_and(|previous| previous.frame > frame) {
                return Err(LogError::OutOfOrder);
            }
            log.entries.push(Entry { frame, records: records.to_vec() });
            rest = after;
        }
        Ok(log)
    }

    #[must_use]
    pub fn replay(&self, limits: &Limits) -> Rendered {
        let (mut control, mut audio) = Engine::new(limits);
        let mut rendered = Rendered::default();
        let mut left = [0.0_f32; QUANTUM];
        let mut right = [0.0_f32; QUANTUM];
        let mut replies = vec![0_u8; REPLY_BYTES];
        let mut entries = self.entries.iter().peekable();
        let mut frame = 0_u64;
        while frame < self.frames {
            while let Some(entry) = entries.next_if(|entry| entry.frame <= frame) {
                control.push(&entry.records);
            }
            let remaining = usize::try_from(self.frames - frame).unwrap_or(usize::MAX);
            let count = remaining.min(QUANTUM);
            let (Some(chunk_left), Some(chunk_right)) =
                (left.get_mut(..count), right.get_mut(..count))
            else {
                break;
            };
            audio.process(chunk_left, chunk_right);
            rendered.left.extend_from_slice(chunk_left);
            rendered.right.extend_from_slice(chunk_right);
            loop {
                let written = control.drain(&mut replies);
                if written == 0 {
                    break;
                }
                rendered.replies.extend(replies.iter().take(written));
            }
            frame += u64::try_from(count).unwrap_or(u64::MAX);
        }
        rendered
    }
}
