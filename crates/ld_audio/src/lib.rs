//! # ld_audio — sound effects, ambient audio, and music mixer
//!
//! Pure-Rust 48 kHz stereo PCM procedural synthesizer and lock-free voice mixer.
//! Designed to compile cleanly on desktop (Windows/Linux/macOS) and Xbox Series S
//! Developer Mode (`x86_64-uwp-windows-msvc`) with zero forbidden Win32 desktop
//! DLLs. Headless environments and tests exercise the exact same mixer without
//! requiring an audio device.

pub mod mixer;
pub mod synth;

pub use mixer::{AudioMixer, SAMPLE_RATE};

/// High-level gameplay and atmospheric sound events emitted by `Game`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SoundEvent {
    /// Player broke a block (pitch varies slightly for organic feel).
    BlockBreak { pitch: f32 },
    /// Player placed a block.
    BlockPlace { pitch: f32 },
    /// Soft footstep while walking/sprinting on solid ground.
    Footstep { pitch: f32 },
    /// Player jumped.
    Jump,
    /// Player or creature took damage.
    Hurt,
    /// Player ate food.
    Eat,
    /// Distant or nearby thunderclap during a thunderstorm.
    Thunder { intensity: f32 },
    /// Subtle UI click in menus.
    UiClick,
    /// Gentle pentatonic ambient music note (Loredrop original motif).
    MusicNote { freq_hz: f32, gain: f32 },
}

/// Top-level audio engine handle owned by the desktop or Xbox host.
///
/// Tracks master/SFX/music/ambient volumes, maintains the procedural 48 kHz
/// stereo [`AudioMixer`], and gently schedules ambient music chords when quiet.
pub struct AudioEngine {
    mixer: AudioMixer,
    master_volume: f32,
    sfx_volume: f32,
    music_volume: f32,
    ambient_volume: f32,
    rain_level: f32,
    music_cooldown_secs: f32,
    motif_step: usize,
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioEngine {
    /// Creates a new audio engine with sensible default volumes.
    pub fn new() -> Self {
        log::info!("ld_audio: initialized 48 kHz stereo procedural audio engine");
        Self {
            mixer: AudioMixer::new(),
            master_volume: 0.85,
            sfx_volume: 0.9,
            music_volume: 0.45,
            ambient_volume: 0.5,
            rain_level: 0.0,
            music_cooldown_secs: 6.0,
            motif_step: 0,
        }
    }

    /// Updates master/category volume multipliers (0.0..=1.0).
    pub fn set_volumes(&mut self, master: f32, sfx: f32, music: f32, ambient: f32) {
        self.master_volume = master.clamp(0.0, 1.0);
        self.sfx_volume = sfx.clamp(0.0, 1.0);
        self.music_volume = music.clamp(0.0, 1.0);
        self.ambient_volume = ambient.clamp(0.0, 1.0);
    }

    /// Updates live rain/storm ambient intensity (0.0..=1.0).
    pub fn set_rain_level(&mut self, rain_level: f32) {
        self.rain_level = rain_level.clamp(0.0, 1.0);
    }

    /// Triggers a one-shot gameplay or music [`SoundEvent`].
    pub fn play(&mut self, event: SoundEvent) {
        let cat_gain = match event {
            SoundEvent::MusicNote { .. } => self.music_volume,
            SoundEvent::Thunder { .. } => self.ambient_volume.max(self.sfx_volume),
            _ => self.sfx_volume,
        };
        let gain = self.master_volume * cat_gain;
        if gain <= 0.001 {
            return;
        }
        let clip = synth::synthesize(event);
        self.mixer.push_clip(clip, gain);
    }

    /// Advances ambient music scheduling by `dt_secs`.
    pub fn update(&mut self, dt_secs: f32) {
        self.music_cooldown_secs -= dt_secs;
        if self.music_cooldown_secs <= 0.0 {
            // Original D-minor pentatonic ambient lore motif (D4, F4, G4, A4, C5, D5).
            const NOTES: [f32; 8] = [293.66, 349.23, 440.00, 392.00, 523.25, 440.00, 349.23, 293.66];
            let freq_hz = NOTES[self.motif_step % NOTES.len()];
            self.motif_step = self.motif_step.wrapping_add(1);
            self.play(SoundEvent::MusicNote { freq_hz, gain: 0.35 });
            self.music_cooldown_secs = if self.motif_step.is_multiple_of(4) { 9.0 } else { 3.2 };
        }
    }

    /// Renders `out` interleaved stereo `f32` samples (used by audio output callbacks and tests).
    pub fn render_stereo(&mut self, out: &mut [f32]) {
        self.mixer.render_stereo(out, self.rain_level * self.ambient_volume * self.master_volume);
    }

    /// Number of currently active voices in the mixer.
    pub fn active_voices(&self) -> usize {
        self.mixer.active_voices()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_events_synthesize_and_mix_into_finite_stereo_pcm() {
        let mut engine = AudioEngine::new();
        engine.play(SoundEvent::BlockBreak { pitch: 1.0 });
        engine.play(SoundEvent::BlockPlace { pitch: 1.1 });
        engine.play(SoundEvent::Thunder { intensity: 0.9 });
        engine.set_rain_level(0.5);
        assert!(engine.active_voices() >= 3);

        let mut buf = vec![0.0f32; 2048];
        engine.render_stereo(&mut buf);
        assert!(buf.iter().all(|s| s.is_finite() && (-1.0..=1.0).contains(s)));
        let peak = buf.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
        assert!(peak > 0.01, "expected audible signal, got peak {peak}");
    }

    #[test]
    fn ambient_music_scheduler_emits_notes_periodically() {
        let mut engine = AudioEngine::new();
        assert_eq!(engine.active_voices(), 0);
        engine.update(7.0);
        assert_eq!(engine.active_voices(), 1);
    }
}
