# M426 Pitch Shifter

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M426 Pitch Shifter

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

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **M426 Pitch Shifter** | MOVES THE PITCH, KEEPS THE TIME | [#reverb-2](https://xtm.wbsps.ca/#reverb-2) | new module | [wbs-pitch-shifter](https://github.com/WardBeckSystems/M426-Pitch-Shifter.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

A pitch shifter for the Ward-Beck XTM and the Ward-Beck Audio Tap: it moves a flow's pitch up or down without changing
its time. On a broadcast job it **disguises a protected source's voice** in news, and brings a **sped-up playback back
to pitch**.

From the DSP Modules Audit of 2026-12-13 (2026|59), item 2.12
([XTM.WBSps.ca#135](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/135); was PIT-1); it stands in the XTM's
REVERB bucket 2 (EFFECTS ▸ REVERB).

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

### M426 Pitch Shifter

#### What it is for

The M426 moves the pitch of a sound up or down and does not change its speed. Use it to hide the voice of a source in the news, or to correct a recording that plays too fast.

#### How it works

The Audio Tap runs the M426 as an insert on one flow of 1 to 64 channels. The result goes into a new flow, named after the source with .Shifted at the end; the source flow does not change. SEMITONES and CENTS add up to the shift. The module needs time to work, and the screen shows it. The source in MIX % is late by the same time.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **RECEIVER** | In the drawer under the bottom screw. Selects the flow that the module takes. The drawer also shows the name of the output flow, which ends in .Shifted, and the level bars. The IN bars are above and the OUT bars are below, one bar for each channel. |
| 2 | **Shift screen** | Shows the whole shift in semitones, for example +12.50 ST. |
| 3 | **Delay screen** | Shows how late the output is, in ms. |
| 4 | **SEMITONES** | Sets the shift in steps of one semitone, from −12 to +12. It starts at 0. Twelve semitones are one octave. |
| 5 | **CENTS** | Sets a fine shift, from −100 to +100 hundredths of a semitone. It starts at 0. |
| 6 | **MIX %** | Sets the balance between the source and the shifted sound, from DRY to WET. It starts at WET. |
| 7 | **FORMANT** | The white key keeps the size of the voice while its pitch moves. It starts out. It does not work with LOW LAT in. |
| 8 | **LOW LAT** | The white key makes the module faster: about 10 ms in place of 21 ms at 48 kHz. It starts out. |
| 9 | **Masking tape** | A strip to write on. Click it to write, to colour it or to draw on it. |
| 10 | **IN lamp** | The red lamp lights while the module is in. |
| 11 | **PTCH** | The red key puts the module in or out. It starts in. When it is out, the sound goes straight through. |

#### How to hide the voice of a source

1. Push the bottom screw, pick the source at RECEIVER, then push the screw again.
2. Push PTCH until the IN lamp lights.
3. Push FORMANT out and set MIX % to WET.
4. Turn SEMITONES to −4 or lower.
5. At an M470W, pick the .Shifted flow at HEADPHONE and push LISTEN.
6. Ask a person who knows the voice to listen.

**Result:** The words are clear, but the person does not know the voice.

#### How to correct a recording that plays 4 % too fast

1. Turn SEMITONES to −1.
2. Turn CENTS to +32.
3. Look that the screen shows −0.68 ST.

**Result:** The recording has its true pitch, and its speed stays.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| FORMANT does nothing. | LOW LAT is in. | Push LOW LAT out. |
| The voice is late against the picture. | The module needs 21 ms to work. | Push LOW LAT in, or delay the picture. |
| You hear two voices. | MIX % is not at WET. | Turn MIX % to WET. |
| The face is dark and nothing moves. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap. |

#### Good to know

- A pitch shift can be turned back by another person. For a source in danger, use a different voice.
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the M426 Pitch Shifter" height="560">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: REVERB in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number M426 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#reverb-2](https://xtm.wbsps.ca/#reverb-2). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

1. PUSH the bottom screw.
2. PICK the source at RECEIVER.
3. PUSH the screw again to close it.
4. TURN SEMITONES to move the pitch.
5. TURN CENTS for a fine change.
6. PUSH FORMANT to keep the voice's size.
7. LISTEN to the .Shifted flow at an M470W.
<!-- /made:use -->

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

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| M426 | in | any MXL flow (RECEIVER) | 1 … 64 | the rate of the flow |
| M426 | out | `wbs-rack-m426`, named `<source>.Shifted` | as the input | as the input |

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `racks/m426/semitones` is `GetRacksM426Semitones` and `SetRacksM426Semitones`; by OSC, the address `/racks/m426/semitones`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. A second copy has the id `M426.2`, and so on.

**`GET /api/racks`** gives each insert that runs: `{ "modules": […], "racks": { "<id>": { … } }, "max_channels": 64 }`. One entry of `racks`:

```json
{
  "id": "M426",
  "module": "M426",
  "on": true,
  "source": "wbs-flow-ref-tone",
  "source_label": "Ward-Beck POD-33 Precision Tone Flow (Float32 5.1)",
  "keyed": false,
  "key": "",
  "key_label": "",
  "key_dbfs": [],
  "key_db": 0,
  "channels": 6,
  "rate": 48000,
  "settings": {
    "insert": true,
    "semitones": 0,
    "cents": 0,
    "formant": false,
    "low_latency": false,
    "mix": 100,
    "pre_gain_db": 0,
    "pre_drive": 0,
    "…": "2 more keys"
  },
  "…": "7 more keys",
  "in_dbfs": ["…"],
  "out_dbfs": ["…"]
}
```

**`POST /api/racks`** changes one module. The answer is its entry of `racks`.

```sh
curl -s localhost:8467/api/racks -d '{"id":"M426","source":"wbs-flow-ref-tone"}'   # the source
curl -s localhost:8467/api/racks -d '{"id":"M426","settings":{"semitones":0}}'
curl -s localhost:8467/api/racks -d '{"id":"M426","on":false}'   # out: straight through
```
<!-- /made:api -->

## Parameters

<!-- made:params -->
| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `racks/m426/on` | M426 · IN | bool | true, false | – | – | get, set |
| `racks/m426/insert` | M426 · INSERT | bool | true, false | – | – | get, set |
| `racks/m426/semitones` | M426 · SEMITONES | number | −12 … 12 | st | 1 | get, set |
| `racks/m426/cents` | M426 · CENTS | number | −100 … 100 | cents | 1 | get, set |
| `racks/m426/formant` | M426 · FORMANT | bool | true, false | – | – | get, set |
| `racks/m426/low_latency` | M426 · LOW LAT | bool | true, false | – | – | get, set |
| `racks/m426/mix` | M426 · MIX | number | 0 … 100 | % | 1 | get, set |
| `racks/m426/pre_gain_db` | M426 · PRE GAIN | number | −20 … 40 | dB | 0.5 | get, set |
| `racks/m426/pre_drive` | M426 · PRE DRIVE | number | 0 … 100 | % | 1 | get, set |
| `racks/m426/out_drive` | M426 · OUT DRIVE | number | 0 … 100 | % | 1 | get, set |
| `racks/m426/out_db` | M426 · OUT | number | −20 … 20 | dB | 0.5 | get, set |

The same names, without `racks/<id>/`, are the keys of `settings` in `POST /api/racks` (`on` is beside them). A range that is not here is not stated by the registry; the DSP refuses a value that is out of its range and says why.

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-pitch-shifter`](https://github.com/WardBeckSystems/M426-Pitch-Shifter.WBSps.ca/tree/main/rust/src). `M426::latency` gives the latency. Latency: 1024 samples (21.3 milliseconds at 48 kilohertz). Latency: 0.5 milliseconds + half the sweep (10.5 milliseconds), on average.

| Public item | What it does |
|---|---|
| `const SEMITONES: (f32, f32) = (-12.0, 12.0)` | The range of SEMITONES. |
| `const CENTS: (f32, f32) = (-100.0, 100.0)` | The range of CENTS, hundredths of a semitone. |
| `const MIX: (f32, f32) = (0.0, 100.0)` | The range of MIX, percent: 0 dry, 100 wet. |
| `const FRAME: usize = 1024` | The vocoder's frame, samples. |
| `const HOP: usize = 256` | The samples from one frame to the next. |
| `fn ratio_of(semitones: f32, cents: f32) -> f64` | Gives the pitch ratio of `semitones` and `cents`. |
| `struct M426` | The M426 Pitch Shifter: SEMITONES, CENTS, FORMANT, `LOW LAT`, MIX, IN. |
| `fn new() -> M426` (`M426`) | In, 0 semitones, 0 cents, FORMANT off, the vocoder, MIX 100 %. |
| `fn ratio(&self) -> f64` (`M426`) | The pitch ratio now (+12 semitones = 2.0). |
| `fn latency(&self, rate: u32) -> usize` (`M426`) | The latency in samples at `rate`: the vocoder's frame, or the heads' mean delay. |
| `fn process(&mut self, sample_rate: u32, channels: &mut [&mut [f32]])` (`M426`) | Shifts `channels` in place (planar). |
| `fn settings(&self) -> Value` (`M426`) | The controls as JSON (JavaScript Object Notation); the keys are the insert's wire names. |
| `fn set(&mut self, controls: &Map<String, Value>) -> Result<(), String>` (`M426`) | Changes the controls named in `controls`, each checked; nothing changes when one is wrong. |
| `fn meters(&self) -> Value` (`M426`) | The meters: IN lamp, the ratio, the shift in cents, the latency (milliseconds, at the last rate), and whether FORMANT works now (not in `LOW LAT`). |

Insert id: `M426`, in the list `MODULES` of [`wbs-inserts`](https://github.com/WardBeckSystems/Ward-Beck-Plugin-Core/tree/main/inserts). Each one has the same hooks there (`Dsp`): `process`, `settings`, `set`, `meters`. Its meters: `lamp`, `ratio`, `shift_cents`, `latency_ms`, `latency_samples`, `formant`.

### Face

| Export | File | What it is |
|---|---|---|
| `m426(id, rackBreak)` | [web/M426.ts](web/M426.ts) | Makes an M426 face with id `id`. |

The bucket shell of the XTM (`src/modules/insert-rack.ts`) draws the panel and puts `data-ir-mod="<id>"` and `data-ir-key="<setting>"` on each control. The settings on this face: `semitones`, `cents`, `mix`, `formant`, `low_latency`, `insert`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-ir-cols`, `data-ir-screen`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
In `Cargo.toml`:

```toml
[dependencies]
wbs-pitch-shifter = { git = "https://github.com/WardBeckSystems/M426-Pitch-Shifter.WBSps.ca" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
//! The M426 Pitch Shifter in a program of your own: make it, set it, give it a block of audio.

use serde_json::json;

fn main() -> Result<(), String> {
    let mut shifter = wbs_pitch_shifter::M426::new();
    // four semitones down, the formants move too: a disguised voice
    shifter.set(json!({"semitones": -4, "formant": false}).as_object().unwrap())?;
    // one block of 256 samples at 48 kHz, stereo: one slice for each channel, changed in place
    let (mut left, mut right) = (vec![0.1f32; 256], vec![0.1f32; 256]);
    shifter.process(48_000, &mut [&mut left, &mut right]);
    println!("latency: {} samples", shifter.latency(48_000));
    println!("meters: {}", shifter.meters());
    Ok(())
}
```

Build and test:

```sh
cargo test --manifest-path rust/Cargo.toml
cargo run --manifest-path rust/Cargo.toml --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a crate**: `wbs-pitch-shifter` depends on no host. Add the Cargo line above to any Rust program.
- **As an insert**: `M426` is an id of [`wbs-inserts`](https://github.com/WardBeckSystems/Ward-Beck-Plugin-Core/tree/main/inserts). The Audio Tap runs it on any flow (`/api/racks`), and the same DSP runs in a browser as WebAssembly ([`web-dsp`](https://github.com/WardBeckSystems/Ward-Beck-Plugin-Core/tree/main/web-dsp)).
- **As a face**: the XTM mounts this repo as `Pitch-Shifter.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/views/reverb-view.ts`):

  ```ts
  import { m426 } from '../../Pitch-Shifter.WBSps.ca/web/M426';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

Use one `M426` for each flow: it keeps the frames and the lines of all the channels of that flow, at most 64. `process`
works in place, on blocks of any length. A new sample rate or channel count starts again from silence. Ask `latency(rate)`
for the delay in samples, and delay the other flows by the same amount to keep them in step.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs Pitch-Shifter.WBSps.ca
```
<!-- /made:test -->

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

## Layout

- `rust/`: the DSP, crate `wbs-pitch-shifter` (its own workspace). Ward-Beck-Plugin-Core's inserts take it by git URL
  as the insert `M426`; the Audio Tap runs it in its buckets (`/api/racks`, ids `M426` … `M426.10`, output
  `<source>.Shifted`).
- `rust/examples/use_it.rs`: the DSP in a program of your own.
- `web/M426.ts`: the face, for the XTM's REVERB bucket (`src/views/reverb-view.ts` in the XTM).
- [module.json](module.json): the card of the module: its number, its engine and its guide.
- [TEST.md](TEST.md), [test/module-test.json](test/module-test.json): the tests.

## More API (application programming interface) facts

The fields of a `POST /api/racks` body:

| Field | Meaning |
|---|---|
| `id` | The module: `M426`, `M426.2` and so on |
| `source` | The MXL (Media eXchange Layer) flow that the module takes |
| `on` | `false`: the input goes straight through |
| `settings` | An object with the keys of [Parameters](#parameters), such as `semitones` |

The Tap also takes a change as a URL (Uniform Resource Locator):

```sh
curl -s 'localhost:8467/api/racks/M426?on=true&semitones=-4&formant=false'
```

`GET /api/racks/flows` lists the flows.

## MIDI 2.0

The profile is a draft: [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json). MIDI means Musical
Instrument Digital Interface. The profile now lists the parameters of each insert of the Tap, not only this module.
The parameters of this module start with `racks/m426`.

## Install

This module is part of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap). You do not
install it alone.

1. Install the Tap. On Linux:

   ```sh
   curl -LO https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap/releases/latest/download/ward-beck-audio-tap-linux.tar.gz
   tar xzf ward-beck-audio-tap-linux.tar.gz
   cd ward-beck-audio-tap-linux
   bash install.sh
   ```

2. Or build the Tap from source:

   ```sh
   git clone --recursive https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
   linux/run.sh       # build and run
   linux/install.sh   # install your build as a user service
   ```

3. Make sure that the Tap answers: `curl -s localhost:8467/api/racks`.
4. Open <https://xtm.wbsps.ca>. The face is part of the XTM.

The Linux build is the proven build. The Windows and macOS builds are developer previews. The DSP (Digital Signal Processing) crate comes into the
Tap through the inserts of Ward-Beck-Plugin-Core.

## Licence

Apache License 2.0. Copyright (c) 2016 Tony Kuzub, contributor and maintainer. Ward-Beck Systems is a trademark.
