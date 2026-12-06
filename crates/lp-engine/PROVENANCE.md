# Provenance of ported code in `lp-engine`

## The clipper after the master limiter (`src/limiter.rs`)

| | |
|---|---|
| Work | ClipOnly2, a clipper plugin by Chris Johnson (airwindows) |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21) |
| Files | `plugins/LinuxVST/src/ClipOnly2/ClipOnly2Proc.cpp` (`processReplacing`), `ClipOnly2.h`, `ClipOnly2.cpp` (initial state) |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` file ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of each file read. The notice ships in `credit.toml` next to this file, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's description | `Airwindopedia.txt`, entries for ClipOnly2 and ClipSoftly |

### Why ClipOnly2 and not ClipSoftly

The master needs a clipper that leaves normal levels alone and rounds off the peaks its limiter lets through. ClipOnly2 "passes through ALL nonclipped samples totally untouched": below its threshold of 0.9549925859 (−0.4 dBFS) a sample comes out bit for bit as it went in. Above it, the entry into the clip is drawn from the last unclipped sample, and a sustained clip settles back towards the threshold. ClipSoftly runs every sample through a sine ("it will touch the values of ALL samples"). It would change every mix, so it cannot be transparent below a threshold.

### What was ported, unchanged

The per-sample clip of each channel, with upstream's constants (0.9549925859, 0.7058208, 0.2609148, 0.2491717, 0.7390851, the ±4 input clamp) and its state (`lastSample`, `wasPosClip`, `wasNegClip`) in double precision. As in upstream's `processReplacing`, the sample itself is single precision.

### What was changed, and why

- **The one-sample delay is removed.** Upstream outputs each sample one 44.1 kHz sample late (one frame at 48 kHz). This lets it rewrite the last clipped sample once it sees the wave leave the clip, which softens the exit. DESIGN 6 says effects add no latency, and the master must not delay the mix. So our clipper outputs the sample it has just computed, and keeps upstream's rewrite as state only. The softened entry and the settling of a sustained clip are kept; the softened exit is lost. `src/clip_reference.rs` (tests only) is a literal transcription of upstream's loop with its delay buffer. `the_clipper_is_the_upstream_loop_without_its_one_sample_delay` checks two things: every sample we output equals, bit for bit, the value upstream puts into its delay buffer on the same frame; and every unclipped sample comes out of upstream one frame later and unchanged.
- **No dither and no denormal guard.** Upstream has both commented out for this plugin.

## The limiter before the clipper (ours)

A feed-forward limiter on the larger of the two sides, with no look-ahead and no latency. It turns sustained overload down to a ceiling of −1 dBFS (0.8913), 0.6 dB under the clipper's threshold, so once it has settled the clipper is idle. The margin also leaves room for the inter-sample peaks we do not measure.

- **Sustained overload.** The level is read in windows of 25 ms (1200 frames), so every tone above 20 Hz peaks in each of them. The limiter remembers the last 64 windows (1.6 s) and aims at the second loudest of them: an overload counts as sustained once it comes back, within a tone or from beat to beat down to 75 BPM, and a lone peak does not count. Its gain follows with τ = 80 ms down and 600 ms up. A steady sine 12 dB over full scale leaves at the ceiling with less than 0.2% beside the tone (`a_steady_overload_is_turned_down_to_the_ceiling_not_squared_off`); a kick-heavy mix 1.5 or 7.5 dB over full scale, at 75 to 174 BPM, is turned down with the gain swinging no more than 0.6 dB, and the clipper idle once it has settled. After a long overload the gain stays down for up to 1.6 s before it starts to recover.
- **Fast peaks.** A guard with instant attack and a 50 ms release keeps anything that has not yet been turned down at most 3 dB over the clipper's threshold, and the clipper rounds off the rest. A lone peak is forgotten within 250 ms.
- **The order.** The limiter's gain acts first, then the clipper. The output never exceeds full scale, whatever comes in: the clipper never puts out more than its threshold. Below the ceiling, both stages pass every sample bit for bit.
- **Rest.** Both envelopes reach exactly zero below 1e-6, so they never fall into subnormals. The windows do not run while everything is silent, so a song is limited the same however long the silence before it.
