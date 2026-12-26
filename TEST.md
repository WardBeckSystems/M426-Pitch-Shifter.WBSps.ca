# Test: M426 Pitch Shifter

## Automated

From a clone of this repository alone: `node test/run.mjs` (it fetches the shell that
[module-interface.json](module-interface.json) names and writes `test/results/`; the guide is "Test a module" in the XTM's
[docs/SDK.md](https://github.com/WardBeckSystems/XTM.WBSps.ca/blob/main/docs/SDK.md#test-a-module)).

DSP (`rust/`, its own workspace; in the Audio Tap it is `modules/Pitch-Shifter.WBSps.ca`): `cargo test` in `rust/`, or
`cargo test -p wbs-pitch-shifter` from a workspace that patches it in. Known answers, at 48 kHz in 256-frame blocks:

- **plus_12_semitones_reads_2_khz** (the done-when of XTM.WBSps.ca#135): a 1 kHz sine shifted +12 reads 2 kHz ± 1 Hz
  (it reads 2000.000 Hz, by its zero crossings over 1.75 s), at the same level (RMS within 0.03 of the input's).
- **other_shifts_read_their_frequency**: −12 → 500 Hz, +1 st +50 cents, +7 st, −100 cents, each ± 1 Hz.
- **formant_keep_holds_the_resonance**: a 120 Hz buzz through a 1 kHz resonance, +7: with FORMANT the loudest third
  octave stays at 0.8 … 1.3 kHz; without, it moves above 1.3 kHz.
- **no_shift_is_a_delay_of_the_latency**: 0 st, 0 cents: the output is the input 1024 samples later, sample for sample;
  the meters report 1024 samples, 21.33 ms (the done-when: "latency reported").
- **the_vocoder_latency_is_what_it_reports**: a +12 burst after silence comes out the reported latency later (within
  half a frame).
- **low_latency_heads_read_2_khz_at_half_the_latency**: LOW LAT +12 reads 2 kHz ± 3 Hz, −12 reads 500 Hz ± 3 Hz,
  latency 10.5 ms.
- **mix_zero_is_the_dry_delayed**, **channels_are_shifted_alike**, **out_is_straight_through_and_settings_are_checked**.

The insert wrapper and its golden file (`tests/golden/M426.json`): `cargo test -p wbs-inserts` in
Ward-Beck-Plugin-Core.

Face, from the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca), where this repo is a submodule):

```sh
node tools/module-test.mjs Pitch-Shifter.WBSps.ca
```

It runs what [test/module-test.json](test/module-test.json) lists: links, the XTM opened headless on EFFECTS ▸ REVERB
(the M426s in bucket 2, nothing spilling out of a module), and `/api/racks` when the Tap answers.

## By hand

Start the Audio Tap and open the XTM, EFFECTS ▸ REVERB, bucket 2.

1. On an M426 pick a flow on the RECEIVER: a voice. Its output is `<source>.Shifted`.
2. SEMITONES −4, FORMANT off: the voice is lower and "bigger" (disguised); the red screen reads −4.00 ST.
3. FORMANT on: the pitch stays low, the voice keeps its own size.
4. LOW LAT: the LAT screen drops from 21.3 MS to 10.5 MS.
5. MIX 50: wet and dry together, without comb filtering (the dry is delayed to line up).
6. IN off: straight through.

Last test by hand: not recorded.
