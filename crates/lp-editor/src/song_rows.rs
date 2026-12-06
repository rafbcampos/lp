use lp_model::{PatternId, Project, SongRow, TrackId, TrackKind, limits};

use crate::edit::Edit;
use crate::protocol::{Limit, Reason};

fn row(pattern: PatternId) -> SongRow {
    SongRow { pattern, repeats: 1, muted_tracks: 0, transpose: 0, fill: false }
}

fn row_mut(project: &mut Project, row: u16) -> Result<&mut SongRow, Reason> {
    project.song.get_mut(usize::from(row)).ok_or(Reason::UnknownSongRow)
}

fn insert(project: &mut Project, at: usize, row: SongRow) -> Edit {
    if at > project.song.len() {
        return Err(Reason::OutOfRange);
    }
    if project.song.len() >= limits::SONG_ROWS {
        return Err(Reason::LimitReached { limit: Limit::SongRows });
    }
    project.song.insert(at, row);
    Ok(())
}

pub(crate) fn add_row(project: &mut Project, pattern: PatternId, at: u16) -> Edit {
    project.pattern(pattern).ok_or(Reason::UnknownPattern)?;
    insert(project, usize::from(at), row(pattern))
}

pub(crate) fn duplicate_row(project: &mut Project, at: u16) -> Edit {
    let copy = *row_mut(project, at)?;
    insert(project, usize::from(at) + 1, copy)
}

pub(crate) fn remove_row(project: &mut Project, at: u16) -> Edit {
    row_mut(project, at)?;
    if project.song.len() < 2 {
        return Err(Reason::OutOfRange);
    }
    project.song.remove(usize::from(at));
    Ok(())
}

pub(crate) fn shift_repeats(project: &mut Project, at: u16, by: i8) -> Edit {
    let row = row_mut(project, at)?;
    let repeats = row.repeats.checked_add_signed(by).filter(|repeats| *repeats > 0);
    row.repeats = repeats.ok_or(Reason::OutOfRange)?;
    Ok(())
}

pub(crate) fn toggle_mute(project: &mut Project, at: u16, track: TrackId) -> Edit {
    let used = project.track(track).is_some_and(|track| track.kind != TrackKind::Empty);
    if !used {
        return Err(Reason::UnknownTrack);
    }
    row_mut(project, at)?.muted_tracks ^= 1 << track.0;
    Ok(())
}
