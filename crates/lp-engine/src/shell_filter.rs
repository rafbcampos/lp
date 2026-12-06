use lp_dsp::ladder::OversampledLadder;
use lp_dsp::shape::Saturator;
use lp_dsp::svf::{Svf, SvfOut};

use crate::frames::Pair;
use crate::instrument::{SAMPLE_RATE, ShellSettings};
use crate::params::FILTER_LADDER;

const LOWEST_HZ: f32 = 20.0;
const HIGHEST_HZ: f32 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tuning {
    hz: f32,
    resonance: f32,
    drive: f32,
}

impl Tuning {
    const UNSET: Self = Self { hz: 0.0, resonance: 0.0, drive: 0.0 };

    fn same_as(&self, other: &Self) -> bool {
        lp_dsp::math::identical(
            &[self.hz, self.resonance, self.drive],
            &[other.hz, other.resonance, other.drive],
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShellFilter {
    left: Svf,
    right: Svf,
    svf_tuning: Tuning,
    ladder_left: OversampledLadder,
    ladder_right: OversampledLadder,
    ladder_tuning: Tuning,
    sides_in_step: bool,
}

impl ShellFilter {
    pub(crate) fn new() -> Self {
        Self {
            left: Svf::default(),
            right: Svf::default(),
            svf_tuning: Tuning::UNSET,
            ladder_left: OversampledLadder::default(),
            ladder_right: OversampledLadder::default(),
            ladder_tuning: Tuning::UNSET,
            sides_in_step: true,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.ladder_left.reset();
        self.ladder_right.reset();
        self.sides_in_step = true;
    }

    pub(crate) fn process(&mut self, shell: &ShellSettings, pitch: f32, io: &mut Pair) {
        let key = shell.key_track * (pitch - 60.0) / 12.0;
        let hz = if key == 0.0 { shell.cutoff } else { shell.cutoff * lp_dsp::math::exp2(key) };
        let tuning = Tuning {
            hz: hz.clamp(LOWEST_HZ, HIGHEST_HZ),
            resonance: shell.resonance,
            drive: shell.drive,
        };
        if shell.filter_mode == FILTER_LADDER {
            self.ladder(tuning, io);
        } else {
            self.state_variable(shell.filter_mode, tuning, io);
        }
    }

    fn state_variable(&mut self, mode: u16, tuning: Tuning, io: &mut Pair) {
        if !self.svf_tuning.same_as(&Tuning { drive: 0.0, ..tuning }) {
            self.svf_tuning = Tuning { drive: 0.0, ..tuning };
            self.left.set(tuning.hz, tuning.resonance, SAMPLE_RATE);
            self.right.copy_coefficients(&self.left);
        }
        let saturator = Saturator::new(tuning.drive);
        let pick = |bands: SvfOut| match mode {
            0 => bands.low,
            1 => bands.high,
            _ => bands.band,
        };
        for (left, right) in io.left.iter_mut().zip(io.right.iter_mut()) {
            *left = pick(self.left.process(saturator.process(*left)));
            *right = pick(self.right.process(saturator.process(*right)));
        }
    }

    fn ladder(&mut self, tuning: Tuning, io: &mut Pair) {
        if !self.ladder_tuning.same_as(&tuning) {
            self.ladder_tuning = tuning;
            self.ladder_left.set(tuning.hz, tuning.resonance, tuning.drive, SAMPLE_RATE);
            self.ladder_right.copy_coefficients(&self.ladder_left);
        }
        let mono = io.left.iter().zip(&io.right).all(|(l, r)| l.to_bits() == r.to_bits());
        if mono && self.sides_in_step {
            self.ladder_left.process_block(&mut io.left);
            io.right = io.left;
            self.ladder_right = self.ladder_left;
        } else {
            self.ladder_left.process_block(&mut io.left);
            self.ladder_right.process_block(&mut io.right);
            self.sides_in_step = self.ladder_left == self.ladder_right;
        }
    }
}

#[cfg(test)]
mod tests {
    use lp_dsp::noise::Noise;

    use super::*;
    use crate::instrument::ShellValues;
    use crate::params::{CUTOFF, DRIVE, FILTER_MODE, KEY_TRACK, RESONANCE, SHELL};

    fn settings(changes: &[(lp_module::ParamId, f32)]) -> ShellSettings {
        let mut values: ShellValues = core::array::from_fn(|index| {
            SHELL.params.get(index).map_or(0.0, |param| param.default)
        });
        for (id, value) in changes {
            values[usize::from(id.0)] = *value;
        }
        ShellSettings::new(&values)
    }

    fn noise_block(noise: &mut Noise) -> Pair {
        let mut pair = Pair::SILENT;
        pair.left.fill_with(|| noise.bipolar());
        pair.right.fill_with(|| noise.bipolar());
        pair
    }

    #[test]
    fn without_drive_the_state_variable_types_filter_exactly_as_before() {
        for (position, mode) in [(0.0, 0_usize), (1.0 / 3.0, 1), (2.0 / 3.0, 2)] {
            let shell = settings(&[(FILTER_MODE, position), (CUTOFF, 0.5), (RESONANCE, 0.6)]);
            let mut filter = ShellFilter::new();
            let (mut left, mut right) = (Svf::default(), Svf::default());
            left.set(shell.cutoff, shell.resonance, SAMPLE_RATE);
            right.copy_coefficients(&left);
            let mut noise = Noise::new(2);
            for _ in 0..200 {
                let mut io = noise_block(&mut noise);
                let mut expected = io;
                filter.process(&shell, 60.0, &mut io);
                let sides = [(&mut expected.left, &mut left), (&mut expected.right, &mut right)];
                for (side, svf) in sides {
                    for x in side.iter_mut() {
                        let bands = svf.process(*x);
                        *x = [bands.low, bands.high, bands.band][mode];
                    }
                }
                assert_eq!(io.left.map(f32::to_bits), expected.left.map(f32::to_bits));
                assert_eq!(io.right.map(f32::to_bits), expected.right.map(f32::to_bits));
            }
        }
    }

    #[test]
    fn the_fourth_type_is_the_ladder_with_its_drive_and_key_tracking() {
        let shell = settings(&[
            (FILTER_MODE, 1.0),
            (CUTOFF, 0.4),
            (RESONANCE, 0.5),
            (DRIVE, 0.3),
            (KEY_TRACK, 1.0),
        ]);
        let mut filter = ShellFilter::new();
        let mut ladder = OversampledLadder::default();
        ladder.set(shell.cutoff * 2.0, shell.resonance, shell.drive, SAMPLE_RATE);
        let mut noise = Noise::new(5);
        for _ in 0..100 {
            let mut io = noise_block(&mut noise);
            io.right = io.left;
            let mut expected = io.left;
            filter.process(&shell, 72.0, &mut io);
            ladder.process_block(&mut expected);
            assert_eq!(io.left, expected);
            assert_eq!(io.right, expected);
        }
    }

    #[test]
    fn a_stereo_ladder_keeps_its_sides_apart_after_they_differ() {
        let shell = settings(&[(FILTER_MODE, 1.0), (CUTOFF, 0.4), (RESONANCE, 0.7)]);
        let mut filter = ShellFilter::new();
        let mut noise = Noise::new(8);
        let mut stereo = noise_block(&mut noise);
        filter.process(&shell, 60.0, &mut stereo);
        let mut mono = Pair::SILENT;
        filter.process(&shell, 60.0, &mut mono);
        assert_ne!(mono.left, mono.right, "each side still rings with its own past");
    }
}
