//! Weather simulation: clear skies, rain, snow and thunderstorms.
//!
//! Durations follow Minecraft: clear weather lasts 10–150 real minutes, rain
//! lasts 10–20 minutes, and thunderstorms last 3–13 minutes (thunder only
//! becomes active while it is raining). Transitions take 5 seconds (0.01 per
//! tick) so the sky darkens and precipitation fades in and out smoothly.
//!
//! Precipitation depends on the biome and altitude: deserts stay dry, cold
//! biomes and high mountain peaks get snow, and everywhere else gets rain.
//! Everything here is pure logic so it can be unit-tested without a GPU.

use crate::time::SkyState;

/// High-level weather state (also used by `--weather` and the F3 overlay).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherKind {
    Clear,
    Rain,
    Thunder,
}

impl WeatherKind {
    /// Human-readable name for logs and the debug overlay.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Rain => "Rain",
            Self::Thunder => "Thunderstorm",
        }
    }
}

/// What falls from the sky at a given column when it is raining.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precipitation {
    /// Dry biome (e.g. desert): no drops or flakes, though the sky still darkens.
    None,
    Rain,
    Snow,
}

/// Minecraft-style weather durations in ticks (20 ticks = 1 second).
const CLEAR_MIN: u32 = 12_000; // 10 min
const CLEAR_SPAN: u32 = 168_000; // +0..140 min
const RAIN_MIN: u32 = 12_000; // 10 min
const RAIN_SPAN: u32 = 12_000; // +0..10 min
const THUNDER_CLEAR_MIN: u32 = 12_000;
const THUNDER_CLEAR_SPAN: u32 = 168_000;
const THUNDER_MIN: u32 = 3_600; // 3 min
const THUNDER_SPAN: u32 = 12_000; // +0..10 min
/// Average interval between nearby lightning bolts during a thunderstorm (ticks).
const LIGHTNING_MIN: u32 = 120; // 6 s
const LIGHTNING_SPAN: u32 = 280; // 6–20 s
/// Rate at which rain/thunder strength fades in or out per tick (5 s full fade).
const FADE_STEP: f32 = 0.01;
/// Minimum daylight brightness during night / heavy storm.
const MIN_DAYLIGHT: f32 = 0.2;

/// Mutable weather simulation state for one dimension.
#[derive(Debug, Clone)]
pub struct Weather {
    /// Whether rain/snow is currently active (target for `rain_level`).
    pub raining: bool,
    /// Ticks remaining before `raining` flips.
    pub rain_timer: u32,
    /// Whether thunderstorm conditions are active (takes effect while raining).
    pub thundering: bool,
    /// Ticks remaining before `thundering` flips.
    pub thunder_timer: u32,
    /// Smoothly interpolated precipitation intensity, 0..=1.
    pub rain_level: f32,
    /// Smoothly interpolated storm intensity, 0..=1 (only rises while raining).
    pub thunder_level: f32,
    /// Sky flash intensity from a recent lightning bolt, 0..=1.
    pub lightning_flash: f32,
    /// Ticks until the next lightning strike during a thunderstorm.
    lightning_timer: u32,
    rng: u64,
}

impl Default for Weather {
    fn default() -> Self {
        Self::new(0x5EED_CAFE_BABE_1234)
    }
}

impl Weather {
    /// Creates a new clear-weather simulation seeded from `seed`.
    pub fn new(seed: u64) -> Self {
        let mut w = Self {
            raining: false,
            rain_timer: 0,
            thundering: false,
            thunder_timer: 0,
            rain_level: 0.0,
            thunder_level: 0.0,
            lightning_flash: 0.0,
            lightning_timer: LIGHTNING_MIN,
            rng: seed ^ 0x9E37_79B9_7F4A_7C15,
        };
        if w.rng == 0 {
            w.rng = 1;
        }
        w.rain_timer = w.range(CLEAR_MIN, CLEAR_SPAN);
        w.thunder_timer = w.range(THUNDER_CLEAR_MIN, THUNDER_CLEAR_SPAN);
        w.lightning_timer = w.range(LIGHTNING_MIN, LIGHTNING_SPAN);
        w
    }

    fn next_u32(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    fn range(&mut self, min: u32, span: u32) -> u32 {
        min + (self.next_u32() % span.max(1))
    }

    /// Forces the weather immediately (used by `--weather` and tests).
    pub fn set(&mut self, kind: WeatherKind) {
        match kind {
            WeatherKind::Clear => {
                self.raining = false;
                self.thundering = false;
                self.rain_level = 0.0;
                self.thunder_level = 0.0;
                self.lightning_flash = 0.0;
                self.rain_timer = self.range(CLEAR_MIN, CLEAR_SPAN);
                self.thunder_timer = self.range(THUNDER_CLEAR_MIN, THUNDER_CLEAR_SPAN);
            }
            WeatherKind::Rain => {
                self.raining = true;
                self.thundering = false;
                self.rain_level = 1.0;
                self.thunder_level = 0.0;
                self.lightning_flash = 0.0;
                self.rain_timer = self.range(RAIN_MIN, RAIN_SPAN);
                self.thunder_timer = self.range(THUNDER_CLEAR_MIN, THUNDER_CLEAR_SPAN);
            }
            WeatherKind::Thunder => {
                self.raining = true;
                self.thundering = true;
                self.rain_level = 1.0;
                self.thunder_level = 1.0;
                self.rain_timer = self.range(RAIN_MIN, RAIN_SPAN);
                self.thunder_timer = self.range(THUNDER_MIN, THUNDER_SPAN);
                self.lightning_timer = self.range(LIGHTNING_MIN / 2, LIGHTNING_SPAN / 2);
            }
        }
    }

    /// Current high-level weather state.
    pub fn kind(&self) -> WeatherKind {
        if self.rain_level > 0.2 && self.thunder_level > 0.2 {
            WeatherKind::Thunder
        } else if self.rain_level > 0.2 {
            WeatherKind::Rain
        } else {
            WeatherKind::Clear
        }
    }

    /// True whenever precipitation is actively falling (strong enough to wet things).
    pub fn is_raining(&self) -> bool {
        self.rain_level > 0.2
    }

    /// True during an active thunderstorm.
    pub fn is_thundering(&self) -> bool {
        self.is_raining() && self.thunder_level > 0.2
    }

    /// Advances weather by one game tick. Returns `true` on ticks when a
    /// lightning bolt should strike near the player.
    pub fn tick(&mut self, cycle_enabled: bool) -> bool {
        if cycle_enabled {
            if self.rain_timer <= 1 {
                self.raining = !self.raining;
                self.rain_timer = if self.raining {
                    self.range(RAIN_MIN, RAIN_SPAN)
                } else {
                    self.range(CLEAR_MIN, CLEAR_SPAN)
                };
            } else {
                self.rain_timer -= 1;
            }

            if self.thunder_timer <= 1 {
                self.thundering = !self.thundering;
                self.thunder_timer = if self.thundering {
                    self.range(THUNDER_MIN, THUNDER_SPAN)
                } else {
                    self.range(THUNDER_CLEAR_MIN, THUNDER_CLEAR_SPAN)
                };
            } else {
                self.thunder_timer -= 1;
            }
        }

        // Smooth fade in/out (5 seconds).
        self.rain_level = if self.raining {
            (self.rain_level + FADE_STEP).min(1.0)
        } else {
            (self.rain_level - FADE_STEP).max(0.0)
        };
        let want_thunder = self.raining && self.thundering;
        self.thunder_level = if want_thunder {
            (self.thunder_level + FADE_STEP).min(1.0)
        } else {
            (self.thunder_level - FADE_STEP).max(0.0)
        };

        // Lightning flash decays quickly (~5 ticks).
        self.lightning_flash = (self.lightning_flash - 0.22).max(0.0);

        // Trigger periodic lightning strikes during active thunderstorms.
        if self.is_thundering() {
            if self.lightning_timer <= 1 {
                self.lightning_timer = self.range(LIGHTNING_MIN, LIGHTNING_SPAN);
                self.lightning_flash = 1.0;
                return true;
            }
            self.lightning_timer -= 1;
        }
        false
    }

    /// Extra sky-light darkening caused by clouds/storms (0 clear, up to 2 in
    /// rain, up to 10 in a thunderstorm so hostiles can spawn during storms).
    pub fn sky_darkening(&self) -> u8 {
        (self.rain_level * 2.0 + self.thunder_level * 8.0).round() as u8
    }

    /// Modifies a clear-sky [`SkyState`] for overcast clouds, storm darkness
    /// and lightning flashes.
    pub fn apply_to_sky(&self, mut sky: SkyState) -> SkyState {
        let r = self.rain_level;
        let t = self.thunder_level;
        if r <= 0.0 && self.lightning_flash <= 0.0 {
            return sky;
        }
        let mix3 = |a: [f32; 3], b: [f32; 3], f: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f);
        // Overcast storm colours scale with daylight so stormy nights stay dark.
        let day_scale = ((sky.daylight - MIN_DAYLIGHT) / (1.0 - MIN_DAYLIGHT)).clamp(0.0, 1.0);
        let rain_zenith = [0.22, 0.26, 0.34].map(|c| c * (0.12 + 0.88 * day_scale));
        let rain_horizon = [0.34, 0.39, 0.46].map(|c| c * (0.15 + 0.85 * day_scale));
        let thunder_zenith = [0.09, 0.10, 0.15].map(|c| c * (0.18 + 0.82 * day_scale));
        let thunder_horizon = [0.15, 0.17, 0.23].map(|c| c * (0.20 + 0.80 * day_scale));

        sky.zenith = mix3(sky.zenith, rain_zenith, r * 0.82);
        sky.horizon = mix3(sky.horizon, rain_horizon, r * 0.80);
        sky.zenith = mix3(sky.zenith, thunder_zenith, t * 0.72);
        sky.horizon = mix3(sky.horizon, thunder_horizon, t * 0.70);

        // Clouds hide stars and mute sunrise/sunset glow.
        sky.stars *= 1.0 - r;
        sky.glow_strength *= 1.0 - r * 0.85;
        sky.overcast = r.max(t);

        // Rain dims sunlight moderately; thunder dims it much further.
        let dim = 1.0 - r * 0.28 - t * 0.30;
        sky.daylight = (sky.daylight * dim).max(MIN_DAYLIGHT);

        // Lightning briefly brightens the sky and clouds.
        let flash = self.lightning_flash;
        if flash > 0.0 {
            sky.lightning = flash;
            sky.zenith = mix3(sky.zenith, [0.85, 0.90, 1.0], flash * 0.55);
            sky.horizon = mix3(sky.horizon, [0.80, 0.86, 0.98], flash * 0.45);
            sky.daylight = (sky.daylight + flash * 0.35).min(1.0);
        }
        sky
    }
}

/// Which precipitation falls at `(biome_name, snowy, y)` when it is raining.
///
/// Deserts are dry; snowy biomes and high mountain/taiga altitudes get snow;
/// everywhere else gets rain.
pub fn precipitation_for_biome(biome_name: &str, snowy: bool, y: i32) -> Precipitation {
    if biome_name == "desert" {
        return Precipitation::None;
    }
    if snowy || (biome_name == "mountains" && y >= 115) || (biome_name == "taiga" && y >= 120) {
        return Precipitation::Snow;
    }
    Precipitation::Rain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::WorldTime;

    #[test]
    fn starts_clear_and_transitions_smoothly() {
        let mut w = Weather::new(42);
        assert_eq!(w.kind(), WeatherKind::Clear);
        assert_eq!(w.rain_level, 0.0);
        // Trigger rain on the next tick.
        w.rain_timer = 1;
        w.tick(true);
        assert!(w.raining);
        assert!((w.rain_level - FADE_STEP).abs() < 1e-6);
        for _ in 0..100 {
            w.tick(false);
        }
        assert_eq!(w.rain_level, 1.0);
        assert_eq!(w.kind(), WeatherKind::Rain);
        assert!(w.is_raining() && !w.is_thundering());
    }

    #[test]
    fn thunder_darkens_sky_for_hostile_spawning_and_strikes_lightning() {
        let mut w = Weather::new(7);
        w.set(WeatherKind::Thunder);
        assert_eq!(w.kind(), WeatherKind::Thunder);
        // Full thunderstorm sky darkening reaches 10 (15 - 10 = 5 <= 7: hostiles spawn).
        assert_eq!(w.sky_darkening(), 10);
        let clear = WorldTime::at(6_000).sky();
        let stormy = w.apply_to_sky(clear);
        assert!(stormy.daylight < clear.daylight);
        assert!(stormy.overcast > 0.99);
        assert_eq!(stormy.stars, 0.0);

        let mut struck = false;
        for _ in 0..500 {
            if w.tick(false) {
                struck = true;
                assert_eq!(w.lightning_flash, 1.0);
                break;
            }
        }
        assert!(struck, "thunderstorm should trigger lightning");
        for _ in 0..10 {
            w.tick(false);
        }
        assert_eq!(w.lightning_flash, 0.0, "lightning flash fades quickly");
    }

    #[test]
    fn biome_precipitation_rules() {
        assert_eq!(precipitation_for_biome("desert", false, 70), Precipitation::None);
        assert_eq!(precipitation_for_biome("snowy_plains", true, 70), Precipitation::Snow);
        assert_eq!(precipitation_for_biome("mountains", false, 125), Precipitation::Snow);
        assert_eq!(precipitation_for_biome("mountains", false, 80), Precipitation::Rain);
        assert_eq!(precipitation_for_biome("plains", false, 70), Precipitation::Rain);
    }
}
