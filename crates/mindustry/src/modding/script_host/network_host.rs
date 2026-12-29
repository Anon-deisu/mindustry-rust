// Source: core/src/mindustry/net/Host.java
// Source: core/src/mindustry/game/Gamemode.java
use super::{GameHost, HostError, HostHandle, HostReference, HostValue};
use crate::{game::Gamemode, net::Host};

pub(super) fn mode_value(mode: Gamemode) -> HostValue {
    HostHandle::new("mindustry.game.Gamemode", format!("gamemode:{}", mode.name()))
        .retaining(HostReference::Gamemode(mode))
}

pub(super) fn host_field(host: &Host, name: &str) -> Result<HostValue, HostError> {
    Ok(match name {
        "name" => HostValue::String(host.name.clone()),
        "address" => HostValue::String(host.address.clone()),
        "mapname" => HostValue::String(host.map_name.clone()),
        "description" => HostValue::String(host.description.clone()),
        "wave" => HostValue::Number(host.wave as f64),
        "players" => HostValue::Number(host.players as f64),
        "playerLimit" => HostValue::Number(host.player_limit as f64),
        "version" => HostValue::Number(host.version as f64),
        "versionType" => HostValue::String(host.version_type.clone()),
        "mode" => mode_value(host.mode),
        "modeName" => host.mode_name.clone().map_or(HostValue::Null, HostValue::String),
        "ping" => HostValue::Number(host.ping as f64),
        "port" => HostValue::Number(host.port as f64),
        _ => return Err(HostError::new(format!("Unknown Host field '{name}'"))),
    })
}

fn mode_named(name: &str) -> Result<HostValue, HostError> {
    Gamemode::ALL
        .into_iter()
        .find(|mode| mode.name() == name)
        .map(mode_value)
        .ok_or_else(|| HostError::new(format!("Unknown Gamemode '{name}'")))
}

pub(super) fn mode_field(object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
    match (&object.reference, name) {
        (Some(HostReference::Gamemode(mode)), "hidden") => Ok(HostValue::Bool(mode.hidden())),
        (_, "all") => Ok(HostValue::Array(Gamemode::ALL.into_iter().map(mode_value).collect())),
        _ => mode_named(name),
    }
}

impl GameHost<'_> {
    pub(super) fn gamemode_method(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match (&object.reference, name, args) {
            (_, "values", []) => mode_field(object, "all"),
            (_, "valueOf", [HostValue::String(name)]) => mode_named(name),
            (Some(HostReference::Gamemode(mode)), "name", []) => {
                Ok(HostValue::String(mode.name().to_owned()))
            }
            (Some(HostReference::Gamemode(mode)), "ordinal", []) => {
                Ok(HostValue::Number(*mode as i32 as f64))
            }
            (Some(HostReference::Gamemode(mode)), "toString" | "description", []) => {
                let key = if name == "toString" { mode.name_key() } else { mode.description_key() };
                self.bundle.get(&key)
                    .map(|text| HostValue::String(text.to_owned()))
                    .ok_or_else(|| HostError::new(format!("Missing bundle key '{key}'")))
            }
            (Some(HostReference::Gamemode(mode)), "apply", [HostValue::Object(rules)])
                if rules.key() == "singleton:Rules" => {
                mode.apply(&mut self.logic.state.rules);
                Ok(HostValue::Object(rules.clone()))
            }
            _ => Err(HostError::new(format!("Invalid Gamemode call '{name}'"))),
        }
    }
}
