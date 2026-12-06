use lp_editor::host::{HostRequest, HostResponse};
use lp_editor::protocol::{
    Action, Event, GestureId, Reason, ResampleSource, RoomPlace, SampleBank, SampleList,
    SampleProblem, SliceBy, SongId,
};
use lp_engine::command::{Command, SampleMode as EngineMode};
use lp_engine::reply::{RECORD_CHUNK_FRAMES, RecordChunk, RecordStopped, Reply};
use lp_model::{InstrumentId, Project, SampleId, SampleMeta, SampleMode, TrackId, TrackKind};

use crate::properties::stopped_house;
use crate::support::{Rig, rejection};

const BASS: TrackId = TrackId(1);
const BASS_SOUND: InstrumentId = InstrumentId(6);
const RATE: u32 = 44_100;

pub fn float_wav(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
    let data = u32::try_from(samples.len() * 4).expect("a short file");
    let mut file = b"RIFF".to_vec();
    file.extend((data + 36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(3_u16.to_le_bytes());
    file.extend(channels.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * u32::from(channels) * 4).to_le_bytes());
    file.extend((channels * 4).to_le_bytes());
    file.extend(32_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(data.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    file
}

pub fn hits(frames: usize, starts: &[usize], seed: u32) -> Vec<f32> {
    let mut state = seed | 1;
    let mut signal = vec![0.0_f32; frames];
    for &start in starts {
        let mut level = 0.8_f32;
        for sample in signal.iter_mut().skip(start).take(6_000) {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 32_768.0 - 1.0;
            *sample += level * noise;
            level *= 0.999;
        }
    }
    signal
}

pub fn sampled_house() -> Rig {
    let (mut rig, _) = stopped_house();
    let action = Action::SetEngine { instrument: BASS_SOUND, module: "lp.sampler".to_owned() };
    assert_eq!(rig.rejection(action), None);
    rig
}

pub fn pick(rig: &mut Rig, name: &str, bytes: Vec<u8>) -> Vec<Event> {
    rig.disk.picked_sample = Some((name.to_owned(), bytes));
    rig.events(Action::ImportSample { instrument: BASS_SOUND })
}

fn four_hits() -> Vec<u8> {
    float_wav(RATE, 1, &hits(44_100, &[0, 11_025, 22_050, 33_075], 7))
}

fn project(rig: &Rig) -> &Project {
    rig.editor.project().expect("the song is open")
}

fn first(rig: &Rig) -> &SampleMeta {
    project(rig).samples.get(SampleId(0)).expect("the song holds a sample")
}

fn sample_list(events: &[Event]) -> Option<&SampleList> {
    events.iter().rev().find_map(|event| match event {
        Event::SampleMeta(list) => Some(list),
        _ => None,
    })
}

#[test]
fn a_picked_file_becomes_the_instruments_sample_stored_once_and_sent_to_the_engine() {
    let mut rig = sampled_house();
    let events = pick(&mut rig, "four hits.wav", four_hits());
    assert_eq!(rejection(&events), None);
    let list = sample_list(&events).expect("the samples are announced");
    assert_eq!(list.samples.len(), 1);
    let shown = &list.samples[0];
    assert_eq!((shown.name.as_str(), shown.frames, shown.channels), ("four hits", 48_000, 1));
    assert_eq!(shown.peaks.len(), 2 * 48_000_usize.div_ceil(256));

    let meta = first(&rig);
    let used = project(&rig).instruments[6].sample.clone().expect("the bass plays it");
    assert_eq!((used.sample, used.mode), (SampleId(0), SampleMode::Sliced));
    let key = format!("blobs/{}", meta.hash);
    let stored = rig.disk.files.get(&key).expect("the sample is stored under its hash");
    let audio = lp_analysis::decode_wav(stored).expect("a storage WAV");
    assert_eq!(lp_analysis::hash(&audio), meta.hash);
    assert_eq!(rig.disk.uploads, [(0, key, 48_000, 1)]);
    assert!(meta.onsets.len() >= 4, "{:?}", meta.onsets);
}

fn arrived(rig: &Rig) -> lp_model::SampleUse {
    project(rig).instruments[6].sample.clone().expect("the bass plays the import")
}

#[test]
fn a_sound_with_several_hits_arrives_cut_at_them_and_a_single_hit_arrives_played_by_pitch() {
    let mut rig = sampled_house();
    pick(&mut rig, "four hits.wav", four_hits());
    let loop_like = arrived(&rig);
    assert_eq!(loop_like.mode, SampleMode::Sliced);
    assert_eq!(loop_like.cut, Some(SliceBy::Onsets { sensitivity: 0.5 }));
    assert_eq!(loop_like.slices.len(), 4, "{:?}", loop_like.slices);

    let mut rig = sampled_house();
    pick(&mut rig, "one hit.wav", float_wav(RATE, 1, &hits(44_100, &[0], 3)));
    let one_shot = arrived(&rig);
    assert_eq!((one_shot.mode, one_shot.cut), (SampleMode::Pitched { root: 60 }, None));
    assert_eq!(one_shot.slices, Vec::<u32>::new());

    let mut rig = sampled_house();
    pick(&mut rig, "short roll.wav", float_wav(RATE, 1, &hits(11_025, &[0, 3_500, 7_000], 5)));
    assert_eq!(arrived(&rig).mode, SampleMode::Pitched { root: 60 }, "a quarter second is a hit");
}

#[test]
fn a_long_sound_with_many_hits_arrives_cut_at_its_loudest_so_its_slices_fit_one_bank_of_pads() {
    let loud: Vec<usize> = (0..12).map(|n| n * 11_025).collect();
    let quiet: Vec<usize> = loud.iter().map(|start| start + 5_512).collect();
    let mut signal = hits(12 * 11_025, &loud, 11);
    for (sample, soft) in signal.iter_mut().zip(hits(12 * 11_025, &quiet, 13)) {
        *sample += soft * 0.12;
    }
    let mut rig = sampled_house();
    pick(&mut rig, "groove.wav", float_wav(RATE, 1, &signal));
    let cut = arrived(&rig);
    assert_eq!(cut.mode, SampleMode::Sliced);
    assert!((3..=16).contains(&cut.slices.len()), "{:?}", cut.slices);
    let Some(SliceBy::Onsets { sensitivity }) = cut.cut else { panic!("cut at the hits") };
    assert!(sensitivity < 0.5, "turned down from the usual to fit the pads: {sensitivity}");
    let again = Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Onsets { sensitivity },
        gesture_id: None,
    };
    assert_eq!(rig.rejection(again), None);
    assert_eq!(arrived(&rig).slices, cut.slices, "the stored cut gives the same slices again");
}

#[test]
fn whole_or_slices_is_one_switch_that_cuts_by_the_way_last_chosen_and_undo_flips_it_back() {
    let mut rig = sampled_house();
    pick(&mut rig, "one hit.wav", float_wav(RATE, 1, &hits(44_100, &[0, 22_050], 3)));
    assert_eq!(arrived(&rig).mode, SampleMode::Pitched { root: 60 });
    let sliced = Action::SetSampleMode { instrument: BASS_SOUND, mode: SampleMode::Sliced };
    assert_eq!(rig.rejection(sliced.clone()), None);
    let cut = arrived(&rig);
    assert_eq!(
        (cut.mode, cut.cut),
        (SampleMode::Sliced, Some(SliceBy::Onsets { sensitivity: 0.5 }))
    );
    assert_eq!(cut.slices.len(), 2, "{:?}", cut.slices);

    let equal = Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Equal { parts: 16 },
        gesture_id: None,
    };
    assert_eq!(rig.rejection(equal), None);
    let whole =
        Action::SetSampleMode { instrument: BASS_SOUND, mode: SampleMode::Pitched { root: 60 } };
    assert_eq!(rig.rejection(whole), None);
    assert_eq!(arrived(&rig).slices.len(), 16, "whole keeps the cut for the way back");
    assert_eq!(rig.rejection(sliced), None);
    assert_eq!(
        (arrived(&rig).slices.len(), arrived(&rig).cut),
        (16, Some(SliceBy::Equal { parts: 16 }))
    );
    rig.act(Action::Undo);
    assert_eq!(arrived(&rig).mode, SampleMode::Pitched { root: 60 });
    rig.act(Action::Undo);
    assert_eq!(arrived(&rig).mode, SampleMode::Sliced);
    assert_eq!(arrived(&rig).cut, Some(SliceBy::Equal { parts: 16 }));
    for (sensitivity, gesture) in [(0.2, 9), (0.4, 9), (0.9, 9)] {
        let by = SliceBy::Onsets { sensitivity };
        let turned = Action::SliceSample {
            instrument: BASS_SOUND,
            by,
            gesture_id: Some(GestureId(gesture)),
        };
        assert_eq!(rig.rejection(turned), None);
    }
    assert_eq!(arrived(&rig).cut, Some(SliceBy::Onsets { sensitivity: 0.9 }));
    rig.act(Action::Undo);
    assert_eq!(arrived(&rig).cut, Some(SliceBy::Equal { parts: 16 }), "one turn is one edit");
    rig.act(Action::Redo);
    for wrong in [SliceBy::Onsets { sensitivity: 1.5 }, SliceBy::Equal { parts: 65 }] {
        let refused = Action::SliceSample { instrument: BASS_SOUND, by: wrong, gesture_id: None };
        assert_eq!(rig.rejection(refused), Some(Reason::OutOfRange), "{wrong:?}");
    }
}

#[test]
fn a_dragged_or_added_marker_snaps_to_the_nearest_rising_zero_crossing_unless_asked_not_to() {
    let mut rig = sampled_house();
    let wave: Vec<f32> =
        (0..RATE).map(|frame| if (frame / 300) % 2 == 0 { -0.4 } else { 0.4 }).collect();
    pick(&mut rig, "square.wav", float_wav(RATE, 1, &wave));
    let crossings = first(&rig).crossings.clone();
    assert!(crossings.iter().any(|offset| *offset != 255), "the import found zero crossings");
    let equal = Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Equal { parts: 4 },
        gesture_id: None,
    };
    assert_eq!(rig.rejection(equal), None);
    let rises: Vec<u32> = crossings
        .iter()
        .zip(0_u32..)
        .filter(|(offset, _)| **offset != 255)
        .map(|(offset, span)| span * 256 + u32::from(*offset))
        .collect();
    let nearest =
        |frame: u32| *rises.iter().min_by_key(|rise| rise.abs_diff(frame)).expect("rises");
    let moved = |rig: &Rig| arrived(rig).slices[1];
    let dragged = |frame, snap| Action::MoveSlice {
        instrument: BASS_SOUND,
        slice: 1,
        frame,
        snap,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(dragged(13_100, true)), None);
    assert_eq!(moved(&rig), nearest(13_100));
    assert_ne!(moved(&rig), 13_100);
    assert_eq!(rig.rejection(dragged(13_100, false)), None);
    assert_eq!(moved(&rig), 13_100, "the fine modifier places it exactly");
    let added = Action::AddSlice { instrument: BASS_SOUND, frame: 30_050, snap: true };
    assert_eq!(rig.rejection(added), None);
    assert!(arrived(&rig).slices.contains(&nearest(30_050)));
}

#[test]
fn importing_is_one_edit_that_undo_takes_back() {
    let mut rig = sampled_house();
    let before = project(&rig).clone();
    pick(&mut rig, "hits.wav", four_hits());
    let (_, commands) = rig.act(Action::Undo);
    assert_eq!(project(&rig), &before);
    assert!(commands.contains(&Command::SampleFree(lp_engine::command::SampleFree {
        sample: lp_engine::command::SampleId(0)
    })));
    rig.act(Action::Redo);
    assert_eq!(project(&rig).samples.count(), 1);
}

#[test]
fn a_file_that_is_not_audio_or_too_long_is_refused_and_changes_nothing() {
    let mut rig = sampled_house();
    let before = project(&rig).clone();
    assert_eq!(
        rejection(&pick(&mut rig, "notes.txt", b"not audio at all".repeat(50))),
        Some(Reason::SampleRefused { problem: SampleProblem::NotAudio })
    );
    let minute_and_a_bit = vec![0.1_f32; 61 * 8_000];
    let refused = pick(&mut rig, "long.wav", float_wav(8_000, 1, &minute_and_a_bit));
    assert_eq!(
        rejection(&refused),
        Some(Reason::SampleRefused { problem: SampleProblem::TooLong })
    );
    assert_eq!(project(&rig), &before);
    assert!(rig.disk.files.keys().all(|key| !key.starts_with("blobs/")));
}

#[test]
fn a_sample_that_would_fill_the_engines_memory_is_refused_and_says_so() {
    let mut rig = sampled_house();
    let samplers: Vec<InstrumentId> = (0..5).map(InstrumentId).collect();
    for sampler in &samplers {
        let action = Action::SetEngine { instrument: *sampler, module: "lp.sampler".to_owned() };
        assert_eq!(rig.rejection(action), None);
    }
    let minute: Vec<f32> = (0..60 * 24_000_u32)
        .map(|frame| f32::from(u16::try_from(frame % 97).expect("small")) / 97.0 - 0.5)
        .collect();
    for (seed, sampler) in (0_u8..).zip(&samplers[..4]) {
        let mut stereo: Vec<f32> = minute.iter().flat_map(|x| [*x, -*x]).collect();
        stereo[0] = f32::from(seed) / 10.0;
        rig.disk.picked_sample = Some(("minute.wav".to_owned(), float_wav(24_000, 2, &stereo)));
        let events = rig.events(Action::ImportSample { instrument: *sampler });
        assert_eq!(rejection(&events), None, "minute {seed}");
    }
    let mut fifth: Vec<f32> = minute.iter().flat_map(|x| [*x, *x]).collect();
    fifth[0] = 0.9;
    rig.disk.picked_sample = Some(("one more.wav".to_owned(), float_wav(24_000, 2, &fifth)));
    let refused = rig.events(Action::ImportSample { instrument: samplers[4] });
    let minute_bytes = 60 * 48_000 * 2 * 4;
    assert_eq!(
        rejection(&refused),
        Some(Reason::SampleNoRoom {
            place: RoomPlace::Song,
            sample_bytes: minute_bytes,
            held_bytes: 4 * minute_bytes,
            most_bytes: 96 * 1024 * 1024,
        })
    );
    assert_eq!(project(&rig).samples.count(), 4);
}

#[test]
fn a_sample_is_sliced_edited_marker_by_marker_and_laid_out_on_the_pattern() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let slices = |rig: &Rig| project(rig).instruments[6].sample.clone().expect("a sample").slices;
    let (_, commands) = rig.act(Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Equal { parts: 4 },
        gesture_id: None,
    });
    assert_eq!(slices(&rig), [0, 12_000, 24_000, 36_000]);
    assert!(commands.iter().any(|command| matches!(
        command,
        Command::SamplerBegin(begin) if begin.mode == EngineMode::Sliced
    )));
    let onsets = rig.act(Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Onsets { sensitivity: 0.5 },
        gesture_id: None,
    });
    assert_eq!(rejection(&onsets.0), None);
    let found = slices(&rig);
    assert_eq!(found.len(), 4, "{found:?}");
    for (found, hit) in found.iter().zip([0_u32, 12_000, 24_000, 36_000]) {
        assert!(found.abs_diff(hit) <= 480, "{found} for a hit at {hit}");
    }

    assert_eq!(
        rig.rejection(Action::MoveSlice {
            instrument: BASS_SOUND,
            slice: 1,
            frame: 13_000,
            snap: false,
            gesture_id: None
        }),
        None
    );
    assert_eq!(slices(&rig)[1], 13_000);
    let past = Action::MoveSlice {
        instrument: BASS_SOUND,
        slice: 1,
        frame: found[2] + 1,
        snap: false,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(past), Some(Reason::OutOfRange));
    assert_eq!(
        rig.rejection(Action::AddSlice { instrument: BASS_SOUND, frame: 40_000, snap: false }),
        None
    );
    assert_eq!(slices(&rig).len(), 5);
    assert_eq!(rig.rejection(Action::RemoveSlice { instrument: BASS_SOUND, slice: 4 }), None);
    assert_eq!(
        rig.rejection(Action::RemoveSlice { instrument: BASS_SOUND, slice: 9 }),
        Some(Reason::UnknownSlice)
    );

    let before = project(&rig).clone();
    assert_eq!(rig.rejection(Action::SliceToPattern { track: BASS }), None);
    let pattern =
        rig.editor.project().and_then(|p| p.patterns.first().cloned()).expect("a pattern");
    let clip = pattern.clips[1].and_then(|clip| project(&rig).clip(clip).cloned()).expect("a clip");
    let written: Vec<(u16, u8)> =
        clip.lanes[0].iter().map(|(step, written)| (*step, written.notes[0].pitch)).collect();
    let tempo = project(&rig).tempo_cbpm;
    let step_of = |frame: u32| (u64::from(frame) * u64::from(tempo) / 300_000 + 120) / 240;
    let expected: Vec<(u16, u8)> = slices(&rig)
        .iter()
        .zip(36..)
        .map(|(frame, pitch)| (u16::try_from(step_of(*frame)).expect("a step"), pitch))
        .collect();
    assert_eq!(
        written, expected,
        "a second of hits is no plain bar, so each lands where it falls in time"
    );
    assert_eq!(written[1].0, 2, "the second hit, a quarter second in, is two sixteenths later");
    rig.act(Action::Undo);
    assert_eq!(project(&rig), &before, "laying out the slices is one edit");
}

#[test]
fn only_a_sampler_takes_a_sample_and_slices_need_a_sample() {
    let (mut rig, _) = stopped_house();
    assert_eq!(
        rig.rejection(Action::ImportSample { instrument: BASS_SOUND }),
        Some(Reason::NotASampler)
    );
    let mut rig = sampled_house();
    let cut = Action::SliceSample {
        instrument: BASS_SOUND,
        by: SliceBy::Equal { parts: 2 },
        gesture_id: None,
    };
    assert_eq!(rig.rejection(cut), Some(Reason::UnknownSample));
    let pitched =
        Action::SetSampleMode { instrument: BASS_SOUND, mode: SampleMode::Pitched { root: 128 } };
    assert_eq!(rig.rejection(pitched), Some(Reason::OutOfRange));
}

#[test]
fn removing_a_sample_silences_its_instruments_and_undo_brings_both_back() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let with_sample = project(&rig).clone();
    let (_, commands) = rig.act(Action::RemoveSample { sample: SampleId(0) });
    assert!(project(&rig).samples.is_empty());
    assert!(project(&rig).instruments[6].sample.is_none());
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::SetInstrument(set) if set.instrument.0 == 6))
    );
    rig.act(Action::Undo);
    assert_eq!(project(&rig), &with_sample);
}

#[test]
fn a_reloaded_song_sends_its_samples_again_from_storage() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    rig.act(Action::Save);
    let hash = first(&rig).hash.clone();
    let mut disk = std::mem::take(&mut rig.disk);
    disk.uploads.clear();
    let mut again = Rig::on(disk);
    again.act(Action::EngineReady);
    assert_eq!(again.rejection(Action::OpenSong { song: SongId(1) }), None);
    assert_eq!(again.disk.uploads, [(0, format!("blobs/{hash}"), 48_000, 1)]);
}

#[test]
fn an_exported_song_carries_its_samples_and_brings_them_into_another_installation() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let hash = first(&rig).hash.clone();
    assert_eq!(rig.rejection(Action::ExportSong { song: SongId(1) }), None);
    let (name, archive) = rig.disk.saved.last().cloned().expect("a file was saved");
    assert_eq!(std::path::Path::new(&name).extension().and_then(|e| e.to_str()), Some("lnp"));

    let mut other = Rig::new();
    other.act(Action::EngineReady);
    let output = other.editor.host_response(HostResponse::FilePicked { bytes: archive });
    let events = other.disk.serve(&mut other.editor, output);
    assert_eq!(rejection(&events), None);
    assert!(other.disk.files.contains_key(&format!("blobs/{hash}")));
}

#[test]
fn an_archive_whose_sample_is_not_the_audio_it_names_is_refused() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let hash = first(&rig).hash.clone();
    let key = format!("blobs/{hash}");
    let other = lp_analysis::encode_wav(
        &lp_analysis::import(&float_wav(48_000, 1, &vec![0.25; 48_000])).expect("audio"),
    );
    rig.disk.files.insert(key, other);
    rig.act(Action::ExportSong { song: SongId(1) });
    let (_, archive) = rig.disk.saved.last().cloned().expect("a file was saved");
    let mut fresh = Rig::new();
    fresh.act(Action::EngineReady);
    let output = fresh.editor.host_response(HostResponse::FilePicked { bytes: archive });
    let events = fresh.disk.serve(&mut fresh.editor, output);
    assert_eq!(rejection(&events), Some(Reason::InvalidFile));
    assert!(fresh.disk.files.keys().all(|key| !key.starts_with("blobs/")));
}

fn chunk(first_frame: u32, level: f32) -> Vec<u8> {
    let mut bytes = Vec::new();
    Reply::RecordChunk(RecordChunk { first_frame, frames: [level; RECORD_CHUNK_FRAMES * 2] })
        .encode(&mut bytes);
    bytes
}

#[test]
fn resampling_records_the_master_and_keeps_it_as_a_new_sample_undo_can_take_back() {
    let mut rig = sampled_house();
    let before = project(&rig).clone();
    let (_, started) = rig.act(Action::StartResampling { source: ResampleSource::Master });
    assert!(started.iter().any(|command| matches!(command, Command::RecordStart(_))));
    for index in 0..300_u32 {
        let output = rig.editor.engine_reply(&chunk(index * 16, 0.25));
        rig.disk.serve(&mut rig.editor, output);
    }
    let (_, stopped) = rig.act(Action::StopResampling);
    assert!(stopped.contains(&Command::RecordStop));
    assert!(project(&rig).samples.is_empty(), "the take arrives when the engine says it ended");
    let mut end = Vec::new();
    Reply::RecordStopped(RecordStopped { frames: 4_800, overrun: 0 }).encode(&mut end);
    let output = rig.editor.engine_reply(&end);
    let events = rig.disk.serve(&mut rig.editor, output);
    assert_eq!(rejection(&events), None);
    let taken = first(&rig);
    assert_eq!((taken.frames, taken.channels), (4_800, 2));
    assert!(rig.disk.files.contains_key(&format!("blobs/{}", taken.hash)));
    rig.act(Action::Undo);
    assert_eq!(project(&rig), &before);
}

#[test]
fn resampling_is_refused_twice_and_a_stop_needs_a_start() {
    let mut rig = sampled_house();
    assert_eq!(rig.rejection(Action::StopResampling), Some(Reason::NotResampling));
    let master = Action::StartResampling { source: ResampleSource::Master };
    assert_eq!(rig.rejection(master.clone()), None);
    assert_eq!(rig.rejection(master), Some(Reason::AlreadyResampling));
    let empty = Action::StartResampling { source: ResampleSource::Track { track: TrackId(12) } };
    rig.act(Action::StopResampling);
    assert_eq!(rig.rejection(empty), Some(Reason::UnknownTrack));
}

#[test]
fn the_state_names_every_sample_without_its_audio() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let state = rig.editor.state();
    let list = sample_list(&state).expect("the state names the samples");
    assert_eq!(list.samples.len(), 1);
    let json = serde_json::to_string(list).expect("json");
    assert!(json.len() < 16_000, "{} bytes for one sample's name and overview", json.len());
    let bass = project(&rig).tracks[1].kind.clone();
    assert!(matches!(bass, TrackKind::Melodic { instrument, .. } if instrument == BASS_SOUND));
}

#[test]
fn a_factory_kit_arrives_as_a_kit_track_of_recorded_one_shots_with_its_hats_choked() {
    let (mut rig, _) = stopped_house();
    let kits = rig.editor.state().into_iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog.kits),
        _ => None,
    });
    let kits = kits.expect("the catalog lists the kits");
    let acoustic = kits.iter().find(|kit| kit.kit == "acoustic").expect("the acoustic kit");
    assert!(kits.iter().any(|kit| kit.kit == "percussion"));
    let before = project(&rig).clone();
    assert_eq!(rig.rejection(Action::AddKit { kit: "acoustic".to_owned() }), None);
    let added =
        project(&rig).tracks.iter().find(|track| track.name == "Acoustic").expect("a new track");
    let TrackKind::Kit { rows } = &added.kind else { panic!("a kit track") };
    assert_eq!(rows.len(), acoustic.rows.len());
    for row in rows {
        let instrument = &project(&rig).instruments[row.instrument.index()];
        assert_eq!(instrument.source.module, "lp.sampler", "{}", row.name);
        let used = instrument.sample.as_ref().expect("a one-shot");
        assert_eq!((used.mode, used.slices.len()), (SampleMode::Sliced, 0), "{}", row.name);
    }
    let hats: Vec<Option<u8>> =
        rows.iter().filter(|row| row.name.contains("hat")).map(|row| row.choke_group).collect();
    assert!(hats.len() == 2 && hats.iter().all(|group| *group == hats[0] && group.is_some()));
    assert_eq!(rig.disk.uploads.len(), rows.len());
    rig.act(Action::Undo);
    assert_eq!(project(&rig), &before, "adding a kit is one edit");
    assert_eq!(rig.rejection(Action::AddKit { kit: "none".to_owned() }), Some(Reason::UnknownKit));
}

#[test]
fn a_recorded_one_shot_plays_beside_synthesised_rows_on_the_same_kit() {
    let (mut rig, _) = stopped_house();
    let TrackKind::Kit { rows } = project(&rig).tracks[0].kind.clone() else { panic!("a kit") };
    let hat = rows.iter().find(|row| row.name.contains("hat")).expect("a hat row").instrument;
    let action = Action::SetEngine { instrument: hat, module: "lp.sampler".to_owned() };
    assert_eq!(rig.rejection(action), None);
    rig.disk.picked_sample = Some(("hat.wav".to_owned(), four_hits()));
    assert_eq!(rig.rejection(Action::ImportSample { instrument: hat }), None);
    let cut = Action::SetSampleMode { instrument: hat, mode: SampleMode::Sliced };
    assert_eq!(rig.rejection(cut), None);
    let modules: Vec<&str> = rows
        .iter()
        .map(|row| project(&rig).instruments[row.instrument.index()].source.module.as_str())
        .collect();
    assert!(modules.contains(&"lp.sampler") && modules.contains(&"lp.drum"), "{modules:?}");
}

#[test]
fn a_sample_that_storage_will_not_take_leaves_the_song_as_it_was() {
    let mut rig = sampled_house();
    let before = project(&rig).clone();
    rig.disk.full = true;
    let events = pick(&mut rig, "hits.wav", four_hits());
    assert_eq!(
        rejection(&events),
        Some(Reason::SampleRefused { problem: SampleProblem::StorageFull })
    );
    assert_eq!(project(&rig), &before);
    assert_eq!(rig.disk.uploads, []);
}

#[test]
fn a_sample_joins_the_song_only_once_it_is_stored() {
    let mut rig = sampled_house();
    rig.disk.picked_sample = Some(("hits.wav".to_owned(), four_hits()));
    let output = rig.editor.dispatch(Action::ImportSample { instrument: BASS_SOUND });
    let mut answers = Vec::new();
    let mut keep = None;
    for request in output.host_requests {
        if let HostRequest::PickSample = request {
            let (name, bytes) = rig.disk.picked_sample.take().expect("a file was picked");
            let analysed = lp_editor::samples::analyse(&name, &bytes).expect("audio");
            keep = Some((format!("blobs/{}", analysed.meta.hash), analysed.wav));
            answers.push(HostResponse::SampleAnalysed { meta: analysed.meta });
        }
    }
    let (key, wav) = keep.expect("the host was asked for a file");
    for answer in answers {
        let output = rig.editor.host_response(answer);
        assert_eq!(output.host_requests, [HostRequest::KeepSample { key: key.clone() }]);
    }
    assert!(project(&rig).samples.is_empty(), "nothing joins the song before it is stored");
    rig.disk.files.insert(key.clone(), wav);
    let output = rig.editor.host_response(HostResponse::Written { key, ok: true });
    assert_eq!(rejection(&output.events), None);
    assert_eq!(project(&rig).samples.count(), 1);
}

#[test]
fn removing_one_sample_sends_no_other_sample_to_the_engine_again() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let other = float_wav(RATE, 1, &hits(22_050, &[0, 11_025], 3));
    let keys = InstrumentId(7);
    rig.act(Action::SetEngine { instrument: keys, module: "lp.sampler".to_owned() });
    rig.disk.picked_sample = Some(("other.wav".to_owned(), other));
    let (events, _) = rig.act(Action::ImportSample { instrument: keys });
    assert_eq!(rejection(&events), None);
    let second = project(&rig).samples.get(SampleId(1)).cloned().expect("a second sample");
    rig.disk.uploads.clear();

    let (_, commands) = rig.act(Action::RemoveSample { sample: SampleId(0) });
    assert_eq!(rig.disk.uploads, []);
    let freed: Vec<u16> = commands
        .iter()
        .filter_map(|command| match command {
            Command::SampleFree(free) => Some(free.sample.0),
            _ => None,
        })
        .collect();
    assert_eq!(freed, [0]);
    assert_eq!(project(&rig).samples.get(SampleId(1)), Some(&second));
    let played = project(&rig).instruments[keys.index()].sample.clone();
    assert_eq!(played.map(|used| used.sample), Some(SampleId(1)));
}

fn blob_keys(rig: &Rig) -> Vec<String> {
    rig.disk.files.keys().filter(|key| key.starts_with("blobs/")).cloned().collect()
}

fn bank(events: &[Event]) -> Option<&SampleBank> {
    events.iter().rev().find_map(|event| match event {
        Event::SampleBank(bank) => Some(bank),
        _ => None,
    })
}

fn reopened(rig: &mut Rig) -> Rig {
    rig.act(Action::Save);
    let disk = std::mem::take(&mut rig.disk);
    let mut again = Rig::on(disk);
    again.act(Action::EngineReady);
    again
}

#[test]
fn a_sample_stored_but_never_taken_into_a_song_is_collected_at_the_next_start() {
    let mut rig = sampled_house();
    let orphan = lp_editor::samples::analyse("lost.wav", &four_hits()).expect("audio");
    rig.disk.files.insert(format!("blobs/{}", orphan.meta.hash), orphan.wav);
    let again = reopened(&mut rig);
    assert_eq!(blob_keys(&again), Vec::<String>::new());
}

#[test]
fn a_sample_any_song_uses_is_never_collected() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let key = format!("blobs/{}", first(&rig).hash);
    rig.act(Action::CloseSong);
    let mut again = reopened(&mut rig);
    assert_eq!(blob_keys(&again), [key.as_str()]);
    assert_eq!(again.rejection(Action::OpenSong { song: SongId(1) }), None);
    again.act(Action::CloseSong);
    assert_eq!(blob_keys(&again), [key]);
}

#[test]
fn a_sample_only_the_undo_history_reaches_stays_until_the_song_closes() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let hash = first(&rig).hash.clone();
    rig.act(Action::RemoveSample { sample: SampleId(0) });
    assert_eq!(
        rig.rejection(Action::ForgetSample { hash: hash.clone() }),
        Some(Reason::SampleInUse)
    );
    assert_eq!(blob_keys(&rig).len(), 1, "undo can still bring it back");
    rig.act(Action::Undo);
    assert_eq!(project(&rig).samples.count(), 1);
    rig.act(Action::Redo);
    rig.act(Action::CloseSong);
    assert_eq!(blob_keys(&rig), Vec::<String>::new());
}

#[test]
fn forgetting_a_sample_takes_it_out_of_closed_songs_and_frees_its_audio() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    let hash = first(&rig).hash.clone();
    rig.act(Action::CloseSong);
    assert_eq!(rig.rejection(Action::ForgetSample { hash: hash.clone() }), None);
    assert_eq!(blob_keys(&rig), Vec::<String>::new());
    assert_eq!(rig.rejection(Action::OpenSong { song: SongId(1) }), None);
    assert!(project(&rig).samples.is_empty());
    assert!(project(&rig).instruments[BASS_SOUND.index()].sample.is_none());
    assert_eq!(rig.rejection(Action::ForgetSample { hash }), Some(Reason::UnknownSample));
}

#[test]
fn nothing_is_collected_while_a_song_cannot_be_read() {
    let mut rig = sampled_house();
    pick(&mut rig, "hits.wav", four_hits());
    rig.act(Action::CloseSong);
    rig.act(Action::Save);
    let mut disk = std::mem::take(&mut rig.disk);
    disk.files.insert("song-7.json".to_owned(), b"{ damaged".to_vec());
    let orphan =
        lp_editor::samples::analyse("lost.wav", &float_wav(RATE, 1, &[0.5; 400])).expect("audio");
    disk.files.insert(format!("blobs/{}", orphan.meta.hash), orphan.wav);
    let again = Rig::on(disk);
    assert_eq!(blob_keys(&again).len(), 2);
}

#[test]
fn the_bank_names_each_sample_its_size_and_the_songs_that_use_it() {
    let mut rig = sampled_house();
    let events = pick(&mut rig, "hits.wav", four_hits());
    let shown = bank(&events).expect("the bank is announced");
    assert_eq!(shown.samples.len(), 1);
    let sample = &shown.samples[0];
    assert_eq!((sample.name.as_str(), sample.frames, sample.bytes), ("hits", 48_000, 192_044));
    assert_eq!(sample.songs.len(), 1);
    assert_eq!((sample.open, sample.instruments), (Some(SampleId(0)), 1));
    assert_eq!(shown.budget.bank_bytes, 192_044);
    assert_eq!(shown.budget.song_bytes, 192_000);
    assert_eq!(shown.budget.song_most_samples, 128);
}

fn stored_bytes(rig: &Rig) -> u64 {
    rig.disk.files.values().map(|bytes| u64::try_from(bytes.len()).expect("small")).sum()
}

#[test]
fn a_sample_the_browser_plainly_has_no_room_for_is_refused_with_both_sizes() {
    let mut rig = sampled_house();
    rig.act(Action::Save);
    rig.disk.quota = Some(stored_bytes(&rig) + 100_000);
    let events = pick(&mut rig, "hits.wav", four_hits());
    assert_eq!(
        rejection(&events),
        Some(Reason::SampleNoRoom {
            place: RoomPlace::Storage,
            sample_bytes: 192_044,
            held_bytes: 0,
            most_bytes: 100_000,
        })
    );
    assert!(project(&rig).samples.is_empty());
    assert_eq!(blob_keys(&rig), Vec::<String>::new());
}

#[test]
fn an_estimate_that_is_missing_or_cannot_be_true_never_refuses_an_import_by_itself() {
    let cases: [(&str, Option<u64>, u64); 3] = [
        ("no estimate", None, 0),
        ("a quota of nothing", Some(0), 0),
        ("usage already past the quota", Some(1_000), 50_000_000),
    ];
    for (name, quota, other_usage) in cases {
        let mut rig = sampled_house();
        rig.disk.quota = quota;
        rig.disk.other_usage = other_usage;
        let events = pick(&mut rig, "hits.wav", four_hits());
        assert_eq!(rejection(&events), None, "{name}");
        assert_eq!(project(&rig).samples.count(), 1, "{name}");
    }
}

#[test]
fn a_write_storage_refuses_says_storage_is_full_whatever_the_estimate_said() {
    let mut rig = sampled_house();
    rig.disk.quota = Some(10_000_000_000);
    rig.disk.full = true;
    let events = pick(&mut rig, "hits.wav", four_hits());
    assert_eq!(
        rejection(&events),
        Some(Reason::SampleRefused { problem: SampleProblem::StorageFull })
    );
}

fn exported_wav(rig: &mut Rig) -> Vec<f64> {
    assert_eq!(rig.rejection(Action::ExportAudio { song: SongId(1) }), None);
    let (_, wav) = rig.disk.saved.last().cloned().expect("the export was saved");
    wav[44..]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[a, b, c]| f64::from(i32::from_le_bytes([0, *a, *b, *c]) >> 8) / 8_388_607.0)
        .collect()
}

fn apart(one: &[f64], other: &[f64]) -> f64 {
    let longest = one.len().max(other.len());
    (0..longest)
        .map(|at| one.get(at).unwrap_or(&0.0) - other.get(at).unwrap_or(&0.0))
        .map(|difference| difference * difference)
        .sum()
}

#[test]
fn a_song_exports_with_its_samples_sounding_and_without_them_once_removed() {
    let mut rig = sampled_house();
    let without = exported_wav(&mut rig);
    pick(&mut rig, "drone.wav", float_wav(RATE, 1, &vec![0.8; 44_100]));
    let with_sample = exported_wav(&mut rig);
    let one_step_of_24_bits = 1.0 / 8_388_607.0;
    let values = f64::from(u32::try_from(without.len()).expect("a short song"));
    let quantisation = values * one_step_of_24_bits * one_step_of_24_bits;
    assert!(apart(&with_sample, &without) > 1.0e6 * quantisation, "the sample is heard");
    rig.act(Action::RemoveSample { sample: SampleId(0) });
    assert_eq!(exported_wav(&mut rig), without);
}

#[test]
fn a_sample_carries_one_peak_pair_for_every_256_frames_so_every_zoom_is_drawn_from_peaks() {
    let analysed = lp_editor::samples::analyse("hits.wav", &four_hits()).expect("audio");
    assert_eq!(analysed.meta.peaks.len(), 2 * 48_000_usize.div_ceil(256));
    let minute = float_wav(8_000, 1, &vec![0.1; 60 * 8_000]);
    let longest = lp_editor::samples::analyse("minute.wav", &minute).expect("audio");
    assert_eq!(longest.meta.peaks.len(), 2 * 11_250);
    let mut project = project(&sampled_house()).clone();
    project.samples.insert(longest.meta);
    assert_eq!(lp_model::validate(&project), Ok(()));
}

#[test]
fn importing_over_a_sampler_again_and_again_never_fills_the_song_with_what_no_longer_plays() {
    let mut rig = sampled_house();
    let half_minute = |seed: u8| {
        let mut stereo = vec![0.2_f32; 30 * 24_000 * 2];
        stereo[0] = f32::from(seed) / 100.0;
        float_wav(24_000, 2, &stereo)
    };
    for seed in 0..10 {
        let events = pick(&mut rig, "take.wav", half_minute(seed));
        assert_eq!(rejection(&events), None, "import {seed}");
    }
    assert_eq!(project(&rig).samples.count(), 1);
    let before = project(&rig).clone();
    rig.act(Action::Undo);
    assert_eq!(project(&rig).samples.count(), 1);
    assert_ne!(project(&rig), &before, "undo brings back the sample it replaced");
}
