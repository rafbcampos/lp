use lp_model::{PatternId, Project, RowId, Track, TrackId, TrackKind};

use crate::content;
use crate::protocol::{ChainAddress, InsertAt, Reason, SynthPage, View};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Implied {
    pub(crate) focus: Option<TrackId>,
    pub(crate) song_row: Option<u16>,
    pub(crate) insert: Option<InsertAt>,
}

fn used(project: &Project, track: TrackId) -> Result<&Track, Reason> {
    project.track(track).filter(|track| track.kind != TrackKind::Empty).ok_or(Reason::UnknownTrack)
}

fn focused(track: TrackId) -> Implied {
    Implied { focus: Some(track), ..Implied::default() }
}

fn chain(project: &Project, chain: ChainAddress) -> Result<(usize, Implied), Reason> {
    match chain {
        ChainAddress::Track { track } => Ok((used(project, track)?.inserts.len(), focused(track))),
        ChainAddress::Bus { bus } => {
            let found = project.buses.get(usize::from(bus)).ok_or(Reason::UnknownBus)?;
            Ok((found.inserts.len(), Implied::default()))
        }
        ChainAddress::Master => Ok((project.master.inserts.len(), Implied::default())),
    }
}

fn synth(project: &Project, track: TrackId, row: RowId, page: &SynthPage) -> Result<(), Reason> {
    let instrument = used(project, track)?.instrument(row.index()).ok_or(Reason::UnknownRow)?;
    let instrument = project.instrument(instrument).ok_or(Reason::UnknownInstrument)?;
    match page {
        SynthPage::Main => Ok(()),
        SynthPage::Named { name, part } => {
            let known = content::has_page(&instrument.source.module, name, part.unwrap_or(0));
            known.then_some(()).ok_or(Reason::UnknownPage)
        }
        SynthPage::Slot { slot } => {
            let filled = instrument.slots.get(usize::from(*slot)).is_some_and(Option::is_some);
            filled.then_some(()).ok_or(Reason::UnknownSlot)
        }
    }
}

pub(crate) fn implied(
    project: Option<&Project>,
    pattern: PatternId,
    view: &View,
) -> Result<Implied, Reason> {
    let Some(project) = project else {
        return if *view == View::Home { Ok(Implied::default()) } else { Err(Reason::NoSongOpen) };
    };
    match view {
        View::Home => Err(Reason::SongOpen),
        View::Overview => Ok(Implied::default()),
        View::KitEditor { track } => match used(project, *track)?.kind {
            TrackKind::Kit { .. } => Ok(focused(*track)),
            TrackKind::Melodic { .. } | TrackKind::Chords { .. } | TrackKind::Empty => {
                Err(Reason::WrongTrackKind)
            }
        },
        View::PitchEditor { track } => match used(project, *track)?.kind {
            TrackKind::Melodic { .. } => Ok(focused(*track)),
            TrackKind::Kit { .. } | TrackKind::Chords { .. } | TrackKind::Empty => {
                Err(Reason::WrongTrackKind)
            }
        },
        View::Chord { step } => {
            let chords = project.pattern(pattern).map_or(&[][..], |pattern| &pattern.chords[..]);
            let found = chords.iter().any(|chord| chord.step == *step);
            found.then(Implied::default).ok_or(Reason::UnknownChord)
        }
        View::Section { row } => {
            let found = usize::from(*row) < project.song.len();
            found
                .then_some(Implied { song_row: Some(*row), ..Implied::default() })
                .ok_or(Reason::UnknownSongRow)
        }
        View::Synth { track, row, page } => {
            synth(project, *track, *row, page)?;
            Ok(focused(*track))
        }
        View::Effects { track } => used(project, *track).map(|_| focused(*track)),
        View::Effect { chain: address, slot } => {
            let (inserts, implied) = chain(project, *address)?;
            let insert = Some(InsertAt { chain: *address, slot: *slot });
            (usize::from(*slot) < inserts)
                .then_some(Implied { insert, ..implied })
                .ok_or(Reason::UnknownInsert)
        }
        View::Eq { chain: address } => chain(project, *address).map(|(_, implied)| implied),
    }
}
