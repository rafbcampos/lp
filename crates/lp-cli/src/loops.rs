use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use lp_editor::Entropy;
use lp_editor::protocol::{Action, LoopView, TrackKindView};

use crate::Error;
use crate::offers::{Host, Session};

const LAPS: i8 = 4;

fn wanted(genres: &[&str], known: &LoopView) -> bool {
    let genre = known.template.0.split('/').next().unwrap_or_default();
    genres.is_empty() || genres.contains(&genre)
}

fn render(known: &LoopView) -> Result<Vec<u8>, Error> {
    let mut session = Session::new(Host::default(), Entropy(0));
    session.apply(Action::NewSong)?;
    let kit = session
        .tracks()
        .into_iter()
        .find(|mix| matches!(mix.kind, TrackKindView::Kit { .. }))
        .ok_or("a new song has no kit")?
        .track;
    session.apply(Action::ApplyPatternTemplate { template: known.template.clone(), track: kit })?;
    session.apply(Action::ShiftSongRepeats { row: 0, by: LAPS - 1 })?;
    session.render()
}

pub fn render_all(out: &Path, genres: &[&str]) -> Result<String, Error> {
    fs::create_dir_all(out)?;
    let catalog = Session::new(Host::default(), Entropy(0)).catalog().ok_or("no catalog")?;
    let mut notes = String::new();
    for group in &catalog.drum_loops {
        for known in group.loops.iter().filter(|known| wanted(genres, known)) {
            let path = out.join(format!("{}.wav", known.template.0.replace('/', "-")));
            fs::write(&path, render(known)?)?;
            writeln!(
                notes,
                "{} / {} ({}), {LAPS} laps -> {}",
                group.genre,
                known.name,
                known.kind,
                path.display()
            )?;
        }
    }
    fs::write(out.join("loops.txt"), &notes)?;
    Ok(notes)
}
