// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
use std::{error::Error, path::PathBuf};

pub struct DesktopConfig {
    pub data_directory: Option<PathBuf>,
    pub audio: bool,
    pub use_discord: bool,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
    pub test_mobile: bool,
    pub core_profile: bool,
    pub gl: (u8, u8),
    pub samples: u8,
    pub assets: PathBuf,
    pub locale: Option<String>,
    pub visible: bool,
    pub frame_limit: Option<u64>,
    pub capture: Option<PathBuf>,
    pub capture_loading: Option<PathBuf>,
    pub map: Option<PathBuf>,
    pub input_script: Option<PathBuf>,
}
impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            data_directory: None,
            audio: true,
            use_discord: true,
            width: 900,
            height: 700,
            maximized: true,
            test_mobile: false,
            core_profile: true,
            gl: (3, 3),
            samples: 0,
            assets: default_assets_path(),
            locale: None,
            visible: true,
            frame_limit: None,
            capture: None,
            capture_loading: None,
            map: None,
            input_script: None,
        }
    }
}

/// Resolve the default asset root from the executable location when a release
/// package contains the documented `assets/` sibling directory.  Development
/// builds still use the repository's `target/assets` staging directory.
fn default_assets_path() -> PathBuf {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let bundled = directory.join("assets");
            if bundled.is_dir() {
                return bundled;
            }
            let development = directory.join("../assets");
            if development.is_dir() {
                return development;
            }
        }
    }
    PathBuf::from("target/assets")
}
impl DesktopConfig {
    pub fn is_mobile(&self) -> bool {
        cfg!(any(target_os = "android", target_os = "ios")) || self.test_mobile
    }

    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let mut result = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} requires a value"));
            match arg.as_str() {
                "-width" | "--width" => result.width = value()?.parse()?,
                "-height" | "--height" => result.height = value()?.parse()?,
                "-maximized" | "--maximized" => result.maximized = value()?.parse()?,
                "-testMobile" | "--test-mobile" => result.test_mobile = true,
                "-Dnodiscord" => result.use_discord = false,
                arg if arg.starts_with("-Dnodiscord=") => result.use_discord = false,
                "-gl" | "--gl" => {
                    let text = value()?;
                    let (major, minor) = text
                        .split_once('.')
                        .ok_or("OpenGL version must be <major>.<minor>")?;
                    result.gl = (major.parse()?, minor.parse()?);
                }
                "-coreGl" => result.core_profile = true,
                "-compatibilityGl" => result.core_profile = false,
                "-antialias" => result.samples = 16,
                "--assets" => result.assets = value()?.into(),
                "--data-dir" => result.data_directory = Some(value()?.into()),
                "--no-audio" => result.audio = false,
                "--locale" => result.locale = Some(value()?),
                "--map" => result.map = Some(value()?.into()),
                "--input-script" => result.input_script = Some(value()?.into()),
                "--hidden" => result.visible = false,
                "--frames" => result.frame_limit = Some(value()?.parse()?),
                "--capture" => result.capture = Some(value()?.into()),
                "--capture-loading" => result.capture_loading = Some(value()?.into()),
                _ => return Err(format!("Unknown launcher option: {arg}").into()),
            }
        }
        Ok(result)
    }
}
