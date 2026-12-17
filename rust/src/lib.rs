// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! M426, the Pitch Shifter: moves the pitch of a flow up or down without changing its time. On a broadcast job it
//! disguises a protected source's voice in news, and brings a sped-up playback back to pitch.
//!
//! DSP Modules Audit 2026-12-13 (2026|59), item 2.12, XTM.WBSps.ca#135 (was PIT-1; user, 2026-12-13: "use WBS
//! catalogue model numbers", "each deserves its own repo"). This repo's DSP, wrapped as an insert by
//! Ward-Beck-Plugin-Core (`inserts/src/repo_modules.rs`) and run by the Audio Tap's racks; the face stands in the
//! XTM's REVERB bucket 2 (EFFECTS ▸ REVERB).
//!
//! The controls: SEMITONES −12 … +12, CENTS −100 … +100 (fine), FORMANT (keep the voice's formants where they were:
//! the pitch moves, the "size" of the voice does not; off, for voice disguise, the formants move with it), LOW LAT
//! (the two read heads instead of the vocoder), MIX (0 … 100 % wet; the dry is delayed by the same latency, so the two
//! line up), IN.
//!
//! Two ways to shift:
//!
//! 1. The phase vocoder (default). Frames of 1024 samples, a hop of 256 (four-fold overlap, the M466S frame of
//!    Ward-Beck-Plugin-Core `inserts/src/m466s.rs`), Hann in and out. Each bin's true frequency comes from the phase
//!    advance between frames; bin k moves to bin round(k × ratio) with its frequency × ratio, and the phases are
//!    built again by adding up those frequencies. A steady tone comes out at exactly ratio × its frequency.
//!    FORMANT: the spectral envelope (the real cepstrum, liftered at 1.2 ms) is divided out before the move and the
//!    envelope at the new place multiplied back. Latency: 1024 samples (21.3 ms at 48 kHz).
//! 2. LOW LAT: two read heads on a 20 ms delay line, each reading at ratio × the speed of the line, half a sweep
//!    apart, crossfaded sin² / cos² so one is always quiet where it jumps. Latency: 0.5 ms + half the sweep (10.5 ms),
//!    on average. No FORMANT (it shifts the samples, not the spectrum).
//!
//! SEMITONES 0 and CENTS 0 without FORMANT: a straight delay of the same latency (no vocoder colour).

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use serde_json::{json, Map, Value};
use std::f64::consts::PI;
use std::sync::Arc;

// The ranges of the controls (lowest, highest). Why: `set` checks each against them, and the face draws them.
/// The range of SEMITONES.
pub const SEMITONES: (f32, f32) = (-12.0, 12.0);
/// The range of CENTS, hundredths of a semitone.
pub const CENTS: (f32, f32) = (-100.0, 100.0);
/// The range of MIX, %: 0 dry, 100 wet.
pub const MIX: (f32, f32) = (0.0, 100.0);
/// The vocoder's frame, samples. Why: the M466S frame (four-fold overlap); 21.3 ms at 48 kHz is short enough for a
/// voice on air, and 47 Hz bins still resolve a low voice's harmonics.
pub const FRAME: usize = 1024;
/// The samples from one frame to the next.
pub const HOP: usize = 256;
/// The read heads' sweep and their shortest delay, ms. Why: 20 ms is longer than a voice's pitch period (so a head
/// holds whole periods) and short enough that the latency stays about 10 ms.
const SWEEP_MS: f64 = 20.0;
const MIN_MS: f64 = 0.5;
/// The longest channel count. Why: the rack's flows carry 1 … 64 channels.
const MAX_CH: usize = 64;

/// Why: a flag setting, checked (the insert grammar of Ward-Beck-Plugin-Core).
fn flag(k: &str, v: &Value) -> Result<bool, String> {
    v.as_bool().ok_or_else(|| format!("{k} must be true or false"))
}

/// Why: a number setting, checked against the panel's range.
fn num(k: &str, v: &Value, (lo, hi): (f32, f32)) -> Result<f32, String> {
    let x = v.as_f64().ok_or_else(|| format!("{k} must be a number"))? as f32;
    if !(lo..=hi).contains(&x) {
        return Err(format!("{k} must be {lo} … {hi}"));
    }
    Ok(x)
}

/// Gives the pitch ratio of `semitones` and `cents`. Why: one place for the law (+12 = 2.0).
pub fn ratio_of(semitones: f32, cents: f32) -> f64 {
    2f64.powf((semitones as f64 * 100.0 + cents as f64) / 1200.0)
}

/// Wraps a phase into −π … π. Why: the vocoder compares phase advances.
#[inline]
fn wrap(x: f64) -> f64 {
    let t = 2.0 * PI;
    x - t * ((x + PI) / t).floor()
}

/// The FFTs and windows that every channel shares. Why: planned once (rustfft plans are the costly part).
struct Plan {
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    win: Vec<f32>,
    scratch: Vec<Complex32>,
}

impl Plan {
    fn new() -> Plan {
        let mut p = FftPlanner::<f32>::new();
        let fwd = p.plan_fft_forward(FRAME);
        let inv = p.plan_fft_inverse(FRAME);
        let len = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());
        // periodic Hann: in and out, four-fold overlap sums w² to 1.5
        let win = (0..FRAME).map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / FRAME as f64).cos()) as f32).collect();
        Plan { fwd, inv, win, scratch: vec![Complex32::default(); len] }
    }
}

/// One channel of the phase vocoder. Why: each channel keeps its own frames and phases.
struct Voice {
    /// the last FRAME input samples; `fill` new ones since the last frame
    inp: Vec<f32>,
    fill: usize,
    /// the output of the last frame (HOP samples) and the overlap-add sum
    out: Vec<f32>,
    acc: Vec<f32>,
    last_phase: Vec<f64>,
    sum_phase: Vec<f64>,
    buf: Vec<Complex32>,
    cep: Vec<Complex32>,
    mag: Vec<f32>,
    freq: Vec<f64>,
    env: Vec<f32>,
    /// the frame's spectrum, the shifted one, and its peaks
    ana: Vec<Complex32>,
    syn: Vec<Complex32>,
    peaks: Vec<usize>,
}

impl Voice {
    fn new() -> Voice {
        let bins = FRAME / 2 + 1;
        Voice {
            inp: vec![0.0; FRAME],
            fill: 0,
            out: vec![0.0; HOP],
            acc: vec![0.0; FRAME],
            last_phase: vec![0.0; bins],
            sum_phase: vec![0.0; bins],
            buf: vec![Complex32::default(); FRAME],
            cep: vec![Complex32::default(); FRAME],
            mag: vec![0.0; bins],
            freq: vec![0.0; bins],
            env: vec![1.0; bins],
            ana: vec![Complex32::default(); bins],
            syn: vec![Complex32::default(); bins],
            peaks: Vec::with_capacity(bins),
        }
    }

    /// Takes one sample in and gives one out (FRAME samples later). Why: the frame runs every HOP samples.
    #[inline]
    fn tick(&mut self, x: f32, plan: &mut Plan, ratio: f64, formant: bool, rate: f64, straight: bool) -> f32 {
        let y = self.out[self.fill];
        self.inp[FRAME - HOP + self.fill] = x;
        self.fill += 1;
        if self.fill == HOP {
            self.fill = 0;
            if straight {
                // a straight delay of FRAME: the next HOP out are the oldest HOP in
                self.out.copy_from_slice(&self.inp[..HOP]);
                self.acc.iter_mut().for_each(|a| *a = 0.0);
            } else {
                self.frame(plan, ratio, formant, rate);
            }
            self.inp.copy_within(HOP.., 0);
        }
        y
    }

    /// Fills `env` with the spectral envelope of `mag`: the real cepstrum, liftered (only quefrencies under 1.2 ms
    /// kept). Why: FORMANT keeps the envelope where it was while the harmonics move.
    fn envelope(&mut self, plan: &mut Plan, rate: f64) {
        let bins = FRAME / 2 + 1;
        for k in 0..FRAME {
            let m = self.mag[if k < bins { k } else { FRAME - k }];
            self.cep[k] = Complex32::new((m + 1e-9).ln(), 0.0);
        }
        plan.inv.process_with_scratch(&mut self.cep, &mut plan.scratch);
        let q = ((0.0012 * rate) as usize).clamp(8, FRAME / 4);
        for k in 0..FRAME {
            let keep = k < q || k > FRAME - q;
            self.cep[k] = if keep { self.cep[k] / FRAME as f32 } else { Complex32::default() };
        }
        plan.fwd.process_with_scratch(&mut self.cep, &mut plan.scratch);
        for k in 0..bins {
            self.env[k] = self.cep[k].re.exp().max(1e-9);
        }
    }

    /// One vocoder frame: analysis, the move of each peak's region to ratio × the peak's frequency, synthesis,
    /// overlap-add.
    ///
    /// Why regions, not bins (the phase-locked vocoder): a bin-by-bin move to round(k × ratio) leaves gaps between the
    /// moved bins and loses level (−4.5 dB at +12); moving the whole lobe around each peak keeps its shape, its level
    /// and the phases of its bins to one another (less phasiness on a voice).
    fn frame(&mut self, plan: &mut Plan, ratio: f64, formant: bool, rate: f64) {
        let bins = FRAME / 2 + 1;
        for k in 0..FRAME {
            self.buf[k] = Complex32::new(self.inp[k] * plan.win[k], 0.0);
        }
        plan.fwd.process_with_scratch(&mut self.buf, &mut plan.scratch);
        let expect = 2.0 * PI * HOP as f64 / FRAME as f64;
        let mut top = 0f32;
        for k in 0..bins {
            let c = self.buf[k];
            self.ana[k] = c;
            let ph = c.im.atan2(c.re) as f64;
            let d = wrap(ph - self.last_phase[k] - k as f64 * expect);
            self.last_phase[k] = ph;
            self.mag[k] = c.norm();
            top = top.max(self.mag[k]);
            // the true frequency, in bins
            self.freq[k] = k as f64 + d / expect;
        }
        if formant {
            self.envelope(plan, rate);
        }
        // the peaks: local maxima above −90 dB of the frame's largest
        self.peaks.clear();
        let floor = top * 3e-5;
        for k in 1..bins - 1 {
            if self.mag[k] > floor && self.mag[k] > self.mag[k - 1] && self.mag[k] >= self.mag[k + 1] {
                self.peaks.push(k);
            }
        }
        self.syn.iter_mut().for_each(|c| *c = Complex32::default());
        for (i, &p) in self.peaks.iter().enumerate() {
            // the region: from the lowest bin between this peak and the one before to the lowest after
            let lo = if i == 0 { 0 } else { (self.peaks[i - 1]..p).min_by(|a, b| self.mag[*a].total_cmp(&self.mag[*b])).unwrap_or(p) + 1 };
            let hi = if i + 1 == self.peaks.len() { bins - 1 } else { (p..self.peaks[i + 1]).min_by(|a, b| self.mag[*a].total_cmp(&self.mag[*b])).unwrap_or(p) };
            let target = self.freq[p] * ratio;
            let shift = (target - self.freq[p]).round() as isize;
            let jp = p as isize + shift;
            if jp <= 0 || jp >= bins as isize - 1 {
                continue;
            }
            // the peak's new phase: its last synthesized phase advanced at the new frequency; the region turns with it
            let ph = wrap(self.sum_phase[jp as usize] + target * expect);
            let pa = self.ana[p].im.atan2(self.ana[p].re) as f64;
            let rot = (ph - pa) as f32;
            let turn = Complex32::new(rot.cos(), rot.sin());
            for k in lo..=hi {
                let j = k as isize + shift;
                if j < 0 || j >= bins as isize {
                    continue;
                }
                let j = j as usize;
                let gain = if formant { self.env[j] / self.env[k] } else { 1.0 };
                self.syn[j] += self.ana[k] * turn * gain;
            }
        }
        for j in 0..bins {
            let c = self.syn[j];
            self.sum_phase[j] = c.im.atan2(c.re) as f64;
            self.buf[j] = c;
        }
        // a real signal: the upper half mirrors the lower
        self.buf[0].im = 0.0;
        self.buf[FRAME / 2].im = 0.0;
        for j in bins..FRAME {
            self.buf[j] = self.buf[FRAME - j].conj();
        }
        plan.inv.process_with_scratch(&mut self.buf, &mut plan.scratch);
        let scale = 1.0 / (FRAME as f32 * 1.5);
        for k in 0..FRAME {
            self.acc[k] += self.buf[k].re * plan.win[k] * scale;
        }
        self.out.copy_from_slice(&self.acc[..HOP]);
        self.acc.copy_within(HOP.., 0);
        self.acc[FRAME - HOP..].iter_mut().for_each(|a| *a = 0.0);
    }
}

/// One channel of the two read heads (LOW LAT). Why: each channel keeps its own line; the heads' sweep is shared.
struct Heads {
    line: Vec<f32>,
    at: usize,
}

impl Heads {
    /// Reads the line `d` samples back, between samples. Why: the heads' delay is not a whole number.
    #[inline]
    fn read(&self, d: f64) -> f32 {
        let n = self.line.len();
        let i = d.floor() as usize;
        let f = (d - i as f64) as f32;
        let a = self.line[(self.at + n - i) % n];
        let b = self.line[(self.at + 2 * n - i - 1) % n];
        a + (b - a) * f
    }
}

/// The M426 Pitch Shifter: SEMITONES, CENTS, FORMANT, LOW LAT, MIX, IN.
pub struct M426 {
    insert: bool,
    semitones: f32,
    cents: f32,
    formant: bool,
    low_latency: bool,
    mix: f32,
    shape: (u32, usize),
    plan: Option<Plan>,
    voices: Vec<Voice>,
    heads: Vec<Heads>,
    /// the heads' place in their sweep, 0 … 1
    sweep: f64,
    /// the dry signal, delayed by the latency
    dry: Vec<Vec<f32>>,
    dry_at: usize,
    rate: u32,
}

impl Default for M426 {
    fn default() -> M426 {
        M426::new()
    }
}

impl M426 {
    /// In, 0 semitones, 0 cents, FORMANT off, the vocoder, MIX 100 %.
    pub fn new() -> M426 {
        M426 {
            insert: true,
            semitones: 0.0,
            cents: 0.0,
            formant: false,
            low_latency: false,
            mix: 100.0,
            shape: (0, 0),
            plan: None,
            voices: Vec::new(),
            heads: Vec::new(),
            sweep: 0.0,
            dry: Vec::new(),
            dry_at: 0,
            rate: 48_000,
        }
    }

    /// The pitch ratio now (+12 semitones = 2.0).
    pub fn ratio(&self) -> f64 {
        ratio_of(self.semitones, self.cents)
    }

    /// The latency in samples at `rate`: the vocoder's frame, or the heads' mean delay. Why: reported (the done-when),
    /// and the dry of MIX is delayed by it.
    pub fn latency(&self, rate: u32) -> usize {
        if self.low_latency {
            ((MIN_MS + SWEEP_MS / 2.0) * rate as f64 / 1000.0).round() as usize
        } else {
            FRAME
        }
    }

    /// Makes the state again when the rate or the channel count changed. Why: `process` must not allocate in the
    /// steady state; a new source is rare.
    fn shape(&mut self, rate: u32, chans: usize) {
        if (rate, chans) == self.shape {
            return;
        }
        self.shape = (rate, chans);
        self.rate = rate;
        if self.plan.is_none() {
            self.plan = Some(Plan::new());
        }
        self.voices = (0..chans).map(|_| Voice::new()).collect();
        let line = (((MIN_MS + SWEEP_MS) * rate as f64 / 1000.0) as usize + 4).next_power_of_two();
        self.heads = (0..chans).map(|_| Heads { line: vec![0.0; line], at: 0 }).collect();
        let dry = (FRAME.max(line) + 2).next_power_of_two();
        self.dry = vec![vec![0.0; dry]; chans];
        self.dry_at = 0;
        self.sweep = 0.0;
    }

    /// Shifts `chans` in place (planar). No allocation in the steady state.
    pub fn process(&mut self, sample_rate: u32, chans: &mut [&mut [f32]]) {
        if sample_rate == 0 || chans.is_empty() || !self.insert {
            return;
        }
        let used = chans.len().min(MAX_CH);
        let chans = &mut chans[..used];
        self.shape(sample_rate, chans.len());
        let ratio = self.ratio();
        let rate = sample_rate as f64;
        let straight = !self.formant && (ratio - 1.0).abs() < 1e-9;
        let lat = self.latency(sample_rate);
        let wet = self.mix / 100.0;
        let frames = chans.iter().map(|c| c.len()).min().unwrap_or(0);
        let sweep_n = SWEEP_MS * rate / 1000.0;
        let min_n = MIN_MS * rate / 1000.0;
        let plan = self.plan.as_mut().expect("planned in shape");
        let dlen = self.dry.first().map_or(1, |d| d.len());
        for i in 0..frames {
            // the heads' sweep: the delay falls by (ratio − 1) each sample (it rises for a ratio under 1)
            let (pa, pb) = if self.low_latency {
                self.sweep = (self.sweep + (1.0 - ratio) / sweep_n).rem_euclid(1.0);
                (self.sweep, (self.sweep + 0.5) % 1.0)
            } else {
                (0.0, 0.0)
            };
            for (c, ch) in chans.iter_mut().enumerate() {
                let x = ch[i];
                let shifted = if self.low_latency {
                    let h = &mut self.heads[c];
                    h.at = (h.at + 1) % h.line.len();
                    h.line[h.at] = x;
                    let ga = (PI * pa).sin().powi(2) as f32;
                    if straight {
                        h.read(lat as f64)
                    } else {
                        ga * h.read(min_n + pa * sweep_n) + (1.0 - ga) * h.read(min_n + pb * sweep_n)
                    }
                } else {
                    self.voices[c].tick(x, plan, ratio, self.formant, rate, straight)
                };
                let d = &mut self.dry[c];
                d[self.dry_at] = x;
                let dry = d[(self.dry_at + dlen - lat) % dlen];
                ch[i] = wet * shifted + (1.0 - wet) * dry;
            }
            self.dry_at = (self.dry_at + 1) % dlen;
        }
    }

    /// The controls as JSON. Why: the face and the API read them.
    pub fn settings(&self) -> Value {
        json!({"insert": self.insert, "semitones": self.semitones, "cents": self.cents, "formant": self.formant, "low_latency": self.low_latency, "mix": self.mix})
    }

    /// Changes the controls named in `c`, each checked; nothing changes when one is wrong. Why: the insert grammar.
    pub fn set(&mut self, c: &Map<String, Value>) -> Result<(), String> {
        let mut v = (self.insert, self.semitones, self.cents, self.formant, self.low_latency, self.mix);
        for (k, x) in c {
            match k.as_str() {
                "insert" => v.0 = flag(k, x)?,
                "semitones" => v.1 = num(k, x, SEMITONES)?.round(),
                "cents" => v.2 = num(k, x, CENTS)?,
                "formant" => v.3 = flag(k, x)?,
                "low_latency" => v.4 = flag(k, x)?,
                "mix" => v.5 = num(k, x, MIX)?,
                _ => return Err(format!("M426 has no control {k}")),
            }
        }
        (self.insert, self.semitones, self.cents, self.formant, self.low_latency, self.mix) = v;
        Ok(())
    }

    /// The meters: IN lamp, the ratio, the shift in cents, the latency (ms, at the last rate), and whether FORMANT
    /// works now (not in LOW LAT). Why: the face shows the latency (the done-when: "latency reported").
    pub fn meters(&self) -> Value {
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        json!({
            "lamp": self.insert,
            "ratio": (self.ratio() * 10_000.0).round() / 10_000.0,
            "shift_cents": (self.semitones * 100.0 + self.cents).round(),
            "latency_ms": if self.insert { r2(self.latency(self.rate) as f64 * 1000.0 / self.rate as f64) } else { 0.0 },
            "latency_samples": if self.insert { self.latency(self.rate) } else { 0 },
            "formant": self.insert && self.formant && !self.low_latency,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Runs `m` over `x` (mono) in 256-frame blocks, the way a host gives them.
    fn run(m: &mut M426, x: &[f32]) -> Vec<f32> {
        let mut y = x.to_vec();
        for b in y.chunks_mut(256) {
            m.process(RATE, &mut [b]);
        }
        y
    }

    fn sine(hz: f64, secs: f64, amp: f32) -> Vec<f32> {
        (0..(secs * RATE as f64) as usize).map(|i| amp * (2.0 * PI * hz * i as f64 / RATE as f64).sin() as f32).collect()
    }

    /// The frequency of `y`, by its rising zero crossings (between samples): whole periods over the time they take.
    fn freq(y: &[f32]) -> f64 {
        let mut first = None;
        let mut last = 0.0;
        let mut n = 0usize;
        for i in 1..y.len() {
            if y[i - 1] < 0.0 && y[i] >= 0.0 {
                let t = (i - 1) as f64 + (-y[i - 1] / (y[i] - y[i - 1])) as f64;
                if first.is_none() {
                    first = Some(t);
                } else {
                    n += 1;
                }
                last = t;
            }
        }
        n as f64 * RATE as f64 / (last - first.unwrap())
    }

    /// The RMS of `y`.
    fn rms(y: &[f32]) -> f64 {
        (y.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / y.len() as f64).sqrt()
    }

    fn with(c: Value) -> M426 {
        let mut m = M426::new();
        m.set(c.as_object().unwrap()).unwrap();
        m
    }

    /// The done-when of XTM.WBSps.ca#135: a 1 kHz sine shifted +12 semitones reads 2 kHz ± 1 Hz.
    #[test]
    fn plus_12_semitones_reads_2_khz() {
        let mut m = with(json!({"semitones": 12.0}));
        let y = run(&mut m, &sine(1000.0, 2.0, 0.5));
        let f = freq(&y[RATE as usize / 4..]);
        eprintln!("+12 semitones: {f:.3} Hz");
        assert!((f - 2000.0).abs() <= 1.0, "+12 read {f:.3} Hz");
        // the level is kept (a sine of 0.5 has an RMS of 0.354)
        let r = rms(&y[RATE as usize / 4..]);
        assert!((r - 0.3536).abs() < 0.03, "RMS {r:.4}");
    }

    /// −12 reads 500 Hz, +1 semitone + 50 cents reads 1000 × 2^(150/1200), each ± 1 Hz.
    #[test]
    fn other_shifts_read_their_frequency() {
        for (st, ct, want) in [(-12.0, 0.0, 500.0), (1.0, 50.0, 1000.0 * 2f64.powf(150.0 / 1200.0)), (7.0, 0.0, 1000.0 * 2f64.powf(7.0 / 12.0)), (0.0, -100.0, 1000.0 * 2f64.powf(-1.0 / 12.0))] {
            let mut m = with(json!({"semitones": st, "cents": ct}));
            let y = run(&mut m, &sine(1000.0, 2.0, 0.5));
            let f = freq(&y[RATE as usize / 4..]);
            assert!((f - want).abs() <= 1.0, "{st} st {ct} ct read {f:.3}, want {want:.3}");
        }
    }

    /// FORMANT keep holds a voice's envelope: a buzz (120 Hz harmonics) through one resonance at 1 kHz, shifted
    /// +7: with FORMANT the strongest region stays near 1 kHz; without, it moves up by about 1.5.
    #[test]
    fn formant_keep_holds_the_resonance() {
        // a 120 Hz pulse train through a two-pole resonance at 1 kHz
        let n = 2 * RATE as usize;
        let (r, w) = (0.995f64, 2.0 * PI * 1000.0 / RATE as f64);
        let (a1, a2) = (-2.0 * r * w.cos(), r * r);
        let (mut y1, mut y2) = (0.0f64, 0.0f64);
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let p = if i % 400 == 0 { 1.0 } else { 0.0 };
                let y = p - a1 * y1 - a2 * y2;
                y2 = y1;
                y1 = y;
                (y * 0.01) as f32
            })
            .collect();
        // the centre of the loudest third-octave band (300 Hz … 4 kHz, in 1/24-octave steps): the envelope's peak, not
        // one harmonic
        let peak = |y: &[f32]| -> f64 {
            let seg = &y[RATE as usize / 2..];
            let n = seg.len().next_power_of_two();
            let mut b: Vec<Complex32> = (0..n).map(|i| Complex32::new(*seg.get(i).unwrap_or(&0.0), 0.0)).collect();
            FftPlanner::<f32>::new().plan_fft_forward(n).process(&mut b);
            let hz_bin = RATE as f64 / n as f64;
            let mut best = (0.0, 0.0);
            let mut hz = 300.0;
            while hz < 4000.0 {
                let (lo, hi) = ((hz * 2f64.powf(-1.0 / 6.0) / hz_bin) as usize, (hz * 2f64.powf(1.0 / 6.0) / hz_bin) as usize);
                let p: f64 = b[lo..=hi].iter().map(|c| c.norm_sqr() as f64).sum();
                if p > best.1 {
                    best = (hz, p);
                }
                hz *= 2f64.powf(1.0 / 24.0);
            }
            best.0
        };
        let keep = peak(&run(&mut with(json!({"semitones": 7.0, "formant": true})), &x));
        let moved = peak(&run(&mut with(json!({"semitones": 7.0})), &x));
        assert!((800.0..1300.0).contains(&keep), "FORMANT kept the resonance at {keep:.0} Hz");
        assert!(moved > 1300.0, "without FORMANT the resonance moved to {moved:.0} Hz");
    }

    /// No shift: a straight delay of exactly the reported latency (1024 samples), sample for sample.
    #[test]
    fn no_shift_is_a_delay_of_the_latency() {
        let mut m = M426::new();
        let x: Vec<f32> = (0..20_000).map(|i| (((i * 7919) % 2003) as f32 / 1001.5 - 1.0) * 0.5).collect();
        let y = run(&mut m, &x);
        let lat = m.latency(RATE);
        assert_eq!(lat, FRAME);
        for i in lat..x.len() {
            assert!((y[i] - x[i - lat]).abs() < 1e-6, "sample {i}");
        }
        assert_eq!(m.meters()["latency_samples"], json!(1024));
        assert_eq!(m.meters()["latency_ms"], json!(21.33));
    }

    /// The vocoder's latency as reported: a 1 kHz burst after silence comes out (+12) with its middle about the
    /// latency later (within half a frame: the frame smears the edge).
    #[test]
    fn the_vocoder_latency_is_what_it_reports() {
        let mut m = with(json!({"semitones": 12.0}));
        let mut x = vec![0.0f32; RATE as usize / 2];
        x.extend(sine(1000.0, 0.5, 0.5));
        x.extend(vec![0.0; RATE as usize / 2]);
        let y = run(&mut m, &x);
        // the centre of the output's energy against the input's
        let centre = |v: &[f32]| -> f64 {
            let e: f64 = v.iter().map(|s| (*s as f64).powi(2)).sum();
            v.iter().enumerate().map(|(i, s)| i as f64 * (*s as f64).powi(2)).sum::<f64>() / e
        };
        let d = centre(&y) - centre(&x);
        let lat = m.latency(RATE) as f64;
        assert!((d - lat).abs() < FRAME as f64 / 2.0, "the burst came {d:.0} samples late, reported {lat}");
    }

    /// LOW LAT: +12 reads 2 kHz (the heads read at twice the line's speed; the jumps at the crossfades cost a little
    /// accuracy: ± 3 Hz), and its latency is about half the vocoder's.
    #[test]
    fn low_latency_heads_read_2_khz_at_half_the_latency() {
        let mut m = with(json!({"semitones": 12.0, "low_latency": true}));
        let y = run(&mut m, &sine(1000.0, 2.0, 0.5));
        let f = freq(&y[RATE as usize / 4..]);
        assert!((f - 2000.0).abs() <= 3.0, "LOW LAT +12 read {f:.3} Hz");
        let ms = m.meters()["latency_ms"].as_f64().unwrap();
        assert!((ms - 10.5).abs() < 0.05, "LOW LAT latency {ms} ms");
        // −12 too
        let mut m = with(json!({"semitones": -12.0, "low_latency": true}));
        let f = freq(&run(&mut m, &sine(1000.0, 2.0, 0.5))[RATE as usize / 4..]);
        assert!((f - 500.0).abs() <= 3.0, "LOW LAT -12 read {f:.3} Hz");
    }

    /// MIX 0: the dry alone, delayed by the latency (so wet and dry line up at every MIX).
    #[test]
    fn mix_zero_is_the_dry_delayed() {
        let mut m = with(json!({"semitones": 5.0, "mix": 0.0}));
        let x = sine(440.0, 0.5, 0.5);
        let y = run(&mut m, &x);
        for i in FRAME..x.len() {
            assert!((y[i] - x[i - FRAME]).abs() < 1e-6);
        }
    }

    /// Every channel is shifted alike.
    #[test]
    fn channels_are_shifted_alike() {
        let mut m = with(json!({"semitones": 3.0}));
        let x = sine(700.0, 0.5, 0.4);
        let (mut l, mut r) = (x.clone(), x.clone());
        for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
            m.process(RATE, &mut [a, b]);
        }
        assert_eq!(l, r);
    }

    /// IN out: straight through; settings are checked, and a wrong one changes nothing.
    #[test]
    fn out_is_straight_through_and_settings_are_checked() {
        let mut m = with(json!({"semitones": 12.0, "insert": false}));
        let x = sine(1000.0, 0.1, 0.5);
        assert_eq!(run(&mut m, &x), x);
        assert!(m.set(json!({"semitones": 13.0}).as_object().unwrap()).is_err());
        assert!(m.set(json!({"cents": 20.0, "mix": 101.0}).as_object().unwrap()).is_err());
        assert_eq!(m.settings()["cents"], json!(0.0));
        assert!(m.set(json!({"pitch": 1.0}).as_object().unwrap()).is_err());
        // semitones are whole
        m.set(json!({"semitones": 4.4}).as_object().unwrap()).unwrap();
        assert_eq!(m.settings()["semitones"], json!(4.0));
        assert_eq!(m.meters()["latency_ms"], json!(0.0));
    }
}
