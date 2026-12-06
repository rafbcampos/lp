use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::LEVEL;
use lp_engine::reply::Telemetry;

const TRACK: ChainPlace = ChainPlace::Track(TrackId(0));

fn insert(chain: ChainPlace, slot: u8, module_id: &str) -> Command {
    Command::SetInsert(SetInsert { chain, slot: SlotId(slot), module: module(module_id) })
}

fn insert_param(slot: u8, module_id: &str, help: &str, value: f32) -> Command {
    Command::SetParam(SetParam {
        place: ParamPlace::TrackInsert(TrackId(0), SlotId(slot)),
        param: param_of(module_id, help),
        value,
    })
}

fn focus(insert: Option<(ChainPlace, u8)>) -> Command {
    Command::SetFocus(SetFocus {
        track: TrackId(0),
        insert: insert.map(|(chain, slot)| (chain, SlotId(slot))),
    })
}

fn compressed(level: f32, bypass: bool, focused: Option<(ChainPlace, u8)>) -> (f32, Telemetry) {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[
        shell(0, LEVEL, level),
        insert(TRACK, 0, "lp.compressor"),
        insert_param(0, "lp.compressor", "character", 0.0),
        insert_param(0, "lp.compressor", "amount", 0.8),
        insert_param(0, "lp.compressor", "ratio", 0.6),
        insert(TRACK, 1, "lp.reverb"),
        Command::SetInsertMix(SetInsertMix {
            chain: TRACK,
            slot: SlotId(1),
            bypass: true,
            wet: 1.0,
        }),
        Command::SetInsertMix(SetInsertMix { chain: TRACK, slot: SlotId(0), bypass, wet: 1.0 }),
        focus(focused),
        live_on(0, 0, 45),
    ]);
    rig.run(48_000);
    let window = &rig.left[40_000..48_000];
    let rms = (window.iter().map(|x| x * x).sum::<f32>() / 8_000.0).sqrt();
    (20.0 * rms.log10(), rig.last())
}

#[test]
fn telemetry_carries_the_reduction_the_focused_compressor_applied() {
    let slot = Some((TRACK, 0));
    let (loud, metered) = compressed(1.0, false, slot);
    let (loud_dry, _) = compressed(1.0, true, slot);
    let (quiet, _) = compressed(0.05, false, slot);
    let (quiet_dry, _) = compressed(0.05, true, slot);
    let makeup = quiet - quiet_dry;
    let applied = makeup - (loud - loud_dry);
    assert_eq!(metered.metered, 1);
    let shown = metered.meter;
    assert!(applied > 3.0, "the loud note is turned down: {applied} dB");
    assert!((shown - applied).abs() < 1.0, "telemetry shows {shown} dB, {applied} dB was applied");
}

#[test]
fn only_the_focused_slot_reports_and_an_effect_without_a_meter_reports_none() {
    for focused in [None, Some((TRACK, 1)), Some((TRACK, 2)), Some((ChainPlace::Master, 0))] {
        let (_, telemetry) = compressed(1.0, false, focused);
        assert_eq!(telemetry.metered, 0, "{focused:?}");
    }
    let (_, bypassed) = compressed(1.0, true, Some((TRACK, 0)));
    assert_eq!(bypassed.metered, 0, "a bypassed compressor reduces nothing that is heard");
}
