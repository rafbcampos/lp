use lp_analysis::{MAX_SLICES, equal_slices, grid_slices};
use proptest::prelude::*;

#[test]
fn equal_slices_divide_the_sample_evenly() {
    let cases: [(u32, u8, &[u32]); 7] = [
        (48_000, 4, &[0, 12_000, 24_000, 36_000]),
        (10, 3, &[0, 3, 6]),
        (48_000, 1, &[0]),
        (48_000, 0, &[0]),
        (0, 8, &[0]),
        (3, 8, &[0, 1, 2]),
        (u32::MAX, 2, &[0, u32::MAX / 2]),
    ];
    for (frames, parts, expected) in cases {
        assert_eq!(equal_slices(frames, parts), expected, "{frames} frames in {parts}");
    }
}

#[test]
fn equal_slices_stop_at_the_most_a_sample_can_have() {
    let slices = equal_slices(640_000, 200);
    assert_eq!(slices.len(), MAX_SLICES);
    assert_eq!(slices.last(), Some(&630_000));
}

#[test]
fn grid_slices_fall_where_the_engine_reaches_each_step() {
    let cases: [(u32, u32, u16, &[u32]); 8] = [
        (48_000, 12_000, 240, &[0, 6_000, 12_000, 18_000, 24_000, 30_000, 36_000, 42_000]),
        (96_000, 12_000, 960, &[0, 24_000, 48_000, 72_000]),
        (24_000, 12_000, 960, &[0]),
        (24_001, 12_000, 960, &[0, 24_000]),
        (20_000, 9_000, 240, &[0, 8_000, 16_000]),
        (20_000, 13_333, 240, &[0, 5_401, 10_801, 16_201]),
        (48_000, 0, 240, &[0]),
        (48_000, 12_000, 0, &[0]),
    ];
    for (frames, tempo_cbpm, step_ticks, expected) in cases {
        assert_eq!(
            grid_slices(frames, tempo_cbpm, step_ticks),
            expected,
            "{frames} frames at {tempo_cbpm} every {step_ticks}"
        );
    }
}

#[test]
fn grid_slices_stop_at_the_most_a_sample_can_have() {
    let slices = grid_slices(2_880_000, 12_000, 240);
    assert_eq!(slices.len(), MAX_SLICES);
    assert_eq!(slices.last(), Some(&378_000));
}

proptest! {
    #[test]
    fn a_grid_slice_is_the_first_frame_of_its_tick(
        frames in 0_u32..=2_880_000,
        tempo_cbpm in 2_000_u32..=30_000,
        step_ticks in 1_u16..=3_840,
    ) {
        let slices = grid_slices(frames, tempo_cbpm, step_ticks);
        prop_assert_eq!(slices[0], 0);
        for (step, frame) in (0_u64..).zip(&slices) {
            let tick = step * u64::from(step_ticks);
            let frame = u64::from(*frame);
            prop_assert!(frame == 0 || frame < u64::from(frames));
            prop_assert_eq!(frame * u64::from(tempo_cbpm) / 300_000, tick);
            prop_assert!(frame == 0 || (frame - 1) * u64::from(tempo_cbpm) / 300_000 < tick);
        }
    }

    #[test]
    fn equal_slices_ascend_from_zero_inside_the_sample(frames in any::<u32>(), parts in any::<u8>()) {
        let slices = equal_slices(frames, parts);
        prop_assert_eq!(slices[0], 0);
        prop_assert!(slices.len() <= MAX_SLICES);
        prop_assert!(slices.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(slices.iter().all(|slice| *slice == 0 || *slice < frames));
    }
}
