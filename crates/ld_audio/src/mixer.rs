//! Lock-free-friendly 48 kHz stereo PCM voice mixer with soft clipping and
//! continuous procedural rain ambience.

/// Output sample rate in Hz (matches Xbox Series S & modern WASAPI default).
pub const SAMPLE_RATE: u32 = 48_000;

/// Maximum simultaneous active voices to bound CPU cost.
const MAX_VOICES: usize = 32;

struct Voice {
    samples: Vec<f32>,
    cursor: usize,
    gain: f32,
}

/// Mixes active one-shot [`Voice`]s plus continuous rain ambience into stereo `f32` PCM.
pub struct AudioMixer {
    voices: Vec<Voice>,
    rain_rng: u32,
    rain_lp: f32,
}

impl Default for AudioMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioMixer {
    pub fn new() -> Self {
        Self { voices: Vec::with_capacity(MAX_VOICES), rain_rng: 0xDEAD_BEEF, rain_lp: 0.0 }
    }

    pub fn push_clip(&mut self, samples: Vec<f32>, gain: f32) {
        if samples.is_empty() || gain <= 0.0 {
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice { samples, cursor: 0, gain });
    }

    pub fn active_voices(&self) -> usize {
        self.voices.len()
    }

    /// Fills `out` with interleaved stereo `[L, R, L, R, ...]` samples clamped to `[-1, 1]`.
    pub fn render_stereo(&mut self, out: &mut [f32], rain_gain: f32) {
        for frame in out.as_chunks_mut::<2>().0 {
            let mut mix = 0.0f32;
            for v in &mut self.voices {
                if v.cursor < v.samples.len() {
                    mix += v.samples[v.cursor] * v.gain;
                    v.cursor += 1;
                }
            }
            if rain_gain > 0.005 {
                self.rain_rng = self.rain_rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let white = ((self.rain_rng >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;
                self.rain_lp += (white - self.rain_lp) * 0.14;
                mix += self.rain_lp * rain_gain * 0.18;
            }
            // Soft tanh limiter prevents digital clipping when many voices overlap.
            let limited = mix.tanh().clamp(-1.0, 1.0);
            frame[0] = limited;
            frame[1] = limited;
        }
        self.voices.retain(|v| v.cursor < v.samples.len());
    }
}
