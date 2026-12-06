# Provenance of `lp.distortion`

Version 2 of the module replaced the in-house clipper, folder and bit reducer of version 1. Version 3 splits version 2's Crush, which lowered the sample rate and the resolution together under one Amount, into two types, Rate and Bits, so the four types of section 7.4 each have their own knob travel, and stages the overdrive for the levels tracks have.

## Sources

| What | Where | Commit | Licence | Author |
|---|---|---|---|---|
| Overdrive: `mi_plaits_dsp::fx::overdrive::Overdrive`, used through the crate | https://github.com/sourcebox/mi-plaits-dsp-rs, `src/fx/overdrive.rs` | `d615458aab7239eee544811de8d76ae7ac6b07db` (the workspace pin) | MIT (crate `LICENSE`, "Copyright (c) 2022 Oliver Rockstedt"; file header "Based on MIT-licensed code (c) 2014 by Emilie Gillet") | Emilie Gillet, Oliver Rockstedt |
| Rate: `mi_plaits_dsp::fx::sample_rate_reducer::SampleRateReducer`, used through the crate | same, `src/fx/sample_rate_reducer.rs` | same | same | same |
| Fold: the cross-modulation wavefolder of Warps, `Modulator::Process` on its cross-modulation path, `Modulator::Xmod<ALGORITHM_FOLD>`, `ProcessXmod`, `Parameters::skewed_modulation_parameter`, `SaturatingAmplifier`, `SampleRateConverter` up and down with `SRC_FIR<…, 6, 48>`, and the table `lut_bipolar_fold` (4097 points, copied as printed) | https://github.com/pichenettes/eurorack, `warps/dsp/modulator.cc`, `modulator.h`, `parameters.h`, `sample_rate_converter.h`, `sample_rate_conversion_filters.h`, `warps/resources.cc`, `warps/resources/lookup_tables.py` (how the table was made); stmlib `dsp/dsp.h` (`Interpolate`, `MAKE_INTEGRAL_FRACTIONAL`) | eurorack `f4cfa7697095a28d292bff758beb51deb49b5a86` (2026-10-12); stmlib `e3bd7c9cc00e4364166f9905c0509b6ffd0535ec`, the commit eurorack pins | MIT. The repository README says "Code (STM32F projects): MIT license" (Warps is one; the AVR projects are GPL and were not opened); every file read carries the MIT header "Copyright 2014 Emilie Gillet" (the converter and its filters: 2015); stmlib's `LICENSE` is MIT. No GPL wrapper of Warps was looked at. | Emilie Gillet |

The Warps notice ships in `credit.toml`, which `lp-cli generate` puts on the acknowledgements screen; the crate's notice reaches the same screen as a dependency.

## Overdrive

The crate's `Overdrive` (the overdrive of Plaits, and the same code as the saturating input amplifier of Warps) runs inside the existing 4× oversampler (`lp-dsp::oversample::Oversample4`, minimum-phase half-bands), one sample at a time, since upstream has no oversampling of its own. Called one sample at a time, the crate's `Overdrive` works out its two gains, with a division, for every oversampled sample; `src/overdrive.rs` repeats its loop with the gains worked out once per sub-block, the same expressions in the same order, and its one-sample interpolation of them. The test `the_overdrive_clips_exactly_as_the_crate_does_one_sample_at_a_time` holds it to the crate's output bit for bit as the drive moves. Amount maps to its drive from 0.45 to 0.8 (below 0.45 its own gain law makes it very quiet and it hardly distorts; at 0 it is silent).

**Staging.** The crate's gain law is written for Plaits, whose voices reach the overdrive near full scale. Tracks here run at about −23 to −27 dB RMS, so with the signal fed straight in, Amount did nothing audible over its first three quarters (measured on a chord at −27 dB RMS: every octave band within 1 dB from 0 to 0.75). The signal is now multiplied by 6 (+15.6 dB, the distance from a track's level to a Plaits voice's) before the oversampler and divided by 6 after it, so the clipper sees the level its gain law expects and stays bit-for-bit the crate's; the top of the drive range is lowered from 1 to 0.8, where at track levels the clipper is already square and further drive changed nothing. Measured on drums, a bass line and chords at −23, −25.5 and −22.7 dB RMS (test `overdrive_acts_along_the_whole_amount_at_the_levels_tracks_have_without_a_jump_in_loudness`), the distortion (what is left after taking out the part that follows the clean sound at Amount 0) grows with every tenth of the knob: drums −35.9 dB at 0.1 to −6.4 dB at 1, the bass −55.8 to −9.7 dB, chords −45.0 to −6.4 dB; before, the bass reached −50.8 dB only at 0.4 and chords −49 dB at 0.3.

## Fold (`src/fold.rs`, `src/fold_table.rs`)

What is kept from Warps, unchanged: the single-input path — the input amplifier (here the crate's identical `Overdrive`, at drive 0.5, the level knob at noon, which is about unity gain and soft-limits hot input), the 6× polyphase up-converter and the decimating down-converter with upstream's 48-tap filters and their mirroring, the decimation phase of upstream's large-block path (the output is taken when the first of each six oversampled samples arrives), `Xmod<ALGORITHM_FOLD>` with the second input at zero as on the module with nothing patched into it, stmlib's `Interpolate` with its truncation toward zero, the skew of the parameter at the pure-fold position of the algorithm knob (1/8), and the per-sample ramp of the parameter across the oversampled block.

`src/reference.rs` (tests only) is a literal transcription of that path with upstream's 96-frame blocks. The test `the_fold_port_follows_the_upstream_loop_sample_for_sample` runs both on a loud, swelling chord for four Amount settings, the port in sub-blocks of 1 to 16 frames, and finds them equal to within 1e-4 of the peak after the first 20 ms (the amplifier's gain ramps from zero in the first block, over different block lengths).

What was changed, and why:

- **Rate.** Warps runs at 96 kHz. The converters' filters are defined relative to the input rate, so at 48 kHz everything scales by the ratio: the internal rate is 288 kHz and the filters roll off at half the frequency (measured for up and down together: −0.3 dB at 5 kHz, −2.2 dB at 8 kHz, −5 dB at 10 kHz, −21 dB at 15 kHz). The Fold type is therefore darker above 8 kHz than the module is; that also keeps its fizz down.
- **Noise gate dropped.** Warps' input amplifier gates signals below about −40 dB, for its analogue inputs; it would mute quiet notes here.
- **Resting value removed.** The table is not zero at its centre (0.0048), so upstream outputs a small DC offset for silence. The value at zero input is subtracted before decimation, so silence stays silent.
- **Sign.** The table is falling at its centre, so a gently folded sound comes out upside down. The output is inverted back, so that blending it with the dry sound at a low wet setting reinforces the note instead of cancelling it.
- **Table reads** are clamped to the table; upstream reads past its end for inputs beyond ±2.25 after the amplifier.
- **Amount** maps to the algorithm's parameter from 0 to 1.

## Rate (`src/crush.rs`)

The crate's `SampleRateReducer` (with its polyBLEP smoothing, the non-optimised path, which works for any block length) lowers the rate from 48 kHz by 1.5 to 4 octaves along Amount (17 kHz to 3 kHz). Version 2 reached down from no reduction at all, but over its first 1.5 octaves the whistling images stay above about 16 kHz and the knob did little; the range now starts where they are heard. At every tenth of the knob, the image of a 500 Hz tone at track level is within 40 dB of the tone (test `rate_acts_along_the_whole_amount_at_the_levels_tracks_have`).

## Bits (`src/crush.rs`)

The bit-depth reduction is ours. Version 1's reducer rounded to a fixed grid and was measured to overshoot full scale by 2.5 dB, to jump in level along the knob and to mute quiet notes at the top. This one keeps each sample's octave (its floating-point exponent) and truncates its mantissa toward zero to between 2^4.5 and 2 steps per octave along Amount (continuous, not whole bits; version 2's Crush went from 2⁸, which is inaudible, to 2¹). Truncation toward zero never makes a sample larger (test `the_bit_reduction_never_exceeds_the_sound_it_is_given`), the error is proportional to the signal so the level moves by less than 0.75 dB between neighbouring knob positions (test `rate_and_bits_move_the_level_smoothly_along_the_amount`), the grit grows by at least 1 dB with every tenth of the knob from about −40 dB on drums, a bass line and chords (test `bits_act_along_the_whole_amount_at_the_levels_tracks_have`), and a note at −60 dBFS is reduced as coarsely as a loud one but never muted (test `rate_and_bits_keep_quiet_notes_alive_at_the_top`).

## Level matching

Overdrive (with its staging) and Fold come out as loud as they went in (ours, `src/level.rs`): the power of what goes in and of what comes out are each followed over 0.3 s, both channels together, and the output is scaled by the square root of their ratio, held between −24 and +12 dB. Rate and Bits need none, and Bits gets none so that it never exceeds its input. The followers rest while the effect is idle between notes, so a drum hit after a gap starts with the ratio the hits before it left; a reset or a change of type starts them afresh.

Until 2026-11-26 the make-up was the RMS gain of each type's static curve for one sine at 0.15 peak. Folding depends on the level that reaches it, and clipping on the crest of the sound, so one level could not serve: at track levels Fold wobbled by up to ±5 dB along Amount (drums −0.6 to −4.5 dB, the bass 0 to +5.3 dB, chords 0 to +2.8 dB against the dry part) and its presets came out 5 to 10 dB above their input, and Overdrive at the top of the knob took drums 3.2 dB down and the bass 3.1 dB up. Now, on drums, a bass line and chords at −23, −25.5 and −22.7 dB RMS, both types stay within 1 dB of the dry part at every tenth of the knob and no tenth moves the loudness by as much as 0.75 dB (test `overdrive_and_fold_keep_the_loudness_of_drums_a_bass_and_chords_along_the_whole_amount`; measured: Overdrive drums −0.1 to +0.4 dB, Fold drums +0.1 to +0.7 dB, bass and chords within 0.05 dB for both). By `lp-cli presets` on the engine's own drums, bass and chords, the two Fold presets now come out −0.1 to +1.5 dB against the dry part (from +4.9 to +9.7 dB), and Screaming Lead −0.0 to +0.9 dB (from +1.0 to +4.2 dB). A note out of silence is no louder at its start than once it has settled (test `a_note_out_of_silence_is_no_louder_at_its_start_than_once_it_has_settled`). Turning Amount across the whole knob within the length of a part, the loudness of each 100 ms lags the knob by up to 4 dB on the bass and 3 dB on chords for Fold (1 dB for Overdrive) before the followers catch up. A hot input is still pushed harder; only its loudness is held.

**Tone** (ours) is a 12 dB low-pass after the distortion, 400 Hz to 18 kHz; **Output** (ours) is −24 to +12 dB.

## Aliasing, measured

The energy at every frequency that is not a harmonic of a 5,117 Hz / 7,117 Hz sine at 0.3 peak, relative to the note: Overdrive (4×) −71.6 / −70.5 dB at Amount 0, −70.8 / −64.0 dB at full; Fold (6×, upstream) −73 / −70 dB at 0, −47 / −48 dB at 30%, −53 / −44 dB at 60%, −41 dB at full for 5,117 Hz, while at full Amount a 7,117 Hz note is folded into so many harmonics that its own level falls below the stray energy (+18 dB); Rate and Bits alias on purpose.

## Cost

Measured natively in release, one instance, worst case per type: Overdrive 0.40%, Fold 0.80%, Rate and Bits 0.06% together as version 2's Crush (both types run during the 10 ms cross-fade of a type change). `lp-cli module-check` (default settings): 0.40%.

## Tail and silence

`Active` while fed, then `Tail(4800)`; `Silent` once the output has stayed below −120 dB for 10 ms, at which point the state is cleared (test `ends_in_exact_silence_on_time_and_a_reset_forgets_everything`).

## Migration from version 2

Overdrive and Fold keep their type and every value. A Crush opens as Rate with the sample rate it had: version 2 lowered the rate by 4 × Amount octaves, so Amount is set where Rate lowers it as far, and a Crush gentler than a quarter of the knob, which lowered the rate by under 1.5 octaves, opens at Rate's start. What cannot be kept: the resolution part of a Crush (2⁸ down to 2 steps per octave along its Amount) is dropped, because one type holds one effect; the Bits type gives it back for a sound that wants it (test `a_second_version_distortion_keeps_its_type_and_a_crush_opens_as_the_rate_it_had`). The factory presets were re-voiced by hand: Eight-Bit became Bits, Lo-Fi Drums became Rate, and the overdrive presets' Amounts were set for the new staging.
