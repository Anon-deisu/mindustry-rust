// Source: Arc/arc-core/src/arc/util/CommandHandler.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
//! One ordered registry owns command metadata, parameter grammar, and runners.
//! The runner type is supplied by the embedding application so handlers can
//! borrow its authoritative state instead of capturing a duplicate runtime.
use std::{collections::HashMap, error::Error, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResponseType {
    NoCommand,
    UnknownCommand,
    FewArguments,
    ManyArguments,
    Valid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandParam {
    pub name: String,
    pub optional: bool,
    pub variadic: bool,
}

pub struct Command<R> {
    pub text: String,
    pub param_text: String,
    pub description: String,
    pub params: Vec<CommandParam>,
    pub runner: R,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandError(pub String);
impl fmt::Display for CommandError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}
impl Error for CommandError {}

impl<R> Command<R> {
    pub fn new(
        text: impl Into<String>,
        param_text: impl Into<String>,
        description: impl Into<String>,
        runner: R,
    ) -> Result<Self, CommandError> {
        let param_text = param_text.into();
        let mut params = Vec::new();
        if !param_text.is_empty() {
            // Java split(" ") preserves interior empties, but drops trailing ones.
            let parts = param_text.split(' ').collect::<Vec<_>>();
            let end = parts
                .iter()
                .rposition(|part| !part.is_empty())
                .map_or(0, |i| i + 1);
            let mut had_optional = false;
            for (index, &param) in parts[..end].iter().enumerate() {
                if param.encode_utf16().count() <= 2 {
                    return Err(CommandError(format!("Malformed param '{param}'")));
                }
                let optional = if param.starts_with('<') && param.ends_with('>') {
                    if had_optional {
                        return Err(CommandError(
                            "Can't have non-optional param after optional param!".into(),
                        ));
                    }
                    false
                } else if param.starts_with('[') && param.ends_with(']') {
                    true
                } else {
                    return Err(CommandError(format!("Malformed param '{param}'")));
                };
                had_optional |= optional;
                let name = &param[1..param.len() - 1];
                let variadic = name.ends_with("...");
                if variadic && index != end - 1 {
                    return Err(CommandError(
                        "A variadic parameter should be the last parameter!".into(),
                    ));
                }
                params.push(CommandParam {
                    name: if variadic {
                        name[..name.len() - 3].into()
                    } else {
                        name.into()
                    },
                    optional,
                    variadic,
                });
            }
        }
        Ok(Self {
            text: text.into(),
            param_text,
            description: description.into(),
            params,
            runner,
        })
    }
}

pub struct CommandResponse<'handler, 'message, R> {
    pub response_type: ResponseType,
    pub command: Option<&'handler Command<R>>,
    pub run_command: Option<&'message str>,
    pub arguments: Vec<&'message str>,
}

pub struct CommandHandler<R> {
    pub prefix: String,
    commands: HashMap<String, Command<R>>,
    ordered: Vec<String>,
}

struct Parsed<'message> {
    response_type: ResponseType,
    command_name: Option<&'message str>,
    run_command: Option<&'message str>,
    arguments: Vec<&'message str>,
}

impl<R> CommandHandler<R> {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
            commands: HashMap::new(),
            ordered: Vec::new(),
        }
    }
    pub fn set_prefix(&mut self, prefix: impl Into<String>) {
        self.prefix = prefix.into();
    }
    pub fn get_prefix(&self) -> &str {
        &self.prefix
    }
    pub fn get_command_list(&self) -> Vec<&Command<R>> {
        self.ordered
            .iter()
            .map(|name| &self.commands[name])
            .collect()
    }
    pub fn remove_command(&mut self, text: &str) {
        if self.commands.remove(text).is_some() {
            self.ordered.retain(|name| name != text);
        }
    }
    pub fn register(
        &mut self,
        text: impl Into<String>,
        params: impl Into<String>,
        description: impl Into<String>,
        runner: R,
    ) -> Result<&mut Command<R>, CommandError> {
        let text = text.into();
        // Source removes from the ordered list before parsing parameters. An
        // invalid replacement leaves the old map entry callable, but unlisted.
        self.ordered.retain(|name| name != &text);
        let command = Command::new(text.clone(), params, description, runner)?;
        self.commands.insert(text.clone(), command);
        self.ordered.push(text.clone());
        Ok(self.commands.get_mut(&text).unwrap())
    }

    pub fn parse<'handler, 'message>(
        &'handler self,
        message: &'message str,
    ) -> CommandResponse<'handler, 'message, R> {
        self.parse_nullable(Some(message))
    }
    pub fn parse_nullable<'handler, 'message>(
        &'handler self,
        message: Option<&'message str>,
    ) -> CommandResponse<'handler, 'message, R> {
        let parsed = self.parse_command(message);
        self.response(parsed)
    }

    /// Executes exactly once for Valid, with no runner invocation on errors.
    /// R may be a closure/function pointer or an application command enum.
    pub fn handle_message<'handler, 'message, P, E>(
        &'handler mut self,
        message: Option<&'message str>,
        parameter: P,
        invoke: impl FnOnce(&mut R, &[&'message str], P) -> Result<(), E>,
    ) -> Result<CommandResponse<'handler, 'message, R>, E> {
        let parsed = self.parse_command(message);
        if parsed.response_type == ResponseType::Valid {
            invoke(
                &mut self
                    .commands
                    .get_mut(parsed.command_name.unwrap())
                    .unwrap()
                    .runner,
                &parsed.arguments,
                parameter,
            )?;
        }
        Ok(self.response(parsed))
    }

    fn response<'handler, 'message>(
        &'handler self,
        parsed: Parsed<'message>,
    ) -> CommandResponse<'handler, 'message, R> {
        CommandResponse {
            response_type: parsed.response_type,
            command: parsed.command_name.map(|name| &self.commands[name]),
            run_command: parsed.run_command,
            arguments: parsed.arguments,
        }
    }

    fn parse_command<'message>(&self, message: Option<&'message str>) -> Parsed<'message> {
        let Some(message) = message.and_then(|message| message.strip_prefix(self.prefix.as_str()))
        else {
            return Parsed {
                response_type: ResponseType::NoCommand,
                command_name: None,
                run_command: None,
                arguments: Vec::new(),
            };
        };
        let (name, mut rest) = message.split_once(' ').unwrap_or((message, ""));
        let command = self.commands.get(name);
        let mut parsed = Parsed {
            response_type: ResponseType::UnknownCommand,
            command_name: command.map(|_| name),
            run_command: Some(name),
            arguments: Vec::new(),
        };
        let Some(command) = command else {
            return parsed;
        };
        let params = &command.params;
        let mut index = 0;
        let mut satisfied = false;
        loop {
            if index >= params.len() && !rest.is_empty() {
                parsed.response_type = ResponseType::ManyArguments;
                return parsed;
            }
            if rest.is_empty() {
                break;
            }
            if params[index].optional || index >= params.len() - 1 || params[index + 1].optional {
                satisfied = true;
            }
            if params[index].variadic {
                parsed.arguments.push(rest);
                break;
            }
            match rest.split_once(' ') {
                Some((argument, remaining)) => {
                    parsed.arguments.push(argument);
                    rest = remaining;
                }
                None => {
                    if !satisfied {
                        parsed.response_type = ResponseType::FewArguments;
                        return parsed;
                    }
                    parsed.arguments.push(rest);
                    break;
                }
            }
            index += 1;
        }
        parsed.response_type = if !satisfied && !params.is_empty() && !params[0].optional {
            ResponseType::FewArguments
        } else {
            ResponseType::Valid
        };
        parsed
    }
}
