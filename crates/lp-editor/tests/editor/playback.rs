use lp_editor::protocol::{Action, Event, Fill, Reason, SongId};
use lp_engine::command::{self as cmd, Command};
use lp_model::{RowId, TrackId};

use crate::support::Rig;

fn fill_sent(commands: &[Command]) -> Vec<u8> {
    let fills = commands.iter().filter_map(|command| match command {
        Command::SetFill(fill) => Some(fill.held),
        _ => None,
    });
    fills.collect()
}

fn fill_shown(events: &[Event]) -> Option<Fill> {
    events.iter().find_map(|event| match event {
        Event::Transport(transport) => Some(transport.fill),
        _ => None,
    })
}

#[test]
fn holding_fill_reaches_the_engine_and_the_screen_and_is_let_go_with_the_song() {
    let mut rig = Rig::with_house_stored();
    rig.act(Action::EngineReady);
    assert_eq!(rig.rejection(Action::SetFill { held: true }), Some(Reason::NoSongOpen));
    rig.act(Action::OpenSong { song: SongId(1) });
    let (events, commands) = rig.act(Action::SetFill { held: true });
    assert_eq!((fill_shown(&events), fill_sent(&commands)), (Some(Fill::Held), vec![1]));
    assert_eq!(
        fill_sent(&rig.commands(Action::SetFill { held: true })),
        Vec::<u8>::new(),
        "already held"
    );
    let (events, commands) = rig.act(Action::CloseSong);
    assert_eq!((fill_shown(&events), fill_sent(&commands)), (Some(Fill::Released), vec![0]));
}

#[test]
fn every_step_is_sent_with_its_place_and_its_notes_and_locks_once() {
    let mut rig = Rig::house();
    let put = Action::PutStep {
        track: TrackId(0),
        row: RowId(1),
        step: 3,
        velocity: None,
        gesture_id: None,
    };
    let commands = rig.commands(put);
    let begun = commands.iter().position(|command| matches!(command, Command::ClipBegin(_)));
    let clip = &commands[begun.expect("the clip is sent again")..];
    let steps = clip.iter().filter(|command| matches!(command, Command::ClipStep(_))).count();
    let notes = clip.iter().filter(|command| matches!(command, Command::ClipNote(_))).count();
    assert_eq!(steps, notes, "a kit step holds one note");
    let new_step = cmd::ClipStep {
        lane: cmd::RowId(1),
        tick: 3 * 240,
        length: 240,
        probability: 100,
        condition: cmd::Condition::Always,
    };
    let at = clip.iter().position(|command| *command == Command::ClipStep(new_step));
    let at = at.expect("the new step is sent");
    assert!(
        matches!(clip[at + 1], Command::ClipNote(note) if note.lane == cmd::RowId(1) && note.tick == 720)
    );
}
