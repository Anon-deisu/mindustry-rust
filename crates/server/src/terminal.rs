// Source: server/src/mindustry/server/ServerControl.java (setup, serverInput, logger)
use crate::server_control::{ServerControl, ServerTask};
use rustyline::{
    CompletionType, Config, Context, Editor, ExternalPrinter, Helper,
    completion::{Completer, Pair},
    error::ReadlineError,
    highlight::Highlighter,
    hint::Hinter,
    validate::Validator,
};
use std::{
    io::{self, BufRead, IsTerminal},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

struct Commands(Vec<String>);

impl Helper for Commands {}
impl Validator for Commands {}
impl Highlighter for Commands {}
impl Hinter for Commands {
    type Hint = String;
}
impl Completer for Commands {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Pair>)> {
        let start = line[..pos].rfind([' ', '\t']).map_or(0, |index| index + 1);
        let prefix = &line[start..pos];
        let mut candidates = self.0.iter()
            .filter(|name| name.starts_with(prefix))
            .map(|name| Pair {
                display: name.clone(),
                replacement: name.clone(),
            })
            .collect::<Vec<_>>();
        if candidates.len() == 1 && pos == line.len() {
            candidates[0].replacement.push(' ');
        }
        Ok((start, candidates))
    }
}

pub type Printer = Box<dyn ExternalPrinter>;
pub struct Input {
    tasks: Receiver<io::Result<ServerTask>>,
    prompt: Option<Sender<Commands>>,
    ready: bool,
}

impl Input {
    pub fn post_commands(&mut self, server: &mut ServerControl) -> io::Result<()> {
        for task in self.tasks.try_iter() {
            let task = task?;
            self.ready = matches!(task, ServerTask::Command(_));
            server.post(task);
        }
        Ok(())
    }

    // The handler, not the reader, decides whether an input line exits the
    // application. Plugins may remove, replace or prefix the exit command.
    pub fn prompt(&mut self, server: &ServerControl) -> io::Result<()> {
        if let Some(sender) = &self.prompt {
            if self.ready {
                let prefix = server.handler.get_prefix();
                let mut commands = server.handler.get_command_list().into_iter()
                    .map(|command| format!("{prefix}{}", command.text))
                    .collect::<Vec<_>>();
                commands.sort();
                sender.send(Commands(commands)).map_err(io::Error::other)?;
                self.ready = false;
            }
        }
        Ok(())
    }
}

pub fn interactive() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !matches!(std::env::var("TERM").as_deref(), Ok("dumb" | "dumb-color"))
}

pub fn start() -> io::Result<(Input, Option<Printer>)> {
    let (sender, receiver) = mpsc::channel();
    let worker = thread::Builder::new().name("Server Controls".into());
    if !interactive() {
        worker.spawn(move || {
            for line in io::stdin().lock().lines() {
                if sender.send(line.map(ServerTask::Command)).is_err() {
                    break;
                }
            }
        })?;
        return Ok((Input { tasks: receiver, prompt: None, ready: false }, None));
    }

    let (prompt, prompts) = mpsc::channel::<Commands>();
    let config = Config::builder()
        .completion_type(CompletionType::List)
        .auto_add_history(true)
        .build();
    let mut editor = Editor::with_config(config).map_err(io::Error::other)?;
    let printer = editor.create_external_printer().map_err(io::Error::other)?;
    worker.spawn(move || {
        for commands in prompts {
            editor.set_helper(Some(commands));
            loop {
                match editor.readline("> ") {
                    Ok(text) if text.is_empty() => continue,
                    Ok(text) => {
                        if sender.send(Ok(ServerTask::Command(text))).is_err() {
                            return;
                        }
                        break;
                    }
                    Err(ReadlineError::Eof | ReadlineError::Interrupted) => {
                        let _ = sender.send(Ok(ServerTask::Exit));
                        return;
                    }
                    Err(error) => {
                        let _ = sender.send(Err(io::Error::other(error)));
                        return;
                    }
                }
            }
        }
    })?;
    Ok((Input { tasks: receiver, prompt: Some(prompt), ready: true }, Some(Box::new(printer))))
}
