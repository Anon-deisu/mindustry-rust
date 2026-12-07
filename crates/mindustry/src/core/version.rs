// Source: core/src/mindustry/core/Version.java
use std::{collections::HashMap, num::ParseIntError};

#[derive(Clone, Debug)]
pub struct Version {
    pub kind: String,
    pub modifier: String,
    pub commit_hash: String,
    pub build_date: String,
    pub number: i32,
    pub build: i32,
    pub revision: i32,
    pub is_steam: bool,
    pub enabled: bool,
}

impl Default for Version {
    fn default() -> Self {
        Self {
            kind: "unknown".into(),
            modifier: "unknown".into(),
            commit_hash: "unknown".into(),
            build_date: "unknown".into(),
            number: 0,
            build: 0,
            revision: 0,
            is_steam: false,
            enabled: true,
        }
    }
}

impl Version {
    /// Takes the map produced by the Java-properties asset reader.
    pub fn init(&mut self, properties: &HashMap<String, String>) -> Result<(), ParseIntError> {
        if !self.enabled {
            return Ok(());
        }
        self.kind = properties["type"].clone();
        self.modifier = properties["modifier"].clone();
        self.number = properties
            .get("number")
            .map(String::as_str)
            .unwrap_or("4")
            .parse()?;
        self.commit_hash = properties
            .get("commitHash")
            .cloned()
            .unwrap_or_else(|| "unknown".into());
        self.build_date = properties
            .get("buildDate")
            .cloned()
            .unwrap_or_else(|| "unknown".into());
        self.is_steam = self.modifier.contains("steam");
        let build = &properties["build"];
        if let Some((major, minor)) = build.split_once('.') {
            self.build = major.parse()?;
            self.revision = minor.parse()?;
        } else {
            // The upstream build field explicitly permits non-numeric custom builds.
            self.build = build.parse().unwrap_or(-1);
        }
        Ok(())
    }

    /// Shared metadata for the shipped Rust port. `official` is the original
    /// release protocol channel, not a claim that this binary is built by Anuken.
    /// The fixed upstream source supplies major version 8; build 160 is the
    /// selected release build parameter, just as in upstream's buildversion.
    pub fn current() -> Self {
        Self {
            kind: "official".into(),
            modifier: "release".into(),
            number: 8,
            build: 160,
            revision: 0,
            ..Self::default()
        }
    }

    pub fn custom() -> Self {
        Self {
            kind: "custom".into(),
            modifier: "release".into(),
            build: -1,
            ..Self::default()
        }
    }
    pub fn is_at_least(&self, required: Option<&str>) -> bool {
        Self::numbers_at_least(self.build, self.revision, required)
    }
    pub fn numbers_at_least(build: i32, revision: i32, required: Option<&str>) -> bool {
        let Some(required) = required.filter(|s| !s.is_empty()) else {
            return true;
        };
        if build <= 0 {
            return true;
        }
        if let Some((major, minor)) = required.split_once('.') {
            let major = major.parse().unwrap_or(0);
            let minor = minor.parse().unwrap_or(0);
            build > major || (build == major && revision >= minor)
        } else {
            build >= required.parse().unwrap_or(0)
        }
    }
    pub fn build_string(&self) -> String {
        if self.build < 0 {
            "custom".into()
        } else if self.revision == 0 {
            self.build.to_string()
        } else {
            format!("{}.{}", self.build, self.revision)
        }
    }
    pub fn combined(&self) -> String {
        if self.build == -1 {
            return "custom build".into();
        }
        let mut result = format!(
            "{} build {}",
            if self.kind == "official" {
                &self.modifier
            } else {
                &self.kind
            },
            self.build_string()
        );
        if self.commit_hash != "unknown" {
            result.push_str(&format!(" ({})", self.commit_hash));
        }
        result
    }
}
