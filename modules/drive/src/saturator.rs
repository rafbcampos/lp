use lp_dsp::math;

use crate::console::{self, Console};
use crate::numbers::narrow;
use crate::params::Character;
use crate::rate::Twice;
use crate::tape::{self, Tape};
use crate::tube::{self, Tube};
use lp_dsp::math::wide;

pub(crate) const SAMPLE_RATE: f64 = 48_000.0;
const TWICE_RATE: f64 = 2.0 * SAMPLE_RATE;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Coefficients {
    Tape(tape::Coefficients, f32),
    Tube(tube::Coefficients, f32),
    Console(console::Coefficients, f32),
}

impl Coefficients {
    pub(crate) fn new(character: Character, drive: f32) -> Self {
        match character {
            Character::Tape => Self::Tape(
                tape::Coefficients::new(&tape_controls(drive), SAMPLE_RATE),
                tape_makeup(drive),
            ),
            Character::Tube => Self::Tube(
                tube::Coefficients::new(&tube_controls(drive), TWICE_RATE),
                tube_makeup(drive),
            ),
            Character::Console => Self::Console(
                console::Coefficients::new(&console_controls(drive), TWICE_RATE),
                console_makeup(drive),
            ),
        }
    }
}

pub(crate) const TAPE_INPUT: (f64, f64) = (0.353_553_390_593_273_8, 0.85);
const TAPE_OUTPUT_AT_UNITY: f64 = 0.5;
pub(crate) const TUBE_INPUT: (f64, f64) = (0.5, 1.0);
pub(crate) const CONSOLE_TRIM_DB: (f64, f64) = (-6.0, 15.0);

pub(crate) fn drive_for_tape_input_db(db: f32) -> f32 {
    let input = 0.5 * wide::pow(10.0, f64::from(db) / 40.0);
    narrow((input - TAPE_INPUT.0) / (TAPE_INPUT.1 - TAPE_INPUT.0)).clamp(0.0, 1.0)
}

pub(crate) fn tape_controls(drive: f32) -> tape::Controls {
    let input = TAPE_INPUT.0 + (TAPE_INPUT.1 - TAPE_INPUT.0) * f64::from(drive);
    let input_gain = wide::pow(input * 2.0, 2.0);
    tape::Controls { input, output: TAPE_OUTPUT_AT_UNITY / input_gain, ..tape::Controls::DEFAULT }
}

pub(crate) fn tube_controls(drive: f32) -> tube::Controls {
    let drive = f64::from(drive);
    tube::Controls { input: TUBE_INPUT.0 + (TUBE_INPUT.1 - TUBE_INPUT.0) * drive, tube: drive }
}

pub(crate) fn console_controls(drive: f32) -> console::Controls {
    let db = CONSOLE_TRIM_DB.0 + (CONSOLE_TRIM_DB.1 - CONSOLE_TRIM_DB.0) * f64::from(drive);
    console::Controls { in_trim: 0.1 * wide::pow(10.0, db / 40.0), out_pad: 1.0 }
}

fn tape_makeup(_drive: f32) -> f32 {
    1.0
}

fn tube_makeup(drive: f32) -> f32 {
    narrow(1.0 / tube::small_signal_gain(&tube_controls(drive)))
}

fn console_makeup(drive: f32) -> f32 {
    narrow(1.0 / console::small_signal_gain(&console_controls(drive)))
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Saturator {
    tape: Tape,
    tube: Tube,
    tube_rate: Twice,
    console: Console,
    console_rate: Twice,
}

impl Saturator {
    pub(crate) fn clear(&mut self, character: Character) {
        match character {
            Character::Tape => self.tape.clear(),
            Character::Tube => {
                self.tube.clear();
                self.tube_rate.clear();
            }
            Character::Console => {
                self.console.clear();
                self.console_rate.clear();
            }
        }
    }

    pub(crate) fn frame(&mut self, k: &Coefficients, left: f32, right: f32) -> (f32, f32) {
        let (left, right, makeup) = match k {
            Coefficients::Tape(k, makeup) => {
                let (l, r) = self.tape.frame(k, f64::from(left), f64::from(right));
                (narrow(l), narrow(r), *makeup)
            }
            Coefficients::Tube(k, makeup) => {
                let tube = &mut self.tube;
                let (l, r) = self.tube_rate.frame(left, right, |l, r| tube.frame(k, l, r));
                (l, r, *makeup)
            }
            Coefficients::Console(k, makeup) => {
                let console = &mut self.console;
                let (l, r) = self.console_rate.frame(left, right, |l, r| console.frame(k, l, r));
                (l, r, *makeup)
            }
        };
        (math::flush(left * makeup), math::flush(right * makeup))
    }
}
