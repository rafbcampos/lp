extern crate std;

use std::vec;
use std::vec::Vec;

use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::phasor::Phasor;
use lp_dsp::pitch::note_to_hz;
use lp_module::{Block, Init, NoteOn, ParamBlock, Source, Status, Stereo};

use super::Wavetable;

const FS: f32 = 48_000.0;
const SUB_BLOCK: usize = 16;
const ENGINE_SMOOTHING: f32 = 0.2;
const LAST_WAVE: f32 = 6.9999;

const BANK: usize = 0;
const POSITION: usize = 1;
const ROW: usize = 2;
const STEPS: usize = 3;
const LOFI: usize = 4;
const WIDTH: usize = 5;

struct Player {
    shared: <Wavetable as Source>::Shared,
    voice: <Wavetable as Source>::Voice,
    params: Vec<f32>,
    status: Status,
}

impl Player {
    fn new(changes: &[(usize, f32)]) -> Self {
        let mut params: Vec<f32> = Wavetable::DESCRIPTOR.params.iter().map(|p| p.default).collect();
        for &(index, value) in changes {
            params[index] = value;
        }
        Self {
            shared: Wavetable::build(&Init::at(FS)),
            voice: <Wavetable as Source>::Voice::default(),
            params,
            status: Status::Silent,
        }
    }

    fn note(&mut self, pitch: f32, legato: bool) {
        let params = ParamBlock { start: &self.params, end: &self.params };
        let note = NoteOn { pitch, velocity: 1.0, accent: 0.0, legato, seed: 3 };
        Wavetable::note_on(&mut self.voice, &self.shared, &note, &params);
    }

    fn render(&mut self, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &self.params, end: &self.params };
            Wavetable::update(&mut self.shared, &ctx, &params);
            self.status = Wavetable::render(
                &mut self.voice,
                &self.shared,
                &ctx,
                &params,
                &mut Stereo { l, r },
            );
        }
        (left, right)
    }
}

impl Player {
    fn turn(&mut self, index: usize, to: f32, frames: usize) -> (Vec<f32>, Vec<f32>) {
        let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
        for (l, r) in left.chunks_mut(SUB_BLOCK).zip(right.chunks_mut(SUB_BLOCK)) {
            let start = self.params.clone();
            self.params[index] += (to - self.params[index]) * ENGINE_SMOOTHING;
            let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
            let params = ParamBlock { start: &start, end: &self.params };
            Wavetable::render(&mut self.voice, &self.shared, &ctx, &params, &mut Stereo { l, r });
        }
        (left, right)
    }
}

fn played(changes: &[(usize, f32)], pitch: f32, frames: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.note(pitch, false);
    player.render(frames).0
}

fn wave(index: f32) -> f32 {
    index / LAST_WAVE
}

fn peak(signal: &[f32]) -> f32 {
    signal.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn rms(signal: &[f32]) -> f32 {
    math::sqrt(signal.iter().map(|x| x * x).sum::<f32>() / math::from_usize(signal.len()))
}

fn mean(signal: &[f32]) -> f32 {
    signal.iter().sum::<f32>() / math::from_usize(signal.len())
}

fn amplitude(signal: &[f32], hz: f32) -> f32 {
    let mut phasor = Phasor::default();
    let length = math::from_usize(signal.len());
    let (mut re, mut im) = (0.0, 0.0);
    for (index, x) in signal.iter().enumerate() {
        let window = 1.0 - math::cos(math::TAU * math::from_usize(index) / length);
        let angle = math::TAU * phasor.tick(hz / FS);
        re += window * x * math::cos(angle);
        im += window * x * math::sin(angle);
    }
    2.0 * math::sqrt(re * re + im * im) / length
}

fn brightness(signal: &[f32]) -> f32 {
    let slope: Vec<f32> = signal.windows(2).map(|w| w[1] - w[0]).collect();
    rms(&slope) / rms(signal)
}

fn harmonic_share(signal: &[f32], hz: f32) -> f32 {
    let mut harmonic_power = 0.0;
    let mut harmonic = hz;
    while harmonic < FS / 2.0 {
        let a = amplitude(signal, harmonic);
        harmonic_power += a * a / 2.0;
        harmonic += hz;
    }
    let total = rms(signal);
    harmonic_power / (total * total)
}

fn difference(a: &[f32], b: &[f32]) -> f32 {
    let apart: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    rms(&apart)
}

#[test]
fn descriptor_follows_the_rules() {
    assert_eq!(Wavetable::DESCRIPTOR.check(), Ok(()));
}

#[test]
fn every_parameter_has_its_own_help_key() {
    let keys: std::collections::BTreeSet<_> =
        Wavetable::DESCRIPTOR.params.iter().map(|p| p.help).collect();
    assert_eq!(keys.len(), Wavetable::DESCRIPTOR.params.len());
}

#[test]
fn is_silent_before_its_first_note() {
    let mut player = Player::new(&[]);
    let (left, right) = player.render(64);
    assert!(left.iter().chain(&right).all(|x| x.to_bits() == 0));
    assert_eq!(player.status, Status::Silent);
}

#[test]
fn a_note_sounds_at_its_pitch_in_every_bank() {
    for bank in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0] {
        for pitch in [33.0, 45.5, 69.0, 96.0] {
            let left = played(&[(BANK, bank)], pitch, 48_000);
            let hz = note_to_hz(pitch);
            let share = harmonic_share(&left, hz);
            assert!(share > 0.98, "{share} harmonic in bank {bank} at note {pitch}");
        }
    }
}

#[test]
fn the_default_wave_is_led_by_the_note_itself() {
    for pitch in [36.0, 60.0, 84.0] {
        let left = played(&[], pitch, 24_000);
        let hz = note_to_hz(pitch);
        let fundamental = amplitude(&left, hz);
        for harmonic in 2..12_u8 {
            assert!(
                amplitude(&left, hz * f32::from(harmonic)) < fundamental,
                "harmonic {harmonic}"
            );
        }
    }
}

#[test]
fn the_first_bank_brightens_along_its_rows() {
    let levels = [0.0, 2.0, 4.0, 6.0, 7.0]
        .map(|index| brightness(&played(&[(BANK, 0.0), (POSITION, wave(index))], 48.0, 24_000)));
    assert!(levels.windows(2).all(|w| w[1] > w[0]), "{levels:?}");
}

#[test]
fn bank_and_row_change_the_wave() {
    let reference = played(&[(BANK, 0.0), (ROW, 0.0)], 48.0, 9_600);
    for changes in [[(BANK, 2.0 / 3.0), (ROW, 0.0)], [(BANK, 0.0), (ROW, wave(4.0))]] {
        let other = played(&changes, 48.0, 9_600);
        assert!(difference(&reference, &other) > 0.2 * rms(&reference), "{changes:?}");
    }
}

#[test]
fn steps_snap_a_position_between_two_waves_to_the_nearer_one() {
    let between = played(&[(POSITION, wave(2.3)), (STEPS, 1.0)], 48.0, 9_600);
    let on_the_wave = played(&[(POSITION, wave(2.0)), (STEPS, 1.0)], 48.0, 9_600);
    let blended = played(&[(POSITION, wave(2.3)), (STEPS, 0.0)], 48.0, 9_600);
    assert!(difference(&between, &on_the_wave) < 1.0e-3 * rms(&between));
    assert!(difference(&between, &blended) > 0.05 * rms(&between));
}

#[test]
fn the_output_carries_no_offset() {
    for bank in [0.0, 0.5, 1.0] {
        let left = played(&[(BANK, bank), (POSITION, 0.8), (LOFI, 1.0)], 40.0, 48_000);
        assert!(
            mean(&left[4_800..]).abs() < 0.01 * rms(&left),
            "bank {bank}: {} of {}",
            mean(&left[4_800..]),
            rms(&left)
        );
    }
}

#[test]
fn high_notes_of_the_default_wave_keep_folded_overtones_well_below_the_note() {
    for pitch in [84.0, 96.0] {
        let left = played(&[], pitch, 48_000);
        let folded = 1.0 - harmonic_share(&left, note_to_hz(pitch));
        let below = -10.0 * math::log10(folded.max(1.0e-9));
        assert!(below > 20.0, "folded overtones only {below} dB below at note {pitch}");
    }
}

#[test]
fn lofi_crushes_the_wave_into_few_levels() {
    let clean = played(&[(LOFI, 0.0)], 48.0, 9_600);
    let crushed = played(&[(LOFI, 1.0)], 48.0, 9_600);
    let mut levels = crushed.clone();
    levels.sort_by(f32::total_cmp);
    levels.dedup();
    assert!(levels.len() <= 25, "{} levels", levels.len());
    assert!(difference(&clean, &crushed) > 0.05 * rms(&clean));
}

#[test]
fn width_separates_the_channels_and_none_keeps_them_identical() {
    let mut narrow = Player::new(&[(WIDTH, 0.0), (LOFI, 0.5)]);
    narrow.note(48.0, false);
    let (left, right) = narrow.render(9_600);
    assert_eq!(left, right);

    let mut wide = Player::new(&[(WIDTH, 1.0)]);
    wide.note(48.0, false);
    let (left, right) = wide.render(384_000);
    assert!(difference(&left, &right) > 0.3 * rms(&left));
    assert!((rms(&left) / rms(&right) - 1.0).abs() < 0.1, "the sides stay balanced");
}

#[test]
fn a_wide_note_summed_to_mono_holds_its_level() {
    let mut wide = Player::new(&[(WIDTH, 1.0)]);
    wide.note(57.0, false);
    let (left, right) = wide.render(4 * 48_000);
    let mono: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l + r).collect();
    let levels: Vec<f32> = mono.chunks(4_800).map(rms).collect();
    let (low, high) = levels
        .iter()
        .fold((f32::MAX, 0.0_f32), |(low, high), level| (low.min(*level), high.max(*level)));
    assert!(20.0 * math::log10(high / low) < 1.5, "{levels:?}");
}

#[test]
fn turning_width_up_while_a_note_sounds_does_not_click() {
    let mut player = Player::new(&[(WIDTH, 0.0)]);
    player.note(48.0, false);
    let mut right = player.render(1_008).1;
    right.extend(player.turn(WIDTH, 1.0, 1_008).1);
    let step = right.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let usual = right[..1_000].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 1.5 * usual, "{step} against {usual}");
}

#[test]
fn a_default_note_peaks_at_the_common_loudness() {
    for pitch in [36.0, 48.0, 60.0] {
        let left = played(&[], pitch, 48_000);
        let db = 20.0 * math::log10(peak(&left) * Wavetable::DESCRIPTOR.gain);
        assert!((-14.0..=-12.0).contains(&db), "{db} dBFS at note {pitch}");
    }
}

#[test]
fn legato_moves_the_pitch_without_restarting() {
    let mut player = Player::new(&[(BANK, 0.0), (POSITION, 0.0)]);
    player.note(48.0, false);
    let mut out = player.render(1_000).0;
    player.note(52.0, true);
    out.extend(player.render(1_000).0);
    let usual = out[..1_000].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 1.5 * usual, "{step} against {usual}");
    assert!(harmonic_share(&player.render(24_000).0, note_to_hz(52.0)) > 0.98);
}

#[test]
fn a_fresh_note_restarts_the_cycle() {
    let mut player = Player::new(&[(WIDTH, 0.5), (POSITION, 0.45)]);
    player.note(45.0, false);
    let first = player.render(500);
    player.note(45.0, false);
    assert_eq!(player.render(500), first);
}

#[test]
fn a_one_second_sweep_through_a_bank_has_no_clicks() {
    let largest_step =
        |signal: &[f32]| signal.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    for bank in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0] {
        let mut player = Player::new(&[(BANK, bank), (POSITION, 0.0)]);
        player.note(40.0, false);
        player.render(480);
        let mut swept = Vec::new();
        for block in 0..3_000_u16 {
            player.params[POSITION] = f32::from(block) / 3_000.0;
            swept.extend(player.render(SUB_BLOCK).0);
        }
        let still = (0..=10_u8)
            .map(|step| {
                largest_step(
                    &played(&[(BANK, bank), (POSITION, f32::from(step) / 10.0)], 40.0, 4_800)
                        [480..],
                )
            })
            .fold(0.0, f32::max);
        let step = largest_step(&swept);
        assert!(step < 1.5 * still, "bank {bank}: {step} while sweeping, {still} standing");
    }
}

#[test]
fn random_and_extreme_settings_stay_finite_and_bounded() {
    let mut noise = Noise::new(5);
    for round in 0..300_u16 {
        let mut player = Player::new(&[]);
        for value in &mut player.params {
            *value = match round % 3 {
                0 => noise.unit(),
                1 => f32::from(u8::from(noise.unit() > 0.5)),
                _ => 1.0,
            };
        }
        player.note(noise.unit() * 127.0, round % 5 == 0);
        for side in <[Vec<f32>; 2]>::from(player.render(480)) {
            assert!(side.iter().all(|x| x.is_finite() && x.abs() < 4.0));
        }
    }
}

#[test]
fn more_frames_than_a_sub_block_sound_like_several_sub_blocks() {
    let changes = [(WIDTH, 0.6), (LOFI, 0.3), (POSITION, 0.55)];
    let mut sub_blocks = Player::new(&changes);
    sub_blocks.note(50.0, false);
    let expected = sub_blocks.render(1_600);
    let mut player = Player::new(&changes);
    player.note(50.0, false);
    let (mut l, mut r) = (vec![0.0; 1_600], vec![0.0; 1_600]);
    let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
    let params = ParamBlock { start: &player.params, end: &player.params };
    let mut out = Stereo { l: &mut l, r: &mut r };
    Wavetable::render(&mut player.voice, &player.shared, &ctx, &params, &mut out);
    assert_eq!((l, r), expected);
}

#[test]
fn a_voice_is_small_and_the_tables_are_shared() {
    assert!(core::mem::size_of::<<Wavetable as Source>::Voice>() <= 192);
    assert!(core::mem::size_of::<<Wavetable as Source>::Shared>() <= 16);
}

fn played_in(changes: &[(usize, f32)], pitch: f32, frames: usize, block: usize) -> Vec<f32> {
    let mut player = Player::new(changes);
    player.note(pitch, false);
    let mut left = vec![0.0; frames];
    let mut right = vec![0.0; frames];
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        let ctx = Block { frames: l.len(), tempo_cbpm: 12_000, tick: 0, playing: false };
        let params = ParamBlock { start: &player.params, end: &player.params };
        Wavetable::render(&mut player.voice, &player.shared, &ctx, &params, &mut Stereo { l, r });
    }
    left
}

fn error_db(clean: &[f32], changed: &[f32]) -> f32 {
    let error: Vec<f32> = clean.iter().zip(changed).map(|(a, b)| b - a).collect();
    20.0 * math::log10(rms(&error).max(1.0e-12) / rms(clean))
}

#[test]
fn lofi_acts_along_its_whole_travel() {
    for (bank, position) in [(0.0, 0.3), (1.0 / 3.0, 0.5), (2.0 / 3.0, 0.8)] {
        for pitch in [36.0, 57.0] {
            let at =
                |lofi| played(&[(BANK, bank), (POSITION, position), (LOFI, lofi)], pitch, 24_000);
            let clean = at(0.0);
            let grit: Vec<f32> =
                (1..=10).map(|step| error_db(&clean, &at(math::from_usize(step) / 10.0))).collect();
            assert!(grit[0] > -42.0 && grit[9] > -24.0, "{bank} {position} {pitch}: {grit:?}");
            let growing = grit.windows(2).all(|pair| pair[1] > pair[0] + 0.5);
            assert!(growing, "{bank} {position} {pitch}: {grit:?}");
        }
    }
}

#[test]
fn steps_act_along_their_whole_travel_while_the_position_moves() {
    for bank in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0] {
        let swept = |steps: f32| {
            let mut player = Player::new(&[(BANK, bank), (STEPS, steps), (POSITION, 0.0)]);
            player.note(48.0, false);
            let mut out = Vec::new();
            for block in 0..3_000_u16 {
                player.params[POSITION] = f32::from(block) / 3_000.0;
                out.extend(player.render(SUB_BLOCK).0);
            }
            out
        };
        let smooth = swept(0.0);
        let change: Vec<f32> =
            [0.1, 0.25, 0.5, 1.0].map(|steps| error_db(&smooth, &swept(steps))).to_vec();
        assert!(change[0] > -36.0 && change[3] > -16.0, "bank {bank}: {change:?}");
        let growing = change.windows(2).all(|pair| pair[1] > pair[0] + 3.0);
        assert!(growing, "bank {bank}: {change:?}");
    }
}

#[test]
fn at_half_way_lofi_is_the_five_bit_output_of_the_source() {
    for (bank, pitch) in [(0.0, 40.0), (1.0 / 3.0, 52.0), (1.0, 64.0)] {
        let clean = played(&[(BANK, bank), (LOFI, 0.0)], pitch, 9_600);
        let crushed = played(&[(BANK, bank), (LOFI, 0.5)], pitch, 9_600);
        #[expect(clippy::cast_possible_truncation, reason = "the source truncates to an integer")]
        let five_bits = |x: &f32| f32::from(i16::try_from((x * 32.0) as i32).unwrap_or(0)) / 32.0;
        let differing = clean
            .iter()
            .zip(&crushed)
            .filter(|(x, y)| five_bits(x).to_bits() != y.to_bits())
            .count();
        assert_eq!(differing, 0, "bank {bank} note {pitch}");
    }
}

#[test]
fn the_oscillator_sounds_as_the_crate_s_own_wavetable_engine() {
    use mi_plaits_dsp::engine::wavetable_engine::WavetableEngine;
    use mi_plaits_dsp::engine::{Engine, EngineParameters, TriggerState};
    const UPSTREAM_BLOCK: usize = 12;
    const UPSTREAM_LAST: f32 = 6.9999;
    let settled = 48_000..96_000;
    let cases = [
        (0, 0.0, 0.3, 0.0, 48.0),
        (1, 0.0, 0.7, 0.4, 36.0),
        (2, 0.0, 0.5, 0.9, 60.0),
        (3, 0.0, 0.2, 0.6, 52.0),
        (2, 1.0, 0.45, 0.25, 45.0),
        (3, 1.0, 0.9, 0.1, 57.0),
    ];
    for (bank, steps, position, row, pitch) in cases {
        let bank_value = math::from_usize(bank) / 3.0;
        let ours = played_in(
            &[(BANK, bank_value), (POSITION, position), (ROW, row), (STEPS, steps)],
            pitch,
            settled.end,
            UPSTREAM_BLOCK,
        );
        let z = if steps > 0.0 {
            7.0 - math::from_usize(bank) + 1.0e-3
        } else {
            math::from_usize(bank)
        };
        let parameters = EngineParameters {
            trigger: TriggerState::Unpatched,
            note: pitch,
            timbre: position,
            morph: row,
            harmonics: z / UPSTREAM_LAST,
            accent: 1.0,
            a0_normalized: 55.0 / FS,
        };
        let mut engine = WavetableEngine::new();
        engine.init(FS);
        let mut theirs = vec![0.0; settled.end];
        let mut aux = vec![0.0; UPSTREAM_BLOCK];
        let mut enveloped = false;
        for block in theirs.chunks_mut(UPSTREAM_BLOCK) {
            engine.render(&parameters, block, &mut aux, &mut enveloped);
        }
        let hz = note_to_hz(pitch);
        let (ours, theirs) = (&ours[settled.clone()], &theirs[settled.clone()]);
        let level = 20.0 * math::log10(rms(ours) / rms(theirs));
        assert!(level.abs() < 0.05, "bank {bank} steps {steps}: {level} dB");
        let loudest = amplitude(theirs, hz).max(1.0e-9);
        for harmonic in 1..=16 {
            let at = hz * math::from_usize(harmonic);
            let (a, b) = (amplitude(ours, at), amplitude(theirs, at));
            if b > 1.0e-3 * loudest {
                let apart = 20.0 * math::log10(a / b);
                assert!(
                    apart.abs() < 0.1,
                    "bank {bank} steps {steps} harmonic {harmonic}: {apart} dB"
                );
            }
        }
    }
}

struct Stored(std::collections::BTreeMap<u16, f32>);

impl lp_module::StoredValues for Stored {
    fn get(&self, id: lp_module::ParamId) -> Option<f32> {
        self.0.get(&id.0).copied()
    }

    fn set(&mut self, id: lp_module::ParamId, value: f32) {
        self.0.insert(id.0, value);
    }

    fn remove(&mut self, id: lp_module::ParamId) {
        self.0.remove(&id.0);
    }
}

fn first_version_lofi(clean: &[f32], share: f32) -> Vec<f32> {
    #[expect(clippy::cast_possible_truncation, reason = "the source truncates to an integer")]
    let five_bits = |x: f32| f32::from(i16::try_from((x * 32.0) as i32).unwrap_or(0)) / 32.0;
    clean.iter().map(|x| math::lerp(*x, five_bits(*x), share)).collect()
}

#[test]
fn a_first_version_lofi_opens_as_grainy_as_it_was() {
    let clean = played(&[(LOFI, 0.0)], 45.0, 24_000);
    for share in [0.6, 0.8, 1.0] {
        let mut stored = Stored([(4, share), (1, 0.3)].into_iter().collect());
        assert_eq!(Wavetable::DESCRIPTOR.migrate(1, &mut stored), Ok(()));
        assert_eq!(stored.0.get(&1), Some(&0.3));
        let now = played(&[(LOFI, stored.0[&4])], 45.0, 24_000);
        let (was, is) =
            (error_db(&clean, &first_version_lofi(&clean, share)), error_db(&clean, &now));
        assert!((was - is).abs() < 1.5, "{share}: {was} dB became {is} dB");
    }
    let mut faint = Stored([(4, 0.2)].into_iter().collect());
    assert_eq!(Wavetable::DESCRIPTOR.migrate(1, &mut faint), Ok(()));
    assert_eq!(faint.0.get(&4), Some(&0.0), "a grain under the new range's finest is left off");
    let mut untouched = Stored(std::collections::BTreeMap::new());
    assert_eq!(Wavetable::DESCRIPTOR.migrate(1, &mut untouched), Ok(()));
    assert!(untouched.0.is_empty());
}
