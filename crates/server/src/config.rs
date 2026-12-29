// Source: core/src/mindustry/net/Administration.java (Config)
// Source: server/src/mindustry/server/ServerControl.java (dumpsettings, config)
// Source: Arc/arc-core/src/arc/util/Strings.java (formatByteCount)
use mindustry::arc::{
    settings::{SettingValue, Settings},
    util::strings::format_byte_count,
};
use std::{fs, io};
pub use mindustry::net::administration::ConfigDefinition as Config;
pub fn all() -> Vec<Config> {
    mindustry::net::administration::config_definitions(true)
}
pub fn install(settings: &mut Settings) {
    mindustry::net::administration::install_config_defaults(settings, true);
}

pub fn display(value: &SettingValue) -> String {
    match value {
        SettingValue::Bool(v) => v.to_string(),
        SettingValue::Int(v) => v.to_string(),
        SettingValue::Long(v) => v.to_string(),
        SettingValue::Float(v) => mindustry::arc::util::floating_decimal::float_to_java_string(*v),
        SettingValue::String(v) => v.clone(),
        SettingValue::Binary(v) => format!("[{} bytes]", v.len()),
    }
}

pub fn dump(settings: &Settings) -> io::Result<Vec<String>> {
    let mut keys: Vec<_> = settings.keys().collect();
    keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let width = keys.iter().map(|key| key.encode_utf16().count()).max().unwrap_or(0);
    let path = settings.get_settings_file();
    let length = if path.exists() { fs::metadata(path)?.len() } else { 0 };
    let mut lines = vec![format!(
        "Total values: {} | {} bytes",
        keys.len(),
        format_byte_count(length as i64)
    )];
    for key in keys {
        let value = settings.get(key).unwrap();
        let kind = match value {
            SettingValue::Int(_) => "int",
            SettingValue::Bool(_) => "bool",
            SettingValue::Float(_) => "float",
            SettingValue::Long(_) => "long",
            SettingValue::Binary(_) => "byte[]",
            SettingValue::String(_) => "string",
        };
        let padding = " ".repeat(width - key.encode_utf16().count());
        lines.push(format!("&lg{key}{padding}  &lg| {kind:<6}&lg |  &lg{}", display(value)));
    }
    Ok(lines)
}
