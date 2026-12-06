# Provenance of `lp.reverb`

## Source

| | |
|---|---|
| Work | Verbity2, a reverb plugin by Chris Johnson (airwindows) |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21) |
| Files | `plugins/LinuxVST/src/Verbity2/Verbity2Proc.cpp` (the DSP, `processReplacing`), `Verbity2.h` (state and buffer sizes), `Verbity2.cpp` (parameters, defaults and initial state) |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` file ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of each ported file ("Airwindows uses the MIT license"). The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's description | `Airwindopedia.txt` in the same repository (entries for Verbity and Verbity2). |

Version 1 of `lp.reverb` was an in-house plate. Version 2 replaces it entirely; see the migration below.

## What was ported, unchanged

`src/room.rs` is the per-sample loop of `Verbity2::processReplacing`, in `f64` as upstream:

- the one-pole high-pass on the input and the one-pole low-pass on the output, at upstream's coefficients for Mulch;
- the five banks of five delays (5003, 4349, 3323, 2141, 677; 4951, 4157, 2791, 1811, 643; 4919, 3929, 2767, 1733, 439; 4799, 3529, 2389, 1171, 349; 4751, 3329, 2347, 787, 281, times the room size), with the 5×5 matrix `3a − 2(b + c + d + e)` after every bank, in upstream's order of summation;
- the feedback from the last bank, three of five lines crossing to the other side, softened by a one-pole whose coefficient is drawn each sample from the `fpd` generator, and restrained by `regen × (1 − |feedback × regen|)`;
- the output sum times 0.0016;
- all coefficient formulas (`size = A² × 0.9 + 0.1`, `regen = (1 − (1 − B)³) × 0.00032`, `lowpass`, `highpass`, `interpolateMax`) and every initial value.

`overallscale` is evaluated at our fixed 48 kHz: the filter coefficients are divided by √(48000/44100) and `cycleEnd` is 1, so the reverb runs every sample and upstream's interpolation between undersampled outputs is not used, exactly as upstream at 48 kHz. The delay lengths are not rescaled, as upstream.

`src/reference.rs` (tests only) is a literal transcription of the upstream loop, including the parts we dropped. The test `the_port_follows_the_upstream_loop_sample_for_sample` runs both on the same noise for five parameter sets, with our port in sub-blocks of 1 to 16 frames, and finds them equal within 2e-5 of the peak.

## What was changed, and why

- **Wetness removed.** The engine does wet/dry and bypass (DESIGN 7.4); the port is always fully wet, as upstream at Wetness 1.
- **Output dither dropped.** The 32-bit floating-point dither is removed. Both `fpd` generators still advance once per sample, because they also randomise the feedback softening, which is part of the sound. They are seeded with fixed values instead of `rand()`, so the output is deterministic.
- **Denormal guard on the input dropped.** Upstream replaces an input below 1.18e-23 with `fpd × 1.18e-17` (noise at about −146 dB). The engine flushes denormals, and the noise would keep the tail from ever reaching silence. The guards on the filter states are kept.
- **Delay lines as ring buffers.** Upstream's lines wrap a counter at the current length, which gives the same output as a ring buffer read `length` samples behind the write while the size is still, and the port test proves it. When the size moves, upstream's counter skips or repeats a whole lap's change in one jump at the wrap point, which clicks. A ring buffer read at a moving distance spreads the change into single-sample steps.
- **Size glides.** The room size the delays use moves towards the knob by at most one sample of the longest line per 16 frames (the full range in about 1.5 s), so turning Size bends the room instead of clicking.
- **Stereo spread.** The right-hand lines are 1% longer than the left-hand ones. Upstream's two sides are identical apart from the random softening, so a centred sound (most of what reaches a send bus) gave a mono tail (correlation 0.99). With the spread a centred sound gives a wide tail (correlation below 0.1 at every corner measured) whose mono sum is as loud as two unrelated sides, without the comb colouring of a time offset. This is the stereo spread Freeverb uses (23 samples on every line); with no spread the port is upstream exactly (the reference test runs with none).
- **Pre-delay added.** A pre-delay of up to 250 ms is added in front of the reverb. Upstream carries one commented out (`aZ`, 5189 × size samples, after the input filter); since it only delays the input and the input filter is linear and outside the loop, putting it in front is the same sound. It has its own knob instead of following the size.
- **Parameters once per sub-block.** Upstream reads its parameters once per host buffer; we compute the coefficients at the start of every sub-block (1 to 16 frames) from the engine's smoothed end value.
- **Buffers sized for the largest room** (and the spread) and allocated in `build`; `process` never allocates. Reads use checked indexing.
- **Output gain of 0.6 (−4.4 dB)** after the port, so the tail of white noise comes out at about the input's level at the default (0.94 of the input RMS; 0.55 at the darkest Tone, 1.28 at the brightest), as version 1 did.
- **Parameter ranges and curves** (our names; upstream name in brackets):
  - Size [RmSize]: upstream's full range.
  - Decay [Sustain]: chooses the decay time, from the time at which one trip round the loop loses 20 dB (about 0.1 s for the smallest room, 0.8 s for the largest) up to 16 s, on an exponential curve in seconds; Sustain is then computed from that time and the current loop length. Upstream's Sustain at 1 is lossless at low frequencies and never ends; we stop at 16 s so a song export always ends.
  - Tone [Mulch, reversed]: Mulch 1 (darkest) to 0.15 (brightest). Below 0.15 the input and output filters are almost open: the tail of white noise has its spectral centroid at 5.5 kHz at Mulch 0, close to the 6.1 kHz of the noise itself, against 4.3 kHz at 0.15. The owner found the old effects harsh, so the brightest end stops short of an open tail.

## Tail and silence

The effect reports `Active` while it is fed, then `Tail(n)` with an estimate of the frames until its output falls below 1e-5 (from the loudest recent input or output peak and the decay time it was set to, with 20 dB and 15% to spare, plus the longest path through the pre-delay and the delays), and `Silent` once its output has stayed below 1e-5 for longer than that path, at which point it clears itself.

## Migration from version 1

Version 1 (an in-house plate) stored Pre-delay (0), Low cut (1), Diffusion (2), Size (3), Decay (4), Damping (5), Motion rate (6), Motion depth (7) and Width (8). Pre-delay keeps its range and is carried over unchanged; Size keeps its position (version 1's default, 0.6, is written out, because version 2's is 0.5); Decay carries its time: version 1 rang for 0.2 to 20 s along its knob, and the knob is set where version 2 rings as long at the carried size, or at the nearest end of version 2's range, whose shortest time grows with the size and whose longest is 16 s; Damping becomes Tone (9) as `1 − damping`, so a dark plate stays dark, its default (0.4) included (tests `a_plate_song_keeps_its_size_predelay_and_darkness_and_rings_as_long`, `a_plate_decay_beyond_the_new_range_lands_on_its_nearest_end`). Low cut, Diffusion, Motion and Width have no equivalent and are dropped, so they take no part.
