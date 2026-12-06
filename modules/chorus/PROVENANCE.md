# Provenance of `lp.chorus`

Version 2 of the module replaces the in-house chorus of version 1 entirely.

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Junologue chorus, an emulation of the chorus of an early-eighties polysynth for the Korg logue SDK: `junologue-chorus.cpp` (`MODFX_INIT`, `MODFX_PROCESS`, `MODFX_PARAM`, `updateTimeParam`, `setLpfCutoff`, the delay times, rates, gains and cut-offs) | https://github.com/peterall/junologue-chorus | `88bd17537afbe305e1b7d6476732ff09a9eae46d` (2020-10-28) | MIT. Checked in the repository's `LICENSE` ("Copyright 2020 Peter Allwin", MIT text). | Peter Allwin |
| The helpers that file is written with: `dsp::DelayLine` (`write`, `read`, `readFrac`), `dsp::SimpleLFO` (`setF0`, `cycle`, `triangle_uni`), `dsp::BiQuad` (`Coeffs::setFOLP`, `process_fo`), `linintf`, `q31_to_f32`, `f32_to_q31`; `fx_tanpif` is declared but its table lives in the hardware's firmware | https://github.com/korginc/logue-sdk, `platform/prologue/inc/` (`dsp/delayline.hpp`, `dsp/simplelfo.hpp`, `dsp/biquad.hpp`, `utils/float_math.h`, `utils/fixed_math.h`, `fx_api.h`) | `ab654af0e29e5eb6eab7289d05699b45417d1f68`, the commit Junologue pins as its submodule | BSD 3-Clause. Checked in the repository's `LICENSE` and in the header of every file read ("Copyright (c) 2018, KORG INC."). | KORG INC. |
| The tri-phase string ensemble, `mi_plaits_dsp::fx::ensemble::Ensemble`, used through the crate (wrapped, not copied) | https://github.com/sourcebox/mi-plaits-dsp-rs, `src/fx/ensemble.rs` | `d615458aab7239eee544811de8d76ae7ac6b07db` (the workspace pin) | MIT (crate `LICENSE`, "Copyright (c) 2022 Oliver Rockstedt"; file header "Based on MIT-licensed code (c) 2014 by Emilie Gillet") | Emilie Gillet, Oliver Rockstedt |

Both notices of the port ship in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen; the crate's notice reaches the same screen as a dependency. The README credits Andy Harman and JP Cimalando for the research behind the emulation; none of their code was read. No GPL chorus (TAL, YKChorus) was looked at.

## What was ported, unchanged (`src/juno.rs`)

- The input: left plus right (no halving), through the soft limiter `x(27 + x²)/(27 + 9x²)`, through the first-order pre-filter, written to a 512-sample line that is written at a decrementing index and read with `readFrac`'s linear interpolation (so a read at `n` samples returns the sample written `n − 1` samples ago, as upstream).
- Two triangle LFOs, 0.513 Hz and 0.863 Hz, q31 phases starting at `0x80000000`, `triangle_uni = |phase|`.
- Two taps per LFO: left at 1.54 to 5.15 ms following the LFO, right at 1.51 to 5.40 ms following one minus the LFO, which is the inversion that makes the sound wide.
- The mode gains: I is the 0.513 Hz pair alone, II the 0.863 Hz pair alone, I+II both at −3 dB each.
- The first-order post-filters on each side and the cut-off law of both filters: `tan(π · lerp(fr², min/fs, max/fs))`, 2 to 23.5 kHz before the line and 6 to 23.5 kHz after, `fr` being the brightness within the mode.
- Upstream runs at 48 kHz, as we do, so no rate or length was rescaled.

`src/reference.rs` (tests only) is a literal transcription of the upstream code with the SDK helpers it calls. The test `the_juno_port_follows_the_upstream_loop_sample_for_sample` runs both on stereo noise for every mode and four brightness settings, the port in sub-blocks of 1 to 16 frames and upstream in blocks of 64, and finds them equal to within 1e-4 of the peak.

## What was changed, and why

- **Dry/wet removed.** Upstream's Depth knob is an equal-power dry/wet crossfade; the engine does wet/dry (DESIGN 7.4), so the module outputs the wet signal only and the presets set wet to 0.5 (0.3 to 0.6), as the chorus is conventionally used.
- **Output level.** The wet path is about twice the level of one input side, because upstream sums left and right without halving. The output is multiplied by 0.5 after the port so that full wet sits at the level of the dry sound (test `full_wet_sits_at_the_level_of_the_dry_sound`). The sum and the soft limiter before the line are kept as they are, so the soft saturation of a hot input is upstream's.
- **The mode knob.** Upstream sweeps one knob through I, I+II and II and uses the position within each third as brightness, with short cross-fades between modes. Here Mode is a stepped parameter (I, II, I+II, Ensemble) and the brightness is its own parameter, Tone, mapped exactly to upstream's `fr` (0 to 100%, default 50% as upstream's initial `setLpfCutoff(0.5)`). A change of mode cross-fades the tap gains and the ensemble's share over 10 ms with a smoothstep, so it does not click.
- **Amount** (new): scales the sweep of both taps around its centre, from 25% to 150% of upstream's; 100% (the default) is upstream exactly. Upstream has no such control; it is what makes Amount mean something other than wet.
- **Speed** (new): scales both LFO rates from 50% to 200%; 100% (the default) is upstream exactly. The ensemble keeps its own two rates.
- **`fx_tanpif`** is a 257-point table of `tan(πx)` in the firmware; it is computed directly here (and in the reference).
- **Denormal guard.** The post-filter states are flushed below 1e-18 so a silent tail reaches exact zero.
- **Ensemble.** Upstream has no ensemble. The Ensemble mode runs the crate's `Ensemble` (amount 1, depth = Amount / 150%, so 100% Amount gives depth 0.67) and subtracts the half of the dry signal it mixes in at amount 1, leaving its wet output; it is then passed through a post-filter with the same cut-off law as the Juno modes, so Tone works in every mode. As upstream, its three taps take two from one side and one from the other, so a mono sound stays mono (test `the_ensemble_keeps_a_mono_sound_centred_and_spreads_a_one_sided_one`); a stereo sound is widened.

### Why the ensemble is not shared with `lp.pad`

`modules/pad/src/ensemble.rs` is a port of the same crate file, because the string machine needs its two LFO phases driven from the instrument's shared state (the crate type keeps them private). Moving it to `lp-dsp` is not allowed: DESIGN section 4 lets `lp-dsp` depend on nothing, and the ensemble is written with the crate's `FxEngine`, `DelayLine` and `sine_raw`. The chorus needs no external phase, so it wraps the crate's public `Ensemble` directly and no code is duplicated.

## Tail and silence

The module reports `Active` while fed, then `Tail(n)` with four times its longest delay (well over the 6.4 ms longest Juno tap and the ensemble's 370 samples), and `Silent` once its output has stayed below −120 dB for longer than the longest delay, at which point it clears its lines, filters and LFO phases.
