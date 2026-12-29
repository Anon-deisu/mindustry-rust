// Source: server/src/mindustry/server/ServerControl.java
// Source: Arc/backends/backend-headless/src/arc/backend/headless/HeadlessApplication.java (post, exit)
#[path = "server_plugins.rs"]
mod plugins;

use crate::{
    commands,
    config,
    maps::ShuffleMode,
    rule_file,
    runtime::ServerRuntime,
    server_log::{self, ServerLog},
    socket_input::{SocketEvent, SocketInput},
};
use mindustry::{
    arc::{events::EventListener, settings::SettingValue, util::TimerTask},
    core::{State, net_server::dispatch_administration_events, simulation_events::SimulationEvents},
    entities::application_tasks::ApplicationTask,
    game::{Gamemode, Team, event_type::GameOverEvent},
    io::SaveOptions,
    net::administration::Administration,
};
use std::{
    cell::{Cell, RefCell},
    fs, io,
    path::PathBuf,
    rc::Rc,
};

const DEFAULT_RULES: &str =
    "reactorExplosions: false\nlogicUnitBuild: false\nlogicUnitDeconstruct: false";

fn mod_state(state: mindustry::modding::mods::ModState) -> String {
    serde_json::to_value(state).unwrap().as_str().unwrap().into()
}

#[derive(Clone)]
pub enum ServerTask {
    Startup(Vec<String>),
    Command(String),
    Save(PathBuf, SaveOptions),
    Load(PathBuf),
    Reload(mindustry::maps::Map),
    SaveSettings,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shutdown {
    Running,
    Posted,
    Exited,
}

pub struct ServerControl {
    pub runtime: ServerRuntime,
    pub handler: mindustry::arc::util::command_handler::CommandHandler<commands::Runner>,
    pub shutdown: Shutdown,
    pub last_mode: Gamemode,
    pub in_game_over_wait: bool,
    game_overs: Rc<RefCell<Vec<mindustry::TeamId>>>,
    suggested: Option<String>,
    next_game: Option<TimerTask>,
    current_task: Rc<Cell<Option<ServerTask>>>,
    socket: Option<SocketInput>,
    pub logger: ServerLog,
}
impl ServerControl {
    pub fn new(mut runtime: ServerRuntime) -> io::Result<Self> {
        let debug = runtime.settings.get_bool("debug");
        runtime.settings.put("debug", SettingValue::Bool(debug));
        let rules_file = runtime.data_directory.join("rules.hjson");
        if !rules_file.exists() && !runtime.settings.has("globalrules") {
            fs::write(&rules_file, DEFAULT_RULES)?;
        }
        let last_mode = Gamemode::ALL
            .into_iter()
            .find(|mode| mode.name() == runtime.settings.get_string("lastServerMode").unwrap())
            .unwrap_or(Gamemode::Survival);
        // Logic also delivers GameOverEvent to scripts. Listen to the real
        // simulation bus so consuming that script queue cannot suppress a round.
        let game_overs = Rc::new(RefCell::new(Vec::new()));
        let winners = game_overs.clone();
        runtime.simulation_events.on(
            &EventListener::<SimulationEvents, GameOverEvent>::new(move |_, _, event| {
                winners.borrow_mut().push(event.winner);
                Ok(())
            }),
        );
        let mut control = Self {
            runtime,
            handler: commands::handler(),
            shutdown: Shutdown::Running,
            last_mode,
            in_game_over_wait: false,
            game_overs,
            suggested: None,
            next_game: None,
            current_task: Rc::new(Cell::new(None)),
            socket: None,
            logger: ServerLog::default(),
        };
        control.register_plugin_commands()?;
        ServerLog::install(debug);
        if control.runtime.version.build == -1 {
            control.log("[W] &lyYour server is running a custom build, which means that client checking is disabled.")?;
            control.log("[W] &lyIt is highly advised to specify which version you're using by building with gradle args &lb&fb-Pbuildversion=&lr<build>")?;
        }
        if let Some(previous) = control
            .runtime
            .settings
            .get_string("globalrules")
            .map(str::to_owned)
        {
            match rule_file::migrate(&rules_file, &previous) {
                Ok(()) => control.runtime.settings.remove("globalrules"),
                Err(error) => control.log(&format!("[E] Failed to load previous global rules: {error}"))?,
            }
        }
        control.runtime.logic.world.app_tasks.timer().schedule_repeating(
            control.runnable(ServerTask::SaveSettings),
            60.0,
            60.0,
            -1,
        );
        for message in std::mem::take(&mut control.runtime.initial_messages) {
            control.log(&message)?;
        }
        let loaded = control.runtime.mods.ordered_mods().len();
        if loaded > 0 {
            control.log(&format!("{loaded} mods loaded."))?;
        }
        let disabled: Vec<_> = control.runtime.mods.mods.iter()
            .filter(|loaded| !loaded.enabled())
            .map(|loaded| format!(
                "[E] - {} ({})",
                loaded.meta.name.as_deref().unwrap_or("null"),
                mod_state(loaded.state)
            ))
            .collect();
        if !disabled.is_empty() {
            control.log(&format!("[E] There were errors loading {} mod(s):", disabled.len()))?;
            for line in disabled {
                control.log(&line)?;
            }
        }
        control.toggle_socket()?;
        Ok(control)
    }
    pub fn log(&mut self, text: &str) -> io::Result<()> {
        server_log::message(text);
        self.flush_logs()
    }
    pub fn flush_logs(&mut self) -> io::Result<()> {
        self.logger.flush(&self.runtime.settings, &mut self.socket)
    }
    // The runnable shares the canonical Core.app queue with simulation tasks.
    // Dispatch it at that exact position after releasing Logic's mutable borrow.
    fn runnable(&self, task: ServerTask) -> ApplicationTask {
        let current = self.current_task.clone();
        ApplicationTask::Runnable(Rc::new(move || current.set(Some(task.clone()))))
    }
    pub fn post(&mut self, task: ServerTask) {
        if matches!(task, ServerTask::Exit) {
            self.shutdown = Shutdown::Posted;
        }
        self.runtime.logic.world.app_tasks.post(self.runnable(task));
    }
    pub fn run_app_tasks(&mut self) -> io::Result<()> {
        if let Some(mut socket) = self.socket.take() {
            match socket.poll() {
                Ok(events) => {
                    for event in events {
                        match event {
                            SocketEvent::Connected(address) => self.log(&format!(
                                "Received command socket connection: /{address}"
                            ))?,
                            SocketEvent::Command(command) => self.post(ServerTask::Command(command)),
                            SocketEvent::Disconnected(address) => self.log(&format!(
                                "Lost command socket connection: /{address}"
                            ))?,
                        }
                    }
                    self.socket = Some(socket);
                }
                Err(error) => self.socket_error(error)?,
            }
        }
        let queue = self.runtime.logic.world.app_tasks.clone();
        queue.try_run(|task| {
            self.runtime
                .with_runtime_services(|logic, services| logic.run_app_task(task, services))?;
            if let Some(task) = self.current_task.take() {
                self.run_task(task)?;
            }
            // Save, load and map changes can register/remove commands from
            // event listeners. The next Core.app runnable sees those changes.
            self.take_java_server_commands()
        })
    }
    fn run_task(&mut self, task: ServerTask) -> io::Result<()> {
        match task {
            ServerTask::Startup(args) => self.run_startup(&args)?,
            ServerTask::Command(command) => self.handle_command(&command)?,
            ServerTask::Save(file, options) => {
                self.runtime.save_game(&file, &options)?;
                self.log(&format!("Saved to {}.", file.display()))?;
            }
            ServerTask::Load(file) => {
                match self.runtime.load_save(&file) {
                    Ok(()) => {
                        self.runtime.logic.state.rules.sector = None;
                        self.runtime.logic.units.rules.sector = None;
                        self.log("Save loaded.")?;
                        self.runtime.set_state(State::Playing)?;
                        self.open_server()?;
                    }
                    Err(_) => self.log("[E] Failed to load save. Outdated or corrupt file.")?,
                }
            }
            ServerTask::Reload(map) => {
                self.next_game = None;
                match self.runtime.reload_map(map, self.last_mode) {
                    Ok(()) => self.in_game_over_wait = false,
                    Err(error) => {
                        self.log(&format!("[E] {error}"))?;
                        self.runtime.network.close_server()?;
                    }
                }
            }
            ServerTask::SaveSettings => {
                self.runtime
                    .net_server
                    .admins
                    .force_save(&mut self.runtime.settings)?;
                self.runtime.settings.force_save()?;
            }
            ServerTask::Exit => self.shutdown = Shutdown::Exited,
        }
        Ok(())
    }
    fn run_startup(&mut self, args: &[String]) -> io::Result<()> {
        use mindustry::arc::util::command_handler::ResponseType;

        if self.runtime.settings.get_bool("autoUpdate") {
            let file = self.runtime.data_directory.join("saves/autosavebe.msav");
            if file.exists() {
                match self.runtime.load_save(&file) {
                    Ok(()) => {
                        self.log("Auto-save loaded.")?;
                        self.runtime.set_state(State::Playing)?;
                        self.open_server()?;
                    }
                    Err(error) => self.log(&format!("[E] {error}"))?,
                }
                self.take_java_server_commands()?;
            }
        }

        // Java String.split(",") keeps interior empty arguments but drops
        // trailing empty entries. Both lists are read before either is run.
        let command_line = args.join(" ");
        let startup = self
            .runtime
            .settings
            .get_string("startCommands")
            .unwrap()
            .to_owned();
        let mut commands = Vec::new();
        for (text, is_argument) in [(command_line.as_str(), true), (startup.as_str(), false)] {
            if (is_argument && args.is_empty()) || (!is_argument && text.is_empty()) {
                continue;
            }
            let start = commands.len();
            commands.extend(text.split(','));
            // For the single empty argument Java finds no delimiter, so split
            // returns the original empty string rather than an empty array.
            if !text.is_empty() {
                while commands.len() > start && commands.last() == Some(&"") {
                    commands.pop();
                }
            }
            let count = commands.len() - start;
            if is_argument {
                self.log(&format!("Found {count} command-line arguments to parse."))?;
            } else {
                self.log(&format!("Found {count} startup commands."))?;
            }
        }
        for line in commands {
            let response = self.handler.parse(line);
            let invalid = match response.response_type {
                ResponseType::NoCommand => "noCommand",
                ResponseType::UnknownCommand => "unknownCommand",
                ResponseType::FewArguments => "fewArguments",
                ResponseType::ManyArguments => "manyArguments",
                ResponseType::Valid => {
                    let name = response.command.unwrap().runner;
                    let arguments = response.arguments;
                    self.run_command(name, &arguments)?;
                    continue;
                }
            };
            self.log(&format!("[E] Invalid command argument sent: '{line}': {invalid}"))?;
            self.log("[E] Argument usage: <command-1> <command1-args...>,<command-2> <command-2-args2...>")?;
        }
        Ok(())
    }
    pub fn handle_command(&mut self, line: &str) -> io::Result<()> {
        use mindustry::arc::util::command_handler::ResponseType;
        let response = self.handler.parse(line);
        let command = match response.response_type {
            ResponseType::NoCommand => return Ok(()),
            ResponseType::UnknownCommand => {
                let name = response.run_command.unwrap();
                if let Some(command) = commands::closest(&self.handler, name) {
                    self.suggested = Some(line.replace(name, command));
                    self.log(&format!("[E] Command not found. Did you mean \"{command}\"?"))?;
                } else {
                    self.log("[E] Invalid command. Type 'help' for help.")?;
                }
                return Ok(());
            }
            ResponseType::FewArguments | ResponseType::ManyArguments => {
                let command = response.command.unwrap();
                let message = format!(
                    "[E] Too {} command arguments. Usage: {} {}",
                    if response.response_type == ResponseType::FewArguments {
                        "few"
                    } else {
                        "many"
                    },
                    command.text,
                    command.param_text
                );
                self.log(&message)?;
                return Ok(());
            }
            ResponseType::Valid => response.command.unwrap().runner,
        };
        let arguments = response.arguments;
        self.run_command(command, &arguments)?;
        self.suggested = None;
        Ok(())
    }
    fn run_command(&mut self, command: commands::Runner, arguments: &[&str]) -> io::Result<()> {
        let name = match command {
            commands::Runner::Builtin(name) => name,
            commands::Runner::Plugin(callback) => {
                return self.run_plugin_command(callback, arguments);
            }
        };
        match self.execute(name, arguments) {
            Ok(lines) => {
                for line in lines {
                    self.log(&line)?;
                }
            }
            Err(error) => self.log(&format!("[E] {error}"))?,
        }
        self.take_java_server_commands()
    }
    fn require_game(&self) -> io::Result<()> {
        if self.runtime.logic.state.is_menu() {
            Err(io::Error::other("Not hosting. Host a game first."))
        } else {
            Ok(())
        }
    }
    fn execute(&mut self, name: &str, args: &[&str]) -> io::Result<Vec<String>> {
        let mut output = Vec::new();
        match name {
            "help" => return commands::help(&self.handler, args.first().copied()),
            "version" => {
                let version = &self.runtime.version;
                let revision = if version.revision == 0 {
                    String::new()
                } else {
                    format!(".{}", version.revision)
                };
                output.push(format!(
                    "Version: Mindustry {}-{} {} / build {}{revision}",
                    version.number, version.modifier, version.kind, version.build
                ));
                if let Some(provider) = self.runtime.mods.java_provider() {
                    output.push(format!("Java Version: {}", provider.java_version()?));
                }
            }
            "exit" => {
                self.log("Shutting down server.")?;
                self.runtime.network.dispose()?;
                self.post(ServerTask::Exit);
            }
            "stop" => {
                self.runtime.network.close_server()?;
                self.cancel_play_task();
                self.runtime.set_state(State::Menu)?;
                output.push("Stopped server.".into());
            }
            "host" => {
                if self.runtime.logic.state.is_game() {
                    return Err(io::Error::other(
                        "Already hosting. Type 'stop' to stop hosting first.",
                    ));
                }
                self.cancel_play_task();
                let mode = if args.len() > 1 {
                    Gamemode::ALL
                        .into_iter()
                        .find(|mode| mode.name() == args[1])
                        .ok_or_else(|| {
                            io::Error::other(format!("No gamemode '{}' found.", args[1]))
                        })?
                } else {
                    Gamemode::Survival
                };
                let map = if let Some(name) = args.first() {
                    Some(self.runtime.maps.find(name).cloned().ok_or_else(|| {
                        io::Error::other(format!("No map with name '{name}' found."))
                    })?)
                } else {
                    let next = self.runtime.maps.shuffled(
                        mode,
                        &self.runtime.logic.state.map,
                        &mut self.runtime.logic.world.rng,
                    );
                    if let Some(map) = &next {
                        self.log(&format!("Randomized next map to be {}.", map.plain_name()))?;
                    }
                    next
                };
                self.log("Loading map...")?;
                self.runtime.reset_game()?;
                if let Some(map) = map {
                    self.last_mode = mode;
                    self.runtime
                        .settings
                        .put("lastServerMode", SettingValue::String(mode.name().into()));
                    self.runtime.load_map(map, mode)?;
                    self.log("Map loaded.")?;
                    self.open_server()?;
                }
            }
            "maps" => {
                let custom = args.is_empty() || matches!(args[0], "all" | "custom");
                let builtin = !args.is_empty() && matches!(args[0], "all" | "default");
                let maps = &self.runtime.maps.all;
                let mut selected = maps.iter().filter(|map| custom && map.custom)
                    .chain(maps.iter().filter(|map| builtin && map.is_default()))
                    .peekable();
                if maps.is_empty() {
                    output.push("No maps found.".into());
                } else if selected.peek().is_none() {
                    output.push(
                        "No custom maps loaded. &fiTo display built-in maps, use the \"all\" argument."
                            .into(),
                    );
                } else {
                    output.push("Maps:".into());
                    output.extend(selected.map(|map| {
                        let name = map.plain_name().replace(' ', "_");
                        if map.custom {
                            let file = map.file.file_name().unwrap().to_string_lossy();
                            format!("  {name} ({file}): &fiCustom / {}x{}", map.width, map.height)
                        } else {
                            format!("  {name}: &fiDefault / {}x{}", map.width, map.height)
                        }
                    }));
                }
                output.push(format!(
                    "Map directory: &fi{}",
                    std::path::absolute(&self.runtime.maps.custom_directory)?.display()
                ));
            }
            "reloadmaps" => {
                let before_maps = self.runtime.maps.all.len();
                output.extend(
                    self.runtime
                        .maps
                        .reload(self.runtime.version.build, &self.runtime.mods)?,
                );
                let after_maps = self.runtime.maps.all.len();
                if after_maps > before_maps {
                    output.push(format!(
                        "{} new map(s) found and reloaded.",
                        after_maps - before_maps
                    ));
                } else if after_maps < before_maps {
                    output.push(format!("{} old map(s) deleted.", before_maps - after_maps));
                } else {
                    output.push("Maps reloaded.".into());
                }
            }
            "reloadassets" => {
                output.extend(self.runtime.reload_assets()?);
                if self.runtime.data_assets.is_empty() {
                    output.push("[E] No valid asset files found.".into());
                }
            }
            "status" => {
                let state = &self.runtime.logic.state;
                if state.is_menu() {
                    output.push("Status: &rserver closed".into());
                } else {
                    output.push("Status:".into());
                    output.push(format!(
                        "  Playing on map &fi{} / Wave {}",
                        commands::capitalize(&state.map.plain_name()),
                        state.wave
                    ));
                    if state.rules.waves {
                        output.push(format!(
                            "  {} seconds until next wave.",
                            (state.wavetime / 60.0) as i32
                        ));
                    }
                    output.push(format!(
                        "  {} units / {} enemies",
                        self.runtime.logic.units.units.len(),
                        state.enemies
                    ));
                    output.push(format!(
                        "  {} FPS, {} MB used.",
                        self.runtime.frames_per_second,
                        crate::native_memory::megabytes()?
                    ));
                    let players: Vec<_> = self.runtime.logic.players.iter_group().collect();
                    if players.is_empty() {
                        output.push("  No players connected.".into());
                    } else {
                        output.push(format!("  Players: {}", players.len()));
                        for player in players {
                            let connection = self
                                .runtime
                                .network
                                .connections
                                .values()
                                .find(|connection| connection.player == Some(player.id))
                                .ok_or_else(|| {
                                    io::Error::other("Server player has no NetConnection")
                                })?;
                            output.push(format!(
                                "    {} {} / {}",
                                if player.admin { "&r[A]&c" } else { "&b[P]&c" },
                                player.plain_name(),
                                connection.uuid
                            ));
                        }
                    }
                }
            }
            "mods" => {
                if self.runtime.mods.mods.is_empty() {
                    output.push("No mods found.".into());
                } else {
                    output.push("Mods:".into());
                }
                for loaded in &self.runtime.mods.mods {
                    output.push(format!(
                        "  {} &fi{} {}",
                        loaded.meta.display_name.as_deref().unwrap_or("null"),
                        loaded.meta.version.as_deref().unwrap_or("null"),
                        if loaded.enabled() {
                            String::new()
                        } else {
                            format!(" &lr({})", mod_state(loaded.state))
                        }
                    ));
                }
                output.push(format!(
                    "Mod directory: &fi{}",
                    std::path::absolute(&self.runtime.mods.directory)?.display()
                ));
            }
            "mod" => {
                let loaded = self.runtime.mods.mods.iter().find(|loaded| {
                    loaded
                        .meta
                        .name
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(args[0]))
                });
                if let Some(loaded) = loaded {
                    output.push(format!(
                        "Name: {}",
                        loaded.meta.display_name.as_deref().unwrap_or("null")
                    ));
                    output.push(format!("Internal Name: {}", loaded.name));
                    output.push(format!(
                        "Version: {}",
                        loaded.meta.version.as_deref().unwrap_or("null")
                    ));
                    output.push(format!(
                        "Author: {}",
                        loaded.meta.author.as_deref().unwrap_or("null")
                    ));
                    output.push(format!("Path: {}", loaded.file.display()));
                    output.push(format!(
                        "Description: {}",
                        loaded.meta.description.as_deref().unwrap_or("null")
                    ));
                } else {
                    output.push(format!("No mod with name '{}' found.", args[0]));
                }
            }
            "js" => {
                let result = self.runtime.run_script_console(args[0]);
                self.flush_logs()?;
                output.push(format!("&fi&lw&fb{result}"));
            }
            "say" => {
                self.require_game()?;
                self.runtime
                    .send_message(&format!("[scarlet][[Server]:[] {}", args[0]))?;
                output.push(format!("&fi&lcServer: &fr&lw{}", args[0]));
            }
            "pause" => {
                if self.runtime.logic.state.is_menu() {
                    return Err(io::Error::other("Cannot pause without a game running."));
                }
                self.runtime.auto_paused = false;
                self.runtime.set_state(if args[0] == "on" {
                    State::Paused
                } else {
                    State::Playing
                })?;
                output.push(
                    if args[0] == "on" {
                        "Game paused."
                    } else {
                        "Game unpaused."
                    }
                    .into(),
                );
            }
            "rules" => {
                let path = self.runtime.data_directory.join("rules.hjson");
                let mut rules = rule_file::read(&path)?;
                if args.is_empty() {
                    output.push(format!("Rules:\n{}", rule_file::render(&rules)));
                } else {
                    if args.len() < 2 {
                        return Err(io::Error::other(
                            "Invalid usage. Specify which rule to remove or add.",
                        ));
                    }
                    match args[0] {
                        "remove" => {
                            rules.shift_remove(args[1]).ok_or_else(|| {
                                io::Error::other("Rule not defined, so not removed.")
                            })?;
                            output.push(format!("Rule '{}' removed.", args[1]));
                        }
                        "add" => {
                            if args.len() < 3 {
                                return Err(io::Error::other(
                                    "Missing last argument. Specify which value to set the rule to.",
                                ));
                            }
                            let value = rule_file::command_value(args[2])
                                .and_then(|(value, display)| {
                                    self.runtime.logic.state.rules.read_named_json_field(
                                        args[1],
                                        &value,
                                        &self.runtime.content,
                                    )?;
                                    Ok((value, display))
                                });
                            match value {
                                Ok((value, display)) => {
                                    let logic = &mut self.runtime.logic;
                                    if args[1] == "objectives" {
                                        logic.state.rules.objectives.bind_texture_buildings(&logic.world);
                                    }
                                    logic.units.rules = logic.state.rules.clone();
                                    output.push(format!("Changed rule: {}: {display}", args[1]));
                                    rules.shift_remove(args[1]);
                                    rules.insert(args[1].into(), value);
                                }
                                Err(error) => {
                                    output.push(format!("[E] Error parsing rule JSON: {error}"));
                                }
                            }
                        }
                        _ => {
                            return Err(io::Error::other(
                                "Invalid usage. Either add or remove rules.",
                            ));
                        }
                    }
                    fs::write(path, rule_file::render(&rules))?;
                    if self.runtime.network.server() {
                        self.runtime.send_rules()?;
                    }
                }
            }
            "dumpsettings" => output.extend(config::dump(&self.runtime.settings)?),
            "fillitems" => {
                if !self.runtime.logic.state.is_game() {
                    return Err(io::Error::other("Not playing. Host first."));
                }
                let team = if args.is_empty() {
                    1
                } else {
                    Team::all()
                        .iter()
                        .find(|team| team.name == args[0])
                        .ok_or_else(|| io::Error::other("No team with that name found."))?
                        .id
                };
                let reference = self
                    .runtime
                    .logic
                    .state
                    .teams
                    .cores(team)
                    .first()
                    .cloned()
                    .ok_or_else(|| io::Error::other("That team has no cores."))?;
                use mindustry::world::{
                    blocks::distribution::runtime::LogisticsState,
                    building_ref::{BuildingRefTarget, with_building_ref},
                };
                with_building_ref(
                    &mut self.runtime.logic.world,
                    &mut self.runtime.logic.units,
                    &reference,
                    |target, world, _| {
                        let (capacity, items) = match target {
                            BuildingRefTarget::Live(id) => {
                                let position = world.buildings[&id].tile;
                                let LogisticsState::Core(core) = &world.logistics.states[&position]
                                else {
                                    unreachable!("Team core has CoreBuild state")
                                };
                                (
                                    core.storage_capacity,
                                    world
                                        .buildings
                                        .get_mut(&id)
                                        .unwrap()
                                        .items
                                        .as_mut()
                                        .unwrap(),
                                )
                            }
                            BuildingRefTarget::Payload(payload) => {
                                let LogisticsState::Core(core) =
                                    payload.logistics.as_deref().unwrap()
                                else {
                                    unreachable!("Team core retains CoreBuild state")
                                };
                                (core.storage_capacity, payload.build.items.as_mut().unwrap())
                            }
                        };
                        for item in &world.items {
                            items.set(item.id, capacity);
                        }
                    },
                );
                output.push("Core filled.".into());
            }
            "playerlimit" => {
                if args.is_empty() {
                    let limit = Administration::get_player_limit(&self.runtime.settings, true);
                    output.push(format!(
                        "Player limit is currently {}.",
                        if limit == 0 { "off".into() } else { limit.to_string() }
                    ));
                } else if args[0] == "off" {
                    Administration::set_player_limit(&mut self.runtime.settings, 0);
                    output.push("Player limit disabled.".into());
                } else {
                    let limit = mindustry::arc::util::strings::parse_int(args[0], 0);
                    if limit <= 0 {
                        return Err(io::Error::other("Limit must be a number above 0."));
                    }
                    Administration::set_player_limit(&mut self.runtime.settings, limit);
                    output.push(format!("Player limit is now {limit}."));
                }
            }
            "config" => self.configure(args, &mut output)?,
            "shuffle" => {
                if let Some(value) = args.first() {
                    self.runtime.maps.rotation.shuffle =
                        ShuffleMode::parse(value).map_err(io::Error::other)?;
                    self.runtime
                        .settings
                        .put("shufflemode", SettingValue::String((*value).into()));
                    output.push(format!("Shuffle mode set to '{}'.", value));
                } else {
                    output.push(format!(
                        "Shuffle mode current set to '{}'.",
                        self.runtime.maps.rotation.shuffle.name()
                    ));
                }
            }
            "nextmap" => {
                let map = self
                    .runtime
                    .maps
                    .find(args[0])
                    .ok_or_else(|| io::Error::other(format!("No map '{}' found.", args[0])))?;
                let map_name = map.plain_name();
                self.runtime.maps.rotation.next_override = Some(map.clone());
                output.push(format!("Next map set to '{}'.", map_name));
            }
            "runwave" => {
                self.require_game()?;
                self.runtime
                    .with_runtime_services(|logic, services| logic.run_wave(services))?;
                output.push("Wave spawned.".into());
            }
            "load" | "loadautosave" => {
                if self.runtime.logic.state.is_game() {
                    return Err(io::Error::other(
                        "Already hosting. Type 'stop' to stop hosting first.",
                    ));
                }
                let file = if name == "load" {
                    self.runtime
                        .data_directory
                        .join(format!("saves/{}.msav", args[0]))
                } else {
                    // Preserve the source's min(Fi::lastModified), including its oldest-save selection.
                    let mut files = self.autosaves()?;
                    files.sort_by_key(|(_, modified)| *modified);
                    files.first().ok_or_else(|| io::Error::other("No auto-saves found! Type `config autosave true` to enable auto-saves."))?.0.clone()
                };
                if !mindustry::io::save_io::is_save_valid(
                    &file,
                    &self.runtime.content,
                    Some(&self.runtime.maps.all),
                ) {
                    return Err(io::Error::other("No (valid) save data found for slot."));
                }
                self.post(ServerTask::Load(file));
            }
            "save" => {
                self.require_game()?;
                let file = self
                    .runtime
                    .data_directory
                    .join(format!("saves/{}.msav", args[0]));
                let options = SaveOptions {
                    embed_assets: args.get(1).is_some_and(|value| {
                        value.eq_ignore_ascii_case("true") || value.eq_ignore_ascii_case("yes")
                    }),
                    ..SaveOptions::default()
                };
                self.post(ServerTask::Save(file, options));
            }
            "saves" => {
                output.push("Save files: ".into());
                for entry in fs::read_dir(self.runtime.data_directory.join("saves"))? {
                    let path = entry?.path();
                    if path
                        .extension()
                        .is_some_and(|extension| extension == "msav")
                    {
                        output.push(format!("| {}", path.file_stem().unwrap().to_string_lossy()));
                    }
                }
            }
            "gameover" => {
                if self.runtime.logic.state.is_menu() {
                    return Err(io::Error::other("Not playing a map."));
                }
                self.log("Core destroyed.")?;
                self.cancel_play_task();
                self.runtime.with_runtime_services(|logic, services| {
                    logic.fire_game_over_event(logic.state.rules.wave_team, services)
                })?;
                self.dispatch_logic_events()?;
            }
            "players" => {
                let players: Vec<_> = self.runtime.logic.players.iter_group().collect();
                if !players.is_empty() {
                    output.push(format!("Players: {}", players.len()));
                }
                for player in players {
                    let connection = self
                        .runtime
                        .network
                        .connections
                        .values()
                        .find(|connection| connection.player == Some(player.id))
                        .ok_or_else(|| io::Error::other("Server player has no NetConnection"))?;
                    output.push(format!(
                        "{} {} / ID: {} / IP: {}",
                        if player.admin { "[A]" } else { "[P]" },
                        player.plain_name(),
                        connection.uuid,
                        connection.address
                    ));
                }
                if output.is_empty() {
                    output.push("No players are currently in the server.".into());
                }
            }
            "kick" => {
                if !self.runtime.logic.state.is_game() {
                    return Err(io::Error::other("Not hosting a game yet. Calm down."));
                }
                let Some(player) = self
                    .runtime
                    .logic
                    .players
                    .iter_group()
                    .find(|player| player.name.as_deref() == Some(args[0]))
                else {
                    output.push("Nobody with that name could be found...".into());
                    return Ok(output);
                };
                let id = self
                    .runtime
                    .network
                    .connections
                    .values()
                    .find(|connection| connection.player == Some(player.id))
                    .ok_or_else(|| io::Error::other("Player has no NetConnection"))?
                    .id;
                self.runtime.send_message(&format!(
                    "[scarlet]{}[scarlet] has been kicked by the server.",
                    args[0]
                ))?;
                self.runtime.net_server.kick(
                    &mut self.runtime.network,
                    id,
                    mindustry::net::packets::KickReason::Kick,
                )?;
                output.push("It is done.".into());
            }
            "ban" => {
                match args[0] {
                    "id" => {
                        self.runtime.net_server.admins.ban_player_id(args[1]);
                    }
                    "ip" => {
                        self.runtime.net_server.admins.ban_player_ip(args[1]);
                    }
                    "name" => {
                        let player = self
                            .runtime
                            .logic
                            .players
                            .iter_group()
                            .find(|player| {
                                player
                                    .name
                                    .as_deref()
                                    .is_some_and(|name| name.eq_ignore_ascii_case(args[1]))
                            })
                            .ok_or_else(|| io::Error::other("No matches found."))?;
                        let uuid = self
                            .runtime
                            .network
                            .connections
                            .values()
                            .find(|connection| connection.player == Some(player.id))
                            .ok_or_else(|| io::Error::other("Player has no NetConnection"))?
                            .uuid
                            .clone();
                        self.runtime.net_server.admins.ban_player(&uuid);
                    }
                    _ => return Err(io::Error::other("Invalid type.")),
                }
                self.runtime.with_runtime_services(dispatch_administration_events)?;
                let mut banned = Vec::new();
                for player in self.runtime.logic.players.iter_group() {
                    let connection = self.runtime.network.connections.values()
                        .find(|connection| connection.player == Some(player.id))
                        .ok_or_else(|| io::Error::other("Server player has no NetConnection"))?;
                    if self.runtime.net_server.admins.is_id_banned(&connection.uuid) {
                        banned.push((connection.id, player.name.clone()));
                    }
                }
                for (connection, player_name) in banned {
                    let player_name = player_name.as_deref().unwrap_or("null");
                    self.runtime
                        .send_message(&format!("[scarlet]{player_name} has been banned."))?;
                    self.runtime.net_server.kick(
                        &mut self.runtime.network,
                        connection,
                        mindustry::net::packets::KickReason::Banned,
                    )?;
                }
                output.push("Banned.".into());
            }
            "bans" => {
                let banned = self.runtime.net_server.admins.get_banned();
                if banned.is_empty() {
                    output.push("No ID-banned players have been found.".into());
                } else {
                    output.push("Banned players [ID]:".into());
                    output.extend(banned.iter().map(|info| {
                        format!(
                            " {} / Last known name: '{}'",
                            info.id,
                            info.plain_last_name()
                        )
                    }));
                }
                if self.runtime.net_server.admins.banned_ips.is_empty() {
                    output.push("No IP-banned players have been found.".into());
                } else {
                    output.push("Banned players [IP]:".into());
                    output.extend(self.runtime.net_server.admins.banned_ips.iter().map(|ip| {
                        if let Some(info) = self.runtime.net_server.admins.find_by_ip(ip) {
                            format!(
                                "  '{}' / Last known name: '{}' / ID: '{}'",
                                ip,
                                info.plain_last_name(),
                                info.id
                            )
                        } else {
                            format!("  '{}' (No known name or info)", ip)
                        }
                    }));
                }
            }
            "unban" => {
                if !(self.runtime.net_server.admins.unban_player_ip(args[0])
                    || self.runtime.net_server.admins.unban_player_id(args[0]))
                {
                    return Err(io::Error::other("That IP/ID is not banned!"));
                }
                self.runtime.with_runtime_services(dispatch_administration_events)?;
                output.push(format!("Unbanned player: {}", args[0]));
            }
            "pardon" => {
                let display_name = self
                    .runtime
                    .net_server
                    .admins
                    .get_info_optional(args[0])
                    .map(|info| info.plain_last_name());
                if !self.runtime.net_server.admins.pardon(args[0]) {
                    return Err(io::Error::other("That ID can't be found."));
                }
                output.push(format!("Pardoned player: {}", display_name.unwrap()));
            }
            "admin" => {
                if !self.runtime.logic.state.is_game() {
                    return Err(io::Error::other("Open the server first."));
                }
                if !matches!(args[0], "add" | "remove") {
                    return Err(io::Error::other(
                        "Second parameter must be either 'add' or 'remove'.",
                    ));
                }
                let name = mindustry::arc::util::strings::strip_colors(args[1]);
                let player = self
                    .runtime
                    .logic
                    .players
                    .iter_group()
                    .find(|player| player.plain_name().eq_ignore_ascii_case(&name))
                    .map(|player| player.id);
                let session = self.runtime.network.connections.values().find(|connection| {
                    match player {
                        Some(id) => connection.player == Some(id),
                        None => connection.uuid == args[1] && self.runtime.logic.players.iter_group()
                            .any(|player| connection.player == Some(player.id)),
                    }
                });
                let uuid = session.as_ref().map_or(args[1], |connection| connection.uuid.as_str());
                let admins = &mut self.runtime.net_server.admins;
                let target = admins.get_info_optional(uuid).ok_or_else(|| io::Error::other(
                    "Nobody with that name or ID could be found. If adding an admin by name, make sure they're online; otherwise, use their UUID.",
                ))?;
                let display_name = target.plain_last_name();
                let add = args[0] == "add";
                if add {
                    if let Some(connection) = &session {
                        admins.admin_player(uuid, &connection.usid);
                    } else {
                        // An offline player keeps their existing (possibly null) adminUsid.
                        admins.get_info(uuid).admin = true;
                        admins.save();
                    }
                } else {
                    admins.unadmin_player(uuid);
                }
                if let Some(player) = session.and_then(|connection| connection.player) {
                    self.runtime.logic.players.player_mut(player).admin = add;
                }
                output.push(format!("Changed admin status of player: {display_name}"));
            }
            "admins" => {
                let admins = self.runtime.net_server.admins.get_admins();
                if admins.is_empty() {
                    output.push("No admins have been found.".into());
                } else {
                    output.push("Admins:".into());
                    output.extend(admins.iter().map(|info| {
                        format!(
                            " {} / ID: '{}' / IP: '{}'",
                            info.plain_last_name(),
                            info.id,
                            info.last_ip
                        )
                    }));
                }
            }
            "info" | "search" => {
                let found = if name == "info" {
                    self.runtime.net_server.admins.find_by_name(args[0])
                } else {
                    self.runtime.net_server.admins.search_names(args[0])
                };
                if found.is_empty() {
                    output.push("Nobody with that name could be found.".into());
                } else if name == "info" {
                    output.push(format!("Players found: {}", found.len()));
                    for (index, info) in found.into_iter().enumerate() {
                        output.push(format!(
                            "[{index}] Trace info for player '{}' / UUID {} / RAW {}",
                            info.plain_last_name(),
                            info.id,
                            info.last_name
                        ));
                        output.push(format!("  all names used: [{}]", info.names.join(", ")));
                        output.push(format!("  IP: {}", info.last_ip));
                        output.push(format!("  all IPs used: [{}]", info.ips.join(", ")));
                        output.push(format!("  times joined: {}", info.times_joined));
                        output.push(format!("  times kicked: {}", info.times_kicked));
                    }
                } else {
                    output.push(format!("Players found: {}", found.len()));
                    for (index, info) in found.into_iter().enumerate() {
                        output.push(format!(
                            "- [{index}] '{}' / {}",
                            info.plain_last_name(),
                            info.id
                        ));
                    }
                }
            }
            "subnet-ban" | "dos-ban" | "name-ban" | "whitelist" => {
                self.manage_list(name, args, &mut output)?
            }
            "yes" => {
                let command = self
                    .suggested
                    .take()
                    .ok_or_else(|| io::Error::other("There is nothing to say yes to."))?;
                self.handle_command(&command)?;
            }
            "gc" => {
                let before = crate::native_memory::megabytes()?;
                self.runtime.scripts.collect_garbage();
                mindustry::game::map_objectives::collect_map_objectives();
                let logic = &mut self.runtime.logic;
                logic.players.collect_retired();
                logic.world.fires.collect_unreferenced();
                logic.world.puddles.collect_unreferenced();
                logic.world.world_labels.collect_unreferenced();
                logic.weather.collect_unreferenced();
                let after = crate::native_memory::megabytes()?;
                output.push(format!(
                    "{} MB collected. Memory usage now at {after} MB.",
                    before - after
                ));
            }
            _ => unreachable!("All upstream registered commands are dispatched above"),
        }
        Ok(output)
    }
    fn configure(&mut self, args: &[&str], output: &mut Vec<String>) -> io::Result<()> {
        if args.is_empty() {
            output.push("All config values:".into());
            for config in config::all() {
                output.push(format!(
                    "| {}: {}",
                    config.name,
                    config::display(self.runtime.settings.get(config.key).unwrap())
                ));
                output.push(format!("| | {}", config.description));
                output.push("|".into());
            }
            return Ok(());
        }
        let config = config::all()
            .into_iter()
            .find(|config| config.name.eq_ignore_ascii_case(args[0]))
            .ok_or_else(|| {
                io::Error::other(format!(
                    "Unknown config: '{}'. Run the command with no arguments to get a list of valid configs.",
                    args[0]
                ))
            })?;
        if args.len() > 1 {
            let value = if args[1] == "default" {
                config.default
            } else {
                match config.default {
                    SettingValue::Bool(_) => {
                        SettingValue::Bool(args[1] == "on" || args[1] == "true")
                    }
                    SettingValue::Int(_) => {
                        SettingValue::Int(args[1].parse().map_err(|_| {
                            io::Error::other(format!("Not a valid number: {}", args[1]))
                        })?)
                    }
                    SettingValue::String(_) => SettingValue::String(args[1].replace("\\n", "\n")),
                    _ => unreachable!(),
                }
            };
            self.runtime.settings.put(config.key, value);
            if config.name == "debug" {
                server_log::set_debug(self.runtime.settings.get_bool("debug"));
            } else if config.name.starts_with("socketInput") {
                self.runtime.with_runtime_services(|logic, services| {
                    logic.fire_logic_trigger(
                        mindustry::game::event_type::Trigger::SocketConfigChanged,
                        services,
                    )
                })?;
                self.toggle_socket()?;
            }
            self.runtime.settings.force_save()?;
        }
        output.push(if args.len() > 1 {
            format!(
                "{} set to {}.",
                config.name,
                config::display(self.runtime.settings.get(config.key).unwrap())
            )
        } else {
            format!(
                "'{}' is currently {}.",
                config.name,
                config::display(self.runtime.settings.get(config.key).unwrap())
            )
        });
        Ok(())
    }
    fn manage_list(
        &mut self,
        name: &str,
        args: &[&str],
        output: &mut Vec<String>,
    ) -> io::Result<()> {
        let admins = &mut self.runtime.net_server.admins;
        if args.is_empty() {
            match name {
                "subnet-ban" => {
                    output.push(format!(
                        "Subnets banned: {}",
                        if admins.subnet_bans.is_empty() {
                            "<none>"
                        } else {
                            ""
                        }
                    ));
                    output.extend(admins.subnet_bans.iter().map(|value| format!("\t{value}")));
                }
                "dos-ban" => {
                    output.push(format!(
                        "DOS bans: {}",
                        if admins.dos_blacklist.is_empty() {
                            "<none>"
                        } else {
                            ""
                        }
                    ));
                    output.extend(
                        admins
                            .dos_blacklist
                            .iter()
                            .map(|value| format!("\t{value}")),
                    );
                }
                "name-ban" => {
                    output.push(format!(
                        "Name regexes banned: {}",
                        if admins.banned_names.is_empty() {
                            "<none>"
                        } else {
                            ""
                        }
                    ));
                    output.extend(admins.banned_names.iter().map(|value| format!("\t{value}")));
                }
                "whitelist" => {
                    let players =
                        admins.get_whitelisted(self.runtime.settings.get_bool("whitelist"));
                    if players.is_empty() {
                        output.push("No whitelisted players found.".into());
                    } else {
                        output.push("Whitelist:".into());
                        output.extend(players.iter().map(|info| {
                            format!("- Name: {} / UUID: {}", info.plain_last_name(), info.id)
                        }));
                    }
                }
                _ => unreachable!(),
            }
            return Ok(());
        }
        if name == "name-ban" && args.len() == 1 && args[0] == "clear" {
            admins.banned_names.clear();
            admins.save();
            return Ok(());
        }
        if args.len() < 2 {
            return Err(io::Error::other(if name == "dos-ban" {
                "Expected either zero or two parameters, but only got one parameter."
            } else if name == "name-ban" {
                "You must provide a name regex to add or remove."
            } else if name == "whitelist" {
                "Incorrect usage. Provide an ID to add or remove."
            } else {
                "You must provide a subnet to add or remove."
            }));
        }
        if name == "dos-ban" {
            match args[0].to_lowercase().as_str() {
                "add" => {
                    admins.blacklist_dos(args[1]);
                    output.push(format!("Dos banned: {}", args[1]));
                }
                "remove" => {
                    admins.unblacklist_dos(args[1]);
                    output.push(format!("Removed dos ban: {}", args[1]));
                }
                action => return Err(io::Error::other(format!("Unrecognized action: {action}"))),
            }
            return Ok(());
        }
        match (name, args[0]) {
            ("subnet-ban", "add") => {
                if admins.subnet_bans.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That subnet is already banned."));
                }
                admins.add_subnet_ban(args[1]);
                output.push(format!("Banned {}**", args[1]));
            }
            ("subnet-ban", "remove") => {
                if !admins.subnet_bans.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That subnet isn't banned."));
                }
                admins.remove_subnet_ban(args[1]);
                output.push(format!("Unbanned {}**", args[1]));
            }
            ("name-ban", "add") => {
                if admins.banned_names.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That name regex is already banned."));
                }
                admins.add_name_ban(args[1])
                    .map_err(|error| io::Error::other(format!("Invalid regex: {error}")))?;
                output.push(format!("Banned names by regex: {}", args[1]));
            }
            ("name-ban", "remove") => {
                let index = admins.banned_names.iter().position(|pattern| pattern == args[1])
                    .ok_or_else(|| io::Error::other("That name isn't banned."))?;
                admins.banned_names.remove(index);
                admins.save();
                output.push(format!("Unbanned regex: {}", args[1]));
            }
            ("whitelist", action) => {
                let player = admins.get_info_optional(args[1]).ok_or_else(|| {
                    io::Error::other("Player ID not found. You must use the ID displayed when a player joins a server.")
                })?.plain_last_name();
                match action {
                    "add" => {
                        admins.whitelist(args[1]);
                        output.push(format!("Player '{player}' has been whitelisted."));
                    }
                    "remove" => {
                        admins.unwhitelist(args[1]);
                        output.push(format!("Player '{player}' has been un-whitelisted."));
                    }
                    _ => return Err(io::Error::other(
                        "Incorrect usage. Provide add/remove as the second argument.",
                    )),
                }
            }
            _ => {
                return Err(io::Error::other(
                    "Incorrect usage. Provide add/remove as the second argument.",
                ));
            }
        }
        Ok(())
    }
    fn toggle_socket(&mut self) -> io::Result<()> {
        self.socket = None;
        if self.runtime.settings.get_bool("socket") {
            match SocketInput::bind(
                self.runtime.settings.get_string("socketInputAddress").unwrap(),
                self.runtime.settings.get_int("socketInputPort"),
            ) {
                Ok(socket) => self.socket = Some(socket),
                Err(error) => self.socket_error(error)?,
            }
        }
        Ok(())
    }
    fn socket_error(&mut self, error: io::Error) -> io::Result<()> {
        match error.kind() {
            io::ErrorKind::AddrInUse => self.log(
                "[E] Command input socket already in use. Is another instance of the server running?",
            ),
            io::ErrorKind::ConnectionReset => Ok(()),
            _ => {
                self.log("[E] Terminating socket server.")?;
                self.log(&format!("[E] {error}"))
            }
        }
    }
    fn autosaves(&self) -> io::Result<Vec<(PathBuf, std::time::SystemTime)>> {
        let mut result = Vec::new();
        for file in crate::runtime::files_recursive(&self.runtime.data_directory.join("saves"))? {
            if file
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("auto_")
            {
                let modified = file.metadata()?.modified()?;
                result.push((file, modified));
            }
        }
        Ok(result)
    }
    fn cancel_play_task(&mut self) {
        if let Some(task) = self.next_game.take() {
            task.cancel();
        }
        self.in_game_over_wait = false;
    }

    fn open_server(&mut self) -> io::Result<()> {
        let port = self.runtime.settings.get_int("port");
        match self.runtime.open_server() {
            Ok(()) => self.log(&format!("Opened a server on port {port}.")),
            Err(error) => {
                self.runtime.set_state(State::Menu)?;
                if error.kind() == io::ErrorKind::AddrInUse {
                    self.log(&format!("[E] Unable to host: Port {port} already in use! Make sure no other servers are running on the same port in your network."))
                } else {
                    self.log(&format!("[E] {error}"))
                }
            }
        }
    }

    fn dispatch_logic_events(&mut self) -> io::Result<()> {
        self.runtime.pump_script_events()?;
        self.flush_logs()?;
        self.runtime.script_event_cursor = 0;
        self.runtime.logic.events.clear();
        let winners = std::mem::take(&mut *self.game_overs.borrow_mut());
        for winner in winners {
            self.game_over(winner)?;
        }
        Ok(())
    }

    fn game_over(&mut self, winner: mindustry::TeamId) -> io::Result<()> {
        if self.in_game_over_wait {
            return Ok(());
        }
        let state = &self.runtime.logic.state;
        let team = &Team::all()[winner as usize];
        let result = if state.rules.waves {
            format!("Reached wave {}", state.wave)
        } else {
            format!("Team {} is victorious", team.name)
        };
        self.log(&format!(
            "Game over! {result} with {} players online on map {}.",
            self.runtime.logic.players.iter_group().count(),
            crate::commands::capitalize(&state.map.plain_name())
        ))?;
        if let Some(map) = self.runtime.maps.next(
            self.last_mode,
            &self.runtime.logic.state.map,
            &mut self.runtime.logic.world.rng,
        ) {
            let header = if self.runtime.logic.state.rules.pvp {
                format!(
                    "[accent]The {} team is victorious![]\n",
                    team.colored_name(team.localized(&self.runtime.script_bundle))
                )
            } else {
                "[scarlet]Game over![]\n".into()
            };
            let author = if map.has_tag("author") {
                format!(" by[accent] {}[white]", map.author())
            } else {
                String::new()
            };
            let message = format!(
                "{header}\nNext selected map: [accent]{}[white]{author}.\nNew game begins in {} seconds.",
                map.name(),
                self.runtime.settings.get_int("roundExtraTime")
            );
            if self.runtime.network.server() {
                self.runtime
                    .network
                    .send_rpc(&mindustry::net::rpc::RpcPacket::new(
                        mindustry::net::rpc_schema::RpcId::InfoMessage,
                        |output| mindustry::io::type_io::write_string(output, Some(&message)),
                    )?)?;
            }
            self.runtime.logic.update_game_over(winner);
            if self.runtime.network.server() {
                self.runtime
                    .network
                    .send_rpc(&mindustry::net::rpc::RpcPacket::new(
                        mindustry::net::rpc_schema::RpcId::UpdateGameOver,
                        |output| output.write_u8(winner),
                    )?)?;
            }
            self.log(&format!("Selected next map to be {}.", map.plain_name()))?;
            self.cancel_play_task();
            self.in_game_over_wait = true;
            self.next_game = Some(self.runtime.logic.world.app_tasks.timer().schedule(
                self.runnable(ServerTask::Reload(map)),
                self.runtime.settings.get_int("roundExtraTime") as f32,
            ));
        } else {
            let connections: Vec<_> = self.runtime.network.connections.keys().copied().collect();
            for connection in connections {
                self.runtime.net_server.kick(
                    &mut self.runtime.network,
                    connection,
                    mindustry::net::packets::KickReason::Gameover,
                )?;
            }
            self.runtime.set_state(State::Menu)?;
            self.runtime.network.close_server()?;
        }
        Ok(())
    }
    pub fn update(&mut self, delta: f32) -> io::Result<()> {
        self.runtime.update_network()?;
        self.take_java_server_commands()?;
        self.flush_logs()?;
        self.runtime.logic.begin_frame(delta, true, self.runtime.network.client());
        self.runtime.with_runtime_services(|logic, services| logic.begin_update(services))?;
        if self.runtime.logic.state.is_playing()
            && self.runtime.settings.get_bool("autosave")
            && self.runtime.autosave_count.get_first(
                self.runtime.settings.get_int("autosaveSpacing") as f32 * 60.0,
                self.runtime.logic.time.time,
            )
        {
            let max = self.runtime.settings.get_int("autosaveAmount");
            if max < 1 {
                return Err(io::Error::other("autosaveAmount must be positive"));
            }
            let mut files = self.autosaves()?;
            files.sort_by_key(|(_, modified)| std::cmp::Reverse(*modified));
            for (path, _) in files.into_iter().skip(max as usize - 1) {
                fs::remove_file(path)?;
            }
            let name = self
                .runtime
                .logic
                .state
                .map
                .file
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .replace(' ', "_");
            let stamp = chrono::Local::now().format("%m-%d-%Y_%H-%M-%S");
            self.log("Autosaving...")?;
            let saved = self.runtime.save_game(
                &self
                    .runtime
                    .data_directory
                    .join(format!("saves/auto_{name}_{stamp}.msav")),
                &SaveOptions::default(),
            );
            match saved {
                Ok(()) => self.log("Autosave completed.")?,
                Err(error) => self.log(&format!("Autosave failed: {error}"))?,
            }
        }
        if self.runtime.logic.state.is_game() {
            if self.runtime.settings.get_bool("autoPause") {
                if self.runtime.logic.players.iter_group().next().is_none() {
                    self.runtime.auto_paused = true;
                    self.runtime.set_state(State::Paused)?;
                } else if self.runtime.auto_paused {
                    self.runtime.auto_paused = false;
                    self.runtime.set_state(State::Playing)?;
                }
            } else if self.runtime.auto_paused && self.runtime.logic.state.is_paused() {
                self.runtime.auto_paused = false;
                self.runtime.set_state(State::Playing)?;
            }
        }
        self.runtime.update_logic(delta)?;
        self.dispatch_logic_events()?;
        self.runtime.update_snapshots()?;
        self.take_java_server_commands()?;
        if let Some(error) = self.runtime.logic.logic_errors.first() {
            return Err(io::Error::other(format!(
                "Logic processor error: {error:?}"
            )));
        }
        if let Some(error) = self.runtime.logic.player_errors.first() {
            return Err(io::Error::other(error.to_string()));
        }
        if self.runtime.network.server() {
            self.runtime
                .network
                .provider
                .set_server_data(&self.runtime.host_descriptor())?;
        }
        self.runtime.logic.end_frame();
        Ok(())
    }
    pub fn dispose(&mut self) -> io::Result<()> {
        if self.runtime.network.active() {
            self.runtime.network.dispose()?;
        }
        self.runtime
            .net_server
            .admins
            .force_save(&mut self.runtime.settings)?;
        self.runtime.settings.force_save()?;
        self.flush_logs()?;
        self.socket = None;
        Ok(())
    }
}
