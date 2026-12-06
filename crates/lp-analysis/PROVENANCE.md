# Provenance of `lp-analysis`

## Onset detection (`src/onsets.rs`)

A port of librosa's onset detection, changed where section 7.3 of the design or our own tests say otherwise.

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| `onset_detect`, `onset_strength_multi`, `onset_backtrack` (`librosa/onset.py`); `__peak_pick`, `match_events` (`librosa/util/utils.py`); `stft` with `center=True` and `pad_mode="constant"`, `amplitude_to_db` (`librosa/core/spectrum.py`); `rms` (`librosa/feature/spectral.py`) | https://github.com/librosa/librosa, release 0.11.0 (read from the published wheel `librosa-0.11.0-py3-none-any.whl`) | tag `0.11.0` | ISC ("Copyright (c) 2013--2023, librosa development team", `LICENSE.md`) | the librosa development team |

`src/reference.rs` is a literal transcription of those steps (test only; a plain DFT stands in for numpy's FFT). `src/onset_tests.rs` checks our detector against it on synthetic hits: the spectra are librosa's frames (same count, the same magnitudes to within 1e-3 after our compression), the hits are picked within two hops of the frames librosa picks, and each slice starts between the energy minimum librosa backtracks to and the hit.

### What is the same

- Framing: a periodic Hann window of 1024 frames every 256 frames (7.3's sizes; librosa's defaults are 2048 and 512), centred, the signal padded with zeros, `1 + len / hop` frames.
- The flux: per frame, the positive differences of the compressed magnitude spectrum against the frame `lag = 1` before, summed over the bins; the envelope shifted by `lag + window / (2 · hop)` frames and cut to the number of frames; then scaled to 0..1 (`onset_detect(normalize=True)`).
- Peak picking: a frame is a peak when it is the largest from `pre_max` frames before to `post_max = 1` after, and stands above its neighbourhood of 100 ms before and 100 ms + 1 frame after by at least `delta`; `wait` is 30 ms; librosa's `delta = 0.07` is our sensitivity's scale.
- Backtracking: each onset moves back to the preceding local minimum of the energy (`energy[i] <= energy[i-1] && energy[i] < energy[i+1]`), or to the start when there is none.

### What differs, and why

- Compression: `ln(1 + 100 · |X| / 256)` instead of decibels (`amplitude_to_db`, 80 dB floor). Section 7.3 asks for log-magnitude flux, and both are; decibels raise a ghost note as far as an accent above a quiet tail, so sensitivity could no longer keep loud hits apart from ghost notes, and the bins near the 80 dB floor make a held tone flicker into onsets.
- Bins are weighted by `1 / sqrt(bin + 4)` (DC left out) instead of an even mean, so low drums count as much as bright hats.
- A frame of silence stands before the first frame, so a sound that starts with the file is an onset and gives the envelope its scale.
- The threshold is the median of the neighbourhood (7.3), not its mean.
- `pre_max` is 45 ms, not 30 ms: our clap's bursts span about 40 ms and are one hit.
- `wait` is applied strongest hit first, and between both the picked frames and the slice starts, so more sensitivity only ever adds slices; it is 30 ms in frames (1440), not rounded down to whole hops.
- Sensitivity sets `delta` between 0.3 and 0.03, geometric, about 0.095 at the middle.
- The energy for backtracking is measured every 48 frames over 256 frames, not per hop; the search starts at the loudest point of the window before the picked frame and goes back at most half a window and a hop, so a smeared attack (an MP3's pre-echo) does not pull a slice into the hit before. 7.3 then moves the start to the nearest zero crossing (240 frames back or 12 ahead).
- The detector returns every candidate with its strength; slicing by sensitivity happens afterwards without detecting again.

## Decoding and conversion

`symphonia` (decoding, MPL-2.0) and `rubato` (conversion to 48 kHz, MIT or Apache-2.0) are dependencies, called through their public APIs; nothing was copied. In test builds the `symphonia` crates are compiled without overflow checks, as in release: a hostile WAV header overflows a `u16` in `symphonia-format-riff` 0.6.1 (`src/wave/chunks.rs`, line 100, a value used only for a log line), which panics only where overflow checks are on.
