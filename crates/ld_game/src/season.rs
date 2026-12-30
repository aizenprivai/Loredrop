//! Seasonal cycle: Spring, Summer, Autumn, and Winter.
//!
//! Each season lasts [`DEFAULT_DAYS_PER_SEASON`] in-game days (48-day year) and
//! transitions smoothly across boundaries so grass, foliage, sky colour, and
//! precipitation (winter snowfall in temperate biomes) shift naturally without
//! sudden pops. Pure logic, fully unit-tested without a GPU.

use crate::time::{DAY_TICKS, SkyState};

/// Default number of in-game days per season.
pub const DEFAULT_DAYS_PER_SEASON: u64 = 12;

/// The four seasons in calendar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    /// Human-readable display name for the F3 overlay and menus.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }

    /// Parses a season name (case-insensitive) for CLI `--season`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "spring" => Some(Self::Spring),
            "summer" => Some(Self::Summer),
            "autumn" | "fall" => Some(Self::Autumn),
            "winter" => Some(Self::Winter),
            _ => None,
        }
    }

    /// The season following `self`.
    pub fn next(self) -> Self {
        match self {
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
            Self::Winter => Self::Spring,
        }
    }

    /// Characteristic grass tint (sRGB 0..1) for this season.
    pub fn grass_tint(self) -> [f32; 3] {
        match self {
            Self::Spring => [0.56, 0.78, 0.34],
            Self::Summer => [0.52, 0.72, 0.30],
            Self::Autumn => [0.74, 0.58, 0.25],
            Self::Winter => [0.64, 0.72, 0.68],
        }
    }

    /// Characteristic foliage tint (sRGB 0..1) for this season.
    pub fn foliage_tint(self) -> [f32; 3] {
        match self {
            Self::Spring => [0.46, 0.72, 0.22],
            Self::Summer => [0.38, 0.64, 0.16],
            Self::Autumn => [0.80, 0.44, 0.14],
            Self::Winter => [0.56, 0.66, 0.64],
        }
    }

    /// Temperature shift applied to biome precipitation checks (negative = colder).
    /// In Winter (`-0.55`), temperate biomes (0.5–0.7) cross the snow threshold (0.15).
    pub fn temp_offset(self) -> f32 {
        match self {
            Self::Spring => 0.0,
            Self::Summer => 0.15,
            Self::Autumn => -0.05,
            Self::Winter => -0.55,
        }
    }

    /// Subtle sky tint multiplier for seasonal atmosphere.
    fn sky_tint(self) -> [f32; 3] {
        match self {
            Self::Spring => [1.00, 1.02, 1.00],
            Self::Summer => [1.02, 1.00, 0.96],
            Self::Autumn => [1.05, 0.96, 0.88],
            Self::Winter => [0.92, 0.97, 1.06],
        }
    }
}

/// Resolved seasonal parameters for the current world time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeasonState {
    pub season: Season,
    /// 1-based day index within the current season (`1..=days_per_season`).
    pub day_in_season: u64,
    pub days_per_season: u64,
    /// Progress `0.0..1.0` through the current season.
    pub progress: f32,
    pub grass_tint: [f32; 3],
    pub foliage_tint: [f32; 3],
    pub temp_offset: f32,
    sky_tint: [f32; 3],
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

impl SeasonState {
    /// Computes the seasonal state from total world ticks.
    pub fn from_ticks(ticks: u64, days_per_season: u64) -> Self {
        let dps = days_per_season.max(1);
        let season_ticks = dps * DAY_TICKS;
        let year_ticks = season_ticks * 4;
        let in_year = ticks % year_ticks;
        let idx = (in_year / season_ticks) as usize;
        let season = Season::ALL[idx.min(3)];
        let next = season.next();
        let in_season = in_year % season_ticks;
        let progress = in_season as f32 / season_ticks as f32;
        let day_in_season = (in_season / DAY_TICKS) + 1;

        // Blend smoothly into the next season over the last 25% of the current season.
        let blend = if progress > 0.75 {
            let t = (progress - 0.75) / 0.25;
            t * t * (3.0 - 2.0 * t)
        } else {
            0.0
        };

        Self {
            season,
            day_in_season,
            days_per_season: dps,
            progress,
            grass_tint: lerp3(season.grass_tint(), next.grass_tint(), blend),
            foliage_tint: lerp3(season.foliage_tint(), next.foliage_tint(), blend),
            temp_offset: lerp(season.temp_offset(), next.temp_offset(), blend),
            sky_tint: lerp3(season.sky_tint(), next.sky_tint(), blend),
        }
    }

    /// Fixed peak state for an explicit season override (e.g. `--season winter` or Xbox menu).
    pub fn fixed(season: Season) -> Self {
        Self {
            season,
            day_in_season: 1,
            days_per_season: DEFAULT_DAYS_PER_SEASON,
            progress: 0.25,
            grass_tint: season.grass_tint(),
            foliage_tint: season.foliage_tint(),
            temp_offset: season.temp_offset(),
            sky_tint: season.sky_tint(),
        }
    }

    /// Applies subtle seasonal atmosphere tinting to a [`SkyState`].
    pub fn apply_to_sky(self, mut sky: SkyState) -> SkyState {
        for i in 0..3 {
            sky.zenith[i] = (sky.zenith[i] * self.sky_tint[i]).clamp(0.0, 1.0);
            sky.horizon[i] = (sky.horizon[i] * self.sky_tint[i]).clamp(0.0, 1.0);
        }
        sky
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_through_four_seasons_in_order() {
        let dps = DEFAULT_DAYS_PER_SEASON;
        assert_eq!(SeasonState::from_ticks(0, dps).season, Season::Spring);
        assert_eq!(SeasonState::from_ticks(dps * DAY_TICKS, dps).season, Season::Summer);
        assert_eq!(SeasonState::from_ticks(2 * dps * DAY_TICKS, dps).season, Season::Autumn);
        assert_eq!(SeasonState::from_ticks(3 * dps * DAY_TICKS, dps).season, Season::Winter);
        assert_eq!(SeasonState::from_ticks(4 * dps * DAY_TICKS, dps).season, Season::Spring);
    }

    #[test]
    fn winter_cools_temperate_biomes_into_snow() {
        let w = SeasonState::fixed(Season::Winter);
        assert!(w.temp_offset <= -0.5);
        // Temperate plains (temp ~0.6) + winter offset (-0.55) = 0.05 <= 0.15 snow line.
        assert!(0.6 + w.temp_offset <= 0.15);
    }

    #[test]
    fn transitions_blend_smoothly_near_season_end() {
        let dps = 12;
        let early = SeasonState::from_ticks(DAY_TICKS, dps);
        let late = SeasonState::from_ticks(11 * DAY_TICKS + DAY_TICKS / 2, dps);
        // Late Spring blends toward Summer's grass tint.
        assert_ne!(early.grass_tint, late.grass_tint);
    }
}
