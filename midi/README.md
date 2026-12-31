# MIDI 2.0 profile: Pitch-Shifter.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `midi2_profiles.py` of the site building tools; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## racks (bucket CONTROL, 19)

Profile `7D 00 00 13 01`. Resources: ResourceList, DeviceInfo, X-State, X-ParameterList, X-Blocks, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

The order is that of every control protocol of the Tap: the inputs, then the named parameters, then bare numbered controls.

### Inputs (source connected, signal state, level)

| Parameter | Kind |
|---|---|
| `inputs/racks/mN-read-N/source` | text |
| `inputs/racks/mN-read-N/state` | enum |
| `inputs/racks/mN-read-N/level_db` | number |

### Parameters

| Parameter | Kind |
|---|---|
| `racks/m426/cents` | number |
| `racks/m426/formant` | bool |
| `racks/m426/insert` | bool |
| `racks/m426/low_latency` | bool |
| `racks/m426/mix` | number |
| `racks/m426/on` | bool |
| `racks/m426/out_db` | number |
| `racks/m426/out_drive` | number |
| `racks/m426/pre_drive` | number |
| `racks/m426/pre_gain_db` | number |
| `racks/m426/semitones` | number |

An input reads `null` when nothing is connected, `connected` when the Tap does not measure it, `silent` or `active` when it does. A level is given only while the state is `active`.

A further copy of a rack module is `racks/<module>-<number>/...`, with the same parameters.
