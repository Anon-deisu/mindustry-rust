// Source: server/src/mindustry/server/ServerControl.java
// Source: Arc/arc-core/src/arc/util/Strings.java (capitalize, levenshtein)
// Source: Arc/arc-core/src/arc/util/CommandHandler.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
// Command registration order and usage strings are preserved from upstream.
#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub name: &'static str,
    pub parameters: &'static str,
    pub description: &'static str,
}
pub const COMMANDS: &[Command] = &[
    Command {
        name: "help",
        parameters: "[command]",
        description: "Display the command list, or get help for a specific command.",
    },
    Command {
        name: "version",
        parameters: "",
        description: "Displays server version info.",
    },
    Command {
        name: "exit",
        parameters: "",
        description: "Exit the server application.",
    },
    Command {
        name: "stop",
        parameters: "",
        description: "Stop hosting the server.",
    },
    Command {
        name: "host",
        parameters: "[mapname] [mode]",
        description: "Open the server. Will default to survival and a random map if not specified.",
    },
    Command {
        name: "maps",
        parameters: "[all/custom/default]",
        description: "Display available maps. Displays only custom maps by default.",
    },
    Command {
        name: "reloadassets",
        parameters: "",
        description: "Reload all content/patch asset files from disk.",
    },
    Command {
        name: "reloadmaps",
        parameters: "",
        description: "Reload all maps from disk.",
    },
    Command {
        name: "status",
        parameters: "",
        description: "Display server status.",
    },
    Command {
        name: "mods",
        parameters: "",
        description: "Display all loaded mods.",
    },
    Command {
        name: "mod",
        parameters: "<name...>",
        description: "Display information about a loaded plugin.",
    },
    Command {
        name: "js",
        parameters: "<script...>",
        description: "Run arbitrary Javascript.",
    },
    Command {
        name: "say",
        parameters: "<message...>",
        description: "Send a message to all players.",
    },
    Command {
        name: "pause",
        parameters: "<on/off>",
        description: "Pause or unpause the game.",
    },
    Command {
        name: "rules",
        parameters: "[remove/add] [name] [value...]",
        description: "List, remove or add global rules. These will apply regardless of map.",
    },
    Command {
        name: "dumpsettings",
        parameters: "",
        description: "Print every settings value. Useful for debugging.",
    },
    Command {
        name: "fillitems",
        parameters: "[team]",
        description: "Fill the core with items.",
    },
    Command {
        name: "playerlimit",
        parameters: "[off/somenumber]",
        description: "Set the server player limit.",
    },
    Command {
        name: "config",
        parameters: "[name] [value...]",
        description: "Configure server settings.",
    },
    Command {
        name: "subnet-ban",
        parameters: "[add/remove] [address]",
        description: "Ban a subnet. This simply rejects all connections with IPs starting with some string.",
    },
    Command {
        name: "name-ban",
        parameters: "[add/remove/clear] [regex]",
        description: "Ban a name by case-insensitive regex.",
    },
    Command {
        name: "whitelist",
        parameters: "[add/remove] [ID]",
        description: "Add/remove players from the whitelist using their ID.",
    },
    Command {
        name: "shuffle",
        parameters: "[none/all/custom/builtin]",
        description: "Set map shuffling mode.",
    },
    Command {
        name: "nextmap",
        parameters: "<mapname...>",
        description: "Set the next map to be played after a game-over. Overrides shuffling.",
    },
    Command {
        name: "kick",
        parameters: "<username...>",
        description: "Kick a person by name.",
    },
    Command {
        name: "ban",
        parameters: "<type-id/name/ip> <username/IP/ID...>",
        description: "Ban a person.",
    },
    Command {
        name: "bans",
        parameters: "",
        description: "List all banned IPs and IDs.",
    },
    Command {
        name: "unban",
        parameters: "<ip/ID>",
        description: "Completely unban a person by IP or ID.",
    },
    Command {
        name: "pardon",
        parameters: "<ID>",
        description: "Pardons a votekicked player by ID and allows them to join again.",
    },
    Command {
        name: "admin",
        parameters: "<add/remove> <username/ID...>",
        description: "Make an online user admin",
    },
    Command {
        name: "admins",
        parameters: "",
        description: "List all admins.",
    },
    Command {
        name: "players",
        parameters: "",
        description: "List all players currently in game.",
    },
    Command {
        name: "runwave",
        parameters: "",
        description: "Trigger the next wave.",
    },
    Command {
        name: "loadautosave",
        parameters: "",
        description: "Loads the last auto-save.",
    },
    Command {
        name: "load",
        parameters: "<slot>",
        description: "Load a save from a slot.",
    },
    Command {
        name: "save",
        parameters: "<slot> [embedAssets]",
        description: "Save game state to a slot.",
    },
    Command {
        name: "saves",
        parameters: "",
        description: "List all saves in the save directory.",
    },
    Command {
        name: "gameover",
        parameters: "",
        description: "Force a game over.",
    },
    Command {
        name: "info",
        parameters: "<IP/UUID/name...>",
        description: "Find player info(s). Can optionally check for all names or IPs a player has had.",
    },
    Command {
        name: "search",
        parameters: "<name...>",
        description: "Search players who have used part of a name.",
    },
    Command {
        name: "gc",
        parameters: "",
        description: "Trigger a garbage collection. Testing only.",
    },
    Command {
        name: "yes",
        parameters: "",
        description: "Run the last suggested incorrect command.",
    },
    Command {
        name: "dos-ban",
        parameters: "[add/remove] [ip]",
        description: "Add or remove a DOS ban.",
    },
];

pub fn handler() -> mindustry::arc::util::command_handler::CommandHandler<&'static str> {
    let mut handler = mindustry::arc::util::command_handler::CommandHandler::new("");
    for command in COMMANDS {
        handler
            .register(
                command.name,
                command.parameters,
                command.description,
                command.name,
            )
            .expect("ServerControl's source command parameter declarations are valid");
    }
    handler
}

pub fn closest(name: &str) -> Option<&'static Command> {
    let mut result = None;
    let mut minimum = 3;
    for command in COMMANDS {
        let distance = levenshtein(name, command.name);
        if distance < minimum {
            minimum = distance;
            result = Some(command);
        }
    }
    result.filter(|command| command.name != "yes")
}

pub fn capitalize(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    let mut next = true;
    for ch in name.chars() {
        let separator = matches!(ch, '_' | '-');
        if separator {
            result.push(' ');
        } else if next {
            let mut upper = ch.to_uppercase();
            let first = upper.next().unwrap();
            result.push(if upper.next().is_none() { first } else { ch });
        } else {
            result.push(ch);
        }
        next = separator;
    }
    result
}

fn levenshtein(left: &str, right: &str) -> usize {
    let right: Vec<_> = right.encode_utf16().collect();
    let mut row: Vec<_> = (0..=right.len()).collect();
    for (index, character) in left.encode_utf16().enumerate() {
        let mut diagonal = row[0];
        row[0] = index + 1;
        for (column, other) in right.iter().enumerate() {
            let above = row[column + 1];
            row[column + 1] = (above + 1)
                .min(row[column] + 1)
                .min(diagonal + usize::from(character != *other));
            diagonal = above;
        }
    }
    row[right.len()]
}
