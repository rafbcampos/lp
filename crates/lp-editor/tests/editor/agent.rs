use std::sync::Arc;

use lp_editor::agent::is_news;
use lp_editor::contract::Reach;
use lp_editor::protocol::{
    Action, ActionKind, Answer, Approval, ChainAddress, Event, GestureId, InsertAt, Reason,
    Rejected, RequestId, SongId, SynthPage, TurnId, View,
};
use lp_engine::command::Command;
use lp_model::{Project, RowId, TrackId};

use crate::support::{Rig, rejection};

const DRUMS: TrackId = TrackId(0);
const BASS: TrackId = TrackId(1);
const KICK: RowId = RowId(0);
const HOUSE: SongId = SongId(1);
const SPARE: SongId = SongId(2);

fn by_agent(turn: u32, action: Action) -> Action {
    Action::ByAgent { turn: TurnId(turn), action: Box::new(action) }
}

fn kick(step: u16) -> Action {
    Action::PutStep { track: DRUMS, row: KICK, step, velocity: None, gesture_id: None }
}

fn clear(step: u16) -> Action {
    Action::ClearStep { track: DRUMS, row: KICK, step, gesture_id: None }
}

fn doc(rig: &Rig) -> Arc<Project> {
    rig.editor.project().cloned().expect("a song is open")
}

fn approval(events: &[Event]) -> Option<&Approval> {
    events.iter().find_map(|event| match event {
        Event::Approval { approval } => Some(approval),
        _ => None,
    })
}

fn asked(events: &[Event]) -> RequestId {
    match approval(events) {
        Some(Approval::Pending { request, .. }) => *request,
        other => panic!("nothing was asked: {other:?}"),
    }
}

fn answer(events: &[Event]) -> Option<Answer> {
    match approval(events) {
        Some(Approval::Answered { answer, .. }) => Some(*answer),
        _ => None,
    }
}

fn song_ids(rig: &Rig) -> Vec<String> {
    rig.disk.files.keys().filter(|key| key.starts_with("song-")).cloned().collect()
}

fn house_with_a_spare_song() -> Rig {
    let mut rig = Rig::house();
    rig.act(Action::NewSong);
    rig.act(Action::OpenSong { song: HOUSE });
    assert_eq!(song_ids(&rig), ["song-1.json", "song-2.json"]);
    rig
}

fn undo_steps(rig: &mut Rig) -> usize {
    let mut steps = 0;
    while rig.rejection(Action::Undo).is_none() {
        steps += 1;
    }
    steps
}

fn refused(reason: Reason, turn: Option<u32>) -> Event {
    Event::Rejected(Rejected { reason, gesture_id: None, turn: turn.map(TurnId) })
}

#[test]
fn an_agent_edit_lands_as_the_persons_own_would() {
    let mut by_hand = Rig::house();
    let mut by_the_agent = Rig::house();
    let own = by_hand.events(kick(3));
    let agents = by_the_agent.events(by_agent(1, kick(3)));
    assert_eq!(doc(&by_the_agent), doc(&by_hand));
    assert_eq!(serde_json::to_string(&agents).ok(), serde_json::to_string(&own).ok());
    assert!(agents.iter().any(|event| matches!(event, Event::Clip(_))));
}

#[test]
fn an_agent_is_refused_the_same_way_and_the_refusal_names_its_turn() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let nowhere = Action::PutStep {
        track: TrackId(15),
        row: KICK,
        step: 0,
        velocity: None,
        gesture_id: Some(GestureId(5)),
    };
    let own = rig.rejection(nowhere.clone());
    let events = rig.events(by_agent(7, nowhere));
    let expected = Rejected {
        reason: Reason::UnknownTrack,
        gesture_id: Some(GestureId(5)),
        turn: Some(TurnId(7)),
    };
    assert_eq!(own, Some(Reason::UnknownTrack));
    assert_eq!(events, [Event::Rejected(expected)]);
    assert_eq!(doc(&rig), before);
}

#[test]
fn an_agent_action_that_cannot_be_read_is_refused_with_its_turn() {
    let mut rig = Rig::house();
    let json = r#"{"type":"by_agent","turn":4,"action":{"type":"nothing","gesture_id":2}}"#;
    let output = rig.editor.dispatch_json(json);
    let expected = Rejected {
        reason: Reason::Unreadable,
        gesture_id: Some(GestureId(2)),
        turn: Some(TurnId(4)),
    };
    assert_eq!(output.events, [Event::Rejected(expected)]);
}

fn only_the_host_sends() -> Vec<Action> {
    vec![
        Action::Start,
        Action::EngineReady,
        Action::Save,
        Action::Tick { now_ms: 10 },
        Action::ImportSong,
        Action::ImportSample { instrument: lp_model::InstrumentId(6) },
        Action::TapTempo { at_ms: 1.0 },
        Action::MidiController { controller: 1, value: 64, at_ms: 1.0 },
        Action::SetOutputLatency { frames: 256 },
        Action::CancelGesture { gesture_id: GestureId(1) },
        Action::Approve { request: RequestId(1) },
        Action::Decline { request: RequestId(1) },
        Action::AgentGone,
        by_agent(2, kick(3)),
    ]
}

#[test]
fn an_agent_may_not_send_what_only_the_host_can() {
    let listed: Vec<ActionKind> = only_the_host_sends().iter().map(Action::kind).collect();
    for kind in ActionKind::ALL {
        let host_only = kind.contract().reach == Reach::HostOnly;
        assert_eq!(listed.contains(kind), host_only, "{kind:?}");
    }
    for action in only_the_host_sends() {
        let mut rig = Rig::house();
        let before = doc(&rig);
        let events = rig.events(by_agent(1, action.clone()));
        let refused = Rejected {
            reason: Reason::AgentMayNot,
            gesture_id: action.gesture(),
            turn: Some(TurnId(1)),
        };
        assert_eq!(events, [Event::Rejected(refused)], "{action:?}");
        assert_eq!(doc(&rig), before, "{action:?}");
    }
}

#[test]
fn deleting_a_song_waits_for_the_person_and_happens_when_they_approve() {
    let mut rig = house_with_a_spare_song();
    let delete = Action::DeleteSong { song: SPARE };
    let events = rig.events(by_agent(3, delete.clone()));
    let name = rig.disk.files.get("song-2.json").and_then(|bytes| {
        let text = String::from_utf8(bytes.clone()).ok()?;
        let stored: serde_json::Value = serde_json::from_str(&text).ok()?;
        Some(stored["project"]["meta"]["name"].as_str()?.to_owned())
    });
    assert!(name.is_some());
    let expected = Approval::Pending {
        request: asked(&events),
        turn: TurnId(3),
        action: Box::new(delete),
        description: ActionKind::DeleteSong.description().to_owned(),
        subject: name,
    };
    assert_eq!(events, [Event::Approval { approval: expected }]);
    assert_eq!(song_ids(&rig).len(), 2);

    let events = rig.events(Action::Approve { request: asked(&events) });
    assert_eq!(answer(&events), Some(Answer::Approved));
    assert!(
        events.iter().any(|event| matches!(event, Event::SongList(list) if list.songs.len() == 1))
    );
    assert_eq!(song_ids(&rig), ["song-1.json"]);
}

#[test]
fn a_declined_request_is_dropped_and_nothing_happens() {
    let mut rig = house_with_a_spare_song();
    let request = asked(&rig.events(by_agent(1, Action::DeleteSong { song: SPARE })));
    let events = rig.events(Action::Decline { request });
    let declined = Approval::Answered { request, turn: TurnId(1), answer: Answer::Declined };
    assert_eq!(events, [Event::Approval { approval: declined }]);
    assert_eq!(song_ids(&rig).len(), 2);
    assert_eq!(rig.rejection(Action::Approve { request }), Some(Reason::UnknownRequest));
    assert_eq!(song_ids(&rig).len(), 2);
}

#[test]
fn nothing_leaves_the_app_until_the_person_approves() {
    for export in [Action::ExportSong { song: HOUSE }, Action::ExportAudio { song: HOUSE }] {
        let mut rig = Rig::house();
        let events = rig.events(by_agent(1, export.clone()));
        let request = asked(&events);
        assert_eq!(events.len(), 1, "{export:?}");
        assert_eq!((rig.disk.saved.len(), rig.disk.appended.len()), (0, 0), "{export:?}");
        rig.act(Action::Approve { request });
        assert_eq!(rig.disk.saved.len(), 1, "{export:?}");
    }
}

#[test]
fn a_second_request_is_refused_while_one_waits() {
    let mut rig = house_with_a_spare_song();
    let first = asked(&rig.events(by_agent(1, Action::DeleteSong { song: SPARE })));
    let events = rig.events(by_agent(2, Action::ExportSong { song: HOUSE }));
    assert_eq!(events, [refused(Reason::ApprovalPending, Some(2))]);
    let events = rig.events(Action::Approve { request: first });
    assert_eq!(answer(&events), Some(Answer::Approved));
    assert_eq!(song_ids(&rig), ["song-1.json"]);
}

#[test]
fn only_the_request_that_waits_can_be_answered() {
    let mut rig = house_with_a_spare_song();
    let nothing_waits = RequestId(1);
    assert_eq!(
        rig.rejection(Action::Approve { request: nothing_waits }),
        Some(Reason::UnknownRequest)
    );
    let request = asked(&rig.events(by_agent(1, Action::DeleteSong { song: SPARE })));
    let another = RequestId(request.0 + 1);
    assert_eq!(rig.rejection(Action::Approve { request: another }), Some(Reason::UnknownRequest));
    assert_eq!(rig.rejection(Action::Decline { request: another }), Some(Reason::UnknownRequest));
    assert_eq!(song_ids(&rig).len(), 2);
    assert_eq!(answer(&rig.events(Action::Decline { request })), Some(Answer::Declined));
}

#[test]
fn requests_are_numbered_apart() {
    let mut rig = house_with_a_spare_song();
    let first = asked(&rig.events(by_agent(1, Action::DeleteSong { song: SPARE })));
    rig.act(Action::Decline { request: first });
    let second = asked(&rig.events(by_agent(2, Action::DeleteSong { song: SPARE })));
    assert_ne!(first, second);
}

#[test]
fn a_request_is_dropped_when_its_song_is_closed() {
    let mut rig = Rig::house();
    let request = asked(&rig.events(by_agent(1, Action::ExportSong { song: HOUSE })));
    let events = rig.events(Action::CloseSong);
    let dropped = Approval::Answered { request, turn: TurnId(1), answer: Answer::Dropped };
    assert!(events.contains(&Event::Approval { approval: dropped }));
    assert_eq!(rig.rejection(Action::Approve { request }), Some(Reason::UnknownRequest));
    assert_eq!(rig.disk.saved.len(), 0);
}

#[test]
fn a_request_is_dropped_when_another_song_is_opened() {
    let mut rig = house_with_a_spare_song();
    let request = asked(&rig.events(by_agent(1, Action::ExportSong { song: HOUSE })));
    let events = rig.events(Action::OpenSong { song: SPARE });
    let dropped = Approval::Answered { request, turn: TurnId(1), answer: Answer::Dropped };
    assert!(events.contains(&Event::Approval { approval: dropped }));
    assert_eq!(rig.disk.saved.len(), 0);
}

#[test]
fn a_request_is_dropped_when_the_agent_goes_away() {
    let mut rig = house_with_a_spare_song();
    assert_eq!(rig.events(Action::AgentGone), []);
    let request = asked(&rig.events(by_agent(1, Action::DeleteSong { song: SPARE })));
    let events = rig.events(Action::AgentGone);
    let dropped = Approval::Answered { request, turn: TurnId(1), answer: Answer::Dropped };
    assert_eq!(events, [Event::Approval { approval: dropped }]);
    assert_eq!(rig.rejection(Action::Approve { request }), Some(Reason::UnknownRequest));
    assert_eq!(song_ids(&rig).len(), 2);
}

#[test]
fn the_person_is_not_asked_about_what_would_be_refused_anyway() {
    let mut rig = house_with_a_spare_song();
    let cases = [
        (Action::DeleteSong { song: SongId(9) }, Reason::UnknownSong),
        (Action::DeleteSong { song: HOUSE }, Reason::SongOpen),
        (Action::ExportSong { song: SongId(9) }, Reason::UnknownSong),
        (Action::ExportAudio { song: SongId(9) }, Reason::UnknownSong),
    ];
    for (action, reason) in cases {
        let own = rig.rejection(action.clone());
        let events = rig.events(by_agent(1, action.clone()));
        assert_eq!(own, Some(reason.clone()), "{action:?}");
        assert_eq!(events, [refused(reason, Some(1))], "{action:?}");
    }
}

#[test]
fn an_approved_action_that_fails_tells_the_agent_which_turn_it_was() {
    let mut rig = house_with_a_spare_song();
    let request = asked(&rig.events(by_agent(6, Action::DeleteSong { song: SPARE })));
    rig.act(Action::DeleteSong { song: SPARE });
    let events = rig.events(Action::Approve { request });
    assert_eq!(answer(&events), Some(Answer::Approved));
    assert!(events.contains(&refused(Reason::UnknownSong, Some(6))));
}

#[test]
fn one_undo_takes_back_a_whole_turn() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    let turn = [
        kick(1),
        kick(3),
        Action::SetTempo { cbpm: 9_000, gesture_id: None },
        clear(0),
        Action::AddInsert { chain: ChainAddress::Track { track: BASS }, module: "lp.delay".into() },
    ];
    for action in turn {
        assert_eq!(rejection(&rig.events(by_agent(1, action))), None);
    }
    assert_ne!(doc(&rig), before);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn renaming_the_open_song_joins_the_turn() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    rig.act(by_agent(1, kick(1)));
    rig.act(by_agent(1, Action::RenameSong { song: HOUSE, name: "Night drive".into() }));
    assert_eq!(doc(&rig).meta.name, "Night drive");
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn each_turn_is_its_own_undo() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    rig.act(by_agent(1, kick(1)));
    rig.act(by_agent(1, kick(3)));
    let after_the_first = doc(&rig);
    rig.act(by_agent(2, kick(5)));
    assert_ne!(after_the_first, before);
    assert_ne!(doc(&rig), after_the_first);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), after_the_first);
    rig.act(Action::Undo);
    assert_eq!(doc(&rig), before);
}

#[test]
fn an_edit_by_the_person_in_the_middle_of_a_turn_splits_it() {
    for gesture in [None, Some(GestureId(9))] {
        let mut rig = Rig::house();
        let before = doc(&rig);
        rig.act(by_agent(1, kick(1)));
        let after_the_agent = doc(&rig);
        let own = Action::PutStep {
            track: DRUMS,
            row: KICK,
            step: 5,
            velocity: None,
            gesture_id: gesture,
        };
        rig.act(own);
        let after_the_person = doc(&rig);
        rig.act(by_agent(1, kick(3)));
        rig.act(by_agent(1, kick(7)));
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), after_the_person, "{gesture:?}");
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), after_the_agent, "{gesture:?}");
        rig.act(Action::Undo);
        assert_eq!(doc(&rig), before, "{gesture:?}");
        assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo), "{gesture:?}");
    }
}

#[test]
fn a_turn_that_changes_nothing_in_the_song_adds_no_undo() {
    let mut rig = Rig::house();
    let turn = [
        Action::Stop,
        Action::FocusTrack { track: BASS },
        Action::PutStep {
            track: TrackId(15),
            row: KICK,
            step: 0,
            velocity: None,
            gesture_id: None,
        },
        Action::Show { view: View::Overview },
        Action::ExportSong { song: HOUSE },
    ];
    for action in turn {
        rig.act(by_agent(1, action));
    }
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn the_agent_undoes_and_redoes_as_the_person_does() {
    let mut rig = Rig::house();
    let before = doc(&rig);
    rig.act(kick(1));
    let edited = doc(&rig);
    rig.act(by_agent(1, Action::Undo));
    assert_eq!(doc(&rig), before);
    rig.act(by_agent(1, Action::Redo));
    assert_eq!(doc(&rig), edited);
    assert_eq!(rig.events(by_agent(2, Action::Redo)), [refused(Reason::NothingToRedo, Some(2))]);
}

#[test]
fn an_undo_inside_a_turn_ends_what_one_undo_takes_back() {
    let mut rig = Rig::house();
    rig.act(by_agent(1, kick(1)));
    rig.act(by_agent(1, Action::Undo));
    rig.act(by_agent(1, kick(3)));
    rig.act(by_agent(1, kick(5)));
    assert_eq!(undo_steps(&mut rig), 1);
}

#[test]
fn a_view_is_shown_with_the_focus_it_implies() {
    let mut rig = Rig::house();
    let view = View::PitchEditor { track: BASS };
    let events = rig.events(by_agent(1, Action::Show { view: view.clone() }));
    assert!(events.contains(&Event::Show { view }));
    let focus = events.iter().find_map(|event| match event {
        Event::Transport(transport) => transport.focus,
        _ => None,
    });
    assert_eq!(focus, Some(BASS));
    assert_eq!(rig.rejection(Action::Undo), Some(Reason::NothingToUndo));
}

#[test]
fn showing_a_section_selects_it() {
    let mut rig = Rig::house();
    let events = rig.events(Action::Show { view: View::Section { row: 0 } });
    let selected = events.iter().find_map(|event| match event {
        Event::Song(song) => song.selected,
        _ => None,
    });
    assert_eq!(selected, Some(0));
    assert!(events.contains(&Event::Show { view: View::Section { row: 0 } }));
}

#[test]
fn showing_an_effect_meters_it_as_opening_its_page_does() {
    let chain = ChainAddress::Track { track: BASS };
    let mut shown = Rig::house();
    let mut opened = Rig::house();
    for rig in [&mut shown, &mut opened] {
        rig.act(Action::AddInsert { chain, module: "lp.compressor".into() });
    }
    opened.act(Action::FocusTrack { track: BASS });
    let view = View::Effect { chain, slot: 0 };
    let by_showing = shown.commands(by_agent(1, Action::Show { view }));
    let insert = Some(InsertAt { chain, slot: 0 });
    let by_opening = opened.commands(Action::FocusInsert { insert });
    assert!(by_opening.iter().any(|command| matches!(command, Command::SetFocus(_))));
    assert_eq!(by_showing, by_opening);
}

#[test]
fn the_person_and_the_agent_show_the_same_views() {
    let mut rig = Rig::house();
    let master = ChainAddress::Master;
    let views = [
        View::Overview,
        View::KitEditor { track: DRUMS },
        View::Synth { track: BASS, row: RowId(0), page: SynthPage::Main },
        View::Synth { track: DRUMS, row: RowId(1), page: SynthPage::Main },
        View::Effects { track: BASS },
        View::Eq { chain: master },
        View::Eq { chain: ChainAddress::Bus { bus: 1 } },
    ];
    for view in views {
        let shown = Event::Show { view: view.clone() };
        assert!(rig.events(Action::Show { view: view.clone() }).contains(&shown), "{view:?}");
        assert!(rig.events(by_agent(1, Action::Show { view: view.clone() })).contains(&shown));
    }
}

#[test]
fn a_view_of_something_that_is_not_there_is_refused() {
    let mut rig = Rig::house();
    let named = |name: &str, part: Option<u8>| SynthPage::Named { name: name.to_owned(), part };
    let cases = [
        (View::Home, Reason::SongOpen),
        (View::KitEditor { track: BASS }, Reason::WrongTrackKind),
        (View::PitchEditor { track: DRUMS }, Reason::WrongTrackKind),
        (View::PitchEditor { track: TrackId(15) }, Reason::UnknownTrack),
        (View::Chord { step: 3 }, Reason::UnknownChord),
        (View::Section { row: 200 }, Reason::UnknownSongRow),
        (View::Synth { track: BASS, row: RowId(1), page: SynthPage::Main }, Reason::UnknownRow),
        (
            View::Synth { track: BASS, row: RowId(0), page: named("Nowhere", None) },
            Reason::UnknownPage,
        ),
        (
            View::Synth { track: BASS, row: RowId(0), page: SynthPage::Slot { slot: 9 } },
            Reason::UnknownSlot,
        ),
        (View::Effects { track: TrackId(15) }, Reason::UnknownTrack),
        (View::Effect { chain: ChainAddress::Bus { bus: 7 }, slot: 0 }, Reason::UnknownBus),
        (
            View::Effect { chain: ChainAddress::Track { track: BASS }, slot: 3 },
            Reason::UnknownInsert,
        ),
    ];
    for (view, reason) in cases {
        let events = rig.events(Action::Show { view: view.clone() });
        assert_eq!(events, [refused(reason, None)], "{view:?}");
    }
    rig.act(Action::CloseSong);
    assert_eq!(rig.rejection(Action::Show { view: View::Overview }), Some(Reason::NoSongOpen));
    assert_eq!(rig.events(Action::Show { view: View::Home }), [Event::Show { view: View::Home }]);
}

#[test]
fn a_named_synth_page_and_an_effect_page_are_shown_when_they_exist() {
    let mut rig = Rig::house();
    let catalog = rig.events(Action::Start).into_iter().find_map(|event| match event {
        Event::Catalog(catalog) => Some(catalog),
        _ => None,
    });
    let va = catalog
        .and_then(|catalog| catalog.modules.into_iter().find(|module| module.id == "lp.va"))
        .expect("the synth is in the catalog");
    let split = va.pages.iter().find(|page| page.parts > 1).expect("a page split in parts");
    let last = split.parts - 1;
    let page = |part: Option<u8>| SynthPage::Named { name: split.name.clone(), part };
    let track = ChainAddress::Track { track: BASS };
    rig.act(Action::AddInsert { chain: track, module: "lp.delay".to_owned() });
    let slot = u8::try_from(doc(&rig).tracks[1].inserts.len() - 1).expect("a slot");
    let synth = |page| View::Synth { track: BASS, row: RowId(0), page };
    for view in [synth(page(None)), synth(page(Some(last))), View::Effect { chain: track, slot }] {
        let shown = Event::Show { view: view.clone() };
        assert!(rig.events(Action::Show { view }).contains(&shown));
    }
    let past = Action::Show { view: synth(page(Some(split.parts))) };
    assert_eq!(rig.rejection(past), Some(Reason::UnknownPage));
}

#[test]
fn reading_the_state_changes_nothing_and_matches_what_a_screen_is_sent_on_start() {
    let mut rig = house_with_a_spare_song();
    rig.act(by_agent(1, kick(3)));
    rig.act(by_agent(1, Action::ExportSong { song: HOUSE }));
    let mut twin = house_with_a_spare_song();
    twin.act(by_agent(1, kick(3)));
    twin.act(by_agent(1, Action::ExportSong { song: HOUSE }));

    let state = rig.editor.state();
    let quiet = rig.editor.dispatch(Action::Tick { now_ms: 1 });
    assert_eq!(quiet.events, twin.editor.dispatch(Action::Tick { now_ms: 1 }).events);

    let text = |events: &[Event]| serde_json::to_string(events).ok();
    assert_eq!(text(&state), text(&rig.events(Action::Start)));
    assert!(state.iter().any(|event| matches!(event, Event::Catalog(_))));
    assert!(
        state.iter().any(|event| matches!(event, Event::SongOpened { song } if *song == HOUSE))
    );
    assert!(matches!(approval(&state), Some(Approval::Pending { .. })));
}

#[test]
fn what_becomes_of_a_request_is_news_for_the_agent_and_the_persons_own_events_are_not() {
    let mut rig = house_with_a_spare_song();
    let request = asked(&rig.events(by_agent(6, Action::DeleteSong { song: SPARE })));
    rig.act(Action::DeleteSong { song: SPARE });
    let events = rig.events(Action::Approve { request });
    let news: Vec<&Event> = events.iter().filter(|event| is_news(event)).collect();
    let approved = Approval::Answered { request, turn: TurnId(6), answer: Answer::Approved };
    let failed = refused(Reason::UnknownSong, Some(6));
    assert_eq!(news, [&Event::Approval { approval: approved }, &failed]);

    let mut own = rig.events(kick(3));
    own.extend(rig.events(Action::DeleteSong { song: SongId(9) }));
    assert!(own.iter().any(|event| matches!(event, Event::Rejected(_))));
    assert_eq!(own.iter().filter(|event| is_news(event)).count(), 0);
}
