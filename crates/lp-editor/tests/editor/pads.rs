use lp_editor::protocol::{Action, Event, PlaySurface, SliceBy, SurfaceKind, TrackRole};
use lp_engine::command;
use lp_engine::reply::NoteStamp;
use lp_model::{InstrumentId, SampleMode, TrackId, TrackKind};

use crate::samples::{float_wav, hits};
use crate::support::{Rig, note_stamp_record};

const SAMPLER_TRACK: TrackId = TrackId(1);
const RATE: u32 = 44_100;

fn sampler_track() -> (Rig, InstrumentId) {
    let mut rig = Rig::new();
    rig.act(Action::EngineReady);
    rig.act(Action::NewSong);
    rig.act(Action::AddTrack { role: TrackRole::Lead });
    let doc = rig.editor.project().expect("a song is open");
    let Some(TrackKind::Melodic { instrument, .. }) =
        doc.track(SAMPLER_TRACK).map(|track| &track.kind)
    else {
        panic!("a melodic track");
    };
    let instrument = *instrument;
    let sampler = Action::SetEngine { instrument, module: "lp.sampler".to_owned() };
    assert_eq!(rig.rejection(sampler), None);
    assert_eq!(rig.rejection(Action::FocusTrack { track: SAMPLER_TRACK }), None);
    (rig, instrument)
}

fn import(rig: &mut Rig, instrument: InstrumentId, starts: &[usize]) {
    let wav = float_wav(RATE, 1, &hits(RATE as usize, starts, 7));
    rig.disk.picked_sample = Some(("loop.wav".to_owned(), wav));
    assert_eq!(rig.rejection(Action::ImportSample { instrument }), None);
}

fn surface(rig: &Rig) -> PlaySurface {
    rig.editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::PlaySurface(surface) => Some(surface),
            _ => None,
        })
        .expect("the state holds the play surface")
}

fn pads(surface: &PlaySurface) -> Vec<(Option<u8>, u8, String)> {
    surface.pads.iter().map(|pad| (pad.slice, pad.pitch, pad.name.clone())).collect()
}

#[test]
fn a_sliced_sampler_offers_one_pad_per_slice_numbered_as_on_the_waveform_and_playing_that_slice() {
    let (mut rig, instrument) = sampler_track();
    import(&mut rig, instrument, &[0, 11_025, 22_050, 33_075]);
    let shown = surface(&rig);
    assert_eq!(shown.kind, SurfaceKind::SlicePads);
    assert_eq!(
        pads(&shown),
        [
            (Some(0), 36, "1".to_owned()),
            (Some(1), 37, "2".to_owned()),
            (Some(2), 38, "3".to_owned()),
            (Some(3), 39, "4".to_owned()),
        ]
    );
    let midi: Vec<(u8, u8)> = shown.midi.iter().map(|key| (key.note, key.pitch)).collect();
    assert_eq!(
        midi,
        [(36, 36), (37, 37), (38, 38), (39, 39)],
        "a pad controller plays the slices from C2"
    );
    let bank = shown.bank.expect("pads come in banks");
    assert_eq!((bank.number, bank.banks, bank.first, bank.last), (0, 1, 1, 4));
    assert!(!bank.can_back && !bank.can_forward);
}

#[test]
fn more_slices_than_pads_are_paged_in_banks_of_sixteen() {
    let (mut rig, instrument) = sampler_track();
    import(&mut rig, instrument, &[0, 11_025, 22_050, 33_075]);
    let cut =
        Action::SliceSample { instrument, by: SliceBy::Equal { parts: 32 }, gesture_id: None };
    assert_eq!(rig.rejection(cut), None);
    let first = surface(&rig);
    assert_eq!(first.pads.len(), 16);
    assert_eq!(
        first.bank.map(|bank| (bank.first, bank.last, bank.can_forward)),
        Some((1, 16, true))
    );
    assert_eq!(rig.rejection(Action::ShiftPadBank { by: 1 }), None);
    let second = surface(&rig);
    assert_eq!(pads(&second)[0], (Some(16), 52, "17".to_owned()));
    assert_eq!(
        second.bank.map(|bank| (bank.number, bank.last, bank.can_forward)),
        Some((1, 32, false))
    );
    assert_eq!(rig.rejection(Action::ShiftPadBank { by: 1 }), None);
    assert_eq!(surface(&rig).bank.map(|bank| bank.number), Some(1), "the last bank is the last");
    let fewer =
        Action::SliceSample { instrument, by: SliceBy::Equal { parts: 8 }, gesture_id: None };
    assert_eq!(rig.rejection(fewer), None);
    assert_eq!(
        surface(&rig).bank.map(|bank| (bank.number, bank.banks)),
        Some((0, 1)),
        "a bank that is gone"
    );
}

#[test]
fn a_whole_sample_is_played_on_keys_that_open_with_the_note_it_was_recorded_at_in_the_middle() {
    let (mut rig, instrument) = sampler_track();
    import(&mut rig, instrument, &[0]);
    let shown = surface(&rig);
    assert_eq!(shown.kind, SurfaceKind::Keys);
    assert!(shown.bank.is_none());
    let pitches: Vec<u8> = shown.pads.iter().map(|pad| pad.pitch).collect();
    let root = pitches.iter().position(|pitch| *pitch == 60).expect("the root is in view");
    assert!((6..=9).contains(&root), "the root sits in the middle of the keys: {pitches:?}");
    let higher = Action::SetSampleMode { instrument, mode: SampleMode::Pitched { root: 72 } };
    assert_eq!(rig.rejection(higher), None);
    assert!(surface(&rig).pads.iter().any(|pad| pad.pitch == 72), "the keys follow the root");
}

#[test]
fn slices_hit_on_the_pads_while_recording_are_written_as_steps_of_those_slices() {
    let (mut rig, instrument) = sampler_track();
    import(&mut rig, instrument, &[0, 11_025, 22_050, 33_075]);
    rig.act(Action::SetQuantise { amount: 100 });
    rig.act(Action::SetRecordArm { armed: true });
    rig.act(Action::Play);
    let stamp = |pitch: u8, velocity: u8, tick: u64| NoteStamp {
        track: command::TrackId(SAMPLER_TRACK.0),
        row: command::RowId(0),
        pitch,
        velocity,
        tick: tick + 1_000_000,
        row_start: 1_000_000,
        pattern: command::PatternId(0),
        playing: 1,
    };
    let records: Vec<u8> =
        [stamp(38, 90, 0), stamp(38, 0, 120), stamp(36, 90, 480), stamp(36, 0, 600)]
            .iter()
            .flat_map(note_stamp_record)
            .collect();
    rig.editor.engine_reply(&records);
    rig.act(Action::Stop);
    let doc = rig.editor.project().expect("open");
    let clip = doc.patterns[0].clips[1].and_then(|id| doc.clip(id)).expect("the take made a clip");
    let written: Vec<(u16, u8)> = clip.lanes[0]
        .iter()
        .flat_map(|(step, at)| at.notes.iter().map(move |note| (*step, note.pitch)))
        .collect();
    assert_eq!(written, [(0, 38), (2, 36)]);
}

#[test]
fn laying_a_two_bar_loop_on_the_pattern_puts_each_slice_where_it_falls_and_makes_room_for_both_bars()
 {
    let (mut rig, instrument) = sampler_track();
    assert_eq!(rig.rejection(Action::SetTempo { cbpm: 12_000, gesture_id: None }), None);
    let quarter = 22_050;
    let starts: Vec<usize> = (0..8).map(|beat| beat * quarter).collect();
    let wav = float_wav(RATE, 1, &hits(8 * quarter, &starts, 5));
    rig.disk.picked_sample = Some(("two bars.wav".to_owned(), wav));
    assert_eq!(rig.rejection(Action::ImportSample { instrument }), None);
    assert_eq!(rig.rejection(Action::SliceToPattern { track: SAMPLER_TRACK }), None);
    let doc = rig.editor.project().expect("open");
    assert_eq!(doc.patterns[0].bars, 2, "the pattern grows to hold the loop");
    let clip = doc.patterns[0].clips[1].and_then(|id| doc.clip(id)).expect("a clip");
    let written: Vec<(u16, u8)> =
        clip.lanes[0].iter().map(|(step, at)| (*step, at.notes[0].pitch)).collect();
    let on_the_beats: Vec<(u16, u8)> =
        (0..8).map(|beat| (beat * 4, 36 + u8::try_from(beat).expect("small"))).collect();
    assert_eq!(written, on_the_beats);
}

#[test]
fn one_slice_is_reversed_as_one_edit_heard_by_the_engine_and_it_follows_its_slice_when_others_come_and_go()
 {
    let (mut rig, instrument) = sampler_track();
    import(&mut rig, instrument, &[0, 11_025, 22_050, 33_075]);
    let (_, commands) = rig.act(Action::ReverseSlice { instrument, slice: 2, reversed: true });
    assert!(
        commands.contains(&command::Command::SamplerReverse(command::SamplerReverse { slice: 2 }))
    );
    let reversed = |rig: &Rig| -> Vec<bool> {
        let doc = rig.editor.project().expect("open");
        let used =
            doc.instrument(instrument).and_then(|sound| sound.sample.clone()).expect("a sample");
        (0..used.slices.len())
            .map(|slice| used.reversed.contains(&u8::try_from(slice).expect("small")))
            .collect()
    };
    assert_eq!(reversed(&rig), [false, false, true, false]);
    assert!(surface_reversed(&rig, 2), "the view says which slices play backwards");
    assert_eq!(rig.rejection(Action::RemoveSlice { instrument, slice: 1 }), None);
    assert_eq!(reversed(&rig), [false, true, false], "the reversed slice is now the second");
    rig.act(Action::Undo);
    rig.act(Action::Undo);
    assert_eq!(reversed(&rig), [false; 4]);
    assert_eq!(
        rig.rejection(Action::ReverseSlice { instrument, slice: 9, reversed: true }),
        Some(lp_editor::protocol::Reason::UnknownSlice)
    );
    assert_eq!(rig.rejection(Action::ReverseSlice { instrument, slice: 0, reversed: true }), None);
    let recut =
        Action::SliceSample { instrument, by: SliceBy::Equal { parts: 8 }, gesture_id: None };
    assert_eq!(rig.rejection(recut), None);
    assert_eq!(reversed(&rig), [false; 8], "a new cut starts every slice forwards");
}

fn surface_reversed(rig: &Rig, slice: usize) -> bool {
    rig.editor.state().into_iter().any(|event| match event {
        Event::Instrument(view) => {
            view.sample.is_some_and(|used| used.parts.get(slice).is_some_and(|part| part.reversed))
        }
        _ => false,
    })
}
