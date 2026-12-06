use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::CUTOFF;

const BAR_FRAMES: usize = 16 * STEP_FRAMES;

fn pure_tone() -> Vec<Command> {
    let mut setup: Vec<Command> = ["drift", "detune", "spread", "balance"]
        .map(|name| source(0, param_of("lp.va", name), 0.0))
        .into();
    setup.extend([source(0, param_of("lp.va", "shape"), 0.66), shell(0, CUTOFF, 0.62)]);
    setup
}

fn played(steps: &[Vec<Command>], seed: u32, frames: usize) -> Vec<f32> {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&pure_tone())
        .send(&stepped_clip(0, steps))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play_seeded(0, seed)]);
    rig.run(frames)
}

fn always(tick: i32) -> Command {
    step(0, tick, 100, Condition::Always)
}

fn close(found: f32, expected: f32) -> bool {
    (found / expected - 1.0).abs() < 0.04
}

const A2: f32 = 110.0;

#[test]
fn a_retrigger_strikes_the_step_evenly_and_ramps_its_velocity() {
    let with = |velocity_ramp: f32| {
        let steps = [vec![
            always(0),
            clip_note((0, 45, 0, 20)),
            Command::ClipCommand(StepCommand::Retrig { count: 4, velocity_ramp }),
        ]];
        played(&steps, 1, STEP_FRAMES + 3_000)
    };
    let even = with(0.0);
    assert_onsets(&even[..STEP_FRAMES + 1_000], &[0, 1_500, 3_000, 4_500]);
    let levels = |audio: &[f32]| -> Vec<f32> {
        audio[..STEP_FRAMES].chunks(1_500).map(|hit| peak(&hit[..1_000])).collect()
    };
    let (fading, rising) = (levels(&with(-0.9)), levels(&with(0.9)));
    assert!(fading.windows(2).all(|pair| pair[1] < 0.9 * pair[0]), "{fading:?}");
    assert!(rising.windows(2).all(|pair| pair[1] > 1.1 * pair[0]), "{rising:?}");
    assert!((levels(&even)[3] / levels(&even)[0] - 1.0).abs() < 0.1);
    assert!(
        (rising[3] / levels(&even)[3] - 1.0).abs() < 0.1,
        "a rise ends at the written velocity"
    );
}

fn arp_pitches(mode: ArpMode, seed: u32, hits: usize) -> Vec<f32> {
    let steps = [vec![
        always(0),
        clip_note((0, 57, 0, 2 * 3_840)),
        clip_note((0, 45, 0, 2 * 3_840)),
        clip_note((0, 52, 0, 2 * 3_840)),
        Command::ClipCommand(StepCommand::Arp { mode, rate: 240 }),
    ]];
    let audio = played(&steps, seed, hits * STEP_FRAMES);
    audio.chunks(STEP_FRAMES).map(|hit| hertz(&hit[1_000..5_000])).collect()
}

fn named(pitches: &[f32]) -> String {
    let name = |hertz: &f32| {
        [(110.0, 'A'), (164.8, 'E'), (220.0, 'a')]
            .into_iter()
            .find(|(expected, _)| close(*hertz, *expected))
            .map_or('?', |(_, name)| name)
    };
    pitches.iter().map(name).collect()
}

#[test]
fn an_arp_plays_the_notes_of_its_step_one_at_a_time_in_its_order() {
    assert_eq!(named(&arp_pitches(ArpMode::Up, 1, 7)), "AEaAEaA");
    assert_eq!(named(&arp_pitches(ArpMode::Down, 1, 7)), "aEAaEAa");
    assert_eq!(named(&arp_pitches(ArpMode::UpDown, 1, 9)), "AEaEAEaEA");
    assert_eq!(named(&arp_pitches(ArpMode::AsPlayed, 1, 7)), "aAEaAEa");
}

#[test]
fn a_random_arp_draws_from_the_step_and_repeats_with_the_seed() {
    let drawn = named(&arp_pitches(ArpMode::Random, 5, 16));
    assert!(!drawn.contains('?'), "{drawn}");
    assert!(['A', 'E', 'a'].iter().all(|note| drawn.contains(*note)), "{drawn}");
    assert_eq!(named(&arp_pitches(ArpMode::Random, 5, 16)), drawn);
    assert_ne!(named(&arp_pitches(ArpMode::Random, 6, 16)), drawn);
}

#[test]
fn an_arp_stops_when_the_longest_note_of_its_step_ends() {
    let steps = [vec![
        always(0),
        clip_note((0, 45, 0, 3 * 240)),
        clip_note((0, 52, 0, 240)),
        Command::ClipCommand(StepCommand::Arp { mode: ArpMode::Up, rate: 240 }),
    ]];
    let audio = played(&steps, 1, 6 * STEP_FRAMES);
    assert!(peak(&audio[2 * STEP_FRAMES + 1_000..3 * STEP_FRAMES]) > 1.0e-3, "the third hit");
    assert!(peak(&audio[3 * STEP_FRAMES + 1_000..]) < 1.0e-4, "and no fourth");
}

fn second_note_with(commands: &[Command]) -> Vec<f32> {
    let mut second = vec![always(4 * 240), clip_note((0, 57, 4 * 240, 4 * 240))];
    second.extend_from_slice(commands);
    let steps = [vec![always(0), clip_note((0, 45, 0, 240))], second];
    played(&steps, 1, 8 * STEP_FRAMES)[4 * STEP_FRAMES..].to_vec()
}

#[test]
fn a_glide_slides_in_from_the_tracks_last_note() {
    let plain = second_note_with(&[]);
    assert!(close(hertz(&plain[..2_400]), 2.0 * A2));
    let glided = second_note_with(&[Command::ClipCommand(StepCommand::Glide { time: 0.2 })]);
    let early = hertz(&glided[..2_400]);
    assert!(early > 1.05 * A2 && early < 1.6 * A2, "on its way up: {early}");
    assert!(close(hertz(&glided[12_000..16_000]), 2.0 * A2), "arrived after a fifth of a second");
}

#[test]
fn a_bend_moves_the_pitch_by_its_semitones_over_the_note() {
    let bend = |semitones: f32, shape: f32| {
        let bent =
            second_note_with(&[Command::ClipCommand(StepCommand::Bend { semitones, shape })]);
        let at = |from: usize| hertz(&bent[from..from + 1_200]);
        (at(0), at(11_400), at(22_600))
    };
    let (start, middle, end) = bend(12.0, 0.5);
    assert!(close(start, 2.0 * A2 * 1.02), "{start}");
    assert!(close(middle, 2.0 * A2 * 2.0_f32.sqrt()), "{middle}");
    assert!(close(end, 4.0 * A2 * 0.98), "{end}");
    let (_, down, _) = bend(-12.0, 0.5);
    assert!(close(down, 2.0 * A2 / 2.0_f32.sqrt()), "{down}");
    let (_, early, _) = bend(12.0, 0.0);
    let (_, late, _) = bend(12.0, 1.0);
    assert!(early > 1.15 * middle && late < 0.85 * middle, "{early} {middle} {late}");
}

#[test]
fn a_vibrato_wavers_around_the_note_at_its_rate() {
    let swing = |commands: &[Command]| {
        let audio = second_note_with(commands);
        let pitches: Vec<f32> = audio[2_400..21_600].chunks(1_200).map(hertz).collect();
        let (low, high) = pitches
            .iter()
            .fold((f32::MAX, 0.0_f32), |(low, high), pitch| (low.min(*pitch), high.max(*pitch)));
        let count: f32 = pitches.iter().map(|_| 1.0).sum();
        (low, high, pitches.iter().sum::<f32>() / count)
    };
    let (low, high, _) = swing(&[]);
    assert!(high - low < 0.02 * 2.0 * A2, "steady without one");
    let wide = Command::ClipCommand(StepCommand::Vibrato { rate: 0.5, depth: 1.0 });
    let (low, high, centre) = swing(&[wide]);
    assert!(high / low > 1.05 && high / low < 1.14, "about a semitone either way: {low} {high}");
    assert!(close(centre, 2.0 * A2), "{centre}");
    let narrow = Command::ClipCommand(StepCommand::Vibrato { rate: 0.5, depth: 0.2 });
    let (low, high, _) = swing(&[narrow]);
    assert!(high / low > 1.005 && high / low < 1.04, "{low} {high}");
}

#[test]
fn the_hits_of_a_retrigger_share_their_steps_chance() {
    let steps: Vec<Vec<Command>> = (0..16)
        .map(|at| {
            vec![
                step(0, at * 240, 50, Condition::Always),
                clip_note((0, 45, at * 240, 20)),
                Command::ClipCommand(StepCommand::Retrig { count: 2, velocity_ramp: 0.0 }),
            ]
        })
        .collect();
    let audio = played(&steps, 9, 4 * BAR_FRAMES);
    let halves: Vec<bool> =
        audio.chunks(STEP_FRAMES / 2).map(|half| peak(&half[..2_000]) > 1.0e-3).collect();
    assert!(halves.chunks(2).all(|step| step[0] == step[1]), "both hits or neither");
    assert!(halves.iter().any(|sounded| *sounded) && halves.iter().any(|sounded| !*sounded));
}
