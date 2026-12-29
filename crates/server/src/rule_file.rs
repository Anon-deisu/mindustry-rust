// Source: server/src/mindustry/server/ServerControl.java (readRulesFile, setup, rules)
// Source: Arc/arc-core/src/arc/util/serialization/Jval.java (Hwriter)
use mindustry::{
    arc::util::floating_decimal::double_to_java_string,
    io::{
        json_io::pretty_print,
        json_reader::{Jval, parse_document, parse_hjson},
    },
};
use serde_json::{Map, Value};
use std::{fs, io, path::Path};

type Fields = Map<String, Value>;

fn parse(text: &str) -> io::Result<Fields> {
    match parse_hjson(text).map_err(io::Error::other)? {
        Value::Object(fields) => Ok(fields),
        _ => Err(io::Error::other("Global rules must be an object")),
    }
}

pub fn read(path: &Path) -> io::Result<Fields> {
    parse(&fs::read_to_string(path)?)
}

/// The console uses JsonReader for an individual rule, then displays
/// JsonValue.toString, not the HJSON encoding used by the rules file.
pub fn command_value(source: &str) -> Result<(Value, String), String> {
    let value = parse_document(source).map_err(|error| error.to_string())?;
    let display = match &value {
        Jval::String(text) => text.clone(),
        Jval::Number(_) => source.trim().to_owned(),
        _ => pretty_print(&value),
    };
    Ok((value.into_serde(), display.replace('\n', " ")))
}

pub fn migrate(path: &Path, previous: &str) -> io::Result<()> {
    let mut fields = if path.exists() { read(path)? } else { Fields::new() };
    fields.extend(parse(previous)?);
    fs::write(path, render(&fields))
}

/// The top-level HJSON object has neither braces nor commas.
pub fn render(fields: &Fields) -> String {
    let mut text = String::new();
    write_fields(&mut text, fields, 0);
    text
}

fn write_fields(out: &mut String, fields: &Fields, depth: usize) {
    for (name, value) in fields {
        indent(out, depth);
        if name.is_empty()
            || name.contains("//")
            || name.contains("/*")
            || name.contains([
                ',', '{', '[', '}', ']', ':', '"', '\'', ' ', '\t', '\n', '\u{b}', '\u{c}', '\r',
            ])
        {
            out.push_str(&serde_json::to_string(name).unwrap());
        } else {
            out.push_str(name);
        }
        out.push(':');
        write_value(out, value, depth, " ");
        out.push('\n');
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write_value(out: &mut String, value: &Value, depth: usize, separator: &str) {
    if let Value::String(text) = value {
        write_string(out, text, depth, separator);
        return;
    }
    out.push_str(separator);
    match value {
        Value::Object(fields) => {
            out.push('{');
            if !fields.is_empty() {
                out.push('\n');
                write_fields(out, fields, depth + 1);
                indent(out, depth);
            }
            out.push('}');
        }
        Value::Array(items) => {
            out.push('[');
            for item in items {
                out.push('\n');
                indent(out, depth + 1);
                write_value(out, item, depth + 1, "");
            }
            if !items.is_empty() {
                out.push('\n');
                indent(out, depth);
            }
            out.push(']');
        }
        Value::Number(n) if n.is_f64() => {
            let number = double_to_java_string(n.as_f64().unwrap());
            out.push_str(&number.trim_end_matches(".0").replace('E', "e"));
        }
        _ => out.push_str(&value.to_string()),
    }
}

fn starts_with_scalar(text: &str) -> bool {
    let end = text.char_indices().find(|&(index, ch)| {
        matches!(ch, ',' | '}' | ']' | '#')
            || (ch == '/' && text[index + 1..].starts_with(['/', '*']))
    });
    let token = text[..end.map_or(text.len(), |(index, _)| index)]
        .trim_end_matches([' ', '\t', '\r', '\n']);
    matches!(token, "true" | "false" | "null")
        || serde_json::from_str::<serde_json::Number>(token).is_ok()
}

fn write_string(out: &mut String, text: &str, depth: usize, separator: &str) {
    let whitespace = [' ', '\t', '\r', '\n'];
    let special = ['\t', '\u{c}', '\u{8}', '\n', '\r', ']', '[', ','];
    let quote = text.is_empty()
        || text.starts_with(whitespace)
        || text.ends_with(whitespace)
        || text.starts_with(['"', '\'', '#', '{', '}', '[', ']', ',', ':'])
        || text.starts_with("//")
        || text.starts_with("/*")
        || starts_with_scalar(text)
        || text.contains(special);
    if !quote {
        out.push_str(separator);
        out.push_str(text);
    } else if (text.contains(special) || text.contains(['"', '\\']))
        && !text.contains(['\u{c}', '\u{8}', ']', '[', ','])
        && !text.trim_matches(whitespace).is_empty()
        && !text.contains("'''")
    {
        let value = text.replace('\r', "");
        if value.contains('\n') {
            out.push('\n');
            indent(out, depth + 1);
            out.push_str("'''");
            for line in value.split('\n') {
                out.push('\n');
                if !line.is_empty() {
                    indent(out, depth + 1);
                    out.push_str(line);
                }
            }
            out.push('\n');
            indent(out, depth + 1);
            out.push_str("'''");
        } else {
            out.push_str(separator);
            out.push_str("'''");
            out.push_str(&value);
            out.push_str("'''");
        }
    } else {
        out.push_str(separator);
        out.push_str(&serde_json::to_string(text).unwrap());
    }
}
