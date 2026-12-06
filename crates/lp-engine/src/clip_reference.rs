// A literal transcription of ClipOnly2::processReplacing by Chris Johnson, Copyright (c) 2018 Chris Johnson (airwindows), MIT licence; see crates/lp-engine/PROVENANCE.md.

extern crate std;

#[expect(clippy::cast_possible_truncation, reason = "the C assignment of a double to a float")]
fn float(x: f64) -> f32 {
    x as f32
}

#[expect(clippy::cast_possible_truncation, reason = "the C (int) floor of a small positive value")]
fn floor_int(x: f64) -> usize {
    usize::try_from(x.floor() as i64).unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Frame {
    pub(crate) processed: f32,
    pub(crate) out: f32,
}

#[derive(Debug, Default)]
struct Side {
    last_sample: f64,
    intermediate: [f64; 16],
    was_pos_clip: bool,
    was_neg_clip: bool,
}

impl Side {
    #[expect(clippy::manual_clamp, reason = "the two C if statements, transcribed as written")]
    fn run(&mut self, input: f32, spacing: usize) -> Frame {
        let mut input_sample = input;
        if input_sample > 4.0 {
            input_sample = 4.0;
        }
        if input_sample < -4.0 {
            input_sample = -4.0;
        }
        if self.was_pos_clip {
            if f64::from(input_sample) < self.last_sample {
                self.last_sample = 0.705_820_8 + (f64::from(input_sample) * 0.260_914_8);
            } else {
                self.last_sample = 0.249_171_7 + (self.last_sample * 0.739_085_1);
            }
        }
        self.was_pos_clip = false;
        if f64::from(input_sample) > 0.954_992_585_9 {
            self.was_pos_clip = true;
            input_sample = float(0.705_820_8 + (self.last_sample * 0.260_914_8));
        }
        if self.was_neg_clip {
            if f64::from(input_sample) > self.last_sample {
                self.last_sample = -0.705_820_8 + (f64::from(input_sample) * 0.260_914_8);
            } else {
                self.last_sample = -0.249_171_7 + (self.last_sample * 0.739_085_1);
            }
        }
        self.was_neg_clip = false;
        if f64::from(input_sample) < -0.954_992_585_9 {
            self.was_neg_clip = true;
            input_sample = float(-0.705_820_8 + (self.last_sample * 0.260_914_8));
        }
        let processed = input_sample;
        self.intermediate[spacing] = f64::from(input_sample);
        input_sample = float(self.last_sample);
        for x in (1..=spacing).rev() {
            self.intermediate[x - 1] = self.intermediate[x];
        }
        self.last_sample = self.intermediate[0];
        Frame { processed, out: input_sample }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Reference {
    left: Side,
    right: Side,
}

impl Reference {
    pub(crate) fn process_replacing(
        &mut self,
        sample_rate: f64,
        in1: &[f32],
        in2: &[f32],
        out1: &mut [Frame],
        out2: &mut [Frame],
    ) {
        let mut overallscale = 1.0;
        overallscale /= 44_100.0;
        overallscale *= sample_rate;
        let spacing = floor_int(overallscale).clamp(1, 16);
        for (((in1, in2), out1), out2) in in1.iter().zip(in2).zip(out1).zip(out2) {
            *out1 = self.left.run(*in1, spacing);
            *out2 = self.right.run(*in2, spacing);
        }
    }
}
