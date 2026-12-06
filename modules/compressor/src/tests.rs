extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_module::{Block, Effect, Init, ParamBlock, ParamId, Status, Stereo, StoredValues};

use super::Compressor;
use crate::colour;
use crate::params::{DEEPEST_THRESHOLD_DB, Settings};
use crate::reference::{Frame, Parameters, Reference};

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;

struct Rig {
    effect: Compressor,
    params: Vec<f32>,
    status: Status,
}

impl Rig {
    fn with(changes: &[(&str, f32)]) -> Self {
        let mut rig = Self {
            effect: Compressor::build(&Init::at(FS)),
            params: Compressor::DESCRIPTOR.params.iter().map(|param| param.default).collect(),
            status: Status::Active,
        };
        for (help, value) in changes {
            rig.set(help, *value);
        }
        rig
    }

    fn set(&mut self, help: &str, value: f32) {
        let index = Compressor::DESCRIPTOR.params.iter().position(|param| param.help == help);
        self.params[index.expect("a parameter")] = value;
    }

    fn settings(&self) -> Settings {
        Settings::read(&self.params).expect("settings")
    }

    fn block(&mut self, l: &mut [f32], r: &mut [f32], sidechain: Option<(&[f32], &[f32])>) {
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: true };
        let params = ParamBlock { start: &self.params, end: &self.params };
        self.status = self.effect.process(&ctx, &params, &mut Stereo { l, r }, sidechain);
    }

    fn run(&mut self, left: &[f32], right: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (left.to_vec(), right.to_vec());
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            self.block(l, r, None);
        }
        (left, right)
    }

    fn mono(&mut self, input: &[f32]) -> Vec<f32> {
        self.run(input, input).0
    }

    fn keyed(&mut self, input: &[f32], key: &[f32]) -> Vec<f32> {
        let (mut left, mut right) = (input.to_vec(), input.to_vec());
        let blocks = left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK));
        for ((l, r), key) in blocks.zip(key.chunks(SUB_BLOCK)) {
            self.block(l, r, Some((key, key)));
        }
        left
    }
}

const CLEAN: (&str, f32) = ("character", 0.0);
const GLUE: (&str, f32) = ("character", 1.0);
const MANUAL: (&str, f32) = ("auto_release", 0.0);
const AUTO: (&str, f32) = ("auto_release", 1.0);
const PEAKS: (&str, f32) = ("average", 0.0);
const QUICKEST_ATTACK: (&str, f32) = ("attack", 0.0);

fn amount_for(threshold_db: f32) -> f32 {
    threshold_db / DEEPEST_THRESHOLD_DB
}

fn ratio_for(ratio: f32) -> f32 {
    math::log2(ratio) / math::log2(20.0)
}

fn attack_for(seconds: f32) -> f32 {
    math::log2(seconds / 0.0001) / math::log2(1_000.0)
}

fn release_for(seconds: f32) -> f32 {
    math::log2(seconds / 0.05) / math::log2(30.0)
}

fn knee_for(db: f32) -> f32 {
    db / 24.0
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    let power: f32 = signal.iter().map(|x| x * x).sum();
    math::sqrt(power / math::from_usize(signal.len().max(1)))
}

fn decibels(gain: f32) -> f32 {
    20.0 * math::log10(gain.abs().max(1.0e-9))
}

fn steady(level_db: f32, frames: usize) -> Vec<f32> {
    vec![math::db_to_gain(level_db); frames]
}

fn sine(hz: f32, level: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|frame| {
            let turns = math::from_usize(frame) * hz / FS;
            level * math::sin(math::TAU * (turns - math::floor(turns)))
        })
        .collect()
}

fn programme(level: f32) -> Vec<f32> {
    let beat = 24_000;
    let mut noise = Noise::new(11);
    (0..beat * 8)
        .map(|frame| {
            let in_beat = frame % beat;
            let t = math::from_usize(in_beat) / FS;
            let kick = 0.9
                * math::exp(-t * 18.0)
                * math::sin(math::TAU * 55.0 * t * (1.0 + math::exp(-t * 40.0)));
            let snare = if (frame / beat) % 2 == 1 { 0.5 * math::exp(-t * 25.0) } else { 0.0 };
            let half = math::from_usize(frame % (beat / 2)) / FS;
            let hat = 0.15 * math::exp(-half * 90.0);
            let wobble = noise.bipolar();
            let bass_turns = math::from_usize(frame) * 110.0 / FS;
            let bass = 0.3
                * math::exp(-half * 6.0)
                * math::sin(math::TAU * (bass_turns - math::floor(bass_turns)));
            level * (kick + (snare + hat) * wobble + bass)
        })
        .collect()
}

fn spread(signal: &[f32]) -> f32 {
    let mut levels: Vec<f32> = signal.chunks(2_400).map(|window| decibels(rms(window))).collect();
    levels.sort_by(f32::total_cmp);
    let at = |share: usize| levels[(levels.len() - 1) * share / 10];
    at(9) - at(1)
}

fn paper_soft_knee(level_db: f32, threshold_db: f32, ratio: f32, knee_db: f32) -> f32 {
    let over = level_db - threshold_db;
    if 2.0 * over < -knee_db {
        level_db
    } else if knee_db > 0.0 && 2.0 * over.abs() <= knee_db {
        let into = over + knee_db / 2.0;
        level_db + (1.0 / ratio - 1.0) * into * into / (2.0 * knee_db)
    } else {
        threshold_db + over / ratio
    }
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Compressor::DESCRIPTOR.check(), Ok(()));
    let mains: Vec<&str> = Compressor::DESCRIPTOR
        .params
        .iter()
        .filter(|param| param.main)
        .map(|param| param.name)
        .collect();
    assert_eq!(mains, ["Amount", "Attack", "Release", "Ratio"]);
}

#[test]
fn stays_bounded_at_every_extreme() {
    let mut noise = Noise::new(5);
    let input: Vec<f32> = (0..4_800).map(|_| noise.bipolar()).collect();
    for corner in 0..1_u32 << Compressor::DESCRIPTOR.params.len() {
        let mut rig = Rig::with(&[]);
        for (index, value) in rig.params.iter_mut().enumerate() {
            *value = if corner >> index & 1 == 1 { 1.0 } else { 0.0 };
        }
        let out = rig.mono(&input);
        assert!(out.iter().all(|x| x.is_finite() && x.abs() < 60.0), "{:?}", rig.params);
    }
}

#[test]
fn the_static_curve_is_the_papers_soft_knee() {
    let measure = |amount: f32, ratio: f32, knee: f32, level_db: f32| {
        let mut rig = Rig::with(&[
            CLEAN,
            MANUAL,
            PEAKS,
            QUICKEST_ATTACK,
            ("release", 0.0),
            ("amount", amount),
            ("ratio", ratio),
            ("knee", knee),
        ]);
        let out = rig.mono(&steady(level_db, 9_600));
        decibels(out[9_599]) - level_db
    };
    for threshold_db in [-6.0, -20.0, -34.0] {
        for ratio in [1.5, 4.0, 20.0] {
            for knee_db in [0.0, 6.0, 18.0] {
                let set = (amount_for(threshold_db), ratio_for(ratio), knee_for(knee_db));
                let unity = measure(set.0, set.1, set.2, -80.0);
                for level_db in [-50.0, -30.0, -22.0, -20.0, -17.0, -10.0, -3.0, 0.0] {
                    let gain = measure(set.0, set.1, set.2, level_db) - unity;
                    let expected =
                        paper_soft_knee(level_db, threshold_db, ratio, knee_db) - level_db;
                    assert!(
                        (gain - expected).abs() < 0.1,
                        "T {threshold_db} R {ratio} W {knee_db} at {level_db}: {gain} against {expected}"
                    );
                }
            }
        }
    }
}

fn reduction_after(rig: &mut Rig, input: &[f32]) -> Vec<f32> {
    let unity = rig.settings().curve.makeup_db() + rig.settings().trim_db;
    rig.mono(input)
        .iter()
        .zip(input)
        .map(|(out, x)| unity - (decibels(*out) - decibels(*x)))
        .collect()
}

#[test]
fn attack_and_release_take_the_time_their_knobs_say() {
    for (attack, release) in [(0.001, 0.08), (0.01, 0.3), (0.05, 1.2)] {
        let mut rig = Rig::with(&[
            CLEAN,
            MANUAL,
            PEAKS,
            ("amount", amount_for(-20.0)),
            ("ratio", ratio_for(20.0)),
            ("knee", 0.0),
            ("attack", attack_for(attack)),
            ("release", release_for(release)),
        ]);
        rig.mono(&steady(-60.0, 4_800));
        let loud = reduction_after(&mut rig, &steady(0.0, 96_000));
        let full = loud[95_999];
        let frames = |seconds: f32| math::to_usize(seconds * FS);
        let share = loud[frames(attack) - 1] / full;
        assert!((share - 0.632).abs() < 0.02, "attack {attack}: {share} after its time");
        let quiet = reduction_after(&mut rig, &steady(-60.0, 192_000));
        let left = quiet[frames(release + attack) - 1] / full;
        assert!((left - 0.368).abs() < 0.03, "release {release}: {left} left after its time");
    }
}

#[test]
fn nothing_overshoots_the_curve_the_detector_predicts() {
    let attack = 0.005;
    let mut rig = Rig::with(&[
        CLEAN,
        MANUAL,
        PEAKS,
        ("amount", amount_for(-20.0)),
        ("ratio", ratio_for(4.0)),
        ("knee", 0.0),
        ("attack", attack_for(attack)),
    ]);
    rig.mono(&steady(-60.0, 4_800));
    let reductions = reduction_after(&mut rig, &steady(0.0, 48_000));
    let target = 15.0;
    let keep = math::exp(-1.0 / (attack * FS));
    for (frame, reduction) in reductions.iter().enumerate() {
        let predicted = target * (1.0 - math::powi(keep, i32::try_from(frame + 1).expect("short")));
        assert!(
            (reduction - predicted).abs() < 0.05,
            "{reduction} at {frame}, {predicted} predicted"
        );
        assert!(*reduction <= target + 0.01, "it never turns down more than the curve asks");
    }
}

fn recovery_frames(burst: usize) -> usize {
    let mut rig = Rig::with(&[
        CLEAN,
        AUTO,
        PEAKS,
        ("amount", amount_for(-20.0)),
        ("ratio", ratio_for(4.0)),
        ("release", release_for(0.6)),
    ]);
    rig.mono(&steady(-60.0, 4_800));
    rig.mono(&steady(0.0, burst));
    let quiet = reduction_after(&mut rig, &steady(-60.0, 192_000));
    quiet.iter().position(|reduction| *reduction < 1.0).expect("it recovers")
}

#[test]
fn after_a_short_burst_it_lets_go_sooner_than_after_a_long_one() {
    let short = recovery_frames(1_440);
    let long = recovery_frames(96_000);
    assert!(short * 3 < long, "a 30 ms burst recovers in {short} frames, two seconds in {long}");
    let mut manual = Rig::with(&[CLEAN, MANUAL, ("release", release_for(0.6))]);
    manual.mono(&steady(0.0, 1_440));
    let after_short = reduction_after(&mut manual, &steady(-60.0, 192_000));
    let manual_short = after_short.iter().position(|reduction| *reduction < 1.0).expect("recovers");
    assert!(short < manual_short, "auto {short} against manual {manual_short}");
}

#[test]
fn both_sides_are_turned_down_together_so_the_image_stays_put() {
    let mut rig = Rig::with(&[CLEAN, ("amount", amount_for(-20.0)), ("ratio", ratio_for(4.0))]);
    let (left, right) = rig.run(&steady(-6.0, 48_000), &steady(-40.0, 48_000));
    let moved = [decibels(left[47_999]) + 6.0, decibels(right[47_999]) + 40.0];
    assert!((moved[0] - moved[1]).abs() < 0.01, "{moved:?}");
    assert!(rig.effect.detector.reduction_db() > 5.0, "and it did compress");
}

#[test]
fn a_sidechain_decides_instead_of_the_sound_itself() {
    let mut rig =
        Rig::with(&[CLEAN, MANUAL, ("amount", amount_for(-20.0)), ("ratio", ratio_for(20.0))]);
    let unity = rig.settings().curve.makeup_db();
    let quiet_key = rig.keyed(&steady(0.0, 48_000), &steady(-90.0, 48_000));
    assert!((decibels(quiet_key[47_999]) - unity).abs() < 0.1, "a quiet sidechain lets it through");
    let loud_key = rig.keyed(&steady(-40.0, 48_000), &steady(0.0, 48_000));
    let ducked = decibels(loud_key[47_999]) + 40.0 - unity;
    assert!((ducked + 19.0).abs() < 0.2, "a loud one ducks it by its own level: {ducked}");
}

#[test]
fn a_sidechain_one_sub_block_late_ducks_one_sub_block_later_with_its_attack() {
    let attack = 0.004;
    let duck = |late: usize| {
        let mut rig = Rig::with(&[
            CLEAN,
            MANUAL,
            PEAKS,
            ("amount", amount_for(-20.0)),
            ("ratio", ratio_for(20.0)),
            ("knee", 0.0),
            ("attack", attack_for(attack)),
        ]);
        let mut key = vec![0.0; 4_800 + late];
        key.extend(steady(0.0, 9_600));
        key.truncate(14_400);
        let input = steady(-30.0, 14_400);
        let out = rig.keyed(&input, &key);
        let unity = rig.settings().curve.makeup_db();
        out.iter().map(|x| unity - (decibels(*x) + 30.0)).collect::<Vec<f32>>()
    };
    let on_time = duck(0);
    let late = duck(SUB_BLOCK);
    let full = on_time[14_399];
    assert!((full - 19.0).abs() < 0.2, "{full}");
    let attack_frames = math::to_usize(attack * FS);
    let share = on_time[4_800 + attack_frames - 1] / full;
    assert!((share - 0.632).abs() < 0.02, "{share} of the duck after the attack time");
    assert!(on_time[4_799].abs() < 1.0e-3, "nothing before the key arrives");
    for frame in 4_800..9_600 {
        assert!((late[frame + SUB_BLOCK] - on_time[frame]).abs() < 1.0e-3, "at {frame}");
    }
}

#[test]
fn the_low_cut_stops_it_hearing_the_bass() {
    let reduction = |low_cut, hz: f32| {
        let mut rig =
            Rig::with(&[CLEAN, ("amount", amount_for(-20.0)), ("ratio", ratio_for(20.0))]);
        rig.set("low_cut", low_cut);
        rig.mono(&sine(hz, 1.0, 96_000));
        rig.effect.detector.reduction_db()
    };
    assert!(reduction(0.0, 60.0) > 12.0);
    assert!(reduction(1.0, 60.0) < 6.0 && reduction(1.0, 3_000.0) > 12.0);
}

#[test]
fn turning_up_the_amount_makes_it_denser_but_not_louder() {
    for character in [CLEAN, GLUE] {
        let input = programme(0.5);
        let mut levels = Vec::new();
        let mut spreads = Vec::new();
        for step in 0..=10_u8 {
            let mut rig = Rig::with(&[character, ("amount", f32::from(step) / 10.0)]);
            let out = rig.mono(&input);
            let measured = &out[48_000..];
            levels.push(decibels(rms(measured)));
            spreads.push(spread(measured));
        }
        let quietest = levels.iter().copied().fold(f32::MAX, f32::min);
        let loudest = levels.iter().copied().fold(f32::MIN, f32::max);
        assert!(loudest - quietest < 4.0, "{levels:?}");
        let bypassed = decibels(rms(&input[48_000..]));
        assert!(levels.iter().all(|level| (level - bypassed).abs() < 2.0), "{bypassed} {levels:?}");
        assert!(spreads[10] < spreads[0] - 4.0, "denser: {spreads:?}");
    }
}

#[test]
fn a_higher_ratio_holds_more_back_and_a_slower_attack_lets_the_hit_through() {
    let hit = programme(0.5);
    let crest = |changes: &[(&str, f32)]| {
        let mut rig = Rig::with(changes);
        let out = rig.mono(&hit);
        decibels(peak(&out[48_000..])) - decibels(rms(&out[48_000..]))
    };
    let base = [CLEAN, ("amount", 0.6), ("attack", attack_for(0.001))];
    let spread_with = |changes: &[(&str, f32)]| {
        let mut rig = Rig::with(changes);
        spread(&rig.mono(&hit)[48_000..])
    };
    let gentle = spread_with(&[base[0], base[1], base[2], ("ratio", ratio_for(1.5))]);
    let hard = spread_with(&[base[0], base[1], base[2], ("ratio", ratio_for(10.0))]);
    assert!(hard < gentle - 2.0, "ratio: {gentle} then {hard}");
    let clamps = crest(&[base[0], base[1], ("attack", attack_for(0.0003))]);
    let punches = crest(&[base[0], base[1], ("attack", attack_for(0.03))]);
    assert!(punches > clamps + 2.0, "attack: {clamps} then {punches}");
}

#[test]
fn glue_leaves_quiet_sound_alone_and_rounds_only_the_loudest_peaks() {
    let unity = [("amount", 0.0), ("ratio", 0.0)];
    let level = |character, amplitude: f32| {
        let mut rig = Rig::with(&[character, unity[0], unity[1]]);
        peak(&rig.mono(&sine(200.0, amplitude, 9_600))[4_800..])
    };
    let quiet = decibels(level(GLUE, 0.03)) - decibels(level(CLEAN, 0.03));
    assert!(quiet.abs() < 0.15, "{quiet} dB apart when quiet");
    let loud = decibels(level(GLUE, 1.0)) - decibels(level(CLEAN, 1.0));
    assert!((-2.0..-0.5).contains(&loud), "{loud} dB apart at full scale");
}

#[test]
fn the_colour_stage_follows_the_upstream_loop_sample_for_sample() {
    let mut noise = Noise::new(3);
    let left: Vec<f32> = (0..20_000).map(|_| 1.2 * noise.bipolar()).collect();
    let right: Vec<f32> = (0..20_000).map(|_| 0.3 * noise.bipolar()).collect();
    for a in [0.0, 0.3, 0.8] {
        let mut reference = Reference::new(0x2545_F491, 0x1357_9BDF);
        let (mut out_l, mut out_r) =
            (vec![Frame::default(); 20_000], vec![Frame::default(); 20_000]);
        for (((l, r), ol), or) in left
            .chunks(512)
            .zip(right.chunks(512))
            .zip(out_l.chunks_mut(512))
            .zip(out_r.chunks_mut(512))
        {
            reference.process_replacing(Parameters { a, b: 1.0 }, l, r, ol, or);
        }
        for frame in out_l.iter().chain(&out_r) {
            let (dry, compressed) = (narrow(frame.dry), narrow(frame.compressed));
            let ours = colour::pressure_stage(dry, compressed);
            assert!((ours - frame.out).abs() < 2.0e-6, "{ours} against {} at A {a}", frame.out);
        }
    }
}

#[expect(clippy::cast_possible_truncation, reason = "the stage runs in f32")]
fn narrow(x: f64) -> f32 {
    x as f32
}

#[test]
fn its_reduction_comes_to_exact_rest_without_subnormals() {
    for changes in [[CLEAN, MANUAL], [GLUE, AUTO]] {
        let mut rig = Rig::with(&changes);
        rig.set("release", 0.0);
        rig.mono(&programme(0.5));
        let mut reductions = [0.0_f32; SUB_BLOCK];
        let settings = rig.settings();
        let silence = [0.0_f32; SUB_BLOCK];
        let mut blocks = 0;
        while !rig.effect.detector.is_at_rest() {
            rig.effect.detector.follow(&settings, &silence, &silence, &mut reductions);
            assert!(reductions.iter().all(|x| *x == 0.0 || x.is_normal()), "{reductions:?}");
            blocks += 1;
            assert!(blocks < 48_000, "it rests");
        }
        assert_eq!(rig.effect.detector.reduction_db().to_bits(), 0.0_f32.to_bits());
    }
}

#[test]
fn ends_in_exact_silence_and_a_reset_forgets_everything() {
    for character in [CLEAN, GLUE] {
        let mut rig = Rig::with(&[character]);
        rig.mono(&programme(0.8));
        rig.effect.reset();
        assert_eq!(peak(&rig.mono(&vec![0.0; 4_800])), 0.0, "after a reset");
        assert_eq!(rig.status, Status::Silent);
        let fresh = Rig::with(&[character]).mono(&programme(0.3));
        assert_eq!(rig.mono(&programme(0.3)), fresh, "a reset leaves nothing behind");
        rig.mono(&programme(0.8));
        let mut waited = 0;
        while rig.status != Status::Silent && waited < 480_000 {
            assert!(matches!(rig.status, Status::Active | Status::Tail(_)));
            rig.mono(&[0.0; 480]);
            waited += 480;
        }
        assert_eq!(rig.status, Status::Silent);
        assert_eq!(peak(&rig.mono(&[0.0; 480])), 0.0);
    }
}

struct Stored(Vec<(u16, f32)>);

impl StoredValues for Stored {
    fn get(&self, id: ParamId) -> Option<f32> {
        self.0.iter().find(|(stored, _)| *stored == id.0).map(|(_, value)| *value)
    }

    fn set(&mut self, id: ParamId, value: f32) {
        self.remove(id);
        self.0.push((id.0, value));
    }

    fn remove(&mut self, id: ParamId) {
        self.0.retain(|(stored, _)| *stored != id.0);
    }
}

#[test]
fn a_song_from_the_first_version_keeps_what_has_an_equivalent() {
    let mut stored =
        Stored(vec![(0, 2.0 / 3.0), (1, 0.4), (2, 0.5), (3, 0.5), (4, 0.3), (5, 0.6), (6, 0.2)]);
    assert_eq!(Compressor::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    let value = |id| stored.get(ParamId(id));
    assert!((value(0).expect("amount") - 0.5).abs() < 1.0e-5, "-20 dB is half the amount");
    assert_eq!(
        (value(1), value(2), value(4), value(6)),
        (Some(0.4), Some(0.5), Some(0.3), Some(0.2))
    );
    let release = math::exponential(value(3).expect("release"), 0.05, 1.5);
    assert!((release - 0.1).abs() < 1.0e-4, "the release keeps its time: {release}");
    assert_eq!(value(5), None, "the old fixed make-up gives way to the automatic one");
    let mut short = Stored(vec![(3, 0.0), (0, 0.0)]);
    assert_eq!(Compressor::DESCRIPTOR.migrate(1, &mut short), Ok(()));
    assert_eq!((short.get(ParamId(3)), short.get(ParamId(0))), (Some(0.0), Some(1.0)));
}

#[test]
fn its_meter_reads_the_reduction_it_applied_at_the_end_of_each_block() {
    let mut rig = Rig::with(&[CLEAN, ("amount", amount_for(-24.0)), ("ratio", ratio_for(6.0))]);
    assert_eq!(rig.effect.meter(), Some(0.0));
    let input = programme(0.8);
    let unity = rig.settings().curve.makeup_db() + rig.settings().trim_db;
    let mut deepest: f32 = 0.0;
    for block in input.chunks(SUB_BLOCK) {
        let (mut l, mut r) = (block.to_vec(), block.to_vec());
        rig.block(&mut l, &mut r, None);
        let (Some(out), Some(x)) = (l.last(), block.last()) else { continue };
        if x.abs() < 1.0e-3 {
            continue;
        }
        let applied = unity - (decibels(*out) - decibels(*x));
        let shown = rig.effect.meter().expect("a compressor always has a reading");
        assert!((shown - applied).abs() < 0.01, "shows {shown} dB, applied {applied} dB");
        deepest = deepest.max(shown);
    }
    assert!(deepest > 6.0, "the programme is turned down: {deepest} dB");
    rig.effect.reset();
    assert_eq!(rig.effect.meter(), Some(0.0));
}
