# Provenance of `lp.space`

## Source

| | |
|---|---|
| Work | Galactic3, a reverb plugin by Chris Johnson (airwindows) |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21) |
| Files | `plugins/LinuxVST/src/Galactic3/Galactic3Proc.cpp` (the DSP, `processReplacing`), `Galactic3.h` (state and buffer sizes), `Galactic3.cpp` (parameters, defaults and initial state) |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` file ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of each ported file ("Airwindows uses the MIT license"). The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's description | `Airwindopedia.txt` in the same repository (entries for Galactic and Galactic3). The plugin pages on airwindows.com refuse automated requests, so they were not read. |

## What was ported, unchanged

`src/wash.rs` is the per-sample loop of `Galactic3::processReplacing`, in `f64` as upstream:

- the 256-sample input line read at two vibrato taps, a quarter turn apart for left and right, whose speed is re-drawn from the `fpd` generator at every turn;
- the one-pole Brightness filter before and after the reverb, at the same coefficient;
- the Bezier undersampling (Derez) with its accumulation, the three-point curve and the 0.125 output factor;
- the three banks of four delays (3407, 1823, 859, 331; 4801, 2909, 1153, 461; 7607, 4217, 2269, 1597, times the size), the 4×4 matrix after each bank, the cross-channel feedback of the last bank and the output sum over eight;
- all coefficient formulas (`regen`, `attenuate`, `lowpass`, `drift`, `derez` snapped to whole subdivisions, `size`), the shared counters and their wrapping, and every initial value, including the first vibrato phase of 3.0 and the first speed of 429496.7295.

`overallscale` is evaluated at our fixed 48 kHz, so the filter coefficient is divided by √(48000/44100) and Derez's top setting runs the reverb at a step every second sample, exactly as upstream at 48 kHz. The delay lengths are not rescaled, as upstream.

`src/reference.rs` (tests only) is a literal transcription of the upstream loop, including the parts we dropped. The test `the_port_follows_the_upstream_loop_sample_for_sample` runs both on the same noise for five parameter sets, with our port in sub-blocks of 1 to 16 frames, and finds them equal to within 2e-5 of the peak (measured: 2 to 15 millionths of the peak).

## What was changed, and why

- **Dry/Wet removed.** The engine does wet/dry and bypass (DESIGN 7.4); the port is always fully wet, as upstream at its default `F = 1`.
- **Output dither dropped.** The 32-bit floating-point dither at the output is removed. The `fpd` generator still advances once per sample, because it also chooses the vibrato speed at each turn, which is part of the sound. It is seeded with a fixed value (`0x2545F491`) instead of `rand()`, so the output is deterministic.
- **Denormal guard dropped.** Upstream replaces an input below 1.18e-23 with `fpd × 1.18e-17` (noise at about −146 dB). The engine flushes denormals, and the noise would keep the tail from ever reaching silence, so silent input stays silent.
- **One sine in `f32`.** The vibrato's sine goes through `lp-dsp::math::sin` (single precision, as every module's maths does); the vibrato phase itself stays in `f64`. This is the main source of the millionths of difference above.
- **Parameters once per sub-block.** Upstream reads its parameters once per host buffer; we compute the coefficients at the start of every sub-block (1 to 16 frames) from the engine's smoothed end value.
- **Buffers sized to the largest size** we allow and allocated in `build`; `process` never allocates. Reads use checked indexing.
- **No output gain.** The wash leaves the port at upstream's level. An earlier gain of 3.5 (+10.9 dB), chosen so white noise came out as loud as it went in, made the wash on real parts 9.4 to 11.2 dB louder than its input when fully wet, a jump on a send bus. At upstream's level, fully wet at the default and at Send Wash, drums, a bass line and chords at the levels tracks have come out within 0.6 dB of their input, and within 0.1 dB on average (test `fully_wet_the_wash_sits_near_the_loudness_of_what_feeds_it`). The presets that mix the wash in part were given more wet, so the wash stands as far above or below the dry sound as before: 0.25 → 0.54, 0.35 → 0.65, 0.4 → 0.7, 0.45 → 0.74, 0.5 → 0.78.
- **Parameter ranges and curves** (our names; upstream name in brackets):
  - Size [Bigness]: 0.1 to 1 of upstream's range; below 0.1 the delays shrink to under a millisecond and the space turns into a small resonant box.
  - Sustain [Replace]: chooses the decay time, from upstream's fastest (Replace at 1, loop gain 0.5) to 60 seconds, on an exponential curve in seconds; the Replace value is then computed from the decay time and the current loop length (size × Derez step). Upstream's Replace at 0 is an infinite, frozen space that never ends; we stop at 60 s so a song export always ends (see below).
  - Drift [Detune]: 0 to 0.7 of upstream's range; above that the pitch swings by more than half a semitone at several hertz and the wash goes seasick.
  - Tone [Brightness]: 0.25 to 1; below 0.25 both filters close below about 470 Hz and the wash fades towards silence.
  - Lo-fi [Derez]: five steps, the reverb running at every 2nd, 3rd, 4th, 5th or 6th sample. Upstream reaches every 2000th; the steps beyond the sixth turn the wash into separate echoes seconds apart.

## Tail and silence

The effect reports `Active` while it is fed, then `Tail(n)` with an estimate of the frames until its output falls below 1e-5 (from the loudest recent peak, the decay time it was set to, with 20 dB and 15% to spare), and `Silent` once its output has stayed below 1e-5 for longer than the longest path through the delays, at which point it clears itself. The longest decay is 60 s; from a loud tail, the export ends about 100 seconds after the song at the most extreme setting (largest size, longest sustain, heaviest Lo-fi; measured 99 s after a burst of noise at half scale) (test `the_longest_tail_ends_within_two_minutes_and_a_half`).
