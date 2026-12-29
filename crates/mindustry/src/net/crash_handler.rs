// Source: core/src/mindustry/net/CrashHandler.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (handleCrash)
use super::Net;
use crate::{
    arc::settings::Settings,
    core::Version,
    game::GameState,
    modding::{Mods, data::Asset},
    service::date_format::format_crash_date,
};
use std::{
    backtrace::Backtrace,
    error::Error,
    fmt::Write as _,
    fs, io,
    panic::{self, AssertUnwindSafe},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
};

const REPORT_ISSUE_URL: &str =
    "https://github.com/Anuken/Mindustry/issues/new?labels=bug&template=bug_report.md";

/// Keep the panic location and frames before unwinding the application's event loop.
#[derive(Clone, Debug)]
pub struct Crash {
    pub message: String,
    pub trace: String,
}

impl std::fmt::Display for Crash {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.message)
    }
}

impl Error for Crash {}

impl Crash {
    pub fn capture(message: String) -> Self {
        let trace = format!("{message}\n{}", Backtrace::force_capture());
        Self { message, trace }
    }

    pub fn from_error(error: &dyn Error) -> Self {
        let mut cause = error;
        let mut trace = error.to_string();
        while let Some(source) = cause.source() {
            write!(trace, "\nCaused by: {source}").unwrap();
            cause = source;
        }
        writeln!(trace, "\n{}", Backtrace::force_capture()).unwrap();
        Self {
            message: cause.to_string(),
            trace,
        }
    }
}

/// The launcher retains the application while this top-level boundary unwinds.
/// Panics inside tasks that recover locally do not themselves write crash reports.
pub fn run(action: impl FnOnce() -> Result<(), Box<dyn Error>>) -> Result<(), Crash> {
    let main = thread::current().id();
    let failure = Arc::new(Mutex::new(None));
    let pending = failure.clone();
    let previous = Arc::new(panic::take_hook());
    let worker_hook = previous.clone();
    panic::set_hook(Box::new(move |info| {
        if thread::current().id() == main {
            *pending.lock().unwrap() = Some(Crash::capture(info.to_string()));
        } else {
            worker_hook(info);
        }
    }));
    let result = panic::catch_unwind(AssertUnwindSafe(action));
    drop(panic::take_hook());
    panic::set_hook(Arc::into_inner(previous).unwrap());
    match result {
        Ok(value) => value.map_err(|error| match error.downcast::<Crash>() {
            Ok(crash) => *crash,
            Err(error) => Crash::from_error(error.as_ref()),
        }),
        Err(payload) => Err(failure.lock().unwrap().take().unwrap_or_else(|| {
            // resume_unwind from an application worker bypasses the main thread's hook.
            let message = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("Application worker panicked");
            Crash::capture(message.to_owned())
        })),
    }
}

#[derive(Clone)]
pub struct ModInfo {
    pub name: String,
    pub display_name: String,
    version: String,
    main: Option<String>,
    enabled: bool,
}

/// Startup metadata remains available even when constructing the game fails.
#[derive(Clone)]
pub struct CrashHandler {
    pub version: Version,
    pub gl_version: Option<String>,
    pub android_api: Option<i32>,
    pub java_version: Option<String>,
    pub data_directory: PathBuf,
    headless: bool,
    mods: Option<Vec<ModInfo>>,
}

pub struct Runtime<'a> {
    pub mods: &'a Mods,
    pub settings: &'a mut Settings,
    pub state: &'a GameState,
    pub net: &'a mut Net,
}

impl CrashHandler {
    pub fn new(data_directory: PathBuf, headless: bool) -> Self {
        Self {
            version: Version::custom(),
            gl_version: None,
            android_api: None,
            java_version: None,
            data_directory,
            headless,
            mods: None,
        }
    }

    pub fn record_mods(&mut self, mods: &Mods, settings: &Settings) {
        self.mods = Some(
            mods.mods
                .iter()
                .map(|loaded| ModInfo {
                    name: loaded.name.clone(),
                    display_name: loaded
                        .meta
                        .display_name
                        .as_deref()
                        .unwrap_or("null")
                        .to_owned(),
                    version: loaded.meta.version.as_deref().unwrap_or("null").to_owned(),
                    main: loaded.meta.main.clone(),
                    enabled: loaded.should_be_enabled(settings)
                        && loaded.is_supported(&self.version, self.headless),
                })
                .collect(),
        );
    }

    pub fn get_mod_cause(&self, crash: &Crash) -> Option<&ModInfo> {
        let mods = self.mods.as_ref()?;
        for line in crash.trace.lines() {
            let line = line.trim();
            let frame = line
                .strip_prefix("at ")
                .and_then(|frame| frame.split_once('('));
            let class =
                frame.and_then(|(method, _)| method.rsplit_once('.').map(|(class, _)| class));
            if class.is_some_and(|class| {
                matches!(
                    class.split('.').next(),
                    Some("mindustry" | "arc" | "java" | "javax" | "sun" | "jdk")
                )
            }) {
                continue;
            }
            // ScriptError displays the source as "<mod>/<file>.js: <message>";
            // Java stack frames put the same source inside parentheses.
            let source = frame
                .map_or(line, |(_, source)| source)
                .split(':')
                .next()
                .unwrap();
            for loaded in mods {
                if class
                    .zip(loaded.main.as_deref())
                    .is_some_and(|(class, main)| get_matches(main, class) > 0)
                    || (source.ends_with(".js")
                        && source
                            .strip_prefix(&loaded.name)
                            .is_some_and(|rest| rest.starts_with('/')))
                {
                    return Some(loaded);
                }
            }
        }
        None
    }

    pub fn create_report(&self, crash: &Crash, state: Option<&GameState>) -> io::Result<String> {
        let cause = self.get_mod_cause(crash);
        let mut report = match cause {
            None => "Mindustry has crashed. How unfortunate.\n".to_owned(),
            Some(loaded) => format!(
                "The mod '{}' ({}) has caused Mindustry to crash.\n",
                loaded.display_name, loaded.name
            ),
        };
        if self.mods.as_ref().is_some_and(Vec::is_empty) && self.version.build != -1 {
            writeln!(report, "Report this at {REPORT_ISSUE_URL}\n").unwrap();
        }
        writeln!(report, "{}", version_line(&self.version, self.headless)).unwrap();
        let date =
            format_crash_date(jiff::Timestamp::now().as_millisecond()).map_err(io::Error::other)?;
        writeln!(report, "Date: {date}").unwrap();
        writeln!(
            report,
            "OS: {} x{} ({})",
            std::env::consts::OS,
            usize::BITS,
            std::env::consts::ARCH
        )
        .unwrap();
        if let Some(gl) = &self.gl_version {
            writeln!(report, "GL Version: {gl}").unwrap();
        }
        if let Some(api) = self.android_api {
            writeln!(report, "Android API level: {api}").unwrap();
        }
        if let Some(java) = &self.java_version {
            writeln!(report, "Java Version: {java}").unwrap();
        } else {
            report.push_str("Runtime: Rust native\n");
        }
        if let Some(mb) = available_memory_mb() {
            writeln!(report, "Runtime Available Memory: {mb}mb").unwrap();
        }
        writeln!(report, "Cores: {}", thread::available_parallelism()?).unwrap();
        if let Some(loaded) = cause {
            writeln!(
                report,
                "Likely Cause: {} ({} v{})",
                loaded.display_name, loaded.name, loaded.version
            )
            .unwrap();
        }
        if let Some(mods) = &self.mods {
            let enabled = mods
                .iter()
                .filter(|loaded| loaded.enabled)
                .map(|loaded| format!("{}:{}", loaded.name, loaded.version))
                .collect::<Vec<_>>();
            report.push_str("Mods: ");
            if enabled.is_empty() {
                report.push_str("none (vanilla)");
            } else {
                report.push_str(&enabled.join(", "));
            }
        } else {
            report.push_str("<no mod init>");
        }
        report.push_str("\n\n\n");
        report.push_str(&crash.trace);
        if let Some(state) = state {
            let data = state.data.borrow();
            let patches = data
                .assets
                .iter()
                .filter_map(|asset| match asset {
                    Asset::Patch(patch) => Some(patch.patch.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if !patches.is_empty() {
                writeln!(report, "\n\nPatches: \n{}", patches.join("\n---\n")).unwrap();
            }
        }
        Ok(report)
    }

    fn write(&self, name: String, crash: &Crash, state: Option<&GameState>) -> io::Result<PathBuf> {
        let directory = std::path::absolute(self.data_directory.join("crashes"))?;
        fs::create_dir_all(&directory)?;
        let path = directory.join(name);
        fs::write(&path, self.create_report(crash, state)?)?;
        Ok(path)
    }

    pub fn log(&self, crash: &Crash, state: Option<&GameState>) -> io::Result<PathBuf> {
        let millis = jiff::Timestamp::now().as_millisecond();
        self.write(format!("crash_{millis}.txt"), crash, state)
    }

    pub fn handle(
        &mut self,
        crash: &Crash,
        mut runtime: Option<Runtime<'_>>,
        saved: impl FnOnce(&std::path::Path, Option<&ModInfo>),
    ) {
        crate::arc::util::log::error!("{}", crash.trace);
        if let Some(runtime) = runtime.as_mut() {
            let _ = runtime.settings.manual_save();
            self.record_mods(runtime.mods, runtime.settings);
        }
        let username = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" });
        if username.as_deref() == Ok("anuke") && self.version.modifier != "steam" {
            return;
        }
        let date = jiff::Zoned::now().strftime("%m_%d_%Y_%H_%M_%S").to_string();
        match self.write(
            format!("crash-report-{date}.txt"),
            crash,
            runtime.as_ref().map(|runtime| runtime.state),
        ) {
            Ok(path) => saved(&path, self.get_mod_cause(crash)),
            Err(error) => {
                crate::arc::util::log::error!("Failed to save local crash report: {error}")
            }
        }
        if let Some(runtime) = runtime {
            let _ = runtime.net.dispose();
        }
    }
}

pub fn version_line(version: &Version, headless: bool) -> String {
    let mut line = format!("Version: {}", version.combined());
    if version.build_date != "unknown" {
        write!(line, " (Built {})", version.build_date).unwrap();
    }
    if headless {
        line.push_str(" (Server)");
    }
    line
}

fn get_matches(main: &str, class: &str) -> usize {
    let mut matches = 0;
    for (index, (a, b)) in main.split('.').zip(class.split('.')).enumerate() {
        if a != b {
            return index;
        }
        if !matches!(a, "net" | "org" | "com" | "io") {
            matches += 1;
        }
    }
    matches
}

#[cfg(windows)]
fn available_memory_mb() -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatus {
        length: u32,
        load: u32,
        total_physical: u64,
        available_physical: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }
    let mut status = MemoryStatus {
        length: std::mem::size_of::<MemoryStatus>() as u32,
        ..Default::default()
    };
    // MEMORYSTATUSEX reports the native process's remaining commit allowance.
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0)
        .then_some(status.available_page_file / 1024 / 1024)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn available_memory_mb() -> Option<u64> {
    let memory = fs::read_to_string("/proc/meminfo").ok()?;
    let kb = memory
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    Some(kb.split_whitespace().next()?.parse::<u64>().ok()? / 1024)
}

#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
fn available_memory_mb() -> Option<u64> {
    None
}
