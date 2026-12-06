# Provenance of `lp.string`

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Karplus-Strong string with dispersion and curved bridge (`src/physical_modelling/string.rs`, `String`), modal resonator and its batched band-pass filters (`resonator.rs`, `Resonator`, `ResonatorSvf`), `Svf`, `Limiter`, `semitones_to_ratio`, called through the crate | https://github.com/sourcebox/mi-plaits-dsp-rs | d615458aab7239eee544811de8d76ae7ac6b07db | MIT (the crate's `LICENSE` file, "Copyright (c) 2022 Oliver Rockstedt", and its metadata) | Oliver Rockstedt |
| The wiring of the two voices (`string_voice.rs`, `modal_voice.rs`) and engines (`engine/string_engine.rs`, `engine/modal_engine.rs`) and the output stage of `voice.rs`, reproduced in `src/voice.rs` | same | same | MIT; each file's header reads "Based on MIT-licensed code (c) 2016 by Emilie Gillet" | Emilie Gillet (original C++), Oliver Rockstedt (Rust) |

The building blocks are called from the pinned crate; no file was copied. `src/voice.rs` reproduces the bodies of `StringVoice::render` and `ModalVoice::render` with our names, because both voices draw their noise from the crate's process-wide random generator (see below). The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen, beside the crate's own notice.

## What is the same as upstream

- String: the excitation is one period of white noise through a low-pass whose cutoff is `4 f0 × 2^((b(2−b) − 0.5) × 72 / 12)` at Q 0.5, with `b` the brightness squared as the string engine passes it; the bowed (upstream: untriggered) excitation is dust at density `(b²)²`, scaled by `8 − 6 × density` and the accent, through its own low-pass at Q 1; the structure-to-nonlinearity mapping (curved bridge below 0.24, dispersion above 0.26) and the string itself, untouched.
- Bar or bell: the strike is a single impulse of `(0.12 + 0.08 accent)(1 − damping/2) × 2^(2·cutoff²) / cutoff` through a low-pass at `2 f0 × 2^(... × 60 / 12)`, Q 1.5; the bowed excitation is dust scaled by `4 − 3 × density` through a low-pass at `4 f0 × 2^(... × 36 / 12)`, Q 0.7; the 24-mode resonator, untouched.
- The accent raises brightness and damping by a quarter of what is left to 1, as upstream; the accent comes from velocity through Plaits' level compression `1.3 v / (0.3 + v)`.
- Both engines are registered upstream with an output gain of −1, which sends them through `Limiter` with a pre-gain of 1 (and its 0.8 output scaling); each voice here has its own limiter.

## What was changed, and why

- **One string per voice.** The upstream string engine owns three strings and plays them round-robin so that tails overlap; here the engine's voice allocator does that, and each voice holds one string (or one resonator).
- **Seeded noise.** Upstream's noise burst and dust come from the crate's global `random` generator, shared by every voice and instance. Ours come from `lp_dsp::noise::Noise`, seeded by the note's seed, so a note renders the same every time and voices do not disturb each other. The formulas are unchanged. The string's own dispersion noise still uses the crate's generator, but its amount is zero below a nonlinearity of 0.75, and Material stops at 0.81 of the structure (nonlinearity 0.743), so it never reaches the output.
- **Pluck and bow together.** Upstream either plucks (trigger patched) or rubs with dust (trigger unpatched). Here every note is plucked or struck, and Bow adds the dust excitation, with its own filter, at `0.4 × bow` of upstream's level while the note is held. 0.4 brings a full bow to about the level of a pluck; at upstream's level it was about 10 dB louder. Note-off stops the bow.
- **Ranges.** Material on the string covers the structure from 0.26 (a plain string) to 0.81 (see above); the curved-bridge half of upstream's knob is not offered. Material on the bar covers 0 to 0.999 of the structure: the crate's `interpolate` reads one entry past the stiffness table at exactly 1.0 and panics, so the top is held below it. Decay covers damping 0 to 0.72: above about 0.8 the string and bar ring for minutes, and from 0.95 upstream crossfades to infinite sustain, which would never end a note.
- **Strike position.** The modal voice initialises its resonator at position 0.015; Position moves that from 0.015 to 0.5 at each strike. It has no counterpart on the string.
- **Levels.** After the limiter the string is multiplied by 1.5 and the bar by 0.65, which brings the two models within 4 dB of each other by RMS while keeping the bar's strike under three times the string's peak (the bar's 24 modes start in phase, so its first milliseconds peak about 18 dB over its RMS). The module gain is 0.8.
- **Parameters per sub-block.** Upstream reads its parameters once per 12-frame block; we read the engine's smoothed value once per sub-block of 1 to 16 frames. The modal engine's own smoothing of the structure is dropped; the engine smooths every parameter.
- **End of a note.** A voice reports `Silent`, and clears itself, once its output has stayed under 2e-5 for 50 ms while it is not being bowed.
- **Not used.** The trigger delay, the low-pass gate and the internal envelopes of the upstream voice; the instrument shell does that work, and this source declares `SELF_ENVELOPED`.

## Note-off

`SELF_ENVELOPED`, not `ONE_SHOT`: note-off reaches the module and stops the bow, and lets the modulation envelopes release. An unbowed string or bar keeps ringing with its Decay after note-off, as upstream does whatever the gate, because a struck string is not damped by letting go of a key; Decay sets how long notes last.
