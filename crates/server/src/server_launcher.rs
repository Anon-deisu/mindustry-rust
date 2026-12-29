// Source: server/src/mindustry/server/ServerLauncher.java
// Source: Arc/backends/backend-headless/src/arc/backend/headless/HeadlessApplication.java
use crate::{
    runtime::ServerRuntime,
    server_control::{ServerControl, ServerTask},
    server_log, terminal,
};
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

pub struct ServerLauncher;
impl ServerLauncher {
    pub fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
        server_log::launcher();
        let mut graphics = crate::headless_clock::HeadlessClock::new();
        let assets = match std::env::var_os("MINDUSTRY_ASSETS") {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../reference/Mindustry/core/assets"),
        };
        let runtime = ServerRuntime::initialize(PathBuf::from("config"), assets)?;
        crate::crash_handler::set_version(runtime.version.clone());
        let mut server = ServerControl::new(runtime)?;
        server.post(ServerTask::Startup(args));
        server.runtime.server_loaded()?;
        server.flush_script_logs()?;
        let commands = server.handler.get_command_list().into_iter()
            .map(|command| command.text.clone())
            .collect();
        let (receiver, printer) = terminal::start(commands)?;
        server.logger.printer = printer;
        server.log("Server loaded. Type 'help' for help.")?;
        let tick = Duration::from_nanos((1.0f32 / 60.0 * 1_000_000_000.0) as u64);
        let mut target = Instant::now() + tick;
        while !server.exit {
            let now = Instant::now();
            if let Some(sleep) = target.checked_duration_since(now) {
                thread::sleep(sleep);
                target += tick;
            } else {
                target = now + tick;
            }
            for task in receiver.try_iter() {
                server.post(task?);
            }
            server.run_app_tasks()?;
            graphics.begin_frame();
            server.runtime.frames_per_second = graphics.frames_per_second;
            server.update(graphics.delta_time)?;
            server.flush_logs()?;
            graphics.update_time(Instant::now());
        }
        server.dispose()?;
        Ok(())
    }
}
