use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{MIX_LEVEL, MIX_SEND_A};
use lp_engine::reply::{
    CHAIN_STAGE_EQ, CHAIN_STAGE_IN, CHAIN_STAGES, STAGE_BUSES, STAGE_INSERTS, Telemetry,
};
use lp_engine::{HEADER_BYTES, Limits};

const TRACK: ChainPlace = ChainPlace::Track(TrackId(0));
const BUS_A: ChainPlace = ChainPlace::Bus(BusId(0));
const AFTER_FIRST: usize = CHAIN_STAGE_IN + 1;
const AFTER_SECOND: usize = CHAIN_STAGE_IN + 2;

fn insert(chain: ChainPlace, slot: u8, module_id: &str) -> Command {
    Command::SetInsert(SetInsert { chain, slot: SlotId(slot), module: module(module_id) })
}

fn insert_mix(chain: ChainPlace, slot: u8, bypass: bool, wet: f32) -> Command {
    Command::SetInsertMix(SetInsertMix { chain, slot: SlotId(slot), bypass, wet })
}

fn focus(track: u8) -> Command {
    Command::SetFocus(SetFocus { track: TrackId(track), insert: None })
}

fn held_note(setup: &[Command]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[focus(0)]).send(setup).send(&[live_on(0, 0, 57)]);
    rig.run(24_000);
    rig
}

fn heard_through(setup: &[Command]) -> Telemetry {
    held_note(setup).last()
}

fn bus_a(telemetry: &Telemetry) -> [f32; CHAIN_STAGES] {
    let buses = telemetry.stages_buses;
    core::array::from_fn(|stage| buses[stage])
}

#[test]
fn every_stage_of_an_untouched_path_carries_the_level_that_entered_it() {
    let heard = heard_through(&[]);
    let (track, master) = (heard.stages_track, heard.stages_master);
    let (fader, peaks) = (heard.stage_fader, heard.track_peaks);
    assert!(track[CHAIN_STAGE_IN] > 0.05, "the source sounds: {}", track[CHAIN_STAGE_IN]);
    assert_eq!(track, [track[CHAIN_STAGE_IN]; CHAIN_STAGES], "empty sockets and a flat EQ pass");
    assert_eq!(fader, peaks[0], "after the fader is what the track meter shows");
    assert_eq!(fader, track[CHAIN_STAGE_EQ], "the fader rests at unity and the pan in the middle");
    assert_eq!(master, [fader; CHAIN_STAGES], "one dry track is all the master receives");
    assert_eq!(bus_a(&heard), [0.0; CHAIN_STAGES], "a closed send feeds the bus nothing");
}

#[test]
fn a_bypassed_insert_reports_its_input_and_a_working_one_reports_what_it_made() {
    let chain = [
        insert(TRACK, 0, "lp.distortion"),
        insert_mix(TRACK, 0, true, 1.0),
        insert(TRACK, 1, "lp.filter"),
        Command::SetParam(SetParam {
            place: ParamPlace::TrackInsert(TrackId(0), SlotId(1)),
            param: param_of("lp.filter", "cutoff"),
            value: 0.0,
        }),
    ];
    let heard = heard_through(&chain);
    let track = heard.stages_track;
    assert_eq!(track[AFTER_FIRST], track[CHAIN_STAGE_IN], "bypassed: out is in");
    let drop = 20.0 * (track[AFTER_SECOND] / track[AFTER_FIRST]).log10();
    assert!(drop < -12.0, "the closed filter is where the level falls: {drop} dB");
    assert_eq!(track[CHAIN_STAGE_EQ], track[AFTER_SECOND], "nothing after it changes the level");
}

#[test]
fn a_closed_fader_is_the_silent_stage_and_a_send_is_taken_after_it() {
    let sent = [insert(BUS_A, 0, "lp.delay"), mix(0, MIX_SEND_A, 1.0)];
    let open = heard_through(&sent);
    let fader = open.stage_fader;
    assert_eq!(bus_a(&open)[CHAIN_STAGE_IN], fader, "a full send carries the faded track");
    assert!(bus_a(&open)[CHAIN_STAGE_EQ] > 0.0, "the bus comes out sounding");
    let master = open.stages_master;
    assert!(master[CHAIN_STAGE_IN] > 0.0);

    let closed = heard_through(&[sent[0], sent[1], mix(0, MIX_LEVEL, 0.0)]);
    let track = closed.stages_track;
    assert!(track[CHAIN_STAGE_EQ] > 0.05, "the sound reaches the fader");
    assert_eq!({ closed.stage_fader }, 0.0, "and stops there");
    assert_eq!(bus_a(&closed), [0.0; CHAIN_STAGES]);
    assert_eq!({ closed.stages_master }, [0.0; CHAIN_STAGES]);
}

#[test]
fn the_track_stages_follow_the_focus_while_buses_and_master_hear_everyone() {
    let heard = heard_through(&[mix(0, MIX_SEND_A, 0.5), focus(1)]);
    assert_eq!({ heard.stages_track }, [0.0; CHAIN_STAGES], "the focused track is silent");
    assert_eq!({ heard.stage_fader }, 0.0);
    assert!(bus_a(&heard)[CHAIN_STAGE_IN] > 0.0, "the other track still feeds the bus");
    let master = heard.stages_master;
    assert!(master[CHAIN_STAGE_IN] > 0.0, "and the master");
}

#[test]
fn every_stage_comes_to_exact_rest_when_the_sound_ends() {
    let mut rig = held_note(&[
        insert(TRACK, 0, "lp.delay"),
        insert(BUS_A, 0, "lp.reverb"),
        mix(0, MIX_SEND_A, 1.0),
    ]);
    rig.send(&[live_off(0, 0, 57)]);
    rig.run(48_000 * 30);
    let rest = rig.last();
    assert_eq!({ rest.stages_track }, [0.0; CHAIN_STAGES]);
    assert_eq!({ rest.stage_fader }, 0.0);
    assert_eq!({ rest.stages_buses }, [0.0; STAGE_BUSES * CHAIN_STAGES]);
    assert_eq!({ rest.stages_master }, [0.0; CHAIN_STAGES]);
}

#[test]
fn the_record_has_a_stage_for_every_socket_of_the_full_engine_and_stays_small() {
    assert_eq!(STAGE_INSERTS, usize::from(Limits::FULL.inserts));
    assert_eq!(STAGE_BUSES, usize::from(Limits::FULL.buses));
    assert_eq!(CHAIN_STAGES, STAGE_INSERTS + 2);
    assert_eq!(HEADER_BYTES + size_of::<Telemetry>(), 260);
}
