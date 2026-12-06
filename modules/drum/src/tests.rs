extern crate std;

use std::collections::BTreeMap;
use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_module::{
    Block, Flags, Init, NoteOn, ParamBlock, ParamId, Source, Status, Stereo, StoredValues,
};

use super::Drum;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;
const REFERENCE_PITCH: f32 = 36.0;

const MODEL: usize = 0;
const TUNE: usize = 1;
const DECAY: usize = 2;
const SNAP: usize = 4;
const PITCH_DROP: usize = 5;
const GRIT: usize = 6;
const MAIN: [usize; 4] = [1, 2, 3, 4];

const KICK: f32 = 0.0;
const SYNTH_KICK: f32 = 1.0 / 7.0;
const SNARE: f32 = 2.0 / 7.0;
const SYNTH_SNARE: f32 = 3.0 / 7.0;
const CLOSED_HAT: f32 = 4.0 / 7.0;
const OPEN_HAT: f32 = 5.0 / 7.0;
const CLAP: f32 = 6.0 / 7.0;
const PERCUSSION: f32 = 1.0;
const ALL_MODELS: [f32; 8] =
    [KICK, SYNTH_KICK, SNARE, SYNTH_SNARE, CLOSED_HAT, OPEN_HAT, CLAP, PERCUSSION];

struct Player {
    shared: <Drum as Source>::Shared,
    voice: <Drum as Source>::Voice,
    params: Vec<f32>,
    status: Status,
    sub_blocks: u32,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Drum::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Drum::build(&Init::at(FS)),
            voice: <Drum as Source>::Voice::default(),
            params,
            status: Status::Silent,
            sub_blocks: 0,
        }
    }

    fn hit(&mut self, pitch: f32) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let seed = self.sub_blocks;
        let note = NoteOn { pitch, velocity: 1.0, accent: 0.0, legato: false, seed };
        Drum::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn render(&mut self, frames: usize) -> Vec<f32> {
        let (mut left, mut right) = (vec![9.0; frames], vec![9.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            self.sub_blocks += 1;
            Drum::update(&mut self.shared, &ctx, &params);
            self.status =
                Drum::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        assert_eq!(left, right);
        left
    }
}

fn play(changes: &[(usize, f32)], pitch: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.hit(pitch);
    player.render(frames)
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
}

fn strongest_hz(signal: &[f32], candidates: core::ops::Range<u16>) -> f32 {
    let amplitude = |hz: f32| {
        let mut phasor = Phasor::default();
        let (mut re, mut im) = (0.0, 0.0);
        for x in signal {
            let angle = math::TAU * phasor.tick(hz / FS);
            re += x * math::cos(angle);
            im += x * math::sin(angle);
        }
        re * re + im * im
    };
    candidates.map(f32::from).max_by(|a, b| amplitude(*a).total_cmp(&amplitude(*b))).unwrap()
}

#[test]
fn descriptor_follows_the_rules_and_shapes_its_own_hits() {
    assert_eq!(Drum::DESCRIPTOR.check(), Ok(()));
    assert!(Drum::DESCRIPTOR.flags.contains(Flags::SELF_ENVELOPED.with(Flags::ONE_SHOT)));
    let main: Vec<usize> = (0..Drum::DESCRIPTOR.params.len())
        .filter(|index| Drum::DESCRIPTOR.params[*index].main)
        .collect();
    assert_eq!(main, MAIN);
}

#[test]
fn is_silent_before_its_first_hit() {
    let mut player = Player::new(&[]);
    assert!(player.render(64).iter().all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn every_model_hits_at_the_common_loudness() {
    for model in ALL_MODELS {
        let db = 20.0
            * math::log10(
                peak(&play(&[(MODEL, model)], REFERENCE_PITCH, 24_000)) * Drum::DESCRIPTOR.gain,
            );
        assert!((-14.0..=-12.0).contains(&db), "{db} dBFS for model {model}");
    }
}

#[test]
fn every_model_dies_to_exact_silence_even_at_full_decay() {
    for model in ALL_MODELS {
        for decay in [0.0, 0.5, 1.0] {
            let mut player = Player::new(&[(MODEL, model), (DECAY, decay)]);
            player.hit(REFERENCE_PITCH);
            player.render(1600);
            assert_eq!(player.status, Status::Active, "model {model} decay {decay}");
            player.render(48_000 * 8);
            assert_eq!(player.status, Status::Silent, "model {model} decay {decay}");
            assert!(player.render(4800).iter().all(|x| x.to_bits() == 0));
        }
    }
}

#[test]
fn it_never_drops_out_audibly_when_it_ends() {
    for model in ALL_MODELS {
        let signal = play(&[(MODEL, model)], REFERENCE_PITCH, 48_000 * 8);
        let last = signal.iter().rposition(|x| *x != 0.0).unwrap();
        assert!(peak(&signal[last.saturating_sub(64)..=last]) < 1.0e-3, "model {model}");
    }
}

#[test]
fn note_off_does_not_cut_the_hit() {
    let mut player = Player::new(&[]);
    player.hit(REFERENCE_PITCH);
    player.render(160);
    Drum::note_off(&mut player.voice);
    assert!(rms(&player.render(2400)) > 0.05);
}

#[test]
fn kick_and_percussion_sound_at_the_tuned_pitch_and_follow_the_note() {
    let kick = |tune: f32, pitch: f32| {
        strongest_hz(
            &play(&[(MODEL, KICK), (TUNE, tune), (DECAY, 1.0), (SNAP, 0.0)], pitch, 40_000)[4800..],
            20..250,
        )
    };
    let base = kick(0.5, REFERENCE_PITCH);
    assert!((base - 50.0).abs() <= 2.0, "{base} Hz");
    assert!((kick(0.5, REFERENCE_PITCH + 12.0) - 2.0 * base).abs() <= 4.0);
    assert!((kick(0.5 + 12.0 / 72.0, REFERENCE_PITCH) - 2.0 * base).abs() <= 4.0);

    let percussion = |pitch: f32| {
        strongest_hz(
            &play(&[(MODEL, PERCUSSION), (DECAY, 1.0), (3, 0.0), (SNAP, 0.0)], pitch, 24_000)
                [2400..],
            60..500,
        )
    };
    let base = percussion(REFERENCE_PITCH);
    assert!((percussion(REFERENCE_PITCH + 12.0) - 2.0 * base).abs() <= 4.0);
}

#[test]
fn decay_lengthens_every_model() {
    for model in ALL_MODELS {
        let length = |decay: f32| {
            let signal = play(&[(MODEL, model), (DECAY, decay)], REFERENCE_PITCH, 96_000);
            let limit = 0.05 * peak(&signal);
            signal.iter().rposition(|x| x.abs() > limit).unwrap()
        };
        assert!(length(1.0) > 2 * length(0.0), "model {model}");
        assert!(length(0.5) > length(0.0), "model {model}");
    }
}

#[test]
fn every_main_knob_changes_every_model() {
    for model in ALL_MODELS {
        for knob in MAIN {
            let low = play(&[(MODEL, model), (knob, 0.1)], REFERENCE_PITCH, 9600);
            let high = play(&[(MODEL, model), (knob, 0.9)], REFERENCE_PITCH, 9600);
            let difference: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a - b).collect();
            let share = rms(&difference) / rms(&low).max(rms(&high));
            assert!(share > 0.15, "knob {knob} of model {model}: {share}");
        }
    }
}

#[test]
fn closed_hat_is_shorter_than_open_hat() {
    let energy = |model: f32| {
        let signal = play(&[(MODEL, model)], REFERENCE_PITCH, 24_000);
        rms(&signal[4800..]) / peak(&signal)
    };
    assert!(energy(OPEN_HAT) > 5.0 * energy(CLOSED_HAT));
}

#[test]
fn the_model_of_a_sounding_hit_does_not_change_under_it() {
    let mut player = Player::new(&[(MODEL, KICK)]);
    player.hit(REFERENCE_PITCH);
    let mut turned = Player::new(&[(MODEL, KICK)]);
    turned.hit(REFERENCE_PITCH);
    turned.params[MODEL] = SNARE;
    assert_eq!(player.render(4800), turned.render(4800));
}

#[test]
fn the_same_stream_of_hits_renders_the_same_but_hits_vary_among_themselves() {
    let render = || {
        let mut player = Player::new(&[(MODEL, SNARE)]);
        player.hit(REFERENCE_PITCH);
        let first = player.render(96_000);
        player.hit(REFERENCE_PITCH);
        (first, player.render(96_000))
    };
    let (first, second) = render();
    assert_eq!((first.clone(), second.clone()), render());
    assert_ne!(first, second);
}

#[test]
fn a_rapid_retrigger_stays_at_the_level_of_a_single_hit() {
    for model in ALL_MODELS {
        let single = peak(&play(&[(MODEL, model)], REFERENCE_PITCH, 4800));
        let mut player = Player::new(&[(MODEL, model)]);
        for _ in 0..50 {
            player.hit(REFERENCE_PITCH);
            assert!(peak(&player.render(480)) < 2.5 * single, "model {model}");
        }
    }
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(13);
    for round in 0..600_u16 {
        let mut player = Player::new(&[]);
        for value in &mut player.params {
            *value =
                if round % 2 == 0 { noise.unit() } else { f32::from(u8::from(noise.unit() > 0.5)) };
        }
        player.hit(noise.unit() * 127.0);
        let signal = player.render(1600);
        assert!(
            signal.iter().all(|x| x.is_finite() && x.abs() < 10.0),
            "{} with {:?}",
            peak(&signal),
            player.params
        );
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    for model in ALL_MODELS {
        let expected = play(&[(MODEL, model)], REFERENCE_PITCH, 1_600);
        let mut player = Player::new(&[(MODEL, model)]);
        player.hit(REFERENCE_PITCH);
        let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
        let params = ParamBlock { start: &player.params, end: &player.params };
        let mut out = Stereo { l: &mut l, r: &mut r };
        Drum::render(&mut player.voice, &player.shared, &ctx, &params, &mut out);
        assert_eq!(l, expected, "model {model}");
    }
}

#[test]
fn every_hit_rises_from_silence_without_a_jump() {
    for model in ALL_MODELS {
        for snap in [0.0, 0.5, 1.0] {
            let hit = play(&[(MODEL, model), (SNAP, snap)], REFERENCE_PITCH, 4_800);
            let first = hit.iter().find(|x| **x != 0.0).copied().unwrap_or(0.0).abs();
            let attack = peak(&hit[..480]);
            assert!(first < 0.02 * attack, "model {model}: {first} of {attack}");
            assert!(peak(&hit[..96]) > 0.1 * attack, "model {model} still speaks at once");
        }
    }
}

#[test]
fn snap_sharpens_the_analog_kick_attack_and_pitch_drop_makes_it_fall() {
    let highs = |snap: f32| {
        let hit = play(&[(MODEL, KICK), (SNAP, snap)], REFERENCE_PITCH, 9_600);
        let mut filter = lp_dsp::svf::Svf::default();
        filter.set(1_500.0, 0.0, FS);
        let mut highs = hit.clone();
        filter.high_pass(&mut highs);
        (peak(&highs[..480]) / peak(&hit), peak(&highs[4_800..]) / peak(&hit))
    };
    for snap in [0.0, 0.3, 0.5] {
        assert!(highs(snap).1 < 0.01, "an undriven click is short: {:?}", highs(snap));
    }
    assert!(highs(0.5).0 > 0.08, "{:?}", highs(0.5));
    assert!(highs(1.0).0 > 1.5 * highs(0.3).0);

    let half_cycles = |hit: &[f32]| hit.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    let dropping = play(&[(MODEL, KICK), (PITCH_DROP, 0.5)], REFERENCE_PITCH, 9_600);
    assert!(half_cycles(&dropping[96..1_536]) > half_cycles(&dropping[7_200..8_640]), "it falls");
}

struct Stored(BTreeMap<u16, f32>);

impl StoredValues for Stored {
    fn get(&self, id: ParamId) -> Option<f32> {
        self.0.get(&id.0).copied()
    }

    fn set(&mut self, id: ParamId, value: f32) {
        self.0.insert(id.0, value);
    }

    fn remove(&mut self, id: ParamId) {
        self.0.remove(&id.0);
    }
}

fn migrated(first_version: &[(u16, f32)]) -> BTreeMap<u16, f32> {
    let mut stored = Stored(first_version.iter().copied().collect());
    assert_eq!(Drum::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
    stored.0
}

fn first_version_preset(model: f32, pitch: f32, tone: f32, noise: f32) -> Vec<(u16, f32)> {
    vec![(0, model), (1, pitch), (2, 0.5), (3, tone), (4, 0.45), (5, 0.1), (6, noise), (7, 0.2)]
}

#[test]
fn first_version_hits_open_as_the_model_that_sounds_like_them() {
    let factory = [
        ("kicks", first_version_preset(0.0, 0.527_778, 0.55, 0.08), KICK),
        ("snares", first_version_preset(0.2, 0.5, 0.4, 0.25), SNARE),
        ("closed hats", first_version_preset(0.4, 0.5, 0.6, 0.15), CLOSED_HAT),
        ("open hats", first_version_preset(0.6, 0.5, 0.55, 0.2), OPEN_HAT),
        ("claps", first_version_preset(0.8, 0.5, 0.45, 0.0), CLAP),
        ("cowbell", first_version_preset(1.0, 0.736_111, 0.7, 0.0), PERCUSSION),
        ("rim", first_version_preset(1.0, 0.944_444, 0.45, 0.1), PERCUSSION),
        (
            "wood block, too high for a kick",
            first_version_preset(1.0, 0.861_111, 0.15, 0.0),
            PERCUSSION,
        ),
        ("low tom", first_version_preset(1.0, 0.375, 0.08, 0.02), KICK),
        ("shaker", first_version_preset(1.0, 0.6, 0.3, 1.0), SYNTH_SNARE),
    ];
    for (what, before, model) in factory {
        let after = migrated(&before);
        assert!((after[&0] - model).abs() < 1.0e-6, "{what}: model {}", after[&0]);
        for id in after.keys() {
            assert!(Drum::DESCRIPTOR.params.iter().any(|param| param.id.0 == *id), "{what}: {id}");
        }
        let changed: Vec<u16> = before
            .iter()
            .filter(|(id, value)| *id != 0 && after.get(id) != Some(value))
            .map(|(id, _)| *id)
            .collect();
        let expected_changes: &[u16] = match what {
            "kicks" | "snares" | "rim" => &[6],
            "low tom" => &[1, 6],
            "shaker" => &[3, 4, 6],
            _ => &[],
        };
        if model == KICK || model == SNARE || model == PERCUSSION {
            assert_eq!(after.get(&6), Some(&0.0), "{what}: grit stays off, as noise was silent");
        }
        assert_eq!(changed, expected_changes, "{what} keeps every other value");
    }
    let tom = migrated(&first_version_preset(1.0, 0.375, 0.08, 0.02));
    assert!((tom[&1] - (0.375 + 24.0 / 72.0)).abs() < 1.0e-6, "the tom stays at its pitch");
    let shaker = migrated(&first_version_preset(1.0, 0.6, 0.3, 1.0));
    assert_eq!(shaker.get(&4), Some(&1.0), "the shaker stays all noise");
    assert_eq!(migrated(&[]).get(&0), Some(&KICK), "a stored default is still a kick");
}

#[test]
fn a_migrated_tom_sounds_at_the_pitch_it_had() {
    let tom = migrated(&first_version_preset(1.0, 0.375, 0.08, 0.02));
    let changes: Vec<(usize, f32)> = tom
        .iter()
        .map(|(id, value)| (usize::from(*id), *value))
        .filter(|(id, _)| *id != PITCH_DROP && *id != DECAY)
        .chain([(DECAY, 1.0), (SNAP, 0.0)])
        .collect();
    let hz = strongest_hz(&play(&changes, REFERENCE_PITCH, 24_000)[2_400..], 60..300);
    let first_version_hz = 200.0 * math::exp2((0.375 - 0.5) * 72.0 / 12.0);
    assert!((hz - first_version_hz).abs() < 4.0, "{hz} Hz against {first_version_hz} Hz");
}

fn migrated_from_second_version(stored: &[(u16, f32)]) -> BTreeMap<u16, f32> {
    let mut stored = Stored(stored.iter().copied().collect());
    assert_eq!(Drum::DESCRIPTOR.migrate(2, &mut stored), Ok(()));
    stored.0
}

fn second_version_hit(model: f32, noise: f32) -> Vec<(u16, f32)> {
    vec![(0, model), (1, 0.52), (2, 0.4), (3, 0.6), (4, 0.35), (5, 0.1), (6, noise), (7, 0.2)]
}

#[test]
fn a_second_version_hit_keeps_its_sound_where_noise_did_nothing() {
    for model in [KICK, SNARE, SYNTH_SNARE, PERCUSSION] {
        let before = second_version_hit(model, 0.7);
        let after = migrated_from_second_version(&before);
        let expected: BTreeMap<u16, f32> = second_version_hit(model, 0.0).into_iter().collect();
        assert_eq!(after, expected, "model {model}: a noise it never played is turned off");
    }
    for model in [SYNTH_KICK, CLOSED_HAT, OPEN_HAT, CLAP] {
        let before = second_version_hit(model, 0.7);
        let after = migrated_from_second_version(&before);
        assert_eq!(after, before.into_iter().collect(), "model {model} played its noise as grit");
    }
    let lone_lock = [(6, 0.7)];
    assert_eq!(
        migrated_from_second_version(&lone_lock),
        lone_lock.into_iter().collect(),
        "without its model a stored noise is kept"
    );
    let no_noise = [(0, SNARE), (4, 0.6)];
    assert_eq!(migrated_from_second_version(&no_noise), no_noise.into_iter().collect());
}

fn change_db(clean: &[f32], changed: &[f32]) -> f32 {
    let apart: Vec<f32> = clean.iter().zip(changed).map(|(a, b)| b - a).collect();
    20.0 * math::log10(rms(&apart).max(1.0e-12) / rms(clean))
}

fn hit_with_grit(model: f32, grit: f32) -> Vec<f32> {
    play(&[(MODEL, model), (GRIT, grit)], REFERENCE_PITCH, 24_000)
}

#[test]
fn grit_moves_every_model_by_an_audible_amount_along_its_whole_travel() {
    const TOP_HALF_DB: f32 = -36.0;
    let least_change_db = [
        (KICK, -10.0, 0.0),
        (SYNTH_KICK, -48.0, -28.0),
        (SNARE, -24.0, 0.0),
        (SYNTH_SNARE, -30.0, -10.0),
        (CLOSED_HAT, -38.0, -3.0),
        (OPEN_HAT, -38.0, -3.0),
        (CLAP, -30.0, -10.0),
        (PERCUSSION, -36.0, -18.0),
    ];
    for (model, first_tenth, whole) in least_change_db {
        let clean = hit_with_grit(model, 0.0);
        let half = hit_with_grit(model, 0.5);
        let full = hit_with_grit(model, 1.0);
        let figures = [
            change_db(&clean, &hit_with_grit(model, 0.1)),
            change_db(&clean, &full),
            change_db(&half, &full),
        ];
        assert!(
            figures[0] > first_tenth && figures[1] > whole && figures[2] > TOP_HALF_DB,
            "model {model}: a tenth, the whole travel and its top half move the hit by {figures:?} dB"
        );
    }
}

#[test]
fn voices_draw_their_noise_apart_so_one_never_changes_another() {
    for model in ALL_MODELS {
        let alone = play(&[(MODEL, model)], REFERENCE_PITCH, 4_800);
        let mut first = Player::new(&[(MODEL, model)]);
        let mut second = Player::new(&[(MODEL, model)]);
        first.hit(REFERENCE_PITCH);
        second.sub_blocks = 77;
        second.hit(REFERENCE_PITCH);
        let mut together = Vec::new();
        for _ in 0..(4_800 / SUB_BLOCK) {
            together.extend(first.render(SUB_BLOCK));
            second.render(SUB_BLOCK);
        }
        assert_eq!(alone, together, "model {model}");
    }
}

#[test]
fn a_hit_carries_nothing_into_the_next_one() {
    for model in [KICK, SNARE, PERCUSSION, CLOSED_HAT] {
        let mut player = Player::new(&[(MODEL, model)]);
        player.hit(REFERENCE_PITCH);
        let first = player.render(48_000);
        let elapsed = player.sub_blocks;
        player.sub_blocks = 0;
        player.hit(REFERENCE_PITCH);
        player.sub_blocks = elapsed;
        assert_eq!(first, player.render(48_000), "model {model}");
    }
}
