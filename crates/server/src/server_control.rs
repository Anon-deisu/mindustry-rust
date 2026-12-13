// Source: server/src/mindustry/server/ServerControl.java
use crate::{
    commands::{self, COMMANDS},
    config,
    maps::ShuffleMode,
    runtime::ServerRuntime,
    save_hooks::autosave_ticks,
    socket_input::SocketInput,
};
use mindustry::{
    arc::{settings::SettingValue, util::TimerTask},
    core::State,
    entities::application_tasks::ApplicationTask,
    game::{Gamemode, Team},
    io::{SaveOptions, json_reader::{self, Jval}},
};
use std::{
    cell::Cell,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

const DEFAULT_RULES: &str =
    "reactorExplosions: false\nlogicUnitBuild: false\nlogicUnitDeconstruct: false";

// Arc's Jval and JsonValue keep the file order, including duplicate keys.
fn rule_entries(text: &str) -> io::Result<Vec<(String, Jval)>> {
    match json_reader::parse_hjson_document(text).map_err(io::Error::other)? {
        Jval::Object(entries) => Ok(entries),
        _ => Err(io::Error::other("Global rules must be an object")),
    }
}

fn rules_text(entries: &[(String, Jval)]) -> String {
    let mut text = String::new();
    for (name, value) in entries {
        text.push_str(&Jval::String(name.clone()).to_plain());
        text.push_str(": ");
        text.push_str(&value.to_plain());
        text.push('\n');
    }
    text
}

fn display_map_name(map: &mindustry::maps::Map) -> String {
    // Arc Strings.capitalize treats underscores and hyphens as word separators.
    map.plain_name().split(['_', '-']).map(|word| {
        let mut chars = word.chars();
        let Some(first) = chars.next() else { return String::new() };
        let mut upper = first.to_uppercase();
        let capital = upper.next().unwrap();
        let first = if first.len_utf16() == 1 && upper.next().is_none() { capital } else { first };
        format!("{first}{}", chars.as_str())
    }).collect::<Vec<_>>().join(" ")
}

struct NextGame {
    map: mindustry::maps::Map,
    task: TimerTask<ApplicationTask>,
    ready: Rc<Cell<bool>>,
}

#[derive(Clone)]
struct ManualSave {
    file: PathBuf,
    options: SaveOptions,
}

pub struct ServerControl {
    pub runtime: ServerRuntime,
    pub handler: mindustry::arc::util::command_handler::CommandHandler<&'static str>,
    pub exit: bool,
    pub last_mode: Gamemode,
    pub in_game_over_wait: bool,
    suggested: Option<String>,
    next_game: Option<NextGame>,
    pending_saves: Vec<ManualSave>,
    ready_save: Rc<Cell<Option<ManualSave>>>,
    update_auto_paused: Rc<Cell<bool>>,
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
        let mut control = Self {
            runtime,
            handler: commands::handler(),
            exit: false,
            last_mode,
            in_game_over_wait: false,
            suggested: None,
            next_game: None,
            pending_saves: Vec::new(),
            ready_save: Rc::new(Cell::new(None)),
            update_auto_paused: Rc::new(Cell::new(false)),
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
            let migrate = || -> io::Result<()> {
                let mut entries = if rules_file.exists() {
                    rule_entries(&fs::read_to_string(&rules_file)?)?
                } else {
                    Vec::new()
                };
                entries.extend(rule_entries(&previous)?);
                fs::write(&rules_file, rules_text(&entries))
            };
            match migrate() {
                Ok(()) => control.runtime.settings.remove("globalrules"),
                Err(error) => control.log(&format!("[E] Failed to load previous global rules: {error}"))?,
            }
        }
        // Script update listeners are registered before ServerControl, as in ServerLauncher.
        let auto_paused = Rc::clone(&control.update_auto_paused);
        control.runtime.simulation_events.run(
            mindustry::game::event_type::Trigger::Update,
            move |events, context| {
                if !context.state.is_game() {
                    return Ok(());
                }
                if context.settings.get_bool("autoPause") {
                    if context.players.iter_group().next().is_none() {
                        auto_paused.set(true);
                        context.set_state(events, State::Paused)?;
                    } else if auto_paused.get() {
                        auto_paused.set(false);
                        context.set_state(events, State::Playing)?;
                    }
                } else if auto_paused.get() && context.state.is_paused() {
                    context.set_state(events, State::Playing)?;
                    auto_paused.set(false);
                }
                Ok(())
            },
        );
        // ServerControl's PlayEvent runs before Logic::play seeds core inventories.
        // Read the file each round and mutate the live RulesRef shared by the world.
        control.runtime.simulation_events.on(
            &mindustry::arc::events::EventListener::<
                mindustry::core::simulation_events::SimulationEvents,
                mindustry::game::event_type::PlayEvent,
            >::new(move |_, context, _| {
                let apply = || -> io::Result<()> {
                    let entries = rule_entries(&fs::read_to_string(&rules_file)?)?;
                    let read = mindustry::io::json_io::JsonReadContext {
                        building: &|position| context.world.current_build_ref(position),
                        marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
                        unit_internal: &|reference| context.units.resolve_unit_type(reference).internal,
                    };
                    let mut rules = context.state.rules.borrow_mut();
                    for (name, value) in entries {
                        let mut field = serde_json::Map::new();
                        field.insert(name, value.into_serde());
                        mindustry::io::json_io::ContextJson::read_fields(
                            &mut *rules, &field.into(), context.scripts.registry, &read,
                        ).map_err(io::Error::other)?;
                    }
                    Ok(())
                };
                // ServerControl catches readFields errors after any earlier assignments.
                if let Err(error) = apply() {
                    eprintln!("[E] Error applying custom rules, proceeding without them. {error}");
                }
                Ok(())
            }),
        );
        control.toggle_socket()?;
        for message in std::mem::take(&mut control.runtime.initial_messages) {
            control.log(&message)?;
        }
        if control.runtime.settings.get_bool("autoUpdate") {
            let file = control.runtime.data_directory.join("saves/autosavebe.msav");
            if file.exists() {
                control.runtime.load_save(&file)?;
                control.runtime.set_state(State::Playing)?;
                control.runtime.open_server()?;
            }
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
        let result = self.execute(command, &arguments);
        self.suggested = None;
        match result {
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
    fn list_players(&self, output: &mut Vec<String>, detailed: bool) -> io::Result<()> {
        let players = &self.runtime.logic.players;
        let count = players.player_group.size();
        if count == 0 {
            output.push(if detailed {
                "No players are currently in the server.".into()
            } else {
                "  No players connected.".into()
            });
            return Ok(());
        }
        let indent = if detailed { "" } else { "  " };
        output.push(format!("{indent}Players: {count}"));
        for player in players.iter_group() {
            let connection = self
                .runtime
                .network
                .connections
                .values()
                .find(|connection| connection.player == Some(player.id))
                .ok_or_else(|| io::Error::other("Server player has no NetConnection"))?;
            let role = if player.admin { "[A]" } else { "[P]" };
            let name = player.plain_name();
            if detailed {
                output.push(format!(
                    " {role} {name} / ID: {} / IP: {}",
                    connection.uuid, connection.address
                ));
            } else {
                output.push(format!("    {role} {name} / {}", connection.uuid));
            }
        }
        Ok(())
    }
    fn execute(&mut self, name: &str, args: &[&str]) -> io::Result<Vec<String>> {
        let mut output = Vec::new();
        match name {
            "help" => {
                let commands: Vec<_> = if args.is_empty() {
                    COMMANDS.iter().collect()
                } else {
                    vec![
                        COMMANDS
                            .iter()
                            .find(|command| command.name.eq_ignore_ascii_case(args[0]))
                            .ok_or_else(|| {
                                io::Error::other(format!("Command {} not found!", args[0]))
                            })?,
                    ]
                };
                output.extend(commands.into_iter().map(|command| {
                    format!(
                        "{} {} - {}",
                        command.name, command.parameters, command.description
                    )
                }));
            }
            "version" => output.push(format!(
                "Mindustry {} | Rust port | upstream 19a0f40d44514f4802a8b79770456e7e32e34da0",
                self.runtime.version.combined()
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
                    let selected = self.runtime.maps.shuffled(
                        mode,
                        &self.runtime.logic.state.map,
                        &mut self.runtime.map_random,
                    );
                    if let Some(map) = &selected {
                        self.log(&format!("Randomized next map to be {}.", map.plain_name()))?;
                    }
                    selected
                };
                // ServerControl.host resets after selection, even if shuffle returned no map.
                self.log("Loading map...")?;
                self.runtime.reset_game()?;
                let Some(map) = map else {
                    return Ok(output);
                };
                self.last_mode = mode;
                self.runtime
                    .settings
                    .put("lastServerMode", SettingValue::String(mode.name().into()));
                self.runtime.load_map(map, mode)?;
                self.runtime.open_server()?;
                output.push("Map loaded; server opened.".into());
            }
            "maps" => {
                let maps = &self.runtime.maps;
                let custom = args.is_empty() || matches!(args[0], "all" | "custom");
                let builtin = !args.is_empty() && matches!(args[0], "all" | "default");
                let mut listed = maps.all.iter().filter(|map| {
                    (custom && map.custom) || (builtin && maps.is_default(map))
                }).peekable();
                if maps.all.is_empty() {
                    output.push("No maps found.".into());
                } else if listed.peek().is_none() {
                    output.push("No custom maps loaded. To display built-in maps, use the \"all\" argument.".into());
                } else {
                    output.push("Maps:".into());
                    for map in listed {
                        let name = map.plain_name().replace(' ', "_");
                        let (width, height) = (map.width, map.height);
                        if map.custom {
                            let file = map.file.file_name().unwrap().to_string_lossy();
                            output.push(format!("  {name} ({file}): Custom / {width}x{height}"));
                        } else {
                            output.push(format!("  {name}: Default / {width}x{height}"));
                        }
                    }
                }
                output.push(format!(
                    "Map directory: {}",
                    std::path::absolute(&maps.custom_directory)?.display()
                ));
            }
            "reloadmaps" => {
                let maps = &mut self.runtime.maps;
                let before = maps.all.len();
                output.extend(maps.reload(self.runtime.version.build, &self.runtime.mods)?);
                let after = maps.all.len();
                output.push(if after > before {
                    format!("{} new map(s) found and reloaded.", after - before)
                } else if after < before {
                    format!("{} old map(s) deleted.", before - after)
                } else {
                    "Maps reloaded.".into()
                });
            }
            "reloadassets" => {
                self.runtime.reload_assets()?;
                output.push(format!(
                    "Loaded {} data asset files.",
                    self.runtime.data_assets.len()
                ));
            }
            "status" => {
                let state = &self.runtime.logic.state;
                if state.is_menu() {
                    output.push("Status: server closed".into());
                } else {
                    output.push("Status:".into());
                    output.push(format!(
                        "  Playing on map {} / Wave {}",
                        display_map_name(&state.map),
                        state.wave
                    ));
                    if state.rules.borrow().waves {
                        output.push(format!(
                            "{} seconds until next wave.",
                            (state.wavetime / 60.0) as i32
                        ));
                    }
                    output.push(format!(
                        "  {} units / {} enemies",
                        self.runtime.logic.units.units.len(),
                        state.enemies
                    ));
                    output.push(format!("{} FPS", self.runtime.frames_per_second));
                    self.list_players(&mut output, false)?;
                }
            }
            "mods" => {
                for loaded in &self.runtime.mods.mods {
                    output.push(format!(
                        "{} {} ({:?})",
                        loaded.meta.display_name.as_deref().unwrap_or("null"),
                        loaded.meta.version.as_deref().unwrap_or("null"),
                        loaded.state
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
                let loaded = self
                    .runtime
                    .mods
                    .mods
                    .iter()
                    .find(|loaded| {
                        loaded
                            .meta
                            .name
                            .as_deref()
                            .is_some_and(|name| name.eq_ignore_ascii_case(args[0]))
                    })
                    .ok_or_else(|| {
                        io::Error::other(format!("No mod with name '{}' found.", args[0]))
                    })?;
                output.push(format!("Name: {}\nInternal Name: {}\nVersion: {}\nAuthor: {}\nPath: {}\nDescription: {}", loaded.meta.display_name.as_deref().unwrap_or("null"), loaded.name, loaded.meta.version.as_deref().unwrap_or("null"), loaded.meta.author.as_deref().unwrap_or("null"), loaded.file.display(), loaded.meta.description.as_deref().unwrap_or("null")));
            }
            "js" => {
                output.push(self.runtime.run_script_console(args[0])?);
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
                if self.runtime.logic.state.is_menu() {
                    return Err(io::Error::other("Cannot pause without a game running."));
                }
                let pause = args[0] == "on";
                self.runtime.auto_paused = false;
                self.runtime.set_state(if pause { State::Paused } else { State::Playing })?;
                output.push(if pause { "Game paused." } else { "Game unpaused." }.into());
            }
            "rules" => {
                let path = self.runtime.data_directory.join("rules.hjson");
                let mut entries = rule_entries(&fs::read_to_string(&path)?)?;
                if args.is_empty() {
                    output.push(format!("Rules:\n{}", rules_text(&entries)));
                } else {
                    if args.len() < 2 {
                        return Err(io::Error::other(
                            "Invalid usage. Specify which rule to remove or add.",
                        ));
                    }
                    let name = args[1];
                    // JsonValue.has/remove find the first case-insensitive match.
                    let index = entries.iter().position(|(key, _)| key.eq_ignore_ascii_case(name));
                    match args[0] {
                        "remove" => {
                            let index = index.ok_or_else(|| {
                                io::Error::other("Rule not defined, so not removed.")
                            })?;
                            // Removal affects the next PlayEvent, not the live round.
                            entries.remove(index);
                            output.push(format!("Rule '{name}' removed."));
                        }
                        "add" => {
                            if args.len() < 3 {
                                return Err(io::Error::other(
                                    "Missing last argument. Specify which value to set the rule to.",
                                ));
                            }
                            let result = mindustry::net::rule_calls::set_rule(
                                &mut self.runtime.logic.state.rules.borrow_mut(),
                                name,
                                args[2],
                                &self.runtime.content,
                                &mindustry::io::json_io::JsonReadContext {
                                    building: &|position| self.runtime.logic.world.current_build_ref(position),
                                    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
                                    unit_internal: &|reference| self.runtime.logic.units.resolve_unit_type(reference).internal,
                                },
                            );
                            match result {
                                Ok(()) => {
                                    // Keep the supplied value, including content names and JSON types.
                                    let value = json_reader::parse_document(args[2]).map_err(io::Error::other)?;
                                    if let Some(index) = index {
                                        entries.remove(index);
                                    }
                                    let display = match &value {
                                        Jval::String(text) => text.replace('\n', " "),
                                        _ => value.to_plain(),
                                    };
                                    entries.push((name.into(), value));
                                    output.push(format!("Changed rule: {name}: {display}"));
                                }
                                Err(error) => self.log(&format!("[E] Error parsing rule JSON: {error}"))?,
                            }
                        }
                        _ => {
                            return Err(io::Error::other(
                                "Invalid usage. Either add or remove rules.",
                            ));
                        }
                    }
                    // The original setRules call also follows a rejected add.
                    fs::write(path, rules_text(&entries))?;
                    if self.runtime.network.server() {
                        self.runtime.send_rules()?;
                    }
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
                            items.set(&item.reference(), capacity);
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
                    output.push(format!("Player limit set to {limit}."));
                }
            }
            "config" => self.configure(args, &mut output)?,
            "shuffle" => {
                if let Some(value) = args.first() {
                    let mode = ShuffleMode::parse(value).map_err(io::Error::other)?;
                    self.runtime
                        .settings
                        .put("shufflemode", SettingValue::String(mode.name().into()));
                    self.runtime.maps.shuffle = mode;
                    output.push(format!("Shuffle mode set to '{}'.", mode.name()));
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
                    .cloned()
                    .ok_or_else(|| io::Error::other(format!("No map '{}' found.", args[0])))?;
                output.push(format!("Next map set to '{}'.", map.plain_name()));
                self.runtime.maps.next_override = Some(map);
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
                    self.autosaves()?.into_iter()
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .ok_or_else(|| io::Error::other("No auto-saves found! Type `config autosave true` to enable auto-saves."))?.0
                };
                self.runtime.load_save(&file)?;
                self.runtime.logic.state.rules.borrow_mut().sector = None;
                self.runtime.set_state(State::Playing)?;
                self.runtime.open_server()?;
                output.push("Save loaded.".into());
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
                self.pending_saves.push(ManualSave { file, options });
            }
            "saves" => {
                for entry in fs::read_dir(self.runtime.data_directory.join("saves"))? {
                    let path = entry?.path();
                    if path
                        .extension()
                        .is_some_and(|extension| extension == "msav")
                    {
                        output.push(path.file_stem().unwrap().to_string_lossy().into_owned());
                    }
                }
            }
            "gameover" => {
                if self.runtime.logic.state.is_menu() {
                    return Err(io::Error::other("Not playing a map."));
                }
                self.log("Core destroyed.")?;
                self.in_game_over_wait = false;
                let wave_team = self.runtime.logic.state.rules.borrow().wave_team;
                let mut event = mindustry::game::event_type::GameOverEvent::new(wave_team);
                self.runtime.fire_round_event(&mut event)?;
                self.game_over(event.winner())?;
            }
            "players" => self.list_players(&mut output, true)?,
            "kick" => {
                self.require_game()?;
                let player = self
                    .runtime
                    .logic
                    .players
                    .iter_group()
                    .find(|player| player.name.as_deref() == Some(args[0]))
                    .ok_or_else(|| io::Error::other("Nobody with that name could be found..."))?;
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
                if self.runtime.net_server.admins.get_banned().is_empty() {
                    output.push("No ID-banned players have been found.".into());
                }
                if self.runtime.net_server.admins.banned_ips.is_empty() {
                    output.push("No IP-banned players have been found.".into());
                }
                output.extend(
                    self.runtime
                        .net_server
                        .admins
                        .get_banned()
                        .iter()
                        .map(|info| {
                            format!(
                                "{} / Last known name: '{}'",
                                info.id,
                                info.plain_last_name()
                            )
                        }),
                );
                output.extend(
                    self.runtime
                        .net_server
                        .admins
                        .banned_ips
                        .iter()
                        .map(|ip| format!("IP: {ip}")),
                );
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
                if !self.runtime.net_server.admins.pardon(args[0]) {
                    return Err(io::Error::other("That ID can't be found."));
                }
                output.push(format!("Pardoned player: {}", args[0]));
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
                        .find(|connection| connection.player == Some(player)),
                    None => self
                        .runtime
                        .network
                        .connections
                        .values()
                        .find(|connection| connection.uuid == args[1]),
                };
                let uuid =
                    session.as_ref().map_or_else(|| args[1].to_owned(), |session| session.uuid.clone());
                let player = session.as_ref().and_then(|session| session.player);
                let info = self
                    .runtime
                    .net_server
                    .admins
                    .get_info_optional(&uuid)
                    .ok_or_else(|| {
                        io::Error::other(
                            "Nobody with that name or ID could be found. Use the player's UUID.",
                        )
                    })?;
                let usid = session.as_ref()
                    .map(|session| session.usid.clone())
                    .or_else(|| info.admin_usid.clone());
                drop(session);
                match args[0] {
                    "add" => {
                        self.runtime.net_server.admins.admin_player(
                            &uuid,
                            usid.as_deref().ok_or_else(|| {
                                io::Error::other("This player has no authenticated USID.")
                            })?,
                        );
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
                output.extend(
                    self.runtime
                        .net_server
                        .admins
                        .get_admins()
                        .iter()
                        .map(|info| {
                            format!(
                                "{} / ID: '{}' / IP: '{}'",
                                info.plain_last_name(),
                                info.id,
                                info.last_ip
                            )
                        }),
                );
                if output.is_empty() {
                    output.push("No admins have been found.".into());
                }
            }
            "info" | "search" => {
                let found = if name == "info" {
                    self.runtime.net_server.admins.find_by_name(args[0])
                } else {
                    self.runtime.net_server.admins.search_names(args[0])
                };
                for info in found {
                    output.push(format!(
                        "{} / UUID: {} / names: {:?} / IPs: {:?} / joins: {} / kicks: {}",
                        info.plain_last_name(),
                        info.id,
                        info.names,
                        info.ips,
                        info.times_joined,
                        info.times_kicked
                    ));
                }
                if output.is_empty() {
                    output.push("Nobody with that name could be found.".into());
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
                io::Error::other("Unknown config. Run config without arguments for a list.")
            })?;
        if args.len() > 1 {
            let value = if args[1] == "default" {
                config.default
            } else {
                match config.default {
                    SettingValue::Bool(_) => SettingValue::Bool(matches!(args[1], "on" | "true")),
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
        output.push(format!(
            "{}: {}",
            config.name,
            config::display(self.runtime.settings.get(config.key).unwrap())
        ));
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
                "subnet-ban" => output.extend(admins.subnet_bans.clone()),
                "dos-ban" => output.extend(admins.dos_blacklist.iter().cloned()),
                "name-ban" => output.extend(admins.banned_names.clone()),
                "whitelist" => output.extend(
                    admins
                        .get_whitelisted(self.runtime.settings.get_bool("whitelist"))
                        .iter()
                        .map(|info| format!("{} / {}", info.plain_last_name(), info.id)),
                ),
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
            return Err(io::Error::other("Provide a value to add or remove."));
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
    fn autosaves(&self) -> io::Result<Vec<(PathBuf, f32)>> {
        let mut result = Vec::new();
        for file in crate::runtime::files_recursive(&self.runtime.data_directory.join("saves"))? {
            if file
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("auto_")
            {
                // Seq.sort and Seq.min both use Floatf on Fi.lastModified() milliseconds.
                let modified = chrono::DateTime::<chrono::Utc>::from(file.metadata()?.modified()?);
                result.push((file, modified.timestamp_millis() as f32));
            }
        }
        Ok(result)
    }
    fn cancel_play_task(&mut self) {
        if let Some(next) = self.next_game.take() {
            next.task.cancel();
        }
    }
    fn schedule_map(&mut self, map: mindustry::maps::Map, delay: i32) -> io::Result<()> {
        self.in_game_over_wait = true;
        self.cancel_play_task();
        let timers = &self.runtime.logic.world.wall_timers;
        let timer = timers.instance()?;
        // An already posted callback belongs only to the map it was scheduled for.
        let ready = Rc::new(Cell::new(false));
        let posted = Rc::clone(&ready);
        let task = timers.task(ApplicationTask::Runnable(Rc::new(move || posted.set(true))));
        let task = timer.schedule_task(task, delay as f32, 0.0, 0)?;
        self.next_game = Some(NextGame { map, task, ready });
        Ok(())
    }
    fn game_over(&mut self, winner: mindustry::TeamId) -> io::Result<()> {
        if self.in_game_over_wait {
            return Ok(());
        }
        let state = &self.runtime.logic.state;
        let result = if state.rules.borrow().waves {
            format!("Reached wave {}", state.wave)
        } else {
            format!("Team {} is victorious", Team::all()[winner as usize].name)
        };
        let online = self.runtime.logic.players.iter_group().count();
        let map_name = display_map_name(&state.map);
        self.log(&format!("Game over! {result} with {online} players online on map {map_name}."))?;
        if let Some(map) = self.runtime.maps.next(
            self.last_mode,
            &self.runtime.logic.state.map,
            &mut self.runtime.map_random,
        ) {
            let delay = self.runtime.settings.get_int("roundExtraTime");
            let header = if self.runtime.logic.state.rules.borrow().pvp {
                format!(
                    "[accent]The {} team is victorious![]\n",
                    Team::all()[winner as usize].colored_name(&Team::all()[winner as usize].name)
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
                delay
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
            self.schedule_map(map, delay)?;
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
        // Both timers run at their own queue positions, on either side of Groups.clear.
        let queue = self.runtime.logic.world.app_tasks.clone();
        queue.try_run(|task| -> io::Result<()> {
            self.runtime.with_runtime_services(|logic, services| {
                logic.run_app_task(task, services, None)
            })?;
            if let Some(save) = self.ready_save.take() {
                self.runtime.save_game(&save.file, &save.options)?;
                self.log(&format!("Saved to {}.", save.file.display()))?;
            }
            if self.runtime.net_server.client_commands.vote_timer_ready() {
                self.runtime.net_server.update_client_commands(
                    &mut self.runtime.network,
                    &self.runtime.logic,
                    crate::server_network::headless_local_message,
                )?;
            }
            if self.next_game.as_ref().is_some_and(|next| next.ready.get()) {
                let next = self.next_game.take().unwrap();
                match self.runtime.reload_map(next.map, self.last_mode) {
                    Ok(()) => self.in_game_over_wait = false,
                    Err(error) => {
                        self.log(&format!("Map load failed: {error}"))?;
                        self.runtime.network.close_server()?;
                    }
                }
            }
            Ok(())
        })?;
        if let Some(socket) = &mut self.socket {
            let commands = socket.poll()?;
            for command in commands {
                self.handle_command(&command)?;
            }
        }
        // Console and startup commands arrive before the drain, socket commands after it.
        // In Arc all three post their save from inside the current application batch.
        for save in self.pending_saves.drain(..) {
            let ready = Rc::clone(&self.ready_save);
            queue.post(ApplicationTask::Runnable(Rc::new(move || {
                ready.set(Some(save.clone()));
            })));
        }
        // Discovery reads the live map and Groups.player when the request arrives.
        if self.runtime.network.server() {
            self.runtime
                .network
                .provider
                .set_server_data(&self.runtime.host_descriptor())?;
        }
        for message in self.runtime.update_network()? {
            self.log(&message)?;
        }
        let now = Instant::now();
        if self.runtime.logic.state.is_playing()
            && self.runtime.settings.get_bool("autosave")
            && self.runtime.autosave_count.get_first(
                autosave_ticks(&self.runtime.settings),
                self.runtime.logic.time.time,
            )
        {
            let max = self.runtime.settings.get_int("autosaveAmount");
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
            let mut files = self.autosaves()?;
            files.sort_by(|a, b| b.1.total_cmp(&a.1));
            let keep = usize::try_from(max.wrapping_sub(1)).map_err(io::Error::other)?;
            for (path, _) in files.into_iter().skip(keep) {
                // ServerControl ignores Fi.delete()'s boolean result.
                let _ = fs::remove_file(path);
            }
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
        // Lend the pause flag to the synchronous Trigger.update listener. Commands
        // and ResetEvent keep using ServerRuntime's flag between logic updates.
        self.update_auto_paused.swap(Cell::from_mut(&mut self.runtime.auto_paused));
        let result = self.runtime.update_logic(delta);
        self.update_auto_paused.swap(Cell::from_mut(&mut self.runtime.auto_paused));
        result?;
        // ServerLauncher updates Logic (including GameOverEvent) before NetServer.
        for event in std::mem::take(&mut self.runtime.logic.events) {
            if let mindustry::core::logic::LogicEvent::GameOver { winner } = event {
                self.game_over(winner)?;
            }
        }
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
