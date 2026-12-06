use lp_engine::TICK_RATE_DIVISOR;
use lp_model::Swing;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    pub(crate) step_ticks: u16,
    pub(crate) steps: u16,
    pub(crate) swing: Swing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) step: u16,
    pub(crate) offset_ticks: i16,
}

pub(crate) fn latency_ticks(frames: u32, tempo_cbpm: u32) -> i64 {
    i64::from(frames) * i64::from(tempo_cbpm) / i64::from(TICK_RATE_DIVISOR)
}

pub(crate) fn place(sounded: i64, grid: Grid, amount: u8) -> Option<Placement> {
    let step_ticks = i64::from(grid.step_ticks);
    let length = step_ticks * i64::from(grid.steps);
    if length == 0 {
        return None;
    }
    let half = step_ticks / 2;
    let position = grid.swing.unwarp(sounded).rem_euclid(length);
    let nearest = (position + half) / step_ticks;
    let distance = position - nearest * step_ticks;
    let kept = distance * i64::from(100 - amount.min(100)) / 100;
    Some(Placement {
        step: u16::try_from(nearest % i64::from(grid.steps)).ok()?,
        offset_ticks: i16::try_from(kept.clamp(-half, half)).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use lp_model::StepDiv;

    use super::*;

    const SIXTEENTHS: Grid = Grid {
        step_ticks: 240,
        steps: 16,
        swing: Swing { interval: StepDiv::Sixteenth, delay_ticks: 0 },
    };

    fn placed(sounded: i64, grid: Grid, amount: u8) -> (u16, i16) {
        place(sounded, grid, amount).map_or((u16::MAX, 0), |p| (p.step, p.offset_ticks))
    }

    #[test]
    fn quantise_amount_scales_the_distance_to_the_nearest_step() {
        let cases = [
            (0, (0, 0), (0, 0), (0, 0)),
            (250, (1, 10), (1, 5), (1, 0)),
            (230, (1, -10), (1, -5), (1, 0)),
            (359, (1, 119), (1, 59), (1, 0)),
            (360, (2, -120), (2, -60), (2, 0)),
            (3_839, (0, -1), (0, 0), (0, 0)),
            (3_720, (0, -120), (0, -60), (0, 0)),
            (3_719, (15, 119), (15, 59), (15, 0)),
        ];
        for (tick, raw, halfway, full) in cases {
            assert_eq!(placed(tick, SIXTEENTHS, 0), raw, "{tick}");
            assert_eq!(placed(tick, SIXTEENTHS, 50), halfway, "{tick}");
            assert_eq!(placed(tick, SIXTEENTHS, 100), full, "{tick}");
        }
    }

    #[test]
    fn positions_wrap_into_the_clip_in_both_directions() {
        assert_eq!(placed(3_840 * 7 + 480, SIXTEENTHS, 100), (2, 0));
        assert_eq!(placed(-20, SIXTEENTHS, 0), (0, -20));
        assert_eq!(placed(-220, SIXTEENTHS, 0), (15, 20));
        let five_steps = Grid { steps: 5, ..SIXTEENTHS };
        assert_eq!(placed(240 * 7, five_steps, 100), (2, 0));
    }

    #[test]
    fn a_note_played_on_the_swung_grid_lands_exactly_on_its_step() {
        let swung =
            Grid { swing: Swing { interval: StepDiv::Sixteenth, delay_ticks: 80 }, ..SIXTEENTHS };
        for step in 0..16 {
            let sounded = swung.swing.warp(i64::from(step) * 240);
            assert_eq!(placed(sounded, swung, 0), (step, 0));
        }
        assert_eq!(placed(240, SIXTEENTHS, 0), (1, 0));
        assert_eq!(placed(240, swung, 0), (1, -60));
    }

    #[test]
    fn triplet_grids_quantise_to_triplets() {
        let triplets = Grid { step_ticks: 320, steps: 12, ..SIXTEENTHS };
        assert_eq!(placed(650, triplets, 100), (2, 0));
        assert_eq!(placed(650, triplets, 0), (2, 10));
    }

    #[test]
    fn an_empty_grid_places_nothing() {
        assert_eq!(place(100, Grid { steps: 0, ..SIXTEENTHS }, 100), None);
    }

    #[test]
    fn latency_converts_frames_at_the_tempo() {
        assert_eq!(latency_ticks(24_000, 12_000), 960);
        assert_eq!(latency_ticks(0, 12_000), 0);
        assert_eq!(latency_ticks(4_800, 24_000), 384);
    }
}
