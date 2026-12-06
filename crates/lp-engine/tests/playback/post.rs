use crate::support::*;
use lp_engine::command::*;
use lp_engine::params::{ATTACK, RELEASE, SUSTAIN};

fn pad_on(track: u8, ensemble: f32) -> Vec<Command> {
    vec![
        instrument(0, "lp.pad"),
        shell(0, ATTACK, 0.0),
        shell(0, SUSTAIN, 1.0),
        shell(0, RELEASE, 0.0),
        source(0, param_of("lp.pad", "ensemble"), ensemble),
        source(0, param_of("lp.pad", "motion"), 1.0),
        Command::SetTrack(SetTrack {
            track: TrackId(track),
            kind: TRACK_MELODIC,
            instrument: InstrumentId(0),
        }),
    ]
}

struct Ending {
    last_sound: usize,
    silent_from: usize,
}

fn release_a_chord(ensemble: f32) -> Ending {
    let mut rig = Rig::new();
    rig.send(&pad_on(0, ensemble));
    rig.run(1_024);
    rig.send(&[live_on(0, 0, 60), live_on(0, 0, 64), live_on(0, 0, 67)]);
    rig.run(9_600);
    rig.send(&[live_off(0, 0, 60), live_off(0, 0, 64), live_off(0, 0, 67)]);
    let released = rig.left.len();
    let mut silent_from = None;
    while rig.left.len() < released + 48_000 {
        rig.run_in(16, 16);
        if silent_from.is_none() && rig.audio.is_silent() {
            silent_from = Some(rig.left.len() - released);
        }
    }
    let after = rig.left[released..].iter().zip(&rig.right[released..]);
    let last_sound = after.enumerate().rfind(|(_, (l, r))| **l != 0.0 || **r != 0.0);
    Ending {
        last_sound: last_sound.map_or(0, |(frame, _)| frame),
        silent_from: silent_from.expect("the engine falls silent"),
    }
}

#[test]
fn an_instruments_post_stage_rings_on_after_its_voices_end_and_then_falls_silent() {
    let dry = release_a_chord(0.0);
    let wet = release_a_chord(1.0);
    assert!(
        wet.last_sound > dry.last_sound + 100,
        "the ensemble's delay lines ring on: dry ends at {}, wet at {}",
        dry.last_sound,
        wet.last_sound
    );
    assert!(wet.last_sound < dry.last_sound + 1_024, "and not for long: {}", wet.last_sound);
    assert!(
        wet.silent_from > wet.last_sound,
        "silent at {} before {}",
        wet.silent_from,
        wet.last_sound
    );
    assert!(dry.silent_from > dry.last_sound);
}

#[test]
fn one_instrument_on_two_tracks_at_once_is_heard_on_both() {
    let mut rig = Rig::new();
    rig.send(&pad_on(0, 1.0));
    rig.send(&[Command::SetTrack(SetTrack {
        track: TrackId(1),
        kind: TRACK_MELODIC,
        instrument: InstrumentId(0),
    })]);
    rig.run(1_024);
    rig.send(&[live_on(0, 0, 60), live_on(1, 0, 67)]);
    rig.run(9_600);
    let peaks = rig.last().track_peaks;
    assert!(peaks[0] > 1.0e-3 && peaks[1] > 1.0e-3, "{peaks:?}");
    rig.send(&[live_off(0, 0, 60)]);
    rig.run(9_600);
    let peaks = rig.last().track_peaks;
    assert!(peaks[0] < 1.0e-6 && peaks[1] > 1.0e-3, "{peaks:?}");
}
