use lp_engine::command::{Command, LiveNoteOff, LiveNoteOn, NoteOff, NoteOn};
use lp_engine::ids::{RowId, TrackId};
use lp_engine::log::CommandLog;
use lp_engine::reply::{self, Lost, Reply, TELEMETRY_INTERVAL, Telemetry};
use lp_engine::{Audio, Control, Engine, Limits};

const SECOND: usize = 48_000;

fn send(control: &mut Control, commands: &[Command]) {
    let mut records = Vec::new();
    for command in commands {
        command.encode(&mut records);
    }
    control.push(&records);
}

fn note_on(pitch: u8, velocity: u8) -> Command {
    Command::NoteOn(NoteOn { pitch, velocity })
}

fn note_off(pitch: u8) -> Command {
    Command::NoteOff(NoteOff { pitch })
}

fn render(audio: &mut Audio, frames: usize, chunk: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    for (left, right) in left.chunks_mut(chunk).zip(right.chunks_mut(chunk)) {
        audio.process(left, right);
    }
    (left, right)
}

fn telemetry_frames(records: &[u8]) -> Vec<u64> {
    reply::decode(records)
        .filter_map(|reply| match reply {
            Reply::Telemetry(report) => Some(report.frame),
            Reply::NoteStamp(_)
            | Reply::Scope(_)
            | Reply::SongEnded(_)
            | Reply::ParamStamp(_)
            | Reply::RecordChunk(_)
            | Reply::RecordStopped(_)
            | Reply::SampleRefused(_)
            | Reply::Lost(_) => None,
        })
        .collect()
}

fn telemetry(control: &mut Control) -> Vec<Telemetry> {
    let mut bytes = vec![0; 1 << 16];
    let written = control.drain(&mut bytes);
    reply::decode(&bytes[..written])
        .filter_map(|reply| match reply {
            Reply::Telemetry(telemetry) => Some(telemetry),
            Reply::NoteStamp(_)
            | Reply::Scope(_)
            | Reply::SongEnded(_)
            | Reply::ParamStamp(_)
            | Reply::RecordChunk(_)
            | Reply::RecordStopped(_)
            | Reply::SampleRefused(_)
            | Reply::Lost(_) => None,
        })
        .collect()
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn rising_zero_crossings(samples: &[f32]) -> usize {
    samples.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
}

#[test]
fn an_engine_with_no_notes_is_exactly_silent() {
    let (_control, mut audio) = Engine::new(&Limits::FULL);
    let (left, right) = render(&mut audio, SECOND, 128);
    assert!(left.iter().chain(&right).all(|sample| *sample == 0.0));
}

#[test]
fn a_note_sounds_at_its_pitch_on_both_channels() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    let (left, right) = render(&mut audio, SECOND, 128);
    assert_eq!(left, right);
    let cycles = rising_zero_crossings(&left);
    assert!((439..=441).contains(&cycles), "A4 rendered {cycles} cycles in one second");
    assert!(peak(&left) > 0.1, "peak {}", peak(&left));
}

#[test]
fn output_stays_finite_and_below_full_scale_for_a_single_note() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(100, 127)]);
    let (left, _) = render(&mut audio, SECOND, 128);
    assert!(left.iter().all(|sample| sample.is_finite() && sample.abs() < 1.0));
}

#[test]
fn a_harder_hit_is_louder() {
    let level = |velocity| {
        let (mut control, mut audio) = Engine::new(&Limits::FULL);
        send(&mut control, &[note_on(60, velocity)]);
        peak(&render(&mut audio, SECOND / 4, 128).0)
    };
    assert!(level(127) > level(64) * 1.5);
    assert!(level(64) > level(10) * 1.5);
}

#[test]
fn a_note_starts_and_ends_without_a_click() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(45, 127)]);
    let (mut left, _) = render(&mut audio, 4800, 128);
    send(&mut control, &[note_off(45)]);
    left.extend(render(&mut audio, SECOND, 128).0);
    let largest_step = left.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(left[0].abs() < 0.005, "first sample {}", left[0]);
    assert!(largest_step < 0.005, "largest step between frames {largest_step}");
}

#[test]
fn a_released_note_decays_to_exact_silence_and_frees_its_voice() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    render(&mut audio, SECOND / 2, 128);
    send(&mut control, &[note_off(69)]);
    let (tail, _) = render(&mut audio, SECOND, 128);
    assert!(peak(&tail[..480]) > 0.01, "the release is a fade, not a cut");
    assert!(tail[SECOND / 2..].iter().all(|sample| *sample == 0.0));
    let last = telemetry(&mut control).pop().expect("telemetry after a second and a half");
    assert_eq!({ last.active_voices }, 0);
}

#[test]
fn releasing_a_note_that_is_not_sounding_changes_nothing() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 100), note_off(70)]);
    let (with_stray_release, _) = render(&mut audio, 4800, 128);

    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 100)]);
    let (alone, _) = render(&mut audio, 4800, 128);
    assert_eq!(with_stray_release, alone);
}

#[test]
fn notes_sound_together() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(60, 100), note_on(64, 100), note_on(67, 100)]);
    let (chord, _) = render(&mut audio, SECOND / 4, 128);
    let last = telemetry(&mut control).pop().expect("telemetry");
    assert_eq!({ last.active_voices }, 3);

    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(60, 100)]);
    let (single, _) = render(&mut audio, SECOND / 4, 128);
    assert!(peak(&chord) > peak(&single) * 1.5);
}

#[test]
fn audio_does_not_depend_on_the_host_buffer_size() {
    let reference = {
        let (mut control, mut audio) = Engine::new(&Limits::FULL);
        send(&mut control, &[note_on(57, 110), note_on(64, 90)]);
        render(&mut audio, 4096, 128)
    };
    for chunk in [1, 7, 16, 100, 441, 4096] {
        let (mut control, mut audio) = Engine::new(&Limits::FULL);
        send(&mut control, &[note_on(57, 110), note_on(64, 90)]);
        assert_eq!(render(&mut audio, 4096, chunk), reference, "host buffer of {chunk} frames");
    }
}

#[test]
fn channels_of_different_lengths_render_the_shorter_length() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    let mut left = [9.0; 64];
    let mut right = [9.0; 40];
    audio.process(&mut left, &mut right);
    assert_eq!(left[40..], [9.0; 24], "frames past the shorter side are untouched");

    let (mut control, mut reference) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    let (expected, _) = render(&mut reference, 40, 40);
    assert_eq!(left[..40], expected[..]);
    assert_eq!(right[..], expected[..]);
}

#[test]
fn more_notes_than_voices_steals_the_oldest_and_keeps_playing() {
    let limits = Limits { voices: 2, ..Limits::FULL };
    let (mut control, mut audio) = Engine::new(&limits);
    send(&mut control, &[note_on(48, 127), note_on(60, 127)]);
    render(&mut audio, SECOND / 4, 128);
    send(&mut control, &[note_on(72, 127)]);
    render(&mut audio, SECOND / 4, 128);
    let last = telemetry(&mut control).pop().expect("telemetry");
    assert_eq!({ last.active_voices }, 2);

    send(&mut control, &[note_off(60), note_off(72)]);
    let (tail, _) = render(&mut audio, SECOND, 128);
    assert!(tail[SECOND / 2..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_stolen_voice_fades_instead_of_cutting() {
    let limits = Limits { voices: 1, ..Limits::FULL };
    let (mut control, mut audio) = Engine::new(&limits);
    send(&mut control, &[note_on(45, 127)]);
    let (mut left, _) = render(&mut audio, 4800 + 109, 128);
    send(&mut control, &[note_on(52, 127)]);
    left.extend(render(&mut audio, 4800, 128).0);
    let largest_step = left.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max);
    assert!(largest_step < 0.03, "largest step between frames {largest_step}");
}

#[test]
fn a_released_voice_is_stolen_before_a_held_one() {
    let limits = Limits { voices: 2, ..Limits::FULL };
    let (mut control, mut audio) = Engine::new(&limits);
    send(&mut control, &[note_on(48, 127), note_on(60, 127)]);
    render(&mut audio, 4800, 128);
    send(&mut control, &[note_off(60)]);
    render(&mut audio, 128, 128);
    send(&mut control, &[note_on(72, 127)]);
    render(&mut audio, SECOND / 4, 128);
    send(&mut control, &[note_off(72)]);
    let (tail, _) = render(&mut audio, SECOND, 128);
    let cycles = rising_zero_crossings(&tail[SECOND / 2..]);
    assert!((64..=67).contains(&cycles), "C3 for half a second, got {cycles} cycles");
}

#[test]
fn retriggering_a_sounding_note_reuses_its_voice() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(60, 100)]);
    render(&mut audio, 4800, 128);
    send(&mut control, &[note_on(60, 100)]);
    render(&mut audio, SECOND / 4, 128);
    let last = telemetry(&mut control).pop().expect("telemetry");
    assert_eq!({ last.active_voices }, 1);
}

#[test]
fn an_engine_without_voices_ignores_notes() {
    let (mut control, mut audio) = Engine::new(&Limits { voices: 0, ..Limits::FULL });
    send(&mut control, &[note_on(60, 100), note_off(60)]);
    let (left, _) = render(&mut audio, 4800, 128);
    assert!(left.iter().all(|sample| *sample == 0.0));
}

#[test]
fn telemetry_arrives_thirty_times_per_second_with_the_frame_counter() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    render(&mut audio, SECOND, 128);
    let frames: Vec<u64> = telemetry(&mut control).iter().map(|report| report.frame).collect();
    let expected: Vec<u64> = (1..=30).map(|n| n * u64::from(TELEMETRY_INTERVAL)).collect();
    assert_eq!(frames, expected);
}

#[test]
fn telemetry_reports_the_peak_since_the_previous_report() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    let (left, _) = render(&mut audio, 4800, 128);
    send(&mut control, &[note_off(69)]);
    render(&mut audio, SECOND, 128);
    let reports = telemetry(&mut control);
    let interval = usize::try_from(TELEMETRY_INTERVAL).expect("interval fits");
    let (first, second) = (reports[0], reports[1]);
    assert_eq!({ first.peak_left }, peak(&left[..interval]));
    assert_eq!({ second.peak_left }, peak(&left[interval..2 * interval]));
    assert_eq!({ first.peak_left }, { first.peak_right });
    let last = reports.last().expect("reports");
    assert_eq!({ last.peak_left }, 0.0);
}

#[test]
fn replies_that_do_not_fit_wait_for_the_next_drain() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    render(&mut audio, SECOND / 10, 128);
    let record = lp_engine::HEADER_BYTES + size_of::<Telemetry>();
    let mut small = vec![0; record + record / 2];
    let mut frames = Vec::new();
    loop {
        let written = control.drain(&mut small);
        if written == 0 {
            break;
        }
        assert_eq!(written, record, "only whole records are written");
        frames.extend(telemetry_frames(&small[..written]));
    }
    assert_eq!(frames, [1600, 3200, 4800]);
}

fn tapped(control: &mut Control, audio: &mut Audio, taps: usize) {
    let (track, row) = (TrackId(0), RowId(0));
    for _ in 0..taps {
        let on = Command::LiveNoteOn(LiveNoteOn { track, row, pitch: 60, velocity: 100 });
        let off = Command::LiveNoteOff(LiveNoteOff { track, row, pitch: 60 });
        send(control, &[on, off]);
        render(audio, 128, 128);
    }
}

fn stamps_and_losses(control: &mut Control) -> (usize, Vec<Lost>) {
    let mut bytes = vec![0; 1 << 20];
    let written = control.drain(&mut bytes);
    let replies: Vec<Reply> = reply::decode(&bytes[..written]).collect();
    let stamps = replies.iter().filter(|reply| matches!(reply, Reply::NoteStamp(_))).count();
    let losses = replies.iter().filter_map(|reply| match reply {
        Reply::Lost(lost) => Some(*lost),
        _ => None,
    });
    (stamps, losses.collect())
}

#[test]
fn stamps_that_found_no_room_are_counted_and_the_count_is_told_once_there_is_room() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let taps = 400;
    tapped(&mut control, &mut audio, taps);
    let (kept, told_early) = stamps_and_losses(&mut control);
    assert!(kept < 2 * taps, "the queue is smaller than this many stamps");
    assert_eq!(told_early, [], "there was no room to say so yet");
    render(&mut audio, 128, 128);
    let (_, told) = stamps_and_losses(&mut control);
    let [lost] = told[..] else { panic!("{told:?}") };
    assert_eq!(
        usize::try_from({ lost.stamps }).ok(),
        Some(2 * taps - kept),
        "every stamp is kept or counted"
    );
    assert_eq!({ lost.command_batches }, 0);
    render(&mut audio, 1024, 128);
    assert_eq!(stamps_and_losses(&mut control).1, [], "a loss is told once");

    tapped(&mut control, &mut audio, taps);
    let (kept_again, _) = stamps_and_losses(&mut control);
    render(&mut audio, 128, 128);
    let (_, told) = stamps_and_losses(&mut control);
    let [total] = told[..] else { panic!("{told:?}") };
    assert_eq!(
        usize::try_from({ total.stamps }).ok(),
        Some(4 * taps - kept - kept_again),
        "the count only grows"
    );
}

#[test]
fn nothing_is_said_to_be_lost_while_replies_are_collected_in_time() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let mut stamps = 0;
    for _ in 0..40 {
        tapped(&mut control, &mut audio, 10);
        let (kept, told) = stamps_and_losses(&mut control);
        assert_eq!(told, []);
        stamps += kept;
    }
    assert_eq!(stamps, 800);
}

#[test]
fn a_batch_of_commands_the_host_could_not_hand_over_is_counted() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    audio.refuse_batch();
    audio.refuse_batch();
    render(&mut audio, 128, 128);
    let (_, told) = stamps_and_losses(&mut control);
    let [lost] = told[..] else { panic!("{told:?}") };
    assert_eq!(({ lost.stamps }, { lost.command_batches }), (0, 2));
}

#[test]
fn commands_beyond_the_queue_are_kept_in_order_not_dropped() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    let mut burst: Vec<Command> =
        (0..3000).flat_map(|_| [note_on(40, 100), note_off(40)]).collect();
    burst.push(note_on(69, 127));
    send(&mut control, &burst);
    for _ in 0..40 {
        render(&mut audio, 128, 128);
        control.push(&[]);
    }
    render(&mut audio, SECOND / 2, 128);
    let (left, _) = render(&mut audio, SECOND, 128);
    let cycles = rising_zero_crossings(&left);
    assert!((439..=441).contains(&cycles), "only A4 remains, got {cycles} cycles");
}

#[test]
fn malformed_command_bytes_are_ignored() {
    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    control.push(&[0xFF; 37]);
    control.push(&[1, 0, 2, 0, 60]);
    control.push(&[1, 0, 2, 0, 200, 200]);
    let (left, _) = render(&mut audio, 4800, 128);
    assert!(left.iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_log_survives_encoding() {
    let mut log = CommandLog::new(9000);
    log.at(256, &[note_off(60)]).at(0, &[note_on(60, 100), note_on(64, 80)]);
    let decoded = CommandLog::decode(&log.encode()).expect("well-formed log");
    assert_eq!(decoded, log);
    let frames: Vec<u64> = decoded.entries().iter().map(|entry| entry.frame).collect();
    assert_eq!(frames, [0, 256]);
}

#[test]
fn bytes_that_are_not_a_log_are_rejected() {
    use lp_engine::log::LogError;
    let mut log = CommandLog::new(100);
    log.at(0, &[note_on(60, 100)]);
    let bytes = log.encode();

    assert_eq!(CommandLog::decode(b"RIFFxxxxWAVEfmt "), Err(LogError::NotALog));
    assert_eq!(CommandLog::decode(&bytes[..10]), Err(LogError::Truncated));
    assert_eq!(CommandLog::decode(&bytes[..bytes.len() - 1]), Err(LogError::Truncated));

    let mut newer = bytes.clone();
    newer[4] = 2;
    assert_eq!(CommandLog::decode(&newer), Err(LogError::UnsupportedVersion(2)));

    let mut reordered = CommandLog::new(100).at(500, &[note_off(60)]).encode();
    reordered.extend_from_slice(&bytes[16..]);
    assert_eq!(CommandLog::decode(&reordered), Err(LogError::OutOfOrder));
}

#[test]
fn replaying_a_log_matches_driving_the_engine_by_hand() {
    let mut log = CommandLog::new(10_000);
    log.at(0, &[note_on(69, 127)]).at(1000, &[note_off(69)]);
    let replayed = log.replay(&Limits::FULL);

    let (mut control, mut audio) = Engine::new(&Limits::FULL);
    send(&mut control, &[note_on(69, 127)]);
    let (mut left, _) = render(&mut audio, 1024, 128);
    send(&mut control, &[note_off(69)]);
    left.extend(render(&mut audio, 10_000 - 1024, 128).0);

    assert_eq!(replayed.left.len(), 10_000);
    assert_eq!(replayed.left, left);
    assert_eq!(replayed.right, left);
    let frames = telemetry_frames(&replayed.replies);
    assert_eq!(frames, [1600, 3200, 4800, 6400, 8000, 9600]);
}

#[test]
fn replaying_a_log_twice_renders_identical_output() {
    let mut log = CommandLog::new(20_000);
    log.at(0, &[note_on(50, 100)]).at(3000, &[note_on(62, 60)]).at(9000, &[note_off(50)]);
    assert_eq!(log.replay(&Limits::FULL), log.replay(&Limits::FULL));
}
