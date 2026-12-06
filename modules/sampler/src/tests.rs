extern crate std;

use alloc::sync::Arc;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_module::{
    Block, Flags, Init, NoteOn, ParamBlock, Sample, SampleInit, SampleMode, Source, Status, Stereo,
};
use proptest::prelude::*;

use super::Sampler;
use crate::kernel::ZERO_CROSSINGS;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;
const FADE: usize = 48;

const START: usize = 0;
const END: usize = 1;
const PITCH: usize = 2;
const REVERSE: usize = 3;
const LOOP: usize = 4;

const ON: f32 = 1.0;
const OFF: f32 = 0.0;
const ROOT: u8 = 60;
const PITCHED: SampleMode = SampleMode::Pitched { root: ROOT };
const ONE_SHOT: SampleMode = SampleMode::Sliced;
const ONE_SHOT_NOTE: u8 = 36;

fn semitones(offset: f32) -> f32 {
    0.5 + offset / 48.0
}

fn mono(values: Vec<f32>) -> Sample {
    Sample::new(Arc::new(values), 1).expect("whole frames")
}

fn ramp(frames: usize) -> Sample {
    mono((0..frames).map(|frame| math::from_usize(frame) / math::from_usize(frames)).collect())
}

fn level(frames: usize, value: f32) -> Sample {
    mono(vec![value; frames])
}

fn sine(frames: usize, hz: f32) -> Sample {
    mono(
        (0..frames).map(|frame| math::sin(math::TAU * hz * math::from_usize(frame) / FS)).collect(),
    )
}

fn rough(frames: usize) -> Vec<f32> {
    let mut state = 0x2545_F491_u32;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f32::from(u16::try_from(state >> 16).expect("sixteen bits")) / 32_768.0 - 1.0
    };
    (0..frames).map(|_| next()).collect()
}

struct Player {
    shared: <Sampler as Source>::Shared,
    voice: <Sampler as Source>::Voice,
    params: Vec<f32>,
    status: Status,
}

fn shared(sample: Option<(Sample, SampleMode, &[u32])>) -> <Sampler as Source>::Shared {
    shared_turning(sample, 0)
}

fn shared_turning(
    sample: Option<(Sample, SampleMode, &[u32])>,
    reversed: u64,
) -> <Sampler as Source>::Shared {
    let sample = sample.map(|(sample, mode, slices)| SampleInit {
        sample,
        mode,
        slices: Arc::from(slices),
        reversed,
    });
    Sampler::build(&Init { sample_rate: FS, sample })
}

impl Player {
    fn new(sample: Sample, mode: SampleMode, slices: &[u32], changes: &[(usize, f32)]) -> Self {
        let mut player = Self::empty();
        player.shared = shared(Some((sample, mode, slices)));
        player.set(changes);
        player
    }

    fn empty() -> Self {
        Self {
            shared: shared(None),
            voice: <Sampler as Source>::Voice::default(),
            params: Sampler::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Silent,
        }
    }

    fn set(&mut self, changes: &[(usize, f32)]) {
        for &(index, value) in changes {
            self.params[index] = value;
        }
    }

    fn note(&mut self, pitch: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity: 1.0, accent: 0.0, legato, seed: 1 };
        Sampler::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn hit(&mut self, pitch: u8) {
        self.note(f32::from(pitch), false);
    }

    fn turning(&mut self, changes: &[(usize, f32)], frames: usize) -> (Vec<f32>, Vec<f32>) {
        let before = self.params.clone();
        self.set(changes);
        let (mut left, mut right) = (vec![9.0; frames], vec![9.0; frames]);
        let mut from = &before;
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: from, end: &self.params };
            Sampler::update(&mut self.shared, &ctx, &params);
            self.status =
                Sampler::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
            from = &self.params;
        }
        (left, right)
    }

    fn stereo(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        self.turning(&[], frames)
    }

    fn render(&mut self, frames: usize) -> Vec<f32> {
        let (left, right) = self.stereo(frames);
        assert_eq!(left, right);
        left
    }
}

fn play(
    sample: Sample,
    mode: SampleMode,
    changes: &[(usize, f32)],
    pitch: u8,
    frames: usize,
) -> Vec<f32> {
    let mut player = Player::new(sample, mode, &[], changes);
    player.hit(pitch);
    player.render(frames)
}

fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).fold(0.0, |jump, pair| jump.max((pair[1] - pair[0]).abs()))
}

fn largest_jump(signal: &[f32]) -> f32 {
    let from_silence = signal.first().map_or(0.0, |first| first.abs());
    from_silence.max(largest_step(signal))
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

fn assert_positions(signal: &[f32], frames: usize, expected: impl Fn(usize) -> f32) {
    for (at, value) in signal.iter().enumerate() {
        let position = value * math::from_usize(frames);
        assert!(close(position, expected(at), 0.02), "frame {at}: at {position}");
    }
}

#[test]
fn the_descriptor_is_a_sampled_source_that_the_shell_shapes() {
    let flags = Sampler::DESCRIPTOR.flags;
    assert!(flags.contains(Flags::SAMPLED));
    assert!(!flags.contains(Flags::SELF_ENVELOPED) && !flags.contains(Flags::ONE_SHOT));
    let ids: Vec<(u16, &str)> =
        Sampler::DESCRIPTOR.params.iter().map(|param| (param.id.0, param.help)).collect();
    assert_eq!(ids, [(0, "start"), (1, "end"), (2, "pitch"), (3, "reverse"), (4, "loop")]);
}

#[test]
fn without_a_sample_there_is_silence() {
    let mut player = Player::empty();
    player.hit(60);
    assert_eq!(peak(&player.render(64)), 0.0);
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn a_one_shot_plays_the_sample_as_recorded() {
    let recorded = rough(2_000);
    let heard = play(mono(recorded.clone()), ONE_SHOT, &[], ONE_SHOT_NOTE, 2_000);
    assert!(math::identical(&heard[FADE..2_000 - FADE], &recorded[FADE..2_000 - FADE]));
}

#[test]
fn a_stereo_sample_stays_stereo() {
    let (left, right) = (rough(1_000), rough(2_000).split_off(1_000));
    let interleaved: Vec<f32> = left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect();
    let sample = Sample::new(Arc::new(interleaved), 2).expect("whole frames");
    let mut player = Player::new(sample, ONE_SHOT, &[], &[]);
    player.hit(ONE_SHOT_NOTE);
    let (played_left, played_right) = player.stereo(1_000);
    assert!(math::identical(&played_left[FADE..900], &left[FADE..900]));
    assert!(math::identical(&played_right[FADE..900], &right[FADE..900]));
}

#[test]
fn a_pitched_note_transposes_from_the_root_and_the_pitch_knob_adds_to_it() {
    let frames = 48_000;
    for (note, knob, rate) in [
        (60, 0.0, 1.0),
        (72, 0.0, 2.0),
        (48, 0.0, 0.5),
        (60, 12.0, 2.0),
        (67, -7.0, 1.0),
        (48, 24.0, 2.0),
    ] {
        let heard = play(ramp(frames), PITCHED, &[(PITCH, semitones(knob))], note, 2_000);
        assert_positions(&heard[FADE..], frames, |at| math::from_usize(at + FADE) * rate);
    }
}

#[test]
fn the_pitch_knob_moves_a_one_shot_and_is_followed_inside_a_sub_block() {
    let frames = 48_000;
    let mut player = Player::new(ramp(frames), ONE_SHOT, &[], &[]);
    player.hit(ONE_SHOT_NOTE);
    let steady = player.render(1_600);
    let turned = player.turning(&[(PITCH, semitones(12.0))], SUB_BLOCK).0;
    let after = player.render(SUB_BLOCK);
    let positions: Vec<f32> = [&steady[1_599..], &turned[..], &after[..]]
        .concat()
        .iter()
        .map(|value| value * math::from_usize(frames))
        .collect();
    let steps: Vec<f32> = positions.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let (during, held) = steps[1..].split_at(SUB_BLOCK);
    assert!(close(steps[0], 1.0, 0.02), "{steps:?}");
    assert!(during.windows(2).all(|pair| pair[1] > pair[0]), "{during:?}");
    assert!(during[0] > 1.01 && during[0] < 1.2, "{during:?}");
    assert!(close(during[SUB_BLOCK - 1], 2.0, 0.02), "{during:?}");
    assert!(held.iter().all(|step| close(*step, 2.0, 0.02)), "{held:?}");
}

#[test]
fn start_and_end_bound_the_region() {
    let frames = 48_000;
    let mut player = Player::new(ramp(frames), ONE_SHOT, &[], &[(START, 0.25), (END, 0.5)]);
    player.hit(ONE_SHOT_NOTE);
    let heard = player.render(12_000);
    assert_positions(&heard[FADE..12_000 - FADE], frames, |at| {
        math::from_usize(12_000 + FADE + at)
    });
    assert_eq!(player.status, Status::Active);
    assert_eq!(peak(&player.render(64)), 0.0);
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn reverse_plays_the_region_backwards() {
    let frames = 48_000;
    let changes = [(START, 0.25), (END, 0.5), (REVERSE, ON)];
    let heard = play(ramp(frames), ONE_SHOT, &changes, ONE_SHOT_NOTE, 12_064);
    assert_positions(&heard[FADE..12_000 - FADE], frames, |at| {
        math::from_usize(23_999 - FADE - at)
    });
    assert_eq!(peak(&heard[12_000..]), 0.0);
}

#[test]
fn an_end_at_or_before_the_start_is_the_shortest_region_and_never_hangs() {
    for (start, end) in [(0.7, 0.2), (0.5, 0.5), (1.0, 1.0), (1.0, 0.0)] {
        let changes = [(START, start), (END, end)];
        let mut player = Player::new(level(1_000, 0.5), ONE_SHOT, &[], &changes);
        player.hit(ONE_SHOT_NOTE);
        let heard = player.render(64);
        assert!(peak(&heard) <= 0.5 && peak(&heard[1..]) == 0.0, "{start}..{end}: {heard:?}");
        assert_eq!(player.status, Status::Silent);

        let looped = [(START, start), (END, end), (LOOP, ON)];
        let mut player = Player::new(level(1_000, 0.5), PITCHED, &[], &looped);
        player.hit(127);
        let heard = player.render(4_800);
        assert!(heard.iter().all(|x| x.is_finite() && x.abs() <= 0.5), "{start}..{end}");
        assert_eq!(player.status, Status::Active);
    }
}

#[test]
fn the_ends_of_a_region_fade_in_and_out_over_a_millisecond() {
    for reverse in [OFF, ON] {
        let changes = [(START, 0.1), (END, 0.6), (REVERSE, reverse)];
        let heard = play(level(9_600, 0.8), ONE_SHOT, &changes, ONE_SHOT_NOTE, 4_900);
        assert!(largest_jump(&heard) <= 0.8 / 47.0, "{}", largest_jump(&heard));
        assert!(heard[FADE..4_800 - FADE].iter().all(|x| close(*x, 0.8, 1.0e-6)));
        assert_eq!(peak(&heard[4_800..]), 0.0);
    }
}

#[test]
fn a_region_cut_anywhere_in_a_sine_does_not_click() {
    let hz = 100.0;
    let slope = math::TAU * hz / FS;
    for (reverse, octaves) in [(OFF, 0.0), (ON, 0.0), (OFF, 1.0), (ON, -1.0)] {
        let rate = math::exp2(octaves);
        let changes =
            [(START, 0.13), (END, 0.61), (REVERSE, reverse), (PITCH, semitones(12.0 * octaves))];
        let heard = play(sine(9_600, hz), ONE_SHOT, &changes, ONE_SHOT_NOTE, 9_600);
        let allowed = slope * rate + 1.0 / 47.0;
        assert!(peak(&heard) > 0.9);
        assert!(largest_jump(&heard) <= allowed, "{} > {allowed}", largest_jump(&heard));
        assert_eq!(heard[9_599], 0.0);
    }
}

#[test]
fn a_loop_repeats_the_region_for_as_long_as_the_note_sounds_without_a_click() {
    let hz = 100.0;
    let slope = math::TAU * hz / FS;
    let two_and_a_half_cycles = 1_200.0 / 9_600.0;
    for reverse in [OFF, ON] {
        let changes =
            [(START, 0.25), (END, 0.25 + two_and_a_half_cycles), (LOOP, ON), (REVERSE, reverse)];
        let mut player = Player::new(sine(9_600, hz), PITCHED, &[], &changes);
        player.hit(ROOT);
        let heard = player.render(12_000);
        assert_eq!(player.status, Status::Active);
        assert!(peak(&heard[11_000..]) > 0.9);
        let allowed = slope + 2.0 / 47.0;
        assert!(largest_jump(&heard) <= allowed, "{} > {allowed}", largest_jump(&heard));
    }
}

#[test]
fn a_loop_of_a_steady_level_is_seamless() {
    let changes = [(START, 0.2), (END, 0.3), (LOOP, ON)];
    let heard = play(level(9_600, 0.8), PITCHED, &changes, ROOT + 7, 12_000);
    assert!(heard[FADE..].iter().all(|x| close(*x, 0.8, 1.0e-6)));
}

#[test]
fn without_loop_a_pitched_note_ends_with_its_region() {
    for (note, lasts) in [(ROOT, 1_200), (ROOT + 12, 600)] {
        let changes = [(START, 0.25), (END, 0.375)];
        let mut player = Player::new(level(9_600, 0.5), PITCHED, &[], &changes);
        player.hit(note);
        let heard = player.render(lasts + 64);
        assert!(heard[lasts - 1] > 0.0, "note {note}");
        assert_eq!(peak(&heard[lasts..]), 0.0, "note {note}");
        assert_eq!(player.status, Status::Silent);
    }
}

#[test]
fn start_and_end_trim_each_slice_by_its_own_length() {
    let frames = 4_000;
    let slices = [0, 1_000, 3_000];
    let changes = [(START, 0.25), (END, 0.75)];
    let mut player = Player::new(ramp(frames), SampleMode::Sliced, &slices, &changes);
    player.hit(37);
    let heard = player.render(1_064);
    assert_positions(&heard[FADE..1_000 - FADE], frames, |at| math::from_usize(1_500 + FADE + at));
    assert_eq!(peak(&heard[1_000..]), 0.0);
}

#[test]
fn a_one_shot_ignores_loop() {
    let changes = [(END, 0.125), (LOOP, ON)];
    let heard = play(level(9_600, 0.5), ONE_SHOT, &changes, ONE_SHOT_NOTE, 1_264);
    assert_eq!(peak(&heard[1_200..]), 0.0);
}

fn stepped(levels: &[(usize, f32)]) -> Sample {
    mono(levels.iter().flat_map(|(frames, value)| vec![*value; *frames]).collect())
}

#[test]
fn each_slice_has_its_note_and_ends_where_the_next_starts() {
    let sample = || stepped(&[(1_000, 0.2), (2_000, 0.4), (1_000, 0.6)]);
    let slices = [0, 1_000, 3_000];
    for (note, value, lasts) in [(36, 0.2, 1_000), (37, 0.4, 2_000), (38, 0.6, 1_000)] {
        let mut player = Player::new(sample(), SampleMode::Sliced, &slices, &[]);
        player.hit(note);
        let heard = player.render(lasts + 64);
        assert!(heard[FADE..lasts - FADE].iter().all(|x| close(*x, value, 1.0e-6)), "{note}");
        assert_eq!(peak(&heard[lasts..]), 0.0, "note {note}");
        assert_eq!(player.status, Status::Silent);
    }
    for note in [0, 35, 39, 127] {
        let mut player = Player::new(sample(), SampleMode::Sliced, &slices, &[]);
        player.hit(note);
        assert_eq!(peak(&player.render(64)), 0.0, "note {note}");
        assert_eq!(player.status, Status::Silent);
    }
}

#[test]
fn a_slice_plays_backwards_within_itself_and_follows_the_pitch_knob() {
    let frames = 4_000;
    let changes = [(REVERSE, ON), (PITCH, semitones(12.0))];
    let mut player = Player::new(ramp(frames), SampleMode::Sliced, &[0, 1_000, 3_000], &changes);
    player.hit(37);
    let heard = player.render(1_064);
    assert_positions(&heard[FADE..1_000 - FADE], frames, |at| {
        2_999.0 - 2.0 * math::from_usize(FADE + at)
    });
    assert_eq!(peak(&heard[1_000..]), 0.0);
}

#[test]
fn without_slices_the_whole_sample_is_the_first_slice() {
    let mut player = Player::new(level(1_000, 0.5), SampleMode::Sliced, &[], &[]);
    player.hit(36);
    let heard = player.render(1_064);
    assert!(heard[FADE..1_000 - FADE].iter().all(|x| close(*x, 0.5, 1.0e-6)));
    assert_eq!(peak(&heard[1_000..]), 0.0);
    player.hit(37);
    assert_eq!(peak(&player.render(64)), 0.0);
}

#[test]
fn a_sounding_voice_keeps_the_region_and_direction_it_started_with() {
    let frames = 48_000;
    let mut player = Player::new(ramp(frames), ONE_SHOT, &[], &[]);
    player.hit(ONE_SHOT_NOTE);
    player.render(1_600);
    let turned = player.turning(&[(START, 0.5), (END, 0.6), (REVERSE, ON)], 1_600).0;
    assert_positions(&turned, frames, |at| math::from_usize(1_600 + at));
    player.hit(ONE_SHOT_NOTE);
    let next = player.render(1_600);
    assert_positions(&next[FADE..], frames, |at| math::from_usize(28_799 - FADE - at));
}

#[test]
fn loop_is_followed_while_the_note_sounds() {
    let changes = [(END, 0.125), (LOOP, ON)];
    let mut player = Player::new(level(9_600, 0.5), PITCHED, &[], &changes);
    player.hit(ROOT);
    player.render(3_008);
    assert_eq!(player.status, Status::Active);
    let ending = player.turning(&[(LOOP, OFF)], 1_216).0;
    assert_eq!(player.status, Status::Silent);
    assert!(largest_step(&ending) <= 0.5 / 47.0);

    let mut player = Player::new(level(9_600, 0.5), PITCHED, &[], &[(END, 0.125)]);
    player.hit(ROOT);
    player.render(608);
    let kept = player.turning(&[(LOOP, ON)], 4_800).0;
    assert_eq!(player.status, Status::Active);
    assert!(kept.iter().all(|x| close(*x, 0.5, 1.0e-6)));
}

#[test]
fn a_legato_note_repitches_a_pitched_voice_and_leaves_a_slice_alone() {
    let frames = 48_000;
    let mut player = Player::new(ramp(frames), PITCHED, &[], &[]);
    player.hit(ROOT);
    player.render(1_600);
    player.note(f32::from(ROOT) + 12.0, true);
    assert_positions(&player.render(1_600), frames, |at| 1_600.0 + 2.0 * math::from_usize(at));

    let mut player = Player::new(ramp(frames), SampleMode::Sliced, &[], &[]);
    player.hit(36);
    player.render(1_600);
    player.note(48.0, true);
    assert_positions(&player.render(1_600), frames, |at| math::from_usize(1_600 + at));
}

#[test]
fn a_minute_of_audio_is_read_at_exact_positions_to_its_end() {
    let frames = 60 * 48_000;
    let period = 2_048;
    let triangle = |frame: usize| {
        let phase = frame % period;
        math::from_usize(phase.min(period - phase)) / 1_024.0
    };
    let sample = mono((0..frames).map(triangle).collect());
    let changes = [(START, 0.999), (PITCH, semitones(1.0))];
    let heard = play(sample, ONE_SHOT, &changes, ONE_SHOT_NOTE, 2_000);
    let rate = f64::from(math::exp2(1.0 / 12.0));
    let first = 2_877_120.0;
    let mut checked = 0;
    for (at, pair) in heard.windows(2).enumerate().skip(FADE) {
        let position = first + rate * f64::from(u32::try_from(at).expect("a short render"));
        let from_corner = (position % 1_024.0).min(1_024.0 - position % 1_024.0);
        if from_corner > 2.0 * f64::from(u32::try_from(ZERO_CROSSINGS).expect("a dozen")) {
            let step = f64::from((pair[1] - pair[0]).abs()) * 1_024.0;
            assert!((step - rate).abs() < 2.0e-3, "frame {at} at {position} moved by {step}");
            checked += 1;
        }
    }
    assert!(checked > 1_800, "{checked} steps were away from the corners");
}

#[derive(Debug, Clone)]
enum Move {
    Swap(usize),
    Hit(u8),
    Slide(f32),
    Turn(usize, f32),
    Render(usize),
}

fn any_move() -> impl Strategy<Value = Move> {
    prop_oneof![
        (0_usize..9).prop_map(Move::Swap),
        (0_u8..=127).prop_map(Move::Hit),
        (-20.0_f32..150.0).prop_map(Move::Slide),
        ((0_usize..5), (0.0_f32..=1.0)).prop_map(|(index, value)| Move::Turn(index, value)),
        (1_usize..400).prop_map(Move::Render),
    ]
}

fn states() -> Vec<<Sampler as Source>::Shared> {
    let stereo = Sample::new(Arc::new(rough(3_000)), 2).expect("whole frames");
    let nothing = Sample::new(Arc::new(Vec::new()), 1).expect("whole frames");
    vec![
        shared(None),
        shared(Some((mono(rough(5_000)), PITCHED, &[]))),
        shared(Some((mono(rough(40)), PITCHED, &[]))),
        shared(Some((mono(rough(1)), ONE_SHOT, &[]))),
        shared(Some((nothing, ONE_SHOT, &[]))),
        shared(Some((stereo.clone(), ONE_SHOT, &[]))),
        shared(Some((stereo, SampleMode::Sliced, &[0, 100, 700, 1_400]))),
        shared(Some((mono(rough(900)), SampleMode::Sliced, &[800, 20, u32::MAX, 20, 5_000]))),
        shared(Some((mono(rough(2_000)), SampleMode::Pitched { root: 127 }, &[7]))),
    ]
}

proptest! {
    #[test]
    fn a_voice_stays_in_bounds_whatever_shared_state_it_is_handed(
        moves in prop::collection::vec(any_move(), 1..60),
    ) {
        let states = states();
        let mut player = Player::empty();
        let mut turned: Vec<(usize, f32)> = Vec::new();
        for step in moves {
            match step {
                Move::Swap(state) => player.shared = states[state].clone(),
                Move::Hit(pitch) => player.hit(pitch),
                Move::Slide(pitch) => player.note(pitch, true),
                Move::Turn(index, value) => turned.push((index, value)),
                Move::Render(frames) => {
                    let (left, right) = player.turning(&turned, frames);
                    turned.clear();
                    for x in left.iter().chain(&right) {
                        prop_assert!(x.is_finite() && x.abs() <= 2.0, "{x}");
                    }
                }
            }
        }
    }
}

fn root_mean_square(signal: &[f32]) -> f64 {
    let total: f64 = signal.iter().map(|x| f64::from(*x) * f64::from(*x)).sum();
    (total / f64::from(u32::try_from(signal.len()).expect("a short render"))).sqrt()
}

#[expect(clippy::cast_possible_truncation, reason = "a sample between -1 and 1")]
fn narrowed(value: f64) -> f32 {
    value as f32
}

fn without_the_tone(signal: &[f32], hz: f64) -> Vec<f32> {
    let phase = |at: usize| {
        std::f64::consts::TAU * hz * f64::from(u32::try_from(at).expect("short")) / f64::from(FS)
    };
    let (mut sine, mut cosine) = (0.0, 0.0);
    for (at, x) in signal.iter().enumerate() {
        sine += f64::from(*x) * phase(at).sin();
        cosine += f64::from(*x) * phase(at).cos();
    }
    let scale = 2.0 / f64::from(u32::try_from(signal.len()).expect("a short render"));
    let (sine, cosine) = (sine * scale, cosine * scale);
    let tone = |at: usize| narrowed(sine * phase(at).sin() + cosine * phase(at).cos());
    signal.iter().enumerate().map(|(at, x)| x - tone(at)).collect()
}

fn decibels(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

const SINE_RMS: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn exact_sine(frames: u32, hz: f32) -> Sample {
    let cycle = |frame: u32| f64::from(frame) * f64::from(hz) / f64::from(FS);
    mono(
        (0..frames)
            .map(|frame| narrowed((std::f64::consts::TAU * cycle(frame).fract()).sin()))
            .collect(),
    )
}

fn steady_part(recorded_hz: f32, changes: &[(usize, f32)], note: u8) -> Vec<f32> {
    let heard = play(exact_sine(96_000, recorded_hz), PITCHED, changes, note, 30_000);
    heard[6_000..24_000].to_vec()
}

#[test]
fn an_octave_up_leaves_out_what_would_fold_back_into_hearing() {
    let folded = steady_part(15_000.0, &[], ROOT + 12);
    let level = decibels(root_mean_square(&folded) / SINE_RMS);
    assert!(level < -60.0, "a 15 kHz tone played at 30 kHz folds back at {level:.1} dB");

    let kept = steady_part(5_000.0, &[], ROOT + 12);
    let level = decibels(root_mean_square(&kept) / SINE_RMS);
    let rest = decibels(root_mean_square(&without_the_tone(&kept, 10_000.0)) / SINE_RMS);
    assert!(level.abs() < 0.1, "a 5 kHz tone at 10 kHz comes out at {level:.2} dB");
    assert!(rest < -60.0, "beside the 10 kHz tone there is {rest:.1} dB of something else");
}

#[test]
fn an_octave_down_keeps_its_top_and_adds_nothing_to_it() {
    for recorded in [16_000.0, 20_000.0] {
        let heard = steady_part(recorded, &[], ROOT - 12);
        let level = decibels(root_mean_square(&heard) / SINE_RMS);
        let tone = f64::from(recorded) / 2.0;
        let rest = decibels(root_mean_square(&without_the_tone(&heard, tone)) / SINE_RMS);
        assert!(level.abs() < 0.25, "{recorded} Hz an octave down comes out at {level:.2} dB");
        assert!(rest < -60.0, "{recorded} Hz an octave down carries {rest:.1} dB beside it");
    }
}

#[test]
fn a_tone_moved_by_a_fraction_of_a_semitone_keeps_its_brightness() {
    let heard = steady_part(18_000.0, &[(PITCH, semitones(0.37))], ROOT);
    let level = decibels(root_mean_square(&heard) / SINE_RMS);
    assert!(level.abs() < 0.25, "18 kHz moved by 0.37 semitones comes out at {level:.2} dB");
}

#[test]
fn a_sounding_voice_says_which_frame_of_the_whole_sample_it_reads_and_a_silent_one_says_none() {
    let slices = [0_u32, 1_000, 3_000];
    let mut player = Player::new(level(4_000, 0.5), ONE_SHOT, &slices, &[]);
    assert_eq!(Sampler::position(&player.voice), None);
    player.hit(ONE_SHOT_NOTE + 1);
    assert_eq!(Sampler::position(&player.voice), Some(1_000));
    player.render(320);
    assert_eq!(Sampler::position(&player.voice), Some(1_320));
    player.set(&[(REVERSE, ON)]);
    player.hit(ONE_SHOT_NOTE + 1);
    player.render(320);
    assert_eq!(
        Sampler::position(&player.voice),
        Some(2_999 - 320),
        "backwards from the slice's end"
    );
    player.render(4_000);
    assert_eq!(Sampler::position(&player.voice), None, "a slice played to its end reads nothing");
}

#[test]
fn a_slice_marked_reversed_plays_backwards_alone_and_the_direction_knob_turns_it_back() {
    let slices = [0_u32, 2_000, 4_000];
    let mut player = Player::new(ramp(6_000), ONE_SHOT, &slices, &[]);
    player.shared = shared_turning(Some((ramp(6_000), ONE_SHOT, &slices)), 0b010);
    let falls = |signal: &[f32]| signal[400] > signal[1_200];
    player.hit(ONE_SHOT_NOTE);
    assert!(!falls(&player.render(1_600)), "slice 1 plays forwards");
    player.hit(ONE_SHOT_NOTE + 1);
    assert!(falls(&player.render(1_600)), "slice 2 is marked reversed");
    player.set(&[(REVERSE, ON)]);
    player.hit(ONE_SHOT_NOTE + 1);
    assert!(
        !falls(&player.render(1_600)),
        "the Direction knob reverses everything, so it plays forwards"
    );
    player.hit(ONE_SHOT_NOTE + 2);
    assert!(falls(&player.render(1_600)));
    player.shared = shared_turning(Some((ramp(6_000), ONE_SHOT, &slices)), u64::MAX);
    player.hit(127);
    player.render(64);
}
