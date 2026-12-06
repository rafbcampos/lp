# Provenance of `lp.compressor` (version 2)

The compressor has two parts with two origins: a detector and gain computer implemented from a published paper, and a colour stage ported from an MIT-licensed plugin. No GPL compressor was looked at.

## The detector and gain computer: a paper

| | |
|---|---|
| Work | D. Giannoulis, M. Massberg and J. D. Reiss, "Digital Dynamic Range Compressor Design — A Tutorial and Analysis", *J. Audio Eng. Soc.* 60(6), 399–408, June 2012 |
| Copy read | the authors' preprint, `GiannoulisMassbergReiss-dynamicrangecompression-JAES2012.pdf` from Queen Mary University of London (the original QMUL page is gone; read through the Internet Archive's copy of `eecs.qmul.ac.uk/~josh/documents/2012/`) |
| Licence | an algorithm published in a paper is free to implement (DESIGN section 2); no code came with it |

What we take from it, by equation:

- **Topology** (section 3.1, Fig. 6 top): feed-forward. The side chain listens to the input, or to the routed sidechain signal, which section 3.1.1 notes this topology allows.
- **Gain computer, Eq. (4)**: the soft knee of width W around threshold T with ratio R, which equals the hard knee of Eq. (3) at W = 0. `src/computer.rs`, `Transfer::reduction_db`, returns x_G − y_G.
- **Detector placement, Eq. (23)** and section 3.2: the detector works in the log domain after the gain computer, smoothing the gain reduction x_L = x_G − y_G (in dB). The paper's conclusion recommends this placement.
- **Peak detector, Eq. (17)**: the smooth decoupled peak detector the paper recommends: y₁ = max(x_L, α_R·y₁ + (1 − α_R)·x_L), then y_L = α_A·y_L + (1 − α_A)·y₁. `src/detector.rs`, `Detector::follow`.
- **Time constants, Eqs. (5)–(7)**: α = e^(−1/(τ·f_s)); τ is the time to reach 1 − 1/e of a step. The Attack and Release knobs show τ_A and τ_R. Section 4.1 notes the decoupled detector's measured release is about τ_R + τ_A; the test measures it that way.
- **RMS detection, Eq. (10)**: y²[n] = α·y²[n − 1] + (1 − α)·x²[n], with τ = 15 ms. The Average knob blends, in linear level, from the instantaneous peak |x| to this RMS level before the conversion to dB.
- **Make-up gain, Eq. (1)**: y_dB = x_dB + c_dB + M.

What is ours, built on top of the paper's design:

- **Programme-dependent ("auto") release.** The paper does not specify one. With Auto release on, Eq. (17)'s first line releases with τ_R/5 (transients), and a second branch follows x_L with a one-pole of τ_R in both directions (sustained compression). The detector holds the larger of the two before the attack smoothing. A short burst barely charges the slow branch, so it recovers in about τ_R/5; long compression charges it fully, so it is released over τ_R. Measured in `after_a_short_burst_it_lets_go_sooner_than_after_a_long_one`: a 30 ms burst recovers more than three times sooner than a two-second one.
- **Automatic make-up**: M = 0.65 × (x_G − y_G) evaluated at −10 dB, plus the Make-up trim. The reference level and share were chosen by measurement on a synthetic drum-and-bass programme (peaks about −3 dBFS, RMS about −20 dBFS). Across the Amount knob, at default settings, its loudness stays within 1.5 dB of the bypassed level, while the spread of its short-term level (90th minus 10th percentile of 50 ms RMS) falls from 12.2 dB to 6.8 dB. With the fastest attack, the loudness falls up to 3.9 dB at the top of the knob. Test: `turning_up_the_amount_makes_it_denser_but_not_louder` (±2 dB).
- **Stereo link**: the level is the larger of the two sides (peak) or the larger power (RMS), and both sides take the same gain.
- **Sidechain low cut**: a 12 dB/octave state-variable high-pass (from `lp-dsp`) on what the detector hears, as in version 1.
- **Exact rest**: each detector state is set to exactly zero once it falls below 1e-5 dB while heading down, and the RMS power once it falls below 1e-20. So the reduction comes to rest at exactly zero instead of decaying into subnormals, the defect recorded in the phase 4 review. Tested by `its_reduction_comes_to_exact_rest_without_subnormals`.

## The Glue character: a port

| | |
|---|---|
| Work | Pressure6, a compressor plugin by Chris Johnson (airwindows); only its output stage is used |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21) |
| Files | `plugins/LinuxVST/src/Pressure6/Pressure6Proc.cpp` (`processReplacing`), `Pressure6.cpp` (defaults: A = 0, B = 1) |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` file ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of the ported file. The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's description | `Airwindopedia.txt` in the same repository, entries for Pressure4, Pressure5, Pressure6, ButterComp, ButterComp2 and VariMu |

### Why this stage, and why not a whole plugin

The candidates were the output stages of Pressure6, ButterComp2 and VariMu.

- **VariMu** and **ButterComp2** end in a plain output gain and a dry/wet blend. They have no saturation stage to graft; their character lives in their detectors (VariMu's squared, transient-skipping trigger; ButterComp2's bipolar interleaved control voltages).
- **Pressure6** ends in a soft saturation that its author describes as padding the compressor's output "before it hits a soft saturation (like the original Pressure) to manage attack spikes". That is the colour stage wanted after a gain element.
- **Porting a whole plugin as a second Type** was rejected. Pressure6, VariMu and ButterComp2 have no attack or release controls: their speed comes from the programme (Pressure6's `muSpd`, VariMu's `muSpeed`). Two of our four main knobs would then do nothing in that Type, which breaks "every position usable". Their detectors also take the stereo input itself (ButterComp2 derives its gain from each half-wave of its own signal), so driving them from another track's sidechain would change the algorithm, not just its input.

So the Glue character is the paper's compressor followed by Pressure6's output stage at Pressure6's default Ratio (B = 1). Clean is the paper's compressor alone.

### What was ported, unchanged

`src/colour.rs`, `pressure_stage`, is the line

```
out = dry × (1 − wet × 1.1) + sin(clamp(compressed × wet, ±π/2)) × wet,   wet = B × 0.9
```

with upstream's constants (0.9, 1.1, π/2), at B = 1. Here `dry` is the input before compression and `compressed` is our gain-reduced, made-up signal, which take the places of Pressure6's `drySample` and its `inputSample` after `muComp²`. So the 1% dry leak of Pressure6 at that setting is kept.

`src/reference.rs` (tests only) is a literal transcription of the whole Pressure6 loop: its compressor, the denormal guard and the output dither. The test `the_colour_stage_follows_the_upstream_loop_sample_for_sample` runs it on noise for three Compres settings, passes each frame's dry and compressed values through our stage, and finds it equal to upstream's output within 2e-6. The difference comes from our single-precision sine and the dither, which upstream adds at about 1e-17 relative.

### What was changed, and why

- **Only the output stage.** Pressure6's own compressor (`muComp`, `muSpd`) is replaced by the paper's design, for the reasons above.
- **Ratio fixed at upstream's default.** Pressure6's Ratio is a dry/wet blend. The engine already does wet/dry (DESIGN 7.4), so Ratio stays at B = 1.
- **Level matching.** After the stage the signal is multiplied by 1 / (wet² + 1 − 1.1·wet) = 1/0.82. A quiet sound with no reduction then leaves Glue at the level it leaves Clean (tested within 0.15 dB at −30 dBFS). At full scale Glue rounds the peak down by 0.5 to 2 dB (tested).
- **Per-channel saturation.** As upstream, each side saturates by its own level. Clean keeps the stereo image exactly (tested within 0.01 dB). Glue moves a side at −6 dBFS by about 0.08 dB against one at −40 dBFS.
- **Single precision, no dither, no denormal guard**, as in every module (`lp-dsp::math::sin`).

## Parameters (version 2)

| Id | Name | Range | Notes |
|---|---|---|---|
| 0 | Amount (main) | 0–100 % | threshold from 0 dB down to −40 dB |
| 2 | Attack (main) | 0.1–100 ms, exponential | τ_A of Eq. (17) |
| 3 | Release (main) | 50 ms–1.5 s, exponential | τ_R; with Auto release, the sustained release |
| 1 | Ratio (main) | 1–20, exponential | |
| 7 | Character | Clean, Glue | Glue adds the colour stage |
| 6 | Low cut | 20–500 Hz | what the detector does not hear |
| 8 | Auto release | Off, On | programme-dependent release |
| 4 | Knee | 0–24 dB | W of Eq. (4) |
| 10 | Average | 0–100 % | peak to RMS (Eq. (10)) |
| 9 | Make-up | −12 to +12 dB | trim on top of the automatic make-up |

Version 1 stored Threshold (0), Ratio (1), Attack (2), Release (3), Knee (4), Make-up (5) and Low cut (6). The migration keeps Ratio, Attack, Knee and Low cut as stored (same range and curve). It turns the threshold into the Amount that gives the same threshold (clamped to −40 dB), and the release into the position with the same time (clamped to 50 ms). It drops the fixed make-up, which the automatic one replaces. The new parameters take their defaults.
