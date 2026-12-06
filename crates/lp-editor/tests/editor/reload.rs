use lp_editor::protocol::{Action, ParamAddress};
use lp_engine::params::{CUTOFF, ENV_AMOUNT, LFO_AMOUNT, LFO_RATE};
use lp_model::{InstrumentId, ModKind, ModTarget, PatternId, TrackId};

use crate::properties::{lap_blocks, render, send, stopped_house};
use crate::support::Rig;

const BASS: TrackId = TrackId(1);

fn bass(rig: &Rig) -> InstrumentId {
    rig.editor.project().expect("open").tracks[BASS.index()].instrument(0).expect("a bass")
}

fn must(rig: &mut Rig, stream: &mut Vec<u8>, action: &Action) {
    let before = rig.editor.project().cloned();
    stream.extend(send(rig, action.clone()));
    assert_ne!(rig.editor.project().cloned(), before, "{action:?} changed nothing");
}

fn heard(rig: &mut Rig, mut edited: Vec<u8>) -> (Vec<u32>, Vec<u32>) {
    edited.extend(send(rig, Action::SelectPattern { pattern: PatternId(0) }));
    edited.extend(send(rig, Action::Stop));
    let reloaded = send(rig, Action::EngineReady);
    let play = send(rig, Action::Play);
    let lap = lap_blocks(rig);
    (render(&edited, &play, lap), render(&reloaded, &play, lap))
}

fn turn(instrument: InstrumentId, slot: u8, param: lp_module::ParamId, value: f32) -> Action {
    Action::SetParam {
        address: ParamAddress::InstrumentSlot { instrument, slot, param: param.into() },
        value,
        gesture_id: None,
    }
}

fn an_envelope_swelling_an_lfo(envelope_slot: u8, lfo_slot: u8, swell: bool) -> (Rig, Vec<u8>) {
    let (mut rig, mut edited) = stopped_house();
    let instrument = bass(&rig);
    let lfo = Action::SetModSlot { instrument, slot: lfo_slot, kind: Some(ModKind::Lfo) };
    must(&mut rig, &mut edited, &lfo);
    let cutoff = ModTarget::Shell { param: CUTOFF.into() };
    edited.extend(send(
        &mut rig,
        Action::SetModTarget { instrument, slot: lfo_slot, target: cutoff },
    ));
    must(&mut rig, &mut edited, &turn(instrument, lfo_slot, LFO_RATE, 0.6));
    let envelope =
        Action::SetModSlot { instrument, slot: envelope_slot, kind: Some(ModKind::Envelope) };
    must(&mut rig, &mut edited, &envelope);
    let amount = ModTarget::Slot { slot: lfo_slot, param: LFO_AMOUNT.into() };
    must(
        &mut rig,
        &mut edited,
        &Action::SetModTarget { instrument, slot: envelope_slot, target: amount },
    );
    if swell {
        must(&mut rig, &mut edited, &turn(instrument, envelope_slot, ENV_AMOUNT, 1.0));
    }
    (rig, edited)
}

#[test]
fn the_probe_hears_an_envelope_that_swells_an_lfo() {
    let (mut with, edited) = an_envelope_swelling_an_lfo(0, 1, true);
    let (mut without, plain) = an_envelope_swelling_an_lfo(0, 1, false);
    let (swelling, _) = heard(&mut with, edited);
    let (still, _) = heard(&mut without, plain);
    assert!(!swelling.iter().eq(&still), "the envelope on the LFO's amount cannot be heard");
}

#[test]
fn a_slot_that_moves_a_later_slot_sounds_the_same_after_the_song_is_opened_again() {
    let (mut rig, edited) = an_envelope_swelling_an_lfo(0, 1, true);
    let (edited, reloaded) = heard(&mut rig, edited);
    assert!(
        edited.iter().eq(&reloaded),
        "the commands of the edits and the commands of a reload must leave the engine the same"
    );
}

#[test]
fn a_slot_that_moves_an_earlier_slot_sounds_the_same_after_the_song_is_opened_again() {
    let (mut rig, edited) = an_envelope_swelling_an_lfo(1, 0, true);
    let (edited, reloaded) = heard(&mut rig, edited);
    assert!(edited.iter().eq(&reloaded), "edits and a reload leave the engine the same");
}
