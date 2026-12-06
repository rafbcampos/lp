use std::thread;

use lp_editor::protocol::{
    Action, ChainAddress, ChordNotes, CommandKind, Event, GestureId, ParamAddress, PresetId,
    Reason, SongId, TemplateId,
};
use lp_engine::reply::NoteStamp;
use lp_engine::{Engine, Limits, TICK_RATE_DIVISOR, command};
use lp_model::{
    ChordPart, ChordQuality, ChordRhythm, ChordSpread, Condition, InstrumentId, Key, LockMode,
    Meter, ModKind, ModTarget, ParamId, ParamTarget, PatternId, PitchClass, RowId, ScaleId,
    TrackId, TrackRole, validate,
};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

use crate::support::{Rig, note_stamp_record, rejection};

pub const SETTLE_BLOCKS: usize = 400;
pub const COMPARED_BLOCKS: usize = 200;
pub const BLOCKS_PAST_THE_LAP: usize = 8;
pub const DELIVERY_ROUNDS: usize = 1_000;
pub const FRAMES: usize = 128;
pub const REPLAY_CASES: u32 = 24;
pub const REPLAY_WORKERS: u32 = 8;
pub const QUALITIES: [ChordQuality; 6] = [
    ChordQuality::Major,
    ChordQuality::Minor7,
    ChordQuality::Dominant9,
    ChordQuality::HalfDiminished7,
    ChordQuality::Sus4,
    ChordQuality::Augmented,
];

pub fn values() -> impl Strategy<Value = f32> {
    prop_oneof![8 => 0.0_f32..=1.0, 1 => Just(f32::NAN), 1 => -2.0_f32..3.0]
}

pub fn addresses() -> impl Strategy<Value = ParamAddress> {
    let param = || prop_oneof![4 => 0_u16..4, 1 => 4_u16..16].prop_map(ParamId);
    let track = || prop_oneof![5 => 0_u8..4, 1 => 4_u8..18].prop_map(TrackId);
    let instrument = || (0_u16..12).prop_map(InstrumentId);
    prop_oneof![
        (instrument(), param())
            .prop_map(|(instrument, param)| ParamAddress::InstrumentSource { instrument, param }),
        (instrument(), param())
            .prop_map(|(instrument, param)| ParamAddress::InstrumentShell { instrument, param }),
        (track(), param()).prop_map(|(track, param)| ParamAddress::TrackMix { track, param }),
        (track(), param()).prop_map(|(track, param)| ParamAddress::TrackEq { track, param }),
        (track(), 0_u8..8, param()).prop_map(|(track, row, param)| ParamAddress::KitRowMix {
            track,
            row: RowId(row),
            param
        }),
        (0_u8..3, param()).prop_map(|(bus, param)| ParamAddress::BusEq { bus, param }),
        (0_u8..3, 0_u8..2, param()).prop_map(|(bus, slot, param)| ParamAddress::BusInsert {
            bus,
            slot,
            param
        }),
        param().prop_map(|param| ParamAddress::MasterEq { param }),
        (track(), 0_u8..4, param()).prop_map(|(track, slot, param)| ParamAddress::TrackInsert {
            track,
            slot,
            param
        }),
        (0_u8..4, param()).prop_map(|(slot, param)| ParamAddress::MasterInsert { slot, param }),
        (instrument(), 0_u8..5, param()).prop_map(|(instrument, slot, param)| {
            ParamAddress::InstrumentSlot { instrument, slot, param }
        }),
    ]
}

pub fn targets() -> impl Strategy<Value = ParamTarget> {
    prop_oneof![
        Just(ParamTarget::Source),
        Just(ParamTarget::Shell),
        Just(ParamTarget::TrackMix),
        Just(ParamTarget::TrackEq),
        (0_u8..3, 0_u8..2).prop_map(|(bus, slot)| ParamTarget::BusInsert { bus, slot }),
        (0_u8..4).prop_map(|slot| ParamTarget::Insert { slot }),
        (0_u8..4).prop_map(|slot| ParamTarget::MasterInsert { slot }),
        (0_u8..5).prop_map(|slot| ParamTarget::ModSlot { slot }),
    ]
}

pub fn gestures() -> impl Strategy<Value = Option<GestureId>> {
    proptest::option::of((0_u32..2).prop_map(GestureId))
}

pub fn conditions() -> impl Strategy<Value = Condition> {
    prop_oneof![
        Just(Condition::Always),
        Just(Condition::First),
        Just(Condition::NotFirst),
        Just(Condition::Fill),
        Just(Condition::NotFill),
        (0_u8..6, 0_u8..6).prop_map(|(play, of)| Condition::Nth { play, of }),
    ]
}

pub fn command_kinds() -> impl Strategy<Value = CommandKind> {
    prop_oneof![
        Just(CommandKind::Glide),
        Just(CommandKind::Bend),
        Just(CommandKind::Vibrato),
        Just(CommandKind::Retrig),
        Just(CommandKind::Arp),
    ]
}

pub fn step_edits() -> impl Strategy<Value = Action> {
    let place = || ((0_u8..6).prop_map(TrackId), (0_u8..8).prop_map(RowId), 0_u16..34);
    prop_oneof![
        4 => (place(), proptest::option::of(values()), gestures()).prop_map(|((track, row, step), velocity, gesture_id)| {
            Action::PutStep { track, row, step, velocity, gesture_id }
        }),
        2 => (place(), gestures()).prop_map(|((track, row, step), gesture_id)| {
            Action::ClearStep { track, row, step, gesture_id }
        }),
        4 => (place(), 30_u8..130, proptest::option::of(values()), gestures()).prop_map(
            |((track, _, step), pitch, velocity, gesture_id)| Action::PutNote {
                track, step, pitch, velocity, gesture_id,
            }
        ),
        1 => (place(), 30_u8..90, gestures()).prop_map(|((track, _, step), pitch, gesture_id)| {
            Action::RemoveNote { track, step, pitch, gesture_id }
        }),
        1 => (place(), values(), gestures()).prop_map(|((track, row, step), velocity, gesture_id)| {
            Action::SetStepVelocity { track, row, step, pitch: None, velocity, gesture_id }
        }),
        1 => (place(), -1.0_f32..300.0, gestures()).prop_map(
            |((track, row, step), length_steps, gesture_id)| Action::ResizeNote {
                track, row, step, pitch: None, length_steps, gesture_id,
            }
        ),
        1 => (place(), proptest::option::of(0_u16..34), 0_u16..3, values(), gestures()).prop_map(
            |((track, row, step), to, param, value, gesture_id)| Action::SetStepParam {
                track, row, step, to, param: ParamId(param), value, gesture_id,
            }
        ),
        1 => (place(), proptest::option::of(0_u16..34), conditions()).prop_map(
            |((track, row, step), to, condition)| Action::SetStepCondition {
                track, row, step, to, condition,
            }
        ),
        1 => (place(), proptest::option::of((0_u16..12).prop_map(InstrumentId))).prop_map(
            |((track, _, step), instrument)| Action::SetStepInstrument {
                track, step, to: None, instrument,
            }
        ),
        2 => (place(), command_kinds(), 0_u16..3, values(), gestures()).prop_map(
            |((track, row, step), kind, param, value, gesture_id)| Action::SetStepCommand {
                track, row, step, to: None, kind, param: ParamId(param), value, gesture_id,
            }
        ),
        1 => (place(), command_kinds()).prop_map(|((track, row, step), kind)| {
            Action::ClearStepCommand { track, row, step, to: None, kind }
        }),
        1 => (place(), 0_u16..34, targets(), 0_u16..14, values(), values(), any::<bool>()).prop_map(
            |((track, row, step), to, target, param, from_value, to_value, relative)| {
                Action::WriteLocks {
                    track,
                    row,
                    step,
                    to,
                    target,
                    param: ParamId(param),
                    from_value: Some(from_value),
                    to_value,
                    mode: if relative { LockMode::Relative } else { LockMode::Absolute },
                    gesture_id: None,
                }
            }
        ),
        1 => (place(), targets(), 0_u16..14, any::<bool>(), values()).prop_map(
            |((track, row, step), target, param, ramp, random)| Action::ShapeLock {
                track, row, step, target, param: ParamId(param), ramp, random, gesture_id: None,
            }
        ),
        3 => (place(), targets(), 0_u16..14, values(), any::<bool>(), gestures()).prop_map(
            |((track, row, step), target, param, value, relative, gesture_id)| Action::WriteLock {
                track,
                row,
                step,
                target,
                param: ParamId(param),
                value,
                mode: if relative { LockMode::Relative } else { LockMode::Absolute },
                gesture_id,
            }
        ),
    ]
}

pub fn mod_kinds() -> impl Strategy<Value = ModKind> {
    prop_oneof![Just(ModKind::Lfo), Just(ModKind::Envelope)]
}

pub fn mod_targets() -> impl Strategy<Value = ModTarget> {
    let param = || (0_u16..14).prop_map(ParamId);
    prop_oneof![
        param().prop_map(|param| ModTarget::Source { param }),
        param().prop_map(|param| ModTarget::Shell { param }),
        (0_u8..5, param()).prop_map(|(slot, param)| ModTarget::Slot { slot, param }),
    ]
}

pub fn structure_edits() -> impl Strategy<Value = Action> {
    let instrument = || (0_u16..12).prop_map(InstrumentId);
    let pattern = || (0_u16..4).prop_map(PatternId);
    prop_oneof![
        (3_000_u32..25_000, gestures())
            .prop_map(|(cbpm, gesture_id)| Action::SetTempo { cbpm, gesture_id }),
        (0_usize..12, 0_usize..10).prop_map(|(tonic, scale)| Action::SetKey {
            key: Key { tonic: PitchClass::ALL[tonic], scale: ScaleId::ALL[scale] }
        }),
        (instrument(), prop_oneof!["lp.va", "lp.drum", "lp.reverb", "x"])
            .prop_map(|(instrument, module)| Action::SetEngine { instrument, module }),
        (instrument(), 0_u8..5, proptest::option::of(mod_kinds()))
            .prop_map(|(instrument, slot, kind)| Action::SetModSlot { instrument, slot, kind }),
        (instrument(), 0_u8..5, mod_targets()).prop_map(|(instrument, slot, target)| {
            Action::SetModTarget { instrument, slot, target }
        }),
        (instrument(), prop_oneof!["va/init", "va/warm-slow-pad", "drum/rim", "delay/init"])
            .prop_map(|(instrument, preset)| Action::ApplyPreset {
                instrument,
                preset: PresetId(preset)
            }),
        prop_oneof![
            Just(TrackRole::Drums),
            Just(TrackRole::Bass),
            Just(TrackRole::Chords),
            Just(TrackRole::Lead)
        ]
        .prop_map(|role| Action::AddTrack { role }),
        (0_u8..7).prop_map(|track| Action::RemoveTrack { track: TrackId(track) }),
        (0_u8..6, any::<bool>())
            .prop_map(|(track, mute)| Action::SetTrackMute { track: TrackId(track), mute }),
        (0_u8..6, any::<bool>())
            .prop_map(|(track, solo)| Action::SetTrackSolo { track: TrackId(track), solo }),
        pattern().prop_map(|pattern| Action::SelectPattern { pattern }),
        (2_u8..8, 0_u8..4).prop_map(|(numerator, bars)| Action::NewPattern {
            meter: Meter { numerator, denominator: 8, grouping: vec![numerator] },
            bars
        }),
        pattern().prop_map(|pattern| Action::DuplicatePattern { pattern }),
        (pattern(), 0_u8..5)
            .prop_map(|(pattern, track)| Action::MakeUnique { pattern, track: TrackId(track) }),
        (pattern(), 0_u8..105).prop_map(|(pattern, percent)| Action::SetSwing {
            pattern,
            percent,
            gesture_id: None
        }),
        (0_u32..9).prop_map(|beats| Action::TapTempo { at_ms: f64::from(beats) * 430.0 }),
    ]
}

pub fn chains() -> impl Strategy<Value = ChainAddress> {
    prop_oneof![
        3 => (0_u8..6).prop_map(|track| ChainAddress::Track { track: TrackId(track) }),
        1 => (0_u8..3).prop_map(|bus| ChainAddress::Bus { bus }),
        1 => Just(ChainAddress::Master),
    ]
}

pub fn effect_edits() -> impl Strategy<Value = Action> {
    let slot = || 0_u8..5;
    let modules = &[
        "lp.compressor",
        "lp.drive",
        "lp.distortion",
        "lp.filter",
        "lp.chorus",
        "lp.delay",
        "lp.reverb",
        "lp.va",
    ];
    let presets =
        &["compressor/master-glue", "drive/tape-warmth", "filter/hollow-notch", "va/init"];
    prop_oneof![
        6 => (chains(), named(modules)).prop_map(|(chain, module)| Action::AddInsert { chain, module }),
        1 => (chains(), slot()).prop_map(|(chain, slot)| Action::RemoveInsert { chain, slot }),
        2 => (chains(), slot(), slot())
            .prop_map(|(chain, from, to)| Action::MoveInsert { chain, from, to }),
        1 => (chains(), slot(), any::<bool>())
            .prop_map(|(chain, slot, bypass)| Action::SetInsertBypass { chain, slot, bypass }),
        2 => (chains(), slot(), values(), gestures()).prop_map(|(chain, slot, wet, gesture_id)| {
            Action::SetInsertWet { chain, slot, wet, gesture_id }
        }),
        2 => (chains(), slot(), proptest::option::of(0_u8..6)).prop_map(|(chain, slot, source)| {
            Action::SetInsertSidechain { chain, slot, source: source.map(TrackId) }
        }),
        1 => (chains(), slot(), named(presets)).prop_map(|(chain, slot, preset)| {
            Action::ApplyInsertPreset { chain, slot, preset: PresetId(preset) }
        }),
    ]
}

pub fn chords() -> impl Strategy<Value = Action> {
    (0_u16..70, 0_usize..12, 0_usize..QUALITIES.len(), proptest::option::of(0_usize..12)).prop_map(
        |(step, root, quality, bass)| Action::PutChord {
            step,
            root: PitchClass::ALL[root],
            quality: QUALITIES[quality],
            bass: bass.map(|bass| PitchClass::ALL[bass]),
        },
    )
}

pub fn named(names: &'static [&'static str]) -> impl Strategy<Value = String> {
    (0..names.len()).prop_map(|index| names[index].to_owned())
}

pub fn song_edits() -> impl Strategy<Value = Action> {
    let rows = || 0_u16..6;
    prop_oneof![
        3 => chords(),
        1 => (0_u16..70).prop_map(|step| Action::RemoveChord { step }),
        1 => (0_u16..70, 0_u16..70).prop_map(|(step, to)| Action::MoveChord { step, to }),
        2 => (0_u16..70, 0_usize..12)
            .prop_map(|(step, pitch)| Action::ToggleChordTone { step, pitch: PitchClass::ALL[pitch] }),
        1 => (0_u16..70, proptest::option::of(0_usize..12)).prop_map(|(step, bass)| {
            Action::SetChordBass { step, bass: bass.map(|bass| PitchClass::ALL[bass]) }
        }),
        1 => (0_u16..70, 0_usize..QUALITIES.len())
            .prop_map(|(step, quality)| Action::SetChordQuality { step, quality: QUALITIES[quality] }),
        1 => (0_u8..6, proptest::option::of(0_u16..70)).prop_map(|(track, step)| Action::WriteChordNotes {
            track: TrackId(track),
            chords: step.map_or(ChordNotes::All, |step| ChordNotes::One { step }),
        }),
        1 => (0_u8..6, 30_u8..70, 6_u8..30, any::<bool>()).prop_map(|(track, low, width, open)| {
            let spread = if open { ChordSpread::Open } else { ChordSpread::Close };
            let part = ChordPart { rhythm: ChordRhythm::Held, spread, low, high: low + width };
            Action::SetChordPart { track: TrackId(track), part }
        }),
        3 => (named(&["house/four-and-open", "house/jacking", "hip-hop/head-nod", "uk-garage/four-floor", "x"]), 0_u8..2)
            .prop_map(|(id, track)| Action::ApplyPatternTemplate { template: TemplateId(id), track: TrackId(track) }),
        1 => ((0_u16..4).prop_map(PatternId), rows())
            .prop_map(|(pattern, at)| Action::AddSongRow { pattern, at }),
        1 => rows().prop_map(|row| Action::DuplicateSongRow { row }),
        1 => rows().prop_map(|row| Action::RemoveSongRow { row }),
        1 => (rows(), -3_i8..4).prop_map(|(row, by)| Action::ShiftSongRepeats { row, by }),
        1 => (rows(), 0_u8..8).prop_map(|(row, track)| Action::ToggleSongMute { row, track: TrackId(track) }),
        1 => (0_u8..=130, 0_u8..=130, 0_u32..9).prop_map(|(controller, value, at)| {
            Action::MidiController { controller, value, at_ms: f64::from(at) * 600.0 }
        }),
    ]
}

pub fn auditions() -> impl Strategy<Value = Action> {
    let any_edit = prop_oneof![4 => song_edits(), 1 => structure_edits()];
    prop_oneof![
        3 => any_edit.prop_map(|action| Action::Audition { action: Box::new(action) }),
        1 => Just(Action::StopAudition),
        1 => (0_u16..4).prop_map(|row| Action::PlaySong { row }),
        1 => proptest::option::of(0_u16..5).prop_map(|row| Action::SelectSongRow { row }),
    ]
}

pub fn edits() -> impl Strategy<Value = Action> {
    let params = (addresses(), values(), gestures())
        .prop_map(|(address, value, gesture_id)| Action::SetParam { address, value, gesture_id });
    prop_oneof![2 => step_edits(), 2 => structure_edits(), 3 => params, 3 => song_edits(), 3 => effect_edits()]
}

#[derive(Debug, Clone)]
pub enum Input {
    Action(Action),
    Stamp { track: u8, row: u8, pitch: u8, velocity: u8, tick: u64 },
}

pub fn sessions() -> impl Strategy<Value = Action> {
    let song = || (1_u32..4).prop_map(SongId);
    prop_oneof![
        4 => Just(Action::Play),
        3 => Just(Action::Stop),
        3 => any::<bool>().prop_map(|armed| Action::SetRecordArm { armed }),
        1 => (0_u8..=100).prop_map(|amount| Action::SetQuantise { amount }),
        1 => Just(Action::NewSong),
        3 => song().prop_map(|song| Action::OpenSong { song }),
        2 => Just(Action::CloseSong),
        2 => song().prop_map(|song| Action::PreviewSong { song }),
        1 => Just(Action::StopPreview),
        1 => (0_u8..6).prop_map(|track| Action::FocusTrack { track: TrackId(track) }),
        1 => any::<bool>().prop_map(|on| Action::SetScaleLock { on }),
        1 => (-2_i8..3).prop_map(|by| Action::ShiftOctave { by }),
        1 => (-2_i8..3).prop_map(|by| Action::ShiftPadBank { by }),
    ]
}

pub fn inputs() -> impl Strategy<Value = Input> {
    let stamps = (0_u8..5, 0_u8..7, 50_u8..53, 0_u8..=127, 0_u64..9_000).prop_map(
        |(track, row, pitch, velocity, tick)| Input::Stamp { track, row, pitch, velocity, tick },
    );
    prop_oneof![
        6 => actions().prop_map(Input::Action),
        3 => sessions().prop_map(Input::Action),
        2 => auditions().prop_map(Input::Action),
        2 => stamps,
    ]
}

pub fn live_stamp(track: u8, row: u8, pitch: u8, velocity: u8, tick: u64) -> Vec<u8> {
    note_stamp_record(&NoteStamp {
        track: command::TrackId(track),
        row: command::RowId(row),
        pitch,
        velocity,
        tick,
        row_start: 0,
        pattern: command::PatternId(0),
        playing: 1,
    })
}

pub fn take_in(rig: &mut Rig, input: Input) -> Vec<u8> {
    match input {
        Input::Action(action) => send(rig, action),
        Input::Stamp { track, row, pitch, velocity, tick } => {
            let record = live_stamp(track, row, pitch, velocity, tick);
            let output = rig.editor.engine_reply(&record);
            let sent = output.engine_commands.clone();
            rig.disk.serve(&mut rig.editor, output);
            sent
        }
    }
}

pub fn events_of(rig: &mut Rig, input: Input) -> Vec<Event> {
    match input {
        Input::Action(action) => rig.events(action),
        Input::Stamp { track, row, pitch, velocity, tick } => {
            let record = live_stamp(track, row, pitch, velocity, tick);
            let output = rig.editor.engine_reply(&record);
            rig.disk.serve(&mut rig.editor, output)
        }
    }
}

pub fn lap_blocks(rig: &Rig) -> usize {
    let Some(project) = rig.editor.project() else { return 0 };
    let pattern = &project.patterns[usize::from(project.song[0].pattern.0)];
    let frames = u64::from(pattern.length_ticks()) * u64::from(TICK_RATE_DIVISOR)
        / u64::from(project.tempo_cbpm);
    usize::try_from(frames).unwrap_or(0) / FRAMES + BLOCKS_PAST_THE_LAP
}

pub fn actions() -> impl Strategy<Value = Action> {
    let cancel =
        (0_u32..2).prop_map(|gesture| Action::CancelGesture { gesture_id: GestureId(gesture) });
    prop_oneof![16 => edits(), 2 => Just(Action::Undo), 2 => Just(Action::Redo), 1 => cancel]
}

pub fn stopped_house() -> (Rig, Vec<u8>) {
    let mut rig = Rig::with_house_stored();
    let mut stream = Vec::new();
    let opening = [Action::EngineReady, Action::OpenSong { song: SongId(1) }, Action::Stop];
    for action in opening {
        stream.extend(send(&mut rig, action));
    }
    (rig, stream)
}

pub fn send(rig: &mut Rig, action: Action) -> Vec<u8> {
    let mut sent = match action.gesture() {
        Some(_) => rig.editor.fast_path(&action),
        None => Vec::new(),
    };
    let output = rig.editor.dispatch(action);
    sent.extend(&output.engine_commands);
    rig.disk.serve(&mut rig.editor, output);
    sent
}

pub fn render(setup: &[u8], play: &[u8], blocks: usize) -> Vec<u32> {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let (mut left, mut right) = ([0.0_f32; FRAMES], [0.0_f32; FRAMES]);
    control.push(setup);
    for _ in 0..DELIVERY_ROUNDS {
        control.push(&[]);
        audio.process(&mut [], &mut []);
    }
    for _ in 0..SETTLE_BLOCKS {
        control.push(&[]);
        audio.process(&mut left, &mut right);
    }
    control.push(play);
    let mut samples = Vec::new();
    for _ in 0..blocks {
        control.push(&[]);
        audio.process(&mut left, &mut right);
        samples.extend(left.iter().chain(&right).map(|sample| sample.to_bits()));
    }
    samples
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn undo_after_any_edit_restores_the_document(edits in prop::collection::vec(edits(), 1..25)) {
        let (mut rig, _) = stopped_house();
        for edit in edits {
            let edit = without_gesture(edit);
            let before = rig.editor.project().cloned();
            let refused = rejection(&rig.events(edit));
            let after = rig.editor.project().cloned();
            if after == before {
                continue;
            }
            prop_assert_eq!(refused, None);
            rig.act(Action::Undo);
            prop_assert_eq!(rig.editor.project().cloned(), before);
            rig.act(Action::Redo);
            prop_assert_eq!(rig.editor.project().cloned(), after);
        }
    }

    #[test]
    fn unwinding_passes_back_through_every_document(
        edits in prop::collection::vec(edits(), 1..25),
    ) {
        let (mut rig, _) = stopped_house();
        let mut passed = vec![rig.editor.project().cloned()];
        for edit in edits {
            rig.act(without_gesture(edit));
            let now = rig.editor.project().cloned();
            if passed.last() != Some(&now) {
                passed.push(now);
            }
        }
        passed.pop();
        for earlier in passed.into_iter().rev() {
            rig.act(Action::Undo);
            prop_assert_eq!(rig.editor.project().cloned(), earlier);
        }
        prop_assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
    }

    #[test]
    fn no_edit_can_break_the_document(actions in prop::collection::vec(actions(), 1..40)) {
        let (mut rig, _) = stopped_house();
        for action in actions {
            let refused = rejection(&rig.events(action));
            prop_assert_ne!(refused, Some(Reason::InvalidDocument));
            let valid = rig.editor.project().map(|project| validate(project));
            prop_assert_eq!(valid, Some(Ok(())));
        }
    }

    #[test]
    fn the_same_actions_always_give_the_same_output(
        actions in prop::collection::vec(actions(), 1..25),
    ) {
        let (mut one, _) = stopped_house();
        let (mut two, _) = stopped_house();
        for action in actions {
            let first = one.editor.dispatch(action.clone());
            let second = two.editor.dispatch(action);
            prop_assert_eq!(
                serde_json::to_string(&first.events).ok(),
                serde_json::to_string(&second.events).ok()
            );
            prop_assert_eq!(first.engine_commands, second.engine_commands);
        }
    }

    #[test]
    fn the_ui_mirror_matches_a_fresh_start(
        inputs in prop::collection::vec(inputs(), 1..25),
    ) {
        let (mut rig, _) = stopped_house();
        let mut mirror = Mirror::default();
        mirror.apply(rig.events(Action::Start));
        for input in inputs {
            mirror.apply(events_of(&mut rig, input));
        }
        let mut fresh = Mirror::default();
        fresh.apply(rig.events(Action::Start));
        for (key, value) in fresh.entities {
            prop_assert_eq!(mirror.entities.get(&key), Some(&value), "{}", key);
        }
    }
}

pub fn analysis(rig: &mut Rig) -> Vec<String> {
    let open = Action::OpenSong { song: SongId(1) };
    rig.act(Action::StopPreview);
    rig.act(open);
    rig.act(Action::SelectPattern { pattern: PatternId(0) });
    let events = rig.events(Action::Start).into_iter();
    events
        .filter(|event| matches!(event, Event::Harmony(_) | Event::Song(_)))
        .filter_map(|event| serde_json::to_string(&event).ok())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn analysis_after_any_edits_is_the_same_as_after_opening_the_song_again(
        inputs in prop::collection::vec(inputs(), 1..40),
    ) {
        let (mut rig, _) = stopped_house();
        for input in inputs {
            take_in(&mut rig, input);
        }
        let live = analysis(&mut rig);
        rig.act(Action::CloseSong);
        let mut again = Rig::on(std::mem::take(&mut rig.disk));
        prop_assert_eq!(analysis(&mut again), live);
    }
}

pub fn replay_matches_reload(inputs: Vec<Input>) -> Result<(), TestCaseError> {
    let (mut rig, mut edited) = stopped_house();
    for input in inputs {
        edited.extend(take_in(&mut rig, input));
    }
    for action in [Action::StopPreview, Action::OpenSong { song: SongId(1) }, Action::Stop] {
        edited.extend(send(&mut rig, action));
    }
    let to_start = Action::SelectPattern { pattern: PatternId(0) };
    edited.extend(send(&mut rig, to_start));
    let reloaded = send(&mut rig, Action::EngineReady);
    let play = send(&mut rig, Action::Play);
    let lap = lap_blocks(&rig);
    let same = thread::scope(|scope| {
        let replayed = scope.spawn(|| render(&edited, &play, lap));
        let expected = render(&reloaded, &play, lap);
        replayed.join().is_ok_and(|replayed| replayed == expected)
    });
    prop_assert!(same);
    Ok(())
}

#[test]
pub fn replaying_edits_renders_the_same_as_reloading() {
    let failures: Vec<String> = thread::scope(|scope| {
        let workers: Vec<_> = (0..REPLAY_WORKERS)
            .map(|_| {
                scope.spawn(|| {
                    let config = ProptestConfig {
                        cases: REPLAY_CASES / REPLAY_WORKERS,
                        failure_persistence: None,
                        ..ProptestConfig::default()
                    };
                    TestRunner::new(config)
                        .run(&prop::collection::vec(inputs(), 1..80), replay_matches_reload)
                        .err()
                        .map(|failure| failure.to_string())
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().unwrap_or_else(|_| Some("panicked".to_owned())))
            .collect()
    });
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
pub fn the_house_loop_is_audible_and_does_not_clip() {
    let (mut rig, setup) = stopped_house();
    let play = send(&mut rig, Action::Play);
    let peak = render(&setup, &play, COMPARED_BLOCKS)
        .into_iter()
        .map(|bits| f32::from_bits(bits).abs())
        .fold(0.0_f32, f32::max);
    assert!((0.2..=1.0).contains(&peak), "{peak}");
}

const APP_WIDE: [&str; 8] =
    ["transport", "surface", "catalog", "profile", "songs", "export", "approval", "bank"];

#[derive(Default)]
pub struct Mirror {
    pub entities: std::collections::BTreeMap<String, String>,
}

impl Mirror {
    pub fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            let key = match &event {
                Event::Clip(clip) => format!("clip {}", clip.clip.0),
                Event::Instrument(view) => format!("instrument {}", view.instrument.0),
                Event::PatternMeta(pattern) => format!("pattern {}", pattern.pattern.0),
                Event::TrackMix(track) => format!("track {}", track.track.0),
                Event::Bus(bus) => format!("bus {}", bus.bus),
                Event::Master(_) => "master".to_owned(),
                Event::ProjectMeta(_) => "meta".to_owned(),
                Event::Pitches(_) => "pitches".to_owned(),
                Event::PlaySurface(_) => "surface".to_owned(),
                Event::Harmony(_) => "harmony".to_owned(),
                Event::Offers(_) => "offers".to_owned(),
                Event::Song(_) => "song rows".to_owned(),
                Event::SongOpened { .. } => {
                    self.entities.retain(|key, _| APP_WIDE.contains(&key.as_str()));
                    "song".to_owned()
                }
                Event::SongClosed => {
                    self.entities.retain(|key, _| APP_WIDE.contains(&key.as_str()));
                    continue;
                }
                Event::Transport(_) => "transport".to_owned(),
                Event::Catalog(_) => "catalog".to_owned(),
                Event::Profile(_) => "profile".to_owned(),
                Event::SongList(_) => "songs".to_owned(),
                Event::Export { .. } => "export".to_owned(),
                Event::Approval { .. } => "approval".to_owned(),
                Event::SampleMeta(_) => "samples".to_owned(),
                Event::SampleBank(_) => "bank".to_owned(),
                Event::Rejected(_) | Event::Show { .. } => continue,
            };
            let value = serde_json::to_string(&event).unwrap_or_default();
            self.entities.insert(key, value);
        }
    }
}

pub fn without_gesture(mut action: Action) -> Action {
    if let Action::SetTempo { gesture_id, .. }
    | Action::SetParam { gesture_id, .. }
    | Action::PutStep { gesture_id, .. }
    | Action::ClearStep { gesture_id, .. }
    | Action::PutNote { gesture_id, .. }
    | Action::RemoveNote { gesture_id, .. }
    | Action::SetStepVelocity { gesture_id, .. }
    | Action::ResizeNote { gesture_id, .. }
    | Action::WriteLock { gesture_id, .. }
    | Action::SetInsertWet { gesture_id, .. }
    | Action::SetSwing { gesture_id, .. } = &mut action
    {
        *gesture_id = None;
    }
    action
}
