use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use lp_model::{Project, TrackId, validate_change};

use crate::kits::{self, Sound};

use crate::content::Content;
use crate::edit::{self, Recorded, Selection};
use crate::offers::Writing;
use crate::protocol::{Action, GestureId, Reason, TurnId};

const UNDO_DEPTH: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Gesture(GestureId),
    Taps(u32),
    Controller(u32),
    Take(u32),
    Turn(TurnId),
}

#[derive(Debug, Clone)]
pub(crate) enum Change {
    Action(Action, Selection),
    Recorded(Recorded),
    Renamed(String),
    Offer(Writing),
    OfferNotes(Writing, TrackId),
    Kit(TrackId, Arc<[Sound]>),
}

impl Change {
    fn apply(&self, content: &Content, project: &mut Project) -> Result<(), Reason> {
        match self {
            Self::Action(action, selection) => {
                edit::apply(content, project, &mut selection.clone(), action)
            }
            Self::Recorded(recorded) => edit::record(project, *recorded),
            Self::Offer(writing) => writing.apply(project),
            Self::OfferNotes(writing, track) => {
                let pattern = writing.pattern();
                writing.apply(project)?;
                let steps = writing.chord_steps().ok_or(Reason::InvalidDocument)?;
                crate::chords::write_notes(content, project, pattern, *track, Some(&steps))
            }
            Self::Renamed(name) => {
                project.meta.name.clone_from(name);
                Ok(())
            }
            Self::Kit(track, sounds) => kits::swap(content, project, *track, sounds),
        }
    }

    fn replaces(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (
                Self::Action(Action::SetParam { address: new, .. }, _),
                Self::Action(Action::SetParam { address: old, .. }, _),
            ) => new == old,
            (
                Self::Action(Action::SetTempo { .. }, _),
                Self::Action(Action::SetTempo { .. }, _),
            ) => true,
            (
                Self::Action(Action::SetInsertWet { chain: new, slot: at, .. }, _),
                Self::Action(Action::SetInsertWet { chain: old, slot: was, .. }, _),
            ) => (new, at) == (old, was),
            _ => false,
        }
    }
}

#[derive(Debug)]
struct Entry {
    before: Arc<Project>,
    group: Option<Group>,
    changes: Vec<Change>,
}

impl Entry {
    fn add(&mut self, change: Change) {
        match self.changes.last_mut() {
            Some(last) if change.replaces(last) => *last = change,
            _ => self.changes.push(change),
        }
    }

    fn replay(&self, content: &Content, doc: &Arc<Project>) -> Option<Arc<Project>> {
        let mut project = Project::clone(doc);
        for change in &self.changes {
            change.apply(content, &mut project).ok()?;
        }
        validate_change(doc, &project).ok()?;
        Some(Arc::new(project))
    }
}

#[derive(Debug)]
struct Undone {
    after: Arc<Project>,
    group: Option<Group>,
    changes: Vec<Change>,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    undo: VecDeque<Entry>,
    redo: Vec<Undone>,
    collapsing: BTreeMap<Group, u64>,
    forgotten: u64,
    forgotten_gestures: BTreeSet<GestureId>,
    cancelled: BTreeSet<GestureId>,
}

impl History {
    pub(crate) fn snapshots(&self) -> impl Iterator<Item = &Arc<Project>> {
        self.undo
            .iter()
            .map(|entry| &entry.before)
            .chain(self.redo.iter().map(|undone| &undone.after))
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub(crate) fn depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    pub(crate) fn is_cancelled(&self, gesture: Option<GestureId>) -> bool {
        gesture.is_some_and(|gesture| self.cancelled.contains(&gesture))
    }

    pub(crate) fn begin(&mut self, doc: &Arc<Project>, changed: bool, group: Option<Group>) {
        if group.is_none() {
            self.end_gestures();
        }
        self.collapsing.retain(|collapsing, _| {
            !matches!(collapsing, Group::Turn(_)) || group == Some(*collapsing)
        });
        if !changed {
            return;
        }
        self.redo.clear();
        if group.is_none_or(|group| !self.collapsing.contains_key(&group)) {
            self.push(Entry { before: Arc::clone(doc), group, changes: Vec::new() });
        }
    }

    pub(crate) fn record(
        &mut self,
        content: &Content,
        changed: bool,
        group: Option<Group>,
        change: &Change,
    ) {
        let began = match group {
            Some(group) => self.collapsing.get(&group).copied(),
            None => changed.then(|| self.number(self.undo.len().saturating_sub(1))),
        };
        let Some(began) = began else { return };
        for (position, entry) in self.undo.iter_mut().enumerate() {
            let number = numbered(self.forgotten, position);
            if number == began {
                entry.add(change.clone());
            } else if number > began {
                let mut project = Project::clone(&entry.before);
                let applied = change.apply(content, &mut project);
                if applied.is_ok() && validate_change(&entry.before, &project).is_ok() {
                    entry.before = Arc::new(project);
                }
            }
        }
    }

    pub(crate) fn undo(&mut self, doc: &Arc<Project>) -> Option<Arc<Project>> {
        let Entry { before, group, changes } = self.undo.pop_back()?;
        self.redo.push(Undone { after: Arc::clone(doc), group, changes });
        self.end_gestures();
        Some(before)
    }

    pub(crate) fn redo(&mut self, doc: &Arc<Project>) -> Option<Arc<Project>> {
        let Undone { after, group, changes } = self.redo.pop()?;
        self.undo.push_back(Entry { before: Arc::clone(doc), group, changes });
        self.end_gestures();
        Some(after)
    }

    pub(crate) fn cancel(
        &mut self,
        content: &Content,
        doc: &Arc<Project>,
        gesture: GestureId,
    ) -> Result<Option<Arc<Project>>, Reason> {
        if self.forgotten_gestures.contains(&gesture) {
            return Err(Reason::GestureEntangled);
        }
        let group = Some(Group::Gesture(gesture));
        let Some(first) = self.undo.iter().position(|entry| entry.group == group) else {
            self.cancelled.insert(gesture);
            return Ok(None);
        };
        let (befores, remaining) =
            self.without(content, doc, group, first).ok_or(Reason::GestureEntangled)?;
        self.remove(group, first, befores);
        self.redo.clear();
        self.cancelled.insert(gesture);
        Ok(Some(remaining))
    }

    fn without(
        &self,
        content: &Content,
        doc: &Arc<Project>,
        group: Option<Group>,
        first: usize,
    ) -> Option<(Vec<Arc<Project>>, Arc<Project>)> {
        let entries = || self.undo.iter().skip(first);
        let start = Arc::clone(&entries().next()?.before);
        if entries().all(|entry| entry.group == group) {
            return Some((Vec::new(), start));
        }
        let replayed =
            entries().try_fold(Arc::clone(&start), |doc, entry| entry.replay(content, &doc))?;
        if replayed != *doc {
            return None;
        }
        let mut now = start;
        let mut befores = Vec::new();
        for entry in entries().filter(|entry| entry.group != group) {
            let next = entry.replay(content, &now)?;
            befores.push(std::mem::replace(&mut now, next));
        }
        Some((befores, now))
    }

    fn remove(&mut self, group: Option<Group>, first: usize, befores: Vec<Arc<Project>>) {
        let mut moved = BTreeMap::new();
        let mut kept = VecDeque::with_capacity(self.undo.len());
        for (position, entry) in std::mem::take(&mut self.undo).into_iter().enumerate() {
            if entry.group != group {
                moved.insert(self.number(position), self.number(kept.len()));
                kept.push_back(entry);
            }
        }
        for (entry, before) in kept.iter_mut().skip(first).zip(befores) {
            entry.before = before;
        }
        self.undo = kept;
        self.collapsing = std::mem::take(&mut self.collapsing)
            .into_iter()
            .filter_map(|(group, entry)| Some((group, *moved.get(&entry)?)))
            .collect();
    }

    fn push(&mut self, entry: Entry) {
        if self.undo.len() == UNDO_DEPTH {
            if let Some(Group::Gesture(gesture)) =
                self.undo.pop_front().and_then(|forgotten| forgotten.group)
            {
                self.forgotten_gestures.insert(gesture);
            }
            self.forgotten += 1;
        }
        if let Some(group) = entry.group {
            self.collapsing.insert(group, self.number(self.undo.len()));
        }
        self.undo.push_back(entry);
    }

    fn end_gestures(&mut self) {
        let entries = self.number(self.undo.len());
        self.collapsing.retain(|group, entry| matches!(group, Group::Take(_)) && *entry < entries);
    }

    fn number(&self, position: usize) -> u64 {
        numbered(self.forgotten, position)
    }
}

fn numbered(forgotten: u64, position: usize) -> u64 {
    forgotten.saturating_add(u64::try_from(position).unwrap_or(u64::MAX))
}
