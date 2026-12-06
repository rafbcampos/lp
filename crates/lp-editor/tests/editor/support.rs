use std::collections::{BTreeMap, BTreeSet};

use lp_editor::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use lp_editor::protocol::{Action, Event, Reason, SampleProblem, SongId};
use lp_editor::{Editor, Entropy, Output};
use lp_engine::command::{self, Command};
use lp_engine::reply::{KIND_NOTE_STAMP, NoteStamp};
use lp_model::SampleMeta;

#[derive(Default)]
pub struct Disk {
    pub files: BTreeMap<String, Vec<u8>>,
    pub journal: BTreeMap<String, Vec<u8>>,
    pub saved: Vec<(String, Vec<u8>)>,
    pub appended: Vec<u8>,
    pub stuck: BTreeSet<String>,
    pub unlistable: bool,
    pub picked_sample: Option<(String, Vec<u8>)>,
    pub uploads: Vec<(u16, String, u32, u8)>,
    pub analysed: BTreeMap<String, Vec<u8>>,
    pub commands_after_answers: Vec<u8>,
    pub full: bool,
    pub quota: Option<u64>,
    pub other_usage: u64,
}

impl Disk {
    fn analyse(&mut self, name: &str, bytes: &[u8]) -> Result<SampleMeta, SampleProblem> {
        let analysed = lp_editor::samples::analyse(name, bytes)?;
        self.analysed.insert(format!("blobs/{}", analysed.meta.hash), analysed.wav);
        Ok(analysed.meta)
    }

    pub fn serve(&mut self, editor: &mut Editor, output: Output) -> Vec<Event> {
        let mut events = output.events;
        let mut waiting: Vec<HostRequest> = output.host_requests;
        while !waiting.is_empty() {
            let mut next = Vec::new();
            for request in waiting {
                if let Some(response) = self.carry_out(request) {
                    let answered = editor.host_response(response);
                    events.extend(answered.events);
                    self.commands_after_answers.extend(answered.engine_commands);
                    next.extend(answered.host_requests);
                }
            }
            waiting = next;
        }
        events
    }

    fn keep_samples(&mut self, request: HostRequest) -> Option<HostResponse> {
        match request {
            HostRequest::EstimateStorage => {
                let ours: u64 = self.files.values().map(|bytes| bytes.len() as u64).sum();
                let usage = ours + self.other_usage;
                self.quota.map(|quota| HostResponse::StorageEstimated { usage, quota })
            }
            HostRequest::KeepSample { key } => {
                let held = self.analysed.remove(&key).filter(|_| !self.full);
                let ok = held.is_some();
                if let Some(bytes) = held {
                    self.files.insert(key.clone(), Vec::clone(&bytes));
                }
                Some(HostResponse::Written { key, ok })
            }
            _ => None,
        }
    }

    fn carry_out(&mut self, request: HostRequest) -> Option<HostResponse> {
        match request {
            HostRequest::List => {
                if self.unlistable {
                    return Some(HostResponse::Listed { outcome: ListOutcome::Failed });
                }
                let keys = self.files.keys().cloned().collect();
                Some(HostResponse::Listed { outcome: ListOutcome::Keys(keys) })
            }
            HostRequest::Read { key } => {
                let outcome = if self.stuck.contains(&key) {
                    ReadOutcome::Failed
                } else {
                    self.files.get(&key).cloned().map_or(ReadOutcome::Missing, ReadOutcome::Stored)
                };
                Some(HostResponse::Read { key, outcome })
            }
            HostRequest::Journal { key, bytes } => {
                self.journal.insert(key, Vec::clone(&bytes));
                None
            }
            HostRequest::Forget { key } => {
                self.journal.remove(&key);
                None
            }
            HostRequest::Write { key, bytes } => {
                let ok = !self.full;
                if ok {
                    self.files.insert(key.clone(), Vec::clone(&bytes));
                }
                Some(HostResponse::Written { key, ok })
            }
            HostRequest::EstimateStorage | HostRequest::KeepSample { .. } => {
                self.keep_samples(request)
            }
            HostRequest::Replace { from, to } => {
                let bytes = self.files.remove(&from);
                let ok = bytes.is_some();
                if let Some(bytes) = bytes {
                    self.files.insert(to.clone(), bytes);
                }
                Some(HostResponse::Replaced { to, ok })
            }
            HostRequest::Delete { key } => {
                let ok = !self.stuck.contains(&key);
                if ok {
                    self.files.remove(&key);
                }
                Some(HostResponse::Deleted { key, ok })
            }
            HostRequest::SaveFile { name, bytes } => {
                self.saved.push((name, bytes));
                None
            }
            HostRequest::AppendFile { bytes } => {
                self.appended.extend(bytes);
                None
            }
            HostRequest::FinishFile { name, header } => {
                let mut bytes = header;
                bytes.append(&mut self.appended);
                self.saved.push((name, bytes));
                None
            }
            HostRequest::DiscardFile => {
                self.appended.clear();
                None
            }
            HostRequest::RenderNext { run } => Some(HostResponse::RenderReady { run }),
            HostRequest::FetchKit { kit, files } => {
                let kits = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kits");
                let mut samples = Vec::new();
                for file in files {
                    let bytes = std::fs::read(kits.join(&file)).expect("a factory kit file");
                    match self.analyse(&file, &bytes) {
                        Ok(meta) => samples.push((file, meta)),
                        Err(problem) => return Some(HostResponse::SampleFailed { problem }),
                    }
                }
                Some(HostResponse::KitAnalysed { kit, samples })
            }
            HostRequest::PickSample => {
                let (name, bytes) = self.picked_sample.take()?;
                Some(match self.analyse(&name, &bytes) {
                    Ok(meta) => HostResponse::SampleAnalysed { meta },
                    Err(problem) => HostResponse::SampleFailed { problem },
                })
            }
            HostRequest::UploadSample { sample, key, frames, channels } => {
                self.uploads.push((sample, key, frames, channels));
                None
            }
            HostRequest::PickFile => {
                let (_, bytes) = self.saved.last()?;
                Some(HostResponse::FilePicked { bytes: bytes.clone() })
            }
        }
    }
}

pub struct Rig {
    pub editor: Editor,
    pub disk: Disk,
}

impl Rig {
    pub fn new() -> Self {
        Self::on(Disk::default())
    }

    pub fn on(disk: Disk) -> Self {
        Self::drawn_from(Entropy(0), disk)
    }

    pub fn drawn_from(entropy: Entropy, disk: Disk) -> Self {
        let mut rig = Self { editor: Editor::new(entropy), disk };
        rig.act(Action::Start);
        rig
    }

    pub fn with_house_stored() -> Self {
        let mut disk = Disk::default();
        let song = include_bytes!("../fixtures/house-loop.json");
        disk.files.insert("song-1.json".to_owned(), song.to_vec());
        Self::on(disk)
    }

    pub fn house() -> Self {
        let mut rig = Self::with_house_stored();
        rig.act(Action::EngineReady);
        rig.act(Action::OpenSong { song: SongId(1) });
        rig.act(Action::Play);
        rig
    }

    pub fn act(&mut self, action: Action) -> (Vec<Event>, Vec<Command>) {
        let output = self.editor.dispatch(action);
        let commands = command::decode(&output.engine_commands).collect();
        (self.disk.serve(&mut self.editor, output), commands)
    }

    pub fn events(&mut self, action: Action) -> Vec<Event> {
        self.act(action).0
    }

    pub fn commands(&mut self, action: Action) -> Vec<Command> {
        self.act(action).1
    }

    pub fn rejection(&mut self, action: Action) -> Option<Reason> {
        rejection(&self.events(action))
    }
}

pub fn rejection(events: &[Event]) -> Option<Reason> {
    events.iter().find_map(|event| match event {
        Event::Rejected(rejected) => Some(rejected.reason.clone()),
        _ => None,
    })
}

pub fn note_stamp_record(stamp: &NoteStamp) -> Vec<u8> {
    let mut payload = vec![stamp.track.0, stamp.row.0, stamp.pitch, stamp.velocity];
    payload.extend({ stamp.tick }.to_le_bytes());
    payload.extend({ stamp.row_start }.to_le_bytes());
    payload.extend({ stamp.pattern }.0.to_le_bytes());
    payload.push(stamp.playing);
    let mut record = Vec::new();
    record.extend(KIND_NOTE_STAMP.to_le_bytes());
    record.extend(u16::try_from(payload.len()).unwrap_or(0).to_le_bytes());
    record.extend(payload);
    record
}
