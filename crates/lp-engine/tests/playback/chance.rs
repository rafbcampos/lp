use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{CUTOFF, MIX_LEVEL, MIX_PAN};

const BAR_FRAMES: usize = 16 * STEP_FRAMES;

fn sixteen_steps(probability: u8, condition: Condition) -> Vec<Vec<Command>> {
    (0..16)
        .map(|at| vec![step(0, at * 240, probability, condition), clip_note((0, 60, at * 240, 60))])
        .collect()
}

fn looping(steps: &[Vec<Command>]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&stepped_clip(0, steps)).send(&[Command::SetPattern(pattern(
        0,
        1,
        &[(0, 0)],
    ))]);
    rig
}

fn steady_tone() -> Vec<Command> {
    ["drift", "detune", "spread"].map(|name| source(0, param_of("lp.va", name), 0.0)).into()
}

fn heard(rig: &mut Rig, bars: usize) -> Vec<bool> {
    sounding_steps(&rig.run(bars * BAR_FRAMES), bars * 16)
}

fn played(seed: u32, probability: u8, bars: usize) -> Vec<bool> {
    let mut rig = looping(&sixteen_steps(probability, Condition::Always));
    rig.send(&[play_seeded(0, seed)]);
    heard(&mut rig, bars)
}

#[test]
fn a_step_plays_about_as_often_as_its_chance_says() {
    for (probability, low, high) in [(25, 40, 120), (50, 120, 200), (90, 265, 310)] {
        let count = played(7, probability, 20).iter().filter(|sounded| **sounded).count();
        assert!((low..=high).contains(&count), "{probability}%: {count} of 320");
    }
    assert!(played(7, 100, 2).iter().all(|sounded| *sounded));
}

#[test]
fn the_same_seed_plays_the_same_and_another_seed_plays_differently() {
    assert_eq!(played(7, 50, 4), played(7, 50, 4));
    assert_ne!(played(7, 50, 4), played(8, 50, 4));
}

#[test]
fn the_draws_do_not_depend_on_when_play_is_pressed_or_how_audio_is_asked_for() {
    let reference = played(7, 50, 4);
    for (idle, chunk) in [(12_345, 128), (777, 64), (48_001, 500), (5, 1)] {
        let mut rig = looping(&sixteen_steps(50, Condition::Always));
        rig.run(idle);
        rig.send(&[play_seeded(0, 7)]);
        let audio = rig.run_in(4 * BAR_FRAMES, chunk);
        let found: Vec<bool> =
            audio.chunks(STEP_FRAMES).map(|step| peak(&step[64..3_000]) > 1.0e-3).collect();
        assert_eq!(found, reference, "idle {idle}, chunks of {chunk}");
    }
}

#[test]
fn stopping_and_playing_again_repeats_the_take() {
    let mut rig = looping(&sixteen_steps(50, Condition::Always));
    rig.send(&[play_seeded(0, 7)]);
    let first = heard(&mut rig, 2);
    rig.send(&[Command::Stop]);
    rig.run(4_800);
    rig.send(&[play_seeded(0, 7)]);
    assert_eq!(heard(&mut rig, 2), first);
}

#[test]
fn the_notes_of_one_step_share_one_draw() {
    let chord: Vec<Vec<Command>> = (0..16)
        .map(|at| {
            vec![
                step(0, at * 240, 50, Condition::Always),
                clip_note((0, 48, at * 240, 60)),
                clip_note((0, 72, at * 240, 60)),
            ]
        })
        .collect();
    let mut rig = looping(&chord);
    rig.send(&steady_tone()).send(&[play_seeded(0, 3)]);
    let audio = rig.run(8 * BAR_FRAMES);
    let levels: Vec<f32> = audio.chunks(STEP_FRAMES).map(|step| peak(&step[..3_000])).collect();
    let loudest = levels.iter().fold(0.0_f32, |most, level| most.max(*level));
    let (sounding, silent): (Vec<f32>, Vec<f32>) =
        levels.iter().partition(|level| **level > 1.0e-3);
    assert!(sounding.len() > 30 && silent.len() > 30, "{} and {}", sounding.len(), silent.len());
    assert!(sounding.iter().all(|level| *level > 0.9 * loudest), "never half a chord");
}

fn bars_of(condition: Condition, bars: usize) -> Vec<bool> {
    let mut rig = looping(&[vec![step(0, 0, 100, condition), clip_note((0, 60, 0, 60))]]);
    rig.send(&[play(0)]);
    let audio = rig.run(bars * BAR_FRAMES);
    audio.chunks(BAR_FRAMES).map(|bar| peak(&bar[..3_000]) > 1.0e-3).collect()
}

#[test]
fn a_condition_counts_the_times_the_pattern_has_played() {
    let (yes, no) = (true, false);
    assert_eq!(bars_of(Condition::Always, 4), [yes, yes, yes, yes]);
    assert_eq!(bars_of(Condition::First, 4), [yes, no, no, no]);
    assert_eq!(bars_of(Condition::NotFirst, 4), [no, yes, yes, yes]);
    assert_eq!(bars_of(Condition::Nth { play: 1, of: 2 }, 6), [yes, no, yes, no, yes, no]);
    assert_eq!(bars_of(Condition::Nth { play: 2, of: 2 }, 6), [no, yes, no, yes, no, yes]);
    assert_eq!(bars_of(Condition::Nth { play: 3, of: 4 }, 8), [no, no, yes, no, no, no, yes, no]);
    assert_eq!(bars_of(Condition::Nth { play: 1, of: 1 }, 3), [yes, yes, yes]);
}

#[test]
fn a_short_clip_counts_the_patterns_plays_not_its_own() {
    let mut rig = Rig::new();
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 8 * STEP })];
    commands.extend([
        step(0, 0, 100, Condition::First),
        clip_note((0, 60, 0, 60)),
        Command::ClipEnd,
    ]);
    rig.send(&melodic(0, 0))
        .send(&commands)
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    let audio = rig.run(2 * BAR_FRAMES);
    let halves: Vec<bool> =
        audio.chunks(BAR_FRAMES / 2).map(|half| peak(&half[..3_000]) > 1.0e-3).collect();
    assert_eq!(halves, [true, true, false, false]);
}

#[test]
fn fill_steps_play_while_fill_is_held_and_the_others_rest() {
    let both = [
        vec![step(0, 0, 100, Condition::Fill), clip_note((0, 60, 0, 60))],
        vec![step(0, 8 * 240, 100, Condition::NotFill), clip_note((0, 60, 8 * 240, 60))],
    ];
    let mut rig = looping(&both);
    rig.send(&[play(0)]);
    let halves = |rig: &mut Rig| -> Vec<bool> {
        let audio = rig.run(BAR_FRAMES);
        audio.chunks(BAR_FRAMES / 2).map(|half| peak(&half[..3_000]) > 1.0e-3).collect()
    };
    assert_eq!(halves(&mut rig), [false, true]);
    rig.send(&[Command::SetFill(SetFill { held: 1 })]);
    assert_eq!(halves(&mut rig), [true, false]);
    rig.send(&[Command::SetFill(SetFill { held: 0 })]);
    assert_eq!(halves(&mut rig), [false, true]);
}

#[test]
fn a_song_row_marked_fill_plays_the_fill_steps_and_ignores_the_held_control() {
    let fill_only = [vec![step(0, 0, 100, Condition::Fill), clip_note((0, 60, 0, 60))]];
    let mut rig = looping(&fill_only);
    rig.send(&song(&[
        song_row(0, 0, 1),
        SetSongRow { fill: 1, ..song_row(1, 0, 1) },
        song_row(2, 0, 1),
    ]))
    .send(&[Command::SetFill(SetFill { held: 1 }), play_song(0, 1)]);
    let audio = rig.run(3 * BAR_FRAMES);
    let bars: Vec<bool> =
        audio.chunks(BAR_FRAMES).map(|bar| peak(&bar[..3_000]) > 1.0e-3).collect();
    assert_eq!(bars, [false, true, false]);
}

fn pan_of(step_audio: (&[f32], &[f32])) -> f32 {
    let (left, right) = (peak(step_audio.0), peak(step_audio.1));
    right / (left + right)
}

fn pans(seed: u32, random: f32) -> Vec<f32> {
    let pan = ClipLock { random, ..plain_lock(LockTarget::TrackMix, MIX_PAN, 0.5) };
    let steps: Vec<Vec<Command>> = (0..16)
        .map(|at| {
            vec![
                step(0, at * 240, 100, Condition::Always),
                clip_note((0, 60, at * 240, 120)),
                Command::ClipLock(pan),
            ]
        })
        .collect();
    let mut rig = looping(&steps);
    rig.send(&steady_tone()).send(&[play_seeded(0, seed)]);
    rig.run(BAR_FRAMES);
    let sides = rig.left.chunks(STEP_FRAMES).zip(rig.right.chunks(STEP_FRAMES));
    sides.map(|(left, right)| pan_of((&left[1_000..3_000], &right[1_000..3_000]))).collect()
}

#[test]
fn a_random_range_moves_a_lock_by_a_new_amount_at_every_trigger() {
    let steady = pans(5, 0.0);
    assert!(steady.iter().all(|pan| (pan - 0.5).abs() < 0.02), "{steady:?}");
    let scattered = pans(5, 0.4);
    let (least, most) = scattered
        .iter()
        .fold((1.0_f32, 0.0_f32), |(least, most), pan| (least.min(*pan), most.max(*pan)));
    assert!(least < 0.35 && most > 0.65, "{scattered:?}");
    assert_eq!(pans(5, 0.4), scattered);
    assert_ne!(pans(6, 0.4), scattered);
}

fn level_lock(value: f32, ramp: bool) -> Command {
    Command::ClipLock(ClipLock { ramp, ..plain_lock(LockTarget::TrackMix, MIX_LEVEL, value) })
}

fn levels_across_a_ramp(ramp: bool) -> Vec<f32> {
    let steps = [
        vec![
            step(0, 0, 100, Condition::Always),
            clip_note((0, 60, 0, 1_900)),
            level_lock(0.5, ramp),
        ],
        vec![step(0, 4 * 240, 100, Condition::Always), clip_note((0, 72, 4 * 240, 10))],
        vec![
            step(0, 8 * 240, 100, Condition::Always),
            clip_note((0, 60, 8 * 240, 60)),
            level_lock(1.0, false),
        ],
    ];
    let mut rig = looping(&steps);
    rig.send(&steady_tone()).send(&[play(0)]);
    let audio = rig.run(8 * STEP_FRAMES);
    audio.chunks(STEP_FRAMES).map(|step| loudness(&step[3_000..])).collect()
}

#[test]
fn a_ramped_lock_glides_to_the_tracks_next_lock_of_that_parameter_past_other_steps() {
    let stepped = levels_across_a_ramp(false);
    assert!((stepped[3] / stepped[0] - 1.0).abs() < 0.1, "held flat: {stepped:?}");
    assert!(stepped[5] > 3.0 * stepped[3], "let go at the track's next step: {stepped:?}");
    let ramped = levels_across_a_ramp(true);
    for pair in ramped.windows(2) {
        assert!(pair[1] > 1.05 * pair[0], "rising all the way: {ramped:?}");
    }
    assert!(ramped[7] > 5.0 * ramped[0], "{ramped:?}");
}

#[test]
fn a_ramped_lock_on_the_voice_moves_while_the_note_sounds() {
    let cutoff = |value: f32, ramp: bool| {
        Command::ClipLock(ClipLock { ramp, ..plain_lock(LockTarget::Shell, CUTOFF, value) })
    };
    let brightness_by_step = |ramp: bool| -> Vec<f32> {
        let steps = [
            vec![
                step(0, 0, 100, Condition::Always),
                clip_note((0, 45, 0, 1_900)),
                cutoff(0.3, ramp),
            ],
            vec![
                step(0, 8 * 240, 100, Condition::Always),
                clip_note((0, 45, 8 * 240, 60)),
                cutoff(0.9, false),
            ],
        ];
        let mut rig = looping(&steps);
        rig.send(&steady_tone()).send(&[play(0)]);
        let audio = rig.run(8 * STEP_FRAMES);
        audio.chunks(STEP_FRAMES).map(brightness).collect()
    };
    let still = brightness_by_step(false);
    assert!((still[7] / still[1] - 1.0).abs() < 0.3, "{still:?}");
    let opening = brightness_by_step(true);
    assert!(opening[7] > 10.0 * opening[1], "{opening:?}");
    assert!(opening[4] > 2.0 * opening[1] && opening[7] > 2.0 * opening[4], "{opening:?}");
}

#[test]
fn a_ramp_wraps_around_the_loop_to_the_first_lock() {
    let steps = [
        vec![step(0, 0, 100, Condition::Always), clip_note((0, 60, 0, 60)), level_lock(1.0, false)],
        vec![
            step(0, 8 * 240, 100, Condition::Always),
            clip_note((0, 60, 8 * 240, 1_900)),
            level_lock(0.5, true),
        ],
    ];
    let mut rig = looping(&steps);
    rig.send(&steady_tone()).send(&[play(0)]);
    let audio = rig.run(BAR_FRAMES);
    let levels: Vec<f32> = audio.chunks(STEP_FRAMES).map(|step| loudness(&step[3_000..])).collect();
    assert!(levels[15] > 3.0 * levels[8], "{levels:?}");
    assert!(levels[12] > 1.5 * levels[8] && levels[15] > 1.5 * levels[12], "{levels:?}");
}
