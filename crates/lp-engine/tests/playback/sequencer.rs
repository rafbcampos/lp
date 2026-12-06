use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{CUTOFF, LEVEL, MIX_PAN};
use lp_module::ParamId;
use proptest::prelude::*;

const CLOSED_HAT: f32 = 4.0 / 7.0;
const OPEN_HAT: f32 = 5.0 / 7.0;
const CLAP: f32 = 6.0 / 7.0;

fn stepped(steps: &[i32], bars: u32) -> Rig {
    let mut rig = Rig::new();
    let notes: Vec<Note> = steps.iter().map(|step| (0, 60, step * 240, 60)).collect();
    rig.send(&melodic(0, 0)).send(&clip(0, 0, &notes)).send(&[Command::SetPattern(pattern(
        0,
        bars,
        &[(0, 0)],
    ))]);
    rig
}

#[test]
fn steps_sound_at_their_ticks_and_loop_with_the_pattern() {
    let mut rig = stepped(&[0, 4, 6], 1);
    rig.send(&[play(0)]);
    let audio = rig.run(20 * STEP_FRAMES);
    assert_onsets(&audio, &[0, 24_000, 36_000, 96_000]);
}

#[test]
fn nothing_plays_until_the_transport_starts() {
    let mut rig = stepped(&[0, 4], 1);
    assert!(rig.run(48_000).iter().all(|sample| *sample == 0.0));
}

#[test]
fn stopping_releases_every_note_and_falls_silent() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&clip(0, 0, &[(0, 60, 0, 100_000)]))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    assert!(peak(&rig.run(24_000)) > 0.01);
    rig.send(&[Command::Stop]);
    rig.run(24_000);
    assert!(rig.run(24_000).iter().all(|sample| *sample == 0.0));
    assert_eq!({ rig.telemetry().last().expect("telemetry").playing }, 0);
}

#[test]
fn playing_again_starts_from_the_top() {
    let mut rig = stepped(&[0, 8], 1);
    rig.send(&[play(0)]);
    rig.run(4 * STEP_FRAMES);
    rig.send(&[Command::Stop]);
    rig.run(1_000);
    rig.send(&[play(0)]);
    let audio = rig.run(9 * STEP_FRAMES);
    assert_onsets(&audio, &[0, 48_000]);
}

#[test]
fn tempo_sets_how_long_a_step_is() {
    let mut rig = stepped(&[0, 4], 1);
    rig.send(&[Command::SetTempo(SetTempo { cbpm: 24_000 }), play(0)]);
    let audio = rig.run(6 * STEP_FRAMES);
    assert_onsets(&audio, &[0, 12_000]);
}

#[test]
fn swing_delays_the_off_steps_only() {
    let mut rig = stepped(&[0, 1, 2, 3], 1);
    let swung = SetPattern { swing_interval: 240, swing_delay: 80, ..pattern(0, 1, &[(0, 0)]) };
    rig.send(&[Command::SetPattern(swung), play(0)]);
    let audio = rig.run(5 * STEP_FRAMES);
    assert_onsets(&audio, &[0, 8_000, 12_000, 20_000]);
}

#[test]
fn a_shorter_clip_loops_inside_the_pattern_and_drifts_across_repeats() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&clip(0, 5 * STEP, &[(0, 60, 0, 60)]))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    let audio = rig.run(18 * STEP_FRAMES);
    assert_onsets(&audio, &[0, 30_000, 60_000, 90_000]);
}

#[test]
fn a_note_nudged_before_the_first_step_sounds_at_the_end_of_the_loop() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&clip(0, 0, &[(0, 60, -120, 60)]))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    let audio = rig.run(17 * STEP_FRAMES);
    assert_onsets(&audio, &[(BAR as usize - 120) * FRAMES_PER_TICK]);
}

#[test]
fn steps_past_the_end_of_the_loop_are_kept_but_not_played() {
    let mut rig = stepped(&[0, 20], 1);
    rig.send(&[play(0)]);
    assert_onsets(&rig.run(15 * STEP_FRAMES), &[0]);
}

#[test]
fn a_gate_ends_the_note_and_outlives_a_pattern_change() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&clip(0, 0, &[(0, 60, 3_600, 960)])).send(&[
        Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        Command::SetPattern(pattern(1, 1, &[])),
        play(0),
        Command::QueuePattern(QueuePattern { pattern: PatternId(1) }),
    ]);
    rig.run(16 * STEP_FRAMES);
    assert!(peak(&rig.run(STEP_FRAMES)) > 0.01, "rings across the pattern change");
    rig.run(3 * STEP_FRAMES);
    assert!(rig.run(STEP_FRAMES).iter().all(|sample| *sample == 0.0), "ends with its gate");
}

#[test]
fn a_queued_pattern_starts_at_the_next_bar_line() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&clip(0, 0, &[(0, 60, 0, 60)]))
        .send(&clip(1, 0, &[(0, 60, 480, 60)]))
        .send(&[
            Command::SetPattern(pattern(0, 4, &[(0, 0)])),
            Command::SetPattern(pattern(1, 1, &[(0, 1)])),
            play(0),
        ]);
    rig.run(STEP_FRAMES * 4);
    rig.send(&[Command::QueuePattern(QueuePattern { pattern: PatternId(1) })]);
    rig.run(STEP_FRAMES);
    let queued = *rig.telemetry().last().expect("telemetry");
    assert_eq!(({ queued.pattern }, { queued.queued }), (PatternId(0), PatternId(1)));
    let audio = rig.run(STEP_FRAMES * 14);
    assert_onsets(&audio, &[11 * STEP_FRAMES + 2 * STEP_FRAMES]);
    let now = *rig.telemetry().last().expect("telemetry");
    assert_eq!(({ now.pattern }, { now.queued }), (PatternId(1), PatternId::NONE));
    assert_eq!({ now.row_start }, u64::from(BAR));
}

#[test]
fn editing_a_clip_while_it_plays_takes_effect_at_once() {
    let mut rig = stepped(&[0], 1);
    rig.send(&[play(0)]);
    rig.run(2 * STEP_FRAMES);
    rig.send(&clip(0, 0, &[(0, 60, 4 * 240, 60)]));
    assert_onsets(&rig.run(3 * STEP_FRAMES), &[2 * STEP_FRAMES]);
}

#[test]
fn a_removed_clip_is_silent() {
    let mut rig = stepped(&[4], 1);
    rig.send(&[play(0)]);
    rig.run(STEP_FRAMES);
    rig.send(&[Command::ClipRemove(ClipRemove { clip: ClipId(0) })]);
    assert!(rig.run(6 * STEP_FRAMES).iter().all(|sample| *sample == 0.0));
}

#[test]
fn telemetry_follows_the_playhead() {
    let mut rig = stepped(&[0], 2);
    rig.run(4_800);
    rig.send(&[play(0)]);
    rig.run(48_000);
    let last = *rig.telemetry().last().expect("telemetry");
    assert_eq!({ last.playing }, 1);
    assert_eq!({ last.tempo_cbpm }, 12_000);
    assert_eq!({ last.row_start }, 192);
    assert_eq!({ last.tick }, { last.frame } / 25);
    assert!(last.track_peaks[0] >= 0.0);
}

#[test]
fn each_track_reports_its_own_peak() {
    let mut rig = Rig::new();
    rig.send(&melodic(3, 0)).send(&[live_on(3, 0, 60)]);
    rig.run(9_600);
    let peaks = rig.telemetry().last().expect("telemetry").track_peaks;
    assert!(peaks[3] > 0.01);
    assert!(peaks.iter().enumerate().all(|(track, peak)| track == 3 || *peak == 0.0));
}

#[test]
fn a_live_note_sounds_while_stopped_and_is_stamped_with_its_tick() {
    let mut rig = Rig::new();
    rig.send(&melodic(2, 7));
    rig.run(48_000);
    rig.send(&[live_on(2, 0, 64)]);
    assert!(peak(&rig.run(4_800)) > 0.01);
    rig.send(&[live_off(2, 0, 64)]);
    rig.run(24_000);
    assert!(rig.run(4_800).iter().all(|sample| *sample == 0.0));

    let stamps = rig.stamps();
    assert_eq!(stamps.len(), 2);
    let (on, off) = (stamps[0], stamps[1]);
    assert_eq!((on.track, on.row, on.pitch, on.velocity), (TrackId(2), RowId(0), 64, 127));
    assert_eq!(({ on.tick }, on.playing, { on.pattern }), (1_920, 0, PatternId::NONE));
    assert_eq!((off.pitch, off.velocity), (64, 0));
    assert!((2_111..=2_113).contains(&{ off.tick }), "{}", { off.tick });
}

#[test]
fn a_stamp_while_playing_says_which_pattern_and_since_when() {
    let mut rig = stepped(&[0], 1);
    rig.run(4_800);
    rig.send(&[play(0)]);
    rig.run(9_600);
    rig.send(&[live_on(0, 0, 70)]);
    rig.run(128);
    let stamp = rig.stamps()[0];
    assert_eq!((stamp.playing, { stamp.pattern }, { stamp.row_start }), (1, PatternId(0), 192));
    assert_eq!({ stamp.tick }, 576);
}

#[test]
fn while_recording_a_step_just_written_does_not_double_its_live_note() {
    let echo = |armed| {
        let mut rig = stepped(&[], 1);
        rig.send(&[Command::SetRecord(SetRecord { armed, window: 240 }), play(0)]);
        rig.run(4 * STEP_FRAMES - 2_000);
        rig.send(&[live_on(0, 0, 60)]);
        rig.run(512);
        rig.send(&[live_off(0, 0, 60)]);
        rig.run(900);
        rig.send(&clip(0, 0, &[(0, 60, 4 * 240, 60)]));
        let first = onsets(&rig.run(2 * STEP_FRAMES), 400).len();
        let second_pass = onsets(&rig.run(16 * STEP_FRAMES), 400).len();
        (first, second_pass)
    };
    let (during, next_pass) = echo(1);
    assert_eq!(during, 0, "the step it wrote is held back");
    assert_eq!(next_pass, 1, "and plays from the next pass on");
    assert_eq!(echo(0).0, 1, "only while recording");
}

#[test]
fn kit_rows_play_their_own_instruments() {
    let mut rig = Rig::new();
    rig.send(&[
        kit(0),
        instrument(0, "lp.drum"),
        instrument(1, "lp.drum"),
        kit_row(0, 0, 0, ChokeGroup::NONE),
        kit_row(0, 1, 1, ChokeGroup::NONE),
        source(0, param_of("lp.drum", "model"), 0.0),
        source(1, param_of("lp.drum", "model"), CLOSED_HAT),
    ]);
    rig.run(256);
    rig.send(&[live_on(0, 0, 36)]);
    let kick = rig.run(24_000);
    rig.run(96_000);
    rig.send(&[live_on(0, 1, 36)]);
    let hat = rig.run(24_000);
    let crossings = |s: &[f32]| s.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(peak(&kick) > 0.02 && peak(&hat) > 0.005);
    assert!(crossings(&hat[..4_800]) > 5 * crossings(&kick[..4_800]), "a hat is brighter");
}

fn hats(group: [ChokeGroup; 2]) -> Rig {
    let mut rig = Rig::new();
    let model = param_of("lp.drum", "model");
    rig.send(&[
        kit(0),
        instrument(0, "lp.drum"),
        instrument(1, "lp.drum"),
        source(0, model, CLOSED_HAT),
        source(1, model, OPEN_HAT),
        source(1, param_of("lp.drum", "decay"), 1.0),
        kit_row(0, 0, 0, group[0]),
        kit_row(0, 1, 1, group[1]),
    ]);
    rig.run(256);
    rig
}

#[test]
fn a_hit_chokes_the_other_rows_of_its_group_within_five_milliseconds() {
    let after_closed = |group| {
        let mut rig = hats(group);
        rig.send(&[live_on(0, 1, 36)]);
        rig.run(2_400);
        rig.send(&[Command::SetTrackState(SetTrackState { track: TrackId(0), mute: 0, solo: 0 })]);
        rig.send(&[live_on(0, 0, 36)]);
        rig.run(240);
        rig.telemetry();
        rig.run(3_200);
        rig.telemetry().last().expect("telemetry").active_voices
    };
    assert_eq!(
        after_closed([ChokeGroup(1), ChokeGroup(1)]),
        1,
        "the open hat is gone, the closed hat rings"
    );
    assert_eq!(after_closed([ChokeGroup(1), ChokeGroup(2)]), 2, "another group rings on");
    assert_eq!(after_closed([ChokeGroup::NONE, ChokeGroup::NONE]), 2, "no group rings on");
}

#[test]
fn a_choke_fades_rather_than_cuts() {
    let mut rig = hats([ChokeGroup(1), ChokeGroup(1)]);
    rig.send(&[shell(0, lp_engine::params::VELOCITY, 1.0), live_on(0, 1, 36)]);
    rig.run(2_400);
    let before = rig.left.len();
    rig.send(&[Command::LiveNoteOn(LiveNoteOn {
        track: TrackId(0),
        row: RowId(0),
        pitch: 36,
        velocity: 1,
    })]);
    rig.run(480);
    let tail = &rig.left[before..];
    assert!(peak(&tail[..32]) > 4.0 * peak(&tail[200..260]), "fading");
    assert!(peak(&tail[..48]) > 0.0, "not an instant cut");
}

fn lock(target: LockTarget, param: ParamId, value: f32, relative: bool) -> Command {
    Command::ClipLock(ClipLock { target, param, value, relative, ramp: false, random: 0.0 })
}

fn locked(locks: &[Command]) -> Rig {
    let mut rig = Rig::new();
    let mut commands = vec![
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 0 }),
        clip_note((0, 60, 0, 120)),
        clip_note((0, 60, 960, 120)),
    ];
    commands.extend_from_slice(locks);
    commands.extend([clip_note((0, 60, 1_920, 120)), Command::ClipEnd]);
    rig.send(&melodic(0, 0))
        .send(&commands)
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    rig
}

fn step_peaks(rig: &mut Rig) -> [f32; 3] {
    let audio = rig.run(12 * STEP_FRAMES);
    [0, 4, 8].map(|step| peak(&audio[step * STEP_FRAMES..(step + 2) * STEP_FRAMES]))
}

#[test]
fn a_shell_lock_changes_only_the_voices_its_step_starts() {
    let [first, second, third] =
        step_peaks(&mut locked(&[lock(LockTarget::Shell, CUTOFF, 0.1, false)]));
    assert!(second < first * 0.3, "the locked step is filtered: {second} against {first}");
    assert!((third - first).abs() < first * 0.2, "the base value is untouched");
}

#[test]
fn a_relative_lock_adds_to_the_base_value() {
    let [first, second, _] = step_peaks(&mut locked(&[lock(LockTarget::Shell, LEVEL, -0.4, true)]));
    assert!(second < first * 0.3, "24 dB down: {second} against {first}");
}

#[test]
fn a_source_lock_changes_the_sound_of_its_step() {
    let help = lp_engine::modules()
        .iter()
        .find(|module| module.id == "lp.va")
        .and_then(|module| module.params.iter().find(|param| param.main))
        .expect("a main parameter");
    let plain = locked(&[]).run(12 * STEP_FRAMES);
    let value = if help.default > 0.5 { 0.0 } else { 1.0 };
    let varied = locked(&[lock(LockTarget::Source, help.id, value, false)]).run(12 * STEP_FRAMES);
    assert_eq!(plain[..4 * STEP_FRAMES], varied[..4 * STEP_FRAMES]);
    assert_ne!(plain[4 * STEP_FRAMES..6 * STEP_FRAMES], varied[4 * STEP_FRAMES..6 * STEP_FRAMES]);
}

#[test]
fn a_track_lock_holds_until_the_tracks_next_step() {
    let mut rig = locked(&[lock(LockTarget::TrackMix, MIX_PAN, 0.0, false)]);
    rig.run(12 * STEP_FRAMES);
    let right =
        |step: usize| peak(&rig.right[step * STEP_FRAMES + 2_000..(step + 1) * STEP_FRAMES]);
    assert!(right(0) > 0.01);
    assert!(right(4) < right(0) * 0.01, "panned hard left");
    assert!((right(8) - right(0)).abs() < right(0) * 0.2, "back at the next step");
}

#[test]
fn mute_silences_and_solo_isolates() {
    let peaks = |mute: u8, solo: u8| {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&melodic(1, 1));
        rig.send(&[
            Command::SetTrackState(SetTrackState { track: TrackId(0), mute, solo: 0 }),
            Command::SetTrackState(SetTrackState { track: TrackId(1), mute: 0, solo }),
            mix(0, MIX_PAN, 0.0),
            mix(1, MIX_PAN, 1.0),
        ]);
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 60), live_on(1, 0, 60)]);
        rig.run(9_600);
        (peak(&rig.left[4_800..]), peak(&rig.right[4_800..]))
    };
    let both = peaks(0, 0);
    assert!(both.0 > 0.01 && both.1 > 0.01);
    assert_eq!(peaks(1, 0), (0.0, both.1));
    assert_eq!(peaks(0, 1), (0.0, both.1));
}

#[test]
fn swapping_the_source_while_it_sounds_does_not_click_or_stick() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[live_on(0, 0, 45)]);
    rig.run(9_600);
    rig.send(&[instrument(0, "lp.drum")]);
    rig.run(2_400);
    let jump = rig.left[9_500..12_000]
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    let before =
        rig.left[..9_500].windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(jump <= before * 1.2, "step of {jump} against {before} while playing");
    assert_eq!({ rig.telemetry().last().expect("telemetry").active_voices }, 0);
    rig.send(&[live_on(0, 0, 36)]);
    assert!(peak(&rig.run(9_600)) > 0.01, "the new source plays");
}

#[test]
fn a_track_never_uses_more_voices_than_it_may() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0));
    let notes: Vec<Command> = (40..60).map(|pitch| live_on(0, 0, pitch)).collect();
    rig.send(&notes);
    rig.run(4_800);
    assert_eq!({ rig.telemetry().last().expect("telemetry").active_voices }, 8);
}

#[test]
fn legato_moves_the_pitch_without_a_second_voice() {
    use lp_engine::params::{GLIDE, VOICE_MODE};
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[shell(0, VOICE_MODE, 1.0), shell(0, GLIDE, 0.0)]);
    rig.run(256);
    rig.send(&[live_on(0, 0, 57)]);
    rig.run(9_600);
    rig.send(&[live_on(0, 0, 69)]);
    let audio = rig.run(48_000);
    assert_eq!({ rig.telemetry().last().expect("telemetry").active_voices }, 1);
    let crossings = audio.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    assert!(crossings >= 430, "moved up to A4: {crossings} cycles");
}

#[test]
fn glide_slides_instead_of_jumping() {
    use lp_engine::params::{GLIDE, VOICE_MODE};
    let cycles = |glide: f32| {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&[shell(0, VOICE_MODE, 0.5), shell(0, GLIDE, glide)]);
        rig.run(256);
        rig.send(&[live_on(0, 0, 33)]);
        rig.run(9_600);
        rig.send(&[live_on(0, 0, 69)]);
        let audio = rig.run(12_000);
        audio.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count()
    };
    assert!(cycles(0.5) * 2 < cycles(0.0), "still on its way up");
}

#[test]
fn audio_does_not_depend_on_the_host_buffer_size() {
    let render = |chunk| {
        let mut rig = stepped(&[0, 3, 6, 9], 1);
        rig.send(&[play(0)]);
        rig.run_in(8 * STEP_FRAMES, chunk)
    };
    let reference = render(128);
    for chunk in [1, 37, 441] {
        assert_eq!(render(chunk), reference, "host buffer of {chunk} frames");
    }
}

#[test]
fn commands_for_things_that_do_not_exist_are_ignored() {
    let mut rig = Rig::new();
    rig.send(&[
        live_on(200, 0, 60),
        live_on(0, 200, 60),
        play(9_999),
        Command::QueuePattern(QueuePattern { pattern: PatternId(4_000) }),
        Command::SetInstrument(SetInstrument {
            instrument: InstrumentId(900),
            module: ModuleNumber(900),
        }),
        Command::SetInsert(SetInsert {
            chain: ChainPlace::Bus(BusId(9)),
            slot: SlotId(9),
            module: ModuleNumber(0),
        }),
        Command::SetParam(SetParam {
            place: ParamPlace::KitRowMix(TrackId(99), RowId(99)),
            param: ParamId(77),
            value: 1.0,
        }),
        Command::SetTrack(SetTrack {
            track: TrackId(99),
            kind: TRACK_KIT,
            instrument: InstrumentId(0),
        }),
        Command::ClipEnd,
        clip_note((0, 60, 0, 10)),
        Command::SetFocus(SetFocus { track: TrackId(88), insert: None }),
    ]);
    assert!(rig.run(9_600).iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_scope_shows_the_focused_track() {
    use lp_engine::reply::Reply;
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[
        Command::SetFocus(SetFocus { track: TrackId(0), insert: None }),
        live_on(0, 0, 60),
    ]);
    rig.run(9_600);
    let loudest = rig
        .replies
        .iter()
        .filter_map(|reply| match reply {
            Reply::Scope(scope) => Some(peak(&{ scope.frames })),
            Reply::Telemetry(_)
            | Reply::NoteStamp(_)
            | Reply::SongEnded(_)
            | Reply::ParamStamp(_)
            | Reply::RecordChunk(_)
            | Reply::RecordStopped(_)
            | Reply::SampleRefused(_)
            | Reply::Lost(_) => None,
        })
        .fold(0.0, f32::max);
    assert!(loudest > 0.01);
}

#[test]
fn a_swapped_source_takes_over_even_while_steps_keep_retriggering() {
    let after_swap = |swap: bool| {
        let mut rig = Rig::new();
        let first = if swap { "lp.drum" } else { "lp.va" };
        rig.send(&[
            kit(0),
            instrument(0, first),
            kit_row(0, 0, 0, ChokeGroup::NONE),
            Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        ]);
        rig.send(&clip(0, 0, &[(0, 60, 0, 120), (0, 60, 960, 120), (0, 60, 1_920, 120)]));
        rig.run(256);
        rig.send(&[live_on(0, 0, 60)]);
        rig.run(512);
        rig.send(&[instrument(0, "lp.va"), play(0)]);
        rig.run(96_000);
        rig.run(48_000)
    };
    assert_eq!(after_swap(true), after_swap(false), "only the new source plays");
}

#[test]
fn a_parameter_set_after_a_swap_belongs_to_the_new_source() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[live_on(0, 0, 45)]);
    rig.run(9_600);
    rig.send(&[instrument(0, "lp.va"), shell(0, LEVEL, 0.0)]);
    rig.run(9_600);
    rig.send(&[live_on(0, 0, 45)]);
    assert!(peak(&rig.run(9_600)) < 0.002, "the new source is turned down");
}

#[test]
fn stealing_a_voice_that_is_already_fading_never_makes_it_louder() {
    use lp_engine::params::VELOCITY;
    let quiet = |pitch| {
        Command::LiveNoteOn(LiveNoteOn { track: TrackId(0), row: RowId(0), pitch, velocity: 1 })
    };
    let ratio = |offset: usize| {
        let mut rig = Rig::with(&lp_engine::Limits { voices: 2, ..lp_engine::Limits::FULL });
        rig.send(&melodic(0, 0)).send(&[shell(0, VELOCITY, 1.0)]);
        rig.run(256);
        rig.send(&[live_on(0, 0, 81)]);
        rig.run(9_600 + offset * 16);
        let held = peak(&rig.left[9_000..]);
        rig.send(&[quiet(81)]);
        rig.run(112);
        rig.send(&[quiet(60)]);
        peak(&rig.run(32)) / held
    };
    let loudest = (0..8).map(ratio).fold(0.0, f32::max);
    assert!(loudest < 0.35, "{loudest} of the held level");
}

fn pan_lock(value: f32) -> Command {
    lock(LockTarget::TrackMix, MIX_PAN, value, false)
}

fn locked_clip(number: u16, steps: &[(i32, &[Command])]) -> Vec<Command> {
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(number), length: 0 })];
    for (step, locks) in steps {
        commands.push(clip_note((0, 60, step * 240, 120)));
        commands.extend_from_slice(locks);
    }
    commands.push(Command::ClipEnd);
    commands
}

fn plays_centred(rig: &mut Rig) -> bool {
    rig.send(&[live_on(0, 0, 60)]);
    rig.run(2_400);
    let start = rig.left.len();
    rig.run(2_400);
    rig.send(&[live_off(0, 0, 60)]);
    peak(&rig.right[start..]) > 0.5 * peak(&rig.left[start..])
}

#[test]
fn a_track_lock_ends_when_the_next_pattern_gives_the_track_no_steps() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&locked_clip(0, &[(0, &[pan_lock(0.0)])])).send(&[
        Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        Command::SetPattern(pattern(1, 1, &[])),
        play(0),
        Command::QueuePattern(QueuePattern { pattern: PatternId(1) }),
    ]);
    rig.run(8 * STEP_FRAMES);
    assert!(!plays_centred(&mut rig), "locked hard left while the pattern plays");
    rig.run(10 * STEP_FRAMES);
    assert!(plays_centred(&mut rig));
}

#[test]
fn a_track_lock_ends_when_its_clip_is_emptied_or_removed() {
    let edits = [
        clip(0, 0, &[]),
        vec![Command::ClipRemove(ClipRemove { clip: ClipId(0) })],
        vec![Command::SetPattern(pattern(0, 1, &[]))],
        vec![Command::SetPattern(SetPattern { length: 0, ..pattern(0, 1, &[]) })],
        clip(0, 0, &[(0, 60, 30 * 240, 60)]),
    ];
    for (index, edit) in edits.iter().enumerate() {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0))
            .send(&locked_clip(0, &[(0, &[pan_lock(0.0)])]))
            .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
        rig.run(STEP_FRAMES);
        rig.send(edit);
        rig.run(STEP_FRAMES);
        assert!(plays_centred(&mut rig), "edit {index}");
    }
}

fn bus_wet_lock(value: f32) -> Command {
    let feedback = param_of("lp.delay", "feedback");
    Command::ClipLock(ClipLock {
        target: LockTarget::MasterInsert(SlotId(0)),
        relative: false,
        param: feedback,
        value,
        ramp: false,
        random: 0.0,
    })
}

fn echo_after(steps: &[(i32, &[Command])], other: &[(i32, &[Command])], until: usize) -> f32 {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&melodic(1, 1)).send(&melodic(2, 2));
    for track in 0..2 {
        rig.send(&[mix(track, lp_engine::params::MIX_LEVEL, 0.0)]);
    }
    rig.send(&locked_clip(0, steps)).send(&locked_clip(1, other)).send(&[
        Command::SetInsert(SetInsert {
            chain: ChainPlace::Master,
            slot: SlotId(0),
            module: module("lp.delay"),
        }),
        Command::SetParam(SetParam {
            place: ParamPlace::MasterInsert(SlotId(0)),
            param: param_of("lp.delay", "feedback"),
            value: 0.0,
        }),
        Command::SetPattern(pattern(0, 4, &[(0, 0), (1, 1)])),
        play(0),
    ]);
    rig.run(until * STEP_FRAMES);
    rig.send(&[live_on(2, 0, 60)]);
    rig.run(2_400);
    rig.send(&[live_off(2, 0, 60)]);
    rig.run(90_000);
    peak(&rig.run(24_000))
}

#[test]
fn one_track_ending_its_lock_leaves_another_tracks_lock_of_the_same_parameter() {
    let mine = bus_wet_lock(0.95);
    let other = bus_wet_lock(0.1);
    let alone = echo_after(&[(0, &[mine])], &[], 4);
    let released = echo_after(&[(0, &[])], &[], 4);
    assert!(alone > 10.0 * released.max(1.0e-6), "{alone} against {released}");

    let after_other_ended = echo_after(&[(0, &[mine])], &[(1, &[other]), (2, &[])], 4);
    assert!(after_other_ended > alone * 0.5, "{after_other_ended} against {alone}");

    let newest_wins = echo_after(&[(0, &[mine])], &[(1, &[other])], 4);
    assert!(newest_wins < alone * 0.2, "{newest_wins} against {alone}");
}

#[test]
fn a_full_chord_with_every_lock_filled_holds_them_all() {
    let eq_lock = |param: u16| lock(LockTarget::TrackEq, ParamId(param), 0.6, false);
    let mut commands = vec![Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 0 })];
    for pitch in [60, 62, 64, 65, 67, 69] {
        commands.push(clip_note((0, pitch, 0, 120)));
        commands.extend((0..7).map(eq_lock));
        commands.push(pan_lock(0.0));
    }
    commands.push(Command::ClipEnd);
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&commands)
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    rig.run(4 * STEP_FRAMES);
    assert!(!plays_centred(&mut rig), "the eighth lock holds too");
}

#[test]
fn a_kit_step_on_every_row_with_every_lock_filled_holds_them_all() {
    let mut commands = vec![
        kit(0),
        instrument(0, "lp.va"),
        shell(0, lp_engine::params::SUSTAIN, 1.0),
        Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 0 }),
    ];
    commands.extend((0..16).map(|row| kit_row(0, row, 0, ChokeGroup::NONE)));
    for row in 0..16_u8 {
        commands.push(clip_note((row, 60, 0, 120)));
        for param in 0..8_u8 {
            let locked = if row < 2 {
                lock(LockTarget::TrackEq, ParamId(u16::from((row * 8 + param) % 12)), 0.5, false)
            } else if row == 15 && param == 7 {
                pan_lock(0.0)
            } else {
                lock(
                    LockTarget::Insert(SlotId(0)),
                    ParamId(u16::from(row) * 8 + u16::from(param)),
                    0.5,
                    false,
                )
            };
            commands.push(locked);
        }
    }
    commands.extend([Command::ClipEnd, play(0)]);
    let mut rig = Rig::new();
    rig.send(&commands);
    rig.run(4 * STEP_FRAMES);
    assert!(!plays_centred(&mut rig), "the last row's last lock holds");
}

fn switching(old: &[Note], new: &[Note]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&clip(0, 0, old)).send(&clip(1, 0, new)).send(&[
        Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        Command::SetPattern(pattern(1, 1, &[(0, 1)])),
        play(0),
    ]);
    rig.run(2 * STEP_FRAMES);
    rig.send(&[Command::QueuePattern(QueuePattern { pattern: PatternId(1) })]);
    rig
}

#[test]
fn a_switch_plays_the_new_patterns_pickup_and_not_the_old_ones() {
    let mut rig = switching(&[(0, 60, -120, 60)], &[(0, 60, -480, 60)]);
    let audio = rig.run(30 * STEP_FRAMES);
    let bar = 16 * STEP_FRAMES;
    let pickup = 2 * STEP_FRAMES;
    assert_onsets(&audio, &[bar - 2 * pickup, 2 * bar - 2 * pickup]);
}

#[test]
fn a_switch_mid_pattern_also_drops_the_old_pickup_and_plays_the_new_one() {
    let mut rig = Rig::new();
    let swung = |set: SetPattern| SetPattern { swing_interval: 480, swing_delay: 100, ..set };
    rig.send(&melodic(0, 0))
        .send(&clip(0, 0, &[(0, 60, -120, 60)]))
        .send(&clip(1, 0, &[(0, 60, -960, 60)]))
        .send(&[
            Command::SetPattern(pattern(0, 4, &[(0, 0)])),
            Command::SetPattern(swung(pattern(1, 1, &[(0, 1)]))),
            play(0),
            Command::QueuePattern(QueuePattern { pattern: PatternId(1) }),
        ]);
    let bar = 16 * STEP_FRAMES;
    let pickup = 4 * STEP_FRAMES;
    assert_onsets(&rig.run(2 * bar), &[bar - pickup, 2 * bar - pickup]);
}

#[test]
fn notes_before_the_switch_still_belong_to_the_old_pattern() {
    let mut rig = switching(&[(0, 60, 3_360, 60), (0, 60, -120, 60)], &[(0, 60, 0, 60)]);
    let audio = rig.run(16 * STEP_FRAMES);
    assert_onsets(&audio, &[12 * STEP_FRAMES, 14 * STEP_FRAMES]);
}

#[test]
fn a_lock_on_a_pickup_holds_into_the_new_pattern() {
    let mut rig = Rig::new();
    let mut pickup = vec![Command::ClipBegin(ClipBegin { clip: ClipId(1), length: 0 })];
    pickup.extend([clip_note((0, 60, -480, 120)), pan_lock(0.0), Command::ClipEnd]);
    rig.send(&melodic(0, 0)).send(&pickup).send(&[
        Command::SetPattern(pattern(0, 1, &[])),
        Command::SetPattern(pattern(1, 1, &[(0, 1)])),
        play(0),
        Command::QueuePattern(QueuePattern { pattern: PatternId(1) }),
    ]);
    rig.run(13 * STEP_FRAMES);
    assert!(plays_centred(&mut rig), "before the pickup");
    rig.run(STEP_FRAMES);
    assert!(!plays_centred(&mut rig), "after the pickup, before the switch");
    rig.run(3 * STEP_FRAMES);
    assert!(!plays_centred(&mut rig), "after the switch");
}

fn unread(rig: &mut Rig) {
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    for _ in 0..3 * 48_000 / 128 {
        rig.audio.process(&mut left, &mut right);
    }
}

#[test]
fn a_note_is_stamped_even_when_reports_have_piled_up() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&[Command::SetFocus(SetFocus { track: TrackId(0), insert: None })]);
    unread(&mut rig);
    for _ in 0..20 {
        rig.send(&[live_on(0, 0, 60), live_off(0, 0, 60)]);
        unread(&mut rig);
    }
    rig.run(1_024);
    assert_eq!(rig.stamps().len(), 40);
}

#[test]
fn a_scope_is_reported_whole_or_not_at_all() {
    use lp_engine::reply::{Reply, SCOPE_CHUNK, SCOPE_FRAMES};
    for notes in 0..18 {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0))
            .send(&[Command::SetFocus(SetFocus { track: TrackId(0), insert: None })]);
        rig.send(&vec![live_on(0, 0, 60); notes]);
        unread(&mut rig);
        rig.run(9_600);
        let firsts: Vec<usize> = rig
            .replies
            .iter()
            .filter_map(|reply| match reply {
                Reply::Scope(scope) => Some(usize::from({ scope.first })),
                Reply::Telemetry(_)
                | Reply::NoteStamp(_)
                | Reply::SongEnded(_)
                | Reply::ParamStamp(_)
                | Reply::RecordChunk(_)
                | Reply::RecordStopped(_)
                | Reply::SampleRefused(_)
                | Reply::Lost(_) => None,
            })
            .collect();
        let whole: Vec<usize> = (0..SCOPE_FRAMES).step_by(SCOPE_CHUNK).collect();
        assert_ne!(firsts, [0_usize; 0]);
        for scope in firsts.chunks(whole.len()) {
            assert_eq!(scope, whole, "after {notes} notes");
        }
    }
}

fn drifting(number: u16) -> Vec<Command> {
    vec![
        source(number, param_of("lp.va", "spread"), 0.0),
        source(number, param_of("lp.va", "drift"), 1.0),
    ]
}

fn noise_only(number: u16) -> Vec<Command> {
    vec![
        source(number, param_of("lp.va", "noise"), 1.0),
        source(number, param_of("lp.va", "spread"), 0.0),
        source(number, param_of("lp.va", "drift"), 0.0),
    ]
}

fn likeness(a: &[f32], b: &[f32]) -> f32 {
    let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>();
    dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
}

fn apart(setup: &[Command], notes: &[Command]) -> (Vec<f32>, Vec<f32>) {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&melodic(1, 1)).send(setup);
    rig.send(&[mix(0, MIX_PAN, 0.0), mix(1, MIX_PAN, 1.0)]);
    rig.run(9_600);
    rig.send(notes);
    rig.run(9_600);
    (rig.left[9_600..].to_vec(), rig.right[9_600..].to_vec())
}

#[test]
fn instruments_built_together_do_not_share_their_noise_or_drift() {
    let together = [live_on(0, 0, 20), live_on(1, 0, 20)];
    let noise: Vec<Command> = [noise_only(0), noise_only(1)].concat();
    let (left, right) = apart(&noise, &together);
    assert!(likeness(&left, &right) < 0.995, "noise {}", likeness(&left, &right));
    let drift = [drifting(0), drifting(1)].concat();
    let (left, right) = apart(&drift, &together);
    assert_ne!(left, right, "drift");
}

#[test]
fn voices_started_together_on_one_instrument_do_not_share_their_drift() {
    let mut one_instrument = drifting(0);
    one_instrument.push(Command::SetTrack(SetTrack {
        track: TrackId(1),
        kind: TRACK_MELODIC,
        instrument: InstrumentId(0),
    }));
    let (left, right) = apart(&one_instrument, &[live_on(0, 0, 60), live_on(1, 0, 60)]);
    assert_ne!(left, right);
}

#[test]
fn hits_started_together_do_not_share_their_noise() {
    let mut rig = Rig::new();
    let model = param_of("lp.drum", "model");
    let row_pan = |row, value| {
        let place = ParamPlace::KitRowMix(TrackId(0), RowId(row));
        Command::SetParam(SetParam { place, param: MIX_PAN, value })
    };
    rig.send(&[
        kit(0),
        instrument(0, "lp.drum"),
        source(0, model, CLAP),
        kit_row(0, 0, 0, ChokeGroup::NONE),
        kit_row(0, 1, 0, ChokeGroup::NONE),
        row_pan(0, 0.0),
        row_pan(1, 1.0),
    ]);
    rig.run(4_800);
    rig.send(&[live_on(0, 0, 36), live_on(0, 1, 36)]);
    rig.run(4_800);
    assert!(likeness(&rig.left[4_800..], &rig.right[4_800..]) < 0.5, "two claps");
}

#[test]
fn the_same_commands_always_give_the_same_noise_and_drift() {
    let render = || {
        let notes = [live_on(0, 0, 60), live_on(0, 0, 64), live_on(1, 0, 60)];
        apart(&[noise_only(0), noise_only(1)].concat(), &notes)
    };
    assert_eq!(render(), render());
}

fn loop_edge(notes: &[Note]) -> Vec<f32> {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&clip(0, 4 * STEP, notes))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    rig.run(30_000);
    rig.left[23_900..25_500].to_vec()
}

#[test]
fn a_note_just_before_the_loop_restarts_sounds_beside_the_first_of_the_next_lap() {
    let last = (0, 60, 959, 30);
    let first = (0, 67, 0, 30);
    let both = loop_edge(&[last, first]);
    let mixed: Vec<f32> = loop_edge(&[last])
        .iter()
        .zip(loop_edge(&[first]))
        .map(|(last, first)| last + first)
        .collect();
    assert!(peak(&loop_edge(&[last])) > 0.01 && peak(&loop_edge(&[first])) > 0.01);
    let gap = both.iter().zip(&mixed).map(|(both, mixed)| (both - mixed).abs()).fold(0.0, f32::max);
    assert!(gap < 1.0e-4, "differs from the two notes together by {gap}");
}

const TICKS_TO_TELL_NOTES_APART: i64 = 80;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn every_step_sounds_once_however_the_host_splits_its_buffers(
        steps in prop::collection::btree_map(0_i32..12, -60_i32..=60, 1..6),
        loop_steps in 1_u32..=12,
        swing_delay in 0_u16..=80,
        splits in prop::collection::vec(1_usize..700, 1..12),
    ) {
        let notes: Vec<Note> =
            steps.iter().map(|(step, offset)| (0, 60, step * 240 + offset, 30)).collect();
        let length = loop_steps * STEP;
        let span = i64::from(length);
        let swing = lp_module::Swing { interval: 240, delay: swing_delay };
        let mut sounding: Vec<i64> = notes
            .iter()
            .map(|(_, _, tick, _)| i64::from(*tick))
            .filter(|tick| *tick < span)
            .flat_map(|tick| (0..30).map(move |lap| swing.warp(lap * span + tick)))
            .collect();
        sounding.sort_unstable();
        prop_assume!(sounding.windows(2).all(|pair| pair[1] - pair[0] >= TICKS_TO_TELL_NOTES_APART));
        let mut expected: Vec<usize> = sounding
            .iter()
            .filter_map(|tick| usize::try_from(*tick).ok())
            .map(|tick| tick * FRAMES_PER_TICK)
            .collect();
        let first_unheard = expected.partition_point(|frame| *frame < 28 * STEP_FRAMES);
        let end = expected.get(first_unheard).copied().unwrap_or(29 * STEP_FRAMES);
        expected.truncate(first_unheard);
        let frames = end - 48;
        let mut rig = Rig::new();
        let swung = SetPattern { swing_interval: 240, swing_delay, ..pattern(0, 1, &[(0, 0)]) };
        rig.send(&melodic(0, 0))
            .send(&clip(0, length, &notes))
            .send(&[Command::SetPattern(swung), play(0)]);
        let mut splits = splits.iter().cycle();
        while rig.left.len() < frames {
            let left = frames - rig.left.len();
            let chunk = splits.next().copied().unwrap_or(left).min(left);
            rig.run_in(chunk, chunk);
        }
        assert_onsets(&rig.left, &expected);
    }
}

fn mono_drum() -> Rig {
    let mut rig = Rig::new();
    rig.send(&[
        instrument(0, "lp.drum"),
        shell(0, lp_engine::params::VOICE_MODE, 0.5),
        Command::SetTrack(SetTrack {
            track: TrackId(0),
            kind: TRACK_MELODIC,
            instrument: InstrumentId(0),
        }),
    ]);
    rig.run(256);
    rig
}

#[test]
fn a_mono_voice_strikes_a_drum_again_on_every_note() {
    let mut rig = mono_drum();
    let hit = |rig: &mut Rig| {
        rig.send(&[live_on(0, 0, 48)]);
        let heard = peak(&rig.run(12_000));
        rig.send(&[live_off(0, 0, 48)]);
        heard
    };
    let first = hit(&mut rig);
    for _ in 0..3 {
        let again = hit(&mut rig);
        assert!(again > 0.7 * first, "{again} after {first}");
    }
}

fn filter_cutoff_lock(value: f32, relative: bool) -> Command {
    lock(LockTarget::MasterInsert(SlotId(0)), param_of("lp.filter", "cutoff"), value, relative)
}

fn on_the_master(module_id: &str) -> Command {
    Command::SetInsert(SetInsert {
        chain: ChainPlace::Master,
        slot: SlotId(0),
        module: module(module_id),
    })
}

#[test]
fn a_lock_held_on_an_effect_is_forgotten_with_it() {
    let heard = |locks: &[Command]| {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&melodic(1, 1)).send(&melodic(2, 2));
        for track in 0..2 {
            rig.send(&[mix(track, lp_engine::params::MIX_LEVEL, 0.0)]);
        }
        rig.send(&locked_clip(0, &[(0, locks)]))
            .send(&locked_clip(1, &[(0, locks), (2, &[])]))
            .send(&[
                on_the_master("lp.delay"),
                Command::SetPattern(pattern(0, 4, &[(0, 0), (1, 1)])),
                play(0),
            ]);
        rig.run(STEP_FRAMES);
        rig.send(&locked_clip(0, &[(0, &[])]))
            .send(&locked_clip(1, &[(0, &[]), (2, &[])]))
            .send(&[on_the_master("lp.filter")]);
        rig.run(2 * STEP_FRAMES);
        rig.send(&[live_on(2, 0, 60)]);
        rig.run(12_000)
    };
    let target = LockTarget::MasterInsert(SlotId(0));
    let stale: Vec<Command> =
        (0..8).map(|param| lock(target, ParamId(param), 0.0, false)).collect();
    assert!(peak(&heard(&[])) > 0.01);
    assert_eq!(heard(&stale), heard(&[]));
}

#[test]
fn a_held_relative_lock_follows_the_base_value() {
    let level = |base: f32, later: f32| {
        let set = |value| {
            Command::SetParam(SetParam {
                place: ParamPlace::MasterInsert(SlotId(0)),
                param: param_of("lp.filter", "cutoff"),
                value,
            })
        };
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0))
            .send(&melodic(1, 1))
            .send(&locked_clip(0, &[(0, &[filter_cutoff_lock(-0.25, true)])]))
            .send(&[
                mix(0, lp_engine::params::MIX_LEVEL, 0.0),
                on_the_master("lp.filter"),
                set(base),
                Command::SetPattern(pattern(0, 4, &[(0, 0)])),
                play(0),
            ]);
        rig.run(STEP_FRAMES);
        rig.send(&[set(later)]);
        rig.run(STEP_FRAMES);
        rig.send(&[live_on(1, 0, 84)]);
        peak(&rig.run(12_000)[6_000..])
    };
    let (moved, always, closed) = (level(0.4, 1.0), level(1.0, 1.0), level(0.4, 0.4));
    assert!(closed < 0.5 * always, "the base value is heard: {closed} against {always}");
    assert!((moved - always).abs() < 0.05 * always, "{moved} against {always}");
}

#[test]
fn a_knob_turned_while_recording_is_stamped_with_where_the_song_was() {
    let turn = Command::SetParam(SetParam {
        place: ParamPlace::InstrumentShell(InstrumentId(0)),
        param: CUTOFF,
        value: 0.25,
    });
    let mut rig = stepped(&[0, 4], 1);
    rig.send(&[turn]);
    rig.run(256);
    rig.send(&[Command::SetRecord(SetRecord { armed: 1, window: 240 }), turn]);
    rig.run(256);
    assert_eq!(rig.param_stamps(), [], "nothing is stamped until the song plays");
    rig.send(&[play(0)]);
    rig.run(3 * STEP_FRAMES);
    let before = rig.last();
    rig.send(&[turn]);
    rig.run(256);
    let [stamp] = rig.param_stamps()[..] else { panic!("one turn, one stamp") };
    let Command::SetParam(sent) = turn else { panic!("a turn") };
    assert_eq!(stamp.set(), Some(sent));
    assert_eq!(({ stamp.row_start }, { stamp.pattern }), ({ before.row_start }, PatternId(0)));
    let into_the_bar = { stamp.tick } - { stamp.row_start };
    assert!((3 * 240..3 * 240 + 12).contains(&into_the_bar), "{into_the_bar}");
    rig.send(&[Command::SetRecord(SetRecord { armed: 0, window: 0 }), turn]);
    rig.run(256);
    assert_eq!(rig.param_stamps().len(), 1, "and none once recording is off");
}
