use lp_dsp::math;
use lp_module::MAX_SUB_BLOCK;
use mi_plaits_dsp::physical_modelling::modal_voice::ModalVoice;
use mi_plaits_dsp::utils::limiter::Limiter;

use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 200.0;
pub(crate) const LEVEL: f32 = 1.23;
const STIFFEST: f32 = 0.999;
const LEAST_DAMPING: f32 = 0.1;
const MOST_DAMPING: f32 = 0.5;
const LIMITER_PRE_GAIN: f32 = 1.0;
const STRIKE_HEARD_AT_FULL_GRIT: f32 = 3.0;

#[derive(Debug, Clone, Default)]
pub(crate) struct Percussion {
    body: ModalVoice,
    limiter: Limiter,
}

impl Percussion {
    pub(crate) fn started() -> Self {
        let mut percussion = Self::default();
        percussion.body.init();
        percussion.limiter.init();
        percussion
    }

    pub(crate) fn render(&mut self, hit: &Hit, f0: f32, out: &mut [f32]) {
        let settings = hit.settings;
        let frames = out.len();
        let mut excitation = [0.0; MAX_SUB_BLOCK];
        let mut filtered = [0.0; MAX_SUB_BLOCK];
        let mut struck = [0.0; MAX_SUB_BLOCK];
        let (Some(excitation), Some(filtered), Some(struck)) =
            (excitation.get_mut(..frames), filtered.get_mut(..frames), struck.get_mut(..frames))
        else {
            return;
        };
        out.fill(0.0);
        self.body.render(
            false,
            hit.begins,
            hit.accent,
            f0,
            settings.tone * STIFFEST,
            settings.snap,
            math::lerp(LEAST_DAMPING, MOST_DAMPING, settings.decay),
            excitation,
            filtered,
            out,
            struck,
        );
        let strike = settings.grit * STRIKE_HEARD_AT_FULL_GRIT;
        for (out, struck) in out.iter_mut().zip(struck.iter()) {
            *out += strike * struck;
        }
        self.limiter.process(LIMITER_PRE_GAIN, out);
    }
}
