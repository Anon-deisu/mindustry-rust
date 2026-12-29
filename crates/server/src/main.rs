// Source: server/src/mindustry/server/ServerLauncher.java
mod commands;
mod config;
mod crash_handler;
mod headless_clock;
mod headless_effects;
mod maps;
mod native_memory;
mod rule_file;
mod runtime;
mod save_hooks;
mod server_control;
mod server_launcher;
mod server_log;
mod server_network;
mod socket_input;
mod terminal;

fn main() {
    std::panic::set_hook(Box::new(|panic| {
        eprintln!("{panic}");
        if let Err(error) =
            crash_handler::write_report(&panic.to_string(), &crash_handler::current_version())
        {
            eprintln!("Failed to save local crash report: {error}");
        }
    }));
    if let Err(error) = server_launcher::ServerLauncher::run(std::env::args().skip(1).collect()) {
        eprintln!("[E] {error}");
        if let Err(report_error) =
            crash_handler::write_report(&error.to_string(), &crash_handler::current_version())
        {
            eprintln!("Failed to save local crash report: {report_error}");
        }
        std::process::exit(1);
    }
}
