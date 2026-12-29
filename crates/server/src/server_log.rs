// Source: server/src/mindustry/server/ServerLauncher.java (logger)
// Source: server/src/mindustry/server/ServerControl.java (logger, logToFile)
// Source: core/src/mindustry/mod/Scripts.java (log)
use crate::{socket_input::SocketInput, terminal};
use mindustry::{
    arc::{settings::Settings, util::log::{self, Level}},
    modding::scripts::ScriptLog,
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::Mutex,
};

struct Record {
    level: Level,
    date: String,
    text: String,
}

impl Record {
    fn new(level: Level, text: &str) -> Self {
        Self {
            level,
            date: chrono::Local::now().format("%m-%d-%Y %H:%M:%S").to_string(),
            text: text.into(),
        }
    }
    fn line(&self) -> String {
        let tag = match self.level {
            Level::Debug => "&lc&fb[D]&fr",
            Level::Info => "&lb&fb[I]&fr",
            Level::Warn => "&ly&fb[W]&fr",
            Level::Error => "&lr&fb[E]",
            Level::None => "",
        };
        log::format(&format!("&fb&lk[{}] &fr{tag} {}&fr", self.date, self.text))
    }
}

// Arc's global logger can be invoked while the world and its services are
// mutably borrowed. Deliver those records in order on the application thread.
static PENDING: Mutex<Vec<Record>> = Mutex::new(Vec::new());

pub fn launcher() {
    log::set_use_colors(terminal::interactive());
    log::set_logger(|level, text| println!("{}", Record::new(level, text).line()));
}

pub fn set_debug(enabled: bool) {
    log::set_level(if enabled { Level::Debug } else { Level::Info });
}

pub fn script(entry: ScriptLog) {
    let level = match entry.level.as_str() {
        "debug" => Level::Debug,
        "warn" => Level::Warn,
        "err" => Level::Error,
        "none" => Level::None,
        _ => Level::Info,
    };
    log::log(level, format_args!("[{}]: {}", entry.source, entry.message));
}

pub fn message(text: &str) {
    if let Some(error) = text.strip_prefix("[E] ") {
        log::error!("{error}");
    } else if let Some(warning) = text.strip_prefix("[W] ") {
        log::warn!("{warning}");
    } else {
        log::info!("{text}");
    }
}

pub struct ServerLog {
    pub printer: Option<terminal::Printer>,
    current_file: Option<PathBuf>,
}

impl ServerLog {
    pub fn new(debug: bool) -> Self {
        set_debug(debug);
        log::set_logger(|level, text| {
            PENDING.lock().unwrap().push(Record::new(level, text));
        });
        Self { printer: None, current_file: None }
    }

    pub fn flush(&mut self, settings: &Settings, socket: &mut Option<SocketInput>) -> io::Result<()> {
        let records = std::mem::take(&mut *PENDING.lock().unwrap());
        for record in records {
            self.local(settings, &record)?;
            if let Some(socket) = socket {
                // JLine's timestamp and severity tag are not part of the socket protocol.
                if let Err(error) = socket.log(&log::strip_ansi(&record.text)) {
                    self.local(settings, &Record::new(
                        Level::Error,
                        &format!("Error occurred logging to socket: {error}"),
                    ))?;
                }
            }
        }
        Ok(())
    }

    fn local(&mut self, settings: &Settings, record: &Record) -> io::Result<()> {
        let line = record.line();
        if let Some(printer) = &mut self.printer {
            printer.print(format!("{line}\n")).map_err(io::Error::other)?;
        } else {
            println!("{line}");
        }
        if settings.get_bool("logging") {
            let max = settings.get_int("maxLogLength") as u64;
            if let Some(path) = &self.current_file {
                if path.exists() && fs::metadata(path)?.len() > max {
                    writeln!(
                        OpenOptions::new().append(true).open(path)?,
                        "[End of log file. Date: {}]",
                        record.date
                    )?;
                    self.current_file = None;
                }
            }
            if self.current_file.is_none() {
                let directory = settings.get_data_directory().join("logs");
                let mut index = 0;
                loop {
                    let path = directory.join(format!("log-{index}.txt"));
                    if !path.exists() || fs::metadata(&path)?.len() < max {
                        self.current_file = Some(path);
                        break;
                    }
                    index += 1;
                }
            }
            writeln!(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.current_file.as_ref().unwrap())?,
                "{}",
                log::strip_ansi(&line)
            )?;
        }
        Ok(())
    }
}
