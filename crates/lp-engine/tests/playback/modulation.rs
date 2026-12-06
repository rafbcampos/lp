use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{
    CUTOFF, ENV_AMOUNT, ENV_ATTACK, ENV_DECAY, ENV_SUSTAIN, FILTER_MODE, LEVEL, LFO_AMOUNT,
    LFO_RATE, LFO_SHAPE, LFO_SYNC,
};

const SQUARE: f32 = 0.75;
const ONE_BEAT: f32 = 5.0 / 7.0;
const BEAT_FRAMES: usize = 24_000;

fn saw(setup: &[Command]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0))
        .send(&[source(0, param_of("lp.va", "drift"), 0.0), shell(0, CUTOFF, 0.35)]);
    rig.send(setup);
    rig.run(256);
    rig
}

fn cutoff_envelope(amount: f32) -> Vec<Command> {
    vec![
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Shell(CUTOFF)),
        slot_param(0, 0, ENV_ATTACK, 0.0),
        slot_param(0, 0, ENV_DECAY, 0.8),
        slot_param(0, 0, ENV_SUSTAIN, 0.0),
        slot_param(0, 0, ENV_AMOUNT, amount),
    ]
}

fn held_note(rig: &mut Rig, pitch: u8, frames: usize) -> Vec<f32> {
    rig.send(&[live_on(0, 0, pitch)]);
    rig.run(frames)
}

#[test]
fn an_envelope_on_the_cutoff_opens_the_filter_then_lets_it_close() {
    let plain = held_note(&mut saw(&[]), 45, 144_000);
    let swept = held_note(&mut saw(&cutoff_envelope(1.0)), 45, 144_000);
    let (early, late) = (brightness(&swept[..2_400]), brightness(&swept[120_000..]));
    assert!(early > 10.0 * brightness(&plain[..2_400]), "bright at the start: {early}");
    let steady = brightness(&plain[120_000..]);
    assert!((late - steady).abs() < 0.1 * steady, "closed again: {late} against {steady}");
}

#[test]
fn a_negative_amount_moves_the_other_way() {
    let plain = held_note(&mut saw(&[]), 45, 9_600);
    let closed = held_note(&mut saw(&cutoff_envelope(0.0)), 45, 9_600);
    assert!(brightness(&closed[..2_400]) < 0.6 * brightness(&plain[..2_400]));
}

#[test]
fn a_slot_with_no_amount_changes_nothing() {
    let plain = held_note(&mut saw(&[]), 45, 24_000);
    let idle = held_note(&mut saw(&cutoff_envelope(0.5)), 45, 24_000);
    assert_eq!(idle, plain);
}

#[test]
fn every_voice_has_its_own_envelope() {
    let mut rig = saw(&cutoff_envelope(1.0));
    let first = held_note(&mut rig, 45, 144_000);
    let settled = brightness(&first[130_000..]);
    let second = held_note(&mut rig, 52, 2_400);
    assert!(brightness(&second) > 5.0 * settled, "the second note sweeps from the top");
}

fn tremolo(sync: f32) -> Vec<Command> {
    vec![
        shell(0, CUTOFF, 1.0),
        mod_slot(0, 1, ModKind::Lfo, ModTarget::Shell(LEVEL)),
        slot_param(0, 1, LFO_SHAPE, SQUARE),
        slot_param(0, 1, LFO_RATE, 0.5),
        slot_param(0, 1, LFO_SYNC, sync),
        slot_param(0, 1, LFO_AMOUNT, 1.0),
    ]
}

#[test]
fn a_free_lfo_starts_again_with_every_note() {
    let mut rig = saw(&tremolo(0.0));
    let first = held_note(&mut rig, 45, 30_000);
    rig.send(&[live_off(0, 0, 45)]);
    rig.run(7_776);
    let second = held_note(&mut rig, 45, 30_000);
    assert!(loudness(&first) > 0.01);
    let quarters: Vec<f32> = first.chunks(7_500).map(loudness).collect();
    let spread = quarters.iter().fold(0.0_f32, |most, level| most.max(*level))
        / quarters.iter().fold(f32::MAX, |least, level| least.min(*level));
    assert!(spread > 1.5, "the level moves: {quarters:?}");
    assert_eq!(second, first);
}

fn level_by_half_beat(rig: &mut Rig, wait: usize) -> Vec<f32> {
    rig.send(&clip(0, 0, &[])).send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
    rig.run(wait);
    let heard = held_note(rig, 45, 2 * BEAT_FRAMES);
    heard.chunks(BEAT_FRAMES / 2).map(loudness).collect()
}

#[test]
fn a_synced_lfo_follows_the_beat_whenever_the_note_starts() {
    let on_the_beat = level_by_half_beat(&mut saw(&tremolo(ONE_BEAT)), 0);
    let off_the_beat = level_by_half_beat(&mut saw(&tremolo(ONE_BEAT)), BEAT_FRAMES / 2);
    let [loud, quiet, ..] = on_the_beat[..] else { panic!("two beats") };
    assert!(loud > 1.5 * quiet, "{on_the_beat:?}");
    let [first, second, ..] = off_the_beat[..] else { panic!("two beats") };
    assert!(second > 1.5 * first, "the second half of the beat is the quiet one: {off_the_beat:?}");
}

#[test]
fn a_slot_can_move_another_slots_amount() {
    let lifted = [
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Slot(ModSlotId(1), LFO_AMOUNT)),
        slot_param(0, 0, ENV_SUSTAIN, 1.0),
        slot_param(0, 0, ENV_AMOUNT, 1.0),
    ];
    let mut still = tremolo(0.0);
    still.push(slot_param(0, 1, LFO_AMOUNT, 0.5));
    let flat = held_note(&mut saw(&still), 45, 30_000);
    let mut moved = still.clone();
    moved.extend(lifted);
    let moving = held_note(&mut saw(&moved), 45, 30_000);
    let full = held_note(&mut saw(&tremolo(0.0)), 45, 30_000);
    assert_ne!(moving, flat);
    let difference: Vec<f32> = moving.iter().zip(&full).map(|(a, b)| a - b).collect();
    assert!(loudness(&difference[4_800..]) < 0.05 * loudness(&full[4_800..]));
}

#[test]
fn a_step_can_lock_a_slots_amount_for_its_own_voices() {
    let heard = |locks: &[Command]| {
        let mut rig = saw(&cutoff_envelope(1.0));
        let mut commands = vec![
            Command::ClipBegin(ClipBegin { clip: ClipId(0), length: 0 }),
            clip_note((0, 45, 0, 200)),
        ];
        commands.extend_from_slice(locks);
        commands.push(Command::ClipEnd);
        rig.send(&commands).send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)])), play(0)]);
        rig.run(4_800)
    };
    let no_amount = Command::ClipLock(ClipLock {
        target: LockTarget::ModSlot(ModSlotId(0)),
        param: ENV_AMOUNT,
        value: 0.5,
        relative: false,
        ramp: false,
        random: 0.0,
    });
    let swept = heard(&[]);
    let locked = heard(&[no_amount]);
    assert!(brightness(&swept[..2_400]) > 2.0 * brightness(&locked[..2_400]));
}

#[test]
fn a_slot_aimed_at_a_stepped_parameter_or_at_itself_does_nothing() {
    let plain = held_note(&mut saw(&[]), 45, 9_600);
    for target in [ModTarget::Shell(FILTER_MODE), ModTarget::Slot(ModSlotId(0), ENV_AMOUNT)] {
        let mut setup = cutoff_envelope(1.0);
        setup[0] = mod_slot(0, 0, ModKind::Envelope, target);
        assert_eq!(held_note(&mut saw(&setup), 45, 9_600), plain, "{target:?}");
    }
}

#[test]
fn clearing_a_slot_stops_its_modulation() {
    let mut setup = cutoff_envelope(1.0);
    setup.push(mod_slot(0, 0, ModKind::None, ModTarget::Shell(CUTOFF)));
    let plain = held_note(&mut saw(&[]), 45, 9_600);
    assert_eq!(held_note(&mut saw(&setup), 45, 9_600), plain);
}

#[test]
fn telemetry_shows_the_slots_of_the_focused_tracks_newest_voice() {
    let mut setup = cutoff_envelope(1.0);
    setup.push(slot_param(0, 0, ENV_SUSTAIN, 1.0));
    setup.push(Command::SetFocus(SetFocus { track: TrackId(0), insert: None }));
    let mut rig = saw(&setup);
    rig.run(4_800);
    assert_eq!({ rig.last().mod_slots }, [0.0; 4]);
    assert_eq!({ rig.last().mod_instrument }, InstrumentId::NONE);
    held_note(&mut rig, 45, 9_600);
    let slots = { rig.last().mod_slots };
    assert!((slots[0] - 1.0).abs() < 0.01, "{slots:?}");
    assert_eq!({ rig.last().mod_instrument }, InstrumentId(0), "and says whose slots they are");
    assert_eq!(slots[1..], [0.0; 3]);
    rig.send(&[Command::SetFocus(SetFocus { track: TrackId(3), insert: None })]);
    rig.run(4_800);
    assert_eq!({ rig.last().mod_slots }, [0.0; 4]);
}

#[test]
fn a_slot_aimed_at_a_slot_that_is_filled_afterwards_moves_it_all_the_same() {
    let mut later = tremolo(0.0);
    later.push(slot_param(0, 1, LFO_AMOUNT, 0.5));
    let mut aimed_first = vec![
        mod_slot(0, 0, ModKind::Envelope, ModTarget::Slot(ModSlotId(1), LFO_AMOUNT)),
        slot_param(0, 0, ENV_SUSTAIN, 1.0),
        slot_param(0, 0, ENV_AMOUNT, 1.0),
    ];
    aimed_first.extend(later.clone());
    let mut aimed_last = later;
    aimed_last.extend(aimed_first[..3].to_vec());
    let first = held_note(&mut saw(&aimed_first), 45, 30_000);
    let last = held_note(&mut saw(&aimed_last), 45, 30_000);
    assert_eq!(first, last, "the order the slots arrive in does not matter");
    assert_ne!(first, held_note(&mut saw(&tremolo(0.0)[..5]), 45, 30_000));
}
