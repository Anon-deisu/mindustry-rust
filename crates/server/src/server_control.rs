// Source: server/src/mindustry/server/ServerControl.java
use crate::{
    commands::{self, COMMANDS},
    config,
    maps::ShuffleMode,
    runtime::ServerRuntime,
    socket_input::SocketInput,
};
use mindustry::{
    arc::events::EventListener,
    arc::settings::SettingValue,
    core::{State, simulation_events::SimulationEvents},
    game::{Gamemode, Team, event_type::GameOverEvent},
    io::SaveOptions,
};
use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

const DEFAULT_RULES: &str =
    "reactorExplosions: false\nlogicUnitBuild: false\nlogicUnitDeconstruct: false";
pub struct ServerControl {
    pub runtime: ServerRuntime,
    pub handler: mindustry::arc::util::command_handler::CommandHandler<&'static str>,
    pub exit: bool,
    pub last_mode: Gamemode,
    pub in_game_over_wait: bool,
    game_overs: Rc<RefCell<Vec<mindustry::TeamId>>>,
    suggested: Option<String>,
    next_game: Option<(Instant, mindustry::maps::Map)>,
    next_settings_save: Instant,
    socket: Option<SocketInput>,
    current_log_file: Option<PathBuf>,
}
impl ServerControl {
    pub fn new(runtime: ServerRuntime) -> io::Result<Self> {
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
            exit: false,
            last_mode,
            in_game_over_wait: false,
            game_overs,
            suggested: None,
            next_game: None,
            next_settings_save: Instant::now() + Duration::from_secs(60),
            socket: None,
            current_log_file: None,
        };
        if let Some(previous) = control
            .runtime
            .settings
            .get_string("globalrules")
            .map(str::to_owned)
        {
            let mut rules = if rules_file.exists() {
                mindustry::io::json_reader::parse_hjson(&fs::read_to_string(&rules_file)?)
                    .map_err(io::Error::other)?
            } else {
                serde_json::json!({})
            };
            let old =
                mindustry::io::json_reader::parse_hjson(&previous).map_err(io::Error::other)?;
            rules
                .as_object_mut()
                .ok_or_else(|| io::Error::other("Global rules must be an object"))?
                .extend(
                    old.as_object()
                        .ok_or_else(|| io::Error::other("Global rules must be an object"))?
                        .clone(),
                );
            fs::write(rules_file, serde_json::to_vec_pretty(&rules)?)?;
            control.runtime.settings.remove("globalrules");
        }
        control.toggle_socket()?;
        for message in std::mem::take(&mut control.runtime.initial_messages) {
            control.log(&message)?;
        }
        Ok(control)
    }
    pub fn log(&mut self, text: &str) -> io::Result<()> {
        let date = chrono::Local::now().format("%m-%d-%Y %H:%M:%S").to_string();
        let line = format!("[{date}] {text}");
        println!("{line}");
        if self.runtime.settings.get_bool("logging") {
            let max = self.runtime.settings.get_int("maxLogLength") as u64;
            if let Some(path) = &self.current_log_file {
                if fs::metadata(path)?.len() > max {
                    writeln!(
                        OpenOptions::new().append(true).open(path)?,
                        "[End of log file. Date: {date}]"
                    )?;
                    self.current_log_file = None;
                }
            }
            if self.current_log_file.is_none() {
                let mut index = 0;
                loop {
                    let path = self
                        .runtime
                        .data_directory
                        .join(format!("logs/log-{index}.txt"));
                    if !path.exists() || fs::metadata(&path)?.len() < max {
                        self.current_log_file = Some(path);
                        break;
                    }
                    index += 1;
                }
            }
            writeln!(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.current_log_file.as_ref().unwrap())?,
                "{line}"
            )?;
        }
        if let Some(socket) = &mut self.socket {
            socket.log(text)?;
        }
        Ok(())
    }
    pub fn run_startup(&mut self, args: &[String]) -> io::Result<()> {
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
            if text.is_empty() {
                continue;
            }
            let start = commands.len();
            commands.extend(text.split(','));
            while commands.last() == Some(&"") {
                commands.pop();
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
                if let Some(command) = commands::closest(name) {
                    self.suggested = Some(line.replace(name, command.name));
                    self.log(&format!(
                        "Command not found. Did you mean \"{}\"?",
                        command.name
                    ))?;
                } else {
                    self.log("Invalid command. Type 'help' for help.")?;
                }
                return Ok(());
            }
            ResponseType::FewArguments | ResponseType::ManyArguments => {
                let command = response.command.unwrap();
                let message = format!(
                    "Too {} command arguments. Usage: {} {}",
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
    fn run_command(&mut self, command: &str, arguments: &[&str]) -> io::Result<()> {
        match self.execute(command, arguments) {
            Ok(lines) => {
                for line in lines {
                    self.log(&line)?;
                }
            }
            Err(error) => self.log(&format!("[E] {error}"))?,
        }
        Ok(())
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
            "help" => {
                if let Some(name) = args.first() {
                    let command = COMMANDS
                        .iter()
                        .find(|command| command.name.eq_ignore_ascii_case(name))
                        .ok_or_else(|| io::Error::other(format!("Command {name} not found!")))?;
                    output.push(format!("{}:", command.name));
                    output.push(format!(
                        "  {}{} - {}",
                        command.name,
                        if command.parameters.is_empty() {
                            "".to_owned()
                        } else {
                            format!(" {}", command.parameters)
                        },
                        command.description
                    ));
                } else {
                    output.push("Commands:".into());
                    output.extend(COMMANDS.iter().map(|command| {
                        format!(
                            "  {}{} - {}",
                            command.name,
                            if command.parameters.is_empty() {
                                "".to_owned()
                            } else {
                                format!(" {}", command.parameters)
                            },
                            command.description
                        )
                    }));
                }
            }
            "version" => output.push(format!(
                "Version: Mindustry {}-{} {} / build {}",
                self.runtime.version.number,
                self.runtime.version.modifier,
                self.runtime.version.kind,
                self.runtime.version.build_string()
            )),
            "exit" => {
                self.exit = true;
                output.push("Shutting down server.".into());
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
                        &mut self.runtime.map_random,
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
                let selected: Vec<_> = self
                    .runtime
                    .maps
                    .all
                    .iter()
                    .filter(|map| {
                        if map.custom {
                            custom
                        } else {
                            builtin && self.runtime.maps.is_builtin(map)
                        }
                    })
                    .collect();
                if self.runtime.maps.all.is_empty() {
                    output.push("No maps found.".into());
                } else if selected.is_empty() {
                    output.push(
                        "No custom maps loaded. To display built-in maps, use the \"all\" argument."
                            .into(),
                    );
                } else {
                    output.push("Maps:".into());
                    output.extend(selected.into_iter().map(|map| {
                        let name = map.plain_name().replace(' ', "_");
                        if map.custom {
                            let file = map.file.file_name().map_or_else(
                                || map.file.display().to_string(),
                                |name| name.to_string_lossy().into_owned(),
                            );
                            format!("  {name} ({file}): Custom / {}x{}", map.width, map.height)
                        } else {
                            format!("  {name}: Default / {}x{}", map.width, map.height)
                        }
                    }));
                }
                output.push(format!(
                    "Map directory: {}",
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
                self.runtime.reload_assets()?;
                if self.runtime.data_assets.is_empty() {
                    output.push("No valid asset files found.".into());
                } else {
                    output.push(format!(
                        "Loaded {} data asset files.",
                        self.runtime.data_assets.len()
                    ));
                }
            }
            "status" => {
                let state = &self.runtime.logic.state;
                if state.is_menu() {
                    output.push("Status: server closed".into());
                } else {
                    output.push("Status:".into());
                    output.push(format!(
                        "  Playing on map {} / Wave {}",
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
                    output.push(format!("  {} FPS", self.runtime.frames_per_second));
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
                                if player.admin { "[A]" } else { "[P]" },
                                player.plain_name(),
                                connection.uuid
                            ));
                        }
                    }
                }
            }
            "mods" => {
                for loaded in &self.runtime.mods.mods {
                    output.push(format!(
                        "{} {}{}",
                        loaded.meta.display_name.as_deref().unwrap_or("null"),
                        loaded.meta.version.as_deref().unwrap_or("null"),
                        if loaded.enabled() {
                            String::new()
                        } else {
                            format!(" ({:?})", loaded.state)
                        }
                    ));
                }
                if output.is_empty() {
                    output.push("No mods found.".into());
                }
                output.push(format!(
                    "Mod directory: {}",
                    self.runtime.mods.directory.display()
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
                output.push(self.runtime.run_script_console(args[0]));
                for log in self.runtime.scripts.take_logs().map_err(io::Error::other)? {
                    output.push(format!("[{}] {}: {}", log.level, log.source, log.message));
                }
            }
            "say" => {
                self.require_game()?;
                self.runtime
                    .send_message(&format!("[scarlet][[Server]:[] {}", args[0]))?;
                output.push(format!("Server: {}", args[0]));
            }
            "pause" => {
                self.require_game()?;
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
                let mut rules =
                    mindustry::io::json_reader::parse_hjson(&fs::read_to_string(&path)?)
                        .map_err(io::Error::other)?;
                if args.is_empty() {
                    output.push(
                        mindustry::io::json_reader::normalize_hjson(&fs::read_to_string(&path)?)
                            .map_err(io::Error::other)?,
                    );
                } else {
                    if args.len() < 2 {
                        return Err(io::Error::other(
                            "Invalid usage. Specify which rule to remove or add.",
                        ));
                    }
                    let object = rules
                        .as_object_mut()
                        .ok_or_else(|| io::Error::other("Global rules must be an object"))?;
                    match args[0] {
                        "remove" => {
                            object.remove(args[1]).ok_or_else(|| {
                                io::Error::other("Rule not defined, so not removed.")
                            })?;
                        }
                        "add" => {
                            if args.len() < 3 {
                                return Err(io::Error::other(
                                    "Missing last argument. Specify which value to set the rule to.",
                                ));
                            }
                            let value = mindustry::io::json_reader::parse(args[2])
                                .map_err(io::Error::other)?;
                            let mut field = serde_json::Map::new();
                            field.insert(args[1].into(), value.clone());
                            self.runtime
                                .logic
                                .state
                                .rules
                                .read_json_fields(&field.into(), &self.runtime.content)
                                .map_err(io::Error::other)?;
                            self.runtime.logic.units.rules = self.runtime.logic.state.rules.clone();
                            object.insert(args[1].into(), value);
                        }
                        _ => {
                            return Err(io::Error::other(
                                "Invalid usage. Either add or remove rules.",
                            ));
                        }
                    }
                    fs::write(path, serde_json::to_vec_pretty(&rules)?)?;
                    if self.runtime.network.server() {
                        self.runtime.send_rules()?;
                    }
                    output.push("Global rules updated.".into());
                }
            }
            "dumpsettings" => output.extend(self.runtime.settings.keys().map(|key| {
                format!(
                    "{key}: {}",
                    config::display(self.runtime.settings.get(key).unwrap())
                )
            })),
            "fillitems" => {
                self.require_game()?;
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
                    output.push(format!(
                        "Player limit is currently {}.",
                        self.runtime.settings.get_int("playerlimit")
                    ));
                } else {
                    let limit = if args[0] == "off" {
                        0
                    } else {
                        args[0].parse::<i32>().map_err(io::Error::other)?
                    };
                    if limit < 0 || (limit == 0 && args[0] != "off") {
                        return Err(io::Error::other("Limit must be a number above 0."));
                    }
                    self.runtime
                        .settings
                        .put("playerlimit", SettingValue::Int(limit));
                    output.push(if args[0] == "off" {
                        "Player limit disabled.".into()
                    } else {
                        format!("Player limit is now {limit}.")
                    });
                }
            }
            "config" => self.configure(args, &mut output)?,
            "shuffle" => {
                if let Some(value) = args.first() {
                    self.runtime.maps.shuffle =
                        ShuffleMode::parse(value).map_err(io::Error::other)?;
                    self.runtime
                        .settings
                        .put("shufflemode", SettingValue::String((*value).into()));
                    output.push(format!("Shuffle mode set to '{}'.", value));
                } else {
                    output.push(format!(
                        "Shuffle mode current set to '{}'.",
                        self.runtime.maps.shuffle.name()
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
                self.runtime.maps.next_override = Some(map.clone());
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
                self.runtime.load_save(&file)?;
                self.runtime.logic.state.rules.sector = None;
                self.runtime.set_state(State::Playing)?;
                self.log("Save loaded.")?;
                self.open_server()?;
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
                self.runtime.save_game(&file, &options)?;
                output.push(format!("Saved to {}.", file.display()));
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
                self.require_game()?;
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
                let banned: Vec<_> = self
                    .runtime
                    .network
                    .connections
                    .values()
                    .filter(|connection| {
                        connection.player.is_some()
                            && self
                                .runtime
                                .net_server
                                .admins
                                .get_info_optional(&connection.uuid)
                                .is_some_and(|info| info.banned)
                    })
                    .map(|connection| (connection.id, connection.player.unwrap()))
                    .collect();
                for (connection, player) in banned {
                    let player_name = self
                        .runtime
                        .logic
                        .players
                        .player(player)
                        .name
                        .as_deref()
                        .unwrap_or("null");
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
                self.require_game()?;
                let name = mindustry::arc::util::strings::strip_colors(args[1]);
                let player = self
                    .runtime
                    .logic
                    .players
                    .iter_group()
                    .find(|player| player.plain_name().eq_ignore_ascii_case(&name))
                    .map(|player| player.id);
                let session = match player {
                    Some(player) => self
                        .runtime
                        .network
                        .connections
                        .values()
                        .find(|connection| connection.player == Some(player))
                        .map(|connection| {
                            (
                                connection.uuid.clone(),
                                connection.player,
                                connection.usid.clone(),
                            )
                        }),
                    None => self
                        .runtime
                        .network
                        .connections
                        .values()
                        .find(|connection| connection.uuid == args[1])
                        .map(|connection| {
                            (
                                connection.uuid.clone(),
                                connection.player,
                                connection.usid.clone(),
                            )
                        }),
                };
                let uuid = session
                    .as_ref()
                    .map_or_else(|| args[1].to_owned(), |session| session.0.clone());
                let player = session.as_ref().and_then(|session| session.1);
                let known_usid = self
                    .runtime
                    .net_server
                    .admins
                    .get_info_optional(&uuid)
                    .and_then(|info| info.admin_usid.clone());
                if session.is_none() && known_usid.is_none() {
                    return Err(io::Error::other(
                        "Nobody with that name or ID could be found. Use the player's UUID.",
                    ));
                }
                let usid = session
                    .as_ref()
                    .map(|session| session.2.clone())
                    .or(known_usid);
                match args[0] {
                    "add" => {
                        self.runtime
                            .net_server
                            .admins
                            .admin_player(&uuid, usid.as_deref().unwrap_or(""));
                    }
                    "remove" => {
                        self.runtime.net_server.admins.unadmin_player(&uuid);
                    }
                    _ => {
                        return Err(io::Error::other(
                            "Second parameter must be either 'add' or 'remove'.",
                        ));
                    }
                }
                if let Some(player) = player {
                    self.runtime.logic.players.player_mut(player).admin = args[0] == "add";
                }
                output.push(format!("Changed admin status of player: {}", args[1]));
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
                        output.push(format!("  all names used: {:?}", info.names));
                        output.push(format!("  IP: {}", info.last_ip));
                        output.push(format!("  all IPs used: {:?}", info.ips));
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
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "The Rust runtime has no JVM heap or System.gc operation.",
                ));
            }
            _ => unreachable!("All upstream registered commands are dispatched above"),
        }
        Ok(output)
    }
    fn configure(&mut self, args: &[&str], output: &mut Vec<String>) -> io::Result<()> {
        if args.is_empty() {
            for config in config::all() {
                output.push(format!(
                    "{}: {}\n  {}",
                    config.name,
                    config::display(self.runtime.settings.get(config.key).unwrap()),
                    config.description
                ));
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
                        SettingValue::Int(args[1].parse().map_err(io::Error::other)?)
                    }
                    SettingValue::String(_) => SettingValue::String(args[1].replace("\\n", "\n")),
                    _ => unreachable!(),
                }
            };
            self.runtime.settings.put(config.key, value);
            self.runtime.settings.force_save()?;
            if config.name.starts_with("socketInput") {
                self.toggle_socket()?;
            }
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
        match (name, args[0]) {
            ("subnet-ban", "add") => {
                if admins.subnet_bans.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That subnet is already banned."));
                }
                admins.add_subnet_ban(args[1]);
            }
            ("subnet-ban", "remove") => {
                if !admins.subnet_bans.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That subnet isn't banned."));
                }
                admins.remove_subnet_ban(args[1]);
            }
            ("dos-ban", "add") => admins.blacklist_dos(args[1]),
            ("dos-ban", "remove") => admins.unblacklist_dos(args[1]),
            ("name-ban", "add") => {
                if admins.banned_names.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That name regex is already banned."));
                }
                admins.add_name_ban(args[1])?;
            }
            ("name-ban", "remove") => {
                if !admins.banned_names.iter().any(|value| value == args[1]) {
                    return Err(io::Error::other("That name isn't banned."));
                }
                admins.banned_names.retain(|pattern| pattern != args[1]);
                admins.save();
            }
            ("whitelist", action @ ("add" | "remove")) => {
                if admins.get_info_optional(args[1]).is_none() {
                    return Err(io::Error::other(
                        "Player ID not found. Use the ID displayed when a player joins a server.",
                    ));
                }
                if action == "add" {
                    admins.whitelist(args[1]);
                } else {
                    admins.unwhitelist(args[1]);
                }
            }
            _ => {
                return Err(io::Error::other(
                    "Incorrect usage. Provide add/remove as the second argument.",
                ));
            }
        }
        output.push(format!("{name} {}: {}", args[0], args[1]));
        Ok(())
    }
    fn toggle_socket(&mut self) -> io::Result<()> {
        self.socket = None;
        if self.runtime.settings.get_bool("socket") {
            self.socket = Some(SocketInput::bind((
                self.runtime
                    .settings
                    .get_string("socketInputAddress")
                    .unwrap(),
                u16::try_from(self.runtime.settings.get_int("socketInputPort"))
                    .map_err(io::Error::other)?,
            ))?);
        }
        Ok(())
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
        self.next_game = None;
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

    pub fn flush_script_logs(&mut self) -> io::Result<()> {
        for log in self.runtime.scripts.take_logs().map_err(io::Error::other)? {
            self.log(&format!("[{}] {}: {}", log.level, log.source, log.message))?;
        }
        Ok(())
    }

    fn dispatch_logic_events(&mut self) -> io::Result<()> {
        self.runtime.pump_script_events()?;
        self.flush_script_logs()?;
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
            &mut self.runtime.map_random,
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
            self.in_game_over_wait = true;
            self.next_game = Some((
                Instant::now()
                    + Duration::from_secs(self.runtime.settings.get_int("roundExtraTime") as u64),
                map,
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
        self.runtime
            .with_runtime_services(|logic, services| logic.run_app_tasks(services))?;
        if let Some(socket) = &mut self.socket {
            let commands = socket.poll()?;
            for command in commands {
                self.handle_command(&command)?;
            }
        }
        for message in self.runtime.update_network()? {
            self.log(&message)?;
        }
        let now = Instant::now();
        if self
            .next_game
            .as_ref()
            .is_some_and(|(deadline, _)| now >= *deadline)
        {
            let (_, map) = self.next_game.take().unwrap();
            match self.runtime.reload_map(map, self.last_mode) {
                Ok(()) => {
                    self.in_game_over_wait = false;
                }
                Err(error) => {
                    self.log(&format!("Map load failed: {error}"))?;
                    self.runtime.network.close_server()?;
                }
            }
        }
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
        if let Some(error) = self.runtime.logic.logic_errors.first() {
            return Err(io::Error::other(format!(
                "Logic processor error: {error:?}"
            )));
        }
        if let Some(error) = self.runtime.logic.player_errors.first() {
            return Err(io::Error::other(error.to_string()));
        }
        if now >= self.next_settings_save {
            self.runtime
                .net_server
                .admins
                .force_save(&mut self.runtime.settings)?;
            self.runtime.settings.force_save()?;
            self.next_settings_save = now + Duration::from_secs(60);
        }
        if self.runtime.network.server() {
            self.runtime
                .network
                .provider
                .set_server_data(&self.runtime.host_descriptor())?;
        }
        Ok(())
    }
    pub fn dispose(&mut self) -> io::Result<()> {
        self.runtime.network.dispose()?;
        self.runtime
            .net_server
            .admins
            .force_save(&mut self.runtime.settings)?;
        self.runtime.settings.force_save()?;
        self.socket = None;
        Ok(())
    }
}
