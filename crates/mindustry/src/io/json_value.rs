// Source: Arc/arc-core/src/arc/util/serialization/JsonValue.java
use crate::arc::util::floating_decimal::{double_to_java_string, float_to_java_string};
use serde_json::{Map, Value};
use std::borrow::Cow;

/// JsonValue.get walks children in order, comparing field names without case.
pub fn field<'a>(object: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    object
        .iter()
        .find_map(|(key, value)| key.eq_ignore_ascii_case(name).then_some(value))
}

pub fn as_string<'a>(value: &'a Value, key: &str) -> Result<Option<Cow<'a, str>>, String> {
    Ok(match value {
        Value::Null => None,
        Value::String(text) => Some(Cow::Borrowed(text)),
        Value::Bool(value) => Some(Cow::Borrowed(if *value { "true" } else { "false" })),
        Value::Number(value) => Some(Cow::Owned(if value.is_f64() {
            double_to_java_string(value.as_f64().unwrap())
        } else {
            value.to_string()
        })),
        _ => return Err(format!("{key} cannot be converted to a string")),
    })
}

/// JsonValue.asInt narrows longs and truncates floats, unlike a range-checked JSON cast.
pub fn as_int(value: &Value, key: &str) -> Result<i32, String> {
    match value {
        Value::String(text) => text.parse().map_err(|error| format!("{key}: {error}")),
        Value::Bool(value) => Ok(i32::from(*value)),
        Value::Number(number) => Ok(match number.as_i64() {
            Some(long) => long as i32,
            None => number.as_f64().unwrap() as i32,
        }),
        _ => Err(format!("{key} must be an integer-compatible value")),
    }
}

pub fn as_float(value: &Value, key: &str) -> Result<f32, String> {
    match value {
        Value::String(text) => parse_float(text, key),
        Value::Bool(value) => Ok(if *value { 1.0 } else { 0.0 }),
        Value::Number(number) => Ok(match number.as_i64() {
            Some(long) => long as f32,
            None => number.as_f64().unwrap() as f32,
        }),
        _ => Err(format!("{key} cannot be converted to a float")),
    }
}

/// Json.readValue(float.class) differs from JsonValue.asFloat: it accepts the
/// legacy "f," postfix but rejects a boolean instead of converting it to 1/0.
pub fn read_float(value: &Value, key: &str) -> Result<f32, String> {
    match value {
        Value::Number(_) => as_float(value, key),
        Value::String(text) => parse_float(text.strip_suffix("f,").unwrap_or(text), key),
        _ => Err(format!("{key} cannot be converted to float")),
    }
}

fn parse_float(text: &str, key: &str) -> Result<f32, String> {
    let text = text.trim_matches(|c| c <= ' ');
    let literal = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    literal.parse().map_err(|error| format!("{key}: {error}"))
}

/// A serde_json number cannot represent Arc's NaN and infinities. Their Java
/// spellings survive JsonReader and are accepted by both asFloat and readValue.
pub fn float_json(value: f32) -> Value {
    if value.is_finite() {
        value.into()
    } else {
        Value::String(float_to_java_string(value))
    }
}
