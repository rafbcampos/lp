use lp_dsp::math;
use lp_dsp::noise::Noise;
use lp_dsp::svf::Svf;

use crate::decay::{Decay, factor};
use crate::voice::Hit;

pub(crate) const BASE_HZ: f32 = 1100.0;
const LOWEST_HZ: f32 = 150.0;
const HIGHEST_HZ: f32 = 9000.0;
const HANDS: u8 = 4;
const HAND_SPACING_SECONDS: f32 = 0.0105;
const SOFTEST_HAND_SECONDS: f32 = 0.012;
const SHARPEST_HAND_SECONDS: f32 = 0.0025;
const SHORTEST_ROOM_SECONDS: f32 = 0.02;
const LONGEST_ROOM_SECONDS: f32 = 0.3;
pub(crate) const LEVEL: f32 = 1.295;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Clap {
    filter: Svf,
    envelope: Decay,
    hands_left: u8,
    frames_to_next_hand: f32,
}

impl Clap {
    pub(crate) fn render(&mut self, hit: &Hit, noise: &mut Noise, out: &mut [f32]) {
        let settings = hit.settings;
        if hit.begins {
            self.hands_left = HANDS;
            self.frames_to_next_hand = 0.0;
        }
        let hz = (BASE_HZ * hit.ratio).clamp(LOWEST_HZ, HIGHEST_HZ);
        self.filter.set(hz, math::lerp(0.55, 0.15, settings.tone), hit.sample_rate);
        let hand_seconds =
            math::exponential(settings.snap, SOFTEST_HAND_SECONDS, SHARPEST_HAND_SECONDS);
        let room_seconds =
            math::exponential(settings.decay, SHORTEST_ROOM_SECONDS, LONGEST_ROOM_SECONDS);
        let hand_fall = factor(hand_seconds, hit.sample_rate);
        let room_fall = factor(room_seconds, hit.sample_rate);
        let room_level = math::lerp(1.0, 0.45, settings.snap);
        for x in out {
            self.advance_hands(hit.sample_rate);
            let envelope = if self.hands_left > 0 {
                self.envelope.advance(hand_fall)
            } else {
                self.envelope.advance(room_fall) * room_level
            };
            let white = noise.bipolar();
            let filtered = self.filter.process(white);
            let clap = 2.0 * filtered.band + settings.tone * filtered.high;
            *x = math::lerp(clap, white, 0.6 * settings.grit) * envelope;
        }
    }

    fn advance_hands(&mut self, sample_rate: f32) {
        if self.hands_left == 0 {
            return;
        }
        if self.frames_to_next_hand <= 0.0 {
            self.envelope.restart();
            self.hands_left -= 1;
            self.frames_to_next_hand += HAND_SPACING_SECONDS * sample_rate;
        }
        self.frames_to_next_hand -= 1.0;
    }
}
