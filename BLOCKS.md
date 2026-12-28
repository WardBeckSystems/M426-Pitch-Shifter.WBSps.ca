# Block diagrams: Pitch-Shifter.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M426 Pitch Shifter

Read from: [rust/src/lib.rs](rust/src/lib.rs)

```mermaid
flowchart LR
    M426__input(["RECEIVER"])
    M426__rack{{"RACK ON"}}
    M426__pre[/"PRE GAIN AND DRIVE"\]
    M426__in{{"IN"}}
    M426__ratio[["PITCH RATIO"]]
    M426__way{{"VOCODER OR HEADS"}}
    M426__frame["FRAME AND WINDOW"]
    M426__analysis["FFT ANALYSIS"]
    M426__envelope>"SPECTRAL ENVELOPE"]
    M426__shift["PEAK REGION SHIFT"]
    M426__synthesis["INVERSE FFT OVERLAP ADD"]
    M426__line["HEAD DELAY LINE"]
    M426__sweep(["HEAD SWEEP"])
    M426__heads["TWO READ HEADS"]
    M426__dry["DRY DELAY"]
    M426__mix(("MIX"))
    M426__post[/"DRIVE OUT AND TRIM"\]
    M426__output(["SHIFTED FLOW"])
    M426__input --> M426__rack
    M426__rack --> M426__pre
    M426__pre --> M426__in
    M426__in --> M426__way
    M426__way --> M426__frame
    M426__frame --> M426__analysis
    M426__analysis --> M426__shift
    M426__shift --> M426__synthesis
    M426__synthesis --> M426__mix
    M426__mix --> M426__post
    M426__post --> M426__output
    M426__way --> M426__line
    M426__line --> M426__heads
    M426__heads --> M426__mix
    M426__in --> M426__dry
    M426__dry --> M426__mix
    M426__rack --> M426__output
    M426__in --> M426__post
    M426__analysis -.-> M426__envelope
    M426__envelope -.-> M426__shift
    M426__ratio -.-> M426__shift
    M426__ratio -.-> M426__sweep
    M426__sweep -.-> M426__heads
```

| Block | Role | What it does | Parameters |
|---|---|---|---|
| RECEIVER | input | The source flow, 1 to 64 channels, read by the Tap racks worker (apps/racks) | – |
| RACK ON | switch | Audio pass-through (host: Audio Tap racks) | `racks/m426/on` |
| PRE GAIN AND DRIVE | gain | Host preamp: gain -20 to +40 dB, then soft clip tanh(k x)/tanh(k), k = drive/10 (Plugin-Core inserts/src/lib.rs) | `racks/m426/pre_gain_db` `racks/m426/pre_drive` |
| IN | switch | IN out: straight through | `racks/m426/insert` |
| PITCH RATIO | control | 2^((100 semitones + cents)/1200): -12 to +12 semitones, -100 to +100 cents | `racks/m426/semitones` `racks/m426/cents` |
| VOCODER OR HEADS | switch | LOW LAT picks the two read heads instead of the phase vocoder | `racks/m426/low_latency` |
| FRAME AND WINDOW | processor | 1024 sample frames every 256, periodic Hann | – |
| FFT ANALYSIS | processor | Magnitude and true frequency of each bin from the phase advance | – |
| SPECTRAL ENVELOPE | detector | Real cepstrum liftered at 1.2 ms; FORMANT divides it out and restores it at the new bin | `racks/m426/formant` |
| PEAK REGION SHIFT | processor | Moves each peak's lobe to ratio x its frequency; phases accumulated, locked to the peak | – |
| INVERSE FFT OVERLAP ADD | processor | Hann again, scaled 1/1.5; latency 1024 samples; ratio 1 without FORMANT is a straight delay | – |
| HEAD DELAY LINE | delay | Ring per channel for 0.5 to 20.5 ms | – |
| HEAD SWEEP | generator | Phase advancing by (1 - ratio) over a 20 ms sweep | – |
| TWO READ HEADS | processor | Half a sweep apart, linear interpolation, sine squared crossfade; 10.5 ms mean latency | – |
| DRY DELAY | delay | Input delayed by the latency of the chosen way | – |
| MIX | mixer | MIX x shifted + (1 - MIX) x delayed dry, 0 to 100 percent | `racks/m426/mix` |
| DRIVE OUT AND TRIM | gain | Host output stage: soft clip (drive 0 to 100 percent), then -20 to +20 dB (Plugin-Core inserts/src/lib.rs) | `racks/m426/out_drive` `racks/m426/out_db` |
| SHIFTED FLOW | output | The output flow of the module | – |
