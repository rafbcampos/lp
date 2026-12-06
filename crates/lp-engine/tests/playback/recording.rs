use crate::support::*;
use assert_no_alloc::assert_no_alloc;
use lp_engine::SUB_BLOCK;
use lp_engine::command::*;
use lp_engine::params::MIX_LEVEL;
use lp_engine::reply::{RECORD_CHUNK_FRAMES, RecordStopped, Reply};

const MASTER: Command = Command::RecordStart(RecordStart { source: RecordSource::Master });

fn track(number: u8) -> Command {
    Command::RecordStart(RecordStart { source: RecordSource::Track(TrackId(number)) })
}

struct Take {
    left: Vec<f32>,
    right: Vec<f32>,
    ends: Vec<RecordStopped>,
}

fn take(replies: &[Reply]) -> Take {
    let mut take = Take { left: Vec::new(), right: Vec::new(), ends: Vec::new() };
    for reply in replies {
        match reply {
            Reply::RecordChunk(chunk) => {
                assert!(take.ends.is_empty(), "a chunk after the end of its recording");
                assert_eq!(usize::try_from({ chunk.first_frame }), Ok(take.left.len()));
                let (left, right): (Vec<f32>, Vec<f32>) = chunk.stereo().unzip();
                take.left.extend(left);
                take.right.extend(right);
            }
            Reply::RecordStopped(stopped) => take.ends.push(*stopped),
            Reply::Telemetry(_)
            | Reply::NoteStamp(_)
            | Reply::Scope(_)
            | Reply::SongEnded(_)
            | Reply::ParamStamp(_)
            | Reply::SampleRefused(_)
            | Reply::Lost(_) => {}
        }
    }
    take
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

fn next_sub_block(frame: usize) -> usize {
    frame.next_multiple_of(SUB_BLOCK)
}

fn two_voices() -> Rig {
    let mut rig = Rig::new();
    rig.send(&melodic(0, 0)).send(&melodic(1, 1));
    rig.send(&[mix(0, lp_engine::params::MIX_PAN, 0.2), live_on(0, 0, 57), live_on(1, 0, 64)]);
    rig
}

#[test]
fn a_recording_of_the_master_is_the_output_from_the_next_sub_block_bit_for_bit() {
    for host_buffer in [128, 16, 512, 100, 7, 441, 1] {
        let mut rig = two_voices();
        let before = rig.run_in(3 * 441, host_buffer).len();
        rig.send(&[MASTER]);
        let during = rig.run_in(5 * 441, host_buffer).len();
        rig.send(&[Command::RecordStop]);
        rig.run_in(1_024, host_buffer);

        let from = next_sub_block(before);
        let to = next_sub_block(before + during);
        let take = take(&rig.replies);
        assert_eq!(take.left.len(), to - from, "host buffer {host_buffer}");
        assert_eq!(bits(&take.left), bits(&rig.left[from..to]), "host buffer {host_buffer}");
        assert_eq!(bits(&take.right), bits(&rig.right[from..to]), "host buffer {host_buffer}");
        assert!(peak(&take.left) > 0.05 && take.left != take.right);
        let frames = u32::try_from(to - from).expect("a short take");
        assert_eq!(take.ends, [RecordStopped { frames, overrun: 0 }]);
    }
}

#[test]
fn a_recording_started_with_the_transport_holds_the_pattern_from_its_first_frame() {
    for commands in [[MASTER, play(0)], [play(0), MASTER]] {
        let mut rig = Rig::new();
        rig.send(&melodic(0, 0)).send(&clip(0, 0, &[(0, 60, 0, 240)]));
        rig.send(&[Command::SetPattern(pattern(0, 1, &[(0, 0)]))]);
        let before = rig.run(1_280).len();
        rig.send(&commands);
        rig.run(4_800);
        rig.send(&[Command::RecordStop]);
        rig.run(128);
        let take = take(&rig.replies);
        assert_eq!(bits(&take.left), bits(&rig.left[before..before + 4_800]));
        assert!(
            onsets(&take.left, 400).first().is_some_and(|onset| *onset <= 48),
            "the take begins with the first note of the pattern"
        );
    }
}

fn track_take(prepare: &[Command]) -> Take {
    let mut rig = two_voices();
    rig.send(prepare);
    rig.run(1_024);
    rig.send(&[track(1)]);
    rig.run(2_048);
    rig.send(&[Command::RecordStop]);
    rig.run(128);
    take(&rig.replies)
}

#[test]
fn a_recording_of_a_track_is_that_track_alone_after_its_fader() {
    let alone = track_take(&[live_off(0, 0, 57)]);
    let beside_another = track_take(&[]);
    assert!(peak(&alone.left) > 0.05);
    assert_eq!(bits(&beside_another.left), bits(&alone.left));
    assert_eq!(bits(&beside_another.right), bits(&alone.right));

    let quieter = track_take(&[mix(1, MIX_LEVEL, 0.3)]);
    assert!(peak(&quieter.left) < 0.5 * peak(&alone.left));
    let faded_out = track_take(&[mix(1, MIX_LEVEL, 0.0)]);
    assert_eq!(peak(&faded_out.left), 0.0);
    assert_eq!(faded_out.left.len(), 2_048);
    let muted = track_take(&[Command::SetTrackState(SetTrackState {
        track: TrackId(1),
        mute: 1,
        solo: 0,
    })]);
    assert_eq!(peak(&muted.left), 0.0);
    let nothing_there = {
        let mut rig = two_voices();
        rig.send(&[track(9)]);
        rig.run(1_024);
        take(&rig.replies)
    };
    assert_eq!((nothing_there.left.len(), peak(&nothing_there.left)), (1_024, 0.0));
}

#[test]
fn a_full_reply_queue_ends_the_recording_and_what_arrived_is_kept() {
    let mut rig = two_voices();
    rig.run(1_024);
    let before = rig.left.len();
    rig.send(&[MASTER]);
    let (mut left, mut right) = (vec![0.0; 16_384], vec![0.0; 16_384]);
    rig.audio.process(&mut left, &mut right);
    rig.send(&[live_on(0, 0, 72), Command::RecordStop]);
    rig.left.extend(&left);
    rig.run(4_096);
    let take = take(&rig.replies);
    let frames = u32::try_from(take.left.len()).expect("a short take");
    assert_eq!(take.ends, [RecordStopped { frames, overrun: 1 }]);
    assert!(take.left.len() >= 1_024 && take.left.len() < 16_384, "{}", take.left.len());
    assert_eq!(bits(&take.left), bits(&rig.left[before..before + take.left.len()]));
    assert!(rig.stamps().iter().any(|stamp| stamp.pitch == 72), "notes are still answered");

    rig.replies.clear();
    rig.send(&[MASTER]);
    rig.run(256);
    rig.send(&[Command::RecordStop]);
    rig.run(128);
    let again = take_of(&rig);
    assert_eq!(again.ends, [RecordStopped { frames: 256, overrun: 0 }]);
}

fn take_of(rig: &Rig) -> Take {
    take(&rig.replies)
}

#[test]
fn a_second_start_changes_nothing_and_a_stop_without_a_recording_says_nothing() {
    let mut rig = two_voices();
    rig.send(&[Command::RecordStop]);
    rig.run(256);
    assert_eq!(take_of(&rig).ends, Vec::new());
    rig.send(&[MASTER]);
    rig.run(256);
    rig.send(&[track(1), MASTER]);
    rig.run(256);
    rig.send(&[Command::RecordStop, Command::RecordStop]);
    rig.run(256);
    let take = take_of(&rig);
    assert_eq!(take.ends, [RecordStopped { frames: 512, overrun: 0 }]);
    assert_eq!(bits(&take.left), bits(&rig.left[256..768]));
}

#[test]
fn process_never_allocates_while_recording_starts_runs_overruns_and_stops() {
    let mut rig = two_voices();
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let mut replies = [0; 8192];
    let mut recorded = 0;
    let mut overruns = 0;
    for quantum in 0_usize..3_000 {
        match quantum % 200 {
            10 => {
                rig.send(&[MASTER]);
            }
            90 => {
                rig.send(&[Command::RecordStop, track(1)]);
            }
            150 => {
                rig.send(&[Command::RecordStop]);
            }
            _ => {}
        }
        assert_no_alloc(|| rig.audio.process(&mut left, &mut right));
        if quantum % 1_000 < 900 {
            let written = rig.control.drain(&mut replies);
            for reply in lp_engine::reply::decode(&replies[..written]) {
                match reply {
                    Reply::RecordChunk(_) => recorded += RECORD_CHUNK_FRAMES,
                    Reply::RecordStopped(stopped) => overruns += u32::from(stopped.overrun),
                    Reply::Telemetry(_)
                    | Reply::NoteStamp(_)
                    | Reply::Scope(_)
                    | Reply::SongEnded(_)
                    | Reply::ParamStamp(_)
                    | Reply::SampleRefused(_)
                    | Reply::Lost(_) => {}
                }
            }
        }
    }
    assert!(recorded > 100_000 && overruns > 0, "{recorded} frames, {overruns} overruns");
}
