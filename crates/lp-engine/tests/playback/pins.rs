use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{
    CUTOFF, ENV_AMOUNT, ENV_DECAY, ENV_SUSTAIN, GLIDE, MIX_LEVEL, MIX_PAN, RELEASE, SUSTAIN,
};

const BAR_FRAMES: usize = 16 * STEP_FRAMES;

fn pure_tone() -> Vec<Command> {
    let mut setup: Vec<Command> = ["drift", "detune", "spread", "balance"]
        .map(|name| source(0, param_of("lp.va", name), 0.0))
        .into();
    setup.extend([source(0, param_of("lp.va", "shape"), 0.66), shell(0, CUTOFF, 0.62)]);
    setup
}

fn looping(steps: &[Vec<Command>], setup: &[Command]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&pure_tone())
        .send(setup)
        .send(&stepped_clip(0, steps))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)]))]);
    rig
}

fn always(tick: i32) -> Command {
    step(0, tick, 100, Condition::Always)
}

fn lock(target: LockTarget, param: lp_module::ParamId, value: f32) -> ClipLock {
    plain_lock(target, param, value)
}

fn pans(seed: u32, before: &[Command]) -> Vec<f32> {
    let pan = ClipLock { random: 0.4, ..lock(LockTarget::TrackMix, MIX_PAN, 0.5) };
    let steps: Vec<Vec<Command>> = (0..16)
        .map(|at| {
            let mut step = vec![always(at * 240), clip_note((0, 60, at * 240, 120))];
            step.extend_from_slice(before);
            step.push(Command::ClipLock(pan));
            step
        })
        .collect();
    let mut rig = looping(&steps, &[]);
    rig.send(&[play_seeded(0, seed)]);
    rig.run(BAR_FRAMES);
    let sides = rig.left.chunks(STEP_FRAMES).zip(rig.right.chunks(STEP_FRAMES));
    sides
        .map(|(left, right)| {
            let (left, right) = (peak(&left[1_000..3_000]), peak(&right[1_000..3_000]));
            right / (left + right)
        })
        .collect()
}

#[test]
fn every_lock_of_a_step_has_a_draw_of_its_own() {
    let alone = pans(5, &[]);
    let level = Command::ClipLock(lock(LockTarget::TrackMix, MIX_LEVEL, 60.0 / 66.0));
    let second_in_its_step = pans(5, &[level]);
    assert_ne!(alone, second_in_its_step, "the pan no longer shares the first lock's draw");
}

#[test]
fn a_random_range_moves_a_lock_on_the_voice_too() {
    let brightness_by_step = |random: f32| -> Vec<f32> {
        let cutoff = ClipLock { random, ..lock(LockTarget::Shell, CUTOFF, 0.45) };
        let steps: Vec<Vec<Command>> = (0..16)
            .map(|at| {
                vec![always(at * 240), clip_note((0, 45, at * 240, 200)), Command::ClipLock(cutoff)]
            })
            .collect();
        let mut rig = looping(&steps, &[]);
        rig.send(&[play_seeded(0, 3)]);
        let audio = rig.run(BAR_FRAMES);
        audio.chunks(STEP_FRAMES).map(|step| brightness(&step[500..4_500])).collect()
    };
    let spread = |values: &[f32]| {
        let (low, high) = values
            .iter()
            .fold((f32::MAX, 0.0_f32), |(low, high), value| (low.min(*value), high.max(*value)));
        high / low
    };
    assert!(spread(&brightness_by_step(0.0)) < 1.05);
    assert!(spread(&brightness_by_step(0.3)) > 3.0);
}

#[test]
fn a_ramp_arrives_where_a_relative_lock_stands_over_the_base() {
    let level_before_arriving = |arrival: ClipLock| {
        let start = ClipLock { ramp: true, ..lock(LockTarget::TrackMix, MIX_LEVEL, 0.3) };
        let steps = [
            vec![always(0), clip_note((0, 60, 0, 1_900)), Command::ClipLock(start)],
            vec![always(8 * 240), clip_note((0, 60, 8 * 240, 60)), Command::ClipLock(arrival)],
        ];
        let mut rig = looping(&steps, &[mix(0, MIX_LEVEL, 0.9)]);
        rig.send(&[play(0)]);
        let audio = rig.run(8 * STEP_FRAMES);
        loudness(&audio[7 * STEP_FRAMES + 3_000..])
    };
    let absolute = level_before_arriving(lock(LockTarget::TrackMix, MIX_LEVEL, 0.7));
    let below_the_base = ClipLock { relative: true, ..lock(LockTarget::TrackMix, MIX_LEVEL, -0.2) };
    let relative = level_before_arriving(below_the_base);
    assert!((relative / absolute - 1.0).abs() < 0.02, "{relative} against {absolute}");
}

#[test]
fn telemetry_follows_the_newest_voice_not_the_oldest() {
    let mut rig = looping(&[], &[]);
    rig.send(&[
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Shell(CUTOFF)),
        slot_param(0, 0, ENV_DECAY, 0.8),
        slot_param(0, 0, ENV_SUSTAIN, 0.0),
        slot_param(0, 0, ENV_AMOUNT, 0.6),
        Command::SetFocus(SetFocus { track: TrackId(0), insert: None }),
        live_on(0, 0, 45),
    ]);
    rig.run(48_000);
    assert!({ rig.last().mod_slots }[0] < 0.01, "the first note's envelope has fallen");
    rig.send(&[live_on(0, 0, 52)]);
    rig.run(1_600);
    assert!({ rig.last().mod_slots }[0] > 0.3, "{:?}", { rig.last().mod_slots });
}

fn second_note(setup: &[Command], commands: &[Command], gate: u32) -> Vec<f32> {
    let mut second = vec![always(4 * 240), clip_note((0, 57, 4 * 240, gate))];
    second.extend_from_slice(commands);
    let steps = [vec![always(0), clip_note((0, 45, 0, 240))], second];
    let mut rig = looping(&steps, setup);
    rig.send(&[play(0)]);
    rig.run(10 * STEP_FRAMES)[4 * STEP_FRAMES..].to_vec()
}

#[test]
fn a_glide_command_takes_the_place_of_the_shells_glide() {
    let quick = Command::ClipCommand(StepCommand::Glide { time: 0.2 });
    let audio = second_note(&[shell(0, GLIDE, 1.0)], &[quick], 4 * 240);
    let arrived = hertz(&audio[12_000..16_000]);
    assert!((arrived / 220.0 - 1.0).abs() < 0.02, "there after a fifth of a second: {arrived}");
}

#[test]
fn a_faster_vibrato_turns_round_more_often() {
    let turns = |rate: f32| {
        let vibrato = Command::ClipCommand(StepCommand::Vibrato { rate, depth: 1.0 });
        let audio = second_note(&[], &[vibrato], 6 * 240);
        let pitches: Vec<f32> = audio[1_200..30_000].chunks(600).map(hertz).collect();
        let rising: Vec<bool> = pitches.windows(2).map(|pair| pair[1] > pair[0]).collect();
        rising.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    let (slow, fast) = (turns(0.0), turns(0.8));
    assert!((1..=3).contains(&slow), "about one cycle a second: {slow} turns in 0.6 s");
    assert!(fast >= 6, "several cycles in the same time: {fast}");
}

#[test]
fn the_hits_of_a_retrigger_and_of_an_arp_end_with_their_step_and_their_longest_note() {
    let tail_after = |command: StepCommand, gate: u32, ticks: usize| {
        let steps = [vec![always(0), clip_note((0, 45, 0, gate)), Command::ClipCommand(command)]];
        let mut rig = looping(&steps, &[]);
        rig.send(&[play(0)]);
        let audio = rig.run(8 * STEP_FRAMES);
        peak(&audio[ticks * FRAMES_PER_TICK + 600..ticks * FRAMES_PER_TICK + 2_400])
    };
    let retrig = StepCommand::Retrig { count: 4, velocity_ramp: 0.0 };
    assert!(tail_after(retrig, 240, 240) < 1.0e-4, "the last hit is cut to its share of the step");
    let arp = StepCommand::Arp { mode: ArpMode::Up, rate: 240 };
    assert!(tail_after(arp, 600, 600) < 1.0e-4, "the last arp hit ends with the note");
    assert!(tail_after(arp, 600, 500) > 1.0e-3, "and sounds until then");
}

fn held(pitches: &[u8]) -> Rig {
    let mut rig = looping(&[], &[shell(0, RELEASE, 0.0), shell(0, SUSTAIN, 1.0)]);
    for pitch in pitches {
        rig.send(&[live_on(0, 0, *pitch)]);
        rig.run(1_280);
    }
    rig
}

fn voices_after(rig: &mut Rig, load: f32) -> u32 {
    rig.audio.set_load(load);
    rig.run(4_800);
    rig.last().active_voices
}

#[test]
fn the_oldest_held_voice_is_the_one_that_goes() {
    let mut rig = held(&[45, 57]);
    assert_eq!(voices_after(&mut rig, 1.0), 1);
    rig.audio.set_load(0.0);
    let left = hertz(&rig.run(4_800)[2_400..]);
    assert!((left / 220.0 - 1.0).abs() < 0.02, "the newer, higher note is still there: {left}");
}

#[test]
fn released_voices_go_from_eighty_percent_and_held_ones_from_a_hundred() {
    let mut rig = held(&[45, 57]);
    rig.send(&[shell(0, RELEASE, 0.9), live_on(0, 0, 64)]);
    rig.run(1_280);
    rig.send(&[live_off(0, 0, 64)]);
    assert_eq!(voices_after(&mut rig, 0.79), 3);
    assert_eq!(voices_after(&mut rig, 0.8), 2);
    assert_eq!(voices_after(&mut rig, 0.99), 2);
    assert_eq!(voices_after(&mut rig, 1.0), 1);
}

#[test]
fn a_second_held_voice_goes_only_at_the_eighth_report_after_the_first() {
    let mut rig = held(&[45, 52, 57]);
    assert_eq!(voices_after(&mut rig, 1.0), 2);
    for _ in 0..7 {
        rig.audio.set_load(1.0);
        rig.run(128);
    }
    rig.run(4_800);
    assert_eq!({ rig.last().active_voices }, 2, "seven more reports cost nothing");
    assert_eq!(voices_after(&mut rig, 1.0), 1, "the eighth costs the next");
}
