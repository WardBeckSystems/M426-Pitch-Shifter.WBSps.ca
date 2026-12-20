// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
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
