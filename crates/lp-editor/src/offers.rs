use std::sync::Arc;

use lp_model::{
    ChordEvent, Clip, Key, Meter, Note, Pattern, PatternId, Project, RowId, TrackId, TrackKind,
    limits,
};
use lp_theory::offer::{self, Ask, History, Idea, Offer, OfferId as IdeaId, Written};
use lp_theory::span::{self, ChordSpan};
use lp_theory::spelling;
use lp_theory::suggest::Range;

use crate::content::{Content, drum_text, drum_words, offer_text, technique_words};
use crate::edit::{self, Cell, Edit};
use crate::fills::{self, DrumDraft, PutHit};
use crate::patterns;
use crate::protocol::{
    Action, HitChange, OfferChord, OfferHit, OfferId, OfferLane, OfferNote, OfferPlace, OfferView,
    OfferWrites, Offers, Reason, Spice,
};
use crate::roles::{Role, rows_playing};

const COUNT: usize = 3;
const SLACK: usize = 3;
const BASS: Range = Range { low: 28, high: 52 };
const MELODY: Range = Range { low: 60, high: 84 };

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Writing {
    Chords { pattern: PatternId, bars: u8, chords: Vec<ChordEvent> },
    Notes { pattern: PatternId, track: TrackId, notes: Vec<(u16, Note)> },
    Key { pattern: PatternId, key: Key },
    Hits { pattern: PatternId, track: TrackId, put: Vec<PutHit>, remove: Vec<(RowId, u16)> },
}

impl Writing {
    pub(crate) fn plays_in_fills(&self) -> bool {
        matches!(self, Self::Hits { put, .. } if put.iter().any(|hit| hit.fill))
    }

    pub(crate) fn pattern(&self) -> PatternId {
        match self {
            Self::Chords { pattern, .. }
            | Self::Notes { pattern, .. }
            | Self::Key { pattern, .. }
            | Self::Hits { pattern, .. } => *pattern,
        }
    }

    pub(crate) fn chord_steps(&self) -> Option<Vec<u16>> {
        match self {
            Self::Chords { chords, .. } => Some(chords.iter().map(|chord| chord.step).collect()),
            Self::Notes { .. } | Self::Key { .. } | Self::Hits { .. } => None,
        }
    }

    pub(crate) fn apply(&self, project: &mut Project) -> Edit {
        match self {
            Self::Chords { pattern, bars, chords } => {
                let per_bar =
                    steps_per_bar(project.pattern(*pattern).ok_or(Reason::UnknownPattern)?)
                        .ok_or(Reason::OutOfRange)?;
                patterns::lengthen(project, *pattern, u16::from(*bars) * per_bar)?;
                let taken = project.pattern(*pattern).ok_or(Reason::UnknownPattern)?;
                if chords.iter().any(|new| taken.chords.iter().any(|old| old.step == new.step)) {
                    return Err(Reason::OutOfRange);
                }
                chords.iter().try_for_each(|chord| patterns::put_chord(project, *pattern, *chord))
            }
            Self::Notes { pattern, track, notes } => {
                for (step, note) in notes {
                    let cell =
                        Cell { pattern: *pattern, track: *track, row: RowId(0), step: *step };
                    if occupied(project, cell) {
                        return Err(Reason::OutOfRange);
                    }
                    edit::put_note(project, cell, *note)?;
                }
                Ok(())
            }
            Self::Key { pattern, key } => {
                let own = patterns::pattern_mut(project, *pattern)?;
                match &mut own.key {
                    Some(own) => *own = *key,
                    None => project.key = *key,
                }
                Ok(())
            }
            Self::Hits { pattern, track, put, remove } => {
                for (row, step) in remove {
                    let cell = Cell { pattern: *pattern, track: *track, row: *row, step: *step };
                    edit::remove_step(project, cell)?;
                }
                for hit in put {
                    let cell =
                        Cell { pattern: *pattern, track: *track, row: hit.row, step: hit.step };
                    if occupied(project, cell) {
                        continue;
                    }
                    edit::put_hit(project, cell, Some(hit.velocity))?;
                    let step = edit::existing_step(project, cell)?;
                    step.condition = fills::condition(*hit);
                    step.commands = fills::commands(*hit);
                }
                Ok(())
            }
        }
    }
}

fn occupied(project: &Project, cell: Cell) -> bool {
    edit::occupied(project, cell)
}

fn steps_per_bar(pattern: &Pattern) -> Option<u16> {
    u16::try_from(pattern.meter.steps_per_bar(ChordEvent::STEP)?).ok()
}

fn spice(spice: offer::Spice) -> Spice {
    match spice {
        offer::Spice::Safe => Spice::Safe,
        offer::Spice::Warm => Spice::Warm,
        offer::Spice::Bold => Spice::Bold,
        offer::Spice::Surprising => Spice::Surprising,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Inputs {
    key: Key,
    meter: Meter,
    bars: u8,
    chords: Vec<ChordEvent>,
    clip: Option<Arc<Clip>>,
    onsets: Vec<u32>,
    rows: Vec<(Role, String)>,
}

#[derive(Debug, Clone)]
struct Shown {
    view: OfferView,
    writing: Writing,
    idea: u64,
}

#[derive(Debug)]
struct Lane {
    pattern: PatternId,
    place: OfferPlace,
    inputs: Option<Inputs>,
    draws: u32,
    history: History,
    drums_seen: Vec<u64>,
    shown: Vec<Shown>,
}

#[derive(Debug, Default)]
pub(crate) struct Offering {
    lanes: Vec<Lane>,
    next: u32,
    salt: u32,
    view: Option<Arc<Offers>>,
}

fn key_of(project: &Project, pattern: &Pattern) -> Key {
    pattern.key.unwrap_or(project.key)
}

fn track_clip<'a>(
    project: &'a Project,
    pattern: &Pattern,
    track: TrackId,
) -> Option<&'a Arc<Clip>> {
    project.clip(pattern.clips.get(track.index()).copied().flatten()?)
}

fn places(project: &Project) -> Vec<OfferPlace> {
    let mut places = vec![OfferPlace::Chords, OfferPlace::Scale];
    for (index, track) in project.tracks.iter().enumerate() {
        let Some(id) = TrackId::from_index(index) else { continue };
        match track.kind {
            TrackKind::Melodic { line: None, .. } => {
                places.extend([OfferPlace::Bass { track: id }, OfferPlace::Melody { track: id }]);
            }
            TrackKind::Melodic { line: Some(lp_model::Line::Bass), .. } => {
                places.push(OfferPlace::Bass { track: id });
            }
            TrackKind::Melodic { line: Some(lp_model::Line::Lead), .. } => {
                places.push(OfferPlace::Melody { track: id });
            }
            TrackKind::Kit { .. } => places.push(OfferPlace::Drums { track: id }),
            TrackKind::Empty | TrackKind::Chords { .. } => {}
        }
    }
    places
}

fn onsets(content: &Content, project: &Project, pattern: &Pattern, roles: &[Role]) -> Vec<u32> {
    let length = pattern.length_ticks();
    let mut ticks: Vec<u32> = Vec::new();
    for (index, track) in project.tracks.iter().enumerate() {
        let Some(id) = TrackId::from_index(index) else { continue };
        if !matches!(track.kind, TrackKind::Kit { .. }) {
            continue;
        }
        let Some(clip) = track_clip(project, pattern, id) else { continue };
        let lap = clip.steps_in(pattern) * u32::from(clip.step.ticks());
        let playing = rows_playing(content, project, id);
        for (lane, role) in clip.lanes.iter().zip(playing) {
            if !roles.contains(&role) || lap == 0 {
                continue;
            }
            for step in lane.keys() {
                let first = u32::from(*step) * u32::from(clip.step.ticks());
                ticks.extend((first..length).step_by(usize::try_from(lap).unwrap_or(usize::MAX)));
            }
        }
    }
    ticks.sort_unstable();
    ticks.dedup();
    ticks
}

fn inputs(content: &Content, project: &Project, pattern: &Pattern, place: OfferPlace) -> Inputs {
    let base = Inputs {
        key: key_of(project, pattern),
        meter: pattern.meter.clone(),
        bars: pattern.bars,
        chords: pattern.chords.clone(),
        clip: None,
        onsets: Vec::new(),
        rows: Vec::new(),
    };
    match place {
        OfferPlace::Chords | OfferPlace::Scale => base,
        OfferPlace::Bass { track } => Inputs {
            clip: track_clip(project, pattern, track).cloned(),
            onsets: onsets(content, project, pattern, &[Role::Kick]),
            ..base
        },
        OfferPlace::Melody { track } => Inputs {
            clip: track_clip(project, pattern, track).cloned(),
            onsets: onsets(content, project, pattern, &[Role::Kick, Role::Snare, Role::Clap]),
            ..base
        },
        OfferPlace::Drums { track } => {
            let names = match project.track(track).map(|track| &track.kind) {
                Some(TrackKind::Kit { rows }) => rows.iter().map(|row| row.name.clone()).collect(),
                _ => Vec::new(),
            };
            let roles = rows_playing(content, project, track);
            Inputs {
                chords: Vec::new(),
                clip: track_clip(project, pattern, track).cloned(),
                rows: roles.into_iter().zip(names).collect(),
                ..base
            }
        }
    }
}

fn mix(parts: &[u32]) -> u32 {
    let hash = parts
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    hash ^ (hash >> 16)
}

fn place_code(place: OfferPlace) -> [u32; 2] {
    match place {
        OfferPlace::Chords => [0, 0],
        OfferPlace::Scale => [1, 0],
        OfferPlace::Bass { track } => [2, u32::from(track.0)],
        OfferPlace::Melody { track } => [3, u32::from(track.0)],
        OfferPlace::Drums { track } => [4, u32::from(track.0)],
    }
}

fn is_crowded(project: &Project, pattern: &Pattern, lane: &OfferLane) -> bool {
    let (OfferPlace::Bass { track } | OfferPlace::Melody { track }) = lane.place else {
        return false;
    };
    let written = track_clip(project, pattern, track)
        .is_some_and(|clip| clip.lanes.iter().any(|steps| !steps.is_empty()));
    lane.offers.is_empty() && written && !pattern.chords.is_empty()
}

fn chord_writing(
    id: PatternId,
    project: &Project,
    pattern: &Pattern,
    idea: &Idea,
) -> Option<Writing> {
    let chords = idea.chords();
    let count = u16::try_from(chords.len()).ok().filter(|count| *count > 0)?;
    let per_bar = steps_per_bar(pattern)?;
    let (first, bars_each) = match idea {
        Idea::Progression(_) => {
            let bars = u16::from(pattern.bars);
            (0, if bars.is_multiple_of(count) { bars / count } else { 1 })
        }
        _ => (pattern.chords.last().map(|last| last.step / per_bar + 1)?, 1),
    };
    let needed = first + count * bars_each;
    let bars = u8::try_from(needed.max(u16::from(pattern.bars))).ok()?;
    let fits = u32::from(bars) * u32::from(per_bar) <= u32::from(limits::STEPS)
        && patterns::fits(project, pattern, bars);
    if !fits {
        return None;
    }
    let events = chords
        .iter()
        .zip(0_u16..)
        .map(|(chord, index)| chord.at_step((first + index * bars_each) * per_bar))
        .collect();
    Some(Writing::Chords { pattern: id, bars, chords: events })
}

struct Line {
    tick: u32,
    gate: u32,
    velocity: u8,
    pitch: u8,
}

fn notes_writing(
    project: &Project,
    (id, pattern): (PatternId, &Pattern),
    track: TrackId,
    played: impl Iterator<Item = Line>,
) -> Option<Writing> {
    let fresh = edit::new_clip(project, track);
    let clip = track_clip(project, pattern, track).map_or(&fresh, Arc::as_ref);
    let step_ticks = u32::from(clip.step.ticks());
    let steps = clip.steps_in(pattern).min(u32::from(limits::STEPS));
    let lane = clip.lanes.first();
    let mut notes: Vec<(u16, Note)> = Vec::new();
    for Line { tick, gate, velocity, pitch } in played {
        let step = (tick + step_ticks / 2) / step_ticks;
        let offset = i64::from(tick) - i64::from(step * step_ticks);
        let Ok(at) = u16::try_from(step) else { continue };
        if lane.is_some_and(|lane| lane.contains_key(&at)) {
            return None;
        }
        if step >= steps || notes.iter().any(|(known, _)| *known == at) {
            continue;
        }
        let note = Note {
            pitch: pitch.min(limits::MIDI_MAX),
            velocity: velocity.clamp(1, limits::MIDI_MAX),
            gate_ticks: gate.clamp(1, limits::GATE_TICKS),
            offset_ticks: i16::try_from(offset).ok()?,
        };
        notes.push((at, note));
    }
    (!notes.is_empty()).then_some(Writing::Notes { pattern: id, track, notes })
}

fn writes(
    content: &Content,
    project: &Project,
    key: Key,
    writing: &Writing,
) -> (OfferWrites, String) {
    match writing {
        Writing::Chords { chords, bars, .. } => {
            let pads = lp_theory::palette::pads(key);
            let named: Vec<OfferChord> = chords
                .iter()
                .map(|event| {
                    let chord = lp_theory::chord::Chord::from(*event);
                    let pad = pads.iter().position(|pad| pad.chord == chord);
                    OfferChord {
                        step: event.step,
                        name: chord.name(key),
                        pad: pad.and_then(|at| u8::try_from(at).ok()),
                        guide: crate::chords::guide(content, key, chord),
                    }
                })
                .collect();
            let summary =
                named.iter().map(|chord| chord.name.as_str()).collect::<Vec<_>>().join("  ");
            (OfferWrites::Chords { chords: named, bars: *bars }, summary)
        }
        Writing::Notes { track, notes, .. } => {
            let mut names: Vec<String> = Vec::new();
            for (_, note) in notes {
                let class = lp_model::PitchClass::of(note.pitch);
                let octave = i32::from(note.pitch / 12) - 1;
                let name = format!("{}{octave}", spelling::note_name(key, class));
                if names.last() != Some(&name) {
                    names.push(name);
                }
            }
            let summary = names.iter().take(6).cloned().collect::<Vec<_>>().join(" ");
            let notes = notes
                .iter()
                .map(|(step, note)| OfferNote {
                    step: *step,
                    pitch: note.pitch,
                    velocity: note.velocity,
                    gate_ticks: note.gate_ticks,
                })
                .collect();
            (OfferWrites::Notes { track: *track, notes }, summary)
        }
        Writing::Key { key, .. } => {
            let tonic = spelling::note_name(*key, key.tonic);
            let name = format!("{tonic} {}", content.scale_name(key.scale).to_lowercase());
            (OfferWrites::Key { key: *key, name: name.clone() }, name)
        }
        Writing::Hits { track, put, remove, pattern } => {
            let velocity_of = |row: RowId, step: u16| {
                let cell = Cell { pattern: *pattern, track: *track, row, step };
                edit::clip_at(project, cell)
                    .ok()
                    .flatten()
                    .and_then(|id| project.clip(id))
                    .and_then(|clip| clip.lanes.get(row.index())?.get(&step))
                    .and_then(|hit| hit.notes.first())
                    .map_or(0, |note| note.velocity)
            };
            let mut hits: Vec<OfferHit> = put
                .iter()
                .map(|hit| OfferHit {
                    row: hit.row,
                    step: hit.step,
                    velocity: hit.velocity,
                    change: if hit.fill { HitChange::AddedForFills } else { HitChange::Added },
                })
                .collect();
            hits.extend(remove.iter().map(|(row, step)| OfferHit {
                row: *row,
                step: *step,
                velocity: velocity_of(*row, *step),
                change: HitChange::Removed,
            }));
            let rows: Vec<RowId> = {
                let mut rows: Vec<RowId> = hits.iter().map(|hit| hit.row).collect();
                rows.sort_unstable();
                rows.dedup();
                rows
            };
            let names = match project.track(*track).map(|track| &track.kind) {
                Some(TrackKind::Kit { rows: kit }) => rows
                    .iter()
                    .filter_map(|row| kit.get(row.index()).map(|row| row.name.clone()))
                    .collect::<Vec<_>>(),
                _ => Vec::new(),
            };
            (OfferWrites::Hits { track: *track, hits }, names.join(", "))
        }
    }
}

struct Context<'a> {
    content: &'a Content,
    project: &'a Project,
    id: PatternId,
    pattern: &'a Pattern,
}

fn theory_writing(here: &Context, place: OfferPlace, offer: &Offer) -> Option<Writing> {
    let Context { project, id, pattern, .. } = *here;
    match (&offer.idea, place) {
        (Idea::Next(_) | Idea::Continuation(_) | Idea::Progression(_), _) => {
            chord_writing(id, project, pattern, &offer.idea)
        }
        (Idea::Bass(notes), OfferPlace::Bass { track }) => notes_writing(
            project,
            (id, pattern),
            track,
            notes.iter().map(|note| Line {
                tick: note.tick,
                gate: note.gate,
                velocity: note.velocity,
                pitch: note.pitch,
            }),
        ),
        (Idea::Melody(notes), OfferPlace::Melody { track }) => notes_writing(
            project,
            (id, pattern),
            track,
            notes.iter().map(|note| Line {
                tick: note.tick,
                gate: note.gate,
                velocity: note.velocity,
                pitch: note.pitch,
            }),
        ),
        (Idea::Scale(key), _) => Some(Writing::Key { pattern: id, key: *key }),
        _ => None,
    }
}

fn theory_offers(here: &Context, place: OfferPlace, ask: &Ask) -> Vec<Offer> {
    let Context { project, pattern, .. } = *here;
    let spans: Vec<ChordSpan> = span::from_events(&pattern.chords, pattern.length_ticks());
    let lane_onsets = match place {
        OfferPlace::Bass { .. } => onsets(here.content, project, pattern, &[Role::Kick]),
        OfferPlace::Melody { .. } => {
            onsets(here.content, project, pattern, &[Role::Kick, Role::Snare, Role::Clap])
        }
        _ => Vec::new(),
    };
    let written = Written {
        key: key_of(project, pattern),
        spans: &spans,
        meter: &pattern.meter,
        onsets: &lane_onsets,
    };
    match place {
        OfferPlace::Chords => offer::chord_offers(&written, ask),
        OfferPlace::Scale => offer::scale_offers(&written, ask),
        OfferPlace::Bass { .. } => offer::bass_offers(&written, BASS, ask),
        OfferPlace::Melody { .. } => offer::melody_offers(&written, MELODY, ask),
        OfferPlace::Drums { .. } => Vec::new(),
    }
}

fn draw_drums(pool: Vec<DrumDraft>, seen: &[u64], drawn_with: u32) -> Vec<DrumDraft> {
    let mut rng = lp_theory::rng::Rng::new(drawn_with);
    let (mut fresh, mut old): (Vec<DrumDraft>, Vec<DrumDraft>) =
        pool.into_iter().partition(|draft| !seen.contains(&draft.key()));
    let mut picked: Vec<DrumDraft> = Vec::new();
    while picked.len() < COUNT && !fresh.is_empty() {
        let new_idea = |draft: &DrumDraft| picked.iter().all(|known| known.idea() != draft.idea());
        let new_spice = |draft: &DrumDraft| {
            picked.iter().all(|known| known.idea().spice() != draft.idea().spice())
        };
        let choose = |keep: &dyn Fn(&DrumDraft) -> bool| -> Vec<usize> {
            fresh.iter().enumerate().filter(|(_, draft)| keep(draft)).map(|(at, _)| at).collect()
        };
        let allowed = [choose(&|draft| new_idea(draft) && new_spice(draft)), choose(&new_idea)]
            .into_iter()
            .find(|allowed| !allowed.is_empty())
            .unwrap_or_default();
        let Some(at) = rng.pick(&allowed) else { break };
        picked.push(fresh.remove(at));
    }
    old.sort_by_key(|draft| seen.iter().rposition(|key| *key == draft.key()));
    for draft in old {
        if picked.len() >= COUNT {
            break;
        }
        if picked.iter().all(|known| known.idea() != draft.idea()) {
            picked.push(draft);
        }
    }
    picked
}

impl Offering {
    pub(crate) fn new(salt: u32) -> Self {
        Self { salt, ..Self::default() }
    }

    pub(crate) fn view(&self) -> Option<Arc<Offers>> {
        self.view.clone()
    }

    pub(crate) fn refresh(&mut self, content: &Content, project: &Project, id: PatternId) {
        let Some(pattern) = project.pattern(id) else {
            self.view = None;
            return;
        };
        let here = Context { content, project, id, pattern };
        let places = places(project);
        for place in &places {
            let wanted = inputs(content, project, pattern, *place);
            let lane = self.lane(id, *place);
            if self.lanes.get(lane).and_then(|lane| lane.inputs.as_ref()) != Some(&wanted) {
                if let Some(lane) = self.lanes.get_mut(lane) {
                    lane.inputs = Some(wanted);
                }
                self.draw(&here, lane);
            }
        }
        let lanes: Vec<OfferLane> = places
            .iter()
            .map(|place| OfferLane {
                place: *place,
                crowded: false,
                offers: self
                    .lanes
                    .iter()
                    .find(|lane| lane.pattern == id && lane.place == *place)
                    .map_or_else(Vec::new, |lane| {
                        lane.shown.iter().map(|shown| shown.view.clone()).collect()
                    }),
            })
            .collect();
        let lanes = lanes
            .into_iter()
            .map(|lane| OfferLane { crowded: is_crowded(project, pattern, &lane), ..lane })
            .collect();
        let offers = Offers { pattern: id, lanes };
        if self.view.as_deref() != Some(&offers) {
            self.view = Some(Arc::new(offers));
        }
    }

    pub(crate) fn more(
        &mut self,
        content: &Content,
        project: &Project,
        id: PatternId,
        place: OfferPlace,
    ) -> Result<(), Reason> {
        let pattern = project.pattern(id).ok_or(Reason::UnknownPattern)?;
        if !places(project).contains(&place) {
            return Err(Reason::UnknownOffer);
        }
        let here = Context { content, project, id, pattern };
        let lane = self.lane(id, place);
        self.draw(&here, lane);
        self.refresh(content, project, id);
        Ok(())
    }

    pub(crate) fn writing(
        &self,
        id: PatternId,
        place: OfferPlace,
        offer: OfferId,
    ) -> Result<Writing, Reason> {
        self.lanes
            .iter()
            .filter(|lane| lane.pattern == id && lane.place == place)
            .flat_map(|lane| &lane.shown)
            .find(|shown| shown.view.offer == offer)
            .map(|shown| shown.writing.clone())
            .ok_or(Reason::UnknownOffer)
    }

    pub(crate) fn taken(&mut self, id: PatternId, place: OfferPlace, offer: OfferId) {
        let lane = self.lanes.iter_mut().find(|lane| lane.pattern == id && lane.place == place);
        if let Some(lane) = lane
            && let Some(shown) = lane.shown.iter().find(|shown| shown.view.offer == offer)
        {
            lane.history.take(IdeaId(shown.idea));
        }
    }

    fn lane(&mut self, pattern: PatternId, place: OfferPlace) -> usize {
        if let Some(at) =
            self.lanes.iter().position(|lane| lane.pattern == pattern && lane.place == place)
        {
            return at;
        }
        self.lanes.push(Lane {
            pattern,
            place,
            inputs: None,
            draws: 0,
            history: History::default(),
            drums_seen: Vec::new(),
            shown: Vec::new(),
        });
        self.lanes.len() - 1
    }

    fn draw(&mut self, here: &Context, at: usize) {
        let Some(lane) = self.lanes.get_mut(at) else { return };
        let [kind, track] = place_code(lane.place);
        let seed =
            mix(&[here.project.seed, self.salt, u32::from(here.id.0), kind, track, lane.draws]);
        lane.draws = lane.draws.wrapping_add(1);
        let key = key_of(here.project, here.pattern);
        let place = lane.place;
        let mut drafted: Vec<(Writing, u64, &'static str, &'static str, Spice, String)> =
            Vec::new();
        if let OfferPlace::Drums { track } = place {
            let pool = fills::ideas(here.content, here.project, here.pattern, track);
            for draft in draw_drums(pool, &lane.drums_seen, seed) {
                let words = drum_words(draft.idea());
                let reason = draft.fill(drum_text(draft.text));
                let writing = Writing::Hits {
                    pattern: here.id,
                    track,
                    put: draft.put.clone(),
                    remove: draft.remove.clone(),
                };
                lane.drums_seen.push(draft.key());
                drafted.push((
                    writing,
                    draft.key(),
                    words.name,
                    words.plain,
                    draft.idea().spice(),
                    reason,
                ));
            }
        } else {
            let ask = Ask { count: COUNT + SLACK, seed, history: &lane.history, style: None };
            let offers = theory_offers(here, place, &ask);
            let mut kept: Vec<Offer> = Vec::new();
            for offer in offers {
                if kept.len() == COUNT {
                    break;
                }
                let Some(writing) = theory_writing(here, place, &offer) else { continue };
                let words = technique_words(offer.technique);
                let reason = offer.reason.fill(offer_text(offer.reason.key), key);
                drafted.push((
                    writing,
                    offer.id.0,
                    words.name,
                    words.plain,
                    spice(offer.spice),
                    reason,
                ));
                kept.push(offer);
            }
            lane.history.show(&kept);
        }
        let mut shown = Vec::new();
        for (writing, idea, name, plain, spice, reason) in drafted {
            self.next = self.next.wrapping_add(1);
            let offer = OfferId(self.next);
            let (writes, summary) = writes(here.content, here.project, key, &writing);
            let view = OfferView {
                offer,
                technique: name.to_owned(),
                plain: plain.to_owned(),
                spice,
                reason,
                summary,
                writes,
                action: Action::TakeOffer { place, offer },
            };
            shown.push(Shown { view, writing, idea });
        }
        if let Some(lane) = self.lanes.get_mut(at) {
            lane.shown = shown;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lp_theory::offer::{OfferText, Technique};

    fn placeholders(text: &str) -> Vec<String> {
        text.split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}'))
            .map(|(name, _)| name.to_owned())
            .collect()
    }

    #[test]
    fn every_technique_and_reason_has_words_naming_only_the_facts_it_is_given() {
        for technique in Technique::ALL {
            let words = technique_words(technique);
            assert!(!words.name.is_empty() && !words.plain.is_empty(), "{technique:?}");
        }
        for text in OfferText::ALL {
            let given: Vec<String> = text.slots().iter().map(ToString::to_string).collect();
            for name in placeholders(offer_text(text)) {
                assert!(given.contains(&name), "{text:?} names {name}");
            }
        }
        for text in fills::DrumText::ALL {
            let given: Vec<&str> = text.slots().iter().map(|slot| slot.name()).collect();
            let named = placeholders(drum_text(*text));
            for name in &named {
                assert!(given.contains(&name.as_str()), "{text:?} names {name}");
            }
            assert_ne!(drum_words(text.idea()).plain, "");
        }
    }

    #[test]
    fn the_words_for_offers_are_all_there() {
        let content = Content::load();
        assert_eq!(content.errors(), &[]);
        let words = content.catalog().offer_words;
        let all = [
            &words.more,
            &words.keep,
            &words.fills,
            &words.crowded,
            &words.spice.safe,
            &words.spice.warm,
            &words.spice.bold,
            &words.spice.surprising,
            &words.open.chords,
            &words.open.scale,
            &words.open.bass,
            &words.open.melody,
            &words.open.drums,
            &words.titles.chords,
            &words.titles.scale,
            &words.titles.bass,
            &words.titles.melody,
            &words.titles.drums,
            &words.waiting.chords,
            &words.waiting.scale,
            &words.waiting.bass,
            &words.waiting.melody,
            &words.waiting.drums,
        ];
        assert!(all.iter().all(|text| !text.trim().is_empty()));
    }

    #[test]
    fn a_progression_for_a_blank_one_bar_lane_takes_a_bar_per_chord() {
        let content = Content::load();
        let song = content.new_song();
        let pattern = song.pattern(PatternId(0)).expect("a pattern");
        let chords = vec![
            lp_theory::chord::Chord::new(
                lp_model::PitchClass::C,
                lp_model::ChordQuality::Major
            );
            4
        ];
        let writing = chord_writing(PatternId(0), &song, pattern, &Idea::Progression(chords));
        let Some(Writing::Chords { bars, chords, .. }) = writing else { panic!("{writing:?}") };
        assert_eq!(bars, 4);
        assert_eq!(chords.iter().map(|chord| chord.step).collect::<Vec<_>>(), [0, 16, 32, 48]);
    }
}
