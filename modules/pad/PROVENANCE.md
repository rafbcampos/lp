# Provenance of `lp.pad`

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Divide-down string synth oscillator (`src/oscillator/string_synth_oscillator.rs`, `StringSynthOscillator`), Chamberlin filter (`NaiveSvf`), `semitones_to_ratio`, the effect context and delay lines the ensemble is written with (`FxContext`, `FxEngine`, `DelayLine`, `sine_raw`), called through the crate | https://github.com/sourcebox/mi-plaits-dsp-rs | d615458aab7239eee544811de8d76ae7ac6b07db | MIT (the crate's `LICENSE` file, "Copyright (c) 2022 Oliver Rockstedt", and its metadata) | Oliver Rockstedt |
| The engine's wiring (`src/engine2/string_machine_engine.rs`), reproduced in `src/voice.rs`, and its registration table and `compute_registration`, ported in `src/registration.rs` | same | same | MIT; header "Based on MIT-licensed code (c) 2021 by Emilie Gillet" | Emilie Gillet (original C++), Oliver Rockstedt (Rust) |
| The ensemble (`src/fx/ensemble.rs`), ported in `src/ensemble.rs` | same | same | MIT; header "Based on MIT-licensed code (c) 2014 by Emilie Gillet" | Emilie Gillet, Oliver Rockstedt |

The ported files keep the upstream credit in their header. The ensemble is copied rather than called because its modulation must follow the instrument's time: the pad advances it in `update` on every sub-block, also while the post stage is idle, whereas the crate's `Ensemble` keeps its phases private and advances them only while it processes, so using it would shift the modulation of every note after a silence (and move the pad's golden). Everything else is the crate's code: `the_ensemble_is_the_crates_ensemble_bit_for_bit_while_it_runs_without_a_pause` runs the crate's `fx::ensemble::Ensemble` beside the copy on a second of stereo noise with Ensemble and Motion moving every sub-block and asserts the outputs are identical. The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen, beside the crate's own notice.

## What is the same as upstream

- The oscillator, its gain of 0.25 per note, the fade of notes above `f0 = 1/8` (`clamp(4 − 32 f0, 0, 1)`) and the 0.998 detune of every note.
- The eleven registrations (saw, saw + saw, full saw, …, square) and their interpolation.
- The low-pass at `2.2 f0 × 2^(semitones/12)`, Q 1, `Dirty` approximation (it stops at 0.158 of the sample rate, about 7.6 kHz); the second output's filter at 1.5 times the cutoff; the mixdown of 0.66 own side and 0.33 other side.
- The ensemble: two 511-sample lines, three taps each at 192 samples plus a slow (0.75 Hz) and a fast (6.57 Hz) sine three-phase modulation of up to 160 and 16 samples times the depth, taps at 0.33, dry at `1 − amount/2`. Upstream runs at 48 kHz too, so no rate changed.

## What was changed, and why

- **One note per voice.** Upstream plays a chord of four notes from one pitch (Harmonics chooses the chord). Here each voice plays the note it is given; chords come from the player. Upstream sends notes 1 and 3 of its chord to the left output and 2 and 4 to the right; here a note goes to the left when its MIDI number is even and to the right when it is odd, so neighbouring notes of a chord lean to opposite sides as upstream's do.
- **Filter per note.** Upstream filters each output once, tracking the chord's root; here each voice filters its own note, tracking its own pitch.
- **Timbre split in two.** Upstream's Timbre closes the filter from its middle down and raises the ensemble away from its middle, with depth rising with it. Here Brightness is the filter part (semitones 0 to 60, upstream's Timbre 0 to 0.5), Ensemble is the amount (0 to 1) and Motion the depth (0.35 to 1, upstream's range).
- **The engine's smoothing** of morph and timbre (one-pole, 0.1 per block) is dropped; the engine smooths every parameter. The oscillator's own interpolation of its gains within a sub-block is kept.
- **One ensemble for the instrument, after the voices.** As upstream, one ensemble runs on everything the instrument plays: the voices render dry, the engine sums them and runs the source's post stage (`Source::post`) on the sum, which holds the ensemble's delay lines and modulation in the instrument's shared state (test `one_ensemble_runs_on_the_sum_of_the_voices`, bit for bit). The post stage reports a tail while its delay lines still hold sound and `Silent` once they are empty, so the echo of a note's last moment rings on after the voice has ended. The ensemble reads Ensemble and Motion as the newest voice has them, with its step's locks and modulation. The shell's filter and amplitude envelope are per voice, so they come before the ensemble: a note's attack reaches the delayed copies a few milliseconds late, and its release leaves up to about 8 ms of ensemble after the envelope has closed. Moving the delay lines out of the voice took the pad's voice from 4208 to 56 bytes and every engine voice from 14 024 to 9 872 bytes; the ensemble's 4 KB now sit on the heap once per pad instrument. Eight voices at the defaults take 1.25% of real time natively, against 1.85% with one ensemble per voice.
- **Shell.** The source is not self-enveloped: the instrument's amplitude envelope shapes each note, as the low-pass gate does upstream.
