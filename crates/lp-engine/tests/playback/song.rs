use crate::support::*;
use lp_engine::Limits;
use lp_engine::command::*;
use lp_engine::params::MIX_PAN;
use lp_engine::reply::NO_SONG_ROW;
use lp_module::Swing;
use proptest::prelude::*;

const BAR_FRAMES: usize = 16 * STEP_FRAMES;

fn at_step(step: i32) -> Note {
    (0, 60, step * 240, 60)
}

fn patterns(notes: &[&[Note]], bars: u32) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0));
    for (number, notes) in (0_u16..).zip(notes) {
        rig.send(&clip(number, 0, notes));
        rig.send(&[Command::SetPattern(pattern(number, bars, &[(0, number)]))]);
    }
    rig
}

fn three_patterns() -> Rig {
    patterns(&[&[at_step(0)], &[at_step(4)], &[at_step(8)]], 1)
}

#[test]
fn rows_follow_each_other_on_the_tick_after_their_repeats() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 0, 2), song_row(1, 2, 1), song_row(2, 1, 1)]))
        .send(&[play_song(0, 1)]);
    let audio = rig.run(5 * BAR_FRAMES);
    assert_onsets(
        &audio,
        &[0, BAR_FRAMES, 2 * BAR_FRAMES + 8 * STEP_FRAMES, 3 * BAR_FRAMES + 4 * STEP_FRAMES],
    );
    assert_eq!(rig.ended_runs(), [1]);
}

#[test]
fn a_song_starts_at_the_row_it_is_given() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 0, 4), song_row(1, 1, 1), song_row(2, 2, 1)]))
        .send(&[play_song(1, 1)]);
    let audio = rig.run(3 * BAR_FRAMES);
    assert_onsets(&audio, &[4 * STEP_FRAMES, BAR_FRAMES + 8 * STEP_FRAMES]);
}

#[test]
fn telemetry_and_stamps_follow_the_sounding_row() {
    let mut rig = three_patterns();
    rig.run(4_800);
    assert_eq!({ rig.last().song_row }, NO_SONG_ROW);
    rig.send(&song(&[song_row(0, 0, 1), song_row(1, 2, 2)])).send(&[play_song(0, 1)]);
    rig.run(BAR_FRAMES / 2);
    let first = rig.last();
    assert_eq!(({ first.song_row }, { first.pattern }), (0, PatternId(0)));
    assert_eq!({ first.row_start }, 192);
    rig.run(2 * BAR_FRAMES);
    rig.send(&[live_on(0, 0, 72)]);
    rig.run(3_200);
    let second = rig.last();
    assert_eq!(({ second.song_row }, { second.pattern }), (1, PatternId(2)));
    assert_eq!({ second.row_start }, 192 + u64::from(BAR));
    let stamp = rig.stamps()[0];
    assert_eq!(
        (stamp.playing, { stamp.pattern }, { stamp.row_start }),
        (1, PatternId(2), 192 + u64::from(BAR))
    );
    rig.run(BAR_FRAMES);
    let over = rig.last();
    assert_eq!(
        (over.playing, { over.song_row }, { over.pattern }),
        (0, NO_SONG_ROW, PatternId::NONE)
    );
}

#[test]
fn the_next_rows_pickup_sounds_in_place_of_the_old_one() {
    let mut rig = patterns(&[&[(0, 60, -120, 60)], &[(0, 60, -480, 60), at_step(0)]], 1);
    rig.send(&song(&[song_row(0, 0, 2), song_row(1, 1, 1)])).send(&[play_song(0, 1)]);
    let audio = rig.run(4 * BAR_FRAMES);
    let pickup = 2 * STEP_FRAMES;
    assert_onsets(
        &audio,
        &[BAR_FRAMES - 120 * FRAMES_PER_TICK, 2 * BAR_FRAMES - pickup, 2 * BAR_FRAMES],
    );
}

#[test]
fn the_last_row_does_not_pick_up_into_a_lap_that_never_comes() {
    let mut rig = patterns(&[&[(0, 60, -120, 60), at_step(0)]], 1);
    rig.send(&song(&[song_row(0, 0, 1)])).send(&[play_song(0, 1)]);
    assert_onsets(&rig.run(2 * BAR_FRAMES), &[0]);
}

#[test]
fn a_note_rings_by_its_gate_across_rows() {
    let mut rig = patterns(&[&[(0, 60, 3_600, 960)], &[]], 1);
    rig.send(&song(&[song_row(0, 0, 1), song_row(1, 1, 1)])).send(&[play_song(0, 1)]);
    rig.run(16 * STEP_FRAMES);
    assert!(peak(&rig.run(STEP_FRAMES)) > 0.01, "rings into the next row");
    rig.run(3 * STEP_FRAMES);
    assert!(rig.run(STEP_FRAMES).iter().all(|sample| *sample == 0.0), "ends with its gate");
}

fn left_and_right() -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&melodic(1, 1));
    rig.send(&[mix(0, MIX_PAN, 0.0), mix(1, MIX_PAN, 1.0)]);
    rig
}

#[test]
fn a_muted_track_starts_no_steps_in_that_row_and_its_pickups_respect_the_new_row() {
    let mut rig = left_and_right();
    let notes = [at_step(0), (0, 60, -480, 60)];
    rig.send(&clip(0, 0, &notes))
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0), (1, 0)]))])
        .send(&song(&[
            SetSongRow { muted_tracks: 0b01, ..song_row(0, 0, 1) },
            SetSongRow { muted_tracks: 0b10, ..song_row(1, 0, 1) },
        ]))
        .send(&[play_song(0, 1)]);
    rig.run(3 * BAR_FRAMES);
    assert_onsets(&rig.left, &[BAR_FRAMES - 2 * STEP_FRAMES, BAR_FRAMES]);
    assert_onsets(&rig.right, &[0]);
}

#[test]
fn muting_a_track_lets_go_of_its_held_locks() {
    let locked = [
        Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 0 }),
        clip_note(at_step(0)),
        Command::ClipLock(ClipLock {
            target: LockTarget::TrackMix,
            param: MIX_PAN,
            value: 0.0,
            relative: false,
            ramp: false,
            random: 0.0,
        }),
        Command::ClipEnd,
    ];
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&locked)
        .send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)]))])
        .send(&song(&[song_row(0, 0, 1), SetSongRow { muted_tracks: 1, ..song_row(1, 0, 1) }]))
        .send(&[play_song(0, 1)]);
    let right_share = |rig: &mut Rig| {
        rig.send(&[live_on(0, 0, 60)]);
        rig.run(2_400);
        let start = rig.left.len();
        rig.run(2_400);
        rig.send(&[live_off(0, 0, 60)]);
        peak(&rig.right[start..]) / peak(&rig.left[start..])
    };
    rig.run(8 * STEP_FRAMES);
    assert!(right_share(&mut rig) < 0.1, "locked hard left");
    rig.run(10 * STEP_FRAMES);
    assert!(right_share(&mut rig) > 0.5, "centred again");
}

fn song_of(note: u8, transpose: i8) -> Vec<f32> {
    let mut rig = patterns(&[&[(0, note, 0, 960)]], 1);
    rig.send(&song(&[SetSongRow { transpose, ..song_row(0, 0, 1) }])).send(&[play_song(0, 1)]);
    let audio = rig.run(8 * STEP_FRAMES);
    assert!(peak(&audio) > 1.0e-4, "{note} by {transpose} is heard");
    audio
}

#[test]
fn transpose_moves_melodic_notes_and_folds_by_octaves_at_the_ends_of_the_range() {
    assert_eq!(song_of(60, 5), song_of(65, 0));
    assert_eq!(song_of(60, -13), song_of(47, 0));
    assert_eq!(song_of(120, 8), song_of(116, 0), "folded down an octave");
    assert_eq!(song_of(127, 127), song_of(122, 0), "folded down eleven octaves");
    assert_eq!(song_of(5, -6), song_of(11, 0), "folded up an octave");
    assert_eq!(song_of(0, -128), song_of(4, 0), "folded up eleven octaves");
}

#[test]
fn transpose_leaves_kits_alone() {
    let render = |transpose| {
        let mut rig = Rig::new();
        rig.send(&[
            kit(0),
            instrument(0, "lp.drum"),
            kit_row(0, 0, 0, ChokeGroup::NONE),
            Command::SetPattern(pattern(0, 1, &[(0, 0)])),
        ])
        .send(&clip(0, 0, &[at_step(0)]))
        .send(&song(&[SetSongRow { transpose, ..song_row(0, 0, 1) }]))
        .send(&[play_song(0, 1)]);
        rig.run(4 * STEP_FRAMES)
    };
    let plain = render(0);
    assert!(peak(&plain) > 0.01);
    assert_eq!(render(7), plain);
}

#[test]
fn a_pickup_is_transposed_by_the_row_it_belongs_to() {
    let render = |old: i8, new: i8, pitch: u8| {
        let mut rig = patterns(&[&[], &[(0, pitch, -480, 480)]], 1);
        rig.send(&song(&[
            SetSongRow { transpose: old, ..song_row(0, 0, 1) },
            SetSongRow { transpose: new, ..song_row(1, 1, 1) },
        ]))
        .send(&[play_song(0, 1)]);
        let audio = rig.run(BAR_FRAMES);
        assert!(peak(&audio) > 0.01);
        audio
    };
    assert_eq!(render(0, 7, 60), render(0, 0, 67));
    assert_eq!(render(7, 0, 60), render(0, 0, 60));
}

#[test]
fn a_step_just_recorded_in_a_transposed_row_does_not_double_its_live_note() {
    let mut rig = patterns(&[&[]], 1);
    rig.send(&song(&[SetSongRow { transpose: 5, ..song_row(0, 0, 4) }]))
        .send(&[Command::SetRecord(SetRecord { armed: 1, window: 240 }), play_song(0, 1)]);
    rig.run(4 * STEP_FRAMES - 2_000);
    rig.send(&[live_on(0, 0, 60)]);
    rig.run(512);
    rig.send(&[live_off(0, 0, 60)]);
    rig.run(900);
    rig.send(&clip(0, 0, &[at_step(4)]));
    assert_onsets(&rig.run(2 * STEP_FRAMES), &[]);
}

#[test]
fn after_the_last_row_notes_are_released_and_the_run_is_reported_once() {
    let end = |gate: u32| {
        let mut rig = patterns(&[&[(0, 60, 3_600, gate)]], 1);
        rig.send(&[shell(0, lp_engine::params::RELEASE, 0.3)]);
        rig.send(&song(&[song_row(0, 0, 1)])).send(&[play_song(0, 77)]);
        rig.run(4 * BAR_FRAMES);
        assert_eq!(rig.ended_runs(), [77]);
        assert_eq!(rig.last().playing, 0);
        rig.left
    };
    let cut = end(100_000);
    assert_eq!(cut, end(240), "released on the very tick the song ends");
    assert!(peak(&cut[BAR_FRAMES..BAR_FRAMES + 480]) > 0.001, "the tail rings on");
    assert!(cut[3 * BAR_FRAMES..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_end_of_a_song_is_reported_even_when_replies_have_piled_up() {
    let mut rig = three_patterns();
    rig.send(&[Command::SetFocus(SetFocus { track: TrackId(0), insert: None })])
        .send(&song(&[song_row(0, 0, 4)]))
        .send(&[play_song(0, 9)]);
    let notes: Vec<Command> =
        (0..200).flat_map(|_| [live_on(0, 0, 60), live_off(0, 0, 60)]).collect();
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    for quantum in 0..5 * BAR_FRAMES / 128 {
        if quantum == 100 {
            rig.send(&notes);
        }
        if quantum == 2_000 {
            rig.send(&notes);
        }
        rig.audio.process(&mut left, &mut right);
    }
    rig.run(4_096);
    assert_eq!(rig.ended_runs(), [9]);
}

#[test]
fn only_a_song_that_reaches_its_end_reports_it() {
    for leave in [Command::Stop, play(0), queue(0), play_song(0, 2)] {
        let mut rig = three_patterns();
        rig.send(&song(&[song_row(0, 0, 1), song_row(1, 0, 1)])).send(&[play_song(0, 1)]);
        rig.run(STEP_FRAMES);
        rig.send(&[leave]);
        rig.run(BAR_FRAMES * 3 / 2);
        assert_eq!(rig.ended_runs(), [0_u32; 0], "{leave:?}");
    }
}

#[test]
fn starting_a_song_while_a_pattern_loops_restarts_cleanly() {
    let mut rig = patterns(&[&[(0, 60, 0, 100_000)], &[at_step(4)]], 1);
    rig.send(&song(&[song_row(0, 1, 1)])).send(&[play(0)]);
    rig.run(3 * STEP_FRAMES);
    rig.send(&[queue(1), play_song(0, 1)]);
    rig.run(2 * STEP_FRAMES);
    let released = rig.last();
    assert_eq!(({ released.active_voices }, { released.queued }), (0, PatternId::NONE));
    assert_eq!({ released.song_row }, 0);
    assert_onsets(&rig.run(4 * STEP_FRAMES), &[2 * STEP_FRAMES]);
}

#[test]
fn playing_a_pattern_leaves_the_song_at_once() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 1, 1), song_row(1, 1, 1)])).send(&[play_song(0, 1)]);
    rig.run(2 * STEP_FRAMES);
    rig.send(&[play(2)]);
    let audio = rig.run(2 * BAR_FRAMES);
    assert_onsets(&audio, &[8 * STEP_FRAMES, BAR_FRAMES + 8 * STEP_FRAMES]);
    assert_eq!({ rig.last().song_row }, NO_SONG_ROW);
}

#[test]
fn queueing_a_pattern_leaves_the_song_at_the_next_bar_line_and_loops_it() {
    for queued in [0, 2] {
        let mut rig = patterns(&[&[at_step(0)], &[at_step(4)], &[at_step(0), at_step(20)]], 4);
        rig.send(&song(&[
            SetSongRow { transpose: 3, muted_tracks: 1, ..song_row(0, 0, 4) },
            song_row(1, 1, 1),
        ]))
        .send(&[play_song(0, 1)]);
        rig.run(BAR_FRAMES + STEP_FRAMES);
        rig.send(&[queue(queued)]);
        rig.run(STEP_FRAMES);
        assert_eq!(({ rig.last().song_row }, { rig.last().queued }), (0, PatternId(queued)));
        let start = 14 * STEP_FRAMES;
        let audio = rig.run(start + 5 * BAR_FRAMES);
        let expected: &[usize] = if queued == 0 {
            &[start, start + 4 * BAR_FRAMES]
        } else {
            &[start, start + 20 * STEP_FRAMES, start + 4 * BAR_FRAMES]
        };
        assert_onsets(&audio, expected);
        let now = rig.last();
        assert_eq!(({ now.song_row }, { now.pattern }), (NO_SONG_ROW, PatternId(queued)));
        assert_eq!({ now.row_start }, 2 * u64::from(BAR));
    }
}

#[test]
fn a_queued_pattern_plays_its_own_pickup_and_not_the_next_rows() {
    let mut rig = patterns(&[&[], &[(0, 60, -960, 60)], &[(0, 60, -480, 60)]], 1);
    rig.send(&song(&[song_row(0, 0, 1), song_row(1, 1, 1)])).send(&[play_song(0, 1), queue(2)]);
    assert_onsets(&rig.run(BAR_FRAMES), &[BAR_FRAMES - 2 * STEP_FRAMES]);
}

#[test]
fn a_song_that_cannot_start_changes_nothing() {
    let refused = [play_song(3, 1), play_song(1, 1), play_song(u16::MAX, 1), play_song(900, 1)];
    for command in refused {
        let mut rig = three_patterns();
        rig.send(&song(&[song_row(0, 0, 1), song_row(1, 99, 1), song_row(2, 2, 1)]));
        rig.send(&[command]);
        assert!(rig.run(BAR_FRAMES).iter().all(|sample| *sample == 0.0), "{command:?}");
        rig.send(&[play(0), command]);
        assert_onsets(&rig.run(BAR_FRAMES * 3 / 2), &[0, BAR_FRAMES]);
    }
    let mut empty = three_patterns();
    empty.send(&[play_song(0, 1)]);
    assert!(empty.run(BAR_FRAMES).iter().all(|sample| *sample == 0.0));
    assert_eq!(empty.ended_runs(), [0_u32; 0]);
}

#[test]
fn rows_without_a_pattern_are_skipped() {
    let mut rig = three_patterns();
    let last = Limits::FULL.song_rows - 1;
    let mut rows = vec![song_row(0, 0, 1)];
    rows.extend((1..last).map(|row| song_row(row, 99, 200)));
    rows.push(song_row(last, 1, 1));
    rig.send(&song(&rows)).run(4_800);
    rig.send(&[play_song(0, 4)]);
    let audio = rig.run(3 * BAR_FRAMES);
    assert_onsets(&audio, &[0, BAR_FRAMES + 4 * STEP_FRAMES]);
    assert_eq!(rig.ended_runs(), [4]);
}

#[test]
fn rows_past_the_capacity_are_ignored() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 0, 1)])).send(&[
        Command::SetSongRow(song_row(Limits::FULL.song_rows, 1, 1)),
        Command::SetSongRow(song_row(u16::MAX, 1, 1)),
        Command::SetSongLength(SetSongLength { rows: u16::MAX }),
        play_song(0, 1),
    ]);
    assert_onsets(&rig.run(3 * BAR_FRAMES), &[0]);
    assert_eq!(rig.ended_runs(), [1]);
}

#[test]
fn more_or_fewer_repeats_move_the_end_of_the_sounding_row() {
    let onsets_after = |repeats| {
        let mut rig = three_patterns();
        rig.send(&song(&[song_row(0, 0, 2), song_row(1, 1, 1)])).send(&[play_song(0, 1)]);
        rig.run(2 * STEP_FRAMES);
        rig.send(&[Command::SetSongRow(song_row(0, 0, repeats))]);
        onsets(&rig.run(4 * BAR_FRAMES), 400).len()
    };
    assert_eq!((onsets_after(1), onsets_after(2), onsets_after(3)), (1, 2, 3));
}

#[test]
fn a_row_shortened_behind_the_playhead_ends_at_the_next_bar_line() {
    let mut rig = patterns(&[&[at_step(0)], &[at_step(4)]], 1);
    rig.send(&song(&[song_row(0, 0, 8), song_row(1, 1, 1)])).send(&[play_song(0, 1)]);
    rig.run(3 * BAR_FRAMES + STEP_FRAMES);
    rig.send(&[Command::SetSongRow(song_row(0, 0, 1))]);
    let audio = rig.run(3 * BAR_FRAMES);
    assert_onsets(&audio, &[15 * STEP_FRAMES + 4 * STEP_FRAMES]);
    assert_eq!({ rig.telemetry().iter().map(|t| t.row_start).max() }, Some(4 * u64::from(BAR)));
}

#[test]
fn removing_the_sounding_row_ends_the_song_at_the_next_bar_line() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 0, 1), song_row(1, 0, 4)])).send(&[play_song(1, 6)]);
    rig.run(STEP_FRAMES);
    rig.send(&[Command::SetSongLength(SetSongLength { rows: 1 })]);
    rig.run(14 * STEP_FRAMES);
    assert_eq!((rig.last().playing, rig.ended_runs().len()), (1, 0));
    rig.run(2 * STEP_FRAMES);
    assert_eq!((rig.last().playing, rig.ended_runs()), (0, vec![6]));
}

#[test]
fn a_new_pattern_for_the_sounding_row_begins_at_the_next_bar_line_for_all_its_repeats() {
    let mut rig = patterns(&[&[at_step(0)], &[(0, 60, -480, 60), at_step(4)]], 1);
    rig.send(&song(&[song_row(0, 0, 4)])).send(&[play_song(0, 1)]);
    rig.run(BAR_FRAMES + STEP_FRAMES);
    rig.send(&[Command::SetSongRow(SetSongRow { transpose: 12, ..song_row(0, 1, 2) })]);
    let audio = rig.run(4 * BAR_FRAMES);
    let start = 15 * STEP_FRAMES;
    assert_onsets(
        &audio,
        &[
            start - 2 * STEP_FRAMES,
            start + 4 * STEP_FRAMES,
            start + BAR_FRAMES - 2 * STEP_FRAMES,
            start + BAR_FRAMES + 4 * STEP_FRAMES,
        ],
    );
    assert_eq!(rig.ended_runs(), [1]);
}

#[test]
fn a_row_whose_pattern_disappears_is_silent_to_the_bar_line_and_then_gives_way() {
    let mut rig = patterns(&[&[at_step(0), at_step(8)], &[at_step(4)]], 1);
    rig.send(&song(&[song_row(0, 0, 8), song_row(1, 1, 1)])).send(&[play_song(0, 3)]);
    rig.run(STEP_FRAMES);
    rig.send(&[Command::SetPattern(SetPattern { length: 0, ..pattern(0, 1, &[]) })]);
    assert_onsets(&rig.run(3 * BAR_FRAMES), &[15 * STEP_FRAMES + 4 * STEP_FRAMES]);
    assert_eq!(rig.ended_runs(), [3]);
}

#[test]
fn rows_added_while_the_last_one_sounds_are_played() {
    let mut rig = three_patterns();
    rig.send(&song(&[song_row(0, 0, 1)])).send(&[play_song(0, 1)]);
    rig.run(STEP_FRAMES);
    rig.send(&[
        Command::SetSongLength(SetSongLength { rows: 2 }),
        Command::SetSongRow(song_row(1, 1, 1)),
    ]);
    assert_onsets(&rig.run(2 * BAR_FRAMES), &[15 * STEP_FRAMES + 4 * STEP_FRAMES]);
}

#[test]
fn mutes_and_transposes_of_the_sounding_row_take_effect_at_once() {
    let edited = |edit: SetSongRow, pitch: u8| {
        let mut rig = patterns(&[&[(0, 60, 0, 60), (0, pitch, 960, 60)]], 1);
        rig.send(&song(&[song_row(0, 0, 1)])).send(&[play_song(0, 1)]);
        rig.run(2 * STEP_FRAMES);
        rig.send(&[Command::SetSongRow(edit)]);
        rig.run(4 * STEP_FRAMES)
    };
    let untouched = song_row(0, 0, 1);
    assert!(peak(&edited(untouched, 60)) > 0.01);
    let muted = edited(SetSongRow { muted_tracks: 1, ..untouched }, 60);
    assert!(muted.iter().all(|sample| *sample == 0.0));
    assert_eq!(edited(SetSongRow { transpose: 4, ..untouched }, 60), edited(untouched, 64));
}

fn edit_of(old: &[SetSongRow], new: &[SetSongRow]) -> Vec<Command> {
    let same = |a: &SetSongRow, b: &SetSongRow| SetSongRow { row: b.row, ..*a } == *b;
    let shorter = old.len().min(new.len());
    let prefix = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(shorter - prefix)
        .take_while(|(a, b)| same(a, b))
        .count();
    let count = |rows: usize| i16::try_from(rows).expect("a short song");
    let from = u16::try_from(old.len() - suffix).expect("a short song");
    let by = count(new.len()) - count(old.len());
    let mut commands = Vec::new();
    if by != 0 && suffix > 0 {
        commands.push(Command::ShiftSongRows(ShiftSongRows { from, by }));
    }
    commands.extend(new.iter().enumerate().filter_map(|(index, row)| {
        let unchanged = old.get(index).is_some_and(|old| same(old, row));
        (!unchanged).then_some(Command::SetSongRow(*row))
    }));
    if by != 0 {
        let rows = u16::try_from(new.len()).expect("a short song");
        commands.push(Command::SetSongLength(SetSongLength { rows }));
    }
    commands
}

fn rows_of(rows: &[(u16, u8)]) -> Vec<SetSongRow> {
    (0..).zip(rows).map(|(row, (pattern, repeats))| song_row(row, *pattern, *repeats)).collect()
}

const ROWS: [(u16, u8); 4] = [(0, 1), (2, 2), (1, 2), (0, 1)];
const SOUNDING: u16 = 1;

fn after_edits(edits: &[&[(u16, u8)]], apart: usize) -> Rig {
    let mut rig = three_patterns();
    rig.send(&song(&rows_of(&ROWS))).send(&[play_song(SOUNDING, 1)]);
    rig.run(BAR_FRAMES + STEP_FRAMES);
    let mut old = rows_of(&ROWS);
    for edit in edits {
        let new = rows_of(edit);
        for command in edit_of(&old, &new) {
            rig.send(&[command]);
            rig.run(apart);
        }
        old = new;
        rig.run(STEP_FRAMES);
    }
    rig.run(8 * BAR_FRAMES - rig.left.len());
    assert_eq!(rig.ended_runs(), [1]);
    rig
}

fn goes_unheard(edits: &[&[(u16, u8)]]) -> bool {
    after_edits(edits, 0).left == after_edits(&[], 0).left
}

fn bars_of(rig: &Rig) -> Vec<(u16, u64)> {
    let mut rows: Vec<(u16, u64)> = rig
        .telemetry()
        .iter()
        .filter(|report| report.playing == 1)
        .map(|report| (report.pattern.0, report.row_start / u64::from(BAR)))
        .collect();
    rows.dedup();
    rows
}

#[test]
fn rows_inserted_or_removed_before_the_sounding_row_do_not_disturb_it() {
    let inserted: &[(u16, u8)] = &[(0, 1), (1, 3), (0, 2), (2, 2), (1, 2), (0, 1)];
    let removed: &[(u16, u8)] = &ROWS[1..];
    let plain = after_edits(&[], 0);
    assert_eq!(bars_of(&plain), [(2, 0), (1, 2), (0, 4)]);
    for edits in [&[inserted][..], &[inserted, &ROWS], &[removed], &[removed, &ROWS]] {
        for apart in [0, 16] {
            let edited = after_edits(edits, apart);
            assert!(edited.left == plain.left, "{edits:?} sent {apart} frames apart");
        }
    }
    let now = after_edits(&[inserted], 0);
    assert!(now.telemetry().iter().any(|report| { report.song_row } == 3));
}

const PLAYING: (u16, u8) = (0, 2);

fn reads_as_an_edit_after(playing: (u16, u8), old: &[(u16, u8)], new: &[(u16, u8)]) -> bool {
    let (shorter, longer) = if old.len() < new.len() { (old, new) } else { (new, old) };
    longer.starts_with(shorter) && longer.get(shorter.len()) == Some(&playing)
}

#[test]
fn of_equal_rows_beside_the_sounding_one_the_later_counts_as_added_or_removed() {
    let copied: &[(u16, u8)] = &[ROWS[0], ROWS[1], ROWS[1], ROWS[2], ROWS[3]];
    let separated: &[(u16, u8)] = &[ROWS[0], ROWS[1], (0, 1), ROWS[1], ROWS[2], ROWS[3]];
    assert_eq!(bars_of(&after_edits(&[copied], 0)), [(2, 0), (2, 2), (1, 4), (0, 6)]);
    let added = after_edits(&[separated], 0);
    assert_eq!(bars_of(&added), [(2, 0), (0, 2), (2, 3), (1, 5), (0, 7)]);

    let mut rig = three_patterns();
    let (copied, single) = (rows_of(copied), rows_of(&ROWS));
    rig.send(&song(&copied)).send(&[play_song(2, 1)]);
    rig.run(STEP_FRAMES);
    rig.send(&edit_of(&copied, &single));
    rig.run(6 * BAR_FRAMES);
    assert_eq!(bars_of(&rig), [(2, 0), (1, 1), (0, 3)]);
    assert_eq!(rig.ended_runs(), [1]);
}

#[test]
fn duplicating_the_sounding_row_plays_the_copy_next_and_undoing_it_plays_on() {
    let duplicated: &[(u16, u8)] = &[(0, 1), (2, 2), (2, 2), (1, 2), (0, 1)];
    assert_eq!(bars_of(&after_edits(&[duplicated], 0)), [(2, 0), (2, 2), (1, 4), (0, 6)]);
    assert!(goes_unheard(&[duplicated, &ROWS]));
}

#[test]
fn removing_the_sounding_row_gives_way_at_the_bar_line_and_undoing_it_plays_on() {
    let mut rig = three_patterns();
    let rows = rows_of(&ROWS);
    let removed = rows_of(&[ROWS[0], ROWS[2], ROWS[3]]);
    rig.send(&song(&rows)).send(&[play_song(SOUNDING, 1)]);
    rig.run(STEP_FRAMES);
    rig.send(&edit_of(&rows, &removed));
    rig.run(5 * BAR_FRAMES);
    assert_eq!(bars_of(&rig), [(2, 0), (1, 1), (0, 3)]);
    let gone: &[(u16, u8)] = &[ROWS[0], ROWS[2], ROWS[3]];
    assert!(goes_unheard(&[gone, &ROWS]));
    let no_tail: &[(u16, u8)] = &[ROWS[0]];
    assert!(goes_unheard(&[no_tail, &ROWS]));
}

#[test]
fn a_shift_split_from_its_rows_by_a_row_boundary_does_not_jump_or_end_the_song() {
    let inserted = rows_of(&[(0, 1), (1, 3), (2, 2), (1, 2), (0, 1)]);
    let removed = rows_of(&ROWS[1..]);
    let old = rows_of(&ROWS);
    for new in [inserted, removed] {
        let commands = edit_of(&old, &new);
        for lead in 0..=commands.len() {
            let mut rig = three_patterns();
            rig.send(&song(&old)).send(&[play_song(SOUNDING, 1)]);
            rig.run(2 * BAR_FRAMES - 16 * lead);
            for command in &commands {
                rig.send(&[*command]);
                rig.run(16);
            }
            rig.run(6 * BAR_FRAMES);
            assert_eq!(bars_of(&rig), [(2, 0), (1, 2), (0, 4)], "{lead} commands before it");
        }
    }
}

#[test]
fn absurd_shifts_neither_panic_nor_stall() {
    for from in [0, 1, 2, 3, 255, 256, u16::MAX] {
        for by in [i16::MIN, -300, -1, 0, 1, 300, i16::MAX] {
            let mut rig = three_patterns();
            rig.send(&song(&rows_of(&ROWS))).send(&[play_song(SOUNDING, 1)]);
            rig.run(STEP_FRAMES);
            rig.send(&[Command::ShiftSongRows(ShiftSongRows { from, by })]);
            rig.run(BAR_FRAMES);
            rig.send(&[Command::SetSongLength(SetSongLength { rows: 0 })]);
            rig.run(BAR_FRAMES);
            assert_eq!(rig.ended_runs(), [1], "{from} by {by}");
        }
    }
}

const TICKS_PER_TEST_BAR: u32 = 4 * STEP;

#[derive(Debug, Clone)]
struct Part {
    loop_steps: u32,
    notes: Vec<(i32, i32)>,
}

#[derive(Debug, Clone)]
struct Section {
    steps: u32,
    swing: u16,
    parts: [Part; 2],
}

#[derive(Debug, Clone, Copy)]
struct PlannedRow {
    section: usize,
    repeats: u8,
    mutes: u16,
}

fn part() -> impl Strategy<Value = Part> {
    let notes = prop::collection::btree_map(0_i32..10, -60_i32..=60, 0..5);
    (prop_oneof![Just(0_u32), 1_u32..=8], notes)
        .prop_map(|(loop_steps, notes)| Part { loop_steps, notes: notes.into_iter().collect() })
}

fn section() -> impl Strategy<Value = Section> {
    (1_u32..=5, 0_u16..=80, part(), part()).prop_map(|(pairs, swing, left, right)| Section {
        steps: 2 * pairs,
        swing,
        parts: [left, right],
    })
}

fn plan() -> impl Strategy<Value = (Vec<Section>, Vec<PlannedRow>)> {
    let row = (0_usize..4, 1_u8..=3, 0_u16..4).prop_map(|(section, repeats, mutes)| PlannedRow {
        section,
        repeats,
        mutes,
    });
    (prop::collection::vec(section(), 3), prop::collection::vec(row, 1..6))
}

impl Section {
    fn ticks(&self) -> u32 {
        self.steps * STEP
    }

    fn swing(&self) -> Swing {
        Swing { interval: 240, delay: self.swing }
    }
}

fn section_commands(number: u16, section: &Section) -> Vec<Command> {
    let mut commands = Vec::new();
    for (side, part) in (0_u16..).zip(&section.parts) {
        let notes: Vec<Note> =
            part.notes.iter().map(|(step, offset)| (0, 60, step * 240 + offset, 30)).collect();
        commands.extend(clip(number * 2 + side, part.loop_steps * STEP, &notes));
    }
    commands.push(Command::SetPattern(SetPattern {
        length: section.ticks(),
        bar: TICKS_PER_TEST_BAR,
        swing_interval: 240,
        swing_delay: section.swing,
        ..pattern(number, 1, &[(0, number * 2), (1, number * 2 + 1)])
    }));
    commands
}

fn row_commands(rows: &[PlannedRow]) -> Vec<Command> {
    let rows: Vec<SetSongRow> = (0_u16..)
        .zip(rows)
        .map(|(number, row)| SetSongRow {
            muted_tracks: row.mutes,
            ..song_row(number, u16::try_from(row.section).expect("few"), row.repeats)
        })
        .collect();
    song(&rows)
}

struct Expected {
    sides: [Vec<i64>; 2],
    end: i64,
}

fn expected(sections: &[Section], rows: &[PlannedRow]) -> Expected {
    let playable: Vec<(&Section, &PlannedRow)> = rows
        .iter()
        .filter_map(|row| sections.get(row.section).map(|section| (section, row)))
        .collect();
    let mut sides = [Vec::new(), Vec::new()];
    let mut start = 0;
    for (index, (section, row)) in playable.iter().enumerate() {
        let lasts = i64::from(section.ticks()) * i64::from(row.repeats);
        for (side, part) in section.parts.iter().enumerate() {
            if row.mutes & (1 << side) != 0 {
                continue;
            }
            let steps = if part.loop_steps == 0 { section.steps } else { part.loop_steps };
            let span = i64::from(steps * STEP);
            let written = part.notes.iter().map(|(step, offset)| i64::from(step * 240 + offset));
            for tick in written.filter(|tick| *tick < span) {
                let mut lap = 0;
                while lap < lasts {
                    let sounds = section.swing().warp(lap + tick);
                    let picks_up = index > 0 && lap == 0;
                    if sounds < lasts && (sounds >= 0 || picks_up) {
                        sides[side].push(start + sounds);
                    }
                    lap += span;
                }
            }
        }
        start += lasts;
    }
    for side in &mut sides {
        side.sort_unstable();
    }
    Expected { sides, end: start }
}

fn assert_heard(samples: &[f32], ticks: &[i64], cbpm: u32) -> Result<(), TestCaseError> {
    let frame = |tick: i64| usize::try_from((tick + 1) * 300_000 / i64::from(cbpm)).expect("late");
    let wanted: Vec<usize> = ticks.iter().copied().map(frame).collect();
    let found = onsets(samples, 400);
    let close = found.len() == wanted.len()
        && found
            .iter()
            .zip(&wanted)
            .all(|(found, wanted)| *found + 17 >= *wanted && *found <= *wanted + 48);
    prop_assert!(close, "expected onsets near {:?}, found {:?}", wanted, found);
    Ok(())
}

fn shuffled<T: Clone>(items: &[T], keys: &[u32]) -> Vec<T> {
    let mut keyed: Vec<(u32, usize)> = keys.iter().copied().cycle().zip(0..items.len()).collect();
    keyed.sort_unstable();
    keyed.into_iter().filter_map(|(_, index)| items.get(index).cloned()).collect()
}

fn any_edit() -> impl Strategy<Value = Command> {
    prop_oneof![
        4 => (0_u16..8, 0_u16..5, 1_u8..4, 0_u16..4, any::<i8>()).prop_map(
            |(row, pattern, repeats, muted_tracks, transpose)| {
                Command::SetSongRow(SetSongRow {
                    muted_tracks,
                    transpose,
                    ..song_row(row, pattern, repeats)
                })
            }
        ),
        3 => (0_u16..9).prop_map(|rows| Command::SetSongLength(SetSongLength { rows })),
        2 => (0_u16..9, -9_i16..9).prop_map(|(from, by)| {
            Command::ShiftSongRows(ShiftSongRows { from, by })
        }),
        1 => (any::<u16>(), any::<i16>()).prop_map(|(from, by)| {
            Command::ShiftSongRows(ShiftSongRows { from, by })
        }),
        2 => (0_u16..3, 0_u32..12).prop_map(|(number, steps)| {
            Command::SetPattern(SetPattern {
                length: steps * STEP,
                bar: TICKS_PER_TEST_BAR,
                ..pattern(number, 1, &[(0, number * 2), (1, number * 2 + 1)])
            })
        }),
        1 => (0_u16..4).prop_map(queue),
        1 => (0_u16..4).prop_map(play),
        2 => (0_u16..8, any::<u32>()).prop_map(|(row, run)| play_song(row, run)),
        1 => (0_u16..6).prop_map(|clip| Command::ClipRemove(ClipRemove { clip: ClipId(clip) })),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn a_song_sounds_as_planned_however_the_host_splits_its_buffers(
        (sections, rows) in plan(),
        cbpm in 8_000_u32..=16_000,
        splits in prop::collection::vec(1_usize..700, 1..12),
    ) {
        prop_assume!(rows[0].section < sections.len());
        let expected = expected(&sections, &rows);
        let closest = 2_000 * i64::from(cbpm) / 300_000;
        for side in &expected.sides {
            prop_assume!(side.windows(2).all(|pair| pair[1] - pair[0] >= closest));
            prop_assume!(side.last().is_none_or(|last| expected.end - last >= closest));
        }
        let mut rig = left_and_right();
        rig.send(&[Command::SetTempo(SetTempo { cbpm })]);
        for (number, section) in (0_u16..).zip(&sections) {
            rig.send(&section_commands(number, section));
        }
        rig.send(&row_commands(&rows)).send(&[play_song(0, 5)]);
        let frames =
            usize::try_from(expected.end * 300_000 / i64::from(cbpm)).expect("short") + 9_600;
        let mut splits = splits.iter().cycle();
        while rig.left.len() < frames {
            let left = frames - rig.left.len();
            let chunk = splits.next().copied().unwrap_or(left).min(left);
            rig.run_in(chunk, chunk);
        }
        assert_heard(&rig.left, &expected.sides[0], cbpm)?;
        assert_heard(&rig.right, &expected.sides[1], cbpm)?;
        prop_assert_eq!(rig.ended_runs(), vec![5]);
    }

    #[test]
    fn a_song_depends_on_what_was_set_and_not_on_how_it_got_there(
        (sections, rows) in plan(),
        keys in prop::collection::vec(any::<u32>(), 16),
        detour in prop::collection::vec((any_edit(), 0_usize..4), 0..12),
    ) {
        let mut final_state: Vec<Vec<Command>> = (0_u16..)
            .zip(&sections)
            .map(|(number, section)| section_commands(number, section))
            .collect();
        final_state.extend(row_commands(&rows).into_iter().map(|command| vec![command]));
        let render = |detour: &[(Command, usize)], units: &[Vec<Command>]| {
            let mut rig = left_and_right();
            rig.run(4_800);
            let mut ran = 0;
            for (edit, steps) in detour {
                rig.send(&[*edit]);
                rig.run(steps * STEP_FRAMES);
                ran += steps;
            }
            rig.send(&[Command::Stop]);
            rig.run((48 - ran) * STEP_FRAMES);
            for unit in units {
                rig.send(unit);
            }
            rig.run(4_800);
            let before = rig.left.len();
            rig.send(&[play_song(0, 1)]);
            rig.run(30 * STEP_FRAMES);
            (rig.left[before..].to_vec(), rig.right[before..].to_vec())
        };
        let direct = render(&[], &final_state);
        prop_assert!(render(&detour, &shuffled(&final_state, &keys)) == direct);
    }

    #[test]
    fn rows_edited_before_the_sounding_one_are_not_heard(
        before in prop::collection::vec((0_u16..3, 1_u8..4), 1..5),
        edits in prop::collection::vec(
            (prop::collection::vec((0_u16..3, 1_u8..4), 1..5), 1_usize..5),
            1..4,
        ),
        tail in prop::collection::vec((0_u16..3, 1_u8..3), 1..3),
        apart in 0_usize..3,
    ) {
        let befores: Vec<&[(u16, u8)]> =
            std::iter::once(&before).chain(edits.iter().map(|(edit, _)| edit)).map(|rows| &rows[..]).collect();
        prop_assume!(befores.windows(2).all(|pair| !reads_as_an_edit_after(PLAYING, pair[0], pair[1])));
        let whole = |before: &[(u16, u8)]| {
            rows_of(&[before, &[PLAYING, (1, 1)], &tail].concat())
        };
        let render = |edits: &[(Vec<(u16, u8)>, usize)]| {
            let mut rig = three_patterns();
            let mut old = whole(&before);
            let sounding = u16::try_from(before.len()).expect("short");
            rig.send(&song(&old)).send(&[play_song(sounding, 1)]);
            for (edit, steps) in edits {
                rig.run(steps * STEP_FRAMES);
                let new = whole(edit);
                for command in edit_of(&old, &new) {
                    rig.send(&[command]);
                    rig.run(apart * 16);
                }
                old = new;
            }
            rig.run(9 * BAR_FRAMES - rig.left.len());
            (rig.left.clone(), rig.ended_runs())
        };
        prop_assert!(render(&edits) == render(&[]));
    }

    #[test]
    fn edits_while_a_song_plays_never_stall_it_or_take_it_back_in_time(
        (sections, rows) in plan(),
        edits in prop::collection::vec((any_edit(), 1_usize..6), 1..16),
    ) {
        let mut rig = left_and_right();
        for (number, section) in (0_u16..).zip(&sections) {
            rig.send(&section_commands(number, section));
        }
        rig.send(&row_commands(&rows)).send(&[play_song(0, 1)]);
        for (edit, steps) in edits {
            rig.send(&[edit]);
            rig.run(steps * STEP_FRAMES);
        }
        for pair in rig.telemetry().windows(2) {
            prop_assert!(pair[0].row_start <= pair[1].row_start);
            prop_assert!(pair[0].tick < pair[1].tick && pair[1].row_start <= pair[1].tick);
        }
        prop_assert!(rig.left.iter().all(|sample| sample.is_finite()));
        rig.run(3_200);
        if rig.last().song_row != NO_SONG_ROW {
            let longest = 8 * 3 * 12 * STEP_FRAMES;
            rig.run(longest + 16 * STEP_FRAMES);
            let last = rig.last();
            prop_assert!(last.song_row == NO_SONG_ROW, "still at row {}", { last.song_row });
        }
    }
}
