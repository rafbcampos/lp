# Provenance of lp.fm

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Two-operator FM wiring (`src/engine/fm_engine.rs`), the phase-modulated sine `sine_pm`, the 4× FIR downsampler, `ParameterInterpolator`, `interpolate`, `one_pole`, `note_to_frequency` and the ratio table `LUT_FM_FREQUENCY_QUANTIZER`, used through the crate | https://github.com/sourcebox/mi-plaits-dsp-rs | d615458aab7239eee544811de8d76ae7ac6b07db | MIT (LICENSE file and crate metadata) | Oliver Rockstedt |
| The C++ original the crate ports (`plaits/dsp/engine/fm_engine.cc`, `plaits/resources.cc`), read to confirm the crate is faithful | https://github.com/pichenettes/eurorack | f4cfa7697095a28d292bff758beb51deb49b5a86 | MIT (header of every file; the README licenses the STM32 projects as MIT) | Emilie Gillet |

The building blocks are called from the crate, which is a pinned dependency; no file was copied. `src/voice.rs` reproduces the body of `FmEngine::render` with our names and carries the upstream credit in its header. The test `the_voice_is_the_crates_fm_engine_where_their_controls_meet` runs the crate's own `FmEngine` beside the voice, with the controls mapped (Feedback and Chaos onto the two halves of its morph, Sub onto its aux output, Width and Touch at zero, the output coupling below applied to the crate's output) and the interpolators starting from values the crate reaches exactly, and asserts the two agree bit for bit over half a second for five patches at two notes.

## What is the same as upstream

The four-times oversampled loop, its order of operations, the modulation index `2 × timbre² × taming²`, the two feedback paths (modulator phase modulated by the smoothed carrier, and the modulator's speed nudged by it), the smoothing coefficient 0.05, the sub-oscillator at half the carrier phase modulated by `amount × carrier × 0.25`, per-block linear interpolation of every parameter, and the downsampler.

## What was changed, and why

- **Sample rate and tuning.** Our core runs at exactly 48 kHz, so A0 is 55 / 48 000; the hardware divides by its measured 47 872.34 Hz instead.
- **Block size.** The engine renders sub-blocks of 1 to 16 frames; upstream renders 12. The upstream code has no per-block constants other than the interpolators, which follow the block length, so nothing needed rescaling.
- **Ratio.** Upstream's harmonics knob runs continuously through a table with flat stretches at musically useful ratios. Our Ratio is stepped and lands exactly in the middle of each of the 23 flat stretches, so every position is one of those ratios.
- **Feedback.** Upstream's morph knob is bipolar: one side feeds the modulator's phase, the other its speed. They are two parameters here, Feedback and Chaos, using the same formulas; both may be turned at once.
- **High-note taming starts lower.** Upstream reduces the index above modulator note 72 (in its oversampled scale). With the full index that left folded overtones only 12 dB under the note at C7. The taming now starts at 62, ten semitones lower, which keeps them more than 40 dB under at every note at full Amount.
- **Output coupling.** Ratios such as 1 and 0.5 put a sideband at 0 Hz. The hardware's outputs are AC-coupled; a one-pole DC blocker (pole 0.9995) does the same here.
- **Sub mix.** Upstream sends the carrier and the sub to two outputs at equal gain; Sub mixes the second into the first.
- **Touch.** New: velocity scales the index, `amount × (1 − touch × (1 − velocity))`.
- **Width.** New: a second carrier, 10 cents sharp and a quarter cycle apart, modulated by the same modulator, is added to the left and taken from the right (mid/side), scaled to keep the power. The mono sum is the upstream carrier.
- **Note start.** A new note starts its phases at zero and its interpolators at their targets, so it does not glide in from the previous voice's settings.
- Envelopes, the low-pass gate, the voice's own trigger and level handling and the output limiter are not used: the instrument shell does that work.
