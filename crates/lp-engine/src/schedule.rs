use lp_module::Swing;

use crate::clip::{ClipData, ClipEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Laps {
    Before(i64),
    Pickup,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Window {
    pub(crate) from: i64,
    pub(crate) to: i64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Due<'a> {
    pub(crate) event: &'a ClipEvent,
    pub(crate) on: i64,
    pub(crate) off: i64,
    pub(crate) lap: i64,
}

pub(crate) fn due<'a>(
    clip: &'a ClipData,
    length: u32,
    swing: Swing,
    window: Window,
    laps: Laps,
    mut each: impl FnMut(Due<'a>),
) {
    if length == 0 {
        return;
    }
    let span = i64::from(length);
    let (from, to) = (swing.unwarp(window.from), swing.unwarp(window.to));
    let (mut lap, last, to) = match laps {
        Laps::Before(limit) => (from - from.rem_euclid(span), limit.saturating_sub(1), to),
        Laps::Pickup => (0, 0, to.min(0)),
    };
    let last = last.min(to.saturating_add(span).saturating_sub(1));
    while lap <= last {
        for event in clip.between(from.saturating_sub(lap), to.saturating_sub(lap), length) {
            let at = lap.saturating_add(i64::from({ event.note.tick }));
            let end = at.saturating_add(i64::from({ event.note.gate }));
            each(Due { event, on: swing.warp(at), off: swing.warp(end), lap });
        }
        lap = lap.saturating_add(span);
    }
}

pub(crate) fn has_picked_up(clip: &ClipData, length: u32, swing: Swing, now: i64) -> bool {
    let pickup = clip.between(i64::MIN, 0, length).first();
    pickup.is_some_and(|event| swing.warp(i64::from({ event.note.tick })) < now)
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use proptest::prelude::*;

    use super::*;
    use crate::clip::ClipBuilder;
    use crate::command::{ClipBegin, ClipId, ClipNote, InstrumentId, RowId};
    use crate::timing::Clock;

    const SUB_BLOCK: u32 = 16;

    fn clip_of(length: u32, ticks: &[i32]) -> ClipData {
        let mut builder = ClipBuilder::default();
        builder.begin(ClipBegin { clip: ClipId(0), length });
        for tick in ticks {
            builder.note(ClipNote {
                lane: RowId(0),
                pitch: 60,
                velocity: 100,
                tick: *tick,
                gate: 60,
                instrument: InstrumentId::NONE,
            });
        }
        builder.end().map(|(_, clip)| clip).expect("a clip was begun")
    }

    fn swing() -> impl Strategy<Value = Swing> {
        prop_oneof![
            Just(Swing::default()),
            (0_u16..=120).prop_map(|delay| Swing { interval: 240, delay }),
            (0_u16..=240).prop_map(|delay| Swing { interval: 480, delay }),
        ]
    }

    fn loops() -> impl Strategy<Value = (u32, Vec<i32>)> {
        let step = prop_oneof![Just(480_u32), Just(320), Just(240), Just(160), Just(120)];
        (step, 1_u32..20).prop_flat_map(|(step, steps)| {
            let length = step * steps;
            let half = i32::try_from(step / 2).expect("a short step");
            let end = i32::try_from(length).expect("a short clip") + half;
            (Just(length), prop::collection::vec(-half..end, 1..12))
        })
    }

    fn expected(length: u32, ticks: &[i32], swing: Swing, end: i64) -> Vec<i64> {
        let span = i64::from(length);
        let mut expected: Vec<i64> = ticks
            .iter()
            .map(|tick| i64::from(*tick))
            .filter(|tick| *tick < span)
            .flat_map(|tick| (0..=end / span + 1).map(move |lap| lap * span + tick))
            .map(|written| swing.warp(written))
            .filter(|sounding| (0..end).contains(sounding))
            .collect();
        expected.sort_unstable();
        expected
    }

    fn fired(clip: &ClipData, length: u32, swing: Swing, edges: &[i64], laps: Laps) -> Vec<i64> {
        let mut fired = Vec::new();
        for pair in edges.windows(2) {
            if let [from, to] = *pair {
                due(clip, length, swing, Window { from, to }, laps, |due| fired.push(due.on));
            }
        }
        fired.sort_unstable();
        fired
    }

    proptest! {
        #[test]
        fn every_event_fires_exactly_once_in_every_lap(
            (length, ticks) in loops(),
            swing in swing(),
            tempos in prop::collection::vec((4_000_u32..=24_000, 1_usize..400), 1..8),
        ) {
            let mut clock = Clock::new(12_000);
            let mut edges = Vec::from([0]);
            for (tempo, sub_blocks) in tempos {
                clock.set_tempo(tempo);
                for _ in 0..sub_blocks {
                    clock.advance(SUB_BLOCK);
                    edges.push(i64::try_from(clock.tick()).expect("a short run"));
                }
            }
            let end = edges.last().copied().unwrap_or(0);
            let clip = clip_of(length, &ticks);
            let always = Laps::Before(i64::MAX);
            prop_assert_eq!(
                fired(&clip, length, swing, &edges, always),
                expected(length, &ticks, swing, end)
            );
        }

        #[test]
        fn events_fire_once_however_long_the_windows_are(
            (length, ticks) in loops(),
            swing in swing(),
            spans in prop::collection::vec(0_i64..9_000, 1..20),
        ) {
            let mut edges = Vec::from([0]);
            for span in spans {
                edges.push(edges.last().copied().unwrap_or(0) + span);
            }
            let end = edges.last().copied().unwrap_or(0);
            let clip = clip_of(length, &ticks);
            let always = Laps::Before(i64::MAX);
            prop_assert_eq!(
                fired(&clip, length, swing, &edges, always),
                expected(length, &ticks, swing, end)
            );
        }

        #[test]
        fn a_pickup_is_every_event_before_the_first_lap_once(
            (length, ticks) in loops(),
            swing in swing(),
            spans in prop::collection::vec(1_i64..700, 1..20),
        ) {
            let mut edges = Vec::from([-2_000]);
            for span in spans {
                edges.push(edges.last().copied().unwrap_or(0) + span);
            }
            let end = edges.last().copied().unwrap_or(0);
            let clip = clip_of(length, &ticks);
            let mut expected: Vec<i64> = ticks
                .iter()
                .filter(|tick| **tick < 0)
                .map(|tick| swing.warp(i64::from(*tick)))
                .filter(|sounding| *sounding < end)
                .collect();
            expected.sort_unstable();
            prop_assert_eq!(fired(&clip, length, swing, &edges, Laps::Pickup), expected);
        }
    }

    #[test]
    fn laps_past_the_limit_do_not_sound_at_all() {
        let clip = clip_of(960, &[-120, 0, 480]);
        let edges: Vec<i64> = (0..40).map(|edge| edge * 100).collect();
        let before = fired(&clip, 960, Swing::default(), &edges, Laps::Before(1_920));
        assert_eq!(before, [0, 480, 840, 960, 1_440]);
    }

    #[test]
    fn a_clip_of_one_tick_and_absurd_times_still_end() {
        let clip = clip_of(1, &[i32::MIN, -1, 0, i32::MAX]);
        let swing = Swing { interval: 1, delay: 0 };
        let edges = [0, 1, 2, 3];
        let always = Laps::Before(i64::MAX);
        assert_eq!(fired(&clip, 1, swing, &edges, always), [0, 0, 1, 1, 2, 2]);
        let ends = [i64::MAX - 1, i64::MAX];
        fired(&clip, 1, swing, &ends, always);
        due(&clip, 0, swing, Window { from: 0, to: 10 }, always, |_| {});
    }
}
