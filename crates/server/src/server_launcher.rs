// Source: server/src/mindustry/server/ServerLauncher.java
// Source: Arc/backends/backend-headless/src/arc/backend/headless/HeadlessApplication.java
use crate::{
    runtime::ServerRuntime,
    server_control::{ServerControl, ServerTask, Shutdown},
    server_log, terminal,
};
use mindustry::net::be_control::{BeControl, Event, UPDATE_INTERVAL};
use std::{
    cell::RefCell,
    io,
    path::PathBuf,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

pub struct ServerLauncher;
impl ServerLauncher {
    pub fn run(
        args: Vec<String>,
        control: &mut Option<ServerControl>,
        crash: &mut mindustry::net::crash_handler::CrashHandler,
    ) -> Result<(), Box<dyn std::error::Error>> {
        server_log::launcher();
        let mut graphics = crate::headless_clock::HeadlessClock::new();
        let assets = match std::env::var_os("MINDUSTRY_ASSETS") {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../reference/Mindustry/core/assets"),
        };
        let runtime = ServerRuntime::initialize_for_launch(PathBuf::from("config"), assets, crash)?;
        let server = control.insert(ServerControl::new(runtime)?);
        server.post(ServerTask::Startup(args));
        server.init_plugins()?;
        server.runtime.server_loaded()?;
        server.plugins_server_loaded()?;
        let updates = init_be_control(server);
        server.flush_logs()?;
        let (mut input, printer) = terminal::start()?;
        server.logger.printer = printer;
        server.log("Server loaded. Type 'help' for help.")?;
        server.init_net_server()?;
        let tick = Duration::from_nanos((1.0f32 / 60.0 * 1_000_000_000.0) as u64);
        let mut target = Instant::now() + tick;
        while server.shutdown != Shutdown::Exited {
            let now = Instant::now();
            if let Some(sleep) = target.checked_duration_since(now) {
                thread::sleep(sleep);
                target += tick;
            } else {
                target = now + tick;
            }
            input.post_commands(server)?;
            server.run_app_tasks()?;
            if server.shutdown == Shutdown::Running {
                input.prompt(server)?;
            }
            if let Some(updates) = &updates {
                poll_be_control(server, &mut updates.borrow_mut())?;
            }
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

// Source: core/src/mindustry/net/BeControl.java (headless)
fn init_be_control(server: &ServerControl) -> Option<Rc<RefCell<BeControl>>> {
    let version = &server.runtime.version;
    if !BeControl::active(version, false) {
        return None;
    }
    let control = Rc::new(RefCell::new(BeControl::new(version, true)));
    let updates = control.clone();
    server.runtime.logic.world.app_tasks.timer().schedule_repeating(
        mindustry::entities::application_tasks::ApplicationTask::Runnable(Rc::new(move || {
            if let Err(error) = updates.borrow().check_update(false, |url| {
                ureq::get(url)
                    .header("User-Agent", "Mindustry")
                    .call()?
                    .body_mut()
                    .read_to_string()
            }) {
                mindustry::arc::util::log::error!("{error}");
            }
        })),
        UPDATE_INTERVAL,
        UPDATE_INTERVAL,
        -1,
    );
    Some(control)
}

fn poll_be_control(server: &mut ServerControl, updates: &mut BeControl) -> io::Result<()> {
    while let Some(event) = updates.poll() {
        match event {
            Event::Checked { update: None, .. } => {}
            Event::Checked { update: Some(build), .. } => {
                server.log(&format!(
                    "&lcA new update is available: &lyBleeding Edge build {} (upstream Java server)",
                    build.number
                ))?;
                if server.runtime.settings.get_bool("autoUpdate") {
                    server.log("&lcDownloading the Java build only. The native server will not restart.")?;
                    if let Err(error) = updates.download(build, &server.runtime.data_directory, |url| {
                        let body = ureq::get(url).header("User-Agent", "Mindustry").call()?.into_body();
                        Ok((body.content_length().unwrap_or(0), body.into_reader()))
                    }) {
                        server.log(&format!("[E] {error}"))?;
                    }
                }
            }
            Event::Size(length) => {
                server.log(&format!("&ly| Size: {:.2} MB.", length as f32 / 1024.0 / 1024.0))?;
            }
            Event::Saved(Ok(path)) => {
                server.log(&format!("&lcJava server build saved to {}.", path.display()))?;
            }
            Event::Saved(Err(error)) => server.log(&format!("[E] {error}"))?,
        }
    }
    Ok(())
}
