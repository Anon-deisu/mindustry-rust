// Source: Arc/arc-core/src/arc/util/Log.java
// Source: Arc/arc-core/src/arc/util/ColorCodes.java
use std::{
    fmt,
    sync::{
        RwLock,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
    None,
}

impl Level {
    pub const ALL: [Self; 5] = [Self::Debug, Self::Info, Self::Warn, Self::Error, Self::None];
}

pub type LogHandler = fn(Level, &str);
static LOGGER: RwLock<LogHandler> = RwLock::new(default_logger);
static LEVEL: AtomicU8 = AtomicU8::new(Level::Info as u8);
static USE_COLORS: AtomicBool = AtomicBool::new(true);

pub fn set_logger(handler: LogHandler) {
    *LOGGER.write().unwrap() = handler;
}

pub fn set_level(level: Level) {
    LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn level() -> Level {
    Level::ALL[LEVEL.load(Ordering::Relaxed) as usize]
}

pub fn set_use_colors(enabled: bool) {
    USE_COLORS.store(enabled, Ordering::Relaxed);
}

pub fn use_colors() -> bool {
    USE_COLORS.load(Ordering::Relaxed)
}

pub fn log(level: Level, message: fmt::Arguments<'_>) {
    if LEVEL.load(Ordering::Relaxed) > level as u8 {
        return;
    }
    write_formatted(level, &format(&message.to_string()));
}

pub(crate) fn write_formatted(level: Level, text: &str) {
    let handler = *LOGGER.read().unwrap();
    handler(level, text);
}

pub fn default_logger(level: Level, message: &str) {
    let prefix = match level {
        Level::Debug => "&lc&fb",
        Level::Info => "&fb",
        Level::Warn => "&ly&fb",
        Level::Error => "&lr&fb",
        Level::None => "",
    };
    println!("{}", format(&format!("{prefix}{message}&fr")));
}

const CODES: &[(&str, &str)] = &[
    ("&bd", "\x1b[49m"),
    ("&br", "\x1b[41m"),
    ("&bg", "\x1b[42m"),
    ("&by", "\x1b[43m"),
    ("&bb", "\x1b[44m"),
    ("&ff", "\x1b[H\x1b[2J"),
    ("&fr", "\x1b[0m"),
    ("&fb", "\x1b[1m"),
    ("&fi", "\x1b[3m"),
    ("&fu", "\x1b[4m"),
    ("&k", "\x1b[30m"),
    ("&lk", "\x1b[90m"),
    ("&lw", "\x1b[97m"),
    ("&r", "\x1b[31m"),
    ("&g", "\x1b[32m"),
    ("&y", "\x1b[33m"),
    ("&b", "\x1b[34m"),
    ("&p", "\x1b[35m"),
    ("&c", "\x1b[36m"),
    ("&lr", "\x1b[91m"),
    ("&lg", "\x1b[92m"),
    ("&ly", "\x1b[93m"),
    ("&lm", "\x1b[95m"),
    ("&lb", "\x1b[94m"),
    ("&lc", "\x1b[96m"),
    ("&w", "\x1b[37m"),
];

pub fn format(text: &str) -> String {
    if use_colors() {
        add_colors(text)
    } else {
        remove_colors(text)
    }
}

pub fn add_colors(text: &str) -> String {
    if cfg!(target_os = "android") || (cfg!(windows) && std::env::var_os("WT_SESSION").is_none()) {
        return remove_colors(text);
    }
    let mut formatted = text.to_owned();
    for &(code, ansi) in CODES {
        if formatted.contains(code) {
            formatted = formatted.replace(code, ansi);
        }
    }
    formatted
}

pub fn remove_colors(text: &str) -> String {
    let mut plain = text.to_owned();
    for &(code, _) in CODES {
        if plain.contains(code) {
            plain = plain.replace(code, "");
        }
    }
    plain
}

pub fn strip_ansi(text: &str) -> String {
    let mut plain = text.to_owned();
    for &(_, ansi) in CODES {
        if plain.contains(ansi) {
            plain = plain.replace(ansi, "");
        }
    }
    plain
}

#[macro_export]
macro_rules! arc_log_debug {
    ($($arg:tt)*) => {
        $crate::arc::util::log::log(
            $crate::arc::util::log::Level::Debug, format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! arc_log_info {
    ($($arg:tt)*) => {
        $crate::arc::util::log::log(
            $crate::arc::util::log::Level::Info, format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! arc_log_warn {
    ($($arg:tt)*) => {
        $crate::arc::util::log::log(
            $crate::arc::util::log::Level::Warn, format_args!($($arg)*),
        )
    };
}

#[macro_export]
macro_rules! arc_log_error {
    ($($arg:tt)*) => {
        $crate::arc::util::log::log(
            $crate::arc::util::log::Level::Error, format_args!($($arg)*),
        )
    };
}

pub use crate::{
    arc_log_debug as debug, arc_log_error as error, arc_log_info as info, arc_log_warn as warn,
};
