// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: core/src/mindustry/ClientLauncher.java
use mindustry::arc::util::{log, strings::parse_int};
use std::{error::Error, path::PathBuf};

pub struct DesktopConfig {
    pub data_directory: Option<PathBuf>,
    pub audio: bool,
    pub use_discord: bool,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    pub test_mobile: bool,
    pub core_profile: Option<bool>,
    pub gl: Option<(u8, u8)>,
    pub gl_trace: bool,
    pub samples: u8,
    pub assets: PathBuf,
    pub locale: Option<String>,
    pub visible: bool,
    pub frame_limit: Option<u64>,
    pub capture: Option<PathBuf>,
    pub capture_loading: Option<PathBuf>,
    pub map: Option<PathBuf>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub steam_lobby: Option<i64>,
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
            core_profile: None,
            gl: None,
            gl_trace: false,
            samples: 0,
            assets: default_assets_path(),
            locale: None,
            visible: true,
            frame_limit: None,
            capture: None,
            capture_loading: None,
            map: None,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            steam_lobby: None,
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
    pub fn resolved_data_directory(&self) -> PathBuf {
        self.data_directory.clone().unwrap_or_else(|| {
            let mut settings = mindustry::arc::settings::Settings::new();
            settings.set_app_name("MindustryRust");
            settings.get_data_directory()
        })
    }

    pub fn gl_versions(&self, intel: bool) -> &[(u8, u8)] {
        if let Some(version) = &self.gl {
            std::slice::from_ref(version)
        } else if intel {
            &[(2, 1), (2, 0)]
        } else if cfg!(target_os = "macos") {
            &[(4, 1), (3, 2), (2, 1), (2, 0)]
        } else {
            &[
                (4, 6),
                (4, 5),
                (4, 4),
                (4, 1),
                (3, 3),
                (3, 2),
                (3, 1),
                (2, 1),
                (2, 0),
            ]
        }
    }

    pub fn is_mobile(&self) -> bool {
        cfg!(any(target_os = "android", target_os = "ios")) || self.test_mobile
    }

    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let mut result = Self {
            data_directory: std::env::var_os("MINDUSTRY_DATA_DIR").map(PathBuf::from),
            ..Self::default()
        };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} requires a value"));
            match arg.as_str() {
                "-width" | "--width" => result.width = parse_int(&value()?, result.width),
                "-height" | "--height" => result.height = parse_int(&value()?, result.height),
                "-maximized" | "--maximized" => {
                    result.maximized = value()?.eq_ignore_ascii_case("true")
                }
                "-debug" => log::set_level(log::Level::Debug),
                "-gltrace" => result.gl_trace = true,
                "-testMobile" | "--test-mobile" => result.test_mobile = true,
                "-Dnodiscord" => result.use_discord = false,
                arg if arg.starts_with("-Dnodiscord=") => result.use_discord = false,
                "-gl" | "--gl" => {
                    let text = value()?;
                    let version = text
                        .trim_end_matches('.')
                        .split_once('.')
                        .and_then(|(a, b)| {
                            Some((
                                u8::try_from(parse_int(a, -1)).ok()?,
                                u8::try_from(parse_int(b, -1)).ok()?,
                            ))
                        });
                    if let Some(version) = version {
                        result.gl = Some(version);
                    } else {
                        log::error!(
                            "Invalid GL version format string: '{text}'. GL version must be of the form <major>.<minor>"
                        );
                    }
                }
                "-coreGl" => result.core_profile = Some(true),
                "-compatibilityGl" => result.core_profile = Some(false),
                "-antialias" => result.samples = 16,
                "--assets" => result.assets = value()?.into(),
                "--data-dir" => result.data_directory = Some(value()?.into()),
                arg if arg.starts_with("-Dmindustry.data.dir=") => {
                    result.data_directory = Some(arg["-Dmindustry.data.dir=".len()..].into());
                }
                "--no-audio" => result.audio = false,
                "--locale" => result.locale = Some(value()?),
                "--map" => result.map = Some(value()?.into()),
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                "+connect_lobby" => {
                    let lobby = value()?;
                    match lobby.parse() {
                        Ok(id) => result.steam_lobby = Some(id),
                        Err(error) => log::error!("Failed to parse steam lobby ID: {error}"),
                    }
                }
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
