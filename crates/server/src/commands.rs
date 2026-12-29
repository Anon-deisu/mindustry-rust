// Source: server/src/mindustry/server/ServerControl.java
// Source: Arc/arc-core/src/arc/util/Strings.java (capitalize, levenshtein)
// Source: Arc/arc-core/src/arc/util/CommandHandler.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
// Command registration order and usage strings are preserved from upstream.
use mindustry::{
    arc::util::command_handler::{Command as RegisteredCommand, CommandHandler},
    modding::java_mod::CallbackId,
};

#[derive(Clone, Copy)]
pub enum Runner {
    Builtin(&'static str),
    Plugin(CallbackId),
}

#[derive(Clone, Copy, Debug)]
struct Command {
    name: &'static str,
    parameters: &'static str,
    description: &'static str,
}
const COMMANDS: &[Command] = &[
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

pub fn handler() -> CommandHandler<Runner> {
    let mut handler = CommandHandler::new("");
    for command in COMMANDS {
        handler
            .register(
                command.name,
                command.parameters,
                command.description,
                Runner::Builtin(command.name),
            )
            .expect("ServerControl's source command parameter declarations are valid");
    }
    handler
}

pub fn closest<'a, R>(handler: &'a CommandHandler<R>, name: &str) -> Option<&'a str> {
    let mut result = None;
    let mut minimum = 3;
    for command in handler.get_command_list() {
        let distance = levenshtein(name, &command.text);
        if distance < minimum {
            minimum = distance;
            result = Some(command.text.as_str());
        }
    }
    result.filter(|command| *command != "yes")
}

pub fn help<R>(handler: &CommandHandler<R>, name: Option<&str>) -> std::io::Result<Vec<String>> {
    let commands = handler.get_command_list();
    let usage = |command: &RegisteredCommand<R>| {
        let spacer = if command.param_text.is_empty() { "" } else { " &lc&fi" };
        format!(
            "  &b&lb {}{spacer}{}&fr - &lw{}",
            command.text,
            command.param_text,
            command.description,
        )
    };
    if let Some(name) = name {
        let command = commands.into_iter()
            .find(|command| mindustry::arc::util::strings::equals_ignore_case(&command.text, name))
            .ok_or_else(|| std::io::Error::other(format!("Command {name} not found!")))?;
        Ok(vec![format!("{}:", command.text), usage(command)])
    } else {
        let mut lines = vec!["Commands:".into()];
        lines.extend(commands.into_iter().map(usage));
        Ok(lines)
    }
}

pub use mindustry::arc::util::strings::capitalize;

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
