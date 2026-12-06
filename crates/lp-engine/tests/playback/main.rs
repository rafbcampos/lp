mod chance;
mod load;
mod meter;
mod mixer;
mod modulation;
mod moves;
mod pins;
mod post;
mod real_time;
mod recording;
mod regressions;
mod sampler;
mod sequencer;
mod song;
mod stages;
mod struck;
mod support;

use assert_no_alloc::AllocDisabler;

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;
