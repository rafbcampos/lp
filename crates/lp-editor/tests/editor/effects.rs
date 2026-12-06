use lp_editor::protocol::{
    Action, ChainAddress, Event, FxView, GestureId, InsertAt, Limit, ParamAddress, PresetId,
    Reason, SongId,
};
use lp_engine::command::{self as cmd, ChainPlace, Command};
use lp_model::{Fx, Lock, LockMode, ParamId, ParamTarget, RowId, TrackId};

use crate::support::{Disk, Rig};

const BASS: TrackId = TrackId(1);
const CHORDS: TrackId = TrackId(2);
const ON_BASS: ChainAddress = ChainAddress::Track { track: BASS };
const BUS_A: ChainAddress = ChainAddress::Bus { bus: 0 };
const MASTER: ChainAddress = ChainAddress::Master;

fn add(chain: ChainAddress, module: &str) -> Action {
    Action::AddInsert { chain, module: module.to_owned() }
}

fn inserts(rig: &Rig, chain: ChainAddress) -> Vec<Fx> {
    let project = rig.editor.project().expect("open");
    match chain {
        ChainAddress::Track { track } => project.tracks[track.index()].inserts.clone(),
        ChainAddress::Bus { bus } => project.buses[usize::from(bus)].inserts.clone(),
        ChainAddress::Master => project.master.inserts.clone(),
    }
}

fn names(rig: &Rig, chain: ChainAddress) -> Vec<String> {
    inserts(rig, chain).into_iter().map(|fx| fx.module.module).collect()
}

fn with_three_on_the_bass() -> Rig {
    let mut rig = Rig::house();
    for module in ["lp.drive", "lp.filter", "lp.chorus"] {
        assert_eq!(rig.rejection(add(ON_BASS, module)), None);
    }
    rig
}

fn bass_step(rig: &Rig) -> u16 {
    let project = rig.editor.project().expect("open");
    *project.clips[1].lanes[0].keys().next().expect("a bass step")
}

fn lock(rig: &mut Rig, target: ParamTarget, value: f32) {
    let step = bass_step(rig);
    let write = Action::WriteLock {
        track: BASS,
        row: RowId(0),
        step,
        target,
        param: ParamId(0),
        value,
        mode: LockMode::Absolute,
        gesture_id: None,
    };
    assert_eq!(rig.rejection(write), None);
}

fn locks(rig: &Rig) -> Vec<(ParamTarget, f32)> {
    let project = rig.editor.project().expect("open");
    let step = &project.clips[1].lanes[0][&bass_step(rig)];
    step.locks.iter().map(|Lock { target, value, .. }| (*target, *value)).collect()
}

#[test]
fn an_added_effect_takes_the_next_open_slot_everywhere_effects_go() {
    for (chain, place, already) in [
        (ON_BASS, ChainPlace::Track(cmd::TrackId(1)), 0),
        (BUS_A, ChainPlace::Bus(cmd::BusId(0)), 1),
        (MASTER, ChainPlace::Master, 0),
    ] {
        let mut rig = Rig::house();
        let commands = rig.commands(add(chain, "lp.drive"));
        assert_eq!(inserts(&rig, chain).len(), already + 1);
        let expected = Command::SetInsert(cmd::SetInsert {
            chain: place,
            slot: cmd::SlotId(u8::try_from(already).expect("small")),
            module: lp_engine::module_number("lp.drive").expect("compiled in"),
        });
        assert!(commands.contains(&expected), "{chain:?}");
        rig.act(Action::Undo);
        assert_eq!(inserts(&rig, chain).len(), already);
    }
}

#[test]
fn an_added_effect_starts_at_its_own_balance_but_a_send_returns_only_the_effect() {
    let wet = |chain| {
        let mut rig = Rig::house();
        rig.act(add(chain, "lp.chorus"));
        inserts(&rig, chain).last().expect("added").wet
    };
    assert!(wet(ON_BASS) < 1.0 && wet(MASTER) < 1.0);
    assert_eq!(wet(BUS_A), 1.0);
}

#[test]
fn only_effects_that_exist_fit_and_only_four_of_them() {
    let mut rig = with_three_on_the_bass();
    assert_eq!(rig.rejection(add(ON_BASS, "lp.va")), Some(Reason::UnknownModule));
    assert_eq!(rig.rejection(add(ON_BASS, "no.such")), Some(Reason::UnknownModule));
    assert_eq!(rig.rejection(add(ON_BASS, "lp.delay")), None);
    let full = Reason::LimitReached { limit: Limit::Inserts };
    assert_eq!(rig.rejection(add(ON_BASS, "lp.delay")), Some(full));
    let nowhere = ChainAddress::Track { track: TrackId(9) };
    assert_eq!(rig.rejection(add(nowhere, "lp.delay")), Some(Reason::UnknownTrack));
    assert_eq!(
        rig.rejection(add(ChainAddress::Bus { bus: 2 }, "lp.delay")),
        Some(Reason::UnknownBus)
    );
}

#[test]
fn moving_an_effect_reorders_the_chain_and_its_locks_follow_it() {
    let mut rig = with_three_on_the_bass();
    for slot in 0..3_u8 {
        lock(&mut rig, ParamTarget::Insert { slot }, f32::from(slot) / 4.0);
    }
    lock(&mut rig, ParamTarget::TrackMix, 0.9);
    rig.act(Action::MoveInsert { chain: ON_BASS, from: 0, to: 2 });
    assert_eq!(names(&rig, ON_BASS), ["lp.filter", "lp.chorus", "lp.drive"]);
    let at = |slot, value| (ParamTarget::Insert { slot }, value);
    let mix = (ParamTarget::TrackMix, 0.9);
    assert_eq!(locks(&rig), [at(2, 0.0), at(0, 0.25), at(1, 0.5), mix]);
    rig.act(Action::MoveInsert { chain: ON_BASS, from: 2, to: 1 });
    assert_eq!(names(&rig, ON_BASS), ["lp.filter", "lp.drive", "lp.chorus"]);
    assert_eq!(locks(&rig), [at(1, 0.0), at(0, 0.25), at(2, 0.5), mix]);
    let outside = Action::MoveInsert { chain: ON_BASS, from: 0, to: 3 };
    assert_eq!(rig.rejection(outside), Some(Reason::UnknownInsert));
}

#[test]
fn removing_an_effect_drops_its_locks_and_the_rest_close_up() {
    let mut rig = with_three_on_the_bass();
    for slot in 0..3_u8 {
        lock(&mut rig, ParamTarget::Insert { slot }, f32::from(slot) / 4.0);
    }
    rig.act(Action::RemoveInsert { chain: ON_BASS, slot: 1 });
    assert_eq!(names(&rig, ON_BASS), ["lp.drive", "lp.chorus"]);
    let at = |slot, value| (ParamTarget::Insert { slot }, value);
    assert_eq!(locks(&rig), [at(0, 0.0), at(1, 0.5)]);
    rig.act(Action::Undo);
    assert_eq!(locks(&rig), [at(0, 0.0), at(1, 0.25), at(2, 0.5)]);
}

#[test]
fn locks_on_the_buses_and_the_master_follow_wherever_they_were_written() {
    let mut rig = Rig::house();
    for chain in [BUS_A, MASTER] {
        rig.act(add(chain, "lp.drive"));
        rig.act(add(chain, "lp.filter"));
    }
    lock(&mut rig, ParamTarget::BusInsert { bus: 0, slot: 1 }, 0.1);
    lock(&mut rig, ParamTarget::BusInsert { bus: 1, slot: 0 }, 0.2);
    lock(&mut rig, ParamTarget::MasterInsert { slot: 1 }, 0.3);
    rig.act(Action::MoveInsert { chain: BUS_A, from: 1, to: 0 });
    rig.act(Action::RemoveInsert { chain: MASTER, slot: 0 });
    assert_eq!(
        locks(&rig),
        [
            (ParamTarget::BusInsert { bus: 0, slot: 0 }, 0.1),
            (ParamTarget::BusInsert { bus: 1, slot: 0 }, 0.2),
            (ParamTarget::MasterInsert { slot: 0 }, 0.3),
        ]
    );
}

#[test]
fn a_chain_edit_leaves_the_locks_of_other_tracks_alone() {
    let mut rig = with_three_on_the_bass();
    lock(&mut rig, ParamTarget::Insert { slot: 1 }, 0.5);
    let on_chords = ChainAddress::Track { track: CHORDS };
    rig.act(add(on_chords, "lp.drive"));
    rig.act(add(on_chords, "lp.filter"));
    rig.act(Action::RemoveInsert { chain: on_chords, slot: 0 });
    assert_eq!(locks(&rig), [(ParamTarget::Insert { slot: 1 }, 0.5)]);
}

#[test]
fn bypass_and_wet_reach_the_engine_and_a_wet_gesture_is_one_undo() {
    let mut rig = with_three_on_the_bass();
    let mix = |bypass, wet| {
        Command::SetInsertMix(cmd::SetInsertMix {
            chain: ChainPlace::Track(cmd::TrackId(1)),
            slot: cmd::SlotId(0),
            bypass,
            wet,
        })
    };
    let bypass = Action::SetInsertBypass { chain: ON_BASS, slot: 0, bypass: true };
    assert_eq!(rig.commands(bypass), [mix(true, 1.0)]);
    rig.act(Action::SetInsertBypass { chain: ON_BASS, slot: 0, bypass: false });
    let wet =
        |wet| Action::SetInsertWet { chain: ON_BASS, slot: 0, wet, gesture_id: Some(GestureId(4)) };
    let fast = rig.editor.fast_path(&wet(0.5));
    assert!(cmd::decode(&fast).eq([mix(false, 0.5)]), "a wet gesture takes the fast path");
    assert_eq!(rig.commands(wet(0.5)), [], "and is not sent twice");
    rig.act(wet(0.25));
    rig.act(Action::Undo);
    assert_eq!(inserts(&rig, ON_BASS)[0].wet, 1.0);
    for wrong in [-0.1, 1.1, f32::NAN] {
        assert_eq!(rig.rejection(wet_once(wrong)), Some(Reason::OutOfRange), "{wrong}");
    }
    let nothing = Action::SetInsertBypass { chain: MASTER, slot: 0, bypass: true };
    assert_eq!(rig.rejection(nothing), Some(Reason::UnknownInsert));
}

fn wet_once(wet: f32) -> Action {
    Action::SetInsertWet { chain: ON_BASS, slot: 0, wet, gesture_id: None }
}

#[test]
fn a_compressor_can_listen_to_a_track_and_forgets_it_when_the_track_goes() {
    let mut rig = Rig::house();
    rig.act(add(ON_BASS, "lp.compressor"));
    let listen = |source| Action::SetInsertSidechain { chain: ON_BASS, slot: 0, source };
    let to = |source| {
        Command::SetInsertSidechain(cmd::SetInsertSidechain {
            chain: ChainPlace::Track(cmd::TrackId(1)),
            slot: cmd::SlotId(0),
            source,
        })
    };
    assert_eq!(rig.commands(listen(Some(TrackId(0)))), [to(cmd::TrackId(0))]);
    assert_eq!(rig.rejection(listen(Some(TrackId(9)))), Some(Reason::UnknownTrack));
    let reloaded = rig.commands(Action::EngineReady);
    assert!(reloaded.contains(&to(cmd::TrackId(0))), "opening a project routes it too");
    let commands = rig.commands(Action::RemoveTrack { track: TrackId(0) });
    assert!(commands.contains(&to(cmd::TrackId::NONE)));
    assert_eq!(inserts(&rig, ON_BASS)[0].sidechain, None);
    rig.act(add(ON_BASS, "lp.drive"));
    let deaf = Action::SetInsertSidechain { chain: ON_BASS, slot: 1, source: Some(CHORDS) };
    assert_eq!(rig.rejection(deaf), Some(Reason::NoSidechain));
}

fn shown(rig: &mut Rig) -> FxView {
    let events = rig.events(Action::Start);
    let found = events.into_iter().find_map(|event| match event {
        Event::TrackMix(mix) if mix.track == BASS => mix.inserts.into_iter().next(),
        _ => None,
    });
    found.expect("an effect on the bass")
}

#[test]
fn a_preset_sets_the_effect_and_its_balance_and_is_named_until_it_is_changed() {
    let mut rig = Rig::house();
    rig.act(add(ON_BASS, "lp.chorus"));
    assert_eq!(shown(&mut rig).preset, Some(PresetId("chorus/init".to_owned())));
    let apply = |preset: &str| Action::ApplyInsertPreset {
        chain: ON_BASS,
        slot: 0,
        preset: PresetId(preset.to_owned()),
    };
    assert_eq!(rig.rejection(apply("chorus/bass-safe-widener")), None);
    let view = shown(&mut rig);
    assert_eq!(view.preset, Some(PresetId("chorus/bass-safe-widener".to_owned())));
    assert_eq!(view.wet, 0.3);
    let address = ParamAddress::TrackInsert { track: BASS, slot: 0, param: ParamId(0) };
    rig.act(Action::SetParam { address, value: 0.9, gesture_id: None });
    assert_eq!(shown(&mut rig).preset, None);
    for wrong in ["drive/init", "va/init", "x"] {
        assert_eq!(rig.rejection(apply(wrong)), Some(Reason::UnknownPreset), "{wrong}");
    }
}

#[test]
fn an_added_effect_never_takes_over_locks_left_on_its_slot() {
    let mut rig = Rig::house();
    lock(&mut rig, ParamTarget::TrackMix, 0.9);
    let project = rig.editor.project().expect("open");
    let step = bass_step(&rig);
    let mut stale = lp_model::Project::clone(project);
    let left = [
        (ParamTarget::Insert { slot: 0 }, 0.1),
        (ParamTarget::MasterInsert { slot: 0 }, 0.2),
        (ParamTarget::BusInsert { bus: 0, slot: 1 }, 0.3),
        (ParamTarget::BusInsert { bus: 1, slot: 1 }, 0.4),
    ];
    let clip = std::sync::Arc::make_mut(&mut stale.clips[1]);
    let place = clip.lanes[0].get_mut(&step).expect("a bass step");
    place.locks.extend(left.map(|(target, value)| Lock {
        target,
        value,
        param: ParamId(1),
        mode: LockMode::Absolute,
        ramp: false,
        random: 0.0,
    }));
    let mut disk = Disk::default();
    let json = lp_model::to_json(&stale).expect("a song");
    disk.files.insert("song-1.json".to_owned(), json);
    let mut rig = Rig::on(disk);
    rig.act(Action::OpenSong { song: SongId(1) });
    assert_eq!(locks(&rig).len(), 5, "kept until an effect takes the slot");
    for (chain, module) in [(ON_BASS, "lp.filter"), (MASTER, "lp.filter"), (BUS_A, "lp.filter")] {
        assert_eq!(rig.rejection(add(chain, module)), None);
    }
    let other_bus = ParamTarget::BusInsert { bus: 1, slot: 1 };
    assert_eq!(locks(&rig), [(ParamTarget::TrackMix, 0.9), (other_bus, 0.4)]);
}

fn focus_insert(chain: ChainAddress, slot: u8) -> Action {
    Action::FocusInsert { insert: Some(InsertAt { chain, slot }) }
}

fn focus_sent(commands: &[Command]) -> Vec<Option<(ChainPlace, cmd::SlotId)>> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::SetFocus(set) => Some(set.insert),
            _ => None,
        })
        .collect()
}

#[test]
fn the_engine_is_told_which_effect_page_is_open_and_when_it_closes() {
    let mut rig = with_three_on_the_bass();
    let bass = ChainPlace::Track(cmd::TrackId(BASS.0));
    let opened = focus_sent(&rig.commands(focus_insert(ON_BASS, 1)));
    assert_eq!(opened, [Some((bass, cmd::SlotId(1)))]);
    assert!(focus_sent(&rig.commands(focus_insert(ON_BASS, 1))).is_empty(), "nothing changed");
    assert_eq!(focus_sent(&rig.commands(Action::FocusInsert { insert: None })), [None]);
    assert_eq!(rig.rejection(focus_insert(ON_BASS, 3)), Some(Reason::UnknownInsert));
    assert_eq!(rig.rejection(focus_insert(BUS_A, 3)), Some(Reason::UnknownInsert));
    let nowhere = focus_insert(ChainAddress::Bus { bus: 9 }, 0);
    assert_eq!(rig.rejection(nowhere), Some(Reason::UnknownBus));
}

#[test]
fn an_open_effect_page_stays_known_when_the_track_focus_moves_and_goes_with_its_effect() {
    let mut rig = with_three_on_the_bass();
    rig.act(focus_insert(ON_BASS, 2));
    let bass = ChainPlace::Track(cmd::TrackId(BASS.0));
    let moved = focus_sent(&rig.commands(Action::FocusTrack { track: CHORDS }));
    assert_eq!(moved, [Some((bass, cmd::SlotId(2)))]);
    let removed = focus_sent(&rig.commands(Action::RemoveInsert { chain: ON_BASS, slot: 2 }));
    assert_eq!(removed, [None]);
}
