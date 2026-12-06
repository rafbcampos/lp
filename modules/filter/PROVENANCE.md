# Provenance of lp.filter

The effect is the shell's two filters (design doc 7.2 and 7.4), both in `lp-dsp`:

| What | Source | Licence |
|---|---|---|
| Low-pass, high-pass, band-pass and notch, 12 or 24 dB per octave | The state-variable filter of `lp-dsp::svf`, the one the instrument shell uses, written in-house in the topology-preserving (trapezoidal) form | ours |
| Ladder low-pass with drive | The zero-delay-feedback transistor ladder of `lp-dsp::ladder`, implemented from Vadim Zavalishin, "The Art of VA Filter Design", rev. 2.1, chapters "Ladder filter" and "Nonlinearities"; see `modules/va/PROVENANCE.md` for what was chosen | published algorithm |
| Drive before the state-variable types | `lp-dsp::shape::Saturator`: up to 24 dB into the rational tanh approximation of `soft_clip`, with half as many decibels taken back after it | ours |

Both run the ladder at twice the sample rate (`lp-dsp::ladder::OversampledLadder`) so heavy drive does not fold overtones back at high notes. What differs from the shell: the effect is stereo, each side with its own filters; changing the type crossfades over 15 sub-blocks; and the ladder's resonance stops at 0.9 of the shell's, just short of self-oscillation, so the effect falls silent when its input stops instead of whistling on in an insert slot.
