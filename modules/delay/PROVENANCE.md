# Provenance of `lp.delay`

## Sources

| | |
|---|---|
| Work | TapeDelay2, a tape echo plugin by Chris Johnson (airwindows); the regeneration of PitchDelay, its sibling by the same author ("TapeDelay2 but with pitch shift instead of flutter") |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21) |
| Files | `plugins/LinuxVST/src/TapeDelay2/TapeDelay2Proc.cpp` (the DSP, `processReplacing`), `TapeDelay2.h`, `TapeDelay2.cpp` (state, parameters, defaults); `plugins/LinuxVST/src/PitchDelay/PitchDelayProc.cpp` (two regeneration lines only) |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` file ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of each ported file ("Airwindows uses the MIT license"). The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's description | `Airwindopedia.txt` in the same repository (entries for TapeDelay, TapeDelay2 and PitchDelay). |

Version 1 of `lp.delay` had an in-house delay line, filters and saturation. Version 2 keeps its outer structure (tempo sync, ping-pong, the Status logic) and replaces the inside with the tape below.

## What was ported, unchanged

`src/tape.rs` is the per-sample loop of `TapeDelay2::processReplacing`, in `f64` as upstream:

- the tape loop: a fixed loop of cells, a head that moves `speed` cells per sample and fills every cell it passes with a straight line from the last sample to the new one, and reads the cell it stops on, so the echo comes one lap later and a change of speed bends the pitch like a real tape;
- the flutter: `speed = base + base × E⁵ × (0.09 × freq + 0.025) × (sin(sweep) + 1)`, where `sweep` advances by `0.05 × input²` each sample, so the tape wavers faster when the playing is louder;
- the regeneration band-pass before the tape and the output band-pass after it (the same centre, resonance times the golden ratio), with upstream's biquad formulas, `freq = C³ × 0.4 + 0.0001` and `reso = D² + 0.01`;
- every initial value.

`overallscale` is evaluated at our fixed 48 kHz: `cycleEnd` is 1, so the tape runs every sample and upstream's interpolation and averaging between undersampled outputs are not used, exactly as upstream at 48 kHz.

`src/reference.rs` (tests only) is a literal transcription of the upstream loop with PitchDelay's regeneration lines in place of TapeDelay2's. The test `the_tape_follows_the_upstream_loop_sample_for_sample` runs both on the same noise for five parameter sets with a fixed time (upstream's 88200-cell tape, our port in sub-blocks of 1 to 16 frames, the transcription one frame per call so that PitchDelay's once-per-buffer feedback gain is evaluated every sample, as ours is) and finds them equal within 2e-5 of the peak.

## What was changed, and why

- **The regeneration restraint comes from PitchDelay.** TapeDelay2 feeds the tape head back linearly (`input + tape × B²`): there is no saturation or darkening other than the band-pass, and at Regen 1 the loop is lossless at the band-pass centre and grows without bound under a held sound. PitchDelay, the same author's sibling of TapeDelay2 with identical tape and filters, restrains it: the fed-back sample goes through `sin()` and the feedback gain is `B × (3 − 2|regen|)`, so loud repeats are rounded off and softened while quiet ones decay at the small-signal gain `3B`. The regenerated part can never exceed `1.125 × B`. We use those two lines, evaluated every sample (PitchDelay evaluates the gain once per host buffer, which would make the sound depend on our sub-block length).
- **Tempo sync.** Upstream sets the speed from its Time knob (`A⁴ × 25 + 1` cells per sample on an 88200-cell loop). Ours wins: the speed is the loop length divided by the note length at the song's tempo, so an echo lands exactly one note length later. The loop is 176400 cells, twice upstream's, so the longest note length (a half note at 40 BPM, 3 s) still runs at more than one cell per sample. The flutter depth is relative to the base speed, so the longer loop does not change it.
- **The tape starts half a cell in.** With the speed an exact fraction of the loop, the head lands exactly on cell boundaries and rounding could read the neighbouring cell, one sample early. Starting half a cell in keeps whole-sample note lengths exact.
- **Time glide.** When the tempo or the note length changes, the speed glides to its new value over 0.1 s instead of jumping, like a tape motor, so the echoes bend in pitch instead of stepping.
- **Ping-pong** (ours, from version 1): the input goes to the left as the mid of both sides and the right gets none, and each side's fed-back sample is taken from the other side, by the amount of the Ping-pong knob.
- **Dry/Wet removed.** The engine does wet/dry and bypass; the port is always fully wet.
- **Output dither and the input denormal guard dropped**, as in the other ports: the engine flushes denormals, and the guard's noise would keep the tape from ever falling silent. TapeDelay2's `fpd` is used only by those two, so it is gone.
- **Parameters once per sub-block** from the engine's smoothed end value; the ping-pong amount ramps across the sub-block.
- **Buffers allocated in `build`**; `process` never allocates. Reads use checked indexing, and the fill loop is bounded by the loop length.
- **Parameter ranges and curves** (our names; upstream name in brackets):
  - Time [Time]: eleven note lengths from 1/32 to 1/2 with dotted and triplet values, as version 1.
  - Repeats [Regen]: the small-signal loop gain `3B`, from 0 to 0.98. At 1 the loop is lossless at the band-pass centre and the tail never ends; a song export must end (DESIGN 5.4), so the top of the knob piles the echoes up into a roar held in check by the restraint, and they always die away.
  - Tone [Freq and Reso together]: from worn tape (`C` 0.25, a centre near 300 Hz, `D` 0.6) to new tape (`C` 0.6, a centre near 4.1 kHz, `D` 0.15). Worn tape is darker and narrower, and every repeat loses more. Upstream's Freq reaches centres from 5 Hz to 19 kHz; the range is narrowed to centres inside the range of most instruments.
  - Wobble [Flutter]: `E = wobble^0.3`, so the depth `E⁵` grows as `wobble^1.5` and the first half of the knob gives a usable shimmer instead of nothing.

## Tail and silence

The effect reports `Active` while it is fed, then `Tail(n)` with an estimate from the loop gain (repeats until an echo at the loudest possible level falls below 1e-5, plus three) times one lap of the tape at the slowest current speed, and `Silent` once its output has stayed below 1e-5 for a whole lap plus 20 ms for the band-passes to ring down, at which point it clears itself.

## Migration from version 1

Version 1 stored Time (0), Repeats (1), Ping-pong (2), Tone (3), Low cut (4), Warmth (5) and Wobble (6). Time, Ping-pong, Tone and Wobble keep their meaning and positions; Repeats is converted so the loop gain stays the same (version 1 reached 0.95, version 2 reaches 0.98). Low cut and Warmth have no equivalent (the tape's band-pass and restraint take their place) and are dropped.
