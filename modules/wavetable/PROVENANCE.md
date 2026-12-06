# Provenance of lp.wavetable

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Wavetable reading (`src/engine/wavetable_engine.rs`), `Differentiator` and `interpolate_wave_hermite` (`src/oscillator/wavetable_oscillator.rs`), the integrated tables `WAV_INTEGRATED_WAVES` (`src/resources/waves.rs`), `SimpleParameterInterpolator`, `one_pole`, `note_to_frequency`, used through the crate | https://github.com/sourcebox/mi-plaits-dsp-rs | d615458aab7239eee544811de8d76ae7ac6b07db | MIT (LICENSE file and crate metadata) | Oliver Rockstedt |
| The C++ original (`plaits/dsp/engine/wavetable_engine.cc`, `plaits/resources.cc`), read to confirm the crate is faithful | https://github.com/pichenettes/eurorack | f4cfa7697095a28d292bff758beb51deb49b5a86 | MIT (header of every file; the README licenses the STM32 projects as MIT) | Emilie Gillet |

The upstream documentation says the third bank holds waves taken from the Shruthi-1 and Ambika, "sampled from classic wavetable or ROM playback synths". They ship in `resources.cc` under the MIT header.

The tables are a `static` in the crate (25 344 samples of 16 bits, about 50 KB), shared by every voice of every instrument; a voice holds only its phase, differentiator and smoothing state (under 192 bytes). `src/voice.rs` reproduces the body of `WavetableEngine::render` with our names and carries the upstream credit in its header.

## What is the same as upstream

The four banks of 8 × 8 waves, the shuffled fourth bank (index × 101 mod 192), Hermite reading of the integrated tables, the differentiator with its one-pole at `min(128 × f0, 1)` and the gain `(0.95 − f0) / (f0 × 131 072)` that turn them back into band-limited waves, the trilinear blend between waves, rows and banks, the step-sharpening formula (`clamp((fraction − 0.5) × 16, ±0.5) + 0.5`), the per-sample smoothing of the place in the table with the coefficient `clamp(2 × f0 × (4 − 3 × quantisation), 0.01, 0.1)`, and the 5-bit output (`trunc(x × 32) / 32`).

## What was changed, and why

- **Sample rate and tuning.** Exactly 48 kHz, so A0 is 55 / 48 000 (the hardware uses 47 872.34 Hz).
- **Block size.** Upstream smooths the knobs once per 12-frame block with coefficients 0.2 and 0.05. Our sub-blocks are 1 to 16 frames, so each coefficient is rescaled to the block's length, `1 − (1 − c)^(frames / 12)`, keeping the same time constants.
- **Bank and Steps as separate controls.** Upstream's harmonics knob runs through the four banks smoothly, then back through them in reverse with the steps sharpened, quantisation rising from 0 to 1 between the two halves. Here Bank covers the smooth half (0 to 3) and Steps applies upstream's own quantisation amount, 0 to 1, to any bank. Steps at 0 is upstream's first half, at 1 its second half.
- **Lo-fi.** Upstream sends a 5-bit copy of the signal to its second output (`trunc(x × 32) / 32`). Version 1 crossfaded from the clean output to that copy, which left the knob nearly dead: 5 bits of the oscillator's full scale is already a fine grain (the error is about 30 dB under the wave), and at half way only half of it was heard (measured: about −50 dB at 0.1, −36 dB at 0.5). Lo-fi now sets the resolution itself, with upstream's truncation on the oscillator's own full scale: off at 0, then from 6.5 bits just above 0 down to 3.5 bits at 1, so the grain grows with every tenth of the knob from about −38 dB to about −22 dB (test `lofi_acts_along_its_whole_travel`), and half way it is upstream's 5-bit output to the sample (test `at_half_way_lofi_is_the_five_bit_output_of_the_source`). It stops at 3.5 bits because truncation toward zero leaves an offset on lopsided waves, which at 3 bits passed 1% of the level (test `the_output_carries_no_offset`). The two presets that use it were re-voiced: Crunch Keys 0.4 → 0.35, Lofi Step Lead stays at 0.7, both now clearly heard.
- **Width.** New: a second read of the same place in the table, 10 cents sharp and a quarter cycle apart, with its own differentiator, added to the left and taken from the right (mid/side) and scaled to keep the power. The mono sum is the upstream output.
- **Note start.** A new note starts at phase zero with the place in the table already at its target, and primes the differentiator with the first table value, so the first sample has no spike (upstream's oscillator never restarts, so it never meets this).
- Envelopes, the low-pass gate and the output limiter are not used: the instrument shell does that work.

## Checked against the crate's own engine

`src/voice.rs` reproduces the body of the crate's `WavetableEngine::render` rather than calling it (the engine allocates nothing but assumes its own block and has no note start or width). The test `the_oscillator_sounds_as_the_crate_s_own_wavetable_engine` plays both, the engine with the matching harmonics, timbre and morph, in its 12-frame blocks, on six places in the tables (every bank, smooth and stepped) and four notes, and after a second, once both have settled from their different starts, finds the levels within 0.05 dB and every harmonic down to 60 dB under the loudest within 0.1 dB.

## Known limit

The differentiated tables keep interpolation noise down, but the tables hold up to 64 harmonics and nothing removes those above the Nyquist frequency at high notes. Measured on the presets at C6 and C7, folded overtones sit 32 to 40 dB under the note on the brightest settings (more than 50 dB under at the usual note range).

## Migration from version 1

Only Lo-fi changed meaning. Version 1's crossfade by a share `s` towards the 5-bit copy left an error `s` times as loud as that copy's, which a resolution of `5 − log₂ s` bits matches; Lo-fi is set to that resolution, so a stored sound opens about as grainy as it was (within 1.5 dB at shares of 0.6 to 1). A share under about 0.35, whose grain sat over 40 dB under the wave, is finer than the new range reaches and opens with Lo-fi off (test `a_first_version_lofi_opens_as_grainy_as_it_was`). Every other value keeps its meaning.
