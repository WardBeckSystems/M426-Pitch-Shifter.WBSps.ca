/*! Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca). */
/**
 * The face of the M426 Pitch Shifter (DSP (Digital Signal Processing) Modules Audit 2026-12-13, 2026|59, item 2.12; XTM (Ward-Beck XTM console) issue 135; was PIT-1):
 * moves a flow's pitch without changing its time, to disguise a protected source's voice in news or bring a sped-up
 * playback back to pitch. The DSP is the rust/ folder of this repository (wbs-pitch-shifter), the insert "M426" of
 * Ward-Beck-Plugin-Core, run by the Audio Tap (/api/racks); its output flow is `<source>.Shifted`.
 *
 *   `+12.50 ST`      the red screen: the shift, exact (SEMITONES + CENTS / 100)
 *   `LAT 21.3 MS`    the red screen (NO TAP without one): the latency it adds now (the done-when: "latency reported")
 *   SEMITONES        −12 … +12, the big knob (whole semitones)
 *   CENTS · MIX      −100 … +100 (fine) · 0 … 100 % wet (the dry is delayed to line up)
 *   FORMANT          the white key: keep the voice's formants (off for disguise: they move with the pitch)
 *   `LOW LAT`        the white key: the two read heads, about 10 milliseconds, in place of the vocoder (21
 *                    milliseconds; no FORMANT)
 *   the tape         the masking tape of the REVERB rack (click: write on it)
 *   IN               the red key: in / out (out: straight through, no latency)
 *
 * Why a separate file: each module face has its own file. Used by: XTM src/views/reverb-view.ts (REVERB rack 2).
 */

import type { InsertFace, Panel, Setting } from '../../src/modules/insert-rack';
import { keyName } from '../../src/modules/insert-kit';
import { dotName } from '../../src/views/xtm/lib/dot-name';
import { racks } from '../../src/audio/engine/racks';

/** The width of the panel and its centre line, millimetres; the left and right columns. Why: one module wide, as the M423K. */
const WIDTH = 55.49, CENTRE = WIDTH / 2, LEFT_COLUMN = 15, RIGHT_COLUMN = 40.5;

/** The M426 panel. Why: the faces are data (src/modules/insert-face.ts). */
const PANEL: Panel = {
  width: WIDTH, top: 196, bottom: 20,
  items: [
    { kind: 'html', key: 'shift', at: [CENTRE, 182], width: 52 },
    { kind: 'html', key: 'lat', at: [CENTRE, 172], width: 52 },
    { kind: 'knob', key: 'semitones', label: 'SEMITONES', at: [CENTRE, 146], diameter: 18, barrel: true, minimum: -12, maximum: 12, step: 1, unit: 'st', ticks: 25, scale: [[-12, '-12'], [-7, '-7'], [0, '0'], [7, '+7'], [12, '+12']] },
    { kind: 'text', at: [CENTRE, 125], text: 'SEMITONES', size: 2.4 },
    { kind: 'knob', key: 'cents', label: 'CENTS', at: [LEFT_COLUMN, 108], diameter: 12, minimum: -100, maximum: 100, step: 1, unit: 'cents', ticks: 5, scale: [[-100, '-100'], [0, '0'], [100, '+100']] },
    { kind: 'text', at: [LEFT_COLUMN, 94], text: 'CENTS', size: 2 },
    { kind: 'knob', key: 'mix', label: 'MIX', at: [RIGHT_COLUMN, 108], diameter: 12, minimum: 0, maximum: 100, step: 1, unit: '%', ticks: 5, scale: [[0, 'DRY'], [50, '50'], [100, 'WET']] },
    { kind: 'text', at: [RIGHT_COLUMN, 94], text: 'MIX %', size: 2 },
    { kind: 'push', key: 'formant', label: 'FORMANT (lit: the formants stay)', at: [LEFT_COLUMN, 82], diameter: 8, colour: 'white' },
    { kind: 'text', at: [LEFT_COLUMN, 75], text: 'FORMANT', size: 2 },
    { kind: 'push', key: 'low_latency', label: 'LOW LAT (lit: two read heads, about 10 ms)', at: [RIGHT_COLUMN, 82], diameter: 8, colour: 'white' },
    { kind: 'text', at: [RIGHT_COLUMN, 75], text: 'LOW LAT', size: 2 },
    // A piece of masking tape, as every module of the REVERB rack (user, 2026-12-10: "masking tape on each of these").
    { kind: 'html', key: 'tape', at: [CENTRE, 58], width: 44 },
    { kind: 'led', label: 'IN', at: [CENTRE, 42], colour: 'red', meter: 'lamp' },
    { kind: 'wire', from: [CENTRE, 42], to: [CENTRE, 33] },
    { kind: 'push', key: 'insert', label: 'IN (lit: shifting)', at: [CENTRE, 33], diameter: 9, colour: 'red' },
    // its short name letter over letter beside the key (user, 2026-12-13: every on key named as the `EQ / INS` of the M466)
    keyName('PTCH', [CENTRE, 33]),
  ],
};

/** Gives the shift as the screen shows it (`+12.50 ST`). Why: the knobs are coarse; the screen is exact. */
const shift = (semitones: number, cents: number) => {
  const totalShift = semitones + cents / 100;
  return `${totalShift > 0 ? '+' : totalShift < 0 ? '-' : ' '}${Math.abs(totalShift).toFixed(2)} ST`;
};
/** Gives the latency as the screen shows it (`LAT 21.3MS`): NO TAP without one, blank with no flow. */
const latencyText = (meters: Record<string, unknown> | null) => (typeof meters?.latency_ms === 'number' ? `LAT${meters.latency_ms.toFixed(1).padStart(5)}MS` : racks.online ? '' : 'NO TAP');

/** Makes an M426 face with id `id`. Why: the REVERB view puts ten in its second rack. */
export function m426(id: string, rackBreak = false): InsertFace {
  return {
    id, label: 'PITCH', groups: [], panel: PANEL, rackBreak,
    html: (settings: Record<string, Setting>) => ({
      shift: dotName(shift(+(settings.semitones ?? 0), +(settings.cents ?? 0)), 10, 'ps-dm'),
      lat: dotName('', 10, 'ps-dm').replace('<span class="dm-name', '<span data-ir-screen="lat" data-ir-cols="10" class="dm-name'),
    }),
    screens: (meters) => ({ lat: latencyText(meters) }),
  };
}
