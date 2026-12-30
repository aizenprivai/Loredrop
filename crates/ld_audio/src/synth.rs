//! Procedural 48 kHz mono PCM clip synthesizer for Loredrop SFX & ambient music.

use crate::SoundEvent;
use crate::mixer::SAMPLE_RATE;
use std::f32::consts::TAU;

/// Deterministic lightweight noise generator (no external RNG crate needed).
fn noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    ((*state >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
}

/// Generates a mono 48 kHz PCM clip for `event`.
pub fn synthesize(event: SoundEvent) -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    let mut rng = 0x1234_5678u32;
    match event {
        SoundEvent::BlockBreak { pitch } => {
            let len = (sr * 0.12) as usize;
            let f0 = 150.0 * pitch.clamp(0.6, 1.6);
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(2.2);
                    let thud = (TAU * f0 * (1.0 - t * 3.0).max(0.4) * t).sin() * 0.65;
                    let grit = noise(&mut rng) * 0.35;
                    (thud + grit) * env * 0.6
                })
                .collect()
        }
        SoundEvent::BlockPlace { pitch } => {
            let len = (sr * 0.09) as usize;
            let f0 = 210.0 * pitch.clamp(0.6, 1.6);
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(1.8);
                    let body = (TAU * f0 * t).sin() * 0.75 + noise(&mut rng) * 0.25;
                    body * env * 0.55
                })
                .collect()
        }
        SoundEvent::Footstep { pitch } => {
            let len = (sr * 0.055) as usize;
            let f0 = 120.0 * pitch.clamp(0.7, 1.4);
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(2.5);
                    ((TAU * f0 * t).sin() * 0.4 + noise(&mut rng) * 0.6) * env * 0.25
                })
                .collect()
        }
        SoundEvent::Jump => {
            let len = (sr * 0.08) as usize;
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(1.5);
                    let freq = 180.0 + t * 900.0;
                    (TAU * freq * t).sin() * env * 0.22
                })
                .collect()
        }
        SoundEvent::Hurt => {
            let len = (sr * 0.16) as usize;
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(1.6);
                    let freq = 140.0 * (1.0 - t * 2.5).max(0.45);
                    ((TAU * freq * t).sin() * 0.7 + noise(&mut rng) * 0.3) * env * 0.7
                })
                .collect()
        }
        SoundEvent::Eat => {
            let len = (sr * 0.10) as usize;
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let burst = ((t * 45.0).sin().abs()).powf(0.5);
                    let env = (1.0 - i as f32 / len as f32) * burst;
                    noise(&mut rng) * env * 0.35
                })
                .collect()
        }
        SoundEvent::Thunder { intensity } => {
            let len = (sr * 1.4) as usize;
            let mut lp = 0.0f32;
            let amp = intensity.clamp(0.2, 1.0);
            (0..len)
                .map(|i| {
                    let p = i as f32 / len as f32;
                    let env = (p * 18.0).min(1.0) * (1.0 - p).powf(1.7);
                    let n = noise(&mut rng);
                    lp += (n - lp) * 0.045;
                    lp * env * amp * 1.4
                })
                .collect()
        }
        SoundEvent::UiClick => {
            let len = (sr * 0.03) as usize;
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let env = (1.0 - i as f32 / len as f32).powf(2.0);
                    (TAU * 640.0 * t).sin() * env * 0.25
                })
                .collect()
        }
        SoundEvent::MusicNote { freq_hz, gain } => {
            let len = (sr * 2.2) as usize;
            let f = freq_hz.clamp(60.0, 2000.0);
            (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    let attack = (t / 0.04).min(1.0);
                    let decay = (-t * 1.8).exp();
                    let tone = (TAU * f * t).sin() * 0.72
                        + (TAU * f * 2.0 * t).sin() * 0.20
                        + (TAU * f * 3.0 * t).sin() * 0.08;
                    tone * attack * decay * gain.clamp(0.0, 1.0)
                })
                .collect()
        }
    }
}
