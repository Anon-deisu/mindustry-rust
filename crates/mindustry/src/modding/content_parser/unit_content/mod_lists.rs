// Sources: ContentParser.internalRead, Arc Json.readValue/JsonValue and SpawnGroup.read.
// Convert the mod-only input at each deferred read, preserving the shared typed readers.
use crate::{
    io::json_reader::{Jval, parse_document},
    modding::{block_content_fields::env_bits, patch_fields::integer},
};

pub(super) fn take(fields: &mut Vec<(String, Jval)>, name: &str) -> Option<Jval> {
    let index = fields.iter().position(|(key, _)| key.eq_ignore_ascii_case(name))?;
    Some(fields.remove(index).1)
}

pub(super) fn requirement_field(name: &str, value: &mut Jval) -> Result<(), String> {
    // UnitReq's reflected fields are case-sensitive. Omitted previous stays unset.
    match (name, value) {
        ("block" | "previous", reference) => content_name(reference),
        ("time", Jval::String(text)) => {
            // Json.readValue(float.class, ...) also recognizes a trailing "f,".
            if text.ends_with("f,") {
                text.truncate(text.len() - 2);
            }
            trim_float(text);
        }
        ("requirements", Jval::Array(stacks)) => {
            for stack in stacks {
                item_stack(stack)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn content_name(value: &mut Jval) {
    // ContentParser.internalRead concatenates the mod prefix with asString()
    // even for explicit JSON null. Resolve "<mod>-null" through the same Field.
    if matches!(value, Jval::Null) {
        *value = Jval::String("null".into());
    }
}

fn trim_float(text: &mut String) {
    let value = text.trim_matches(|c: char| c <= ' ');
    let number = value.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(value);
    if number.len() != text.len() {
        *text = number.to_owned();
    }
}

fn item_stack(value: &mut Jval) -> Result<(), String> {
    if let Jval::String(text) = value {
        // ContentParser feeds the first two '/' components back to Arc JsonReader.
        let mut parts = text.split('/');
        let item = parts.next().unwrap();
        let amount = parts.next().ok_or("ItemStack string requires item/amount")?;
        *value = parse_document(&format!("{{item: {item}, amount: {amount}}}"))
            .map_err(|error| error.to_string())?;
    }
    if let Jval::Object(fields) = value {
        // Json.readFields ignores unknown ItemStack members. The regular stack
        // reader still creates the object and resolves its item in the active mod.
        fields.retain(|(key, _)| matches!(key.as_str(), "item" | "amount"));
        for (name, value) in fields {
            if name == "item" {
                content_name(value);
                continue;
            }
            if let Jval::Array(flags) = value {
                let mut bits = 0;
                for flag in flags {
                    let Jval::String(name) = flag else {
                        return Err("Integer bitfield values must all be strings".into());
                    };
                    bits |= env_bits(name)?;
                }
                *value = Jval::Number(bits.into());
            }
        }
    }
    Ok(())
}

fn wave_int(value: &Jval) -> Result<i32, String> {
    match value {
        Jval::Bool(flag) => Ok(i32::from(*flag)),
        _ => integer(value),
    }
}

pub(super) fn wave_fields(value: Jval) -> Result<Vec<(String, Jval)>, String> {
    // JsonSerializable.read is called even for non-objects. Named getters then
    // see no children, so the SpawnGroup constructor and read defaults apply.
    let Jval::Object(mut fields) = value else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    // JsonValue.get returns the first match, before serde's map can collapse keys.
    for name in [
        "type", "begin", "end", "spacing", "max", "scaling", "shields",
        "shieldScaling", "amount", "spawn", "payloads", "items", "team", "effect",
    ] {
        let Some(mut value) = take(&mut fields, name) else { continue };
        match name {
            "begin" | "end" | "spacing" | "max" | "amount" | "spawn" | "team" => {
                // Only getInt(name, default) skips null and non-scalar children.
                if name != "team" && matches!(value, Jval::Null | Jval::Object(_) | Jval::Array(_)) {
                    continue;
                }
                value = Jval::Number(wave_int(&value)?.into());
            }
            "scaling" | "shields" | "shieldScaling" => {
                if let Jval::String(text) = &mut value {
                    trim_float(text);
                }
            }
            "items" => item_stack(&mut value)?,
            "effect" if matches!(value, Jval::Number(_)) => {
                // SpawnGroup compares the old boss ID via JsonValue.getInt.
                value = Jval::Number(integer(&value)?.into());
            }
            _ => {}
        }
        out.push((name.to_owned(), value));
    }
    Ok(out)
}
