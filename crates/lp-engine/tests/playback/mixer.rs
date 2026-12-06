use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{LEVEL, MIX_LEVEL, MIX_SEND_A};
use lp_module::ParamId;

const FIRST_TRACK: ChainPlace = ChainPlace::Track(TrackId(0));
const BUS_A: ChainPlace = ChainPlace::Bus(BusId(0));
const TRACK_EQ: ParamPlace = ParamPlace::TrackEq(TrackId(0));

fn insert(chain: ChainPlace, module_id: &str) -> Command {
    Command::SetInsert(SetInsert { chain, slot: SlotId(0), module: module(module_id) })
}

fn insert_mix(chain: ChainPlace, bypass: bool, wet: f32) -> Command {
    Command::SetInsertMix(SetInsertMix { chain, slot: SlotId(0), bypass, wet })
}

fn eq(place: ParamPlace, param: u16, value: f32) -> Command {
    Command::SetParam(SetParam { place, param: ParamId(param), value })
}

fn note(setup: &[Command]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(setup);
    rig.run(4_800);
    rig.send(&[live_on(0, 0, 57)]);
    rig.run(4_800);
    rig.send(&[live_off(0, 0, 57)]);
    rig.run(96_000);
    rig
}

fn tail(rig: &Rig) -> f32 {
    peak(&rig.left[24_000..]).max(peak(&rig.right[24_000..]))
}

#[test]
fn a_send_feeds_the_bus_and_only_as_much_as_it_is_open() {
    let bus = [insert(BUS_A, "lp.reverb")];
    let dry = note(&bus);
    assert!(tail(&dry) < 1.0e-6, "a closed send is dry");
    let wet = note(&[bus[0], mix(0, MIX_SEND_A, 1.0)]);
    assert!(tail(&wet) > 1.0e-3, "an open send rings: {}", tail(&wet));
    let half = note(&[bus[0], mix(0, MIX_SEND_A, 0.4)]);
    assert!(tail(&half) < tail(&wet) && tail(&half) > 1.0e-4);
}

#[test]
fn sends_are_after_the_fader() {
    let setup = [insert(BUS_A, "lp.reverb"), mix(0, MIX_SEND_A, 1.0), mix(0, MIX_LEVEL, 0.0)];
    assert!(tail(&note(&setup)) < 1.0e-6);
}

#[test]
fn an_insert_is_heard_and_its_wet_amount_scales_it() {
    let full = note(&[insert(FIRST_TRACK, "lp.delay"), insert_mix(FIRST_TRACK, false, 1.0)]);
    assert!(tail(&full) > 1.0e-3);
    let none = note(&[insert(FIRST_TRACK, "lp.delay"), insert_mix(FIRST_TRACK, false, 0.0)]);
    let plain = note(&[]);
    assert_eq!(none.left, plain.left, "fully dry is the untouched signal");
}

#[test]
fn bypass_is_the_untouched_signal_and_does_not_click() {
    let bypassed = note(&[insert(FIRST_TRACK, "lp.reverb"), insert_mix(FIRST_TRACK, true, 1.0)]);
    assert_eq!(bypassed.left, note(&[]).left);

    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[
        insert(FIRST_TRACK, "lp.reverb"),
        insert_mix(FIRST_TRACK, false, 0.0),
        live_on(0, 0, 33),
    ]);
    rig.run(24_000);
    let steepest = |s: &[f32]| s.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max);
    let before = steepest(&rig.left[12_000..]);
    let start = rig.left.len();
    rig.send(&[insert_mix(FIRST_TRACK, false, 1.0)]);
    rig.run(9_600);
    rig.send(&[insert_mix(FIRST_TRACK, true, 1.0)]);
    rig.run(9_600);
    assert!(steepest(&rig.left[start..]) < before * 2.0, "the change is a fade");
}

#[test]
fn removing_an_insert_restores_the_untouched_signal() {
    let removed = note(&[
        insert(FIRST_TRACK, "lp.delay"),
        Command::SetInsert(SetInsert {
            chain: FIRST_TRACK,
            slot: SlotId(0),
            module: ModuleNumber::NONE,
        }),
    ]);
    assert_eq!(removed.left, note(&[]).left);
}

#[test]
fn an_effect_tail_ends_in_exact_silence() {
    let mut rig = note(&[insert(BUS_A, "lp.reverb"), mix(0, MIX_SEND_A, 1.0)]);
    rig.run(48_000 * 30);
    assert!(rig.run(4_800).iter().all(|sample| *sample == 0.0));
}

#[test]
fn starting_the_transport_clears_old_effect_tails() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[
        insert(BUS_A, "lp.reverb"),
        mix(0, MIX_SEND_A, 1.0),
        Command::SetPattern(pattern(0, 1, &[])),
    ]);
    rig.run(4_800);
    rig.send(&[live_on(0, 0, 57)]);
    rig.run(4_800);
    rig.send(&[live_off(0, 0, 57)]);
    rig.run(9_600);
    assert!(peak(&rig.run(2_400)) > 1.0e-3, "ringing");
    rig.send(&[play(0)]);
    rig.run(2_400);
    assert!(peak(&rig.run(9_600)) < 1.0e-6);
}

#[test]
fn a_flat_eq_is_the_untouched_signal() {
    let moved = note(&[eq(TRACK_EQ, 0, 0.9), eq(TRACK_EQ, 5, 0.9)]);
    assert_eq!(moved.left, note(&[]).left);
}

#[test]
fn eq_bands_boost_and_cut_where_they_sit() {
    let rms = |rig: &Rig| {
        let window = &rig.left[6_000..9_000];
        (window.iter().map(|s| s * s).sum::<f32>() / 3_000.0).sqrt()
    };
    let flat = rms(&note(&[]));
    for place in [TRACK_EQ, ParamPlace::MasterEq] {
        let cut = rms(&note(&[eq(place, 0, 0.67), eq(place, 1, 0.0)]));
        let boost = rms(&note(&[eq(place, 0, 0.67), eq(place, 1, 0.8)]));
        assert!(cut < flat * 0.4, "cut {cut} against {flat}");
        assert!(boost > flat * 1.8, "boost {boost} against {flat}");
    }
}

#[test]
fn the_limiter_keeps_any_mix_below_full_scale() {
    let mut rig = Rig::new();
    for track in 0..16 {
        rig.send(&melodic(track, u16::from(track)));
        rig.send(&[mix(track, MIX_LEVEL, 1.0), shell(u16::from(track), LEVEL, 1.0)]);
    }
    rig.run(4_800);
    for track in 0..16 {
        rig.send(&[live_on(track, 0, 40), live_on(track, 0, 47), live_on(track, 0, 52)]);
    }
    rig.run(48_000);
    let loudest = peak(&rig.left).max(peak(&rig.right));
    assert!(loudest <= 1.0, "peak {loudest}");
    assert!(loudest > 0.7, "and the mix is still loud: {loudest}");
}

#[test]
fn a_quiet_mix_passes_the_limiter_untouched() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[mix(0, MIX_LEVEL, 0.3), live_on(0, 0, 57)]);
    rig.run(24_000);
    let quiet = peak(&rig.left[12_000..]);
    let mut louder = Rig::new();
    louder.send(&melodic(0, 0)).send(&[mix(0, MIX_LEVEL, 0.3 + 6.0 / 66.0), live_on(0, 0, 57)]);
    louder.run(24_000);
    let ratio = peak(&louder.left[12_000..]) / quiet;
    assert!((ratio - 1.995).abs() < 0.02, "six decibels is a factor of two: {ratio}");
}

#[test]
fn kit_row_level_pan_and_send_shape_only_that_row() {
    let row = |param: ParamId, value| {
        Command::SetParam(SetParam {
            place: ParamPlace::KitRowMix(TrackId(0), RowId(1)),
            param,
            value,
        })
    };
    let mut rig = Rig::new();
    rig.send(&[
        kit(0),
        instrument(0, "lp.drum"),
        kit_row(0, 0, 0, ChokeGroup::NONE),
        kit_row(0, 1, 0, ChokeGroup::NONE),
        row(MIX_LEVEL, 0.0),
    ]);
    rig.run(4_800);
    rig.send(&[live_on(0, 1, 36)]);
    assert_eq!(peak(&rig.run(9_600)), 0.0, "row 1 is down");
    rig.send(&[live_on(0, 0, 36)]);
    assert!(peak(&rig.run(9_600)) > 0.01, "row 0 is not");
}

#[test]
fn muting_or_soloing_past_a_kit_silences_its_row_sends_too() {
    let tail = |mute: u8, other_solo: u8| {
        let mut rig = Rig::new();
        rig.send(&[
            kit(0),
            instrument(0, "lp.drum"),
            kit_row(0, 0, 0, ChokeGroup::NONE),
            insert(BUS_A, "lp.reverb"),
            Command::SetParam(SetParam {
                place: ParamPlace::KitRowMix(TrackId(0), RowId(0)),
                param: MIX_SEND_A,
                value: 1.0,
            }),
            Command::SetTrackState(SetTrackState { track: TrackId(0), mute, solo: 0 }),
            Command::SetTrackState(SetTrackState { track: TrackId(1), mute: 0, solo: other_solo }),
        ]);
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 36)]);
        peak(&rig.run(48_000))
    };
    assert!(tail(0, 0) > 0.01);
    assert_eq!(tail(1, 0), 0.0);
    assert_eq!(tail(0, 1), 0.0);
}

#[test]
fn the_newest_insert_wins_however_close_the_replacements_are() {
    for wait in 0..24 {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&[insert(FIRST_TRACK, "lp.reverb")]);
        rig.send(&[live_on(0, 0, 57)]);
        rig.run(4_800);
        rig.send(&[insert(FIRST_TRACK, "lp.delay")]);
        rig.run_in(wait * 16, 16);
        rig.send(&[Command::SetInsert(SetInsert {
            chain: FIRST_TRACK,
            slot: SlotId(0),
            module: ModuleNumber::NONE,
        })]);
        rig.run(9_600);
        rig.send(&[live_off(0, 0, 57)]);
        rig.run(24_000);
        let left = peak(&rig.run(48_000));
        assert_eq!(left, 0.0, "replaced {wait} sub-blocks into the fade");
    }
}

fn listen(chain: ChainPlace, source: TrackId) -> Command {
    Command::SetInsertSidechain(SetInsertSidechain { chain, slot: SlotId(0), source })
}

fn squash(place: ParamPlace) -> [Command; 4] {
    [("amount", 1.0), ("ratio", 1.0), ("attack", 0.0), ("release", 0.6)].map(|(help, value)| {
        Command::SetParam(SetParam { place, param: param_of("lp.compressor", help), value })
    })
}

fn kick_on(track: u8) -> Vec<Command> {
    let row = kit_row(track, 0, 9, ChokeGroup::NONE);
    vec![kit(track), instrument(9, "lp.drum"), row]
}

fn ducked(kick: u8, pad: u8, source: TrackId) -> (f32, f32) {
    let chain = ChainPlace::Track(TrackId(pad));
    let place = ParamPlace::TrackInsert(TrackId(pad), SlotId(0));
    let mut rig = Rig::new();
    rig.send(&melodic(pad, 0)).send(&kick_on(kick)).send(&[
        insert(chain, "lp.compressor"),
        listen(chain, source),
        mix(pad, MIX_LEVEL, 0.4),
        Command::SetFocus(SetFocus { track: TrackId(pad), insert: None }),
        Command::SetInsertMix(SetInsertMix { chain, slot: SlotId(0), bypass: false, wet: 1.0 }),
    ]);
    rig.send(&squash(place));
    rig.run(4_800);
    rig.send(&[live_on(pad, 0, 57)]);
    rig.run(24_000);
    let pad_peak = |rig: &Rig| rig.last().track_peaks[usize::from(pad)];
    let alone = pad_peak(&rig);
    rig.send(&[live_on(kick, 0, 36)]);
    rig.run(1_600);
    rig.run(1_600);
    (alone, pad_peak(&rig))
}

#[test]
fn a_compressor_listening_to_another_track_ducks_under_it_in_either_track_order() {
    for (kick, pad) in [(0, 5), (5, 0)] {
        let (alone, under) = ducked(kick, pad, TrackId(kick));
        assert!(under < 0.3 * alone, "{under} under the kick, {alone} alone");
    }
    let (alone, beside) = ducked(0, 5, TrackId(7));
    assert!(beside > 0.8 * alone, "a silent source ducks nothing: {beside} {alone}");
}

#[test]
fn the_sidechain_is_the_source_after_its_fader_one_sub_block_late() {
    let played = |kick: u8, pad: u8, hit: bool| {
        let chain = ChainPlace::Track(TrackId(pad));
        let mut rig = Rig::new();
        rig.send(&melodic(pad, 0)).send(&kick_on(kick)).send(&[insert(chain, "lp.compressor")]);
        rig.send(&squash(ParamPlace::TrackInsert(TrackId(pad), SlotId(0))));
        rig.send(&[listen(chain, TrackId(kick)), mix(kick, MIX_LEVEL, 0.0)]);
        rig.run(4_800);
        rig.send(&[live_on(pad, 0, 57)]);
        rig.run(24_000);
        if hit {
            rig.send(&[live_on(kick, 0, 36)]);
        }
        rig.run(9_600);
        rig.left
    };
    assert_eq!(played(0, 5, true), played(0, 5, false), "a faded-down source ducks nothing");
    let ducked = |kick: u8| {
        let chain = ChainPlace::Track(TrackId(5));
        let mut rig = Rig::new();
        rig.send(&melodic(5, 0)).send(&melodic(kick, 1)).send(&[insert(chain, "lp.compressor")]);
        rig.send(&squash(ParamPlace::TrackInsert(TrackId(5), SlotId(0))));
        rig.send(&[listen(chain, TrackId(kick))]);
        rig.run(4_800);
        rig.send(&[live_on(5, 0, 57)]);
        rig.run(4_800);
        rig.send(&[live_on(kick, 0, 45)]);
        rig.run(4_800);
        rig.left
    };
    let difference = ducked(0)
        .iter()
        .zip(&ducked(6))
        .fold(0.0_f32, |most, (one, other)| most.max((one - other).abs()));
    assert!(difference < 1.0e-6, "track order never matters: {difference}");
}

#[test]
fn a_bus_compressor_hears_its_source_while_the_bus_is_still_silent() {
    let first_moment = |source| {
        let place = ParamPlace::BusInsert(BusId(0), SlotId(0));
        let mut rig = Rig::new();
        rig.send(&melodic(5, 0)).send(&melodic(0, 1)).send(&[
            insert(BUS_A, "lp.compressor"),
            listen(BUS_A, source),
            mix(5, MIX_SEND_A, 1.0),
        ]);
        rig.send(&squash(place));
        let attack = param_of("lp.compressor", "attack");
        rig.send(&[Command::SetParam(SetParam { place, param: attack, value: 1.0 })]);
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 45)]);
        rig.run(24_000);
        rig.send(&[live_on(5, 0, 69)]);
        rig.run(1_200)
    };
    let dry_only = {
        let mut rig = Rig::new();
        rig.send(&melodic(5, 0)).send(&melodic(0, 1));
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 45)]);
        rig.run(24_000);
        rig.send(&[live_on(5, 0, 69)]);
        rig.run(1_200)
    };
    let through_the_bus = |played: &[f32]| {
        played.iter().zip(&dry_only).fold(0.0_f32, |most, (all, dry)| most.max((all - dry).abs()))
    };
    let ducked = through_the_bus(&first_moment(TrackId(0)));
    let free = through_the_bus(&first_moment(TrackId(9)));
    assert!(ducked < 0.5 * free, "{ducked} {free}");
}

#[test]
fn replacing_an_insert_forgets_what_it_listened_to() {
    let steady = |relisten: bool| {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&[insert(FIRST_TRACK, "lp.compressor")]);
        rig.send(&[listen(FIRST_TRACK, TrackId(9))]);
        rig.send(&[insert(FIRST_TRACK, "lp.compressor")]);
        if relisten {
            rig.send(&[listen(FIRST_TRACK, TrackId(9))]);
        }
        rig.send(&squash(ParamPlace::TrackInsert(TrackId(0), SlotId(0))));
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 57)]);
        peak(&rig.run(24_000)[12_000..])
    };
    assert!(steady(false) < 0.5 * steady(true), "it compresses its own input again");
}

#[test]
fn the_engine_is_silent_only_when_every_note_and_tail_has_ended() {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[insert(BUS_A, "lp.reverb"), mix(0, MIX_SEND_A, 1.0)]);
    rig.run(4_800);
    assert!(rig.audio.is_silent(), "nothing has sounded");
    rig.send(&[live_on(0, 0, 57)]);
    rig.run(4_800);
    assert!(!rig.audio.is_silent(), "a note sounds");
    rig.send(&[live_off(0, 0, 57)]);
    rig.run(24_000);
    assert!(!rig.audio.is_silent(), "the reverb rings");
    let mut waited = 0;
    while !rig.audio.is_silent() {
        rig.run(4_800);
        waited += 1;
        assert!(waited < 600, "it rings for ever");
    }
    assert_eq!(peak(&rig.run(48_000)), 0.0);
}

#[test]
fn control_is_settled_once_the_audio_half_has_taken_every_command() {
    let mut rig = Rig::new();
    let inserts: Vec<Command> = (0..4)
        .flat_map(|slot| {
            (0..8).map(move |track| {
                let chain = ChainPlace::Track(TrackId(track));
                let module = module("lp.reverb");
                Command::SetInsert(SetInsert { chain, slot: SlotId(slot), module })
            })
        })
        .collect();
    assert!(rig.control.is_settled());
    rig.send(&inserts);
    assert!(!rig.control.is_settled(), "32 effects are more than it builds at once");
    let mut quanta = 0;
    while !rig.control.is_settled() {
        rig.run(128);
        quanta += 1;
        assert!(quanta < 100);
    }
    assert!(quanta > 2);
}

fn full_send_through_a_delay() -> [Command; 4] {
    let feedback = param_of("lp.delay", "feedback");
    let place = ParamPlace::BusInsert(BusId(0), SlotId(0));
    [
        insert(BUS_A, "lp.delay"),
        Command::SetParam(SetParam { place, param: feedback, value: 0.0 }),
        insert_mix(BUS_A, false, 1.0),
        mix(0, MIX_SEND_A, 1.0),
    ]
}

fn first_moment(setup: &[Command], idle: usize) -> Vec<f32> {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(setup);
    rig.run(idle);
    rig.send(&[live_on(0, 0, 57)]);
    rig.run(720)
}

#[test]
fn the_first_hit_into_a_silent_bus_or_track_is_fully_wet() {
    for idle in [0, 4_800, 48_000] {
        let dry = first_moment(&[], idle);
        assert!(peak(&dry) > 0.01);
        let sent = first_moment(&full_send_through_a_delay(), idle);
        assert_eq!(sent, dry, "an echo on a send adds nothing yet, after {idle} idle frames");
        let on_the_track = [insert(FIRST_TRACK, "lp.delay"), insert_mix(FIRST_TRACK, false, 1.0)];
        let wet = first_moment(&on_the_track, idle);
        assert_eq!(peak(&wet), 0.0, "only the echo, after {idle} idle frames");
    }
}

#[test]
fn a_bypass_sent_to_an_idle_bus_holds_from_the_first_sound() {
    let after_a_note = |setup: &[Command], change: &[Command]| {
        let mut rig = note(setup);
        rig.send(change);
        rig.run(4_800);
        rig.send(&[live_on(0, 0, 57)]);
        rig.run(720)
    };
    let dry = after_a_note(&[], &[]);
    let bypassed = after_a_note(&full_send_through_a_delay(), &[insert_mix(BUS_A, true, 1.0)]);
    let doubled: Vec<f32> = dry.iter().map(|sample| 2.0 * sample).collect();
    assert_eq!(bypassed, doubled, "a bypassed send returns what it is sent");
}

#[test]
fn an_eq_set_before_the_first_sound_shapes_it_from_the_start() {
    let cut = [1, 4, 7, 10].map(|band| eq(TRACK_EQ, band, 0.0));
    let passed =
        |idle| peak(&first_moment(&cut, idle)[..80]) / peak(&first_moment(&[], idle)[..80]);
    let (at_once, long_after) = (passed(0), passed(48_000));
    assert!((at_once - long_after).abs() < 0.1 * long_after, "{at_once} {long_after}");
}

#[test]
fn every_long_lived_state_rests_at_exact_zero_so_the_engine_is_skipped() {
    use lp_engine::params::{CUTOFF, FILTER_MODE, RESONANCE};
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&[
        shell(0, FILTER_MODE, 1.0),
        shell(0, CUTOFF, 0.4),
        shell(0, RESONANCE, 0.95),
        shell(0, LEVEL, 1.0),
        mix(0, MIX_LEVEL, 1.0),
        mix(0, MIX_SEND_A, 1.0),
        eq(TRACK_EQ, 0, 0.2),
        eq(TRACK_EQ, 1, 1.0),
        eq(TRACK_EQ, 2, 1.0),
        eq(ParamPlace::BusEq(BusId(0)), 3, 0.9),
        eq(ParamPlace::BusEq(BusId(0)), 4, 0.0),
        eq(ParamPlace::MasterEq, 6, 0.6),
        eq(ParamPlace::MasterEq, 7, 1.0),
        insert(FIRST_TRACK, "lp.compressor"),
        insert(BUS_A, "lp.compressor"),
    ]);
    rig.run(4_800);
    rig.send(&[live_on(0, 0, 40), live_on(0, 0, 47), live_on(0, 0, 52)]);
    rig.run(48_000);
    assert!(peak(&rig.left) > 0.7, "the limiter is driven: {}", peak(&rig.left));
    rig.send(&[live_off(0, 0, 40), live_off(0, 0, 47), live_off(0, 0, 52)]);
    let mut waited = 0;
    while !rig.audio.is_silent() {
        let tail = rig.run(4_800);
        let subnormal = tail.iter().find(|sample| sample.is_subnormal());
        assert_eq!(subnormal, None, "after {waited} windows");
        waited += 1;
        assert!(waited < 200, "the filters, EQs and compressors ring for ever");
    }
    assert!(rig.run(48_000).iter().all(|sample| sample.to_bits() == 0));
}
