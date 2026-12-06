// Source: core/src/mindustry/game/Schematic.java (Stile and collection fields)
// Source: arc-core/src/arc/struct/Seq.java
//! Script receivers retain the original sequence and Stile allocations.
//! Each native operation releases its body borrow before returning to JS.
use super::{
    console_event_objects::{config_arg, config_value},
    console_host::{HostObject, boolean, error, number, object, string},
    script_host::{HostError, HostValue},
};
use crate::{ctype::ContentValue, game::{SchematicSeq, StileRef}};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug)]
pub enum SchematicCollectionObject {
    Tiles(SchematicSeq<StileRef>),
    Labels(SchematicSeq<String>),
}

fn arity(args: &[HostValue], accepted: &[usize]) -> Result<(), HostError> {
    if accepted.contains(&args.len()) { Ok(()) }
    else { Err(error(format!("Expected argument count {accepted:?}, got {}", args.len()))) }
}
fn tile(value: &HostValue) -> Result<StileRef, HostError> {
    match value {
        HostValue::Object(HostObject::SchematicTile(value)) => Ok(value.clone()),
        _ => Err(error("Expected Schematic.Stile")),
    }
}
fn label(value: &HostValue) -> Result<String, HostError> { Ok(string(value)?.to_owned()) }
fn tile_value(value: StileRef) -> HostValue { object(HostObject::SchematicTile(value)) }
fn sequence_value(value: SchematicCollectionObject) -> HostValue {
    object(HostObject::SchematicCollection(value))
}
fn index(value: &HostValue, length: usize, insertion: bool) -> Result<usize, HostError> {
    let index = number(value)? as i32;
    if index < 0 || index as usize > length || (!insertion && index as usize == length) {
        Err(error(format!("Seq index {index} is out of bounds for size {length}")))
    } else {
        Ok(index as usize)
    }
}

impl SchematicCollectionObject {
    pub fn identity_key(&self) -> String {
        let id = match self { Self::Tiles(v) => v.allocation_id(), Self::Labels(v) => v.allocation_id() };
        format!("schematicseq:{id}")
    }
    pub fn class_name(&self) -> &'static str { "arc.struct.Seq" }
    pub fn fields(&self) -> &'static [&'static str] { &["size"] }
    pub fn methods(&self) -> &'static [&'static str] {
        &[
            "get", "set", "add", "addAll", "addUnique", "insert", "remove", "removeRange",
            "clear", "isEmpty", "any", "copy", "first", "firstOpt", "peek",
            "pop", "reverse", "swap", "contains", "indexOf", "lastIndexOf", "replace",
            "truncate", "equals", "__references", "toString",
        ]
    }
    fn len(&self) -> usize {
        match self { Self::Tiles(v) => v.len(), Self::Labels(v) => v.len() }
    }
    pub fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match name {
            "size" => Ok(HostValue::Number(self.len() as f64)),
            _ => Err(error(format!("Seq has no field '{name}'"))),
        }
    }
    pub fn set(&self, name: &str, _value: HostValue) -> Result<(), HostError> {
        Err(error(format!("Seq.{name} is not a writable field on this receiver")))
    }
    fn values(&self) -> Vec<HostValue> {
        match self {
            Self::Tiles(values) => values.borrow().iter().cloned().map(tile_value).collect(),
            Self::Labels(values) => values.borrow().iter().cloned().map(HostValue::String).collect(),
        }
    }
    pub fn to_string(&self, separator: &str, brackets: bool) -> String {
        let parts = match self {
            Self::Tiles(values) => values.borrow().iter().map(tile_to_string).collect::<Vec<_>>(),
            Self::Labels(values) => values.borrow().clone(),
        };
        let body = parts.join(separator);
        if brackets { format!("[{body}]") } else { body }
    }
    fn same_values(&self, other: &HostValue) -> bool {
        let HostValue::Object(HostObject::SchematicCollection(other)) = other else { return false; };
        match (self, other) {
            (Self::Tiles(left), Self::Tiles(right)) => {
                let left = left.borrow(); let right = right.borrow();
                left.len() == right.len() && left.iter().zip(right.iter()).all(|(a, b)| Rc::ptr_eq(a, b))
            }
            (Self::Labels(left), Self::Labels(right)) => *left.borrow() == *right.borrow(),
            _ => false,
        }
    }
    pub fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        match name {
            "equals" => { arity(args, &[1])?; return Ok(HostValue::Bool(self.same_values(&args[0]))); }
            "toString" => {
                arity(args, &[0, 1])?;
                let separator = if args.is_empty() { ", " } else { string(&args[0])? };
                return Ok(HostValue::String(self.to_string(separator, args.is_empty())));
            }
            "__references" => { arity(args, &[0])?; return Ok(HostValue::Array(self.values())); }
            "isEmpty" | "any" => {
                arity(args, &[0])?;
                return Ok(HostValue::Bool(if name == "isEmpty" { self.len() == 0 } else { self.len() != 0 }));
            }
            _ => {}
        }
        match self {
            Self::Tiles(values) => sequence_call(
                self, values, name, args, tile, tile_value, Rc::ptr_eq, Self::Tiles,
            ),
            Self::Labels(values) => {
                if matches!(name, "contains" | "indexOf" | "lastIndexOf" | "remove")
                    && args.len() == 2 && boolean(&args[1])? {
                    return Err(error("Native String object identity is not represented by primitive JS strings"));
                }
                sequence_call(self, values, name, args, label, HostValue::String, |a, b| a == b, Self::Labels)
            }
        }
    }
}

fn sequence_call<T: Clone>(
    receiver: &SchematicCollectionObject,
    values: &SchematicSeq<T>,
    name: &str,
    args: &[HostValue],
    parse: impl Fn(&HostValue) -> Result<T, HostError>,
    present: impl Fn(T) -> HostValue,
    equal: impl Fn(&T, &T) -> bool,
    wrap: impl Fn(SchematicSeq<T>) -> SchematicCollectionObject,
) -> Result<HostValue, HostError> {
    let this = || sequence_value(receiver.clone());
    let source_values = |source: &HostValue| -> Result<Vec<T>, HostError> {
        match source {
            HostValue::Object(HostObject::SchematicCollection(source)) => source.values().iter().map(&parse).collect(),
            HostValue::Array(source) => source.iter().map(&parse).collect(),
            _ => Err(error("Expected Seq or array")),
        }
    };
    Ok(match name {
        "get" => {
            arity(args, &[1])?; let items = values.borrow();
            present(items[index(&args[0], items.len(), false)?].clone())
        }
        "set" => {
            arity(args, &[1, 2])?;
            if args.len() == 1 {
                // Read before writing: Seq.set(this) leaves this sequence intact.
                let source = source_values(&args[0])?; *values.borrow_mut() = source;
            } else {
                let value = parse(&args[1])?; let mut items = values.borrow_mut();
                let index = index(&args[0], items.len(), false)?; items[index] = value;
            }
            HostValue::Undefined
        }
        "add" => {
            arity(args, &[1, 2, 3, 4])?;
            if args.len() == 1 && matches!(&args[0], HostValue::Array(_) | HostValue::Object(HostObject::SchematicCollection(_))) {
                let source = source_values(&args[0])?; values.borrow_mut().extend(source);
            } else {
                let source = args.iter().map(&parse).collect::<Result<Vec<_>, _>>()?;
                values.borrow_mut().extend(source);
            }
            this()
        }
        "addAll" => {
            let source = if args.len() == 1 && matches!(&args[0], HostValue::Array(_) | HostValue::Object(HostObject::SchematicCollection(_))) { source_values(&args[0])? }
                else if args.len() == 3 && matches!(&args[0], HostValue::Array(_) | HostValue::Object(HostObject::SchematicCollection(_))) {
                    let source = source_values(&args[0])?;
                    let start = index(&args[1], source.len(), true)?;
                    let count = number(&args[2])? as i32;
                    if count < 0 || start + count as usize > source.len() {
                        return Err(error("Seq.addAll start + count must be <= size"));
                    }
                    source[start..start + count as usize].to_vec()
                } else { args.iter().map(&parse).collect::<Result<Vec<_>, _>>()? };
            values.borrow_mut().extend(source); this()
        }
        "addUnique" => {
            arity(args, &[1])?; let value = parse(&args[0])?; let mut items = values.borrow_mut();
            let added = !items.iter().any(|item| equal(item, &value));
            if added { items.push(value); } HostValue::Bool(added)
        }
        "insert" => {
            arity(args, &[2])?; let value = parse(&args[1])?; let mut items = values.borrow_mut();
            let index = index(&args[0], items.len(), true)?; items.insert(index, value); HostValue::Undefined
        }
        "remove" => {
            arity(args, &[1, 2])?;
            if args.len() == 1 && matches!(&args[0], HostValue::Number(_)) {
                let mut items = values.borrow_mut(); let index = index(&args[0], items.len(), false)?;
                present(items.remove(index))
            } else {
                if args.len() == 2 { boolean(&args[1])?; }
                let value = parse(&args[0])?; let mut items = values.borrow_mut();
                let index = items.iter().position(|item| equal(item, &value));
                if let Some(index) = index { items.remove(index); }
                HostValue::Bool(index.is_some())
            }
        }
        "removeRange" => {
            arity(args, &[2])?; let mut items = values.borrow_mut();
            let start = index(&args[0], items.len(), false)?; let end = index(&args[1], items.len(), false)?;
            if start > end { return Err(error("Seq.removeRange start must be <= end")); }
            items.drain(start..=end); HostValue::Undefined
        }
        "clear" => { arity(args, &[0])?; values.borrow_mut().clear(); this() }
        "copy" => {
            arity(args, &[0])?;
            sequence_value(wrap(SchematicSeq::from(values.borrow().clone())))
        }
        "first" | "firstOpt" | "peek" | "pop" => {
            arity(args, &[0])?;
            let value = match name {
                "first" | "firstOpt" => values.borrow().first().cloned(),
                "peek" => values.borrow().last().cloned(),
                _ => values.borrow_mut().pop(),
            };
            match value {
                Some(value) => present(value),
                None if name == "firstOpt" => HostValue::Null,
                None => return Err(error("Array is empty.")),
            }
        }
        "reverse" => { arity(args, &[0])?; values.borrow_mut().reverse(); this() }
        "swap" => {
            arity(args, &[2])?; let mut items = values.borrow_mut();
            let left = index(&args[0], items.len(), false)?; let right = index(&args[1], items.len(), false)?;
            items.swap(left, right); HostValue::Undefined
        }
        "contains" | "indexOf" | "lastIndexOf" => {
            arity(args, &[1, 2])?; if args.len() == 2 { boolean(&args[1])?; }
            let value = parse(&args[0])?; let items = values.borrow();
            let found = if name == "lastIndexOf" { items.iter().rposition(|item| equal(item, &value)) }
                else { items.iter().position(|item| equal(item, &value)) };
            if name == "contains" { HostValue::Bool(found.is_some()) }
            else { HostValue::Number(found.map_or(-1.0, |index| index as f64)) }
        }
        "replace" => {
            arity(args, &[2])?; let from = parse(&args[0])?; let to = parse(&args[1])?;
            let mut items = values.borrow_mut(); let found = items.iter().position(|item| equal(item, &from));
            if let Some(index) = found { items[index] = to; } HostValue::Bool(found.is_some())
        }
        "truncate" => {
            arity(args, &[1])?; let size = number(&args[0])? as i32;
            if size < 0 { return Err(error("Seq.truncate newSize must be >= 0")); }
            values.borrow_mut().truncate(size as usize); HostValue::Undefined
        }
        _ => return Err(error(format!("Seq has no method '{name}'"))),
    })
}

pub fn tile_fields() -> &'static [&'static str] { &["block", "x", "y", "config", "rotation"] }
pub fn tile_methods() -> &'static [&'static str] { &["set", "copy", "equals", "toString"] }
pub fn tile_get(reference: &StileRef, name: &str) -> Result<HostValue, HostError> {
    let tile = reference.borrow();
    Ok(match name {
        "block" => object(HostObject::Content(ContentValue::Block(tile.block.clone()))),
        "x" => HostValue::Number(tile.x as f64),
        "y" => HostValue::Number(tile.y as f64),
        "rotation" => HostValue::Number(tile.rotation as f64),
        "config" => config_value(&tile.config)?,
        _ => return Err(error(format!("Stile has no field '{name}'"))),
    })
}
pub fn tile_set(reference: &StileRef, name: &str, value: HostValue) -> Result<(), HostError> {
    let mut tile = reference.borrow_mut();
    match name {
        "block" => {
            let HostValue::Object(HostObject::Content(ContentValue::Block(block))) = value else {
                return Err(error("Expected Block"));
            };
            tile.block = block;
        }
        "x" => tile.x = number(&value)? as i32 as i16,
        "y" => tile.y = number(&value)? as i32 as i16,
        "rotation" => tile.rotation = number(&value)? as i32 as i8,
        "config" => tile.config = config_arg(&value)?,
        _ => return Err(error(format!("Stile has no field '{name}'"))),
    }
    Ok(())
}
pub fn tile_call(reference: &StileRef, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    Ok(match name {
        "set" => {
            arity(args, &[1])?; let source = tile(&args[0])?;
            if !Rc::ptr_eq(reference, &source) { reference.borrow_mut().set(&source.borrow()); }
            tile_value(reference.clone())
        }
        "copy" => {
            arity(args, &[0])?;
            tile_value(Rc::new(RefCell::new(reference.borrow().copy())))
        }
        "equals" => {
            arity(args, &[1])?;
            HostValue::Bool(matches!(&args[0], HostValue::Object(HostObject::SchematicTile(other)) if Rc::ptr_eq(reference, other)))
        }
        "toString" => { arity(args, &[0])?; HostValue::String(tile_to_string(reference)) }
        _ => return Err(error(format!("Stile has no method '{name}'"))),
    })
}
pub fn tile_to_string(reference: &StileRef) -> String {
    format!("mindustry.game.Schematic$Stile@{:x}", Rc::as_ptr(reference) as usize)
}
