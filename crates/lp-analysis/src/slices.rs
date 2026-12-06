pub const MAX_SLICES: usize = 64;

const MOST_PARTS: u64 = 64;
const FRAMES_PER_TICK_AT_ONE_CBPM: u64 = 300_000;

#[must_use]
pub fn equal_slices(frames: u32, parts: u8) -> Vec<u32> {
    let parts = u64::from(parts).clamp(1, MOST_PARTS);
    let mut slices: Vec<u32> =
        (0..parts).map_while(|part| u32::try_from(part * u64::from(frames) / parts).ok()).collect();
    slices.dedup();
    slices
}

#[must_use]
pub fn grid_slices(frames: u32, tempo_cbpm: u32, step_ticks: u16) -> Vec<u32> {
    let first_frame_of_step = |step: u64| {
        let scaled = step * u64::from(step_ticks) * FRAMES_PER_TICK_AT_ONE_CBPM;
        let whole = scaled.checked_div(u64::from(tempo_cbpm))?;
        let started = scaled.checked_rem(u64::from(tempo_cbpm))? != 0;
        u32::try_from(whole + u64::from(started)).ok()
    };
    let mut slices = vec![0];
    slices
        .extend((1..MOST_PARTS).map_while(first_frame_of_step).take_while(|frame| *frame < frames));
    slices.dedup();
    slices
}
