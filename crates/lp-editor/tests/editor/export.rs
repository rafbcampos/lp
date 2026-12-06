use lp_editor::Output;
use lp_editor::host::{HostRequest, HostResponse};
use lp_editor::protocol::{Action, ChainAddress, Event, ExportStatus, Reason, SongId};
use lp_engine::reply::{self, Reply};
use lp_engine::{Engine, Limits};
use lp_model::TrackId;

use crate::support::{Rig, rejection};

const SONG: SongId = SongId(1);
const EXPORT: Action = Action::ExportAudio { song: SONG };
const HEADER_BYTES: usize = 44;
const BYTES_PER_FRAME: usize = 6;
const LONGEST_TAIL_STEPS: usize = 4_000;
const SETTLING_QUANTA: usize = 16;
const FULL_SCALE: f64 = 8_388_607.0;

#[derive(Default)]
pub struct Exported {
    name: String,
    header: Vec<u8>,
    data: Vec<u8>,
    statuses: Vec<ExportStatus>,
    discarded: bool,
    finished: bool,
    refused: Option<Reason>,
    next: Option<u32>,
}

impl Exported {
    fn take(&mut self, output: Output) {
        self.refused = self.refused.take().or_else(|| rejection(&output.events));
        self.statuses.extend(output.events.iter().filter_map(|event| match event {
            Event::Export { status } => Some(*status),
            _ => None,
        }));
        self.next = None;
        for request in output.host_requests {
            match request {
                HostRequest::RenderNext { run } => self.next = Some(run),
                HostRequest::AppendFile { bytes } => self.data.extend(bytes),
                HostRequest::FinishFile { name, header } => {
                    (self.name, self.header, self.finished) = (name, header, true);
                }
                HostRequest::DiscardFile => self.discarded = true,
                _ => {}
            }
        }
    }

    fn step(&mut self, rig: &mut Rig) -> bool {
        let Some(run) = self.next else { return false };
        self.take(rig.editor.host_response(HostResponse::RenderReady { run }));
        true
    }

    fn started(rig: &mut Rig) -> Self {
        let mut exported = Self::default();
        exported.take(rig.editor.dispatch(EXPORT));
        exported
    }

    pub fn whole(rig: &mut Rig) -> Self {
        let mut exported = Self::started(rig);
        for _ in 0..LONGEST_TAIL_STEPS {
            if !exported.step(rig) {
                break;
            }
        }
        assert!(exported.finished, "the export never ended");
        exported
    }

    fn frames(&self) -> usize {
        self.data.len() / BYTES_PER_FRAME
    }

    pub fn samples(&self) -> Vec<i32> {
        let triples = self.data.as_chunks::<3>().0;
        triples.iter().map(|[a, b, c]| i32::from_le_bytes([0, *a, *b, *c]) >> 8).collect()
    }
}

fn opened() -> Rig {
    let mut rig = Rig::with_house_stored();
    rig.act(Action::EngineReady);
    rig.act(Action::OpenSong { song: SONG });
    rig.act(Action::Stop);
    rig
}

fn song_frames(rig: &Rig) -> usize {
    let project = rig.editor.project().expect("open");
    let frames = project.length_ticks() * 300_000 / u64::from(project.tempo_cbpm);
    usize::try_from(frames).expect("short")
}

#[test]
fn the_file_is_a_24_bit_stereo_wav_at_48_kilohertz_named_after_the_song() {
    let mut rig = opened();
    let exported = Exported::whole(&mut rig);
    let project = rig.editor.project().expect("open");
    assert_eq!(exported.name, format!("{}.wav", project.meta.name));
    let data = u32::try_from(exported.data.len()).expect("short");
    let mut expected = b"RIFF".to_vec();
    expected.extend((data + 36).to_le_bytes());
    expected.extend(b"WAVEfmt ");
    expected.extend(16_u32.to_le_bytes());
    expected.extend([1, 0, 2, 0]);
    expected.extend(48_000_u32.to_le_bytes());
    expected.extend(288_000_u32.to_le_bytes());
    expected.extend([6, 0, 24, 0]);
    expected.extend(b"data");
    expected.extend(data.to_le_bytes());
    assert_eq!(expected.len(), HEADER_BYTES);
    assert_eq!(exported.header, expected);
    assert_eq!(exported.data.len() % BYTES_PER_FRAME, 0);
}

#[test]
fn it_ends_when_the_last_tail_has_died_away() {
    let mut rig = opened();
    let exported = Exported::whole(&mut rig);
    let samples = exported.samples();
    let song = song_frames(&rig);
    assert!(exported.frames() > song + 4_800, "{} frames of {song}", exported.frames());
    assert!(samples[song * 2..].iter().any(|sample| sample.abs() > 100), "the tail is heard");
    let last = &samples[samples.len() - 64..];
    assert!(last.iter().all(|sample| sample.abs() <= 1), "nothing is cut off: {last:?}");
}

fn live(rig: &mut Rig) -> Vec<f32> {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let mut process = |control: &mut lp_engine::Control| {
        let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
        audio.process(&mut left, &mut right);
        let mut bytes = [0; 4096];
        let written = control.drain(&mut bytes);
        let ended = reply::decode(&bytes[..written]).any(|r| matches!(r, Reply::SongEnded(_)));
        (left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect::<Vec<f32>>(), ended)
    };
    control.push(&rig.editor.dispatch(Action::EngineReady).engine_commands);
    while !control.is_settled() {
        process(&mut control);
    }
    for _ in 0..SETTLING_QUANTA {
        process(&mut control);
    }
    control.push(&rig.editor.dispatch(Action::PlaySong { row: 0 }).engine_commands);
    let mut played = Vec::new();
    loop {
        let (block, ended) = process(&mut control);
        played.extend(block);
        if ended {
            return played;
        }
    }
}

#[test]
fn it_is_what_playing_the_song_sounds_like() {
    let mut rig = opened();
    let exported = Exported::whole(&mut rig).samples();
    let heard = live(&mut rig);
    assert!(heard.len() > 2 * song_frames(&rig) - 256);
    let loudest = heard.iter().fold(0.0_f32, |peak, x| peak.max(x.abs()));
    assert!(loudest > 0.2, "{loudest}");
    let furthest = heard
        .iter()
        .zip(&exported)
        .map(|(heard, written)| (f64::from(*heard) - f64::from(*written) / FULL_SCALE).abs())
        .fold(0.0_f64, f64::max);
    assert!(furthest < 0.6 / FULL_SCALE, "{furthest}");
}

#[test]
fn progress_rises_to_the_end_and_then_the_export_is_over() {
    let mut rig = opened();
    let exported = Exported::whole(&mut rig);
    let Some((ExportStatus::Idle, rendering)) = exported.statuses.split_last() else {
        panic!("{:?}", exported.statuses);
    };
    let steps: Vec<(bool, u8)> = rendering
        .iter()
        .map(|status| match status {
            ExportStatus::Rendering { song, percent, ringing } => {
                assert_eq!(*song, SONG);
                (*ringing, *percent)
            }
            ExportStatus::Idle => panic!("idle in the middle"),
        })
        .collect();
    assert_eq!(steps.first(), Some(&(false, 0)));
    assert_eq!(steps.last(), Some(&(true, 100)));
    assert!(steps.is_sorted() && steps.len() > 5, "{steps:?}");
}

#[test]
fn cancelling_leaves_nothing_behind_and_another_export_can_start() {
    let mut rig = opened();
    assert_eq!(rig.rejection(Action::CancelExport), Some(Reason::NotExporting));
    let mut exported = Exported::started(&mut rig);
    exported.step(&mut rig);
    exported.step(&mut rig);
    let stale = exported.next.expect("still rendering");
    exported.take(rig.editor.dispatch(Action::CancelExport));
    assert!(exported.discarded && !exported.finished && exported.next.is_none());
    assert_eq!(exported.statuses.last(), Some(&ExportStatus::Idle));

    let mut again = Exported::started(&mut rig);
    assert_ne!(again.next, Some(stale));
    let ignored = rig.editor.host_response(HostResponse::RenderReady { run: stale });
    assert_eq!(ignored, Output::default(), "a step of the cancelled export does nothing");
    while again.step(&mut rig) {}
    assert!(again.finished);
}

#[test]
fn only_one_song_is_exported_at_a_time_and_only_one_that_exists() {
    let mut rig = opened();
    let unknown = Action::ExportAudio { song: SongId(40) };
    assert_eq!(rig.rejection(unknown), Some(Reason::UnknownSong));
    let mut exported = Exported::started(&mut rig);
    exported.step(&mut rig);
    let second = rig.editor.dispatch(EXPORT);
    assert_eq!(rejection(&second.events), Some(Reason::Exporting));
    assert_eq!(second.host_requests, []);
    while exported.step(&mut rig) {}
    assert!(exported.finished);
}

#[test]
fn edits_made_meanwhile_are_not_in_the_file_and_the_live_engine_is_left_alone() {
    let untouched = Exported::whole(&mut opened());
    let mut rig = opened();
    let output = rig.editor.dispatch(EXPORT);
    assert_eq!(output.engine_commands, Vec::<u8>::new());
    let mut exported = Exported::default();
    exported.take(output);
    exported.step(&mut rig);
    rig.act(Action::AddInsert { chain: ChainAddress::Master, module: "lp.drive".to_owned() });
    rig.act(Action::SetTrackMute { track: TrackId(0), mute: true });
    rig.act(Action::CloseSong);
    while exported.step(&mut rig) {}
    assert_eq!(exported.data, untouched.data);
    assert_eq!(exported.header, untouched.header);
}

#[test]
fn a_song_too_long_for_the_file_format_is_refused_before_it_starts() {
    let mut rig = opened();
    rig.act(Action::SetTempo { cbpm: 4_000, gesture_id: None });
    let pattern = lp_model::PatternId(0);
    for _ in 0..40 {
        rig.act(Action::AddSongRow { pattern, at: 0 });
        for _ in 0..3 {
            rig.act(Action::ShiftSongRepeats { row: 0, by: 127 });
        }
    }
    let exported = Exported::started(&mut rig);
    let limit = lp_editor::protocol::Limit::FileSize;
    assert_eq!(exported.refused, Some(Reason::LimitReached { limit }));
    assert!(exported.next.is_none() && exported.statuses.is_empty());
}
