// Source: server/src/mindustry/server/ServerControl.java (setup, serverInput, logger)
use crate::server_control::ServerTask;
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
    sync::mpsc::{self, Receiver},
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
pub type Input = Receiver<io::Result<ServerTask>>;

pub fn interactive() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && !matches!(std::env::var("TERM").as_deref(), Ok("dumb" | "dumb-color"))
}

pub fn start(mut commands: Vec<String>) -> io::Result<(Input, Option<Printer>)> {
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
        return Ok((receiver, None));
    }

    commands.sort();
    let config = Config::builder()
        .completion_type(CompletionType::List)
        .auto_add_history(true)
        .build();
    let mut editor = Editor::with_config(config).map_err(io::Error::other)?;
    editor.set_helper(Some(Commands(commands)));
    let printer = editor.create_external_printer().map_err(io::Error::other)?;
    worker.spawn(move || loop {
        match editor.readline("> ") {
            Ok(text) if text.is_empty() => continue,
            Ok(text) => {
                // readline restored the terminal on return. Do not enter raw
                // mode again while the posted exit is waiting for its frame.
                let exit = matches!(text.as_str(), "exit" | "exit ");
                if sender.send(Ok(ServerTask::Command(text))).is_err() || exit {
                    break;
                }
            }
            Err(ReadlineError::Eof | ReadlineError::Interrupted) => {
                let _ = sender.send(Ok(ServerTask::Exit));
                break;
            }
            Err(error) => {
                let _ = sender.send(Err(io::Error::other(error)));
                break;
            }
        }
    })?;
    Ok((receiver, Some(Box::new(printer))))
}
