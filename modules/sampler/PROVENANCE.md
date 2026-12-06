# Provenance of `lp.sampler`

No code was copied or ported. The interpolator is our own implementation of published methods.

| What | Source | Licence |
|---|---|---|
| Band-limited interpolation: a windowed sinc read at the fractional position, with its cutoff lowered by the playback rate when the sample is played faster (`src/kernel.rs`) | J. O. Smith and P. Gossett, "A flexible sampling-rate conversion method", ICASSP 1984; J. O. Smith, "Digital Audio Resampling Home Page", CCRMA, Stanford | method from a paper (section 2) |
| Kaiser window, β = 8 | J. F. Kaiser, "Nonrecursive digital filter design using the I0-sinh window function", 1974 | method from a paper |

## Why this interpolator

Pitch changes by playback rate only (section 7.3), so every pitched note is a resampling. A four-point Hermite read (what the first draft used) neither keeps the top of a recording nor stops what lies above half the new rate from folding back when a sample is played faster. The tests in `src/tests.rs` state the requirement and fail for a Hermite read:

- an octave up, a 15 kHz tone (which would land at 30 kHz) folds back below −60 dB, and a 5 kHz tone comes out at 10 kHz within 0.1 dB with less than −60 dB of anything else;
- an octave down, 16 kHz and 20 kHz tones keep their level within 0.25 dB and carry less than −60 dB beside them;
- an 18 kHz tone moved by a fraction of a semitone keeps its level within 0.25 dB;
- at the recorded rate with no fractional position the kernel is a single tap, so a one-shot at its root plays the recording bit for bit.

## Shape and cost

- At or below the recorded rate: 16 zero crossings each side (32 taps), cutoff at half the engine rate, 256 phases with linear interpolation between neighbouring phases.
- Faster than recorded: the cutoff falls to 1 / rate, in eight steps per octave rounded towards more filtering, each a bank of 64 phases; 12 zero crossings each side scaled by the stretch up to a stretch of 1.5 and 10 beyond it (up to 48 taps). The stretch stops at 2, so beyond an octave above the recording the read is band-limited for an octave only and aliasing grows gradually.
- The weights are normalised to sum to one, so a constant level stays exactly constant.
- Tables are built from one windowed-sinc curve when the instrument's shared state is built (Control half), about 0.3 ms natively, 238 KiB per sampler instrument (`module-check`).
- `module-check`: 2.1% of real time at the defaults and 4.0% at the costliest corner (every knob at its maximum: two octaves up and a looped region one frame long), against a 5% budget. A loop's join is blended over 1 ms or over a quarter of the loop when the loop is shorter than 4 ms, so a join never takes more than a quarter of each lap.
