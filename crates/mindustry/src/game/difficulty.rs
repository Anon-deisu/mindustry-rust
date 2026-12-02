// Source: core/src/mindustry/game/Difficulty.java
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Casual,
    Easy,
    #[default]
    Normal,
    Hard,
    Eradication,
}

impl Difficulty {
    pub const ALL: [Self; 5] = [
        Self::Casual,
        Self::Easy,
        Self::Normal,
        Self::Hard,
        Self::Eradication,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Casual => "casual",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
            Self::Eradication => "eradication",
        }
    }
    pub const fn enemy_health_multiplier(self) -> f32 {
        match self {
            Self::Casual => 0.5,
            Self::Easy | Self::Normal => 1.0,
            Self::Hard => 1.25,
            Self::Eradication => 1.5,
        }
    }
    pub const fn enemy_spawn_multiplier(self) -> f32 {
        match self {
            Self::Casual => 0.5,
            Self::Easy => 0.75,
            Self::Normal => 1.0,
            Self::Hard => 1.5,
            Self::Eradication => 2.0,
        }
    }
    pub const fn wave_time_multiplier(self) -> f32 {
        match self {
            Self::Casual => 2.0,
            Self::Easy => 1.5,
            Self::Normal => 1.0,
            Self::Hard => 0.8,
            Self::Eradication => 0.6,
        }
    }
    pub fn localized_key(self) -> String {
        format!("difficulty.{}", self.name())
    }

    /// `localize` formats the bundle key with its optional single argument.
    pub fn info(self, mut localize: impl FnMut(&str, Option<&str>) -> String) -> String {
        let mut result = String::new();
        for (key, value, inverse) in [
            (
                "difficulty.enemyHealthMultiplier",
                self.enemy_health_multiplier(),
                false,
            ),
            (
                "difficulty.enemySpawnMultiplier",
                self.enemy_spawn_multiplier(),
                false,
            ),
            (
                "difficulty.waveTimeMultiplier",
                self.wave_time_multiplier(),
                true,
            ),
        ] {
            if value != 1.0 {
                let text = percent_stat(value, inverse);
                result.push_str(&localize(key, Some(&text)));
                result.push('\n');
            }
        }
        if result.is_empty() {
            localize("difficulty.nomodifiers", None)
        } else {
            result
        }
    }
}

pub fn percent_stat(value: f32, inverse: bool) -> String {
    let percent = (value * 100.0 - 100.0) as i32;
    let tag = if (percent > 0) != inverse {
        "negstat"
    } else {
        "stat"
    };
    format!("[{tag}]{}{percent}%[]", if percent > 0 { "+" } else { "" })
}
