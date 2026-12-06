use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::fx::ensemble::Ensemble as StringEnsemble;

const FULL_AMOUNT: f32 = 1.0;
const DRY_AT_FULL_AMOUNT: f32 = 0.5;

#[derive(Debug, Clone)]
pub(crate) struct Ensemble {
    inner: StringEnsemble,
}

impl Default for Ensemble {
    fn default() -> Self {
        let mut inner = StringEnsemble::new();
        inner.init();
        inner.set_amount(FULL_AMOUNT);
        Self { inner }
    }
}

impl Ensemble {
    pub(crate) fn clear(&mut self) {
        self.inner.reset();
        self.inner.init();
    }

    pub(crate) fn wet(&mut self, depth: f32, left: &mut [f32], right: &mut [f32]) {
        let mut dry_l = [0.0; MAX_SUB_BLOCK];
        let mut dry_r = [0.0; MAX_SUB_BLOCK];
        dry_l.iter_mut().zip(left.iter()).for_each(|(dry, x)| *dry = *x);
        dry_r.iter_mut().zip(right.iter()).for_each(|(dry, x)| *dry = *x);
        self.inner.set_depth(depth);
        self.inner.process(left, right);
        for (out, dry) in
            left.iter_mut().zip(dry_l.iter()).chain(right.iter_mut().zip(dry_r.iter()))
        {
            *out -= dry * DRY_AT_FULL_AMOUNT;
        }
    }
}
