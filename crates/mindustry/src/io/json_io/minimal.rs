// Source: core/src/mindustry/io/JsonIO.java
// Source: Arc/arc-core/src/arc/util/serialization/JsonWriter.java (OutputType.minimal)
// Source: Arc/arc-core/src/arc/util/serialization/JsonValue.java (prettyPrint)
use crate::{
    arc::util::floating_decimal::{double_to_java_string, float_to_java_string},
    io::json_reader::Jval,
};
use serde_json::{Number, Value};

fn token(out: &mut String, text: &str, name: bool) {
    let bare = !text.is_empty()
        && !text.contains("//")
        && !text.contains("/*")
        && if name {
            !text.starts_with(['"', ':', ',', '}', '/', ' ']) && !text.contains(':')
        } else {
            !matches!(text, "true" | "false" | "null")
                && !text.starts_with(['"', ':', ',', '{', '[', ']', '/', ' '])
                && !text.ends_with(' ')
                && !text.chars().skip(1).any(|c| matches!(c, '}' | ']' | ','))
        };
    if !bare {
        out.push('"');
    }
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '"' if !bare => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    if !bare {
        out.push('"');
    }
}

fn number(out: &mut String, value: &Number, pretty: bool) {
    if !value.is_f64() {
        out.push_str(&value.to_string());
        return;
    }
    let n = value.as_f64().unwrap();
    // JsonValue.prettyPrint appends the parsed double. JsonWriter.value
    // narrows integral numbers to long, and keeps the type of other fields.
    if !pretty && n == n as i64 as f64 {
        out.push_str(&(n as i64).to_string());
    } else if !pretty && n == n as f32 as f64 {
        out.push_str(&float_to_java_string(n as f32));
    } else {
        out.push_str(&double_to_java_string(n));
    }
}

/// Arc Json's compact wire representation for game fields.
pub fn write_value(value: &Value) -> String {
    let mut out = String::new();
    compact(&mut out, value);
    out
}

fn compact(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => number(out, n, false),
        Value::String(text) => token(out, text, false),
        Value::Array(values) => {
            out.push('[');
            for (i, value) in values.iter().enumerate() {
                if i != 0 {
                    out.push(',');
                }
                compact(out, value);
            }
            out.push(']');
        }
        Value::Object(fields) => {
            out.push('{');
            for (i, (name, value)) in fields.iter().enumerate() {
                if i != 0 {
                    out.push(',');
                }
                token(out, name, true);
                out.push(':');
                compact(out, value);
            }
            out.push('}');
        }
    }
}

/// Json.prettyPrint(text) uses zero single-line columns and never wraps
/// purely numeric arrays. Parse-tree order and repeated names are retained.
pub fn pretty_print(value: &Jval) -> String {
    let mut out = String::new();
    pretty(&mut out, value, 0);
    out
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push('\t');
    }
}

fn pretty(out: &mut String, value: &Jval, depth: usize) {
    match value {
        Jval::Null => out.push_str("null"),
        Jval::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Jval::Number(n) => number(out, n, true),
        Jval::String(text) => token(out, text, false),
        Jval::Object(fields) if fields.is_empty() => out.push_str("{}"),
        Jval::Array(values) if values.is_empty() => out.push_str("[]"),
        Jval::Array(values) if values.iter().all(|v| matches!(v, Jval::Number(_))) => {
            out.push_str("[ ");
            for (i, value) in values.iter().enumerate() {
                if i != 0 {
                    out.push_str(", ");
                }
                pretty(out, value, depth + 1);
            }
            out.push_str(" ]");
        }
        Jval::Array(values) => {
            out.push_str("[\n");
            for value in values {
                indent(out, depth);
                pretty(out, value, depth + 1);
                out.push('\n');
            }
            indent(out, depth.saturating_sub(1));
            out.push(']');
        }
        Jval::Object(fields) => {
            out.push_str("{\n");
            for (name, value) in fields {
                indent(out, depth);
                token(out, name, true);
                out.push_str(": ");
                pretty(out, value, depth + 1);
                out.push('\n');
            }
            indent(out, depth.saturating_sub(1));
            out.push('}');
        }
    }
}
