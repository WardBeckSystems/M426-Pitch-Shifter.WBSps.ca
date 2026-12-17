# M426 Pitch Shifter

A pitch shifter for the Ward-Beck XTM and the Ward-Beck Audio Tap: it moves a flow's pitch up or down without changing
its time. On a broadcast job it **disguises a protected source's voice** in news, and brings a **sped-up playback back
to pitch**.

From the DSP Modules Audit of 2026-12-13 (2026|59), item 2.12
([XTM.WBSps.ca#135](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/135); was PIT-1); it stands in the XTM's
REVERB bucket 2 (EFFECTS ▸ REVERB).

## How to use

The top red screen shows the exact shift. The one below it shows the latency, or NO TAP.

- To disguise a voice, turn SEMITONES and leave FORMANT off.
- To change the pitch but keep the sound of the same person, push FORMANT.
- LOW LAT halves the latency, from 21.3 ms to 10.5 ms at 48 kHz. FORMANT does nothing while LOW LAT is on.
- Push the red key (IN, lettered PTCH) to compare with the input. With IN out there is no latency.

## Controls

| Control   | Range            | What it does |
|-----------|------------------|--------------|
| IN        | in / out         | out: straight through, no latency |
| SEMITONES | −12 … +12        | the shift in whole semitones (the big knob) |
| CENTS     | −100 … +100      | the fine shift |
| FORMANT   | on / off         | on: the voice's formants stay where they were (its size does not change); off, for disguise, they move with the pitch |
| LOW LAT   | on / off         | the two read heads (about 10 ms) in place of the phase vocoder (21.3 ms); no FORMANT |
| MIX       | 0 … 100 %        | wet against dry; the dry is delayed by the same latency, so the two line up |

Meters: `ratio`, `shift_cents`, `latency_ms`, `latency_samples` (the face's LAT screen), `formant` (FORMANT works now).

## How it works

1. **Phase vocoder** (default): frames of 1024 samples, a hop of 256 (the M466S frame), Hann in and out. Each bin's
   true frequency comes from its phase advance between frames. Around each spectral peak the whole lobe moves to
   ratio × the peak's frequency, its bins turned together (a phase-locked vocoder: the level and the lobe's shape are
   kept), and the phases are built again by adding up the new frequencies. A steady tone comes out at exactly ratio ×
   its frequency. Latency: 1024 samples.
2. **FORMANT**: the spectral envelope (the real cepstrum, liftered at 1.2 ms) is divided out before the move and
   multiplied back at the new place.
3. **LOW LAT**: two read heads on a 20 ms delay line read at ratio × the line's speed, half a sweep apart, crossfaded
   sin² / cos² so the one that jumps is silent. Latency 0.5 ms + half the sweep (10.5 ms) on average.
4. No shift and no FORMANT: a straight delay of the same latency.

## Reuse it

Use one `M426` for each flow: it keeps the frames and the lines of all the channels of that flow, at most 64. `process`
works in place, on blocks of any length. A new sample rate or channel count starts again from silence. Ask `latency(rate)`
for the delay in samples, and delay the other flows by the same amount to keep them in step.

## Layout

- `rust/`: the DSP, crate `wbs-pitch-shifter` (its own workspace). Ward-Beck-Plugin-Core's inserts take it by git URL
  as the insert `M426`; the Audio Tap runs it in its buckets (`/api/racks`, ids `M426` … `M426.10`, output
  `<source>.Shifted`).
- `rust/examples/use_it.rs`: the DSP in a program of your own.
- `web/M426.ts`: the face, for the XTM's REVERB bucket (`src/views/reverb-view.ts` in the XTM).
- [module.json](module.json): the card of the module: its number, its engine and its guide.
- [TEST.md](TEST.md), [test/module-test.json](test/module-test.json): the tests.

## Licence

Apache License 2.0. Copyright (c) 2016 Tony Kuzub, contributor and maintainer. Ward-Beck Systems is a trademark.
