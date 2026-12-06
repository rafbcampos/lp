# Provenance of `lp.drum`

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Analog bass drum (`src/drums/analog_bass_drum.rs`, `AnalogBassDrum`), called as is for the Analog kick | https://github.com/sourcebox/mi-plaits-dsp-rs | d615458aab7239eee544811de8d76ae7ac6b07db | MIT (the crate's `LICENSE.txt`, "Copyright (c) 2022 Oliver Rockstedt", and its metadata); each file's header reads "Based on MIT-licensed code (c) 2016 by Emilie Gillet" | Emilie Gillet (C++), Oliver Rockstedt (Rust) |
| Modal voice (`src/physical_modelling/modal_voice.rs`, `ModalVoice`) and `Limiter`, called as is for Percussion | same | same | same | same |
| Overdrive (`src/fx/overdrive.rs`, `Overdrive`), called as is for Drive | same | same | same | same |
| Synthetic bass drum (`src/drums/synthetic_bass_drum.rs`): the body of `SyntheticBassDrum::render` and of `SyntheticBassDrumAttackNoise::render`, reproduced in `src/synth_kick.rs`; `SyntheticBassDrumClick` called as is | same | same | same | same |
| Analog snare drum (`src/drums/analog_snare_drum.rs`): the body of `AnalogSnareDrum::render`, reproduced in `src/analog_snare.rs` | same | same | same | same |
| Synthetic snare drum (`src/drums/synthetic_snare_drum.rs`): the body of `SyntheticSnareDrum::render`, reproduced in `src/synth_snare.rs` | same | same | same | same |
| Hi-hat (`src/drums/hihat.rs`): the body of `Hihat::render` in the setting the hi-hat engine gives its first hat (square metallic noise, swing VCA, resonant band-pass, one-stage envelope), reproduced in `src/hat.rs`; `SquareNoise` called as is | same | same | same | same |
| The building blocks used by all of the above: `Svf`, `OnePole`, `one_pole`, `soft_clip`, `sine`, `ParameterInterpolator`, `semitones_to_ratio` | same | same | same | same |
| How the drum engines turn their knobs into these models' inputs (`src/engine/bass_drum_engine.rs`, `snare_drum_engine.rs`, `hihat_engine.rs`, `modal_engine.rs`) and the output stage of `voice.rs` | same | same | same | same |
| The C++ originals (`plaits/dsp/drums/analog_bass_drum.h`, `synthetic_bass_drum.h`, `analog_snare_drum.h`, `synthetic_snare_drum.h`, `hi_hat.h`, `plaits/dsp/physical_modelling/modal_voice.cc`, `plaits/dsp/engine/modal_engine.cc`), read to check the crate and the block-size audit below | https://github.com/pichenettes/eurorack | f4cfa7697095a28d292bff758beb51deb49b5a86 | MIT (header of every file) | Emilie Gillet |

The crate is a pinned dependency; no file was copied. The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen, beside the crate's own notice.

## Why four bodies are reproduced rather than called

The synthetic kick, both snares and the hi-hat draw their noise from the crate's process-wide random generator, shared by every voice and every instance, and by every test running at once. Called as is, one hit would change the noise of every other and no render would repeat. Each body is reproduced line for line with our names, drawing from a copy of the same generator (`src/random.rs`: the same multiplier, increment and conversion to a float) that each hit seeds from its note's seed. Paths the hits never take (the hardware's free-running "sustain" mode, the hi-hat's other noise and VCA kinds) are left out. `src/reference.rs` runs each reproduced body beside the crate's own code, with the crate's generator set to the same state, over every sub-block length from 1 to 16, three pitches and six settings, and asserts that the two render the same to the bit.

## What is the same as upstream

- Analog kick: the crate's model untouched, with the bass drum engine's mapping: Snap is the engine's harmonics knob, so attack FM is `min(4h, 1)`, self FM `clamp(4h − 1, 0, 1)`, and the overdrive after it runs at `0.5 + 0.5 × max(2h − 1, 0) × max(1 − 16 f0, 0)`.
- Synth kick: the model's loop and constants; dirtiness `0.4 − 0.25 × decay²`, FM envelope amount `min(2h, 1)` and decay `max(2h − 1, 0)`, as the bass drum engine passes them when triggered.
- Analog and synth snare: the models' loops and constants; Snap is the engine's harmonics (snappy), Tone its timbre.
- Hi-hat: the first hat of the hi-hat engine (the second, ring-modulated one is not used); Grit is the engine's harmonics (noisiness), Tone its timbre.
- Percussion: the modal voice struck (the engine's triggered path), followed by the voice's limiter at pre-gain 1, as the voice's output stage does for this engine. Tone is the engine's harmonics (structure), Snap its timbre (brightness), Decay its morph.
- The models that take an accent are struck at 0.8 for a plain step and 1 for an accented one: the value the hardware uses when nothing is patched to its level input.

## What was changed, and why

- **Sample rate.** Our core runs at exactly 48 kHz. The models compute their time constants from the rate they are given, so nothing needed rescaling; the few written as bare per-sample factors (the analog snare's noise envelope, the hi-hat's envelope) were tuned at the hardware's rate of about 47.9 kHz, which is 0.3% away.
- **Block size.** The engine renders sub-blocks of 1 to 16 frames; upstream renders 12. Audited:
  - The synth kick's pitch moves through a `ParameterInterpolator` that is not advanced during its 1.3 ms FM pulse, so after the pulse the pitch rises from zero to the note over one block: 0.25 ms upstream, up to 0.33 ms here. Kept: it is the source's behaviour and well under a cycle.
  - The C++ synth snare holds its drum envelope once it falls below 0.03 when the block length is odd (`!(size & 1)`). Upstream's block is always 12, so the envelope always decays there; the Rust crate's translation always decays too, and so does ours. With our odd sub-blocks the C++ test would have frozen the tail.
  - The modal engine smooths its harmonics knob once per block (`one_pole` at 0.01); that is left out, since the engine smooths every continuous parameter itself (section 3.2).
  - Everything else is per sample, or per block without interpolation, which at 16 frames or fewer changes nothing audible.
- **Ranges.** Decay is narrowed per model so every position is usable and every hit ends: analog kick 0.25–0.78 of the source's decay, analog snare 0.2–0.72, synth kick 0–0.85, synth snare 0.1–0.8, closed hat 0.05–0.5, open hat 0.45–0.88, percussion damping 0.1–0.5. Percussion's structure stops at 0.999, because the crate's stiffness table reads one entry past its end at exactly 1.
- **Pitch.** At the reference note (C2) the kicks sit at 50 Hz, the snares at 185 Hz, the hat at 207 Hz (its metallic noise at the nominal 414 Hz), percussion at 200 Hz; Tune moves them ±36 semitones and every model follows the note.
- **Grit.** One knob plays the rough part of every model, so it never sits dead (7.4). At zero every model renders as upstream; `src/reference.rs` runs the two reproduced snares at zero Grit.
  - Synth kick: raises the dirtiness from the engine's value towards 1.
  - Hats and clap: the hat's noisiness; the clap's share of raw white noise (our own clap).
  - Analog kick: adds up to 3 to the model's self FM, beyond the 0 to 1 that Snap gives it through the engine's mapping, so the body's own swing pushes its pitch further up (at the defaults the first 25 ms rise from about 70 to 84 Hz) and its tone brightens by about a quarter.
  - Analog and synth snare: the wires' level becomes `snappy + grit × (1 − snappy)`, so Grit adds wires without taking the drum away as Snap does, and the wires' envelope falls up to 12 semitones slower, twice as long at the top.
  - Percussion: adds the modal voice's exciter output (the struck mallet through its low-pass, the voice's aux output) at up to 3 times its level before the limiter, so the stick is heard.
- **Our own, around the models:** Pitch drop (a fall of up to 24 semitones over 35 ms, applied to the model's pitch once per sub-block); Drive through the crate's overdrive for every model (upstream only the analog kick has one); the hats' Snap, an accent of 6 ms over a floor of 0.3; a 24-frame rise at the start of every hit, so a retrigger never clicks; a level per model, so every model hits at the same loudness at its defaults; the end of a hit once it has been inaudible for 50 ms.
- **Not used:** the hardware's free-running sustain mode, its low-pass gate and decay envelope, the trigger and level handling of its voice, and its second (aux) outputs, except the modal voice's, which Grit mixes in.

## Clap: our own

The clap is not built on a proven source, because none that section 2 allows was found. What was looked at:

- `mi-plaits-dsp` and Plaits (above): bass drums, snares, hi-hat, the modal and string voices; no clap.
- Mutable Instruments Peaks (`peaks/drums/`, same repository and commit as above, MIT): bass drum, snare, hi-hat and the sine FM drum; no clap. The FM drum was also weighed for Percussion and set aside for the modal voice, which is already in the pinned crate and needs no copied tables.
- Electrosmith DaisySP (`Source/Drums`): the same five Plaits models; no clap.
- The Teensy Audio Library (PJRC): a simple pitched drum and noise generators; no clap.
- The Synthesis ToolKit (Perry Cook, Gary Scavone; MIT-style licence): shakers, modal bars and a sample-playing drummer; no clap.
- `nick-thompson/drumsynth` `clap.js` (MIT, commit 095b3abb4d22daaaf7bc46633d3c4f666157aa1e): four ADSR envelopes with attacks of 5 to 35 ms over one band-pass at Q 1.214. A short sketch rather than a proven design, and softer than the sharp bursts of the clap it describes; not used.
- Sonic Pi's `sc808_clap` (commit 2c72eaf9eac5fc0dca1919d65d606da907832618): states that it is based on Yoshinosuke Horiuchi's SC-808, whose licence is not stated anywhere we could find; excluded.

`src/clap.rs` follows the published description of the classic analog clap circuit: white noise through a band-pass near 1.1 kHz, struck by four short envelopes 10.5 ms apart, then a longer decaying tail for the room.
