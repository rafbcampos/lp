use std::ops::RangeInclusive;

use lp_editor::protocol::Purpose;
use lp_engine::log::Rendered;

const RATE: usize = 48_000;
const FULL_SCALE: f32 = 0.975;
const SILENCE: f32 = 0.003;
const TAIL_FALL: f32 = 0.03;
const CLICK_REACH: usize = 144;
const CLICK_WINDOW: usize = 48;
const STEADY_REACH: usize = 2_880;
const BURST_OVER_STEADY: f32 = 4.0;
const BURST_OVER_PEAK: f32 = 0.006;
const FIRST_SAMPLE_OVER_PEAK: f32 = 0.05;
const ATTACK_REACH: usize = 480;
const LEVEL_WINDOW: usize = 4_800;
const SOUNDING_RANGE: f32 = 0.1;
pub const LEVEL_SPREAD_DB: f32 = 3.0;
const BACKBEAT_UNDER_KICK_DB: RangeInclusive<f32> = 0.0..=4.0;
const HATS_UNDER_KICK_DB: RangeInclusive<f32> = 6.0..=14.0;
const PERCUSSION_UNDER_KICK_DB: RangeInclusive<f32> = 2.0..=12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fault {
    Clipping,
    StartClick(usize),
    EndClick(usize),
    Level(f32),
    KitBalance(f32),
    Silence,
    EndlessTail,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Clipping => f.write_str("CLIPPING"),
            Self::StartClick(frame) => write!(f, "CLICK at start {frame}"),
            Self::EndClick(frame) => write!(f, "CLICK at end {frame}"),
            Self::Level(db) => write!(f, "LEVEL {db:+.1} dB from median"),
            Self::KitBalance(db) => write!(f, "KIT BALANCE {db:.1} dB under the kick"),
            Self::Silence => f.write_str("SILENCE"),
            Self::EndlessTail => f.write_str("ENDLESS TAIL"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attack {
    Shaped,
    Transient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start(usize),
    End(usize),
}

#[must_use]
pub fn decibels(gain: f32) -> f32 {
    20.0 * gain.max(1.0e-10).log10()
}

#[must_use]
pub fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn count(frames: usize) -> f32 {
    u32::try_from(frames).map_or(f32::MAX, |frames| {
        let (high, low) = (frames >> 16, frames & 0xFFFF);
        let part = |value| f32::from(u16::try_from(value).unwrap_or(u16::MAX));
        part(high) * 65_536.0 + part(low)
    })
}

#[must_use]
pub fn rms(signal: &[f32]) -> f32 {
    if signal.is_empty() {
        return 0.0;
    }
    let power: f32 = signal.iter().map(|sample| sample * sample).sum();
    (power / count(signal.len())).sqrt()
}

#[must_use]
pub fn offset(signal: &[f32]) -> f32 {
    signal.iter().sum::<f32>() / count(signal.len().max(1))
}

#[must_use]
pub fn sounding_level(signal: &[f32]) -> f32 {
    let levels: Vec<f32> = signal.chunks(LEVEL_WINDOW).map(rms).collect();
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    let sounding: Vec<f32> =
        levels.into_iter().filter(|level| *level > loudest * SOUNDING_RANGE).collect();
    rms(&sounding)
}

#[must_use]
pub fn loudest_moment(signal: &[f32]) -> f32 {
    signal.chunks(LEVEL_WINDOW).map(rms).fold(0.0, f32::max)
}

#[must_use]
pub fn clips(signal: &[f32]) -> bool {
    peak(signal) >= FULL_SCALE
}

#[must_use]
pub fn is_silent(signal: &[f32]) -> bool {
    peak(signal) < SILENCE
}

#[must_use]
pub fn never_ends(signal: &[f32]) -> bool {
    let loudest = signal.chunks(RATE).map(rms).fold(0.0, f32::max);
    let last = signal.get(signal.len().saturating_sub(RATE)..).unwrap_or(&[]);
    rms(last) > loudest * TAIL_FALL
}

fn bursts(signal: &[f32]) -> impl Iterator<Item = f32> + '_ {
    signal.windows(CLICK_WINDOW + 2).step_by(CLICK_WINDOW / 2).map(|window| {
        let power: f32 = window
            .windows(3)
            .map(|three| match three {
                [a, b, c] => (a - 2.0 * b + c).powi(2),
                _ => 0.0,
            })
            .sum();
        (power / count(CLICK_WINDOW)).sqrt()
    })
}

fn around(signal: &[f32], from: usize, to: usize) -> &[f32] {
    let to = to.min(signal.len());
    signal.get(from.min(to)..to).unwrap_or(&[])
}

#[must_use]
pub fn bursts_at(signal: &[f32], frame: usize) -> bool {
    let first = frame.saturating_sub(CLICK_REACH);
    let last = frame + CLICK_REACH + CLICK_WINDOW;
    let before = around(signal, first.saturating_sub(STEADY_REACH), first);
    let after = around(signal, last, last + STEADY_REACH);
    let steady = bursts(before).chain(bursts(after)).fold(0.0, f32::max);
    let local = peak(before).max(peak(after));
    let burst = bursts(around(signal, first, last)).fold(0.0, f32::max);
    burst > steady * BURST_OVER_STEADY && burst > local * BURST_OVER_PEAK
}

#[must_use]
pub fn jumps_at(signal: &[f32], frame: usize) -> bool {
    let attack = around(signal, frame, frame + ATTACK_REACH);
    let before = frame.checked_sub(1).and_then(|frame| signal.get(frame)).copied().unwrap_or(0.0);
    let moved = |sample: &f32| sample.to_bits() != before.to_bits();
    let first = attack.iter().copied().find(moved).unwrap_or(before);
    let leading = around(signal, frame.saturating_sub(ATTACK_REACH), frame);
    let already_moving =
        leading.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0_f32, f32::max);
    (first - before).abs() > (peak(attack) * FIRST_SAMPLE_OVER_PEAK).max(already_moving)
}

#[must_use]
pub fn click(rendered: &Rendered, edge: Edge, attack: Attack) -> Option<Fault> {
    let sides = [&rendered.left, &rendered.right];
    match edge {
        Edge::Start(frame) => {
            let clicks = sides.iter().any(|side| match attack {
                Attack::Shaped => bursts_at(side, frame),
                Attack::Transient => jumps_at(side, frame),
            });
            clicks.then_some(Fault::StartClick(frame))
        }
        Edge::End(frame) => {
            let clicks = sides.iter().any(|side| bursts_at(side, frame));
            clicks.then_some(Fault::EndClick(frame))
        }
    }
}

#[must_use]
pub fn median(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    let middle = sorted.len() / 2;
    match (sorted.get(middle), middle.checked_sub(1).and_then(|below| sorted.get(below))) {
        (Some(upper), Some(lower)) if sorted.len().is_multiple_of(2) => {
            f32::midpoint(*lower, *upper)
        }
        (Some(value), _) => *value,
        _ => 0.0,
    }
}

#[must_use]
pub fn uneven(levels: &[f32]) -> Vec<Option<Fault>> {
    let loudest = levels.iter().copied().fold(f32::MIN, f32::max);
    let quietest = levels.iter().copied().fold(f32::MAX, f32::min);
    let median = median(levels);
    let wide = loudest - quietest > LEVEL_SPREAD_DB;
    let fault = |level: &f32| {
        let distance = level - median;
        (wide && distance.abs() > LEVEL_SPREAD_DB / 2.0).then_some(Fault::Level(distance))
    };
    levels.iter().map(fault).collect()
}

fn under_the_kick(purpose: Purpose) -> Option<RangeInclusive<f32>> {
    match purpose {
        Purpose::Snare | Purpose::Clap => Some(BACKBEAT_UNDER_KICK_DB),
        Purpose::ClosedHat | Purpose::OpenHat => Some(HATS_UNDER_KICK_DB),
        Purpose::Percussion => Some(PERCUSSION_UNDER_KICK_DB),
        Purpose::Kick
        | Purpose::Bass
        | Purpose::Keys
        | Purpose::Pad
        | Purpose::Lead
        | Purpose::Pluck
        | Purpose::Texture => None,
    }
}

#[must_use]
pub fn kit_balance(rows: &[(Purpose, f32)]) -> Vec<Option<Fault>> {
    let kick = rows
        .iter()
        .filter(|(purpose, _)| *purpose == Purpose::Kick)
        .map(|(_, level)| *level)
        .reduce(f32::max);
    rows.iter()
        .map(|(purpose, level)| {
            let wanted = under_the_kick(*purpose)?;
            match kick {
                Some(kick) if wanted.contains(&(kick - level)) => None,
                Some(kick) => Some(Fault::KitBalance(kick - level)),
                None => Some(Fault::KitBalance(f32::NAN)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: usize = 4_800;
    const END: usize = 28_800;
    const FRAMES: usize = 48_000;

    fn sine(hz: f32, frame: usize) -> f32 {
        (std::f32::consts::TAU * (hz * count(frame) / 48_000.0).fract()).sin()
    }

    fn saw(hz: f32, frame: usize) -> f32 {
        2.0 * (hz * count(frame) / 48_000.0).fract() - 1.0
    }

    fn note(wave: impl Fn(usize) -> f32, ramp: usize) -> Vec<f32> {
        let gain = |frame: usize| {
            if frame < START {
                return 0.0;
            }
            let rising = (count(frame - START + 1) / count(ramp)).min(1.0);
            let past = count(frame.saturating_sub(END));
            rising * (1.0 - past / count(ramp)).clamp(0.0, 1.0)
        };
        (0..FRAMES).map(|frame| 0.5 * gain(frame) * wave(frame)).collect()
    }

    fn noise(seed: u32) -> impl Fn(usize) -> f32 {
        move |frame| {
            let mut x =
                u32::try_from(frame).unwrap_or(0).wrapping_add(seed).wrapping_mul(0x9E37_79B9);
            x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
            x ^= x >> 13;
            f32::from(u16::try_from(x >> 16).unwrap_or(0)) / 32_768.0 - 1.0
        }
    }

    #[test]
    fn notes_with_gentle_edges_do_not_click() {
        for hz in [41.0, 110.0, 440.0, 2_000.0] {
            for wave in [sine, saw] {
                let signal = note(|frame| wave(hz, frame), 144);
                assert!(!bursts_at(&signal, START), "start at {hz}");
                assert!(!bursts_at(&signal, END), "end at {hz}");
            }
        }
        let signal = note(noise(1), 144);
        assert!(!bursts_at(&signal, START) && !bursts_at(&signal, END));
    }

    #[test]
    fn a_fast_but_ramped_attack_of_a_low_note_does_not_click() {
        let signal = note(|frame| sine(55.0, frame), 96);
        assert!(!bursts_at(&signal, START) && !bursts_at(&signal, END));
    }

    #[test]
    fn a_note_cut_off_mid_wave_clicks() {
        for hz in [41.0, 110.0, 440.0] {
            let cut = (END..FRAMES).find(|frame| sine(hz, *frame).abs() > 0.95).unwrap_or(END);
            let signal: Vec<f32> = (0..FRAMES)
                .map(|frame| if frame < cut { 0.5 * sine(hz, frame) } else { 0.0 })
                .collect();
            assert!(bursts_at(&signal, cut), "{hz} Hz");
        }
    }

    #[test]
    fn a_note_starting_at_full_level_mid_wave_clicks() {
        for hz in [41.0, 110.0, 440.0] {
            let cut = (START..FRAMES).find(|frame| sine(hz, *frame).abs() > 0.95).unwrap_or(START);
            let signal: Vec<f32> = (0..FRAMES)
                .map(|frame| if frame < cut { 0.0 } else { 0.5 * sine(hz, frame) })
                .collect();
            assert!(bursts_at(&signal, cut), "{hz} Hz");
        }
    }

    #[test]
    fn a_tick_added_to_a_steady_sound_clicks_whatever_its_place_in_the_window() {
        for place in [END - 140, END - 20, END, END + 20, END + 140] {
            let mut signal: Vec<f32> = (0..FRAMES).map(|f| 0.5 * sine(110.0, f)).collect();
            signal[place] += 0.1;
            assert!(bursts_at(&signal, END), "at {place}");
        }
        let untouched: Vec<f32> = (0..FRAMES).map(|f| 0.5 * sine(110.0, f)).collect();
        assert!(!bursts_at(&untouched, END));
    }

    #[test]
    fn a_fade_of_a_third_of_a_millisecond_on_a_low_note_clicks() {
        let cut = (END..FRAMES).find(|frame| sine(110.0, *frame).abs() > 0.99).unwrap_or(END);
        let gain = |frame: usize| 1.0 - (count(frame.saturating_sub(cut)) / 16.0).min(1.0);
        let signal: Vec<f32> =
            (0..FRAMES).map(|frame| 0.5 * gain(frame) * sine(110.0, frame)).collect();
        assert!(bursts_at(&signal, cut));
    }

    #[test]
    fn a_hit_jumps_only_if_its_first_sample_does() {
        let hit = |ramp: usize| -> Vec<f32> {
            let decay = |frame: usize| (-count(frame) / 2_000.0).exp();
            let rise = |frame: usize| (count(frame + 1) / count(ramp)).min(1.0);
            (0..FRAMES)
                .map(|frame| match frame.checked_sub(START) {
                    Some(age) => rise(age) * decay(age) * (0.4 + 0.4 * noise(3)(frame)),
                    None => 0.0,
                })
                .collect()
        };
        assert!(jumps_at(&hit(1), START));
        assert!(!jumps_at(&hit(48), START));
        let swinging: Vec<f32> = (0..FRAMES)
            .map(|frame| if frame < START { 0.0 } else { sine(50.0, frame - START) })
            .collect();
        assert!(!jumps_at(&swinging, START));
    }

    #[test]
    fn a_ringing_tail_that_carries_on_through_a_new_hit_is_no_jump_but_a_step_on_it_is() {
        let tail = |frame: usize| 0.04 * sine(6_000.0, frame);
        let soft_hit = |frame: usize| match frame.checked_sub(START) {
            Some(age) => (count(age + 1) / 48.0).min(1.0) * 0.05 * noise(7)(frame),
            None => 0.0,
        };
        let ringing: Vec<f32> = (0..FRAMES).map(|frame| tail(frame) + soft_hit(frame)).collect();
        assert!(!jumps_at(&ringing, START));
        let stepped: Vec<f32> =
            (0..FRAMES).map(|frame| tail(frame) + if frame < START { 0.0 } else { 0.2 }).collect();
        assert!(jumps_at(&stepped, START));
    }

    #[test]
    fn clicks_are_found_on_either_side_and_named_by_their_edge() {
        let clean = note(|frame| sine(110.0, frame), 144);
        let mut clicking = clean.clone();
        clicking[END] += 0.2;
        let both = Rendered { left: clean.clone(), right: clicking, replies: Vec::new() };
        let shaped = Attack::Shaped;
        assert_eq!(click(&both, Edge::Start(START), shaped), None);
        assert_eq!(click(&both, Edge::End(END), shaped), Some(Fault::EndClick(END)));
        let neither = Rendered { left: clean.clone(), right: clean, replies: Vec::new() };
        assert_eq!(click(&neither, Edge::End(END), shaped), None);
    }

    #[test]
    fn only_a_signal_at_the_ceiling_clips() {
        let at = |gain: f32| -> Vec<f32> { (0..FRAMES).map(|f| gain * sine(100.0, f)).collect() };
        assert!(clips(&at(0.98)) && clips(&at(1.5)));
        assert!(!clips(&at(0.9)));
    }

    #[test]
    fn only_an_inaudible_signal_is_silent() {
        assert!(is_silent(&[0.0; 100]) && is_silent(&[0.001; 100]));
        assert!(!is_silent(&note(|frame| 0.1 * sine(100.0, frame), 144)));
    }

    #[test]
    fn a_tail_must_have_died_away_by_the_end() {
        let decaying = |seconds: f32| -> Vec<f32> {
            (0..10 * RATE)
                .map(|f| (-6.9 * count(f) / 48_000.0 / seconds).exp() * sine(200.0, f))
                .collect()
        };
        assert!(!never_ends(&decaying(2.0)) && !never_ends(&decaying(12.0)));
        assert!(never_ends(&decaying(60.0)));
        let held: Vec<f32> = (0..10 * RATE).map(|f| sine(200.0, f)).collect();
        assert!(never_ends(&held));
    }

    #[test]
    fn the_sounding_level_ignores_silence_around_the_sound() {
        let tone: Vec<f32> = (0..RATE).map(|f| 0.5 * sine(100.0, f)).collect();
        let alone = sounding_level(&tone);
        let mut padded = vec![0.0; 2 * RATE];
        padded.extend(&tone);
        padded.extend(vec![0.0; 5 * RATE]);
        assert!((sounding_level(&padded) - alone).abs() < 0.01);
        assert!((alone - 0.3535).abs() < 0.01);
    }

    #[test]
    fn a_group_wider_than_the_spread_flags_the_levels_far_from_its_median() {
        let flagged =
            |levels: &[f32]| -> Vec<bool> { uneven(levels).iter().map(Option::is_some).collect() };
        assert_eq!(
            flagged(&[-20.0, -19.0, -21.0, -13.0, -27.5, -25.5]),
            [false, false, false, true, true, true]
        );
        assert_eq!(flagged(&[-20.0, -21.0, -22.9]), [false, false, false]);
        assert_eq!(flagged(&[-20.0, -23.5]), [true, true]);
        assert_eq!(flagged(&[-20.0, -20.0, -20.0, -22.9]), [false, false, false, false]);
        assert!(uneven(&[-30.0]).iter().all(Option::is_none));
        assert!((median(&[3.0, 1.0, 2.0]) - 2.0).abs() < 1.0e-6);
        assert!((median(&[4.0, 1.0, 2.0, 3.0]) - 2.5).abs() < 1.0e-6);
    }

    #[test]
    fn the_loudest_moment_of_a_pluck_matches_a_held_note_of_the_same_strength() {
        let held: Vec<f32> = (0..2 * RATE).map(|f| 0.5 * sine(220.0, f)).collect();
        let pluck: Vec<f32> = (0..2 * RATE)
            .map(|f| 0.5 * sine(220.0, f) * (-count(f) / 48_000.0 / 0.4).exp())
            .collect();
        let apart = decibels(loudest_moment(&pluck)) - decibels(loudest_moment(&held));
        assert!(apart.abs() < 1.5, "{apart}");
        let by_sounding = decibels(sounding_level(&pluck)) - decibels(sounding_level(&held));
        assert!(by_sounding < -4.0, "the sounding level holds a pluck's decay against it");
    }

    #[test]
    fn a_kit_is_balanced_when_the_kick_leads_the_backbeat_follows_and_the_hats_sit_under_both() {
        use Purpose::{Clap, ClosedHat, Kick, OpenHat, Percussion, Snare};
        let flagged = |rows: &[(Purpose, f32)]| -> Vec<bool> {
            kit_balance(rows).iter().map(Option::is_some).collect()
        };
        let mixed = [
            (Kick, -10.0),
            (Snare, -12.0),
            (Clap, -13.5),
            (ClosedHat, -20.0),
            (OpenHat, -23.0),
            (Percussion, -15.0),
        ];
        assert_eq!(flagged(&mixed), [false; 6]);
        let backbeat_too_quiet = [(Kick, -10.0), (Snare, -15.0), (Clap, -9.0)];
        assert_eq!(flagged(&backbeat_too_quiet), [false, true, true]);
        let hats_out_of_place = [(Kick, -10.0), (ClosedHat, -14.0), (OpenHat, -25.0)];
        assert_eq!(flagged(&hats_out_of_place), [false, true, true]);
        let percussion_out_of_place = [(Kick, -10.0), (Percussion, -11.0), (Percussion, -23.0)];
        assert_eq!(flagged(&percussion_out_of_place), [false, true, true]);
        assert_eq!(flagged(&[(Snare, -10.0)]), [true], "a kit is balanced against its kick");
        assert_eq!(flagged(&[(Kick, -10.0), (Purpose::Bass, -2.0)]), [false, false]);
    }

    #[test]
    fn offset_is_the_mean() {
        assert!((offset(&[0.1, 0.3]) - 0.2).abs() < 1.0e-6);
        let tone: Vec<f32> = (0..RATE).map(|f| sine(100.0, f)).collect();
        assert!(offset(&tone).abs() < 1.0e-4);
    }
}
