use crate::support::*;
use assert_no_alloc::assert_no_alloc;
use lp_engine::Limits;
use lp_engine::command::{self, *};
use lp_engine::params::{ATTACK, GLIDE, RELEASE, SUSTAIN, VOICE_MODE};
use lp_engine::reply::{RefusedBecause, Reply};

const PITCHED: SampleMode = SampleMode::Pitched { root: 60 };
const ONE_SHOT_NOTE: u8 = 36;
const MONO: f32 = 0.5;
const HEADER: usize = lp_engine::HEADER_BYTES;

fn sampler(number: u16) -> Vec<Command> {
    vec![
        instrument(number, "lp.sampler"),
        shell(number, ATTACK, 0.0),
        shell(number, SUSTAIN, 1.0),
        shell(number, RELEASE, 0.0),
        Command::SetTrack(SetTrack {
            track: TrackId(0),
            kind: TRACK_MELODIC,
            instrument: InstrumentId(number),
        }),
    ]
}

fn told(instrument: u16, sample: u16, mode: SampleMode, slices: &[u32]) -> Vec<Command> {
    let mut commands = vec![Command::SamplerBegin(SamplerBegin {
        instrument: InstrumentId(instrument),
        sample: SampleId(sample),
        mode,
    })];
    commands
        .extend(slices.iter().map(|frame| Command::SamplerSlice(SamplerSlice { frame: *frame })));
    commands.push(Command::SamplerEnd);
    commands
}

fn load(rig: &mut Rig, sample: u16, channels: u8, pcm: &[f32]) {
    let mut records = Vec::new();
    command::sample(&mut records, SampleId(sample), channels, pcm);
    rig.control.push(&records);
}

fn free(sample: u16) -> Command {
    Command::SampleFree(SampleFree { sample: SampleId(sample) })
}

fn level(frames: usize, value: f32) -> Vec<f32> {
    vec![value; frames]
}

fn sine(frames: u16, hz: f32) -> Vec<f32> {
    (0..frames)
        .map(|frame| (std::f32::consts::TAU * hz * f32::from(frame) / 48_000.0).sin())
        .collect()
}

fn playing(mode: SampleMode, slices: &[u32], pcm: &[f32]) -> Rig {
    let mut rig = Rig::new();
    rig.send(&sampler(0)).send(&told(0, 0, mode, slices));
    load(&mut rig, 0, 1, pcm);
    rig
}

fn is_bit_identical(one: &[f32], other: &[f32]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| a.to_bits() == b.to_bits())
}

fn largest_step(signal: &[f32]) -> f32 {
    signal.windows(2).fold(0.0, |jump, pair| jump.max((pair[1] - pair[0]).abs()))
}

fn refusals(rig: &Rig) -> Vec<(u16, Option<RefusedBecause>)> {
    rig.replies
        .iter()
        .filter_map(|reply| match reply {
            Reply::SampleRefused(refused) => Some(({ refused.sample }.0, refused.because())),
            _ => None,
        })
        .collect()
}

fn rising_crossings(signal: &[f32]) -> usize {
    signal.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count()
}

#[test]
fn a_sampler_is_silent_until_its_sample_is_ready() {
    let mut rig = Rig::new();
    rig.send(&sampler(0)).send(&told(0, 3, SampleMode::Sliced, &[]));
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert_eq!(peak(&rig.run(2_048)), 0.0);

    let mut records = Vec::new();
    Command::SampleBegin(SampleBegin { sample: SampleId(3), frames: 960, channels: 1 })
        .encode(&mut records);
    command::sample_chunk(&mut records, SampleId(3), 0, 1, &level(960, 0.5));
    rig.control.push(&records);
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert_eq!(peak(&rig.run(2_048)), 0.0, "a sample that is still arriving is not played");

    rig.send(&[
        Command::SampleReady(SampleReady { sample: SampleId(3) }),
        live_on(0, 0, ONE_SHOT_NOTE),
    ]);
    assert!(peak(&rig.run(512)) > 0.05);
}

#[test]
fn the_sampler_and_its_sample_may_arrive_in_either_order() {
    let pcm = sine(4_000, 330.0);
    let mut loaded_first = Rig::new();
    load(&mut loaded_first, 5, 1, &pcm);
    loaded_first.run(256);
    loaded_first.send(&sampler(0)).send(&told(0, 5, PITCHED, &[]));

    let mut told_first = Rig::new();
    told_first.send(&sampler(0)).send(&told(0, 5, PITCHED, &[]));
    told_first.run(256);
    load(&mut told_first, 5, 1, &pcm);

    let mut together = Rig::new();
    let mut records = Vec::new();
    for command in sampler(0) {
        command.encode(&mut records);
    }
    command::sample(&mut records, SampleId(5), 1, &pcm);
    for command in told(0, 5, PITCHED, &[]) {
        command.encode(&mut records);
    }
    together.run(256);
    together.control.push(&records);

    let note = |rig: &mut Rig| {
        rig.run(128);
        rig.send(&[live_on(0, 0, 67)]);
        rig.run(4_096)
    };
    let heard = note(&mut loaded_first);
    assert!(peak(&heard) > 0.05);
    assert!(is_bit_identical(&heard, &note(&mut told_first)));
    assert!(is_bit_identical(&heard, &note(&mut together)));
}

#[test]
fn a_sample_whose_chunks_do_not_all_arrive_in_order_is_refused() {
    let mut rig = Rig::new();
    rig.send(&sampler(0)).send(&told(0, 0, SampleMode::Sliced, &[]));
    let sample = SampleId(0);
    let mut records = Vec::new();
    Command::SampleBegin(SampleBegin { sample, frames: 2_880, channels: 1 }).encode(&mut records);
    command::sample_chunk(&mut records, sample, 0, 1, &level(960, 0.5));
    command::sample_chunk(&mut records, sample, 1_920, 1, &level(960, 0.5));
    command::sample_chunk(&mut records, SampleId(9), 960, 1, &level(960, 0.5));
    Command::SampleReady(SampleReady { sample }).encode(&mut records);
    rig.control.push(&records);
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert_eq!(peak(&rig.run(2_048)), 0.0);
    assert_eq!(refusals(&rig), [(0, Some(RefusedBecause::Incomplete))]);
}

#[test]
fn numbers_that_are_no_audio_arrive_as_silence() {
    let mut pcm = level(2_880, 0.5);
    pcm[960..1_360].fill(f32::NAN);
    pcm[1_400] = f32::INFINITY;
    let mut rig = playing(SampleMode::Sliced, &[], &pcm);
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    let heard = rig.run(4_096);
    assert!(heard.iter().all(|x| x.is_finite()));
    assert!(heard[100..900].iter().all(|x| x.abs() > 0.05));
    assert!(peak(&heard[1_000..1_320]) < 1.0e-3, "{}", peak(&heard[1_000..1_320]));
}

#[test]
fn a_sample_over_the_limits_is_refused_with_its_reason_and_leaves_its_slot_empty() {
    let limits =
        Limits { samples: 4, sample_frames: 1_000, sample_pool_bytes: 8_000, ..Limits::FULL };
    let hears = |rig: &mut Rig, sample: u16| {
        rig.run(2_048);
        rig.send(&sampler(0));
        rig.send(&told(0, sample, SampleMode::Sliced, &[])).send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
        peak(&rig.run(512)) > 0.05
    };
    let mut rig = Rig::with(&limits);
    load(&mut rig, 0, 1, &level(1_000, 0.5));
    assert!(hears(&mut rig, 0));
    load(&mut rig, 0, 1, &level(1_001, 0.5));
    assert!(!hears(&mut rig, 0), "too long: the slot is left empty, not as it was");
    load(&mut rig, 4, 1, &level(100, 0.5));
    assert!(!hears(&mut rig, 4), "the pool has four slots");

    load(&mut rig, 1, 1, &level(1_000, 0.5));
    load(&mut rig, 2, 2, &level(2 * 600, 0.5));
    assert!(hears(&mut rig, 1));
    assert!(!hears(&mut rig, 2), "4000 + 4800 bytes are more than the pool holds");
    rig.send(&[free(1)]);
    load(&mut rig, 2, 2, &level(2 * 600, 0.5));
    assert!(hears(&mut rig, 2));
    assert_eq!(
        refusals(&rig),
        [
            (0, Some(RefusedBecause::TooLong)),
            (0, Some(RefusedBecause::Incomplete)),
            (4, Some(RefusedBecause::NoSuchSlot)),
            (4, Some(RefusedBecause::NoSuchSlot)),
            (2, Some(RefusedBecause::PoolFull)),
            (2, Some(RefusedBecause::Incomplete)),
        ]
    );
}

#[test]
fn audio_still_heard_after_it_was_freed_counts_until_it_is_let_go() {
    let limits =
        Limits { samples: 4, sample_frames: 1_000, sample_pool_bytes: 4_000, ..Limits::FULL };
    let mut rig = Rig::with(&limits);
    rig.send(&sampler(0)).send(&told(0, 0, PITCHED, &[]));
    load(&mut rig, 0, 1, &level(1_000, 0.5));
    rig.run(128);
    rig.send(&[free(0)]);
    load(&mut rig, 1, 1, &level(1_000, 0.5));
    rig.run(128);
    assert!(refusals(&rig).is_empty(), "the slots hold one sample; twice that may live");
    rig.send(&[free(1)]);
    load(&mut rig, 2, 1, &level(1_000, 0.5));
    rig.run(128);
    assert!(refusals(&rig).is_empty(), "the second freed sample is heard by nobody");

    load(&mut rig, 2, 1, &level(1_000, 0.5));
    rig.send(&[instrument(1, "lp.sampler")]).send(&told(1, 2, PITCHED, &[]));
    rig.run(128);
    rig.send(&[free(2)]);
    load(&mut rig, 3, 1, &level(1_000, 0.5));
    rig.run(128);
    let full = [(3, Some(RefusedBecause::PoolFull)), (3, Some(RefusedBecause::Incomplete))];
    assert_eq!(refusals(&rig), full, "0 and 2 are still heard");

    rig.send(&sampler(0));
    rig.run(256);
    load(&mut rig, 3, 1, &level(1_000, 0.5));
    rig.run(128);
    assert_eq!(refusals(&rig), full, "the replaced instrument let the freed audio go");
}

#[test]
fn a_freed_sample_rings_on_in_the_voices_that_play_it_until_the_instrument_is_replaced() {
    let mut rig = playing(PITCHED, &[], &level(48_000, 0.5));
    rig.send(&[live_on(0, 0, 60)]);
    let held = rig.run(1_024)[1_023];
    assert!(held > 0.05);
    rig.send(&[free(0)]);
    let after = rig.run(1_024);
    assert!(after.iter().all(|x| (x - held).abs() < 1.0e-3), "the held note goes on");
    rig.send(&sampler(0));
    let replaced = rig.run(1_024);
    assert!(largest_step(&replaced) < 0.05, "the old voice fades out: {}", largest_step(&replaced));
    assert_eq!(peak(&replaced[256..]), 0.0);
    rig.send(&[live_on(0, 0, 60)]);
    assert_eq!(peak(&rig.run(1_024)), 0.0, "the new instrument has nothing to play");
}

#[test]
fn set_instrument_forgets_what_the_sampler_was_told_to_play() {
    let mut rig = playing(SampleMode::Sliced, &[], &level(4_800, 0.5));
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert!(peak(&rig.run(512)) > 0.05);
    rig.send(&[instrument(0, "lp.sampler"), live_on(0, 0, ONE_SHOT_NOTE)]);
    assert_eq!(peak(&rig.run(4_096)[512..]), 0.0);
    rig.send(&told(0, 0, SampleMode::Sliced, &[])).send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert!(peak(&rig.run(512)) > 0.05);
}

#[test]
fn a_pitched_note_ends_with_its_gate_and_slices_play_to_their_end() {
    let pcm = level(9_600, 0.5);
    let mut pitched = playing(PITCHED, &[], &pcm);
    pitched.send(&[live_on(0, 0, 60)]);
    pitched.run(1_024);
    pitched.send(&[live_off(0, 0, 60)]);
    assert_eq!(peak(&pitched.run(4_096)[1_024..]), 0.0);

    for (slices, note, lasts) in [(vec![], 36, 9_600), (vec![0, 3_000], 37, 6_600)] {
        let mut rig = playing(SampleMode::Sliced, &slices, &pcm);
        rig.send(&[live_on(0, 0, note)]);
        rig.run(1_024);
        rig.send(&[live_off(0, 0, note)]);
        let heard = rig.run(12_800);
        let rest = lasts - 1_024;
        assert!(heard[..rest - 128].iter().all(|x| x.abs() > 0.05), "note {note} was cut");
        assert_eq!(peak(&heard[rest + 64..]), 0.0, "note {note}");
        assert_eq!({ rig.last().active_voices }, 0, "note {note} keeps a finished voice");
    }
}

#[test]
fn a_held_one_shot_gives_its_voice_back_when_the_sample_ends() {
    let mut rig = playing(SampleMode::Sliced, &[], &level(2_400, 0.5));
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    rig.run(8_192);
    assert_eq!({ rig.last().active_voices }, 0);
}

#[test]
fn a_pitched_sampler_follows_the_note() {
    let mut rig = playing(PITCHED, &[], &sine(48_000, 200.0));
    rig.send(&[live_on(0, 0, 72)]);
    let heard = rig.run(9_600);
    let cycles = rising_crossings(&heard[960..]);
    assert!(cycles.abs_diff(72) <= 1, "{cycles} cycles in 0.18 s, where 400 Hz has 72");
}

#[test]
fn new_slices_reach_a_sounding_instrument_but_other_audio_needs_a_new_instrument() {
    let mut pcm = level(3_000, 0.5);
    pcm.extend(level(3_000, -0.5));
    let mut rig = playing(SampleMode::Sliced, &[], &pcm);
    load(&mut rig, 1, 1, &level(48_000, -0.25));
    rig.send(&told(0, 0, SampleMode::Sliced, &[0, 3_000])).send(&[live_on(0, 0, 37)]);
    let second_slice = rig.run(2_048)[1_024];
    assert!(second_slice < -0.05, "the new slices are heard");

    rig.run(4_096);
    rig.send(&told(0, 1, PITCHED, &[])).send(&[live_on(0, 0, 60)]);
    let refused = rig.run(1_024);
    assert_eq!(peak(&refused), 0.0, "note 60 plays no slice: the first sample is still told");

    rig.send(&sampler(0)).send(&told(0, 1, PITCHED, &[])).send(&[live_on(0, 0, 60)]);
    let other = rig.run(2_048);
    assert!(other[512..].iter().all(|x| (x - 0.5 * second_slice).abs() < 1.0e-4), "{}", other[600]);
}

#[test]
fn every_note_of_a_slicer_starts_its_own_slice_whatever_the_voice_mode_and_glide() {
    let mut pcm = level(1_500, 0.5);
    pcm.extend(level(4_800, -0.5));
    for (voice_mode, glide) in [(0.0, 0.0), (MONO, 0.0), (1.0, 0.0), (0.0, 0.5), (1.0, 0.5)] {
        let mut rig = playing(SampleMode::Sliced, &[0, 1_500], &pcm);
        rig.send(&[shell(0, VOICE_MODE, voice_mode), shell(0, GLIDE, glide), live_on(0, 0, 36)]);
        let first = rig.run(1_024);
        rig.send(&[live_on(0, 0, 37)]);
        let second = rig.run(2_048);
        assert!(first[512..].iter().all(|x| *x > 0.05), "mode {voice_mode} glide {glide}");
        assert!(second[1_024..].iter().all(|x| *x < -0.05), "mode {voice_mode} glide {glide}");
    }
}

#[test]
fn a_sampled_hat_beside_a_synthesised_one_on_one_kit_chokes_it_and_is_choked_by_it() {
    let mut rig = Rig::new();
    let hats = ChokeGroup(1);
    rig.send(&[
        instrument(0, "lp.drum"),
        instrument(1, "lp.sampler"),
        kit(0),
        kit_row(0, 0, 0, hats),
        kit_row(0, 1, 1, hats),
    ]);
    rig.send(&told(1, 0, SampleMode::Sliced, &[]));
    load(&mut rig, 0, 1, &level(48_000, 0.5));
    rig.run(256);
    rig.send(&[live_on(0, 1, ONE_SHOT_NOTE)]);
    let sampled = rig.run(2_048);
    assert!(sampled[1_024..].iter().all(|x| *x > 0.05), "the sampled row sounds");
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    rig.run(4_096);
    rig.send(&[live_off(0, 0, ONE_SHOT_NOTE)]);
    let after = rig.run(48_000);
    assert!(after[47_000..].iter().all(|x| x.abs() < 1.0e-4), "the drum choked the long sample");

    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    rig.run(256);
    rig.send(&[live_on(0, 1, ONE_SHOT_NOTE)]);
    rig.run(2_048);
    assert!({ rig.last().active_voices } <= 1, "the sample choked the drum");
}

#[test]
fn a_long_sample_builds_nothing_up_while_it_arrives() {
    let mut rig = Rig::new();
    let frames = 60 * 48_000;
    let pcm = level(frames, 0.25);
    let mut records = Vec::new();
    command::sample(&mut records, SampleId(0), 1, &pcm);
    let chunk_record =
        HEADER + command::SAMPLE_CHUNK_HEADER_BYTES + 4 * command::SAMPLE_CHUNK_FRAMES;
    let (begin, rest) = records.split_at(HEADER + 7);
    rig.control.push(begin);
    for batch in rest.chunks(chunk_record) {
        rig.control.push(batch);
        assert!(rig.control.is_settled(), "nothing waits for the audio half");
    }
    rig.send(&sampler(0)).send(&told(0, 0, SampleMode::Sliced, &[]));
    assert!(!rig.control.is_settled());
    rig.run(128);
    assert!(rig.control.is_settled());
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    assert!(peak(&rig.run(512)) > 0.02);
}

#[test]
fn process_never_allocates_while_samplers_play_and_their_samples_come_and_go() {
    let mut rig = Rig::new();
    rig.send(&sampler(0));
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let mut replies = [0; 8192];
    let modes = [PITCHED, SampleMode::Sliced];
    let mut loudest = 0.0_f32;
    for quantum in 0_usize..3_000 {
        if quantum % 40 == 0 {
            let sample = u16::try_from(quantum / 40 % 3).expect("small");
            let frames = 2_000 + 1_500 * usize::from(sample);
            let channels = 1 + u8::try_from(quantum / 40 % 2).expect("small");
            load(&mut rig, sample, channels, &level(usize::from(channels) * frames, 0.5));
        }
        if quantum % 25 == 5 {
            let sample = u16::try_from(quantum / 25 % 3).expect("small");
            if quantum % 75 == 5 {
                rig.send(&sampler(0));
            }
            rig.send(&told(0, sample, modes[quantum / 25 % 2], &[0, 700, 1_500]));
        }
        if quantum % 90 == 60 {
            rig.send(&[free(u16::try_from(quantum / 90 % 3).expect("small"))]);
        }
        if quantum % 7 == 0 {
            let pitch = 36 + u8::try_from(quantum / 7 % 30).expect("small");
            rig.send(&[live_on(0, 0, pitch)]);
        }
        if quantum % 7 == 4 {
            let pitch = 36 + u8::try_from(quantum / 7 % 30).expect("small");
            rig.send(&[live_off(0, 0, pitch)]);
        }
        assert_no_alloc(|| rig.audio.process(&mut left, &mut right));
        assert!(left.iter().chain(&right).all(|x| x.is_finite()));
        loudest = loudest.max(peak(&left));
        rig.control.drain(&mut replies);
    }
    assert!(loudest > 0.05, "the samplers were measured in silence");
}

#[test]
fn a_playing_loop_never_allocates_or_stops_while_a_minute_of_stereo_arrives_is_swapped_and_sliced()
{
    let mut rig = Rig::new();
    let loop_notes: Vec<Note> =
        (0..16).map(|step| (0, 48 + step % 5, i32::from(step) * 240, 200)).collect();
    rig.send(&melodic(1, 1));
    rig.send(&clip(0, 0, &loop_notes));
    rig.send(&[Command::SetPattern(pattern(0, 1, &[(1, 0)]))]);
    rig.send(&sampler(0));
    rig.send(&[play(0)]);
    let minute: Vec<f32> =
        (0..60 * 48_000 * 2).map(|value| if value % 2 == 0 { 0.3 } else { -0.3 }).collect();
    let mut records = Vec::new();
    command::sample(&mut records, SampleId(1), 2, &minute);
    let chunk_record =
        HEADER + command::SAMPLE_CHUNK_HEADER_BYTES + 2 * 4 * command::SAMPLE_CHUNK_FRAMES;
    let (begin, rest) = records.split_at(HEADER + 7);
    rig.control.push(begin);
    let mut batches = rest.chunks(chunk_record);
    let (mut left, mut right) = ([0.0; 128], [0.0; 128]);
    let mut replies = [0; 8192];
    let mut quiet_quanta = 0;
    let mut arrived = false;
    for quantum in 0_usize..4_000 {
        match batches.next() {
            Some(batch) => rig.control.push(batch),
            None if !arrived => {
                arrived = true;
                rig.send(&told(0, 1, PITCHED, &[]));
            }
            None => {}
        }
        if arrived && quantum % 50 == 0 {
            let slices = [0, 48_000 * (u32::try_from(quantum % 7).expect("small") + 1)];
            rig.send(&told(0, 1, SampleMode::Sliced, &slices));
            rig.send(&[live_on(0, 0, ONE_SHOT_NOTE + 1)]);
        }
        assert_no_alloc(|| rig.audio.process(&mut left, &mut right));
        assert!(left.iter().chain(&right).all(|x| x.is_finite()));
        if peak(&left) < 1.0e-4 {
            quiet_quanta += 1;
        }
        rig.control.drain(&mut replies);
    }
    assert!(arrived, "the minute arrived");
    assert!(quiet_quanta < 400, "the loop went quiet for {quiet_quanta} quanta");
}

fn arriving(rig: &mut Rig, sample: u16, pcm: &[f32]) -> Vec<Vec<u8>> {
    let mut records = Vec::new();
    command::sample(&mut records, SampleId(sample), 1, pcm);
    let chunk_record =
        HEADER + command::SAMPLE_CHUNK_HEADER_BYTES + 4 * command::SAMPLE_CHUNK_FRAMES;
    let (begin, rest) = records.split_at(HEADER + 7);
    rig.control.push(begin);
    rest.chunks(chunk_record).map(<[u8]>::to_vec).collect()
}

#[test]
fn an_instrument_built_while_its_sample_arrives_is_heard_once_the_sample_is_whole() {
    let mut rig = Rig::new();
    let batches = arriving(&mut rig, 0, &level(48_000, 0.5));
    let (first, rest) = batches.split_at(batches.len() / 2);
    for batch in first {
        rig.control.push(batch);
        rig.run(128);
    }
    rig.send(&sampler(0)).send(&told(0, 0, PITCHED, &[]));
    rig.run(512);
    rig.send(&[live_on(0, 0, 60)]);
    assert!(peak(&rig.run(512)) < 1.0e-6, "nothing is heard before the sample is whole");
    rig.send(&[live_off(0, 0, 60)]);
    for batch in rest {
        rig.control.push(batch);
        rig.run(128);
    }
    rig.run(512);
    rig.send(&[live_on(0, 0, 60)]);
    assert!(peak(&rig.run(1_024)) > 0.1, "the instrument hears its sample once it is whole");
}

#[test]
fn an_instrument_built_again_while_its_sample_arrives_again_is_heard_once_the_second_upload_ends() {
    let mut rig = Rig::new();
    rig.send(&sampler(0)).send(&told(0, 0, PITCHED, &[]));
    for batch in arriving(&mut rig, 0, &level(48_000, 0.5)) {
        rig.control.push(&batch);
        rig.run(128);
    }
    rig.run(512);
    let again = arriving(&mut rig, 0, &level(48_000, 0.5));
    rig.send(&sampler(0)).send(&told(0, 0, PITCHED, &[]));
    for batch in again {
        rig.control.push(&batch);
        rig.run(128);
    }
    rig.run(512);
    rig.send(&[live_on(0, 0, 60)]);
    assert!(peak(&rig.run(1_024)) > 0.1, "the rebuilt instrument hears the sample uploaded again");
}

#[test]
fn telemetry_carries_where_the_focused_tracks_sampler_voices_read_their_sample() {
    let mut rig = playing(SampleMode::Sliced, &[0, 4_800, 9_600], &level(14_400, 0.5));
    rig.send(&[Command::SetFocus(SetFocus { track: TrackId(0), insert: None })]);
    rig.run(2_048);
    let quiet = { rig.last().playheads };
    assert!(quiet.iter().all(|head| *head == lp_engine::reply::NO_PLAYHEAD));
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE + 1)]);
    rig.run(2_400);
    let report = rig.last();
    let heads = { report.playheads };
    let head = heads[0];
    assert!((4_800 + 64..9_600).contains(&head), "inside the second slice and moving: {head}");
    assert_eq!({ report.playhead_instrument }, InstrumentId(0));
    assert!(heads[1..].iter().all(|head| *head == lp_engine::reply::NO_PLAYHEAD));
}

#[test]
fn a_slice_the_editor_marks_reversed_plays_backwards_and_its_neighbours_forwards() {
    let ramp: Vec<f32> = (0..9_600_u16).map(|frame| f32::from(frame) / 9_600.0).collect();
    let mut commands = told(0, 0, SampleMode::Sliced, &[0, 4_800]);
    commands.insert(commands.len() - 1, Command::SamplerReverse(SamplerReverse { slice: 1 }));
    let mut rig = Rig::new();
    rig.send(&sampler(0)).send(&commands);
    load(&mut rig, 0, 1, &ramp);
    rig.run(256);
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE + 1)]);
    let backwards = rig.run(2_400);
    let louder_late = |heard: &[f32]| heard[1_600].abs() > heard[400].abs();
    assert!(!louder_late(&backwards), "the second slice runs down from its end");
    rig.run(4_800);
    rig.send(&[live_on(0, 0, ONE_SHOT_NOTE)]);
    let forwards = rig.run(2_400);
    assert!(louder_late(&forwards), "the first slice runs up from its start");
}
