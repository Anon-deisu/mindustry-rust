// Source: server/src/mindustry/server/ServerLauncher.java
// Source: Arc/backends/backend-headless/src/arc/backend/headless/HeadlessApplication.java
use crate::{runtime::ServerRuntime, server_control::ServerControl};
use std::{
    io::{self, BufRead},
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub struct ServerLauncher;
impl ServerLauncher {
    pub fn run(args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
        let mut graphics = crate::headless_clock::HeadlessClock::new();
        let assets = match std::env::var_os("MINDUSTRY_ASSETS") {
            Some(path) => PathBuf::from(path),
            None => {
                let executable = std::env::current_exe()?;
                let bin = executable.parent().unwrap();
                // Cargo places the profile directly under target or one build directory deeper.
                let target = if bin.ends_with("debug") || bin.ends_with("release") {
                    bin.ancestors().skip(1).take(2).find(|dir| dir.ends_with("target"))
                } else {
                    None
                };
                match target {
                    Some(dir) => dir.join("assets"),
                    None => bin.join("target/assets"),
                }
            }
        };
        let runtime = ServerRuntime::initialize(PathBuf::from("config"), assets)?;
        let mut server = ServerControl::new(runtime)?;
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("Server Controls".into())
            .spawn(move || {
                for line in io::stdin().lock().lines() {
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            })?;
        server.runtime.server_loaded()?;
        server.log("Server loaded. Type 'help' for help.")?;
        let mut commands = Vec::new();
        if !args.is_empty() {
            commands.extend(args.join(" ").split(',').map(str::to_owned));
        }
        let startup = server
            .runtime
            .settings
            .get_string("startCommands")
            .unwrap()
            .to_owned();
        if !startup.is_empty() {
            commands.extend(startup.split(',').map(str::to_owned));
        }
        for command in commands {
            server.handle_command(&command)?;
        }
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
            for line in receiver.try_iter() {
                server.handle_command(&line?)?;
            }
            graphics.begin_frame();
            server.runtime.frames_per_second = graphics.frames_per_second;
            server.update(graphics.delta_time)?;
            graphics.update_time(Instant::now());
        }
        server.dispose()?;
        Ok(())
    }
}
