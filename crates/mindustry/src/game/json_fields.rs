// Source: Arc/arc-core/src/arc/util/serialization/Json.java
// Source: core/src/mindustry/io/JsonIO.java
use super::TeamRules;
use crate::{
    arc::graphics::Color,
    audio::MusicContainer,
    content::{Blocks, ContentRegistry},
    ctype::{ContentRef, ContentType, ContentValue},
    io::{
        json_value::{as_int, as_string, float_json, read_float},
        save_file_reader::map_fallback,
    },
};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// Json.readValue converts to the declared Java field type. This differs from
/// JsonValue.asInt/asFloat, which also accept booleans as 1 and 0.
pub(super) trait JsonField: Sized + serde::Serialize {
    fn read(value: &Value, key: &str) -> Result<Self, String>;
    fn write(&self) -> Result<Value, String> {
        serde_json::to_value(self).map_err(|e| e.to_string())
    }
}

pub(super) fn read<T: JsonField>(
    object: &Map<String, Value>,
    key: &str,
    default: T,
) -> Result<T, String> {
    match object.get(key) {
        Some(value) => T::read(value, key),
        None => Ok(default),
    }
}

impl JsonField for i32 {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        match value {
            Value::Number(_) | Value::String(_) => as_int(value, key),
            _ => Err(format!("{key} cannot be converted to int")),
        }
    }
}

impl JsonField for crate::TeamId {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        // Team.get masks the JsonValue.asInt() result to eight bits.
        Ok(as_int(value, key)? as Self)
    }
}

impl JsonField for i64 {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        match value {
            Value::Number(n) => Ok(n.as_i64().unwrap_or_else(|| n.as_f64().unwrap() as i64)),
            Value::String(text) => text.parse().map_err(|error| format!("{key}: {error}")),
            _ => Err(format!("{key} cannot be converted to long")),
        }
    }
}

impl JsonField for f32 {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        read_float(value, key)
    }

    fn write(&self) -> Result<Value, String> {
        Ok(float_json(*self))
    }
}

impl JsonField for bool {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        match value {
            Value::Bool(value) => Ok(*value),
            Value::String(text) => Ok(text.eq_ignore_ascii_case("true")),
            // Json.readValue converts a number to text, then calls Boolean.valueOf.
            Value::Number(_) => Ok(false),
            _ => Err(format!("{key} cannot be converted to boolean")),
        }
    }
}

impl JsonField for String {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        as_string(value, key)?
            .map(|text| text.into_owned())
            .ok_or_else(|| format!("{key} cannot be null"))
    }
}

impl<T: JsonField> JsonField for Option<T> {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        if value.is_null() {
            Ok(None)
        } else {
            T::read(value, key).map(Some)
        }
    }
}

impl<T: JsonField> JsonField for Vec<T> {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        value
            .as_array()
            .ok_or_else(|| format!("{key} must be an array"))?
            .iter()
            .map(|value| T::read(value, key))
            .collect()
    }
}

impl JsonField for HashMap<String, String> {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        value
            .as_object()
            .ok_or_else(|| format!("{key} must be an object"))?
            .iter()
            .map(|(name, value)| Ok((name.clone(), String::read(value, name)?)))
            .collect()
    }
}

impl JsonField for Color {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        match value {
            Value::String(hex) => Color::from_hex(hex).map_err(|error| format!("{key}: {error}")),
            Value::Object(fields) => Ok(Self::new(
                read(fields, "r", 0.0)?,
                read(fields, "g", 0.0)?,
                read(fields, "b", 0.0)?,
                read(fields, "a", 0.0)?,
            )),
            // Non-string scalars have no fields for Json.readFields to copy.
            _ => Ok(Self::CLEAR),
        }
    }
}

impl JsonField for MusicContainer {
    fn read(value: &Value, _key: &str) -> Result<Self, String> {
        Ok(Self::new(value.as_str().unwrap_or("")))
    }
}

impl JsonField for TeamRules {
    fn read(value: &Value, key: &str) -> Result<Self, String> {
        serde_json::from_value(value.clone()).map_err(|error| format!("{key}: {error}"))
    }
}

/// Explicit Block values resolve by current name, SaveVersion alias, then air.
/// Missing fields instead retain their containing object's constructor defaults.
pub(super) fn read_block(registry: &ContentRegistry, name: &str) -> ContentRef {
    let id = registry
        .id(ContentType::Block, name)
        .or_else(|| registry.id(ContentType::Block, map_fallback(name)))
        .unwrap_or(Blocks::AIR);
    registry.block_reference(id)
}

/// ContentLoader.byName also contains commands and stances. JsonIO only
/// accepts the result if it is an UnlockableContent.
pub(super) fn read_unlockable(
    registry: &ContentRegistry,
    value: &Value,
) -> Result<Option<ContentValue>, String> {
    Ok(as_string(value, "content")?
        .as_deref()
        .and_then(|name| registry.by_name_value(name))
        .filter(|content| {
            matches!(
                content.key().content_type,
                ContentType::Block
                    | ContentType::Item
                    | ContentType::Liquid
                    | ContentType::Unit
                    | ContentType::Status
                    | ContentType::Weather
                    | ContentType::Planet
                    | ContentType::Sector
                    | ContentType::Team
            )
        }))
}
