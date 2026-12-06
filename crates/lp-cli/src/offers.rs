use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use lp_editor::host::{HostRequest, HostResponse, ListOutcome, ReadOutcome};
use lp_editor::protocol::{
    Action, Catalog, ChordNotes, Event, HitChange, OfferPlace, OfferView, OfferWrites, Palette,
    PresetId, SongId, TrackKindView, TrackMix, TrackRole,
};
use lp_editor::{Editor, Entropy};

use crate::Error;

const SONGS: u64 = 6;
const SONG_KEY: &str = "song-1.json";

#[derive(Default)]
pub(crate) struct Host {
    files: BTreeMap<String, Vec<u8>>,
    appended: Vec<u8>,
    finished: Option<Vec<u8>>,
}

impl Host {
    fn answer(&mut self, request: HostRequest) -> Option<HostResponse> {
        match request {
            HostRequest::List => {
                let keys = self.files.keys().cloned().collect();
                Some(HostResponse::Listed { outcome: ListOutcome::Keys(keys) })
            }
            HostRequest::Read { key } => {
                let outcome =
                    self.files.get(&key).cloned().map_or(ReadOutcome::Missing, ReadOutcome::Stored);
                Some(HostResponse::Read { key, outcome })
            }
            HostRequest::Write { key, bytes } => {
                self.files.insert(key.clone(), Vec::clone(&bytes));
                Some(HostResponse::Written { key, ok: true })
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
                self.files.remove(&key);
                Some(HostResponse::Deleted { key, ok: true })
            }
            HostRequest::RenderNext { run } => Some(HostResponse::RenderReady { run }),
            HostRequest::AppendFile { bytes } => {
                self.appended.extend(bytes);
                None
            }
            HostRequest::FinishFile { header, .. } => {
                let mut bytes = header;
                bytes.append(&mut self.appended);
                self.finished = Some(bytes);
                None
            }
            HostRequest::DiscardFile => {
                self.appended.clear();
                None
            }
            HostRequest::Journal { .. }
            | HostRequest::Forget { .. }
            | HostRequest::SaveFile { .. }
            | HostRequest::PickFile
            | HostRequest::PickSample
            | HostRequest::FetchKit { .. }
            | HostRequest::KeepSample { .. }
            | HostRequest::EstimateStorage
            | HostRequest::UploadSample { .. } => None,
        }
    }
}

pub(crate) struct Session {
    editor: Editor,
    host: Host,
}

impl Session {
    pub(crate) fn new(host: Host, entropy: Entropy) -> Self {
        let mut session = Self { editor: Editor::new(entropy), host };
        session.act(Action::Start);
        session.act(Action::EngineReady);
        session
    }

    fn act(&mut self, action: Action) -> Vec<Event> {
        let output = self.editor.dispatch(action);
        let mut events = output.events;
        let mut waiting = output.host_requests;
        while !waiting.is_empty() {
            let mut next = Vec::new();
            for request in waiting {
                if let Some(response) = self.host.answer(request) {
                    let answered = self.editor.host_response(response);
                    events.extend(answered.events);
                    next.extend(answered.host_requests);
                }
            }
            waiting = next;
        }
        events
    }

    pub(crate) fn apply(&mut self, action: Action) -> Result<(), Error> {
        let named = format!("{action:?}");
        let events = self.act(action);
        match events.iter().find_map(|event| match event {
            Event::Rejected(rejected) => Some(rejected.reason.clone()),
            _ => None,
        }) {
            Some(reason) => Err(format!("{named} was refused: {reason:?}").into()),
            None => Ok(()),
        }
    }

    fn offers(&self, place: OfferPlace) -> Vec<OfferView> {
        self.editor
            .state()
            .into_iter()
            .find_map(|event| match event {
                Event::Offers(offers) => offers.lanes.into_iter().find(|lane| lane.place == place),
                _ => None,
            })
            .map_or_else(Vec::new, |lane| lane.offers)
    }

    pub(crate) fn tracks(&self) -> Vec<TrackMix> {
        self.editor
            .state()
            .into_iter()
            .filter_map(|event| match event {
                Event::TrackMix(mix) if !matches!(mix.kind, TrackKindView::Empty) => Some(mix),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn catalog(&self) -> Option<Catalog> {
        self.editor.state().into_iter().find_map(|event| match event {
            Event::Catalog(catalog) => Some(*catalog),
            _ => None,
        })
    }

    pub(crate) fn render(&mut self) -> Result<Vec<u8>, Error> {
        self.apply(Action::ExportAudio { song: SongId(1) })?;
        self.host.finished.take().ok_or_else(|| "the export did not finish".into())
    }
}

fn take(session: &mut Session, offer: &OfferView, notes: &mut String) -> Result<(), Error> {
    session.apply(offer.action.clone())?;
    writeln!(notes, "  {}: {} [{}]", offer.technique, offer.summary, offer.reason)?;
    Ok(())
}

fn plays_in_fills(offer: &OfferView) -> bool {
    matches!(&offer.writes, OfferWrites::Hits { hits, .. }
        if hits.iter().any(|hit| hit.change == HitChange::AddedForFills))
}

fn with_a_fill_row(song: &[u8]) -> Result<Vec<u8>, Error> {
    let mut stored: serde_json::Value = serde_json::from_slice(song)?;
    let rows = stored
        .pointer_mut("/project/song")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or("the stored song has no rows")?;
    let mut filled = rows.first().cloned().ok_or("the stored song has no rows")?;
    filled["fill"] = serde_json::Value::Bool(true);
    rows.push(filled);
    Ok(serde_json::to_vec(&stored)?)
}

fn song(index: u64, notes: &mut String) -> Result<Vec<u8>, Error> {
    let mut session = Session::new(Host::default(), Entropy(index));
    session.apply(Action::NewSong)?;
    let catalog = session.catalog().ok_or("no catalog")?;
    let groups = &catalog.drum_loops;
    let group = groups
        .get(usize::try_from(index).unwrap_or(0) % groups.len().max(1))
        .ok_or("no drum loops")?;
    let beat = group.loops.first().ok_or("an empty loop group")?;
    writeln!(notes, "song {index}: {} loop {:?}", group.genre, beat.name)?;
    let kit = session
        .tracks()
        .into_iter()
        .find(|mix| matches!(mix.kind, TrackKindView::Kit { .. }))
        .ok_or("a new song has no kit")?
        .track;
    session.apply(Action::ApplyPatternTemplate { template: beat.template.clone(), track: kit })?;
    session.apply(Action::AddTrack { role: TrackRole::Bass })?;
    session.apply(Action::AddTrack { role: TrackRole::Lead })?;
    let melodic: Vec<TrackMix> = session
        .tracks()
        .into_iter()
        .filter(|mix| matches!(mix.kind, TrackKindView::Melodic { .. }))
        .collect();
    let (Some(bass), Some(tune)) = (melodic.first(), melodic.get(1)) else {
        return Err("two melodic tracks were not added".into());
    };
    session.apply(Action::ShiftSongRepeats { row: 0, by: 1 })?;
    let chords = session.offers(OfferPlace::Chords);
    let pick = usize::try_from(index).unwrap_or(0) % chords.len().max(1);
    take(&mut session, chords.get(pick).ok_or("no chords offered")?, notes)?;
    for place in [OfferPlace::Bass { track: bass.track }, OfferPlace::Melody { track: tune.track }]
    {
        let offered = session.offers(place);
        take(&mut session, offered.first().ok_or("no line offered")?, notes)?;
    }
    let want_fill = index % 2 == 1;
    let drums = OfferPlace::Drums { track: kit };
    let idea = (0..8).find_map(|_| {
        let found =
            session.offers(drums).into_iter().find(|offer| plays_in_fills(offer) == want_fill);
        if found.is_none() {
            session.act(Action::MoreOffers { place: drums });
        }
        found
    });
    let idea = idea.ok_or("no break or fill offered")?;
    take(&mut session, &idea, notes)?;
    if !want_fill {
        return session.render();
    }
    session.act(Action::Save);
    let stored = session.host.files.get(SONG_KEY).ok_or("the song was not stored")?;
    let mut host = Host::default();
    host.files.insert(SONG_KEY.to_owned(), with_a_fill_row(stored)?);
    let mut filled = Session::new(host, Entropy(0));
    filled.apply(Action::OpenSong { song: SongId(1) })?;
    writeln!(notes, "  (a second section with the fill on follows)")?;
    filled.render()
}

pub fn render_all(out: &Path) -> Result<String, Error> {
    fs::create_dir_all(out)?;
    let mut notes = String::new();
    for index in 0..SONGS {
        let wav = song(index, &mut notes)?;
        let path = out.join(format!("offers-{index}.wav"));
        fs::write(&path, wav)?;
        writeln!(notes, "  -> {}", path.display())?;
    }
    fs::write(out.join("offers.txt"), &notes)?;
    Ok(notes)
}

const PROGRESSIONS: [[usize; 4]; 3] = [[0, 5, 3, 4], [5, 3, 0, 4], [0, 4, 5, 3]];
const GENRES_FOR_CHORDS: [usize; 3] = [0, 3, 10];

fn palette(session: &Session) -> Result<Palette, Error> {
    session
        .editor
        .state()
        .into_iter()
        .find_map(|event| match event {
            Event::Harmony(harmony) => Some(harmony.palette),
            _ => None,
        })
        .ok_or_else(|| "the song shows no palette".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heard {
    NotesWritten,
    ChordsTrack,
}

fn chord_song(index: usize, heard: Heard, notes: &mut String) -> Result<Vec<u8>, Error> {
    let mut session = Session::new(Host::default(), Entropy(u64::try_from(index)?));
    session.apply(Action::NewSong)?;
    let catalog = session.catalog().ok_or("no catalog")?;
    let groups = &catalog.drum_loops;
    let genre = GENRES_FOR_CHORDS.get(index).copied().unwrap_or(0);
    let group = groups.get(genre % groups.len().max(1)).ok_or("no drum loops")?;
    let beat = group.loops.first().ok_or("an empty loop group")?;
    writeln!(notes, "chords {index}: {} loop {:?}", group.genre, beat.name)?;
    let kit = session
        .tracks()
        .into_iter()
        .find(|mix| matches!(mix.kind, TrackKindView::Kit { .. }))
        .ok_or("a new song has no kit")?
        .track;
    session.apply(Action::ApplyPatternTemplate { template: beat.template.clone(), track: kit })?;
    let pads = palette(&session)?.pads;
    let progression = PROGRESSIONS.get(index).ok_or("no progression")?;
    let mut named = Vec::new();
    for (bar, pad) in (0_u16..).zip(progression) {
        let chord = &pads.get(*pad).ok_or("no such pad")?.chord;
        named.push(chord.name.clone());
        session.apply(Action::PutChord {
            step: bar * 16,
            root: chord.root,
            quality: chord.quality,
            bass: chord.bass,
        })?;
    }
    writeln!(notes, "  four chords from the palette: {}", named.join(" "))?;
    match heard {
        Heard::NotesWritten => {
            session.apply(Action::AddTrack { role: TrackRole::Lead })?;
            let lead = session
                .tracks()
                .into_iter()
                .find(|mix| mix.role == Some(TrackRole::Lead))
                .ok_or("no lead track")?
                .track;
            session.apply(Action::WriteChordNotes { track: lead, chords: ChordNotes::All })?;
            let sound = session
                .tracks()
                .into_iter()
                .find(|mix| mix.track == lead)
                .and_then(|mix| match mix.kind {
                    TrackKindView::Melodic { instrument, .. } => Some(instrument),
                    _ => None,
                })
                .ok_or("the lead track has no sound")?;
            let keys = PresetId("fm/electric-piano".to_owned());
            session.apply(Action::ApplyPreset { instrument: sound, preset: keys })?;
            writeln!(
                notes,
                "  their notes written onto a Lead track by Write the notes, its mono lead sound swapped for Electric Piano so it holds chords"
            )?;
        }
        Heard::ChordsTrack => {
            session.apply(Action::AddTrack { role: TrackRole::Chords })?;
            writeln!(notes, "  played by a Chords track")?;
        }
    }
    session.apply(Action::AddTrack { role: TrackRole::Bass })?;
    let bass = session
        .tracks()
        .into_iter()
        .find(|mix| mix.role == Some(TrackRole::Bass))
        .ok_or("no bass track")?
        .track;
    let offered = session.offers(OfferPlace::Bass { track: bass });
    take(&mut session, offered.first().ok_or("no bass line offered")?, notes)?;
    session.apply(Action::ShiftSongRepeats { row: 0, by: 1 })?;
    session.render()
}

pub fn render_chords(out: &Path) -> Result<String, Error> {
    fs::create_dir_all(out)?;
    let mut notes = String::new();
    for index in 0..PROGRESSIONS.len() {
        for (heard, name) in [(Heard::NotesWritten, "notes"), (Heard::ChordsTrack, "track")] {
            let wav = chord_song(index, heard, &mut notes)?;
            let path = out.join(format!("chords-{index}-{name}.wav"));
            fs::write(&path, wav)?;
            writeln!(notes, "  -> {}", path.display())?;
        }
    }
    fs::write(out.join("chords.txt"), &notes)?;
    Ok(notes)
}
