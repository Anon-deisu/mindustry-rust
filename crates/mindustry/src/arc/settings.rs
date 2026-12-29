// Source: Arc/arc-core/src/arc/Settings.java (7445105cd2683daf5b9ac7033ebb07265d3e814d)
//! Arc preference values and the original Java settings.bin representation.
//! Object preferences use Arc UBJSON bytes; Java reflection/type registration has no Rust equivalent here yet.

use crate::io::data::{Reads, Writes};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, BufReader, BufWriter, Cursor, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    String(String),
    Binary(Vec<u8>),
}

pub struct Settings {
    pub app_name: String,
    data_directory: Option<PathBuf>,
    defaults: BTreeMap<String, SettingValue>,
    values: BTreeMap<String, SettingValue>,
    modified: bool,
    loaded: bool,
    should_autosave: bool,
    write_compressed: bool,
    last_backup_time: i64,
    error_handler: Option<Box<dyn FnMut(&io::Error)>>,
    has_errored: bool,
    io_lock: Arc<Mutex<()>>,
    backup_sender: Option<mpsc::Sender<BackupTask>>,
}

struct BackupTask {
    file: PathBuf,
    folder: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self::new()
    }
}

impl Settings {
    pub const MAX_BACKUPS: usize = 10;
    pub const MIN_BACKUP_INTERVAL_MS: i64 = 120_000;

    pub fn new() -> Self {
        Self {
            app_name: "app".into(),
            data_directory: None,
            defaults: BTreeMap::new(),
            values: BTreeMap::new(),
            modified: false,
            loaded: false,
            should_autosave: true,
            write_compressed: false,
            last_backup_time: 0,
            error_handler: None,
            has_errored: false,
            io_lock: Arc::new(Mutex::new(())),
            backup_sender: None,
        }
    }
    pub fn set_app_name(&mut self, name: impl Into<String>) {
        self.app_name = name.into();
    }
    pub fn set_data_directory(&mut self, path: impl Into<PathBuf>) {
        self.data_directory = Some(path.into());
    }
    pub fn set_compressed(&mut self, compressed: bool) {
        self.write_compressed = compressed;
    }
    pub fn set_autosave(&mut self, autosave: bool) {
        self.should_autosave = autosave;
    }
    pub fn set_error_handler(&mut self, handler: impl FnMut(&io::Error) + 'static) {
        self.error_handler = Some(Box::new(handler));
    }
    fn handle_error(&mut self, error: io::Error) -> io::Result<()> {
        if let Some(handler) = &mut self.error_handler {
            if !self.has_errored {
                handler(&error);
            }
            self.has_errored = true;
            Ok(())
        } else {
            Err(error)
        }
    }
    pub fn modified(&self) -> bool {
        self.modified
    }
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }
    pub fn get_data_directory(&self) -> PathBuf {
        if let Some(path) = &self.data_directory {
            return path.clone();
        }
        #[cfg(target_os = "windows")]
        {
            PathBuf::from(std::env::var_os("APPDATA").expect("Windows AppData directory"))
                .join(&self.app_name)
        }
        #[cfg(target_os = "macos")]
        {
            PathBuf::from(std::env::var_os("HOME").expect("macOS home directory"))
                .join("Library/Application Support")
                .join(&self.app_name)
        }
        #[cfg(target_os = "linux")]
        {
            match std::env::var_os("XDG_DATA_HOME") {
                Some(path) => PathBuf::from(path).join(&self.app_name),
                None => PathBuf::from(std::env::var_os("HOME").expect("home directory"))
                    .join(".local/share")
                    .join(&self.app_name),
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            panic!("Mobile files backend must set its local storage directory")
        }
        #[cfg(not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "linux",
            target_os = "android",
            target_os = "ios"
        )))]
        {
            PathBuf::new()
        }
    }
    pub fn get_settings_file(&self) -> PathBuf {
        self.get_data_directory().join("settings.bin")
    }
    pub fn get_backup_settings_file(&self) -> PathBuf {
        self.get_data_directory().join("settings_backup.bin")
    }
    pub fn get_backup_folder(&self) -> PathBuf {
        self.get_data_directory().join("settings_backups")
    }
    pub fn defaults(&mut self, name: impl Into<String>, value: SettingValue) {
        self.defaults.insert(name.into(), value);
    }
    pub fn get_default(&self, name: &str) -> Option<&SettingValue> {
        self.defaults.get(name)
    }
    pub fn get(&self, name: &str) -> Option<&SettingValue> {
        self.values.get(name).or_else(|| self.defaults.get(name))
    }
    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.values.keys()
    }
    pub fn key_size(&self) -> usize {
        self.values.len()
    }
    pub fn put(&mut self, name: impl Into<String>, value: SettingValue) {
        self.values.insert(name.into(), value);
        self.modified = true;
    }
    pub fn put_all(&mut self, entries: impl IntoIterator<Item = (String, SettingValue)>) {
        for (key, value) in entries {
            self.put(key, value);
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.values.remove(name);
        self.modified = true;
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
    pub fn get_bool_or(&self, name: &str, default: bool) -> bool {
        match self.values.get(name) {
            Some(SettingValue::Bool(value)) => *value,
            _ => default,
        }
    }
    pub fn get_bool(&self, name: &str) -> bool {
        self.get_bool_or(
            name,
            match self.defaults.get(name) {
                Some(SettingValue::Bool(value)) => *value,
                None => false,
                _ => panic!("Default setting {name} is not a boolean"),
            },
        )
    }
    pub fn get_int(&self, name: &str) -> i32 {
        let default = match self.defaults.get(name) {
            Some(SettingValue::Int(value)) => *value,
            None => 0,
            _ => panic!("Default setting {name} is not an integer"),
        };
        self.get_int_or(name, default)
    }
    pub fn get_int_or(&self, name: &str, default: i32) -> i32 {
        match self.values.get(name) {
            Some(SettingValue::Int(value)) => *value,
            None => default,
            _ => panic!("Setting {name} is not an integer"),
        }
    }
    pub fn get_long(&self, name: &str) -> i64 {
        match self.values.get(name) {
            Some(SettingValue::Long(value)) => *value,
            None => 0,
            _ => panic!("Setting {name} is not a long"),
        }
    }
    pub fn get_long_or(&self, name: &str, default: i64) -> i64 {
        match self.values.get(name) {
            Some(SettingValue::Long(value)) => *value,
            None => default,
            _ => panic!("Setting {name} is not a long"),
        }
    }
    pub fn get_float(&self, name: &str) -> f32 {
        let default = match self.defaults.get(name) {
            Some(SettingValue::Float(value)) => *value,
            None => 0.0,
            _ => panic!("Default setting {name} is not a float"),
        };
        self.get_float_or(name, default)
    }
    pub fn get_float_or(&self, name: &str, default: f32) -> f32 {
        match self.values.get(name) {
            Some(SettingValue::Float(value)) => *value,
            None => default,
            _ => panic!("Setting {name} is not a float"),
        }
    }
    pub fn get_string_or<'a>(&'a self, name: &str, default: &'a str) -> &'a str {
        match self.values.get(name) {
            Some(SettingValue::String(value)) => value,
            None => default,
            _ => panic!("Setting {name} is not a string"),
        }
    }
    pub fn get_bytes_or<'a>(&'a self, name: &str, default: &'a [u8]) -> &'a [u8] {
        match self.values.get(name) {
            Some(SettingValue::Binary(value)) => value,
            None => default,
            _ => panic!("Setting {name} is not binary"),
        }
    }
    pub fn get_string(&self, name: &str) -> Option<&str> {
        let default = match self.defaults.get(name) {
            Some(SettingValue::String(value)) => Some(value.as_str()),
            None => None,
            _ => panic!("Default setting {name} is not a string"),
        };
        match self.values.get(name) {
            Some(SettingValue::String(value)) => Some(value),
            None => default,
            _ => panic!("Setting {name} is not a string"),
        }
    }
    pub fn get_bytes(&self, name: &str) -> Option<&[u8]> {
        let default = match self.defaults.get(name) {
            Some(SettingValue::Binary(value)) => Some(value.as_slice()),
            None => None,
            _ => panic!("Default setting {name} is not binary"),
        };
        match self.values.get(name) {
            Some(SettingValue::Binary(value)) => Some(value),
            None => default,
            _ => panic!("Setting {name} is not binary"),
        }
    }
    pub fn toggle(&mut self, name: &str) {
        self.put(name, SettingValue::Bool(!self.get_bool(name)));
    }
    pub fn get_bool_once(&mut self, name: &str) -> bool {
        let value = self.get_bool_or(name, false);
        self.put(name, SettingValue::Bool(true));
        !value
    }
    pub fn run_once(&mut self, name: &str, run: impl FnOnce()) {
        if !self.get_bool_or(name, false) {
            run();
            self.put(name, SettingValue::Bool(true));
        }
    }

    pub fn load(&mut self) -> io::Result<()> {
        if let Err(error) = self.load_values() {
            crate::arc::util::log::error!("Error loading settings: {error}");
            self.handle_error(error)?;
        }
        self.loaded = true;
        Ok(())
    }
    pub fn load_values(&mut self) -> io::Result<()> {
        let lock = self.io_lock.clone();
        let _guard = lock.lock().unwrap();
        let file = self.get_settings_file();
        let backup = self.get_backup_settings_file();
        if !file.exists() && !backup.exists() {
            return Ok(());
        }
        match self
            .load_values_file(&file)
            .and_then(|_| fs::copy(&file, &backup).map(|_| ()))
        {
            Ok(()) => Ok(()),
            Err(error) => {
                crate::arc::util::log::error!("Failed to load base settings file, attempting to load backup: {error}");
                let folder = self.get_backup_folder();
                let mut attempts = list_settings_files(&folder);
                attempts.push(backup);
                attempts.sort_by_key(|path| {
                    std::cmp::Reverse(
                        path.metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(UNIX_EPOCH),
                    )
                });
                for attempt in attempts {
                    match self
                        .load_values_file(&attempt)
                        .and_then(|_| fs::copy(&attempt, &file).map(|_| ()))
                    {
                        Ok(()) => {
                            crate::arc::util::log::info!("Loaded backup settings file successfully!");
                            return Ok(());
                        }
                        Err(error) => crate::arc::util::log::error!(
                            "Failed to load backup settings file {}: {error}",
                            attempt.display()
                        ),
                    }
                }
                // Settings.java logs exhausted backups and keeps the values loaded so far.
                Ok(())
            }
        }
    }
    pub fn load_values_file(&mut self, path: &Path) -> io::Result<()> {
        let mut header = [0; 2];
        fs::File::open(path)?.read_exact(&mut header)?;
        let input = BufReader::new(fs::File::open(path)?);
        if compressed_settings_header(&header) {
            self.read_values_stream(ZlibDecoder::new(input))
        } else {
            self.read_values_stream(input)
        }
    }
    pub fn read_values(&mut self, bytes: &[u8]) -> io::Result<()> {
        if compressed_settings_header(bytes) {
            self.read_values_stream(ZlibDecoder::new(bytes))
        } else {
            self.read_values_stream(bytes)
        }
    }
    fn read_values_stream(&mut self, input: impl Read) -> io::Result<()> {
        let mut input = Reads::new(input);
        let amount = input.read_i32()?;
        if amount <= 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "0 values are not allowed.",
            ));
        }
        for _ in 0..amount {
            let name = input.read_utf()?;
            let value = match input.read_u8()? {
                0 => SettingValue::Bool(input.read_bool()?),
                1 => SettingValue::Int(input.read_i32()?),
                2 => SettingValue::Long(input.read_i64()?),
                3 => SettingValue::Float(input.read_f32()?),
                4 => SettingValue::String(input.read_utf()?),
                5 => {
                    let length = usize::try_from(input.read_i32()?)
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    SettingValue::Binary(input.read_bytes(length)?)
                }
                kind => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Unknown key type: {kind}"),
                    ));
                }
            };
            self.values.insert(name, value);
        }
        let mut trailing = [0];
        if input.read(&mut trailing)? != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Trailing settings data; expected EOF, but got: {}",
                    trailing[0]
                ),
            ));
        }
        Ok(())
    }
    pub fn write_values(&self) -> io::Result<Vec<u8>> {
        let mut output = Vec::new();
        self.write_values_stream(&mut output)?;
        Ok(output)
    }
    fn write_values_stream(&self, output: impl Write) -> io::Result<()> {
        if self.write_compressed {
            let mut output = Writes::new(ZlibEncoder::new(output, Compression::default()));
            self.write_values_data(&mut output)?;
            output.into_inner().finish()?.flush()
        } else {
            let mut output = Writes::new(output);
            self.write_values_data(&mut output)?;
            output.flush()
        }
    }
    fn write_values_data(&self, output: &mut Writes<impl Write>) -> io::Result<()> {
        output.write_i32(self.values.len() as i32)?;
        for (name, value) in &self.values {
            output.write_utf(name)?;
            match value {
                SettingValue::Bool(value) => {
                    output.write_u8(0)?;
                    output.write_bool(*value)?;
                }
                SettingValue::Int(value) => {
                    output.write_u8(1)?;
                    output.write_i32(*value)?;
                }
                SettingValue::Long(value) => {
                    output.write_u8(2)?;
                    output.write_i64(*value)?;
                }
                SettingValue::Float(value) => {
                    output.write_u8(3)?;
                    output.write_f32(*value)?;
                }
                SettingValue::String(value) => {
                    output.write_u8(4)?;
                    output.write_utf(value)?;
                }
                SettingValue::Binary(value) => {
                    output.write_u8(5)?;
                    output.write_i32(value.len() as i32)?;
                    output.write_all(value)?;
                }
            }
        }
        Ok(())
    }
    pub fn force_save(&mut self) -> io::Result<()> {
        if !self.loaded {
            return Ok(());
        }
        if let Err(error) = self.save_values() {
            crate::arc::util::log::error!("Error writing settings: {error}");
            self.handle_error(error)?;
        }
        self.modified = false;
        Ok(())
    }
    pub fn manual_save(&mut self) -> io::Result<()> {
        self.force_save()
    }
    pub fn autosave(&mut self) -> io::Result<()> {
        if self.modified && self.should_autosave {
            self.force_save()?;
            self.modified = false;
        }
        Ok(())
    }
    pub fn save_values(&mut self) -> io::Result<()> {
        let lock = self.io_lock.clone();
        let _guard = lock.lock().unwrap();
        let file = self.get_settings_file();
        let result = (|| {
            fs::create_dir_all(self.get_data_directory())?;
            let output = BufWriter::new(fs::File::create(&file)?);
            self.write_values_stream(output)
        })();
        if let Err(error) = result {
            delete_settings_file(&file);
            return Err(error);
        }
        if settings_millis().wrapping_sub(self.last_backup_time) > Self::MIN_BACKUP_INTERVAL_MS {
            self.last_backup_time = settings_millis();
            let folder = self.get_backup_folder();
            if self.backup_sender.is_none() {
                let (sender, receiver) = mpsc::channel::<BackupTask>();
                let lock = self.io_lock.clone();
                std::thread::Builder::new()
                    .name("Settings Backup".into())
                    .spawn(move || {
                        for task in receiver {
                            let _guard = lock.lock().unwrap();
                            if let Err(error) = create_backup(task) {
                                crate::arc::util::log::error!("Settings backup: {error}");
                            }
                        }
                    })?;
                self.backup_sender = Some(sender);
            }
            self.backup_sender
                .as_ref()
                .unwrap()
                .send(BackupTask { file, folder })
                .map_err(io::Error::other)?;
        }
        Ok(())
    }
}

fn create_backup(task: BackupTask) -> io::Result<()> {
    let mut previous = list_settings_files(&task.folder);
    previous.sort_by_key(|path| {
        std::cmp::Reverse(
            path.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH),
        )
    });
    let path = task.folder.join(format!("{}.bin", settings_millis()));
    fs::create_dir_all(&task.folder)?;
    fs::copy(&task.file, path)?;
    while previous.len() >= Settings::MAX_BACKUPS {
        delete_settings_file(&previous.pop().unwrap());
    }
    Ok(())
}

fn compressed_settings_header(bytes: &[u8]) -> bool {
    matches!(bytes.get(..2), Some([0x78, 0x01 | 0x5e | 0x9c | 0xda]))
}

fn settings_millis() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(elapsed) => elapsed.as_millis() as i64,
        Err(error) => (error.duration().as_millis() as i64).wrapping_neg(),
    }
}

// Source: Arc/arc-core/src/arc/files/Fi.java (list/delete)
// Fi.list returns an empty array when File.list fails; Fi.delete returns a boolean
// which Settings intentionally ignores for corrupt files and expired backups.
fn list_settings_files(path: &Path) -> Vec<PathBuf> {
    fs::read_dir(path)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect()
        })
        .unwrap_or_default()
}

fn delete_settings_file(path: &Path) {
    let _ = if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
        fs::remove_dir(path)
    } else {
        fs::remove_file(path)
    };
}

// Source: Arc/arc-core/src/arc/util/serialization/UBJsonReader.java
// Source: Arc/arc-core/src/arc/util/serialization/UBJsonWriter.java
/// Arc's DOM representation preserves duplicate object names, i64 values, and non-finite doubles.
#[derive(Clone, Debug, PartialEq)]
pub enum UbjsonValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Vec<UbjsonValue>),
    Object(Vec<(String, UbjsonValue)>),
}

impl UbjsonValue {
    pub fn from_json(value: serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(value) => Self::Bool(value),
            serde_json::Value::Number(value) => match value.as_i64() {
                Some(value) => Self::Integer(value),
                None => Self::Float(value.as_f64().unwrap()),
            },
            serde_json::Value::String(value) => Self::String(value),
            serde_json::Value::Array(values) => {
                Self::Array(values.into_iter().map(Self::from_json).collect())
            }
            serde_json::Value::Object(values) => Self::Object(
                values
                    .into_iter()
                    .map(|(name, value)| (name, Self::from_json(value)))
                    .collect(),
            ),
        }
    }
    pub fn into_json(self) -> io::Result<serde_json::Value> {
        Ok(match self {
            Self::Null => serde_json::Value::Null,
            Self::Bool(value) => value.into(),
            Self::Integer(value) => value.into(),
            Self::Float(value) => {
                serde_json::Value::Number(serde_json::Number::from_f64(value).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Non-finite UBJSON number cannot be deserialized through serde_json",
                    )
                })?)
            }
            Self::String(value) => value.into(),
            Self::Array(values) => serde_json::Value::Array(
                values
                    .into_iter()
                    .map(Self::into_json)
                    .collect::<io::Result<_>>()?,
            ),
            Self::Object(values) => serde_json::Value::Object(
                values
                    .into_iter()
                    .map(|(name, value)| Ok((name, value.into_json()?)))
                    .collect::<io::Result<_>>()?,
            ),
        })
    }
}

/// The shared Arc UBJSON codec, also used by JsonIO's binary save regions.
pub fn encode_ubjson_value(value: &UbjsonValue) -> io::Result<Vec<u8>> {
    let mut output = Writes::new(Vec::new());
    write_ubjson(value, &mut output)?;
    Ok(output.into_inner())
}

pub fn decode_ubjson_value(bytes: &[u8]) -> io::Result<UbjsonValue> {
    decode_ubjson_value_prefix(bytes).map(|(value, _)| value)
}

/// Reads one value without closing or consuming the bytes following it.
pub fn decode_ubjson_value_prefix(bytes: &[u8]) -> io::Result<(UbjsonValue, usize)> {
    let mut input = Reads::new(Cursor::new(bytes));
    let value = read_ubjson_value(&mut input)?;
    Ok((value, input.position() as usize))
}

/// Reads one UBJSON value from a shared stream, as UBJsonReader.parseWihoutClosing.
/// Keep using the same Reads for following network sections: the original
/// available-before-closing-marker check may leave one lookahead byte buffered.
pub fn read_ubjson_value<R: Read>(input: &mut Reads<R>) -> io::Result<UbjsonValue> {
    let kind = input.read_u8()?;
    read_ubjson(input, kind)
}

/// Unlike a JSON Value intermediate, this retains f32/f64 and integer widths.
pub fn encode_ubjson<T: ?Sized + serde::Serialize>(value: &T) -> io::Result<Vec<u8>> {
    value.serialize(UbjsonSerializer).map_err(io::Error::other)
}

impl Settings {
    pub fn put_json_value(&mut self, name: &str, value: &UbjsonValue) -> io::Result<()> {
        let mut output = Writes::new(Vec::new());
        write_ubjson(value, &mut output)?;
        self.put(name, SettingValue::Binary(output.into_inner()));
        Ok(())
    }
    pub fn read_json_value(&self, name: &str) -> io::Result<UbjsonValue> {
        if self
            .defaults
            .get(name)
            .is_some_and(|value| !matches!(value, SettingValue::Binary(_)))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Default setting {name} is not binary"),
            ));
        }
        let bytes = match self.get(name) {
            Some(SettingValue::Binary(bytes)) => bytes,
            Some(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Setting {name} is not binary"),
                ));
            }
            None => return Err(io::Error::new(io::ErrorKind::NotFound, name.to_owned())),
        };
        let mut input = Reads::new(Cursor::new(bytes.as_slice()));
        let kind = input.read_u8()?;
        read_ubjson(&mut input, kind)
    }
    pub fn put_json<T: serde::Serialize>(&mut self, name: &str, value: &T) -> io::Result<()> {
        let bytes = value
            .serialize(UbjsonSerializer)
            .map_err(io::Error::other)?;
        self.put(name, SettingValue::Binary(bytes));
        Ok(())
    }
    pub fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        name: &str,
        default: impl FnOnce() -> T,
    ) -> T {
        self.get_ubjson_with(name, crate::io::ubjson::deserialize, default)
    }

    /// Settings.java `getJson`: parsing and conversion to the requested domain type
    /// share its original error-log/default boundary. Context-dependent decoders
    /// belong here, not after a successful `get_json::<Value>` call.
    pub fn get_json_with<T, E: std::fmt::Display>(
        &self,
        name: &str,
        decode: impl FnOnce(serde_json::Value) -> Result<T, E>,
        default: impl FnOnce() -> T,
    ) -> T {
        self.get_ubjson_with(
            name,
            |value| {
                let value = value.into_json().map_err(|error| error.to_string())?;
                decode(value).map_err(|error| error.to_string())
            },
            default,
        )
    }

    /// Native Arc DOM decoding keeps non-finite values inside the same Settings
    /// getJson parse/domain-error boundary as its JSON-value adapter.
    pub fn get_ubjson_with<T, E: std::fmt::Display>(
        &self,
        name: &str,
        decode: impl FnOnce(UbjsonValue) -> Result<T, E>,
        default: impl FnOnce() -> T,
    ) -> T {
        if !self.has(name) {
            return default();
        }
        let value = self
            .read_json_value(name)
            .map_err(|error| error.to_string())
            .and_then(|value| decode(value).map_err(|error| error.to_string()));
        match value {
            Ok(value) => value,
            Err(error) => {
                crate::arc::util::log::error!("Error reading JSON with key '{name}': {error}");
                default()
            }
        }
    }
}

fn write_ubjson_size(output: &mut Writes<Vec<u8>>, length: usize) -> io::Result<()> {
    if length <= i8::MAX as usize {
        output.write_u8(b'i')?;
        output.write_u8(length as u8)
    } else if length <= i16::MAX as usize {
        output.write_u8(b'I')?;
        output.write_i16(length as i16)
    } else {
        output.write_u8(b'l')?;
        output.write_i32(i32::try_from(length).map_err(io::Error::other)?)
    }
}

fn write_ubjson(value: &UbjsonValue, output: &mut Writes<Vec<u8>>) -> io::Result<()> {
    match value {
        UbjsonValue::Null => output.write_u8(b'Z')?,
        UbjsonValue::Bool(value) => output.write_u8(if *value { b'T' } else { b'F' })?,
        UbjsonValue::Integer(value) => {
            output.write_u8(b'L')?;
            output.write_i64(*value)?;
        }
        UbjsonValue::Float(value) => {
            output.write_u8(b'D')?;
            output.write_f64(*value)?;
        }
        UbjsonValue::String(value) => {
            output.write_u8(b'S')?;
            write_ubjson_size(output, value.len())?;
            output.write_all(value.as_bytes())?;
        }
        UbjsonValue::Array(values) => {
            output.write_u8(b'[')?;
            for value in values {
                write_ubjson(value, output)?;
            }
            output.write_u8(b']')?;
        }
        UbjsonValue::Object(values) => {
            output.write_u8(b'{')?;
            for (name, value) in values {
                write_ubjson_size(output, name.len())?;
                output.write_all(name.as_bytes())?;
                write_ubjson(value, output)?;
            }
            output.write_u8(b'}')?;
        }
    }
    Ok(())
}

fn read_ubjson_size<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    legacy_int: bool,
) -> io::Result<usize> {
    let value = match kind {
        b'i' => input.read_u8()? as i64,
        b'I' => input.read_u16()? as i64,
        b'l' => input.read_i32()? as i64,
        b'L' => input.read_i64()?,
        first if legacy_int => {
            u32::from_be_bytes([first, input.read_u8()?, input.read_u8()?, input.read_u8()?]) as i64
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized data type, size expected",
            ));
        }
    };
    usize::try_from(value).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
fn read_ubjson_string<R: Read>(
    input: &mut Reads<R>,
    kind: u8,
    optional_s: bool,
) -> io::Result<String> {
    let length = match kind {
        b'S' => {
            let size_type = input.read_u8()?;
            read_ubjson_size(input, size_type, true)?
        }
        b's' => input.read_u8()? as usize,
        kind if optional_s => read_ubjson_size(input, kind, false)?,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized data type, string expected",
            ));
        }
    };
    // UBJsonReader.readString narrows its long size to Java's signed array length.
    let length = usize::try_from(length as i32)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    // java.lang.String(byte[], UTF_8) replaces malformed sequences.
    Ok(String::from_utf8_lossy(&input.read_bytes(length)?).into_owned())
}
fn read_ubjson<R: Read>(input: &mut Reads<R>, kind: u8) -> io::Result<UbjsonValue> {
    Ok(match kind {
        b'Z' => UbjsonValue::Null,
        b'T' => UbjsonValue::Bool(true),
        b'F' => UbjsonValue::Bool(false),
        b'B' | b'U' => UbjsonValue::Integer(input.read_u8()? as i64),
        b'i' => UbjsonValue::Integer(input.read_i8()? as i64),
        b'I' => UbjsonValue::Integer(input.read_i16()? as i64),
        b'l' => UbjsonValue::Integer(input.read_i32()? as i64),
        b'L' => UbjsonValue::Integer(input.read_i64()?),
        b'd' => UbjsonValue::Float(input.read_f32()? as f64),
        b'D' => UbjsonValue::Float(input.read_f64()?),
        b'C' => UbjsonValue::Integer(input.read_u16()? as i64),
        b's' | b'S' => UbjsonValue::String(read_ubjson_string(input, kind, false)?),
        b'a' | b'A' => {
            let value_type = input.read_u8()?;
            let count = if kind == b'A' {
                input.read_i32()?
            } else {
                input.read_u8()? as i32
            };
            let mut values = Vec::new();
            for _ in 0..count {
                values.push(read_ubjson(input, value_type)?);
            }
            UbjsonValue::Array(values)
        }
        b'[' | b'{' => {
            let object = kind == b'{';
            let closing = if object { b'}' } else { b']' };
            let mut next = input.read_u8()?;
            let value_type = if next == b'$' {
                let value = input.read_u8()?;
                next = input.read_u8()?;
                Some(value)
            } else {
                None
            };
            let count = if next == b'#' {
                let size_type = input.read_u8()?;
                Some(read_ubjson_size(input, size_type, false)?)
            } else {
                None
            };
            let mut array = Vec::new();
            let mut pairs = Vec::new();
            if count == Some(0) {
                return Ok(if object {
                    UbjsonValue::Object(pairs)
                } else {
                    UbjsonValue::Array(array)
                });
            }
            if count.is_some() {
                next = if object || value_type.is_none() {
                    input.read_u8()?
                } else {
                    value_type.unwrap()
                };
            }
            let mut seen = 0;
            while input.has_remaining()? && next != closing {
                if object {
                    let name = read_ubjson_string(input, next, true)?;
                    let kind = match value_type {
                        Some(kind) => kind,
                        None => input.read_u8()?,
                    };
                    pairs.push((name, read_ubjson(input, kind)?));
                } else {
                    array.push(read_ubjson(input, next)?);
                }
                seen += 1;
                if count.is_some_and(|count| seen >= count) {
                    break;
                }
                next = if object || value_type.is_none() {
                    input.read_u8()?
                } else {
                    value_type.unwrap()
                };
            }
            if object {
                UbjsonValue::Object(pairs)
            } else {
                UbjsonValue::Array(array)
            }
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unrecognized data type",
            ));
        }
    })
}

#[derive(Debug)]
struct UbjsonError(String);
impl std::fmt::Display for UbjsonError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for UbjsonError {}
impl serde::ser::Error for UbjsonError {
    fn custom<T: std::fmt::Display>(message: T) -> Self {
        Self(message.to_string())
    }
}
impl From<io::Error> for UbjsonError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

type UbjsonResult = Result<Vec<u8>, UbjsonError>;
struct UbjsonSerializer;
struct UbjsonCompound {
    bytes: Vec<u8>,
    closing: u8,
    variant: bool,
}
impl UbjsonCompound {
    fn new(opening: u8, closing: u8) -> Self {
        Self {
            bytes: vec![opening],
            closing,
            variant: false,
        }
    }
    fn name(&mut self, name: &str) -> Result<(), UbjsonError> {
        let mut output = Writes::new(Vec::new());
        write_ubjson_size(&mut output, name.len())?;
        output.write_all(name.as_bytes())?;
        self.bytes.extend(output.into_inner());
        Ok(())
    }
    fn value<T: ?Sized + serde::Serialize>(&mut self, value: &T) -> Result<(), UbjsonError> {
        self.bytes.extend(value.serialize(UbjsonSerializer)?);
        Ok(())
    }
    fn finish(mut self) -> UbjsonResult {
        self.bytes.push(self.closing);
        if self.variant {
            self.bytes.push(b'}');
        }
        Ok(self.bytes)
    }
    fn variant(name: &str, opening: u8, closing: u8) -> Result<Self, UbjsonError> {
        let mut value = Self::new(b'{', closing);
        value.name(name)?;
        value.bytes.push(opening);
        value.variant = true;
        Ok(value)
    }
}

impl serde::Serializer for UbjsonSerializer {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    type SerializeSeq = UbjsonCompound;
    type SerializeTuple = UbjsonCompound;
    type SerializeTupleStruct = UbjsonCompound;
    type SerializeTupleVariant = UbjsonCompound;
    type SerializeMap = UbjsonCompound;
    type SerializeStruct = UbjsonCompound;
    type SerializeStructVariant = UbjsonCompound;
    fn serialize_bool(self, value: bool) -> UbjsonResult {
        Ok(vec![if value { b'T' } else { b'F' }])
    }
    fn serialize_i8(self, value: i8) -> UbjsonResult {
        Ok(vec![b'i', value as u8])
    }
    fn serialize_i16(self, value: i16) -> UbjsonResult {
        let mut bytes = vec![b'I'];
        bytes.extend(value.to_be_bytes());
        Ok(bytes)
    }
    fn serialize_i32(self, value: i32) -> UbjsonResult {
        let mut bytes = vec![b'l'];
        bytes.extend(value.to_be_bytes());
        Ok(bytes)
    }
    fn serialize_i64(self, value: i64) -> UbjsonResult {
        let mut bytes = vec![b'L'];
        bytes.extend(value.to_be_bytes());
        Ok(bytes)
    }
    fn serialize_u8(self, value: u8) -> UbjsonResult {
        Ok(vec![b'U', value])
    }
    fn serialize_u16(self, value: u16) -> UbjsonResult {
        self.serialize_i32(value as i32)
    }
    fn serialize_u32(self, value: u32) -> UbjsonResult {
        self.serialize_i64(value as i64)
    }
    fn serialize_u64(self, value: u64) -> UbjsonResult {
        self.serialize_i64(i64::try_from(value).map_err(|error| UbjsonError(error.to_string()))?)
    }
    fn serialize_f32(self, value: f32) -> UbjsonResult {
        let mut out = Writes::new(vec![b'd']);
        out.write_f32(value)?;
        Ok(out.into_inner())
    }
    fn serialize_f64(self, value: f64) -> UbjsonResult {
        let mut out = Writes::new(vec![b'D']);
        out.write_f64(value)?;
        Ok(out.into_inner())
    }
    fn serialize_char(self, value: char) -> UbjsonResult {
        self.serialize_str(&value.to_string())
    }
    fn serialize_str(self, value: &str) -> UbjsonResult {
        let mut out = Writes::new(vec![b'S']);
        write_ubjson_size(&mut out, value.len())?;
        out.write_all(value.as_bytes())?;
        Ok(out.into_inner())
    }
    fn serialize_bytes(self, value: &[u8]) -> UbjsonResult {
        let mut out = Writes::new(vec![b'[', b'$', b'i', b'#', b'l']);
        out.write_i32(i32::try_from(value.len()).map_err(|error| UbjsonError(error.to_string()))?)?;
        out.write_all(value)?;
        Ok(out.into_inner())
    }
    fn serialize_none(self) -> UbjsonResult {
        Ok(vec![b'Z'])
    }
    fn serialize_some<T: ?Sized + serde::Serialize>(self, value: &T) -> UbjsonResult {
        value.serialize(self)
    }
    fn serialize_unit(self) -> UbjsonResult {
        Ok(vec![b'Z'])
    }
    fn serialize_unit_struct(self, _name: &'static str) -> UbjsonResult {
        self.serialize_unit()
    }
    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
    ) -> UbjsonResult {
        self.serialize_str(variant)
    }
    fn serialize_newtype_struct<T: ?Sized + serde::Serialize>(
        self,
        _name: &'static str,
        value: &T,
    ) -> UbjsonResult {
        value.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + serde::Serialize>(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        value: &T,
    ) -> UbjsonResult {
        let mut object = UbjsonCompound::new(b'{', b'}');
        object.name(variant)?;
        object.value(value)?;
        object.finish()
    }
    fn serialize_seq(self, _length: Option<usize>) -> Result<UbjsonCompound, UbjsonError> {
        Ok(UbjsonCompound::new(b'[', b']'))
    }
    fn serialize_tuple(self, _length: usize) -> Result<UbjsonCompound, UbjsonError> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _length: usize,
    ) -> Result<UbjsonCompound, UbjsonError> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _length: usize,
    ) -> Result<UbjsonCompound, UbjsonError> {
        UbjsonCompound::variant(variant, b'[', b']')
    }
    fn serialize_map(self, _length: Option<usize>) -> Result<UbjsonCompound, UbjsonError> {
        Ok(UbjsonCompound::new(b'{', b'}'))
    }
    fn serialize_struct(
        self,
        _name: &'static str,
        _length: usize,
    ) -> Result<UbjsonCompound, UbjsonError> {
        self.serialize_map(None)
    }
    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _index: u32,
        variant: &'static str,
        _length: usize,
    ) -> Result<UbjsonCompound, UbjsonError> {
        UbjsonCompound::variant(variant, b'{', b'}')
    }
    fn is_human_readable(&self) -> bool {
        true
    }
}

impl serde::ser::SerializeSeq for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_element<T: ?Sized + serde::Serialize>(
        &mut self,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeTuple for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_element<T: ?Sized + serde::Serialize>(
        &mut self,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeTupleStruct for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_field<T: ?Sized + serde::Serialize>(
        &mut self,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeTupleVariant for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_field<T: ?Sized + serde::Serialize>(
        &mut self,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeMap for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_key<T: ?Sized + serde::Serialize>(&mut self, key: &T) -> Result<(), UbjsonError> {
        let name =
            match serde_json::to_value(key).map_err(|error| UbjsonError(error.to_string()))? {
                serde_json::Value::String(value) => value,
                serde_json::Value::Number(value) => value.to_string(),
                serde_json::Value::Bool(value) => value.to_string(),
                _ => {
                    return Err(UbjsonError(
                        "UBJSON object keys must be scalar names".into(),
                    ));
                }
            };
        self.name(&name)
    }
    fn serialize_value<T: ?Sized + serde::Serialize>(
        &mut self,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeStruct for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_field<T: ?Sized + serde::Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.name(key)?;
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
impl serde::ser::SerializeStructVariant for UbjsonCompound {
    type Ok = Vec<u8>;
    type Error = UbjsonError;
    fn serialize_field<T: ?Sized + serde::Serialize>(
        &mut self,
        key: &'static str,
        value: &T,
    ) -> Result<(), UbjsonError> {
        self.name(key)?;
        self.value(value)
    }
    fn end(self) -> UbjsonResult {
        self.finish()
    }
}
