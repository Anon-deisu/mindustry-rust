// Source: core/src/mindustry/net/Administration.java (Config)
use mindustry::arc::settings::{SettingValue, Settings};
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
        SettingValue::Float(v) => v.to_string(),
        SettingValue::String(v) => v.clone(),
        SettingValue::Binary(v) => format!("[{} bytes]", v.len()),
    }
}
