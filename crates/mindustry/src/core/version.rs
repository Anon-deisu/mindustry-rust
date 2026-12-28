// Source: core/src/mindustry/core/Version.java
use crate::ui::Bundle;
use std::{collections::HashMap, fs, io, path::Path};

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
    /// Load Mindustry's asset-root version.properties; an ungenerated file
    /// leaves this Rust checkout on its explicit custom-build identity.
    pub fn load(assets: &Path) -> io::Result<Self> {
        let path = assets.join("version.properties");
        match fs::read_to_string(path) {
            Ok(source) => Self::from_properties(&source),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::custom()),
            Err(error) => Err(error),
        }
    }

    /// Read Gradle's version.properties with the same Arc properties reader as bundles.
    pub fn from_properties(source: &str) -> io::Result<Self> {
        let properties = Bundle::parse(source)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
            .into_entries();
        let mut version = Self::default();
        version.init(&properties.into_iter().collect())?;
        Ok(version)
    }

    /// Takes the map produced by the Java-properties asset reader.
    pub fn init(&mut self, properties: &HashMap<String, String>) -> io::Result<()> {
        if !self.enabled {
            return Ok(());
        }
        let required = |key: &str| {
            properties.get(key).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("version.properties: missing {key}"),
                )
            })
        };
        self.kind = required("type")?.clone();
        self.modifier = required("modifier")?.clone();
        self.number = properties
            .get("number")
            .map(String::as_str)
            .unwrap_or("4")
            .parse()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        self.commit_hash = properties
            .get("commitHash")
            .cloned()
            .unwrap_or_else(|| "unknown".into());
        self.build_date = properties
            .get("buildDate")
            .cloned()
            .unwrap_or_else(|| "unknown".into());
        self.is_steam = self.modifier.contains("steam");
        let mut parts = required("build")?.split('.');
        let major = parts.next().unwrap();
        (self.build, self.revision) = if let Some(minor) = parts.next() {
            match (major.parse(), minor.parse()) {
                (Ok(build), Ok(revision)) => (build, revision),
                _ => (-1, 0),
            }
        } else {
            // The upstream build field explicitly permits non-numeric custom builds.
            (major.parse().unwrap_or(-1), 0)
        };
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_metadata_keeps_revision_separate_from_network_build() {
        let version = Version::from_properties(
            "# Test build\ntype=custom\nnumber=8\nmodifier=steam-test\nbuild=12.3\n\
             commitHash=test\nbuildDate=January 1, 2026 12\\:00 PM\n",
        )
        .unwrap();
        assert_eq!(version.number, 8);
        assert!(version.is_steam);
        assert_eq!(version.build_date, "January 1, 2026 12:00 PM");
        assert_eq!((version.build, version.revision), (12, 3));
        assert_eq!(version.build_string(), "12.3");
        assert_eq!(version.combined(), "custom build 12.3 (test)");
        assert!(version.is_at_least(Some("12.3")));
        assert!(!version.is_at_least(Some("12.4")));
    }

    #[test]
    fn properties_use_upstream_custom_build_and_optional_field_defaults() {
        for build in ["custom build", "12.bad"] {
            let version =
                Version::from_properties(&format!("type=custom\nmodifier=release\nbuild={build}"))
                    .unwrap();
            assert_eq!((version.build, version.revision), (-1, 0));
            assert_eq!(version.combined(), "custom build");
            assert_eq!(version.number, 4);
            assert_eq!(version.commit_hash, "unknown");
            assert_eq!(version.build_date, "unknown");
        }
    }

    #[test]
    fn invalid_metadata_is_not_an_absent_build() {
        for source in [
            "type=custom\nmodifier=release",
            "type=custom\nmodifier=release\nbuild=1\nnumber=bad",
            "type=custom\nmodifier=release\nbuild=1\nbuildDate=\\uXYZ",
        ] {
            assert_eq!(
                Version::from_properties(source).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }
}
