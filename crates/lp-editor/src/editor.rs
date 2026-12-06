use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lp_engine::command::{Command, SetTempo};
use lp_engine::reply::{self, NoteStamp, ParamStamp, RecordChunk, Reply};
use lp_model::{
    InstrumentId, LockMode, Note, ParamId, PatternId, Project, RowId, SampleMeta, TrackId,
    TrackKind, TrackRole, limits, to_json, validate, validate_change,
};

use crate::analysis::Derived;
use crate::archive;
use crate::bank::{self, Estimate};
use crate::chain;
use crate::chords;
use crate::content::{Content, Problem};
use crate::contract::{Contract, Effect, Policy, Reversal};
use crate::diff::{self, EngineState, Run, Snapshot};
use crate::edit::{self, Recorded, Selection};
use crate::export::{self, Export, Step};
use crate::history::{Change, Group, History};
use crate::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use crate::kits::{self, SampledKit, Sound};
use crate::midi::{self, Turning};
use crate::migrate;
use crate::motion::{self, Aim};
use crate::offers::{Offering, Writing};
use crate::place;
use crate::profile::{self, ProfileState};
use crate::protocol::{
    Action, Answer, Approval, ChordNotes, Event, ExportStatus, Fill, GestureId, InsertAt, Limit,
    OfferId, OfferPlace, ParamAddress, Preview, Profile, Reason, Rejected, RequestId,
    ResampleSource, RoomPlace, SampleBank, SampleProblem, SongId, Transport, TurnId, View,
};
use crate::record::{self, Grid, Placement};
use crate::samples;
use crate::songs::{self, PROFILE_KEY, Songs, Stored, Unloadable};
use crate::storage::{Progress, Storage, TEMP_SUFFIX};
use crate::taps::Taps;
use crate::view::{self, LockReach, OpenState, Reach, UiState};

const AUTOSAVE_INTERVAL_MS: u64 = 250;
const NAME_CHARS: usize = 80;
const FULL_QUANTISE: u8 = 100;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Output {
    pub events: Vec<Event>,
    pub engine_commands: Vec<u8>,
    pub host_requests: Vec<HostRequest>,
}

#[derive(Debug, Clone, Copy)]
struct KeysHome {
    track: Option<TrackId>,
    octave: i8,
}

#[derive(Debug, Clone, Copy, Default)]
struct PadsHome {
    track: Option<TrackId>,
    bank: u8,
}

#[derive(Debug)]
struct Open {
    song: SongId,
    doc: Arc<Project>,
    saved: Arc<Project>,
    saved_ms: Option<u64>,
    history: History,
    selection: Selection,
}

#[derive(Debug)]
enum Boot {
    Unstarted,
    Failed,
    Listing,
    Reading(BTreeSet<String>),
    Ready,
}

#[derive(Debug)]
struct Previewing {
    what: Preview,
    doc: Arc<Project>,
}

#[derive(Debug)]
struct Auditioning {
    action: Action,
    doc: Arc<Project>,
    pattern: PatternId,
    fills: bool,
    started_playing: bool,
    song_row: Option<u16>,
    kit_sounds: Option<Arc<[Sound]>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KitUse {
    NewTrack,
    Sounds { track: TrackId },
    Heard { track: TrackId },
}

#[derive(Debug)]
struct Fetching {
    kit: String,
    to: KitUse,
    turn: Option<TurnId>,
}

#[derive(Debug, Clone, Copy)]
struct Held {
    on: NoteStamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Moved {
    aim: Aim,
    param: ParamId,
    pattern: PatternId,
    row: RowId,
    step: u16,
}

#[derive(Debug, Clone, Copy)]
struct Turn {
    address: ParamAddress,
    value: f32,
    gesture: Option<GestureId>,
}

#[derive(Debug)]
struct Heard {
    written: Arc<Project>,
    sounding: Arc<Project>,
}

#[derive(Debug)]
struct Session {
    playing: bool,
    song_row: Option<u16>,
    audition: Option<Auditioning>,
    turning: Turning,
    armed: bool,
    moved: Vec<Moved>,
    turned: Vec<Turn>,
    recorded: Vec<(Option<GestureId>, Moved)>,
    heard: Option<Heard>,
    fill: Fill,
    quantise: u8,
    latency_frames: u32,
    run_serial: u32,
    scale_lock: bool,
    octave: i8,
    keys_for: Option<KeysHome>,
    pads_for: PadsHome,
    taps: Taps,
    tap_run: u32,
    preview: Option<Previewing>,
    held: Vec<Held>,
    take: u32,
    importing: Option<InstrumentId>,
    fetching: Option<Fetching>,
    resampling: Option<Resampling>,
    resampled: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gathered {
    Archive,
    Audio,
}

#[derive(Debug)]
struct Gathering {
    what: Gathered,
    song: SongId,
    project: Arc<Project>,
    wanted: BTreeSet<String>,
    got: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug)]
enum Intent {
    Import { instrument: InstrumentId, meta: SampleMeta },
    Kit { kit: String, metas: Vec<SampleMeta>, turn: Option<TurnId> },
    KitSounds { track: TrackId, sounds: Vec<Sound>, turn: Option<TurnId> },
    Resampled { meta: SampleMeta },
    Song { song: SongId, project: Arc<Project> },
}

impl Intent {
    const fn belongs_to_the_open_song(&self) -> bool {
        !matches!(self, Self::Song { .. })
    }

    fn metas(&self) -> Box<dyn Iterator<Item = &SampleMeta> + '_> {
        match self {
            Self::Import { meta, .. } | Self::Resampled { meta } => Box::new(std::iter::once(meta)),
            Self::Kit { metas, .. } => Box::new(metas.iter()),
            Self::KitSounds { sounds, .. } => {
                Box::new(sounds.iter().filter_map(|sound| sound.recording.as_ref()))
            }
            Self::Song { project, .. } => Box::new(project.samples.iter().map(|(_, meta)| meta)),
        }
    }
}

#[derive(Debug)]
struct Keeping {
    intent: Intent,
    waiting: BTreeSet<String>,
    fetched_if_the_host_lost_it: Option<Fetching>,
    host_lost_it: bool,
}

#[derive(Debug)]
struct Resampling {
    source: ResampleSource,
    stopping: bool,
    pcm: Vec<f32>,
}

#[derive(Debug)]
pub struct Editor {
    entropy: Entropy,
    opened: u32,
    content: Content,
    boot: Boot,
    songs: Songs,
    storage: Storage,
    now_ms: u64,
    profile: ProfileState,
    session: Session,
    open: Option<Open>,
    engine_ready: bool,
    sent: Snapshot,
    derived: Option<Derived>,
    offering: Offering,
    fast: Option<(Action, Command)>,
    requests: Vec<HostRequest>,
    extra_events: Vec<Event>,
    export: Option<Export>,
    export_run: u32,
    gathering: Option<Gathering>,
    turn: Option<TurnId>,
    approval: Approval,
    asked_beside: Option<SongId>,
    asked: u32,
    blobs: BTreeSet<String>,
    keeping: Option<Keeping>,
    estimate: Option<Estimate>,
    bank_dirty: bool,
    bank_seen: Option<Vec<String>>,
    sent_bank: Option<SampleBank>,
    part_to_hear: Option<PartToHear>,
}

#[derive(Debug)]
struct PartToHear {
    written: Arc<Project>,
    heard: Arc<Project>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entropy(pub u64);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Origin {
    gesture_id: Option<GestureId>,
    turn: Option<TurnId>,
}

impl Origin {
    fn of(action: &Action) -> Self {
        Self { gesture_id: action.gesture(), turn: action.turn() }
    }

    fn in_json(json: &str) -> Self {
        #[derive(serde::Deserialize)]
        struct Gesture {
            gesture_id: GestureId,
        }
        #[derive(serde::Deserialize)]
        struct Wrapped {
            turn: TurnId,
            action: serde_json::Value,
        }
        let gesture = |Gesture { gesture_id }| gesture_id;
        match serde_json::from_str(json) {
            Ok(Wrapped { turn, action }) => Self {
                gesture_id: serde_json::from_value(action).ok().map(gesture),
                turn: Some(turn),
            },
            Err(_) => Self { gesture_id: serde_json::from_str(json).ok().map(gesture), turn: None },
        }
    }
}

fn gesture_command(action: &Action, project: &Project, focus: Option<TrackId>) -> Option<Command> {
    match action {
        Action::MidiController { controller, value, at_ms } if at_ms.is_finite() => {
            let turned = midi::turned(project, focus, *controller, *value).ok()??;
            gesture_command(&turned.action(), project, focus)
        }
        Action::SetTempo { cbpm, .. } => {
            edit::check_tempo(*cbpm).ok()?;
            Some(Command::SetTempo(SetTempo { cbpm: *cbpm }))
        }
        Action::SetInsertWet { chain, slot, wet, .. } => {
            let bypass = chain::check_wet(project, *chain, *slot, *wet).ok()?;
            Some(diff::wet_command(*chain, *slot, bypass, *wet))
        }
        Action::SetParam { address, value, .. } => {
            edit::check_param(project, *address, *value).ok()?;
            Some(diff::param_command(*address, *value))
        }
        _ => None,
    }
}

fn row_tick(on: NoteStamp, tick: u64) -> Option<i64> {
    i64::try_from(tick).ok()?.checked_sub(i64::try_from(on.row_start).ok()?)
}

fn first_track(project: &Project) -> Option<TrackId> {
    project
        .tracks
        .iter()
        .position(|track| track.kind != TrackKind::Empty)
        .and_then(TrackId::from_index)
}

fn file_name(project: &Project, extension: &str) -> String {
    let safe: String = project
        .meta
        .name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '-' })
        .collect();
    format!("{safe}.{extension}")
}

fn fresh_seed(entropy: Entropy, song: SongId, draw: u32) -> u32 {
    let mut mixed = entropy.0 ^ (u64::from(song.0) << 32 | u64::from(draw));
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    u32::try_from((mixed ^ (mixed >> 31)) >> 32).unwrap_or(song.0)
}

fn first_pattern(project: &Project) -> PatternId {
    project.song.first().map_or(PatternId(0), |row| row.pattern)
}

impl Selection {
    fn first(project: &Project) -> Self {
        Self {
            pattern: first_pattern(project),
            focus: first_track(project),
            row: None,
            insert: None,
        }
    }

    fn keep_within(&mut self, project: &Project) {
        if project.pattern(self.pattern).is_none() {
            self.pattern = first_pattern(project);
        }
        self.row = self.row.filter(|row| usize::from(*row) < project.song.len());
        let focused = self.focus.and_then(|track| project.track(track));
        if focused.is_none_or(|track| track.kind == TrackKind::Empty) {
            self.focus = first_track(project);
        }
        self.insert = self.insert.filter(|at| chain::find(project, *at).is_ok());
    }
}

impl Session {
    fn recording(&self) -> bool {
        self.playing && self.armed
    }

    fn follow_recording(&mut self, was_recording: bool) {
        match (was_recording, self.recording()) {
            (true, false) => {
                self.held.clear();
                self.turned.clear();
            }
            (false, true) => {
                self.take = self.take.wrapping_add(1);
                self.moved.clear();
                self.recorded.clear();
            }
            (true, true) | (false, false) => {}
        }
    }
}

impl Editor {
    #[must_use]
    pub fn new(entropy: Entropy) -> Self {
        Self {
            entropy,
            opened: 0,
            content: Content::load(),
            boot: Boot::Unstarted,
            songs: Songs::default(),
            storage: Storage::default(),
            now_ms: 0,
            profile: ProfileState::Unread,
            session: Session {
                playing: false,
                song_row: None,
                audition: None,
                turning: Turning::default(),
                armed: false,
                moved: Vec::new(),
                turned: Vec::new(),
                recorded: Vec::new(),
                heard: None,
                fill: Fill::Released,
                quantise: FULL_QUANTISE,
                latency_frames: 0,
                run_serial: 0,
                scale_lock: true,
                octave: 0,
                keys_for: None,
                pads_for: PadsHome::default(),
                taps: Taps::default(),
                tap_run: 0,
                preview: None,
                held: Vec::new(),
                take: 0,
                importing: None,
                fetching: None,
                resampling: None,
                resampled: 0,
            },
            open: None,
            engine_ready: false,
            sent: Snapshot::default(),
            derived: None,
            offering: Offering::default(),
            fast: None,
            requests: Vec::new(),
            extra_events: Vec::new(),
            export: None,
            export_run: 0,
            gathering: None,
            turn: None,
            approval: Approval::Idle,
            asked_beside: None,
            asked: 0,
            blobs: BTreeSet::new(),
            keeping: None,
            estimate: None,
            bank_dirty: true,
            bank_seen: None,
            sent_bank: None,
            part_to_hear: None,
        }
    }

    #[must_use]
    pub fn project(&self) -> Option<&Arc<Project>> {
        self.open.as_ref().map(|open| &open.doc)
    }

    #[must_use]
    pub fn state(&self) -> Vec<Event> {
        let mut events = view::events(&self.content, &UiState::default(), &self.sent.ui);
        events.push(Event::Catalog(Box::new(self.content.catalog())));
        if let Some(bank) = &self.sent_bank {
            events.push(Event::SampleBank(bank.clone()));
        }
        events
    }

    #[must_use]
    pub fn song(&self) -> Option<SongId> {
        self.open.as_ref().map(|open| open.song)
    }

    #[must_use]
    pub fn history_depth(&self) -> Option<(usize, usize)> {
        self.open.as_ref().map(|open| open.history.depth())
    }

    #[must_use]
    pub fn contract(&self, action: &Action) -> Contract {
        let stated = action.kind().contract();
        match action {
            Action::ByAgent { action, .. } => {
                Contract { reach: stated.reach, ..self.contract(action) }
            }
            Action::RenameSong { song, .. } if self.is_open(*song) => {
                Contract { effect: Effect::Song, reversal: Reversal::Undo, ..stated }
            }
            _ => stated,
        }
    }

    pub fn fast_path(&mut self, action: &Action) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.fast = None;
        let heard_as_it_is = self.engine_ready && self.session.audition.is_none();
        if let (true, Some(open)) = (heard_as_it_is, &self.open)
            && !open.history.is_cancelled(action.gesture())
            && let Some(command) = gesture_command(action, &open.doc, open.selection.focus)
        {
            command.encode(&mut bytes);
            self.fast = Some((action.clone(), command));
        }
        bytes
    }

    pub fn dispatch(&mut self, action: Action) -> Output {
        let origin = Origin::of(&action);
        let already_sent =
            self.fast.take().and_then(|(fast, command)| (fast == action).then_some(command));
        let was_recording = self.session.recording();
        if let Err(reason) = self.perform(action) {
            self.refuse(reason, origin);
        }
        self.session.follow_recording(was_recording);
        self.flush(already_sent)
    }

    pub fn dispatch_json(&mut self, json: &str) -> Output {
        if let Ok(action) = serde_json::from_str(json) {
            return self.dispatch(action);
        }
        self.fast = None;
        self.refuse(Reason::Unreadable, Origin::in_json(json));
        self.flush(None)
    }

    pub fn fast_path_json(&mut self, json: &str) -> Vec<u8> {
        serde_json::from_str(json).map_or_else(|_| Vec::new(), |action| self.fast_path(&action))
    }

    pub fn host_response(&mut self, response: HostResponse) -> Output {
        match response {
            HostResponse::Listed { outcome: ListOutcome::Keys(keys) } => self.listed(keys),
            HostResponse::Listed { outcome: ListOutcome::Failed } => self.list_failed(),
            HostResponse::Read { key, outcome } if key.starts_with(samples::BLOB_PREFIX) => {
                self.blob_read(&key, outcome);
            }
            HostResponse::Read { key, outcome } => self.read(&key, outcome),
            HostResponse::Written { key, ok } if key.starts_with(samples::BLOB_PREFIX) => {
                self.blob_written(&key, ok);
            }
            HostResponse::Written { key, ok } => {
                let progress = self.storage.written(&key, ok, &mut self.requests);
                self.report(progress);
            }
            HostResponse::Replaced { to, ok } => {
                let progress = self.storage.replaced(&to, ok, &mut self.requests);
                self.report(progress);
            }
            HostResponse::RenderReady { run } => self.render_next(run),
            HostResponse::FilePicked { bytes } => {
                if let Err(reason) = self.import(&bytes) {
                    self.reject(reason, None);
                }
            }
            HostResponse::KitAnalysed { kit, samples } => {
                if let Err(reason) = self.kit_analysed(&kit, &samples) {
                    self.reject(reason, None);
                }
            }
            HostResponse::SampleAnalysed { meta } => {
                if let Err(reason) = self.import_sample(meta) {
                    self.reject(reason, None);
                }
            }
            HostResponse::StorageEstimated { usage, quota } => {
                self.estimate = Some(Estimate { usage, quota });
                self.bank_dirty = true;
            }
            HostResponse::Deleted { key, ok } if key.starts_with(samples::BLOB_PREFIX) => {
                if ok {
                    self.blobs.remove(&key);
                    self.bank_dirty = true;
                }
            }
            HostResponse::Deleted { key, ok } => self.deleted(&key, ok),
            HostResponse::SampleFailed { problem } => {
                self.session.importing = None;
                self.session.fetching = None;
                self.reject(Reason::SampleRefused { problem }, None);
            }
        }
        self.flush(None)
    }

    pub fn engine_reply(&mut self, records: &[u8]) -> Output {
        let was_recording = self.session.recording();
        for reply in reply::decode(records) {
            match reply {
                Reply::NoteStamp(stamp) => self.note_stamp(stamp),
                Reply::SongEnded(ended) => self.song_ended(ended.run),
                Reply::ParamStamp(stamp) => self.param_stamp(stamp),
                Reply::RecordChunk(chunk) => self.recorded(&chunk),
                Reply::RecordStopped(_) => self.resampled(),
                Reply::SampleRefused(refused) => {
                    let doc = self.open.as_ref().map(|open| open.doc.as_ref());
                    let reason = samples::refused(refused.because(), doc, refused.sample);
                    self.reject(reason, None);
                }
                Reply::Telemetry(_) | Reply::Scope(_) | Reply::Lost(_) => {}
            }
        }
        self.session.follow_recording(was_recording);
        self.flush(None)
    }

    fn reject(&mut self, reason: Reason, gesture_id: Option<GestureId>) {
        self.refuse(reason, Origin { gesture_id, turn: None });
    }

    fn refuse(&mut self, reason: Reason, Origin { gesture_id, turn }: Origin) {
        self.extra_events.push(Event::Rejected(Rejected { reason, gesture_id, turn }));
    }

    fn by_agent(&mut self, turn: TurnId, action: Action) -> Result<(), Reason> {
        match self.contract(&action).for_agent() {
            Policy::Refuse => Err(Reason::AgentMayNot),
            Policy::Ask => self.ask(turn, action),
            Policy::Apply => {
                self.turn = Some(turn);
                let done = self.perform(action);
                self.turn = None;
                done
            }
        }
    }

    fn ask(&mut self, turn: TurnId, action: Action) -> Result<(), Reason> {
        if matches!(self.approval, Approval::Pending { .. }) {
            return Err(Reason::ApprovalPending);
        }
        let subject = self.asked_about(&action)?;
        self.asked = self.asked.wrapping_add(1);
        self.asked_beside = self.song();
        self.approval = Approval::Pending {
            request: RequestId(self.asked),
            turn,
            description: action.kind().description().to_owned(),
            action: Box::new(action),
            subject,
        };
        Ok(())
    }

    fn asked_about(&self, action: &Action) -> Result<Option<String>, Reason> {
        let song = match action {
            Action::DeleteSong { song } => {
                self.deletable(*song)?;
                *song
            }
            Action::ExportSong { song } => {
                self.current(*song)?;
                *song
            }
            Action::ExportAudio { song } => {
                self.exportable(*song)?;
                *song
            }
            _ => return Ok(None),
        };
        Ok(self.current(song).ok().map(|project| project.meta.name.clone()))
    }

    fn answer(&mut self, answered: RequestId, answer: Answer) -> Result<(), Reason> {
        let Approval::Pending { request, turn, action, .. } = &self.approval else {
            return Err(Reason::UnknownRequest);
        };
        if *request != answered {
            return Err(Reason::UnknownRequest);
        }
        let (request, turn, action) = (*request, *turn, Action::clone(action));
        self.approval = Approval::Answered { request, turn, answer };
        if answer == Answer::Approved {
            let origin = Origin { gesture_id: action.gesture(), turn: Some(turn) };
            if let Err(reason) = self.perform(action) {
                self.refuse(reason, origin);
            }
        }
        Ok(())
    }

    fn drop_request(&mut self) {
        if let Approval::Pending { request, turn, .. } = self.approval {
            self.approval = Approval::Answered { request, turn, answer: Answer::Dropped };
        }
    }

    fn drop_request_left_behind(&mut self) {
        if self.song() != self.asked_beside {
            self.drop_request();
        }
    }

    fn point(&mut self, view: View) -> Result<(), Reason> {
        let open = self.open.as_ref();
        let pattern = open.map_or(PatternId(0), |open| open.selection.pattern);
        let implied = place::implied(open.map(|open| open.doc.as_ref()), pattern, &view)?;
        if let Some(row) = implied.song_row {
            self.select_song_row(Some(row))?;
        }
        if let Some(open) = &mut self.open {
            if let Some(track) = implied.focus {
                open.selection.focus = Some(track);
            }
            if let Some(insert) = implied.insert {
                open.selection.insert = Some(insert);
            }
        }
        self.extra_events.push(Event::Show { view });
        Ok(())
    }

    fn report(&mut self, progress: Progress) {
        if progress == Progress::FirstFailure {
            self.reject(Reason::StorageFailed, None);
        }
    }

    fn flush(&mut self, already_sent: Option<Command>) -> Output {
        self.hear_the_turned_knobs();
        self.drop_request_left_behind();
        self.autosave();
        self.derive();
        self.prepare_the_part_to_hear();
        self.settle_octave();
        let next = self.snapshot();
        if let Some(doc) = &next.engine.doc {
            for (sample, meta) in diff::uploads(self.sent.engine.doc.as_deref(), doc) {
                self.requests.push(HostRequest::UploadSample {
                    sample: sample.0,
                    key: samples::blob_key(&meta.hash),
                    frames: meta.frames,
                    channels: meta.channels,
                });
            }
        }
        let mut diff = diff::diff(&self.content, &self.sent, &next);
        self.sent = next;
        diff.events.append(&mut self.extra_events);
        if let Some(bank) = self.sample_bank() {
            diff.events.push(Event::SampleBank(bank));
        }
        let mut engine_commands = Vec::new();
        for command in diff.commands {
            if already_sent != Some(command) {
                command.encode(&mut engine_commands);
            }
        }
        Output {
            events: diff.events,
            engine_commands,
            host_requests: std::mem::take(&mut self.requests),
        }
    }

    fn derive(&mut self) {
        self.derived = self.open.as_ref().and_then(|open| {
            let before = self.derived.as_ref();
            Derived::of(&self.content, &open.doc, open.selection.pattern, before)
        });
        if let Some(open) = &self.open {
            self.offering.refresh(&self.content, &open.doc, open.selection.pattern);
        }
    }

    fn offered(&self, action: &Action) -> Result<Option<Writing>, Reason> {
        let Action::TakeOffer { place, offer } = *action else { return Ok(None) };
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        self.offering.writing(open.selection.pattern, place, offer).map(Some)
    }

    fn more_offers(&mut self, place: OfferPlace) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        self.offering.more(&self.content, &open.doc, open.selection.pattern, place)
    }

    fn take_offer(&mut self, place: OfferPlace, offer: OfferId) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        let writing = self.offering.writing(open.selection.pattern, place, offer)?;
        let mut project = Project::clone(&open.doc);
        writing.apply(&mut project)?;
        let change = Change::Offer(writing);
        let pattern = open.selection.pattern;
        self.commit(project, self.turn.map(Group::Turn), &change)?;
        self.offering.taken(pattern, place, offer);
        Ok(())
    }

    fn write_offer_notes(&mut self, track: TrackId, offer: OfferId) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        let pattern = open.selection.pattern;
        let writing = self.offering.writing(pattern, OfferPlace::Chords, offer)?;
        let mut project = Project::clone(&open.doc);
        writing.apply(&mut project)?;
        let steps = writing.chord_steps().ok_or(Reason::UnknownOffer)?;
        chords::write_notes(&self.content, &mut project, pattern, track, Some(&steps))?;
        let change = Change::OfferNotes(writing, track);
        self.commit(project, self.turn.map(Group::Turn), &change)?;
        self.offering.taken(pattern, OfferPlace::Chords, offer);
        Ok(())
    }

    fn snapshot(&self) -> Snapshot {
        let started = !matches!(self.boot, Boot::Unstarted);
        let ui = if started { self.ui_state() } else { UiState::default() };
        let engine = if self.engine_ready { self.engine_state() } else { EngineState::default() };
        Snapshot { ui, engine }
    }

    fn ui_state(&self) -> UiState {
        let ready = matches!(self.boot, Boot::Ready);
        let open = self.open.as_ref().map(|open| OpenState {
            song: open.song,
            doc: Arc::clone(&open.doc),
            pattern: open.selection.pattern,
            scale_lock: self.session.scale_lock,
            can_undo: open.history.can_undo(),
            can_redo: open.history.can_redo(),
            derived: self.derived.clone(),
            offers: self.offering.view(),
            row: open.selection.row,
            resampling: self.session.resampling.as_ref().map(|resampling| resampling.source),
            lock_reach: LockReach::of(
                &open.doc,
                self.sent.ui.open.as_ref().map(|sent| &sent.lock_reach),
            ),
        });
        let reach = Reach {
            focus: self.open.as_ref().and_then(|open| open.selection.focus),
            scale_lock: self.session.scale_lock,
            octave: self.session.octave,
            bank: self.session.pads_for.bank,
        };
        UiState {
            play: Some(view::play_surface(open.as_ref(), reach)),
            export: self.export.as_ref().map_or(ExportStatus::Idle, Export::status),
            approval: self.approval.clone(),
            profile: self.profile.shown().cloned(),
            songs: ready.then(|| self.songs.entries()),
            open,
            transport: Some(Transport {
                playing: self.session.playing,
                song: self.session.song_row.is_some(),
                audition: self
                    .session
                    .audition
                    .as_ref()
                    .map(|audition| Box::new(audition.action.clone())),
                armed: self.session.armed,
                quantise: self.session.quantise,
                focus: reach.focus,
                preview: self.session.preview.as_ref().map(|preview| preview.what.clone()),
                fill: self.session.fill,
            }),
        }
    }

    fn written_for_the_engine(&self) -> Option<(&Arc<Project>, PatternId)> {
        let open = self.open.as_ref()?;
        Some(match (&self.session.audition, &self.session.heard) {
            (Some(heard), _) => (&heard.doc, heard.pattern),
            (None, Some(heard)) => (&heard.sounding, open.selection.pattern),
            (None, None) => (&open.doc, open.selection.pattern),
        })
    }

    fn prepare_the_part_to_hear(&mut self) {
        let Some((written, _)) = self.written_for_the_engine() else {
            self.part_to_hear = None;
            return;
        };
        if self.part_to_hear.as_ref().is_some_and(|part| Arc::ptr_eq(&part.written, written)) {
            return;
        }
        let heard = chords::with_a_sound_to_hear(&self.content, written)
            .map_or_else(|| Arc::clone(written), Arc::new);
        self.part_to_hear = Some(PartToHear { written: Arc::clone(written), heard });
    }

    fn heard(&self, written: &Arc<Project>) -> Arc<Project> {
        match &self.part_to_hear {
            Some(part) if Arc::ptr_eq(&part.written, written) => Arc::clone(&part.heard),
            _ => Arc::clone(written),
        }
    }

    fn engine_state(&self) -> EngineState {
        let serial = self.session.run_serial;
        let metered = self.open.as_ref().and_then(|open| open.selection.insert);
        let (doc, run, focus) = match (&self.open, &self.session.preview) {
            (Some(open), _) => {
                let (doc, pattern) =
                    self.written_for_the_engine().unwrap_or((&open.doc, open.selection.pattern));
                let run = Run { pattern, serial, song_row: self.session.song_row };
                let doc = Some(self.heard(doc));
                (doc, self.session.playing.then_some(run), open.selection.focus)
            }
            (None, Some(preview)) => {
                let pattern = first_pattern(&preview.doc);
                let run = Run { pattern, serial, song_row: None };
                (Some(Arc::clone(&preview.doc)), Some(run), None)
            }
            (None, None) => (self.sent.engine.doc.clone(), None, None),
        };
        let recording = self
            .session
            .resampling
            .as_ref()
            .filter(|resampling| !resampling.stopping)
            .map(|resampling| resampling.source);
        EngineState {
            doc,
            run,
            recording,
            armed: self.session.armed,
            fill: self.session.fill == Fill::Held
                || self.session.audition.as_ref().is_some_and(|audition| audition.fills),
            focus,
            metered,
        }
    }

    fn focus_insert(&mut self, insert: Option<InsertAt>) -> Result<(), Reason> {
        let open = self.require_open()?;
        if let Some(at) = insert {
            chain::find(&open.doc, at)?;
        }
        open.selection.insert = insert;
        Ok(())
    }

    fn perform(&mut self, action: Action) -> Result<(), Reason> {
        match action {
            Action::Start => self.start(),
            Action::EngineReady => {
                self.engine_ready = true;
                self.sent.engine = EngineState::default();
            }
            Action::Tick { now_ms } => self.tick(now_ms),
            Action::Save => return self.save_open(),
            Action::NewSong => self.new_song()?,
            Action::OpenSong { song } => self.open_song(song)?,
            Action::CloseSong => self.close_song()?,
            Action::DeleteSong { song } => self.delete_song(song)?,
            Action::RenameSong { song, name } => self.rename_song(song, &name)?,
            Action::PreviewSong { song } => {
                let doc = Arc::clone(self.songs.project(song)?);
                self.preview(Preview::Song { song }, doc)?;
            }
            Action::StopPreview => self.session.preview = None,
            Action::ExportSong { song } => self.export(song)?,
            Action::ExportAudio { song } => self.export_audio(song)?,
            Action::CancelExport => self.cancel_export()?,
            Action::ImportSong => self.pick_song()?,
            Action::Play => self.play()?,
            Action::PlaySong { row } => self.play_song(row)?,
            Action::SelectSongRow { row } => self.select_song_row(row)?,
            Action::Stop => {
                self.require_open()?;
                self.forget_the_kit_to_hear();
                self.session.audition = None;
                self.stop();
            }
            Action::Audition { action } => self.audition(*action)?,
            Action::StopAudition => {
                self.end_audition();
            }
            Action::MidiController { controller, value, at_ms } => {
                self.controller(controller, value, at_ms)?;
            }
            Action::SetRecordArm { armed } => {
                self.require_open()?;
                if armed {
                    self.end_audition();
                }
                self.session.armed = armed;
            }
            Action::SetFill { held } => {
                self.require_open()?;
                self.session.fill = if held { Fill::Held } else { Fill::Released };
            }
            Action::SetQuantise { amount } => {
                if amount > FULL_QUANTISE {
                    return Err(Reason::OutOfRange);
                }
                self.session.quantise = amount;
            }
            Action::SetOutputLatency { frames } => self.session.latency_frames = frames,
            Action::SelectPattern { pattern } => self.select_pattern(pattern)?,
            Action::FocusTrack { track } => {
                let open = self.require_open()?;
                let used = open.doc.track(track).is_some_and(|t| t.kind != TrackKind::Empty);
                if !used {
                    return Err(Reason::UnknownTrack);
                }
                open.selection.focus = Some(track);
            }
            Action::FocusInsert { insert } => self.focus_insert(insert)?,
            Action::SetScaleLock { on } => self.session.scale_lock = on,
            Action::ShiftOctave { by } => {
                self.session.octave = view::shifted_octave(self.session.octave, by);
            }
            Action::ShiftPadBank { by } => {
                let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
                let banks = view::pad_banks(&open.doc, open.selection.focus);
                let bank = self.session.pads_for.bank;
                self.session.pads_for.bank = view::shifted_bank(bank, by, banks);
            }
            Action::TapTempo { at_ms } => self.tap_tempo(at_ms)?,
            Action::SetTheme { theme } => self.set_profile(Profile { theme })?,
            Action::CancelGesture { gesture_id } => self.cancel_gesture(gesture_id)?,
            Action::Undo => self.undo()?,
            Action::Redo => self.redo()?,
            Action::ByAgent { turn, action } => self.by_agent(turn, *action)?,
            Action::Approve { request } => self.answer(request, Answer::Approved)?,
            Action::Decline { request } => self.answer(request, Answer::Declined)?,
            Action::AgentGone => self.drop_request(),
            Action::Show { view } => self.point(view)?,
            Action::MoreOffers { place } => self.more_offers(place)?,
            Action::TakeOffer { place, offer } => self.take_offer(place, offer)?,
            Action::WriteChordNotes { track, chords: ChordNotes::Offer { offer } } => {
                self.write_offer_notes(track, offer)?;
            }
            Action::ImportSample { .. }
            | Action::AddKit { .. }
            | Action::UseKit { .. }
            | Action::StartResampling { .. }
            | Action::StopResampling => self.sampling(&action)?,
            Action::ForgetSample { ref hash } => self.forget_sample(hash)?,
            edit => self.edit(&edit)?,
        }
        Ok(())
    }

    fn play(&mut self) -> Result<(), Reason> {
        self.require_open()?;
        if !self.session.playing || self.session.song_row.is_some() {
            self.begin_run();
        }
        if let Some(audition) = &mut self.session.audition {
            audition.started_playing = false;
            audition.song_row = None;
        }
        Ok(())
    }

    fn settle_octave(&mut self) {
        let Some(open) = &self.open else {
            self.session.keys_for = None;
            return;
        };
        let focus = open.selection.focus;
        let banks = view::pad_banks(&open.doc, focus);
        let pads = &mut self.session.pads_for;
        pads.bank = if pads.track == focus { pads.bank.min(banks.saturating_sub(1)) } else { 0 };
        pads.track = focus;
        let home = view::home_octave(&self.content, &open.doc, open.selection.pattern, focus);
        let unmoved = match self.session.keys_for {
            Some(KeysHome { track, octave }) => track != focus || self.session.octave == octave,
            None => true,
        };
        if unmoved {
            self.session.octave = home;
            self.session.keys_for = Some(KeysHome { track: focus, octave: home });
        }
    }

    fn require_open(&mut self) -> Result<&mut Open, Reason> {
        self.open.as_mut().ok_or(Reason::NoSongOpen)
    }

    fn require_ready(&self) -> Result<(), Reason> {
        match self.boot {
            Boot::Ready => Ok(()),
            Boot::Unstarted | Boot::Failed | Boot::Listing | Boot::Reading(_) => {
                Err(Reason::NotReady)
            }
        }
    }

    fn stop(&mut self) {
        self.session.playing = false;
        self.session.song_row = None;
    }

    fn select_song_row(&mut self, row: Option<u16>) -> Result<(), Reason> {
        let open = self.require_open()?;
        if let Some(row) = row {
            let found = open.doc.song.get(usize::from(row)).ok_or(Reason::UnknownSongRow)?;
            let changes = open.selection.pattern != found.pattern;
            open.selection.pattern = found.pattern;
            if changes {
                self.session.audition = None;
            }
        }
        self.require_open()?.selection.row = row;
        Ok(())
    }

    fn play_song(&mut self, row: u16) -> Result<(), Reason> {
        let open = self.require_open()?;
        if usize::from(row) >= open.doc.song.len() {
            return Err(Reason::UnknownSongRow);
        }
        self.session.audition = None;
        self.begin_run();
        self.session.song_row = Some(row);
        Ok(())
    }

    fn song_ended(&mut self, run: u32) {
        if self.session.song_row.is_some() && self.session.run_serial == run {
            self.stop();
        }
    }

    fn audition(&mut self, action: Action) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        if !action.is_suggestion() {
            return Err(Reason::CannotAudition);
        }
        if let Action::UseKit { track, ref kit } = action {
            return self.kit_for(KitUse::Heard { track }, kit);
        }
        let mut project = Project::clone(&open.doc);
        let mut selection = open.selection;
        let offered = self.offered(&action)?;
        match &offered {
            Some(writing) => writing.apply(&mut project)?,
            None => edit::apply(&self.content, &mut project, &mut selection, &action)?,
        }
        let chords_on_trial =
            matches!(
                action,
                Action::PutChord { .. }
                    | Action::ToggleChordTone { .. }
                    | Action::SetChordBass { .. }
                    | Action::SetChordQuality { .. }
            ) || offered.as_ref().is_some_and(|writing| writing.chord_steps().is_some());
        if chords_on_trial {
            chords::ensure_heard(&self.content, &mut project)?;
        }
        let fills = offered.as_ref().is_some_and(Writing::plays_in_fills);
        self.hear(action, project, selection.pattern, fills)
    }

    fn hear(
        &mut self,
        action: Action,
        project: Project,
        pattern: PatternId,
        fills: bool,
    ) -> Result<(), Reason> {
        validate(&project).map_err(|_| Reason::InvalidDocument)?;
        let already = self.session.audition.take();
        let (started_playing, song_row) = match already {
            Some(already) => (already.started_playing, already.song_row),
            None => (!self.session.playing, self.session.song_row),
        };
        if !self.session.playing || self.session.song_row.is_some() {
            self.begin_run();
        }
        self.session.armed = false;
        self.session.audition = Some(Auditioning {
            action,
            doc: Arc::new(project),
            pattern,
            fills,
            started_playing,
            song_row,
            kit_sounds: None,
        });
        Ok(())
    }

    fn forget_the_kit_to_hear(&mut self) {
        let _ =
            self.session.fetching.take_if(|fetching| matches!(fetching.to, KitUse::Heard { .. }));
    }

    fn end_audition(&mut self) {
        self.forget_the_kit_to_hear();
        let started = self.session.audition.as_ref().is_some_and(|heard| heard.started_playing);
        self.leave_audition();
        if started {
            self.stop();
        }
    }

    fn leave_audition(&mut self) {
        let Some(ended) = self.session.audition.take() else { return };
        let rows = self.open.as_ref().map_or(0, |open| open.doc.song.len());
        if let Some(row) = ended.song_row.filter(|row| usize::from(*row) < rows) {
            self.begin_run();
            self.session.song_row = Some(row);
        }
    }

    fn controller(&mut self, controller: u8, value: u8, at_ms: f64) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        if !at_ms.is_finite() {
            return Err(Reason::OutOfRange);
        }
        let turned = midi::turned(&open.doc, open.selection.focus, controller, value)?;
        let Some(turned) = turned else { return Ok(()) };
        if self.is_recorded_as_motion(turned.address) {
            let turn = Turn { address: turned.address, value: turned.value, gesture: None };
            return self.turn_for_the_take(turn);
        }
        let run = self.session.turning.run(turned.address, at_ms);
        self.edit_in(&turned.action(), Some(Group::Controller(run)))
    }

    fn begin_run(&mut self) {
        self.session.playing = true;
        self.session.song_row = None;
        self.session.run_serial = self.session.run_serial.wrapping_add(1);
    }

    fn start(&mut self) {
        self.sent.ui = UiState::default();
        self.bank_dirty = true;
        self.sent_bank = None;
        self.extra_events.push(Event::Catalog(Box::new(self.content.catalog())));
        if matches!(self.boot, Boot::Unstarted | Boot::Failed) {
            self.boot = Boot::Listing;
            self.requests.push(HostRequest::List);
        }
    }

    fn listed(&mut self, keys: Vec<String>) {
        if !matches!(self.boot, Boot::Listing) {
            return;
        }
        let mut reading = BTreeSet::new();
        for key in keys {
            let target = key.strip_suffix(TEMP_SUFFIX);
            let is_ours = |key: &str| key == PROFILE_KEY || songs::song_of(key).is_some();
            if target.is_some_and(is_ours) {
                self.requests.push(HostRequest::Delete { key });
            } else if key.starts_with(samples::BLOB_PREFIX) {
                self.blobs.insert(key);
            } else if is_ours(&key) {
                if let Some(song) = songs::song_of(&key) {
                    self.songs.reserve(song);
                }
                self.requests.push(HostRequest::Read { key: key.clone() });
                reading.insert(key);
            }
        }
        if !reading.contains(PROFILE_KEY) {
            self.profile = ProfileState::Stored(Profile::default());
        }
        self.boot = if reading.is_empty() { Boot::Ready } else { Boot::Reading(reading) };
        self.requests.push(HostRequest::EstimateStorage);
        self.collect_blobs();
    }

    fn list_failed(&mut self) {
        if matches!(self.boot, Boot::Listing) {
            self.boot = Boot::Failed;
            self.reject(Reason::StorageUnavailable, None);
        }
    }

    fn read(&mut self, key: &str, outcome: ReadOutcome) {
        let Boot::Reading(reading) = &mut self.boot else { return };
        if !reading.remove(key) {
            return;
        }
        if reading.is_empty() {
            self.boot = Boot::Ready;
        }
        match songs::song_of(key) {
            None => self.profile = ProfileState::read(outcome),
            Some(song) => {
                if let Some(stored) = Stored::read(outcome) {
                    if let Some(reason) = stored.unreadable(song) {
                        self.reject(reason, None);
                    }
                    self.songs.put(song, stored);
                }
            }
        }
        self.collect_blobs();
    }

    fn deleted(&mut self, key: &str, ok: bool) {
        let song = songs::song_of(key);
        if let Some(song) = song {
            self.songs.finish_removal(song, ok);
            self.bank_dirty = true;
            self.collect_blobs();
        }
        if !ok {
            self.reject(Reason::StorageFailed, None);
        }
    }

    fn set_profile(&mut self, profile: Profile) -> Result<(), Reason> {
        match &mut self.profile {
            ProfileState::Unread => return Err(Reason::NotReady),
            ProfileState::Untouchable(shown) => *shown = profile,
            ProfileState::Stored(shown) => {
                let bytes = profile::to_json(&profile).ok_or(Reason::StorageFailed)?;
                *shown = profile;
                self.storage.put(PROFILE_KEY, bytes, &mut self.requests);
            }
        }
        Ok(())
    }

    fn store(&mut self, song: SongId, project: &Arc<Project>) -> Result<(), Reason> {
        self.bank_dirty = true;
        let bytes = to_json(project).map_err(|_| Reason::StorageFailed)?;
        self.storage.put(&songs::key(song), bytes, &mut self.requests);
        self.songs.put(song, Stored::Ready(Arc::clone(project)));
        Ok(())
    }

    fn save_open(&mut self) -> Result<(), Reason> {
        let Some(open) = &self.open else { return Ok(()) };
        if open.doc == open.saved {
            return Ok(());
        }
        let (song, doc) = (open.song, Arc::clone(&open.doc));
        self.store(song, &doc)?;
        if let Some(open) = &mut self.open {
            open.saved = doc;
            open.saved_ms = Some(self.now_ms);
        }
        Ok(())
    }

    fn tick(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
        self.storage.retry_failed(&mut self.requests);
    }

    fn autosave(&mut self) {
        let due = self.open.as_ref().is_some_and(|open| {
            open.saved_ms
                .is_none_or(|saved| self.now_ms.saturating_sub(saved) >= AUTOSAVE_INTERVAL_MS)
        });
        if due && let Err(reason) = self.save_open() {
            self.reject(reason, None);
        }
    }

    fn new_song(&mut self) -> Result<(), Reason> {
        self.require_ready()?;
        let mut project = self.content.new_song();
        self.save_open()?;
        let song = self.songs.next().ok_or(edit::full(Limit::Songs))?;
        project.meta.name = format!("{} {}", self.content.song_name(), song.0);
        project.seed = self.draw_seed(song);
        let project = Arc::new(project);
        self.store(song, &project)?;
        self.show(song, project);
        Ok(())
    }

    fn draw_seed(&mut self, song: SongId) -> u32 {
        self.opened = self.opened.wrapping_add(1);
        fresh_seed(self.entropy, song, self.opened)
    }

    fn show(&mut self, song: SongId, doc: Arc<Project>) {
        self.offering = Offering::new(self.draw_seed(song));
        self.open = Some(Open {
            song,
            selection: Selection::first(&doc),
            saved: Arc::clone(&doc),
            doc,
            saved_ms: None,
            history: History::default(),
        });
        self.quiet();
    }

    fn quiet(&mut self) {
        self.session.preview = None;
        self.session.audition = None;
        self.stop();
        self.session.armed = false;
        self.session.fill = Fill::Released;
        self.session.turned.clear();
        self.session.recorded.clear();
        self.session.held.clear();
        self.session.turning.forget();
        self.session.octave = 0;
        self.session.keys_for = None;
        self.session.taps = Taps::default();
        self.session.importing = None;
        self.session.fetching = None;
        self.session.resampling = None;
        if self.keeping.as_ref().is_some_and(|keeping| keeping.intent.belongs_to_the_open_song()) {
            self.keeping = None;
        }
    }

    fn open_song(&mut self, song: SongId) -> Result<(), Reason> {
        if self.open.as_ref().is_some_and(|open| open.song == song) {
            return Ok(());
        }
        let doc = migrate::lines(&self.content, Arc::clone(self.songs.project(song)?));
        self.save_open()?;
        self.show(song, doc);
        Ok(())
    }

    fn close_song(&mut self) -> Result<(), Reason> {
        self.require_open()?;
        self.save_open()?;
        self.open = None;
        self.quiet();
        self.bank_dirty = true;
        self.collect_blobs();
        Ok(())
    }

    fn is_open(&self, song: SongId) -> bool {
        self.open.as_ref().is_some_and(|open| open.song == song)
    }

    fn deletable(&self, song: SongId) -> Result<(), Reason> {
        self.require_ready()?;
        if self.is_open(song) {
            return Err(Reason::SongOpen);
        }
        self.songs.holds(song).then_some(()).ok_or(Reason::UnknownSong)
    }

    fn delete_song(&mut self, song: SongId) -> Result<(), Reason> {
        self.deletable(song)?;
        self.songs.remove(song);
        let previewed = self.session.preview.as_ref().map(|preview| &preview.what);
        if previewed == Some(&Preview::Song { song }) {
            self.session.preview = None;
        }
        self.storage.delete(&songs::key(song), &mut self.requests);
        Ok(())
    }

    fn rename_song(&mut self, song: SongId, name: &str) -> Result<(), Reason> {
        let name = name.trim();
        if !(1..=NAME_CHARS).contains(&name.chars().count()) {
            return Err(Reason::OutOfRange);
        }
        if self.is_open(song) {
            let mut project = Project::clone(&self.require_open()?.doc);
            name.clone_into(&mut project.meta.name);
            let group = self.turn.map(Group::Turn);
            return self.commit(project, group, &Change::Renamed(name.to_owned()));
        }
        let mut project = Project::clone(self.songs.project(song)?);
        name.clone_into(&mut project.meta.name);
        self.store(song, &Arc::new(project))
    }

    fn preview(&mut self, what: Preview, doc: Arc<Project>) -> Result<(), Reason> {
        if self.open.is_some() {
            return Err(Reason::SongOpen);
        }
        if self.session.preview.as_ref().is_none_or(|current| current.what != what) {
            self.session.run_serial = self.session.run_serial.wrapping_add(1);
        }
        self.session.preview = Some(Previewing { what, doc });
        Ok(())
    }

    fn export(&mut self, song: SongId) -> Result<(), Reason> {
        let project = Arc::clone(self.current(song)?);
        self.gather(Gathered::Archive, song, project)
    }

    fn gather(
        &mut self,
        what: Gathered,
        song: SongId,
        project: Arc<Project>,
    ) -> Result<(), Reason> {
        if self.gathering.is_some() {
            return Err(Reason::Exporting);
        }
        let wanted: BTreeSet<String> =
            project.samples.iter().map(|(_, meta)| samples::blob_key(&meta.hash)).collect();
        self.requests.extend(wanted.iter().map(|key| HostRequest::Read { key: key.clone() }));
        self.gathering = Some(Gathering { what, song, project, wanted, got: BTreeMap::new() });
        self.gathered();
        Ok(())
    }

    fn blob_read(&mut self, key: &str, outcome: ReadOutcome) {
        let Some(gathering) = &mut self.gathering else { return };
        if !gathering.wanted.remove(key) {
            return;
        }
        let hash = key.strip_prefix(samples::BLOB_PREFIX).unwrap_or(key).to_owned();
        if let ReadOutcome::Stored(bytes) = outcome {
            gathering.got.insert(hash, bytes);
            self.gathered();
        } else {
            self.gathering = None;
            self.reject(Reason::StorageFailed, None);
        }
    }

    fn gathered(&mut self) {
        if self.gathering.as_ref().is_none_or(|gathering| !gathering.wanted.is_empty()) {
            return;
        }
        let Some(gathering) = self.gathering.take() else { return };
        let finished = match gathering.what {
            Gathered::Archive => self.pack(&gathering.project, &gathering.got),
            Gathered::Audio => self.render(gathering.song, &gathering.project, &gathering.got),
        };
        if let Err(reason) = finished {
            self.reject(reason, None);
        }
    }

    fn pack(&mut self, project: &Project, blobs: &BTreeMap<String, Vec<u8>>) -> Result<(), Reason> {
        let json = to_json(project).map_err(|_| Reason::StorageFailed)?;
        let name = file_name(project, "lnp");
        let bytes = archive::pack(&json, blobs).ok_or(Reason::StorageFailed)?;
        self.requests.push(HostRequest::SaveFile { name, bytes });
        Ok(())
    }

    fn current(&self, song: SongId) -> Result<&Arc<Project>, Reason> {
        match &self.open {
            Some(open) if open.song == song => Ok(&open.doc),
            _ => self.songs.project(song),
        }
    }

    fn exportable(&self, song: SongId) -> Result<&Arc<Project>, Reason> {
        if self.export.is_some() {
            return Err(Reason::Exporting);
        }
        let project = self.current(song)?;
        if project.song.is_empty() {
            return Err(Reason::UnknownSongRow);
        }
        if !export::fits(project) {
            return Err(edit::full(Limit::FileSize));
        }
        Ok(project)
    }

    fn export_audio(&mut self, song: SongId) -> Result<(), Reason> {
        let project = Arc::clone(self.exportable(song)?);
        self.gather(Gathered::Audio, song, project)
    }

    fn render(
        &mut self,
        song: SongId,
        project: &Arc<Project>,
        blobs: &BTreeMap<String, Vec<u8>>,
    ) -> Result<(), Reason> {
        let mut pcm = Vec::new();
        for (sample, meta) in project.samples.iter() {
            let wav = blobs.get(&meta.hash).ok_or(Reason::StorageFailed)?;
            let audio = lp_analysis::decode_wav(wav).map_err(|_| Reason::StorageFailed)?;
            let channels =
                u8::try_from(audio.channels().count()).map_err(|_| Reason::StorageFailed)?;
            let slot = lp_engine::command::SampleId(sample.0);
            lp_engine::command::sample(&mut pcm, slot, channels, audio.samples());
        }
        self.export_run = self.export_run.wrapping_add(1);
        let (run, name) = (self.export_run, file_name(project, "wav"));
        let first = first_pattern(project);
        self.export = Some(Export::start(song, run, name, project, first, &pcm));
        self.requests.push(HostRequest::RenderNext { run });
        Ok(())
    }

    fn cancel_export(&mut self) -> Result<(), Reason> {
        self.export.take().ok_or(Reason::NotExporting)?;
        self.requests.push(HostRequest::DiscardFile);
        Ok(())
    }

    fn select_pattern(&mut self, pattern: PatternId) -> Result<(), Reason> {
        let open = self.require_open()?;
        if open.doc.pattern(pattern).is_none() {
            return Err(Reason::UnknownPattern);
        }
        open.selection.pattern = pattern;
        open.selection.row = None;
        self.session.song_row = None;
        self.session.audition = None;
        Ok(())
    }

    fn sampling(&mut self, action: &Action) -> Result<(), Reason> {
        match *action {
            Action::ImportSample { instrument } => self.pick_sample(instrument),
            Action::AddKit { ref kit } => self.kit_for(KitUse::NewTrack, kit),
            Action::UseKit { track, ref kit } => self.kit_for(KitUse::Sounds { track }, kit),
            Action::StartResampling { source } => self.start_resampling(source),
            Action::StopResampling => self.stop_resampling(),
            _ => Err(Reason::InvalidDocument),
        }
    }

    fn pick_sample(&mut self, instrument: InstrumentId) -> Result<(), Reason> {
        let open = self.require_open()?;
        let id = open.doc.instrument(instrument).ok_or(Reason::UnknownInstrument)?;
        if id.source.module != samples::SAMPLER {
            return Err(Reason::NotASampler);
        }
        self.session.importing = Some(instrument);
        self.requests.push(HostRequest::EstimateStorage);
        self.requests.push(HostRequest::PickSample);
        Ok(())
    }

    fn kit_for(&mut self, to: KitUse, id: &str) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        if let KitUse::Sounds { track } | KitUse::Heard { track } = to {
            edit::require_kit(&open.doc, track, true)?;
        }
        if self.content.is_synthesised_kit(id) {
            return self.synthesised_kit_for(to, id);
        }
        if self.content.kit(id).is_none() {
            return Err(Reason::UnknownKit);
        }
        let fetching = Fetching { kit: id.to_owned(), to, turn: self.turn };
        match to {
            KitUse::Sounds { track } if self.hears_kit(track, id).is_some() => {
                self.take_heard_kit(track, fetching)
            }
            KitUse::NewTrack | KitUse::Sounds { .. } | KitUse::Heard { .. } => {
                self.fetch_kit(fetching);
                Ok(())
            }
        }
    }

    fn fetch_kit(&mut self, fetching: Fetching) {
        let Some(kit) = self.content.kit(&fetching.kit) else { return };
        let (kit, files) = (kit.id.clone(), kit.files());
        self.session.fetching = Some(fetching);
        self.requests.push(HostRequest::EstimateStorage);
        self.requests.push(HostRequest::FetchKit { kit, files });
    }

    fn hears_kit(&self, track: TrackId, id: &str) -> Option<Arc<[Sound]>> {
        let heard = self.session.audition.as_ref()?;
        let this_kit = matches!(
            &heard.action,
            Action::UseKit { track: on, kit } if *on == track && kit == id
        );
        heard.kit_sounds.clone().filter(|_| this_kit)
    }

    fn take_heard_kit(&mut self, track: TrackId, fetching: Fetching) -> Result<(), Reason> {
        let sounds = self.hears_kit(track, &fetching.kit).ok_or(Reason::UnknownKit)?;
        let project = self.with_sounds(track, &sounds)?;
        let keys = kits::recordings_used(&project, &sounds)
            .map(|recording| samples::blob_key(&recording.hash))
            .collect();
        let turn = fetching.turn;
        self.keep(Intent::KitSounds { track, sounds: sounds.to_vec(), turn }, keys, None)?;
        if let Some(keeping) = &mut self.keeping {
            keeping.fetched_if_the_host_lost_it = Some(fetching);
        }
        Ok(())
    }

    fn synthesised_kit_for(&mut self, to: KitUse, id: &str) -> Result<(), Reason> {
        match to {
            KitUse::NewTrack => self.edit(&Action::AddTrack { role: TrackRole::Drums }),
            KitUse::Sounds { track } => {
                let sounds = self.content.synthesised_sounds().map_err(Problem::reason)?;
                self.take_sounds(track, sounds, self.turn)
            }
            KitUse::Heard { track } => {
                let sounds = self.content.synthesised_sounds().map_err(Problem::reason)?;
                self.hear_sounds(track, id, &sounds)
            }
        }
    }

    fn with_sounds(&self, track: TrackId, sounds: &[Sound]) -> Result<Project, Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        let mut project = Project::clone(&open.doc);
        kits::swap(&self.content, &mut project, track, sounds)?;
        Ok(project)
    }

    fn take_sounds(
        &mut self,
        track: TrackId,
        sounds: Vec<Sound>,
        turn: Option<TurnId>,
    ) -> Result<(), Reason> {
        let project = self.with_sounds(track, &sounds)?;
        self.commit(project, turn.map(Group::Turn), &Change::Kit(track, sounds.into()))
    }

    fn hear_sounds(&mut self, track: TrackId, id: &str, sounds: &[Sound]) -> Result<(), Reason> {
        let project = self.with_sounds(track, sounds)?;
        let pattern = self.open.as_ref().ok_or(Reason::NoSongOpen)?.selection.pattern;
        self.hear(Action::UseKit { track, kit: id.to_owned() }, project, pattern, false)?;
        if let Some(heard) = &mut self.session.audition {
            heard.kit_sounds = Some(sounds.into());
        }
        Ok(())
    }

    fn kit_analysed(&mut self, id: &str, analysed: &[(String, SampleMeta)]) -> Result<(), Reason> {
        let Some(fetching) = self.session.fetching.take_if(|fetching| fetching.kit == id) else {
            return Ok(());
        };
        let kit = self.content.kit(id).ok_or(Reason::UnknownKit)?.clone();
        let mut metas = Vec::new();
        for row in &kit.rows {
            let path = kit.path(row);
            let meta = analysed
                .iter()
                .find(|(file, _)| *file == path)
                .map(|(_, meta)| meta.clone())
                .ok_or(Reason::SampleRefused { problem: SampleProblem::KitUnavailable })?;
            metas.push(samples::checked(SampleMeta { name: row.name.clone(), ..meta })?);
        }
        let turn = fetching.turn;
        match fetching.to {
            KitUse::NewTrack => {
                let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
                Self::with_kit(&self.content, &open.doc, &kit, &metas)?;
                let keys = metas.iter().map(|meta| samples::blob_key(&meta.hash)).collect();
                self.keep(Intent::Kit { kit: id.to_owned(), metas, turn }, keys, None)
            }
            KitUse::Sounds { track } => {
                let sounds = self.content.recorded_sounds(&kit, &metas).map_err(Problem::reason)?;
                let project = self.with_sounds(track, &sounds)?;
                let keys = kits::recordings_used(&project, &sounds)
                    .map(|recording| samples::blob_key(&recording.hash))
                    .collect();
                self.keep(Intent::KitSounds { track, sounds, turn }, keys, None)
            }
            KitUse::Heard { track } => {
                let sounds = self.content.recorded_sounds(&kit, &metas).map_err(Problem::reason)?;
                self.hear_sounds(track, id, &sounds)
            }
        }
    }

    fn with_kit(
        content: &Content,
        doc: &Project,
        kit: &SampledKit,
        metas: &[SampleMeta],
    ) -> Result<(Project, usize), Reason> {
        let mut project = Project::clone(doc);
        let mut used = Vec::new();
        for meta in metas {
            used.push(samples::add(&mut project, meta.clone())?);
        }
        let index = content.add_sampled_kit(&mut project, kit, &used).map_err(Problem::reason)?;
        Ok((project, index))
    }

    fn import_sample(&mut self, meta: SampleMeta) -> Result<(), Reason> {
        let instrument = self.session.importing.take().ok_or(Reason::NotReady)?;
        let meta = samples::checked(meta)?;
        let open = self.require_open()?;
        Self::with_import(&open.doc, instrument, &meta)?;
        let key = samples::blob_key(&meta.hash);
        self.keep(Intent::Import { instrument, meta }, vec![key], None)
    }

    fn with_import(
        doc: &Project,
        instrument: InstrumentId,
        meta: &SampleMeta,
    ) -> Result<Project, Reason> {
        let mut project = Project::clone(doc);
        samples::let_go(&mut project, instrument)?;
        let sample = samples::add(&mut project, meta.clone())?;
        samples::use_sample(&mut project, instrument, sample)?;
        Ok(project)
    }

    fn keep(
        &mut self,
        intent: Intent,
        keys: Vec<String>,
        mut bytes: Option<BTreeMap<String, Vec<u8>>>,
    ) -> Result<(), Reason> {
        if self.keeping.is_some() {
            return Err(Reason::NotReady);
        }
        let fresh: BTreeSet<&String> =
            keys.iter().filter(|key| !self.blobs.contains(*key)).collect();
        let adding = intent.metas().filter(|meta| fresh.contains(&samples::blob_key(&meta.hash)));
        let adding: u64 = adding.map(bank::blob_bytes).sum();
        let held = bank::held_bytes(&self.bank_songs(), &self.blobs);
        if held + adding > bank::BANK_MOST_BYTES {
            return Err(samples::no_room(RoomPlace::Bank, adding, held, bank::BANK_MOST_BYTES));
        }
        if let Some(granted) = bank::granted(self.estimate).filter(|granted| adding > *granted) {
            return Err(samples::no_room(RoomPlace::Storage, adding, held, held + granted));
        }
        let mut waiting = BTreeSet::new();
        for key in keys {
            if self.blobs.contains(&key) || !waiting.insert(key.clone()) {
                continue;
            }
            let held = bytes.as_mut().and_then(|bytes| bytes.remove(&key));
            self.requests.push(match held {
                Some(bytes) => HostRequest::Write { key, bytes: Arc::new(bytes) },
                None => HostRequest::KeepSample { key },
            });
        }
        if waiting.is_empty() {
            return self.kept(intent);
        }
        self.keeping = Some(Keeping {
            intent,
            waiting,
            fetched_if_the_host_lost_it: None,
            host_lost_it: false,
        });
        Ok(())
    }

    fn blob_written(&mut self, key: &str, ok: bool) {
        self.requests.push(HostRequest::EstimateStorage);
        if ok {
            self.blobs.insert(key.to_owned());
            self.bank_dirty = true;
        }
        let Some(keeping) = &mut self.keeping else {
            if !ok {
                self.reject(Reason::StorageFailed, None);
            }
            return;
        };
        if !keeping.waiting.remove(key) {
            return;
        }
        if !ok && keeping.fetched_if_the_host_lost_it.is_none() {
            self.keeping = None;
            self.reject(Reason::SampleRefused { problem: SampleProblem::StorageFull }, None);
            return;
        }
        keeping.host_lost_it |= !ok;
        if !keeping.waiting.is_empty() {
            return;
        }
        let Some(done) = self.keeping.take() else { return };
        match done.fetched_if_the_host_lost_it.filter(|_| done.host_lost_it) {
            Some(fetching) => self.fetch_kit(fetching),
            None => {
                if let Err(reason) = self.kept(done.intent) {
                    self.reject(reason, None);
                }
            }
        }
    }

    fn bank_songs(&self) -> bank::Songs<'_> {
        bank::Songs {
            stored: self.songs.ready().map(|(song, project)| (song, project.as_ref())).collect(),
            open: self.open.as_ref().map(|open| (open.song, open.doc.as_ref())),
        }
    }

    fn collect_blobs(&mut self) {
        let can_collect = matches!(self.boot, Boot::Ready)
            && self.songs.every_song_read()
            && self.keeping.is_none();
        if !can_collect {
            return;
        }
        let mut reachable = bank::keys(self.songs.ready().map(|(_, project)| project.as_ref()));
        if let Some(open) = &self.open {
            let snapshots = [&open.doc, &open.saved].into_iter().chain(open.history.snapshots());
            reachable.extend(bank::keys(snapshots.map(Arc::as_ref)));
        }
        let orphans = self.blobs.iter().filter(|key| !reachable.contains(*key)).cloned();
        self.requests.extend(orphans.map(|key| HostRequest::Delete { key }));
    }

    fn forget_sample(&mut self, hash: &str) -> Result<(), Reason> {
        self.require_ready()?;
        let key = samples::blob_key(hash);
        if !self.blobs.contains(&key) {
            return Err(Reason::UnknownSample);
        }
        if !self.songs.every_song_read() {
            return Err(Reason::StorageUnavailable);
        }
        if let Some(open) = &self.open {
            let snapshots = [&open.doc, &open.saved].into_iter().chain(open.history.snapshots());
            if bank::keys(snapshots.map(Arc::as_ref)).contains(&key) {
                return Err(Reason::SampleInUse);
            }
        }
        let using: Vec<(SongId, Arc<Project>)> = self
            .songs
            .ready()
            .filter(|(_, project)| project.samples.find(hash).is_some())
            .map(|(song, project)| (song, Arc::clone(project)))
            .collect();
        for (song, project) in using {
            let mut project = Project::clone(&project);
            if let Some(sample) = project.samples.find(hash) {
                samples::remove_sample(&mut project, sample)?;
            }
            self.store(song, &Arc::new(project))?;
        }
        self.collect_blobs();
        Ok(())
    }

    fn sample_bank(&mut self) -> Option<SampleBank> {
        if !matches!(self.boot, Boot::Ready) {
            return None;
        }
        let seen: Option<Vec<String>> = self
            .open
            .as_ref()
            .map(|open| open.doc.samples.iter().map(|(_, meta)| meta.hash.clone()).collect());
        if !self.bank_dirty && seen == self.bank_seen {
            return None;
        }
        self.bank_dirty = false;
        self.bank_seen = seen;
        let now = bank::bank(&self.bank_songs(), &self.blobs, self.estimate);
        if self.sent_bank.as_ref() == Some(&now) {
            return None;
        }
        self.sent_bank = Some(now.clone());
        Some(now)
    }

    fn kept(&mut self, intent: Intent) -> Result<(), Reason> {
        match intent {
            Intent::Import { instrument, meta } => {
                let open = self.require_open()?;
                let project = Self::with_import(&open.doc, instrument, &meta)?;
                let change = Change::Action(Action::ImportSample { instrument }, open.selection);
                self.commit(project, None, &change)
            }
            Intent::Kit { kit, metas, turn } => {
                let found = self.content.kit(&kit).ok_or(Reason::UnknownKit)?.clone();
                let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
                let (project, index) = Self::with_kit(&self.content, &open.doc, &found, &metas)?;
                let selection = open.selection;
                self.commit(
                    project,
                    turn.map(Group::Turn),
                    &Change::Action(Action::AddKit { kit }, selection),
                )?;
                if let Some(open) = &mut self.open {
                    open.selection.focus = TrackId::from_index(index);
                }
                Ok(())
            }
            Intent::KitSounds { track, sounds, turn } => self.take_sounds(track, sounds, turn),
            Intent::Resampled { meta } => {
                let open = self.require_open()?;
                let mut project = Project::clone(&open.doc);
                samples::add(&mut project, meta)?;
                let change = Change::Action(Action::StopResampling, open.selection);
                self.commit(project, None, &change)
            }
            Intent::Song { song, project } => self.store(song, &project),
        }
    }

    fn start_resampling(&mut self, source: ResampleSource) -> Result<(), Reason> {
        let open = self.require_open()?;
        if let ResampleSource::Track { track } = source
            && open.doc.track(track).is_none_or(|track| track.kind == TrackKind::Empty)
        {
            return Err(Reason::UnknownTrack);
        }
        if self.session.resampling.is_some() {
            return Err(Reason::AlreadyResampling);
        }
        self.session.resampling = Some(Resampling { source, stopping: false, pcm: Vec::new() });
        Ok(())
    }

    fn stop_resampling(&mut self) -> Result<(), Reason> {
        self.require_open()?;
        let resampling = self.session.resampling.as_mut().ok_or(Reason::NotResampling)?;
        resampling.stopping = true;
        Ok(())
    }

    fn recorded(&mut self, chunk: &RecordChunk) {
        let Some(resampling) = &mut self.session.resampling else { return };
        let room = samples::most_resampled_values().saturating_sub(resampling.pcm.len());
        resampling.pcm.extend(chunk.stereo().flat_map(|(left, right)| [left, right]).take(room));
        if room == 0 {
            resampling.stopping = true;
        }
    }

    fn resampled(&mut self) {
        let Some(resampling) = self.session.resampling.take() else { return };
        if self.open.is_none() || resampling.pcm.is_empty() {
            return;
        }
        self.session.resampled = self.session.resampled.wrapping_add(1);
        let name = format!("{} {}", samples::RESAMPLED, self.session.resampled);
        let kept = samples::recorded(&name, resampling.pcm).and_then(|analysed| {
            let open = self.require_open()?;
            let mut project = Project::clone(&open.doc);
            samples::add(&mut project, analysed.meta.clone())?;
            let key = samples::blob_key(&analysed.meta.hash);
            let bytes = BTreeMap::from([(key.clone(), analysed.wav)]);
            self.keep(Intent::Resampled { meta: analysed.meta }, vec![key], Some(bytes))
        });
        if let Err(reason) = kept {
            self.reject(reason, None);
        }
    }

    fn pick_song(&mut self) -> Result<(), Reason> {
        self.require_ready()?;
        self.requests.push(HostRequest::PickFile);
        Ok(())
    }

    fn render_next(&mut self, run: u32) {
        let Some(export) = self.export.as_mut().filter(|export| export.run == run) else { return };
        match export.step() {
            Step::More(bytes) => {
                self.requests.push(HostRequest::AppendFile { bytes });
                self.requests.push(HostRequest::RenderNext { run });
            }
            Step::Finished { bytes, header } => {
                let name = std::mem::take(&mut export.name);
                self.export = None;
                self.requests.push(HostRequest::AppendFile { bytes });
                self.requests.push(HostRequest::FinishFile { name, header });
            }
            Step::TooLong => {
                self.export = None;
                self.requests.push(HostRequest::DiscardFile);
                self.reject(edit::full(Limit::FileSize), None);
            }
        }
    }

    fn import(&mut self, bytes: &[u8]) -> Result<(), Reason> {
        self.require_ready()?;
        let unpacked = archive::unpack(bytes).ok_or(Reason::InvalidFile)?;
        let project = songs::load(&unpacked.project_json).map_err(|reason| match reason {
            Unloadable::NewerModule(module) => Reason::ModuleTooNew { song: None, module },
            Unloadable::Damaged | Unloadable::Newer => Reason::InvalidFile,
        })?;
        let blobs: BTreeMap<String, Vec<u8>> = samples::carried(&project, &unpacked.samples)?
            .into_iter()
            .map(|(hash, wav)| (samples::blob_key(&hash), wav))
            .collect();
        let song = self.songs.next().ok_or(edit::full(Limit::Songs))?;
        let keys = blobs.keys().cloned().collect();
        self.keep(Intent::Song { song, project: Arc::new(project) }, keys, Some(blobs))
    }

    fn edit(&mut self, action: &Action) -> Result<(), Reason> {
        if let Action::SetParam { address, value, gesture_id } = *action
            && self.is_recorded_as_motion(address)
        {
            return self.turn_for_the_take(Turn { address, value, gesture: gesture_id });
        }
        let group = self.turn.map(Group::Turn).or(action.gesture().map(Group::Gesture));
        self.edit_in(action, group)
    }

    fn is_recorded_as_motion(&self, address: ParamAddress) -> bool {
        let Some(open) = self.open.as_ref().filter(|_| self.session.recording()) else {
            return false;
        };
        let Command::SetParam(set) = diff::param_command(address, 0.0) else { return false };
        let Some(aim) = motion::aim(&open.doc, open.selection.focus, set.place) else {
            return false;
        };
        let clip = open
            .doc
            .pattern(open.selection.pattern)
            .and_then(|pattern| pattern.clips.get(aim.track.index()).copied().flatten())
            .and_then(|clip| open.doc.clip(clip));
        clip.is_some_and(|clip| motion::step_in_force(clip, aim.lane, 0).is_some())
    }

    fn turn_for_the_take(&mut self, turn: Turn) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        if open.history.is_cancelled(turn.gesture) {
            return Err(Reason::GestureCancelled);
        }
        edit::check_param(&open.doc, turn.address, turn.value)?;
        self.session.turned.retain(|turned| turned.address != turn.address);
        self.session.turned.push(turn);
        self.session.heard = None;
        Ok(())
    }

    fn turn_as_usual(&mut self, turn: Turn) {
        self.session.turned.retain(|turned| turned.address != turn.address);
        self.session.heard = None;
        let Turn { address, value, gesture } = turn;
        let action = Action::SetParam { address, value, gesture_id: gesture };
        let _ = self.edit_in(&action, Some(Group::Take(self.session.take)));
    }

    fn take_back_the_motion_of(&mut self, gesture: GestureId) {
        let of_the_gesture = |(by, _): &(Option<GestureId>, Moved)| *by == Some(gesture);
        let written: Vec<Moved> = self
            .session
            .recorded
            .iter()
            .filter(|entry| of_the_gesture(entry))
            .map(|(_, moved)| *moved)
            .collect();
        for moved in &written {
            let clear = Action::ClearLock {
                track: moved.aim.track,
                row: moved.row,
                step: moved.step,
                target: moved.aim.target,
                param: moved.param,
            };
            let _ = self.edit_at(&clear, moved.pattern);
        }
        self.session.recorded.retain(|entry| !of_the_gesture(entry));
        self.session.moved.retain(|moved| !written.contains(moved));
        self.session.turned.retain(|turn| turn.gesture != Some(gesture));
        self.session.heard = None;
    }

    fn hear_the_turned_knobs(&mut self) {
        let Some(open) = self.open.as_ref().filter(|_| !self.session.turned.is_empty()) else {
            self.session.heard = None;
            return;
        };
        let current = |heard: &Heard| Arc::ptr_eq(&heard.written, &open.doc);
        if self.session.heard.as_ref().is_some_and(current) {
            return;
        }
        let mut project = Project::clone(&open.doc);
        for Turn { address, value, .. } in &self.session.turned {
            let turn = Action::SetParam { address: *address, value: *value, gesture_id: None };
            let mut selection = open.selection;
            let _ = edit::apply(&self.content, &mut project, &mut selection, &turn);
        }
        let written = Arc::clone(&open.doc);
        self.session.heard = Some(Heard { written, sounding: Arc::new(project) });
    }

    fn edit_in(&mut self, action: &Action, group: Option<Group>) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        if open.history.is_cancelled(action.gesture()) {
            return Err(Reason::GestureCancelled);
        }
        let mut project = Project::clone(&open.doc);
        let mut selection = open.selection;
        edit::apply(&self.content, &mut project, &mut selection, action)?;
        let change = Change::Action(action.clone(), open.selection);
        self.commit(project, group, &change)?;
        if let Some(open) = &mut self.open {
            open.selection = selection;
            open.selection.keep_within(&open.doc);
        }
        Ok(())
    }

    fn tap_tempo(&mut self, at_ms: f64) -> Result<(), Reason> {
        self.require_open()?;
        if !at_ms.is_finite() {
            return Err(Reason::OutOfRange);
        }
        let Some(cbpm) = self.session.taps.tap(at_ms) else { return Ok(()) };
        if !self.session.taps.running() {
            self.session.tap_run = self.session.tap_run.wrapping_add(1);
        }
        let group = Group::Taps(self.session.tap_run);
        self.edit_in(&Action::SetTempo { cbpm, gesture_id: None }, Some(group))
    }

    fn commit(
        &mut self,
        project: Project,
        group: Option<Group>,
        change: &Change,
    ) -> Result<(), Reason> {
        let open = self.open.as_mut().ok_or(Reason::NoSongOpen)?;
        let changed = *open.doc != project;
        if changed {
            validate_change(&open.doc, &project).map_err(|_| Reason::InvalidDocument)?;
        }
        open.history.begin(&open.doc, changed, group);
        if changed {
            open.doc = Arc::new(project);
        }
        open.history.record(&self.content, changed, group, change);
        if changed && !matches!(change, Change::Renamed(_)) {
            self.leave_audition();
        }
        Ok(())
    }

    fn undo(&mut self) -> Result<(), Reason> {
        let open = self.require_open()?;
        open.doc = open.history.undo(&open.doc).ok_or(Reason::NothingToUndo)?;
        open.selection.keep_within(&open.doc);
        self.leave_audition();
        Ok(())
    }

    fn redo(&mut self) -> Result<(), Reason> {
        let open = self.require_open()?;
        open.doc = open.history.redo(&open.doc).ok_or(Reason::NothingToRedo)?;
        open.selection.keep_within(&open.doc);
        self.leave_audition();
        Ok(())
    }

    fn cancel_gesture(&mut self, gesture: GestureId) -> Result<(), Reason> {
        self.take_back_the_motion_of(gesture);
        let Some(open) = &mut self.open else { return Ok(()) };
        if let Some(doc) = open.history.cancel(&self.content, &open.doc, gesture)? {
            open.doc = doc;
            open.selection.keep_within(&open.doc);
            self.leave_audition();
        }
        Ok(())
    }

    fn note_stamp(&mut self, stamp: NoteStamp) {
        let Some(open) = &self.open else { return };
        let melodic = open
            .doc
            .track(TrackId(stamp.track.0))
            .is_some_and(|track| matches!(track.kind, TrackKind::Melodic { .. }));
        let same_key = |held: &Held| (held.on.track, held.on.pitch) == (stamp.track, stamp.pitch);
        let position = self.session.held.iter().position(same_key);
        let released = position.map(|index| self.session.held.swap_remove(index));
        let playing = stamp.playing == 1;
        if let Some(held) = released.filter(|_| playing) {
            self.record_note(held.on, Some(stamp.tick));
        }
        let is_note_on = stamp.velocity > 0;
        if !(is_note_on && self.session.armed && playing) {
            return;
        }
        if melodic && self.session.recording() {
            self.session.held.push(Held { on: stamp });
        } else if !melodic {
            self.record_note(stamp, None);
        }
    }

    fn param_stamp(&mut self, stamp: ParamStamp) {
        if !self.session.recording() {
            return;
        }
        let Some(set) = stamp.set() else { return };
        let turned_here = |turn: &&Turn| {
            let Command::SetParam(turned) = diff::param_command(turn.address, turn.value) else {
                return false;
            };
            (turned.place, turned.param) == (set.place, set.param)
        };
        let Some(turn) = self.session.turned.iter().find(turned_here).copied() else { return };
        let Some(written) = self.moved_to(stamp) else { return self.turn_as_usual(turn) };
        let same_knob = |moved: &Moved| (moved.aim, moved.param) == (written.aim, written.param);
        let before = self.session.moved.iter().copied().find(same_knob);
        if before == Some(written) {
            return;
        }
        let place = |moved: Moved| (moved.aim.track, moved.row, moved.step, moved.aim.target);
        let shape = |moved: Moved, ramp: bool| {
            let (track, row, step, target) = place(moved);
            let (param, random, gesture_id) = (moved.param, 0.0, None);
            Action::ShapeLock { track, row, step, target, param, ramp, random, gesture_id }
        };
        let (track, row, step, target) = place(written);
        let (param, mode, gesture_id) = (written.param, LockMode::Absolute, None);
        let value = set.value;
        let write = Action::WriteLock { track, row, step, target, param, value, mode, gesture_id };
        if self.edit_at(&write, written.pattern).is_err() {
            return self.turn_as_usual(turn);
        }
        let _ = self.edit_at(&shape(written, false), written.pattern);
        if let Some(before) = before {
            let _ = self.edit_at(&shape(before, true), before.pattern);
        }
        self.session.moved.retain(|moved| !same_knob(moved));
        self.session.moved.push(written);
        self.session.recorded.push((turn.gesture, written));
    }

    fn moved_to(&self, stamp: ParamStamp) -> Option<Moved> {
        let open = self.open.as_ref()?;
        let set = stamp.set()?;
        let aim = motion::aim(&open.doc, open.selection.focus, set.place)?;
        let pattern_id = PatternId({ stamp.pattern }.0);
        let pattern = open.doc.pattern(pattern_id)?;
        let clip = pattern.clips.get(aim.track.index()).copied().flatten()?;
        let clip = open.doc.clip(clip)?;
        let loop_ticks = i64::from(clip.steps_in(pattern)) * i64::from(clip.step.ticks());
        let latency = record::latency_ticks(self.session.latency_frames, open.doc.tempo_cbpm);
        let sounded = i64::try_from(stamp.tick).ok()? - i64::try_from(stamp.row_start).ok()?;
        let written = pattern.swing.unwarp(sounded.saturating_sub(latency));
        let within = u32::try_from(written.rem_euclid(loop_ticks.max(1))).ok()?;
        let (lane, step) = motion::step_in_force(clip, aim.lane, within)?;
        let row = RowId::from_index(lane)?;
        Some(Moved { aim, param: set.param.into(), pattern: pattern_id, row, step })
    }

    fn edit_at(&mut self, action: &Action, pattern: PatternId) -> Result<(), Reason> {
        let open = self.open.as_ref().ok_or(Reason::NoSongOpen)?;
        let mut project = Project::clone(&open.doc);
        let mut selection = Selection { pattern, ..open.selection };
        let change = Change::Action(action.clone(), selection);
        edit::apply(&self.content, &mut project, &mut selection, action)?;
        self.commit(project, Some(Group::Take(self.session.take)), &change)
    }

    fn record_note(&mut self, on: NoteStamp, off_tick: Option<u64>) {
        let Some(open) = &self.open else { return };
        let id = PatternId({ on.pattern }.0);
        let (track, row) = (TrackId(on.track.0), RowId(on.row.0));
        let Some(pattern) = open.doc.pattern(id) else { return };
        let clip = pattern.clips.get(track.index()).copied().flatten();
        let fresh = edit::new_clip(&open.doc, track);
        let clip = clip.and_then(|clip| open.doc.clip(clip)).map_or(&fresh, Arc::as_ref);
        let grid = Grid {
            step_ticks: clip.step.ticks(),
            steps: u16::try_from(clip.steps_in(pattern)).unwrap_or(limits::STEPS),
            swing: pattern.swing,
        };
        let latency = record::latency_ticks(self.session.latency_frames, open.doc.tempo_cbpm);
        let Some(on_tick) = row_tick(on, on.tick) else { return };
        let gate_ticks = off_tick
            .and_then(|off| row_tick(on, off))
            .map(|off| grid.swing.unwarp(off).saturating_sub(grid.swing.unwarp(on_tick)))
            .and_then(|gate| u32::try_from(gate.max(1)).ok())
            .map_or(u32::from(grid.step_ticks), |gate| gate.min(limits::GATE_TICKS));
        let Some(Placement { step, offset_ticks }) =
            record::place(on_tick.saturating_sub(latency), grid, self.session.quantise)
        else {
            return;
        };
        let note = Note { pitch: on.pitch, velocity: on.velocity, gate_ticks, offset_ticks };
        let mut project = Project::clone(&open.doc);
        let recorded = Recorded { pattern: id, track, row, step, note };
        let group = Some(Group::Take(self.session.take));
        let written = edit::record(&mut project, recorded)
            .and_then(|()| self.commit(project, group, &Change::Recorded(recorded)));
        if let Err(reason) = written {
            self.reject(reason, None);
        }
    }
}
