# Provenance of `lp.drive`

Version 2 of the module replaces the in-house soft clipper of version 1 with three ports.

## Sources

| | |
|---|---|
| Works | ToTape9 (tape), Tube2 (tube) and Mackity (the input stage of a small mixing desk), plugins by Chris Johnson (airwindows) |
| Repository | https://github.com/airwindows/airwindows |
| Commit | `9ee15bc3f2d6461bdf2d7830c4544c71f300c341` (2026-11-21), the same commit `lp.space` was ported from |
| Files | `plugins/LinuxVST/src/ToTape9/ToTape9Proc.cpp` (`processReplacing`), `ToTape9.h`, `ToTape9.cpp` (state, defaults); the same three files of `Tube2/` and `Mackity/` |
| Author | Chris Johnson |
| Licence | MIT. Checked in the repository's `LICENSE` ("MIT License, Copyright (c) 2018 Chris Johnson") and in the header of every ported file ("Airwindows uses the MIT license"). The notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen. |
| Author's descriptions | `Airwindopedia.txt` at the same commit (entries ToTape9, ToTape8, Tape, Tube, Tube2, Mackity, Density2). |

### Why these three

- **Tape: ToTape9**, the newest of the ToTape family at this commit (ToTape5 to ToTape9 exist). It is ported in full: Dubly encode and decode, flutter, bias, hysteresis, the TapeHack2 slew averaging around the sine-series saturation, head bump, and the ClipOnly3 output clip. It costs 0.64% of real time, well inside the 2% budget, so the simpler `Tape` was not needed.
- **Tube: Tube2**, as asked; the author describes it as "pretty close to level matched", built to finish a chain.
- **Console: Mackity** rather than Density2. Mackity is literally a desk's input stage pushed hard ("the refined essence of Mackie slam", with a DC-blocking high-pass, a 19.16 kHz low-pass before and after a hard clip and fifth-power rounding), which is what "console push" means to a user; Density2 is a sine-based saturator the author calls "a different colour for Density", not a desk.

## What was ported, unchanged

`src/tape.rs`, `src/tube.rs` and `src/console.rs` are the per-sample loops of the three `processReplacing` functions, in `f64` as upstream, with every constant, coefficient formula, initial value and branch, including ToTape9's interplay of the two flutter channels and the order in which its `fpd` generators advance (they choose the flutter speed and the ClipOnly3 noise). `overallscale` is computed from the rate each port runs at, exactly as upstream does for any rate: Tape runs at 48 kHz (`spacing` 1, `slewsing` 2), Tube and Console at 96 kHz, where Tube2 switches on its own averaging, as upstream does above 1.9 times 44.1 kHz.

`src/reference.rs` (tests only) is a literal transcription of the three loops, including the parts we dropped. The tests `the_tape_port_follows_the_upstream_loop_sample_for_sample`, `the_tube_port_…` and `the_console_port_…` run port and transcription on the same stereo material at 48 and 96 kHz with five (tape) and four (tube, console) control settings, and find them equal to within 1e-5 of the peak.

## What was changed, and why

- **Dry/wet removed.** The engine does wet/dry and bypass; the ports always run fully wet (ToTape9, Tube2 and Mackity have no dry/wet control anyway).
- **Output dither dropped**; the `fpd` generators still advance once per sample. Seeded with fixed values instead of `rand()`, so the output is deterministic.
- **Denormal guard dropped** (upstream replaces a silent input with noise near −300 dB); silent input stays silent and a tail reaches exact zero.
- **Maths** goes through `lp-dsp::math::wide` (libm `sin`, `tan`, `log`, `sqrt`, `floor`, `pow` in `f64`), as the modules are `no_std`; `pow(x, n)` keeps the C call where upstream wrote it.
- **Parameters once per sub-block.** Upstream reads its controls once per host buffer; we compute the coefficients at the start of every sub-block (1 to 16 frames) from the engine's smoothed values.
- **Controls fixed at upstream's defaults**: ToTape9's Tilt, Shape, Flutter, Flutter speed, Bias, Head bump and Head frequency all at 0.5 (Bias 0.5 switches the bias stage off, as upstream). They are tape-only and would be dead knobs for the other two types.
- **Drive** maps to each plugin's own "how hard" control: ToTape9's Input from 0.354 to 0.85 (input gain −6 to +9.2 dB), Tube2's Tube from 0 to 1 together with its Input pad from 0.5 to 1, Mackity's In Trim from −6 to +15 dB around its default (Mackity reaches +40 dB; beyond +15 dB its hard clip turns everything into a square wave and its level cannot be matched any more).
- **Level matching.** So that Drive changes colour more than loudness: Tape uses ToTape9's own Output control, set to 0.5 divided by the input gain (so the final clip is bumped as gently as at upstream's defaults); Tube and Console are divided after the port by their small-signal gain (Tube2: pad × (1 + 1/powerfactor) × 1.923; Mackity: trim²). Measured with a chord of saws at −19.7 dB RMS (test `turning_drive_changes_the_colour_but_keeps_the_level_within_three_decibels`): Tape −20.6 to −20.7 dB, Tube −19.9 to −22.3 dB, Console −19.8 to −21.7 dB across the whole knob.
- **Tone** (ours): a 12 dB low-pass after the port, 800 Hz to 18 kHz, fully open by default; **Output** (ours): −24 to +12 dB.
- **Type changes** cross-fade the two ports over 10 ms; the new one starts from cleared state.

## Oversampling, measured

Each type was measured with a 7,117 Hz sine at −6 dBFS: the energy at every frequency that is not a harmonic of the note, relative to the note (lower is better), at Drive 0, 40%, 70% and 100%.

| Type | At 48 kHz | Run at 96 kHz inside our half-band filters | Chosen |
|---|---|---|---|
| Tape (ToTape9) | −40.9, −26.0, −28.2, −29.4 dB | −35.8, −36.5, −32.6, −31.5 dB | 48 kHz |
| Tube (Tube2) | −65.0, −57.4, −48.6, −33.8 dB | −70.9, −68.9, −63.0, −53.1 dB | 96 kHz |
| Console (Mackity) | −70.9, −62.6, −49.6, −26.2 dB | −71.0, −71.1, −65.8, −45.4 dB | 96 kHz |

Tube2 and Mackity have hard clips and no aliasing control of their own at 48 kHz, and 2× oversampling lowers their stray energy by up to 20 dB, so they keep the existing minimum-phase half-band path (2×). ToTape9 handles slew itself (the author: "it gracefully handles Gibbs effect overslew … without ever applying upsampling or downsampling"), its stray energy is partly its own flutter and noise-shaped clip rather than aliasing (−41 dB even when barely driven), and 2× helps at some settings and hurts at others, so it runs at 48 kHz as upstream intends. At a more ordinary 3,517 Hz the tape type measures −57, −46, −44, −47 dB. Test `the_oversampled_types_keep_folded_harmonics_far_below_the_note` holds Tube and Console under −40 dB at full drive.

## Cost

Measured natively in release, one instance, worst case per type: Tape 0.64%, Tube 0.47%, Console 0.98% of real time (both ports run during the 10 ms cross-fade of a type change). `lp-cli module-check` (default settings): 0.64%.

## Tail and silence

`Active` while fed, then `Tail(48000)`; `Silent` once the output has stayed below −120 dB for 50 ms, at which point the state is cleared. The longest measured tail (Console at full drive after a full-scale noise burst, the slow DC-blocking filter settling) is 0.59 s, inside the announced second (test `ends_in_exact_silence_and_a_reset_forgets_everything`).

## Migration from version 1

Version 1 stored Drive (0) as 0 to 36 dB of gain into its soft clipper, Bias (1), Tone (2), Level (3) and Keep lows (4). A stored drive opens as the Tape type pushed by the same number of decibels: ToTape9's input gain is `(2 × Input)²`, so Drive is set where that gain equals version 1's, as far as the tape reaches (−6 to +9.2 dB); a push beyond +9.2 dB, version 1's default of 12.6 dB among them, opens at full Drive, and none falls below −6 dB. Tone keeps its range and position; Level becomes Output with the same range. Bias and Keep lows have no equivalent and are dropped (tests `a_first_version_drive_opens_with_its_tone_and_level_and_the_same_push_into_the_tape`, `a_first_version_drive_keeps_its_push_wherever_the_tape_reaches_and_the_nearest_end_elsewhere`).
