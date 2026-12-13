// Source: core/src/mindustry/net/CrashHandler.java (headless report/log path)
// Source: server/src/mindustry/server/ServerLauncher.java (uncaught failure handler)
use std::{fs, io, path::PathBuf};

pub fn write_report(error: &str) -> io::Result<PathBuf> {
    let date = chrono::Local::now();
    let folder = PathBuf::from("config/crashes");
    fs::create_dir_all(&folder)?;
    let file = folder.join(format!(
        "crash-report-{}.txt",
        date.format("%m_%d_%Y_%H_%M_%S")
    ));
    let report = format!(
        "Mindustry has crashed. How unfortunate.\nVersion: {} (Rust port, Server)\nUpstream: 19a0f40d44514f4802a8b79770456e7e32e34da0\nDate: {}\nOS: {} ({})\nCores: {}\n\n{error}\n\n{}\n",
        mindustry::core::Version::current().combined(),
        date.format("%B %-d, %Y %H:%M:%S %p"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism()?.get(),
        std::backtrace::Backtrace::force_capture()
    );
    fs::write(&file, report)?;
    Ok(file)
}
