#![cfg_attr(not(feature = "schema"), no_std)]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

mod audio;
mod bank;
mod chain;
mod chance;
mod clip;
#[cfg(test)]
mod clip_reference;
pub mod command;
mod control;
mod frames;
pub mod ids;
mod instrument;
mod limiter;
pub mod log;
mod modulation;
pub mod params;
mod place;
mod pool;
pub mod probe;
mod rack;
mod record;
pub mod registry;
pub mod reply;
mod schedule;
mod shell_filter;
mod song;
mod timing;
mod tone;
mod voices;

pub use audio::Audio;
pub use audio::HIGH_LOAD;
pub use control::Control;
pub use lp_module::Limits;
pub use modulation::MOD_SLOTS;
pub use record::HEADER_BYTES;
pub use registry::{module, module_number, modules};

pub const SUB_BLOCK: usize = lp_module::MAX_SUB_BLOCK;

pub const TICK_RATE_DIVISOR: u32 = 300_000;

include!("worklet_memory.rs");

const MESSAGE_QUEUE: usize = 1024;
const REPLY_QUEUE: usize = 512;
const REPLIES_KEPT_FOR_NOTES: usize = 256;
const GARBAGE_QUEUE: usize = 4096;

#[derive(Debug)]
pub struct Engine;

impl Engine {
    #[must_use]
    #[expect(
        clippy::new_ret_no_self,
        reason = "an engine exists only as its two halves, which live on different threads"
    )]
    pub fn new(limits: &Limits) -> (Control, Audio) {
        let (command_tx, command_rx) = rtrb::RingBuffer::new(MESSAGE_QUEUE);
        let (garbage_tx, garbage_rx) = rtrb::RingBuffer::new(GARBAGE_QUEUE);
        let (reply_tx, reply_rx) = rtrb::RingBuffer::new(REPLY_QUEUE);
        (
            Control::new(limits, command_tx, reply_rx, garbage_rx),
            Audio::new(*limits, command_rx, reply_tx, garbage_tx),
        )
    }
}
