use crate::support::*;
use assert_no_alloc::assert_no_alloc;
use lp_engine::command::*;
use lp_engine::reply::{self, Reply};
use lp_engine::{Engine, Limits};

#[test]
fn process_never_allocates_while_the_whole_engine_is_edited_and_played() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    let mut replies = [0; 8192];
    let mut setup = vec![
        Command::SetFocus(SetFocus { track: TrackId(0), insert: None }),
        kit(1),
        instrument(1, "lp.drum"),
        kit_row(1, 0, 1, ChokeGroup(0)),
        kit_row(1, 1, 1, ChokeGroup(0)),
        Command::SetPattern(pattern(0, 1, &[(0, 0), (1, 1)])),
        Command::SetPattern(pattern(1, 2, &[(0, 1), (1, 0)])),
        mix(0, lp_engine::params::MIX_SEND_A, 0.5),
        Command::SetRecord(SetRecord { armed: 1, window: 240 }),
    ];
    setup.extend(song(&[
        SetSongRow { transpose: 70, ..song_row(0, 0, 1) },
        song_row(1, 99, 1),
        SetSongRow { muted_tracks: 1, ..song_row(2, 1, 1) },
    ]));
    setup.extend(melodic(0, 0));
    setup.extend([
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Shell(lp_engine::params::CUTOFF)),
        slot_param(0, 0, lp_engine::params::ENV_AMOUNT, 0.2),
        mod_slot(0, 1, ModKind::Lfo, ModTarget::Source(lp_module::ParamId(0))),
        slot_param(0, 1, lp_engine::params::LFO_AMOUNT, 0.8),
        mod_slot(0, 2, ModKind::Lfo, ModTarget::Slot(ModSlotId(1), lp_engine::params::LFO_RATE)),
        slot_param(0, 2, lp_engine::params::LFO_AMOUNT, 0.9),
    ]);
    setup.extend(clip(0, 0, &[(0, 60, 0, 120), (0, 64, 240, 120), (0, 67, 480, 4_000)]));
    setup.extend(clip(1, 1_200, &[(0, 36, 0, 60), (1, 36, 240, 60)]));
    setup.push(play(0));
    let mut ended = false;
    for quantum in 0_usize..3_000 {
        let mut commands = Vec::new();
        if quantum == 0 {
            commands.append(&mut setup);
        }
        if quantum % 50 == 7 {
            let source = if quantum % 100 == 7 { "lp.va" } else { "lp.drum" };
            commands.push(instrument(0, source));
        }
        if quantum % 40 == 3 {
            let effect = if quantum % 80 == 3 { "lp.reverb" } else { "lp.delay" };
            let chain = if quantum % 120 == 3 {
                ChainPlace::Track(TrackId(0))
            } else {
                ChainPlace::Bus(BusId(0))
            };
            commands.push(Command::SetInsert(SetInsert {
                chain,
                slot: SlotId(0),
                module: module(effect),
            }));
        }
        if quantum % 30 == 5 {
            commands.extend(clip(0, 0, &[(0, 50, 0, 120), (0, 57, 960, 240)]));
        }
        if quantum % 11 == 2 {
            commands.push(live_on(0, 0, 40 + u8::try_from(quantum % 24).expect("below 24")));
        }
        let song_only = (1_700..2_500).contains(&quantum);
        if quantum % 400 == 90 && !song_only {
            commands.push(Command::QueuePattern(QueuePattern { pattern: PatternId(1) }));
        }
        if quantum % 400 == 300 && !song_only {
            commands.extend([Command::Stop, play(0)]);
        }
        if quantum % 900 == 600 && !song_only {
            commands.push(play_song(0, 1));
        }
        if quantum % 200 == 150 {
            let repeats = u8::try_from(quantum / 200 % 3 + 1).expect("at most 3");
            commands.push(Command::SetSongRow(song_row(0, 0, repeats)));
        }
        if quantum % 70 == 33 && !song_only {
            let by = if quantum % 140 == 33 { i16::MAX } else { -1 };
            commands.push(Command::ShiftSongRows(ShiftSongRows { from: 1, by }));
        }
        if quantum == 1_700 {
            commands.extend([
                Command::SetTempo(SetTempo { cbpm: 24_000 }),
                Command::SetSongRow(song_row(0, 0, 1)),
                Command::SetSongLength(SetSongLength { rows: 1 }),
                play_song(0, 2),
            ]);
        }
        let mut records = Vec::new();
        for command in &commands {
            command.encode(&mut records);
        }
        control.push(&records);
        assert_no_alloc(|| audio.process(&mut left, &mut right));
        let written = control.drain(&mut replies);
        ended |= reply::decode(&replies[..written]).any(|r| matches!(r, Reply::SongEnded(_)));
    }
    assert!(ended, "a song reached its end");
}

#[test]
fn held_chords_in_the_last_clip_place_ring_across_the_loop_without_allocating() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let last_place = Limits::FULL.clips - 1;
    let mut setup = melodic(3, 0);
    let chords = [(0, [60, 64, 67, 72]), (3_840, [57, 60, 64, 69]), (7_680, [59, 62, 65, 67])];
    let notes: Vec<Note> = chords
        .iter()
        .flat_map(|(tick, pitches)| {
            let gate = if *tick == 7_680 { 7_680 } else { 3_840 };
            pitches.map(|pitch| (0, pitch, *tick, gate))
        })
        .collect();
    setup.extend(clip(last_place, 0, &notes));
    setup.push(Command::SetPattern(pattern(0, 4, &[(3, last_place)])));
    setup.push(play(0));
    let mut records = Vec::new();
    for command in &setup {
        command.encode(&mut records);
    }
    control.push(&records);
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let mut replies = [0; 8192];
    let mut loudest_voices = 0;
    for _ in 0..4 * 750 {
        assert_no_alloc(|| audio.process(&mut left, &mut right));
        let written = control.drain(&mut replies);
        for record in reply::decode(&replies[..written]) {
            if let Reply::Telemetry(telemetry) = record {
                loudest_voices = loudest_voices.max({ telemetry.active_voices });
            }
        }
    }
    assert!(loudest_voices >= 4, "a chord sounds its four voices at once, saw {loudest_voices}");
}
