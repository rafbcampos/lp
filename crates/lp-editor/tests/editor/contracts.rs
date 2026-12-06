use std::collections::{BTreeMap, BTreeSet};

use lp_editor::contract::{Effect, Policy, Reach, Reversal, action_contracts};
use lp_editor::protocol::{
    Action, ActionKind, ChainAddress, GestureId, InsertAt, OfferId, OfferPlace, RequestId,
    ResampleSource, SliceBy, SongId, SynthPage, Theme, TurnId, View,
};
use lp_model::{
    InstrumentId, LockMode, ParamId, ParamTarget, RowId, SampleId, SampleMode, StepDiv, TrackId,
};
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::{TestCaseError, TestRunner};

use crate::properties::{Mirror, actions, auditions, chains, sessions, stopped_house};
use crate::support::{Rig, rejection};

const SAMPLES: usize = 40_000;
const SAMPLES_PER_KIND: usize = 3;

fn songs() -> impl Strategy<Value = SongId> {
    (1_u32..5).prop_map(SongId)
}

fn tracks() -> impl Strategy<Value = TrackId> {
    (0_u8..6).prop_map(TrackId)
}

fn hosts() -> BoxedStrategy<Action> {
    let requests = || (0_u32..4).prop_map(RequestId);
    prop_oneof![
        Just(Action::Start),
        Just(Action::EngineReady),
        Just(Action::Save),
        (0_u64..5_000).prop_map(|now_ms| Action::Tick { now_ms }),
        Just(Action::ImportSong),
        (0_u32..4_000).prop_map(|frames| Action::SetOutputLatency { frames }),
        requests().prop_map(|request| Action::Approve { request }),
        requests().prop_map(|request| Action::Decline { request }),
        Just(Action::AgentGone),
        (0_u16..3)
            .prop_map(|instrument| Action::ImportSample { instrument: InstrumentId(instrument) }),
    ]
    .boxed()
}

fn sampling() -> BoxedStrategy<Action> {
    let instruments = || (0_u16..4).prop_map(InstrumentId);
    let samples = || (0_u16..2).prop_map(SampleId);
    let modes = prop_oneof![
        (0_u8..130).prop_map(|root| SampleMode::Pitched { root }),
        Just(SampleMode::Sliced),
    ];
    let cuts = prop_oneof![
        (-0.5_f32..1.5).prop_map(|sensitivity| SliceBy::Onsets { sensitivity }),
        (0_u8..70).prop_map(|parts| SliceBy::Equal { parts }),
        Just(SliceBy::Grid { step: StepDiv::Sixteenth }),
    ];
    let sources = prop_oneof![
        Just(ResampleSource::Master),
        tracks().prop_map(|track| ResampleSource::Track { track }),
    ];
    prop_oneof![
        (instruments(), samples())
            .prop_map(|(instrument, sample)| Action::UseSample { instrument, sample }),
        (instruments(), modes)
            .prop_map(|(instrument, mode)| Action::SetSampleMode { instrument, mode }),
        (instruments(), cuts).prop_map(|(instrument, by)| Action::SliceSample {
            instrument,
            by,
            gesture_id: None
        }),
        (instruments(), 0_u8..4, 0_u32..60_000).prop_map(|(instrument, slice, frame)| {
            Action::MoveSlice { instrument, slice, frame, snap: frame % 2 == 0, gesture_id: None }
        }),
        (instruments(), 0_u32..60_000).prop_map(|(instrument, frame)| Action::AddSlice {
            instrument,
            frame,
            snap: frame % 2 == 0
        }),
        (instruments(), 0_u8..4)
            .prop_map(|(instrument, slice)| Action::RemoveSlice { instrument, slice }),
        (instruments(), 0_u8..4, any::<bool>()).prop_map(|(instrument, slice, reversed)| {
            Action::ReverseSlice { instrument, slice, reversed }
        }),
        tracks().prop_map(|track| Action::SliceToPattern { track }),
        samples().prop_map(|sample| Action::RemoveSample { sample }),
        sources.prop_map(|source| Action::StartResampling { source }),
        Just(Action::StopResampling),
        prop_oneof![Just("acoustic"), Just("percussion"), Just("none")]
            .prop_map(|kit| Action::AddKit { kit: kit.to_owned() }),
        (tracks(), prop_oneof![Just("synthesised"), Just("acoustic"), Just("none")])
            .prop_map(|(track, kit)| Action::UseKit { track, kit: kit.to_owned() }),
        (tracks(), 0_u8..10)
            .prop_map(|(track, row)| Action::RemoveKitRow { track, row: RowId(row) }),
        (0_u8..3).prop_map(|seed| Action::ForgetSample { hash: format!("{seed:02x}").repeat(32) }),
    ]
    .boxed()
}

fn places() -> BoxedStrategy<OfferPlace> {
    prop_oneof![
        Just(OfferPlace::Chords),
        Just(OfferPlace::Scale),
        tracks().prop_map(|track| OfferPlace::Bass { track }),
        tracks().prop_map(|track| OfferPlace::Melody { track }),
        tracks().prop_map(|track| OfferPlace::Drums { track }),
    ]
    .boxed()
}

fn views() -> BoxedStrategy<View> {
    let names = prop_oneof!["Oscillators", "Filter", "Amp", "Envelope", "x"];
    let pages = prop_oneof![
        Just(SynthPage::Main),
        (names, proptest::option::of(0_u8..3))
            .prop_map(|(name, part)| SynthPage::Named { name, part }),
        (0_u8..5).prop_map(|slot| SynthPage::Slot { slot }),
    ];
    prop_oneof![
        Just(View::Home),
        Just(View::Overview),
        tracks().prop_map(|track| View::KitEditor { track }),
        tracks().prop_map(|track| View::PitchEditor { track }),
        (0_u16..40).prop_map(|step| View::Chord { step }),
        (0_u16..5).prop_map(|row| View::Section { row }),
        (tracks(), (0_u8..5).prop_map(RowId), pages).prop_map(|(track, row, page)| View::Synth {
            track,
            row,
            page
        }),
        tracks().prop_map(|track| View::Effects { track }),
        (chains(), 0_u8..5).prop_map(|(chain, slot)| View::Effect { chain, slot }),
        chains().prop_map(|chain| View::Eq { chain }),
    ]
    .boxed()
}

fn elsewhere() -> BoxedStrategy<Action> {
    let names = prop_oneof!["Night drive", "", "  "];
    let themes = prop_oneof![Just(Theme::System), Just(Theme::Light), Just(Theme::Dark)];
    let targets = prop_oneof![Just(ParamTarget::Source), Just(ParamTarget::TrackMix)];
    let inserts = proptest::option::of((chains(), 0_u8..3))
        .prop_map(|insert| insert.map(|(chain, slot)| InsertAt { chain, slot }));
    prop_oneof![
        4 => songs().prop_map(|song| Action::DeleteSong { song }),
        4 => (songs(), names).prop_map(|(song, name)| Action::RenameSong { song, name }),
        4 => songs().prop_map(|song| Action::ExportSong { song }),
        1 => songs().prop_map(|song| Action::ExportAudio { song }),
        2 => Just(Action::CancelExport),
        2 => themes.prop_map(|theme| Action::SetTheme { theme }),
        2 => any::<bool>().prop_map(|held| Action::SetFill { held }),
        2 => inserts.prop_map(|insert| Action::FocusInsert { insert }),
        2 => (tracks(), 0_u16..34, targets, 0_u16..6).prop_map(|(track, step, target, param)| {
            Action::ClearLock { track, row: RowId(0), step, target, param: ParamId(param) }
        }),
        2 => (tracks(), 0_u16..34, 0_u16..34, 0_u16..6).prop_map(|(track, step, to, param)| {
            Action::ClearLocks {
                track,
                row: RowId(0),
                step,
                to,
                target: ParamTarget::Source,
                param: ParamId(param),
            }
        }),
        2 => (tracks(), 0_u16..34, 0_u16..6).prop_map(|(track, step, param)| Action::WriteLock {
            track,
            row: RowId(0),
            step,
            target: ParamTarget::Source,
            param: ParamId(param),
            value: 0.4,
            mode: LockMode::Absolute,
            gesture_id: None,
        }),
        6 => views().prop_map(|view| Action::Show { view }),
        3 => places().prop_map(|place| Action::MoreOffers { place }),
        6 => (places(), 1_u32..40)
            .prop_map(|(place, offer)| Action::TakeOffer { place, offer: OfferId(offer) }),
    ]
    .boxed()
}

fn own() -> BoxedStrategy<Action> {
    prop_oneof![
        12 => actions(),
        5 => sessions(),
        3 => auditions(),
        5 => elsewhere(),
        3 => hosts(),
        4 => sampling(),
    ]
    .boxed()
}

fn any_action() -> BoxedStrategy<Action> {
    let from_the_agent = ((0_u32..3).prop_map(TurnId), own())
        .prop_map(|(turn, action)| Action::ByAgent { turn, action: Box::new(action) });
    prop_oneof![3 => own(), 2 => from_the_agent].boxed()
}

fn without_gestures(action: &Action) -> Action {
    fn strip(value: &mut serde_json::Value) {
        if let Some(fields) = value.as_object_mut() {
            fields.remove("gesture_id");
            fields.values_mut().for_each(strip);
        }
    }
    let Ok(mut value) = serde_json::to_value(action) else { return action.clone() };
    if action.kind() != ActionKind::CancelGesture {
        strip(&mut value);
    }
    serde_json::from_value(value).unwrap_or_else(|_| action.clone())
}

#[test]
fn every_kind_of_action_is_tried_and_named_as_it_is_sent() {
    let mut runner = TestRunner::deterministic();
    let strategy = any_action();
    let mut tried = BTreeSet::new();
    for _ in 0..SAMPLES {
        let action = strategy.new_tree(&mut runner).expect("an action").current();
        let sent = serde_json::to_value(&action).expect("an action is sent as JSON");
        assert_eq!(sent["type"].as_str(), Some(action.kind().name()));
        tried.insert(action.kind());
        if let Action::ByAgent { action, .. } = action {
            tried.insert(action.kind());
        }
    }
    let untried: Vec<&ActionKind> =
        ActionKind::ALL.iter().filter(|kind| !tried.contains(kind)).collect();
    assert_eq!(untried, Vec::<&ActionKind>::new());
}

#[test]
fn the_contract_table_names_every_action_once_with_its_words() {
    let table = action_contracts();
    let kinds: BTreeSet<ActionKind> = table.iter().map(|row| row.kind).collect();
    assert_eq!((table.len(), kinds.len()), (ActionKind::ALL.len(), ActionKind::ALL.len()));
    for row in table {
        assert!(row.description.ends_with('.'), "{:?}", row.kind);
        assert_eq!(row.agent, row.contract.for_agent(), "{:?}", row.kind);
        let named = serde_json::to_value(row.kind).ok();
        assert_eq!(named.as_ref().and_then(|name| name.as_str()), Some(row.kind.name()));
    }
}

#[test]
fn the_agent_asks_before_exactly_what_cannot_be_taken_back_or_leaves_the_app() {
    let asks = |kind: &&ActionKind| kind.contract().for_agent() == Policy::Ask;
    let asked: BTreeSet<ActionKind> = ActionKind::ALL.iter().filter(asks).copied().collect();
    let irreversible = [
        ActionKind::DeleteSong,
        ActionKind::ExportSong,
        ActionKind::ExportAudio,
        ActionKind::ForgetSample,
    ];
    assert_eq!(asked, BTreeSet::from(irreversible));
    for kind in ActionKind::ALL {
        let contract = kind.contract();
        let irreversible =
            contract.reversal == Reversal::None || contract.effect == Effect::LeavesApp;
        let expected = match (contract.reach, irreversible) {
            (Reach::HostOnly, _) => Policy::Refuse,
            (Reach::Anyone, true) => Policy::Ask,
            (Reach::Anyone, false) => Policy::Apply,
        };
        assert_eq!(contract.for_agent(), expected, "{kind:?}");
        if contract.reversal == Reversal::Undo {
            assert_eq!(contract.effect, Effect::Song, "{kind:?}");
        }
    }
}

fn keeps_its_contract(rig: &mut Rig, action: &Action) -> Result<(), TestCaseError> {
    let action = without_gestures(action);
    let contract = rig.editor.contract(&action);
    let open = rig.editor.song();
    let before = (rig.editor.project().cloned(), rig.editor.history_depth());
    let events = rig.events(action.clone());
    let after = (rig.editor.project().cloned(), rig.editor.history_depth());
    if rig.editor.song() != open {
        prop_assert_eq!(contract.effect, Effect::Library, "{:?}", action);
        return Ok(());
    }
    if contract.effect != Effect::Song {
        prop_assert_eq!(&after, &before, "{:?}", action);
    }
    if contract.reversal == Reversal::Undo && after.0 != before.0 {
        prop_assert_eq!(rejection(&events), None, "{:?}", action);
        rig.act(Action::Undo);
        prop_assert_eq!(rig.editor.project().cloned(), before.0, "{:?}", action);
        rig.act(Action::Redo);
        prop_assert_eq!(rig.editor.project().cloned(), after.0, "{:?}", action);
    }
    Ok(())
}

fn samples_of_every_kind() -> Vec<Action> {
    let mut runner = TestRunner::deterministic();
    let strategy = any_action();
    let mut taken: BTreeMap<(ActionKind, Option<ActionKind>), usize> = BTreeMap::new();
    let mut samples = Vec::new();
    for _ in 0..SAMPLES {
        let action = strategy.new_tree(&mut runner).expect("an action").current();
        let inner = match &action {
            Action::ByAgent { action, .. } => Some(action.kind()),
            _ => None,
        };
        let count = taken.entry((action.kind(), inner)).or_default();
        if *count < SAMPLES_PER_KIND {
            *count += 1;
            samples.push(action);
        }
    }
    samples
}

#[test]
fn every_kind_of_action_keeps_its_contract_on_an_open_song() {
    for action in samples_of_every_kind() {
        let (mut rig, _) = stopped_house();
        if let Err(failure) = keeps_its_contract(&mut rig, &action) {
            panic!("{failure}");
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn every_action_keeps_its_contract(actions in prop::collection::vec(any_action(), 1..40)) {
        let (mut rig, _) = stopped_house();
        for action in actions {
            keeps_its_contract(&mut rig, &action)?;
        }
    }

    #[test]
    fn the_state_the_agent_reads_is_what_a_screen_holds(
        actions in prop::collection::vec(any_action(), 1..40),
    ) {
        let (mut rig, _) = stopped_house();
        let mut held = Mirror::default();
        held.apply(rig.events(Action::Start));
        for action in actions {
            held.apply(rig.events(action));
        }
        let mut read = Mirror::default();
        read.apply(rig.editor.state());
        for key in ["catalog", "songs", "profile", "transport", "surface"] {
            prop_assert!(read.entities.contains_key(key), "{}", key);
        }
        prop_assert_eq!(read.entities.contains_key("song"), rig.editor.project().is_some());
        for (key, value) in read.entities {
            prop_assert_eq!(held.entities.get(&key), Some(&value), "{}", key);
        }
    }
}

#[test]
fn a_gesture_id_is_kept_where_it_names_the_gesture_to_cancel() {
    let cancel = Action::CancelGesture { gesture_id: GestureId(3) };
    assert_eq!(without_gestures(&cancel), cancel);
    let chain = ChainAddress::Master;
    let wet = Action::SetInsertWet { chain, slot: 0, wet: 0.5, gesture_id: Some(GestureId(3)) };
    let inside = Action::ByAgent { turn: TurnId(1), action: Box::new(wet) };
    let stripped = Action::SetInsertWet { chain, slot: 0, wet: 0.5, gesture_id: None };
    assert_eq!(
        without_gestures(&inside),
        Action::ByAgent { turn: TurnId(1), action: Box::new(stripped) }
    );
}
