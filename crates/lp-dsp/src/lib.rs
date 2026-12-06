#![no_std]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing))]

extern crate alloc;

pub mod adsr;
pub mod biquad;
pub mod delay;
pub mod ladder;
pub mod math;
pub mod noise;
pub mod osc;
pub mod oversample;
pub mod phasor;
pub mod pitch;
#[cfg(feature = "program")]
pub mod program;
pub mod quiet;
pub mod ramp;
pub mod shape;
pub mod svf;
