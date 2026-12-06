use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{
    CUTOFF, ENV_AMOUNT, ENV_SUSTAIN, LEVEL, LFO_AMOUNT, LFO_RATE, LFO_SHAPE, MIX_LEVEL,
};

fn steady_tone() -> Vec<Command> {
    ["drift", "detune", "spread"].map(|name| source(0, param_of("lp.va", name), 0.0)).into()
}

fn looping(steps: &[Vec<Command>]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&steady_tone())
        .send(&stepped_clip(0, steps))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)]))]);
    rig
}

fn always(tick: i32) -> Command {
    step(0, tick, 100, Condition::Always)
}

fn level_lock(value: f32, ramp: bool) -> Command {
    Command::ClipLock(ClipLock { ramp, ..plain_lock(LockTarget::TrackMix, MIX_LEVEL, value) })
}

fn arp() -> Command {
    Command::ClipCommand(StepCommand::Arp { mode: ArpMode::Up, rate: 240 })
}

#[test]
fn a_held_lock_ends_at_the_tracks_next_step_even_when_its_own_step_is_still_arpeggiating() {
    let levels = |commands: &[Command]| -> Vec<f32> {
        let mut first = vec![always(0), clip_note((0, 60, 0, 1_900)), level_lock(0.0, false)];
        first.extend_from_slice(commands);
        let steps = [first, vec![always(4 * 240), clip_note((0, 72, 4 * 240, 1_000))]];
        let mut rig = looping(&steps);
        rig.send(&[play(0)]);
        let audio = rig.run(8 * STEP_FRAMES);
        audio.chunks(STEP_FRAMES).map(|step| loudness(&step[3_000..])).collect()
    };
    let plain = levels(&[]);
    assert!(plain[3] < 1.0e-4 && plain[5] > 1.0e-2, "without an arp the lock ends: {plain:?}");
    let arpeggiated = levels(&[arp()]);
    assert!(arpeggiated[3] < 1.0e-4, "silenced while the lock holds: {arpeggiated:?}");
    assert!(arpeggiated[5] > 1.0e-2, "heard again after the next step: {arpeggiated:?}");
}

#[test]
fn a_ramped_held_lock_keeps_gliding_through_the_hits_of_its_own_arp() {
    let steps = [
        vec![always(0), clip_note((0, 60, 0, 1_900)), level_lock(0.5, true), arp()],
        vec![always(8 * 240), clip_note((0, 60, 8 * 240, 60)), level_lock(1.0, false)],
    ];
    let mut rig = looping(&steps);
    rig.send(&[play(0)]);
    let audio = rig.run(8 * STEP_FRAMES);
    let early: Vec<f32> =
        audio.chunks(STEP_FRAMES).map(|step| loudness(&step[1_000..2_000])).collect();
    let late: Vec<f32> =
        audio.chunks(STEP_FRAMES).map(|step| loudness(&step[4_500..5_500])).collect();
    for hit in 1..8 {
        assert!(
            early[hit] > 0.95 * late[hit - 1],
            "hit {hit} starts no lower than the last one ended: early {early:?} late {late:?}"
        );
    }
}

fn tremolo_with_a_lifted_amount(lift_first: bool) -> Vec<f32> {
    let lifted = [
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Slot(ModSlotId(1), LFO_AMOUNT)),
        slot_param(0, 0, ENV_SUSTAIN, 1.0),
        slot_param(0, 0, ENV_AMOUNT, 1.0),
    ];
    let tremolo = [
        mod_slot(0, 1, ModKind::Lfo, ModTarget::Shell(LEVEL)),
        slot_param(0, 1, LFO_SHAPE, 0.75),
        slot_param(0, 1, LFO_RATE, 0.5),
        slot_param(0, 1, LFO_AMOUNT, 0.5),
    ];
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&[source(0, param_of("lp.va", "drift"), 0.0), shell(0, CUTOFF, 1.0)]);
    if lift_first {
        rig.send(&lifted).send(&tremolo);
    } else {
        rig.send(&tremolo).send(&lifted);
    }
    rig.run(256);
    rig.send(&[live_on(0, 0, 45)]);
    rig.run(30_000)
}

#[test]
fn a_slot_aimed_at_a_later_slot_works_whichever_of_the_two_is_set_first() {
    let later_slot_first = tremolo_with_a_lifted_amount(false);
    let in_slot_order = tremolo_with_a_lifted_amount(true);
    assert!(
        in_slot_order == later_slot_first,
        "slot 0 aimed at slot 1 sounds the same when the slots arrive in order 0, 1 (as a \
         project load sends them): loudness {} against {}",
        loudness(&in_slot_order),
        loudness(&later_slot_first)
    );
}

#[test]
fn a_lock_after_a_rejected_step_does_not_land_on_the_step_before() {
    let rejected = step(0, 4 * 240, 0, Condition::Always);
    let steps = [
        vec![always(0), clip_note((0, 60, 0, 200))],
        vec![rejected, clip_note((0, 60, 4 * 240, 200)), level_lock(0.0, false)],
    ];
    let mut rig = looping(&steps);
    rig.send(&[play(0)]);
    let audio = rig.run(2 * STEP_FRAMES);
    assert!(loudness(&audio[1_000..4_000]) > 1.0e-2, "the first step is untouched");
}

fn decodes(command: Command) -> bool {
    let mut bytes = Vec::new();
    command.encode(&mut bytes);
    decode(&bytes).count() == 1
}

#[test]
fn a_retrigger_of_more_than_sixteen_hits_is_rejected() {
    let retrig =
        |count: u8| Command::ClipCommand(StepCommand::Retrig { count, velocity_ramp: 0.0 });
    assert!(decodes(retrig(16)));
    assert!(!decodes(retrig(17)), "17 hits");
    assert!(!decodes(retrig(255)), "255 hits");
}

#[test]
fn an_arp_rate_that_is_no_step_division_is_rejected() {
    let arp = |rate: u16| Command::ClipCommand(StepCommand::Arp { mode: ArpMode::Up, rate });
    for rate in [480, 320, 240, 160, 120] {
        assert!(decodes(arp(rate)), "{rate}");
    }
    assert!(!decodes(arp(1)), "a rate of one tick");
}

#[test]
fn the_bend_knob_reaches_as_far_as_the_document_allows() {
    let reach = lp_engine::params::BEND_COMMAND.params[0].range.max;
    assert!(decodes(Command::ClipCommand(StepCommand::Bend { semitones: 48.0, shape: 0.5 })));
    assert_eq!(reach, 48.0, "DESIGN 7.4: at most 48 either way");
}

fn first_cycle_hertz(samples: &[f32]) -> f32 {
    let rising: Vec<usize> = samples
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] <= 0.0 && pair[1] > 0.0)
        .map(|(frame, _)| frame)
        .collect();
    match (rising.first(), rising.last()) {
        (Some(first), Some(last)) if last > first => {
            let periods = u16::try_from(rising.len() - 1).expect("few");
            let frames = u16::try_from(last - first).expect("short");
            48_000.0 * f32::from(periods) / f32::from(frames)
        }
        _ => 0.0,
    }
}

fn glided_second_note(limits: &lp_engine::Limits, first_gate: u32) -> f32 {
    let steps = [
        vec![always(0), clip_note((0, 45, 0, first_gate))],
        vec![
            always(4 * 240),
            clip_note((0, 57, 4 * 240, 4 * 240)),
            Command::ClipCommand(StepCommand::Glide { time: 0.2 }),
        ],
    ];
    let mut rig = Rig::with(limits);
    let mut pure: Vec<Command> = ["drift", "detune", "spread", "balance"]
        .map(|name| source(0, param_of("lp.va", name), 0.0))
        .into();
    pure.extend([source(0, param_of("lp.va", "shape"), 0.66), shell(0, CUTOFF, 0.62)]);
    rig.send(&melodic(0, 0))
        .send(&pure)
        .send(&stepped_clip(0, &steps))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    let audio = rig.run(8 * STEP_FRAMES);
    first_cycle_hertz(&audio[4 * STEP_FRAMES + 400..4 * STEP_FRAMES + 2_400])
}

#[test]
fn a_glide_still_slides_in_when_its_note_had_to_steal_a_voice() {
    let roomy = glided_second_note(&lp_engine::Limits::FULL, 240);
    assert!(roomy > 1.05 * 110.0 && roomy < 1.6 * 110.0, "with a free voice it glides: {roomy}");
    let full =
        glided_second_note(&lp_engine::Limits { voices: 1, ..lp_engine::Limits::FULL }, 8 * 240);
    assert!(full > 1.05 * 110.0 && full < 1.6 * 110.0, "on a stolen voice it glides too: {full}");
}

#[test]
fn explore_cost_of_sixty_four_voices_with_every_slot_moving_the_envelope() {
    use lp_engine::params::{ATTACK, DECAY, RELEASE, SUSTAIN};
    let seconds = |moving: bool| {
        let mut rig = Rig::new();
        for track in 0..8_u8 {
            rig.send(&melodic(track, u16::from(track)));
            if moving {
                for (slot, target) in (0..4_u8).zip([ATTACK, DECAY, SUSTAIN, RELEASE]) {
                    let number = u16::from(track);
                    rig.send(&[
                        mod_slot(number, slot, ModKind::Lfo, ModTarget::Shell(target)),
                        slot_param(number, slot, LFO_AMOUNT, 0.8),
                    ]);
                }
            }
            for pitch in 0..8_u8 {
                rig.send(&[live_on(track, 0, 40 + 3 * pitch)]);
            }
        }
        rig.run(4_800);
        assert_eq!({ rig.last().active_voices }, 64);
        let began = std::time::Instant::now();
        rig.run(96_000);
        began.elapsed().as_secs_f64()
    };
    let (still, moving) = (seconds(false), seconds(true));
    println!("2 s of 64 voices: {still:.3} s plain, {moving:.3} s with 4 slots on the ADSR");
}

#[test]
fn explore_phase_five_playback_never_allocates_in_process() {
    use assert_no_alloc::assert_no_alloc;
    use lp_engine::params::MIX_PAN;
    let mut rig = busy_document();
    let filter = module("lp.filter");
    let insert = |chain: ChainPlace| {
        Command::SetInsert(SetInsert { chain, slot: SlotId(0), module: filter })
    };
    let held = |target: LockTarget, value: f32| {
        Command::ClipLock(ClipLock {
            ramp: true,
            random: 0.3,
            ..plain_lock(target, MIX_PAN, value)
        })
    };
    let kit_steps: Vec<Vec<Command>> = (0..16_i32)
        .map(|at| {
            let lane = u8::try_from(at % 2).expect("small");
            vec![
                step(lane, at * 240, 70, Condition::Always),
                clip_note((lane, 36, at * 240, 60)),
                held(LockTarget::Insert(SlotId(0)), 0.2),
                held(LockTarget::BusInsert(BusId(0), SlotId(0)), 0.7),
                held(LockTarget::MasterInsert(SlotId(0)), 0.4),
                held(LockTarget::TrackMix, 0.4),
                Command::ClipCommand(StepCommand::Retrig { count: 16, velocity_ramp: -0.5 }),
            ]
        })
        .collect();
    rig.send(&[
        kit(1),
        instrument(1, "lp.drum"),
        kit_row(1, 0, 1, ChokeGroup(0)),
        kit_row(1, 1, 1, ChokeGroup(0)),
        insert(ChainPlace::Track(TrackId(1))),
        insert(ChainPlace::Bus(BusId(0))),
        insert(ChainPlace::Master),
        Command::SetRecord(SetRecord { armed: 1, window: 240 }),
        Command::SetFocus(SetFocus { track: TrackId(0), insert: None }),
    ])
    .send(&stepped_clip(2, &kit_steps))
    .send(&[
        Command::SetPattern(pattern(0, 1, &[(0, 0), (1, 2)])),
        Command::SetPattern(pattern(1, 1, &[(0, 1), (1, 2)])),
        Command::PlaySong(PlaySong { row: 0, seed: 5, run: 1 }),
    ]);
    let (mut left, mut right) = ([0.0_f32; 128], [0.0_f32; 128]);
    let mut replies = vec![0_u8; 1 << 16];
    let mut stamped = 0;
    for quantum in 0_u16..4_000 {
        let mut commands = Vec::new();
        if quantum % 7 == 0 {
            commands.push(mix(0, MIX_PAN, f32::from(quantum % 100) / 100.0));
            commands.push(Command::SetFill(SetFill { held: u8::from(quantum % 14 == 0) }));
        }
        if quantum % 190 == 50 {
            commands.extend(stepped_clip(2, &kit_steps));
        }
        if quantum % 310 == 100 {
            commands.push(instrument(0, "lp.va"));
        }
        if quantum % 1_000 == 900 {
            commands.extend([Command::Stop, play_seeded(0, 3), queue(1)]);
        }
        rig.send(&commands);
        rig.audio.set_load(f32::from(quantum % 13) / 10.0);
        assert_no_alloc(|| rig.audio.process(&mut left, &mut right));
        assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
        let written = rig.control.drain(&mut replies);
        stamped += lp_engine::reply::decode(&replies[..written])
            .filter(|reply| matches!(reply, lp_engine::reply::Reply::ParamStamp(_)))
            .count();
    }
    assert!(stamped > 100, "{stamped} stamps");
}

fn drone_level_by_bar(steps: &[Vec<Command>], bars: usize) -> Vec<f32> {
    let mut rig = looping(steps);
    rig.send(&[play(0), live_on(0, 0, 40)]);
    let audio = rig.run(bars * 16 * STEP_FRAMES);
    audio.chunks(16 * STEP_FRAMES).map(|bar| loudness(&bar[8 * STEP_FRAMES..])).collect()
}

#[test]
fn a_held_lock_ends_at_the_tracks_next_step_even_when_that_step_does_not_play() {
    let open = drone_level_by_bar(&[vec![always(0), clip_note((0, 60, 0, 60))]], 3);
    assert!(open.iter().all(|level| *level > 1.0e-2), "the drone is heard: {open:?}");
    let once = [vec![
        step(0, 0, 100, Condition::First),
        clip_note((0, 60, 0, 60)),
        level_lock(0.0, false),
    ]];
    let levels = drone_level_by_bar(&once, 3);
    assert!(levels[0] < 1.0e-4, "silenced in the bar its step plays: {levels:?}");
    assert!(levels[2] > 1.0e-2, "back at its base two bars after its only step: {levels:?}");
}

#[test]
fn a_held_lock_ends_at_a_later_step_that_its_condition_keeps_from_playing() {
    let steps = [
        vec![always(0), clip_note((0, 60, 0, 60)), level_lock(0.0, false)],
        vec![step(0, 4 * 240, 100, Condition::Fill), clip_note((0, 60, 4 * 240, 60))],
    ];
    let levels = drone_level_by_bar(&steps, 1);
    assert!(levels[0] > 1.0e-2, "the second half of the bar is after the next step: {levels:?}");
}

#[test]
fn a_ramped_voice_lock_does_not_fall_back_to_its_start_on_arp_hits_after_it_arrived() {
    let cutoff = |value: f32, ramp: bool| {
        Command::ClipLock(ClipLock { ramp, ..plain_lock(LockTarget::Shell, CUTOFF, value) })
    };
    let steps = [
        vec![always(0), clip_note((0, 45, 0, 8 * 240)), cutoff(0.3, true), arp()],
        vec![always(4 * 240), clip_note((0, 45, 4 * 240, 5)), cutoff(0.9, false)],
    ];
    let mut rig = looping(&steps);
    rig.send(&[play(0)]);
    let audio = rig.run(8 * STEP_FRAMES);
    let bright: Vec<f32> =
        audio.chunks(STEP_FRAMES).map(|hit| brightness(&hit[3_000..5_500])).collect();
    assert!(bright[3] > 3.0 * bright[0], "the lock opens the filter over four steps: {bright:?}");
    assert!(bright[6] > bright[3], "and later hits of the same step stay open: {bright:?}");
}

#[test]
fn a_take_is_the_same_audio_whenever_play_is_pressed() {
    let take = |idle: usize| {
        let steps: Vec<Vec<Command>> =
            (0..16).map(|at| vec![always(at * 240), clip_note((0, 60, at * 240, 60))]).collect();
        let mut rig = looping(&steps);
        rig.run(idle);
        rig.send(&[play_seeded(0, 7)]);
        rig.run(16 * STEP_FRAMES)
    };
    let from_rest = take(0);
    let differing = |idle: usize| {
        take(idle).iter().zip(&from_rest).filter(|(a, b)| a.to_bits() != b.to_bits()).count()
    };
    assert_eq!(differing(400), 0, "after 25 idle sub-blocks the clock is on a whole tick again");
    assert_eq!(differing(16), 0, "after one idle sub-block it is 0.64 of a tick past one");
}

struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % sides
    }

    fn extreme(&mut self) -> f32 {
        [0.0, 1.0, 0.5, 0.999, 0.001][usize::try_from(self.roll(5)).expect("small")]
    }
}

#[test]
fn explore_extreme_slots_locks_and_commands_stay_finite() {
    use lp_module::ParamId;
    let mut dice = Dice(99);
    for case in 0..150 {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0));
        for slot in 0..4_u8 {
            let kind = [ModKind::Lfo, ModKind::Envelope, ModKind::None]
                [usize::try_from(dice.roll(3)).expect("small")];
            let param = ParamId(u16::try_from(dice.roll(14)).expect("small"));
            let target = match dice.roll(3) {
                0 => ModTarget::Shell(param),
                1 => ModTarget::Source(param),
                _ => ModTarget::Slot(
                    ModSlotId(u8::try_from(dice.roll(4)).expect("small")),
                    ParamId(u16::try_from(dice.roll(5)).expect("small")),
                ),
            };
            rig.send(&[mod_slot(0, slot, kind, target)]);
            for param in 0..5_u16 {
                rig.send(&[slot_param(0, slot, ParamId(param), dice.extreme())]);
            }
        }
        for param in 0..12_u16 {
            rig.send(&[shell(0, ParamId(param), dice.extreme())]);
        }
        let steps: Vec<Vec<Command>> = (0..16_i32)
            .map(|at| {
                let mut commands = vec![
                    step(0, at * 240, 100, Condition::Always),
                    clip_note((0, u8::try_from(dice.roll(128)).expect("midi"), at * 240, 400)),
                ];
                for _ in 0..4 {
                    let target = match dice.roll(3) {
                        0 => LockTarget::Shell,
                        1 => LockTarget::Source,
                        _ => LockTarget::ModSlot(ModSlotId(u8::try_from(dice.roll(4)).expect("s"))),
                    };
                    commands.push(Command::ClipLock(ClipLock {
                        target,
                        param: ParamId(u16::try_from(dice.roll(12)).expect("small")),
                        value: dice.extreme() * 2.0 - 1.0,
                        relative: true,
                        ramp: dice.roll(2) == 0,
                        random: dice.extreme(),
                    }));
                }
                commands.push(Command::ClipCommand(StepCommand::Bend {
                    semitones: 48.0 * (dice.extreme() * 2.0 - 1.0),
                    shape: dice.extreme(),
                }));
                commands.push(Command::ClipCommand(StepCommand::Vibrato {
                    rate: dice.extreme(),
                    depth: dice.extreme(),
                }));
                commands.push(Command::ClipCommand(StepCommand::Glide { time: dice.extreme() }));
                commands
            })
            .collect();
        rig.send(&stepped_clip(0, &steps))
            .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play_seeded(0, case)]);
        rig.run(48_000);
        let finite = |side: &[f32]| side.iter().all(|x| x.is_finite() && x.abs() <= 1.0);
        assert!(finite(&rig.left) && finite(&rig.right), "case {case}");
        let telemetry = rig.last();
        let slots = { telemetry.mod_slots };
        assert!(slots.iter().all(|signal| (-1.0..=1.0).contains(signal)), "case {case} {slots:?}");
    }
}

fn busy_document() -> Rig {
    use lp_engine::params::{LFO_SYNC, MIX_PAN};
    let random_cutoff = Command::ClipLock(ClipLock {
        random: 0.4,
        ramp: true,
        ..plain_lock(LockTarget::Shell, CUTOFF, 0.5)
    });
    let random_pan = Command::ClipLock(ClipLock {
        random: 0.5,
        ramp: true,
        ..plain_lock(LockTarget::TrackMix, MIX_PAN, 0.5)
    });
    let mut steps: Vec<Vec<Command>> = (0..5)
        .map(|at| {
            vec![
                step(0, at * 240, 60, Condition::Always),
                clip_note((0, 48 + 3 * u8::try_from(at).expect("small"), at * 240 - 30, 200)),
                clip_note((0, 60, at * 240 + 20, 700)),
                random_cutoff,
                random_pan,
            ]
        })
        .collect();
    steps[2].push(Command::ClipCommand(StepCommand::Arp { mode: ArpMode::Random, rate: 120 }));
    steps[3].push(Command::ClipCommand(StepCommand::Retrig { count: 3, velocity_ramp: 0.5 }));
    steps[4][0] = step(0, 4 * 240, 100, Condition::Nth { play: 2, of: 3 });
    let mut short = vec![Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 5 * 240 })];
    short.extend(steps.iter().flatten().copied());
    short.push(Command::ClipEnd);
    let other: Vec<Vec<Command>> = (0..16)
        .map(|at| vec![step(0, at * 240, 40, Condition::Always), clip_note((0, 67, at * 240, 100))])
        .collect();
    let swung = |set: SetPattern| SetPattern { swing_interval: 240, swing_delay: 80, ..set };
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&[
            mod_slot(0, 0, ModKind::Lfo, ModTarget::Shell(CUTOFF)),
            slot_param(0, 0, LFO_SHAPE, 1.0),
            slot_param(0, 0, LFO_RATE, 0.9),
            slot_param(0, 0, LFO_AMOUNT, 0.9),
            mod_slot(0, 1, ModKind::Lfo, ModTarget::Shell(LEVEL)),
            slot_param(0, 1, LFO_SYNC, 5.0 / 7.0),
            slot_param(0, 1, LFO_AMOUNT, 0.2),
        ])
        .send(&short)
        .send(&stepped_clip(1, &other))
        .send(&[
            Command::SetPattern(swung(pattern(0, 1, &[(0, 0)]))),
            Command::SetPattern(pattern(1, 1, &[(0, 1)])),
        ])
        .send(&song(&[song_row(0, 0, 2), song_row(1, 1, 1), song_row(2, 0, 1)]));
    rig
}

#[test]
fn explore_a_seeded_song_is_the_same_audio_however_the_host_asks_for_it() {
    let take = |chunk: usize| {
        let mut rig = busy_document();
        rig.send(&[Command::PlaySong(PlaySong { row: 0, seed: 77, run: 1 })]);
        rig.run_in(4 * 16 * STEP_FRAMES + 20_000, chunk);
        (rig.left.clone(), rig.right.clone())
    };
    let reference = take(128);
    assert!(loudness(&reference.0) > 1.0e-3);
    for chunk in [64, 500, 17, 1] {
        assert!(take(chunk) == reference, "chunks of {chunk}");
    }
}

#[test]
fn explore_a_seeded_song_is_the_same_audio_after_any_whole_number_of_idle_sub_blocks() {
    let take = |idle: usize| {
        let mut rig = busy_document();
        rig.run(idle);
        rig.send(&[Command::PlaySong(PlaySong { row: 0, seed: 77, run: 1 })]);
        rig.run(4 * 16 * STEP_FRAMES + 20_000)
    };
    let reference = take(0);
    let differing: Vec<(usize, usize)> = [400, 4_800, 16, 12_352]
        .into_iter()
        .map(|idle| {
            let heard = take(idle);
            (idle, heard.iter().zip(&reference).filter(|(a, b)| a.to_bits() != b.to_bits()).count())
        })
        .collect();
    assert!(
        differing.iter().all(|(_, frames)| *frames == 0),
        "(idle, frames differing): {differing:?}"
    );
}
