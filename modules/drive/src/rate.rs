use lp_dsp::oversample::Halfband;

use crate::numbers::narrow;

const SECTIONS: usize = 8;
const PASS_HZ_PER_RATE: f32 = 20_000.0 / 48_000.0;

#[derive(Debug, Clone, Copy)]
struct Side {
    up: Halfband<SECTIONS>,
    down: Halfband<SECTIONS>,
}

impl Default for Side {
    fn default() -> Self {
        let transition = 0.5 - PASS_HZ_PER_RATE;
        Self { up: Halfband::new(transition), down: Halfband::new(transition) }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Twice {
    left: Side,
    right: Side,
}

impl Twice {
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn frame(
        &mut self,
        left: f32,
        right: f32,
        mut port: impl FnMut(f64, f64) -> (f64, f64),
    ) -> (f32, f32) {
        let [first_l, second_l] = self.left.up.up(left);
        let [first_r, second_r] = self.right.up.up(right);
        let first = port(f64::from(first_l), f64::from(first_r));
        let second = port(f64::from(second_l), f64::from(second_r));
        (
            self.left.down.down([narrow(first.0), narrow(second.0)]),
            self.right.down.down([narrow(first.1), narrow(second.1)]),
        )
    }
}
