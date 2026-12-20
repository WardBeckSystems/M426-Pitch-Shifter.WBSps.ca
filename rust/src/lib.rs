// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! M426, the Pitch Shifter: moves the pitch of a flow up or down without changing its time. On a broadcast job it
//! disguises a protected source's voice in news, and brings a sped-up playback back to pitch.
//!
//! DSP (Digital Signal Processing) Modules Audit 2026-12-13 (2026|59), item 2.12, XTM.WBSps.ca#135 (was PIT-1; user,
//! 2026-12-13: "use WBS (Ward-Beck Systems) catalogue model numbers", "each deserves its own repo"). This repository's
//! DSP, wrapped as an insert by Ward-Beck-Plugin-Core (`inserts/src/repo_modules.rs`) and run by the Audio Tap's racks;
//! the face stands in REVERB bucket 2 (EFFECTS ▸ REVERB) of the XTM (Ward-Beck XTM console).
//!
//! The controls: SEMITONES −12 … +12, CENTS −100 … +100 (fine), FORMANT (keep the voice's formants where they were:
//! the pitch moves, the "size" of the voice does not; off, for voice disguise, the formants move with it), `LOW LAT`
//! (low latency: the two read heads instead of the vocoder), MIX (0 … 100 % wet; the dry is delayed by the same
//! latency, so the two line up), IN.
//!
//! Two ways to shift:
//!
//! 1. The phase vocoder (default). Frames of 1024 samples, a hop of 256 (four-fold overlap, the M466S frame of
//!    Ward-Beck-Plugin-Core `inserts/src/m466s.rs`), Hann in and out. Each bin's true frequency comes from the phase
//!    advance between frames; bin k moves to bin round(k × ratio) with its frequency × ratio, and the phases are
//!    built again by adding up those frequencies. A steady tone comes out at exactly ratio × its frequency.
//!    FORMANT: the spectral envelope (the real cepstrum, liftered at 1.2 milliseconds) is divided out before the move
//!    and the envelope at the new place multiplied back. Latency: 1024 samples (21.3 milliseconds at 48 kilohertz).
//! 2. `LOW LAT`: two read heads on a 20 millisecond delay line, each reading at ratio × the speed of the line, half a
//!    sweep apart, crossfaded sine² / cosine² so one is always quiet where it jumps. Latency: 0.5 milliseconds + half
//!    the sweep (10.5 milliseconds), on average. No FORMANT (it shifts the samples, not the spectrum).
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
/// The range of MIX, percent: 0 dry, 100 wet.
pub const MIX: (f32, f32) = (0.0, 100.0);
/// The vocoder's frame, samples. Why: the M466S frame (four-fold overlap); 21.3 milliseconds at 48 kilohertz is short
/// enough for a voice on air, and 47 hertz bins still resolve a low voice's harmonics.
pub const FRAME: usize = 1024;
/// The samples from one frame to the next.
pub const HOP: usize = 256;
/// The read heads' sweep and their shortest delay, milliseconds. Why: 20 milliseconds is longer than a voice's pitch
/// period (so a head holds whole periods) and short enough that the latency stays about 10 milliseconds.
const SWEEP_MILLISECONDS: f64 = 20.0;
const SHORTEST_DELAY_MILLISECONDS: f64 = 0.5;
/// The longest channel count. Why: the rack's flows carry 1 … 64 channels.
const MAXIMUM_CHANNELS: usize = 64;

/// Why: a flag setting, checked (the insert grammar of Ward-Beck-Plugin-Core).
fn flag(name: &str, value: &Value) -> Result<bool, String> {
    value.as_bool().ok_or_else(|| format!("{name} must be true or false"))
}

/// Why: a number setting, checked against the panel's range.
fn number(name: &str, value: &Value, (lowest, highest): (f32, f32)) -> Result<f32, String> {
    let checked = value.as_f64().ok_or_else(|| format!("{name} must be a number"))? as f32;
    if !(lowest..=highest).contains(&checked) {
        return Err(format!("{name} must be {lowest} … {highest}"));
    }
    Ok(checked)
}

/// Gives the pitch ratio of `semitones` and `cents`. Why: one place for the law (+12 = 2.0).
pub fn ratio_of(semitones: f32, cents: f32) -> f64 {
    2f64.powf((semitones as f64 * 100.0 + cents as f64) / 1200.0)
}

/// Wraps a phase into −π … π. Why: the vocoder compares phase advances.
#[inline]
fn wrap(phase: f64) -> f64 {
    let turn = 2.0 * PI;
    phase - turn * ((phase + PI) / turn).floor()
}

/// The FFTs (Fast Fourier Transforms) and windows that every channel shares. Why: planned once (rustfft plans are the
/// costly part).
struct Plan {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    scratch: Vec<Complex32>,
}

impl Plan {
    fn new() -> Plan {
        let mut planner = FftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(FRAME);
        let inverse = planner.plan_fft_inverse(FRAME);
        let scratch_length = forward.get_inplace_scratch_len().max(inverse.get_inplace_scratch_len());
        // periodic Hann: in and out, four-fold overlap sums window² to 1.5
        let window = (0..FRAME).map(|sample_index| (0.5 - 0.5 * (2.0 * PI * sample_index as f64 / FRAME as f64).cos()) as f32).collect();
        Plan { forward, inverse, window, scratch: vec![Complex32::default(); scratch_length] }
    }
}

/// One channel of the phase vocoder. Why: each channel keeps its own frames and phases.
struct Voice {
    /// the last FRAME input samples; `fill` new ones since the last frame
    input: Vec<f32>,
    fill: usize,
    /// the output of the last frame (HOP samples) and the overlap-add sum
    output: Vec<f32>,
    overlap_sum: Vec<f32>,
    last_phase: Vec<f64>,
    sum_phase: Vec<f64>,
    /// the transform's working frame, the cepstrum, each bin's magnitude, true frequency (in bins) and envelope
    transform: Vec<Complex32>,
    cepstrum: Vec<Complex32>,
    magnitude: Vec<f32>,
    frequency: Vec<f64>,
    envelope: Vec<f32>,
    /// the frame's spectrum, the shifted one, and its peaks
    analysis: Vec<Complex32>,
    synthesis: Vec<Complex32>,
    peaks: Vec<usize>,
}

impl Voice {
    fn new() -> Voice {
        let bins = FRAME / 2 + 1;
        Voice {
            input: vec![0.0; FRAME],
            fill: 0,
            output: vec![0.0; HOP],
            overlap_sum: vec![0.0; FRAME],
            last_phase: vec![0.0; bins],
            sum_phase: vec![0.0; bins],
            transform: vec![Complex32::default(); FRAME],
            cepstrum: vec![Complex32::default(); FRAME],
            magnitude: vec![0.0; bins],
            frequency: vec![0.0; bins],
            envelope: vec![1.0; bins],
            analysis: vec![Complex32::default(); bins],
            synthesis: vec![Complex32::default(); bins],
            peaks: Vec::with_capacity(bins),
        }
    }

    /// Takes one sample in and gives one out (FRAME samples later). Why: the frame runs every HOP samples.
    #[inline]
    fn tick(&mut self, sample: f32, plan: &mut Plan, ratio: f64, formant: bool, rate: f64, straight: bool) -> f32 {
        let delayed = self.output[self.fill];
        self.input[FRAME - HOP + self.fill] = sample;
        self.fill += 1;
        if self.fill == HOP {
            self.fill = 0;
            if straight {
                // a straight delay of FRAME: the next HOP out are the oldest HOP in
                self.output.copy_from_slice(&self.input[..HOP]);
                self.overlap_sum.iter_mut().for_each(|summed| *summed = 0.0);
            } else {
                self.frame(plan, ratio, formant, rate);
            }
            self.input.copy_within(HOP.., 0);
        }
        delayed
    }

    /// Fills `envelope` with the spectral envelope of `magnitude`: the real cepstrum, liftered (only quefrencies under
    /// 1.2 milliseconds kept). Why: FORMANT keeps the envelope where it was while the harmonics move.
    fn find_envelope(&mut self, plan: &mut Plan, rate: f64) {
        let bins = FRAME / 2 + 1;
        for bin in 0..FRAME {
            let magnitude = self.magnitude[if bin < bins { bin } else { FRAME - bin }];
            self.cepstrum[bin] = Complex32::new((magnitude + 1e-9).ln(), 0.0);
        }
        plan.inverse.process_with_scratch(&mut self.cepstrum, &mut plan.scratch);
        let quefrency_limit = ((0.0012 * rate) as usize).clamp(8, FRAME / 4);
        for quefrency in 0..FRAME {
            let keep = quefrency < quefrency_limit || quefrency > FRAME - quefrency_limit;
            self.cepstrum[quefrency] = if keep { self.cepstrum[quefrency] / FRAME as f32 } else { Complex32::default() };
        }
        plan.forward.process_with_scratch(&mut self.cepstrum, &mut plan.scratch);
        for bin in 0..bins {
            self.envelope[bin] = self.cepstrum[bin].re.exp().max(1e-9);
        }
    }

    /// One vocoder frame: analysis, the move of each peak's region to ratio × the peak's frequency, synthesis,
    /// overlap-add.
    ///
    /// Why regions, not bins (the phase-locked vocoder): a bin-by-bin move to round(k × ratio) leaves gaps between the
    /// moved bins and loses level (−4.5 decibels at +12); moving the whole lobe around each peak keeps its shape, its level
    /// and the phases of its bins to one another (less phasiness on a voice).
    fn frame(&mut self, plan: &mut Plan, ratio: f64, formant: bool, rate: f64) {
        let bins = FRAME / 2 + 1;
        for sample_index in 0..FRAME {
            self.transform[sample_index] = Complex32::new(self.input[sample_index] * plan.window[sample_index], 0.0);
        }
        plan.forward.process_with_scratch(&mut self.transform, &mut plan.scratch);
        let expected_advance = 2.0 * PI * HOP as f64 / FRAME as f64;
        let mut top = 0f32;
        for bin in 0..bins {
            let value = self.transform[bin];
            self.analysis[bin] = value;
            let phase = value.im.atan2(value.re) as f64;
            let deviation = wrap(phase - self.last_phase[bin] - bin as f64 * expected_advance);
            self.last_phase[bin] = phase;
            self.magnitude[bin] = value.norm();
            top = top.max(self.magnitude[bin]);
            // the true frequency, in bins
            self.frequency[bin] = bin as f64 + deviation / expected_advance;
        }
        if formant {
            self.find_envelope(plan, rate);
        }
        // the peaks: local maxima above −90 decibels of the frame's largest
        self.peaks.clear();
        let floor = top * 3e-5;
        for bin in 1..bins - 1 {
            if self.magnitude[bin] > floor && self.magnitude[bin] > self.magnitude[bin - 1] && self.magnitude[bin] >= self.magnitude[bin + 1] {
                self.peaks.push(bin);
            }
        }
        self.synthesis.iter_mut().for_each(|value| *value = Complex32::default());
        for (peak_index, &peak) in self.peaks.iter().enumerate() {
            // the region: from the lowest bin between this peak and the one before to the lowest after
            let quietest = |first: &usize, second: &usize| self.magnitude[*first].total_cmp(&self.magnitude[*second]);
            let region_low = if peak_index == 0 { 0 } else { (self.peaks[peak_index - 1]..peak).min_by(quietest).unwrap_or(peak) + 1 };
            let region_high =
                if peak_index + 1 == self.peaks.len() { bins - 1 } else { (peak..self.peaks[peak_index + 1]).min_by(quietest).unwrap_or(peak) };
            let target = self.frequency[peak] * ratio;
            let shift = (target - self.frequency[peak]).round() as isize;
            let moved_peak = peak as isize + shift;
            if moved_peak <= 0 || moved_peak >= bins as isize - 1 {
                continue;
            }
            // the peak's new phase: its last synthesized phase advanced at the new frequency; the region turns with it
            let new_phase = wrap(self.sum_phase[moved_peak as usize] + target * expected_advance);
            let old_phase = self.analysis[peak].im.atan2(self.analysis[peak].re) as f64;
            let rotation = (new_phase - old_phase) as f32;
            let turn = Complex32::new(rotation.cos(), rotation.sin());
            for bin in region_low..=region_high {
                let moved_bin = bin as isize + shift;
                if moved_bin < 0 || moved_bin >= bins as isize {
                    continue;
                }
                let moved_bin = moved_bin as usize;
                let gain = if formant { self.envelope[moved_bin] / self.envelope[bin] } else { 1.0 };
                self.synthesis[moved_bin] += self.analysis[bin] * turn * gain;
            }
        }
        for bin in 0..bins {
            let value = self.synthesis[bin];
            self.sum_phase[bin] = value.im.atan2(value.re) as f64;
            self.transform[bin] = value;
        }
        // a real signal: the upper half mirrors the lower
        self.transform[0].im = 0.0;
        self.transform[FRAME / 2].im = 0.0;
        for bin in bins..FRAME {
            self.transform[bin] = self.transform[FRAME - bin].conj();
        }
        plan.inverse.process_with_scratch(&mut self.transform, &mut plan.scratch);
        let scale = 1.0 / (FRAME as f32 * 1.5);
        for sample_index in 0..FRAME {
            self.overlap_sum[sample_index] += self.transform[sample_index].re * plan.window[sample_index] * scale;
        }
        self.output.copy_from_slice(&self.overlap_sum[..HOP]);
        self.overlap_sum.copy_within(HOP.., 0);
        self.overlap_sum[FRAME - HOP..].iter_mut().for_each(|summed| *summed = 0.0);
    }
}

/// One channel of the two read heads (`LOW LAT`). Why: each channel keeps its own line; the heads' sweep is shared.
struct Heads {
    line: Vec<f32>,
    at: usize,
}

impl Heads {
    /// Reads the line `delay` samples back, between samples. Why: the heads' delay is not a whole number.
    #[inline]
    fn read(&self, delay: f64) -> f32 {
        let length = self.line.len();
        let whole = delay.floor() as usize;
        let fraction = (delay - whole as f64) as f32;
        let newer = self.line[(self.at + length - whole) % length];
        let older = self.line[(self.at + 2 * length - whole - 1) % length];
        newer + (older - newer) * fraction
    }
}

/// The M426 Pitch Shifter: SEMITONES, CENTS, FORMANT, `LOW LAT`, MIX, IN.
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
            ((SHORTEST_DELAY_MILLISECONDS + SWEEP_MILLISECONDS / 2.0) * rate as f64 / 1000.0).round() as usize
        } else {
            FRAME
        }
    }

    /// Makes the state again when the rate or the channel count changed. Why: `process` must not allocate in the
    /// steady state; a new source is rare.
    fn shape(&mut self, rate: u32, channels: usize) {
        if (rate, channels) == self.shape {
            return;
        }
        self.shape = (rate, channels);
        self.rate = rate;
        if self.plan.is_none() {
            self.plan = Some(Plan::new());
        }
        self.voices = (0..channels).map(|_| Voice::new()).collect();
        let line = (((SHORTEST_DELAY_MILLISECONDS + SWEEP_MILLISECONDS) * rate as f64 / 1000.0) as usize + 4).next_power_of_two();
        self.heads = (0..channels).map(|_| Heads { line: vec![0.0; line], at: 0 }).collect();
        let dry = (FRAME.max(line) + 2).next_power_of_two();
        self.dry = vec![vec![0.0; dry]; channels];
        self.dry_at = 0;
        self.sweep = 0.0;
    }

    /// Shifts `channels` in place (planar). No allocation in the steady state.
    pub fn process(&mut self, sample_rate: u32, channels: &mut [&mut [f32]]) {
        if sample_rate == 0 || channels.is_empty() || !self.insert {
            return;
        }
        let used = channels.len().min(MAXIMUM_CHANNELS);
        let channels = &mut channels[..used];
        self.shape(sample_rate, channels.len());
        let ratio = self.ratio();
        let rate = sample_rate as f64;
        let straight = !self.formant && (ratio - 1.0).abs() < 1e-9;
        let latency = self.latency(sample_rate);
        let wet = self.mix / 100.0;
        let frames = channels.iter().map(|channel| channel.len()).min().unwrap_or(0);
        let sweep_samples = SWEEP_MILLISECONDS * rate / 1000.0;
        let shortest_delay_samples = SHORTEST_DELAY_MILLISECONDS * rate / 1000.0;
        let plan = self.plan.as_mut().expect("planned in shape");
        let dry_length = self.dry.first().map_or(1, |line| line.len());
        for frame_index in 0..frames {
            // the heads' sweep: the delay falls by (ratio − 1) each sample (it rises for a ratio under 1)
            let (first_place, second_place) = if self.low_latency {
                self.sweep = (self.sweep + (1.0 - ratio) / sweep_samples).rem_euclid(1.0);
                (self.sweep, (self.sweep + 0.5) % 1.0)
            } else {
                (0.0, 0.0)
            };
            for (channel_index, channel) in channels.iter_mut().enumerate() {
                let sample = channel[frame_index];
                let shifted = if self.low_latency {
                    let heads = &mut self.heads[channel_index];
                    heads.at = (heads.at + 1) % heads.line.len();
                    heads.line[heads.at] = sample;
                    let first_gain = (PI * first_place).sin().powi(2) as f32;
                    if straight {
                        heads.read(latency as f64)
                    } else {
                        first_gain * heads.read(shortest_delay_samples + first_place * sweep_samples)
                            + (1.0 - first_gain) * heads.read(shortest_delay_samples + second_place * sweep_samples)
                    }
                } else {
                    self.voices[channel_index].tick(sample, plan, ratio, self.formant, rate, straight)
                };
                let dry_line = &mut self.dry[channel_index];
                dry_line[self.dry_at] = sample;
                let dry = dry_line[(self.dry_at + dry_length - latency) % dry_length];
                channel[frame_index] = wet * shifted + (1.0 - wet) * dry;
            }
            self.dry_at = (self.dry_at + 1) % dry_length;
        }
    }

    /// The controls as JSON (JavaScript Object Notation); the keys are the insert's wire names. Why: the face and the
    /// API (Application Programming Interface) read them.
    pub fn settings(&self) -> Value {
        json!({"insert": self.insert, "semitones": self.semitones, "cents": self.cents, "formant": self.formant, "low_latency": self.low_latency, "mix": self.mix})
    }

    /// Changes the controls named in `controls`, each checked; nothing changes when one is wrong. Why: the insert
    /// grammar.
    pub fn set(&mut self, controls: &Map<String, Value>) -> Result<(), String> {
        let mut staged = (self.insert, self.semitones, self.cents, self.formant, self.low_latency, self.mix);
        for (name, value) in controls {
            match name.as_str() {
                "insert" => staged.0 = flag(name, value)?,
                "semitones" => staged.1 = number(name, value, SEMITONES)?.round(),
                "cents" => staged.2 = number(name, value, CENTS)?,
                "formant" => staged.3 = flag(name, value)?,
                "low_latency" => staged.4 = flag(name, value)?,
                "mix" => staged.5 = number(name, value, MIX)?,
                _ => return Err(format!("M426 has no control {name}")),
            }
        }
        (self.insert, self.semitones, self.cents, self.formant, self.low_latency, self.mix) = staged;
        Ok(())
    }

    /// The meters: IN lamp, the ratio, the shift in cents, the latency (milliseconds, at the last rate), and whether
    /// FORMANT works now (not in `LOW LAT`). Why: the face shows the latency (the done-when: "latency reported").
    pub fn meters(&self) -> Value {
        let round_to_hundredth = |value: f64| (value * 100.0).round() / 100.0;
        json!({
            "lamp": self.insert,
            "ratio": (self.ratio() * 10_000.0).round() / 10_000.0,
            "shift_cents": (self.semitones * 100.0 + self.cents).round(),
            "latency_ms": if self.insert { round_to_hundredth(self.latency(self.rate) as f64 * 1000.0 / self.rate as f64) } else { 0.0 },
            "latency_samples": if self.insert { self.latency(self.rate) } else { 0 },
            "formant": self.insert && self.formant && !self.low_latency,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Runs `shifter` over `input` (mono) in 256-frame blocks, the way a host gives them.
    fn run(shifter: &mut M426, input: &[f32]) -> Vec<f32> {
        let mut output = input.to_vec();
        for block in output.chunks_mut(256) {
            shifter.process(RATE, &mut [block]);
        }
        output
    }

    fn sine(frequency: f64, seconds: f64, amplitude: f32) -> Vec<f32> {
        (0..(seconds * RATE as f64) as usize)
            .map(|sample_index| amplitude * (2.0 * PI * frequency * sample_index as f64 / RATE as f64).sin() as f32)
            .collect()
    }

    /// The frequency of `signal`, by its rising zero crossings (between samples): whole periods over the time they
    /// take.
    fn measured_frequency(signal: &[f32]) -> f64 {
        let mut first = None;
        let mut last = 0.0;
        let mut periods = 0usize;
        for sample_index in 1..signal.len() {
            if signal[sample_index - 1] < 0.0 && signal[sample_index] >= 0.0 {
                let crossing = (sample_index - 1) as f64
                    + (-signal[sample_index - 1] / (signal[sample_index] - signal[sample_index - 1])) as f64;
                if first.is_none() {
                    first = Some(crossing);
                } else {
                    periods += 1;
                }
                last = crossing;
            }
        }
        periods as f64 * RATE as f64 / (last - first.unwrap())
    }

    /// The RMS (root mean square) of `signal`.
    fn root_mean_square(signal: &[f32]) -> f64 {
        (signal.iter().map(|sample| (*sample as f64).powi(2)).sum::<f64>() / signal.len() as f64).sqrt()
    }

    fn with(controls: Value) -> M426 {
        let mut shifter = M426::new();
        shifter.set(controls.as_object().unwrap()).unwrap();
        shifter
    }

    /// The done-when of XTM.WBSps.ca#135: a 1 kilohertz sine shifted +12 semitones reads 2 kilohertz ± 1 hertz.
    #[test]
    fn plus_12_semitones_reads_2_kilohertz() {
        let mut shifter = with(json!({"semitones": 12.0}));
        let output = run(&mut shifter, &sine(1000.0, 2.0, 0.5));
        let frequency = measured_frequency(&output[RATE as usize / 4..]);
        eprintln!("+12 semitones: {frequency:.3} Hz");
        assert!((frequency - 2000.0).abs() <= 1.0, "+12 read {frequency:.3} Hz");
        // the level is kept (a sine of 0.5 has an RMS of 0.354)
        let level = root_mean_square(&output[RATE as usize / 4..]);
        assert!((level - 0.3536).abs() < 0.03, "RMS {level:.4}");
    }

    /// −12 reads 500 hertz, +1 semitone + 50 cents reads 1000 × 2^(150/1200), each ± 1 hertz.
    #[test]
    fn other_shifts_read_their_frequency() {
        for (semitones, cents, want) in [
            (-12.0, 0.0, 500.0),
            (1.0, 50.0, 1000.0 * 2f64.powf(150.0 / 1200.0)),
            (7.0, 0.0, 1000.0 * 2f64.powf(7.0 / 12.0)),
            (0.0, -100.0, 1000.0 * 2f64.powf(-1.0 / 12.0)),
        ] {
            let mut shifter = with(json!({"semitones": semitones, "cents": cents}));
            let output = run(&mut shifter, &sine(1000.0, 2.0, 0.5));
            let frequency = measured_frequency(&output[RATE as usize / 4..]);
            assert!((frequency - want).abs() <= 1.0, "{semitones} st {cents} ct read {frequency:.3}, want {want:.3}");
        }
    }

    /// FORMANT keep holds a voice's envelope: a buzz (120 hertz harmonics) through one resonance at 1 kilohertz,
    /// shifted +7: with FORMANT the strongest region stays near 1 kilohertz; without, it moves up by about 1.5.
    #[test]
    fn formant_keep_holds_the_resonance() {
        // a 120 hertz pulse train through a two-pole resonance at 1 kilohertz
        let sample_count = 2 * RATE as usize;
        let (radius, angle) = (0.995f64, 2.0 * PI * 1000.0 / RATE as f64);
        let (first_feedback, second_feedback) = (-2.0 * radius * angle.cos(), radius * radius);
        let (mut last_output, mut older_output) = (0.0f64, 0.0f64);
        let buzz: Vec<f32> = (0..sample_count)
            .map(|sample_index| {
                let pulse = if sample_index % 400 == 0 { 1.0 } else { 0.0 };
                let resonant = pulse - first_feedback * last_output - second_feedback * older_output;
                older_output = last_output;
                last_output = resonant;
                (resonant * 0.01) as f32
            })
            .collect();
        // the centre of the loudest third-octave band (300 hertz … 4 kilohertz, in 1/24-octave steps): the envelope's
        // peak, not one harmonic
        let peak = |signal: &[f32]| -> f64 {
            let segment = &signal[RATE as usize / 2..];
            let transform_length = segment.len().next_power_of_two();
            let mut spectrum: Vec<Complex32> =
                (0..transform_length).map(|sample_index| Complex32::new(*segment.get(sample_index).unwrap_or(&0.0), 0.0)).collect();
            FftPlanner::<f32>::new().plan_fft_forward(transform_length).process(&mut spectrum);
            let hertz_per_bin = RATE as f64 / transform_length as f64;
            let mut best = (0.0, 0.0);
            let mut centre_hertz = 300.0;
            while centre_hertz < 4000.0 {
                let (low_bin, high_bin) = (
                    (centre_hertz * 2f64.powf(-1.0 / 6.0) / hertz_per_bin) as usize,
                    (centre_hertz * 2f64.powf(1.0 / 6.0) / hertz_per_bin) as usize,
                );
                let power: f64 = spectrum[low_bin..=high_bin].iter().map(|bin| bin.norm_sqr() as f64).sum();
                if power > best.1 {
                    best = (centre_hertz, power);
                }
                centre_hertz *= 2f64.powf(1.0 / 24.0);
            }
            best.0
        };
        let keep = peak(&run(&mut with(json!({"semitones": 7.0, "formant": true})), &buzz));
        let moved = peak(&run(&mut with(json!({"semitones": 7.0})), &buzz));
        assert!((800.0..1300.0).contains(&keep), "FORMANT kept the resonance at {keep:.0} Hz");
        assert!(moved > 1300.0, "without FORMANT the resonance moved to {moved:.0} Hz");
    }

    /// No shift: a straight delay of exactly the reported latency (1024 samples), sample for sample.
    #[test]
    fn no_shift_is_only_the_latency_delay() {
        let mut shifter = M426::new();
        let input: Vec<f32> = (0..20_000).map(|sample_index| (((sample_index * 7919) % 2003) as f32 / 1001.5 - 1.0) * 0.5).collect();
        let output = run(&mut shifter, &input);
        let latency = shifter.latency(RATE);
        assert_eq!(latency, FRAME);
        for sample_index in latency..input.len() {
            assert!((output[sample_index] - input[sample_index - latency]).abs() < 1e-6, "sample {sample_index}");
        }
        assert_eq!(shifter.meters()["latency_samples"], json!(1024));
        assert_eq!(shifter.meters()["latency_ms"], json!(21.33));
    }

    /// The vocoder's latency as reported: a 1 kilohertz burst after silence comes out (+12) with its middle about the
    /// latency later (within half a frame: the frame smears the edge).
    #[test]
    fn the_vocoder_latency_is_what_it_reports() {
        let mut shifter = with(json!({"semitones": 12.0}));
        let mut input = vec![0.0f32; RATE as usize / 2];
        input.extend(sine(1000.0, 0.5, 0.5));
        input.extend(vec![0.0; RATE as usize / 2]);
        let output = run(&mut shifter, &input);
        // the centre of the output's energy against the input's
        let centre = |signal: &[f32]| -> f64 {
            let energy: f64 = signal.iter().map(|sample| (*sample as f64).powi(2)).sum();
            signal.iter().enumerate().map(|(sample_index, sample)| sample_index as f64 * (*sample as f64).powi(2)).sum::<f64>() / energy
        };
        let delay = centre(&output) - centre(&input);
        let latency = shifter.latency(RATE) as f64;
        assert!((delay - latency).abs() < FRAME as f64 / 2.0, "the burst came {delay:.0} samples late, reported {latency}");
    }

    /// `LOW LAT`: +12 reads 2 kilohertz (the heads read at twice the line's speed; the jumps at the crossfades cost a
    /// little accuracy: ± 3 hertz), and its latency is about half the vocoder's.
    #[test]
    fn low_latency_heads_read_2_kilohertz_at_half_the_latency() {
        let mut shifter = with(json!({"semitones": 12.0, "low_latency": true}));
        let output = run(&mut shifter, &sine(1000.0, 2.0, 0.5));
        let frequency = measured_frequency(&output[RATE as usize / 4..]);
        assert!((frequency - 2000.0).abs() <= 3.0, "LOW LAT +12 read {frequency:.3} Hz");
        let milliseconds = shifter.meters()["latency_ms"].as_f64().unwrap();
        assert!((milliseconds - 10.5).abs() < 0.05, "LOW LAT latency {milliseconds} ms");
        // −12 too
        let mut shifter = with(json!({"semitones": -12.0, "low_latency": true}));
        let frequency = measured_frequency(&run(&mut shifter, &sine(1000.0, 2.0, 0.5))[RATE as usize / 4..]);
        assert!((frequency - 500.0).abs() <= 3.0, "LOW LAT -12 read {frequency:.3} Hz");
    }

    /// MIX 0: the dry alone, delayed by the latency (so wet and dry line up at every MIX).
    #[test]
    fn mix_zero_is_the_dry_delayed() {
        let mut shifter = with(json!({"semitones": 5.0, "mix": 0.0}));
        let input = sine(440.0, 0.5, 0.5);
        let output = run(&mut shifter, &input);
        for sample_index in FRAME..input.len() {
            assert!((output[sample_index] - input[sample_index - FRAME]).abs() < 1e-6);
        }
    }

    /// Every channel is shifted alike.
    #[test]
    fn channels_are_shifted_alike() {
        let mut shifter = with(json!({"semitones": 3.0}));
        let input = sine(700.0, 0.5, 0.4);
        let (mut left, mut right) = (input.clone(), input.clone());
        for (left_block, right_block) in left.chunks_mut(256).zip(right.chunks_mut(256)) {
            shifter.process(RATE, &mut [left_block, right_block]);
        }
        assert_eq!(left, right);
    }

    /// IN out: straight through; settings are checked, and a wrong one changes nothing.
    #[test]
    fn out_is_straight_through_and_settings_are_checked() {
        let mut shifter = with(json!({"semitones": 12.0, "insert": false}));
        let input = sine(1000.0, 0.1, 0.5);
        assert_eq!(run(&mut shifter, &input), input);
        assert!(shifter.set(json!({"semitones": 13.0}).as_object().unwrap()).is_err());
        assert!(shifter.set(json!({"cents": 20.0, "mix": 101.0}).as_object().unwrap()).is_err());
        assert_eq!(shifter.settings()["cents"], json!(0.0));
        assert!(shifter.set(json!({"pitch": 1.0}).as_object().unwrap()).is_err());
        // semitones are whole
        shifter.set(json!({"semitones": 4.4}).as_object().unwrap()).unwrap();
        assert_eq!(shifter.settings()["semitones"], json!(4.0));
        assert_eq!(shifter.meters()["latency_ms"], json!(0.0));
    }
}
