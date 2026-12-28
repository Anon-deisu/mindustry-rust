// Source: core/src/mindustry/net/CrashHandler.java (headless report/log path)
// Source: server/src/mindustry/server/ServerLauncher.java (uncaught failure handler)
use mindustry::core::Version;
use std::{fs, io, path::PathBuf, sync::OnceLock};

static VERSION: OnceLock<Version> = OnceLock::new();

pub fn set_version(version: Version) {
    VERSION.set(version).unwrap();
}

pub fn current_version() -> Version {
    VERSION.get().cloned().unwrap_or_else(Version::custom)
}

fn version_line(version: &Version) -> String {
    format!(
        "Version: {}{} (Server)",
        version.combined(),
        if version.build_date == "unknown" {
            String::new()
        } else {
            format!(" (Built {})", version.build_date)
        }
    )
}

pub fn write_report(error: &str, version: &Version) -> io::Result<PathBuf> {
    let date = chrono::Local::now();
    let folder = PathBuf::from("config/crashes");
    fs::create_dir_all(&folder)?;
    let file = folder.join(format!(
        "crash-report-{}.txt",
        date.format("%m_%d_%Y_%H_%M_%S")
    ));
    let report = format!(
        "Mindustry has crashed. How unfortunate.\n{}\nUpstream: 19a0f40d44514f4802a8b79770456e7e32e34da0\nDate: {}\nOS: {} ({})\nCores: {}\n\n{error}\n\n{}\n",
        version_line(version),
        date.format("%B %-d, %Y %H:%M:%S %p"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism()?.get(),
        std::backtrace::Backtrace::force_capture()
    );
    fs::write(&file, report)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line_matches_the_headless_crash_report_format() {
        let version = Version::from_properties(
            "type=official\nmodifier=release\nnumber=8\nbuild=42.3\ncommitHash=abc\nbuildDate=January 2, 2026",
        )
        .unwrap();
        assert_eq!(
            version_line(&version),
            "Version: release build 42.3 (abc) (Built January 2, 2026) (Server)"
        );
    }

    #[test]
    fn uninitialized_report_uses_custom_build_without_built_date() {
        assert_eq!(
            version_line(&current_version()),
            "Version: custom build (Server)"
        );
    }
}
