// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
use std::{error::Error, path::PathBuf};

// Source: core/src/mindustry/graphics/IntelGpuCheck.java
#[cfg(all(feature = "desktop-host", target_os = "windows"))]
pub(crate) mod intel_gpu_check {
    use std::{fs, io, path::PathBuf};

    // The launcher marker lives in OS app data even with a custom game data directory.
    fn marker() -> PathBuf {
        let mut settings = mindustry::arc::settings::Settings::new();
        settings.set_app_name("Mindustry");
        settings.get_data_directory().join("was_intel_gpu")
    }

    pub(super) fn was_intel() -> bool {
        match fs::read(marker()) {
            Ok(bytes) => bytes == b"1",
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => {
                eprintln!("Failed to check whether the last launch used an Intel GPU: {error}");
                false
            }
        }
    }

    pub(crate) fn record_vendor(vendor: &str) -> io::Result<()> {
        let path = marker();
        if vendor.to_ascii_lowercase().contains("intel") {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(path, b"1")?;
        } else if path.try_exists()? {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

pub struct DesktopConfig {
    pub data_directory: Option<PathBuf>,
    pub audio: bool,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
    pub core_profile: bool,
    pub gl: (u8, u8),
    #[cfg(all(feature = "desktop-host", target_os = "windows"))]
    pub gl_alternatives: &'static [(u8, u8)],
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
            width: 900,
            height: 700,
            maximized: true,
            core_profile: true,
            gl: (3, 3),
            #[cfg(all(feature = "desktop-host", target_os = "windows"))]
            gl_alternatives: &[],
            samples: 0,
            assets: "target/assets".into(),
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
impl DesktopConfig {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, Box<dyn Error>> {
        let mut result = Self::default();
        // Snapshot the previous launch before applying command-line overrides.
        // Reattaching the window reuses this selection, even after recording a new vendor.
        #[cfg(all(feature = "desktop-host", target_os = "windows"))]
        {
            if intel_gpu_check::was_intel() {
                result.core_profile = false;
                result.gl = (2, 1);
                result.gl_alternatives = &[(2, 0)];
            } else {
                result.gl = (4, 6);
                result.gl_alternatives = &[(4, 5), (4, 4), (4, 1), (3, 3), (3, 2), (3, 1), (2, 1), (2, 0)];
            }
        }
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} requires a value"));
            match arg.as_str() {
                "-width" | "--width" => result.width = value()?.parse()?,
                "-height" | "--height" => result.height = value()?.parse()?,
                "-maximized" | "--maximized" => result.maximized = value()?.parse()?,
                "-gl" | "--gl" => {
                    let text = value()?;
                    let (major, minor) = text
                        .split_once('.')
                        .ok_or("OpenGL version must be <major>.<minor>")?;
                    result.gl = (major.parse()?, minor.parse()?);
                    #[cfg(all(feature = "desktop-host", target_os = "windows"))]
                    {
                        result.gl_alternatives = &[];
                    }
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
