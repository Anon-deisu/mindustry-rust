// Source: core/src/mindustry/game/Rules.java
// Source: arc-core/src/arc/struct/{ObjectSet,ObjectIntMap,ObjectMap,StringMap}.java
//! Rules fields expose the actual shared collection allocation. Replacing a
//! Rules field leaves earlier script receivers attached to their original body.
use super::{
    console_host::{CanonicalRuntime, HostObject, boolean, error, number, object, string},
    script_host::{HostError, HostRuntime, HostValue},
};
use crate::{
    ctype::{ContentRef, ContentValue},
    game::{Rules, rules_collections::{RuleMap, RuleSet}},
};
use std::{collections::HashSet, hash::Hash};
use crate::arc::structs::object_set::JavaHash;
use super::console_rule_iterators::{IteratorKind, RuleIteratorObject};

#[derive(Clone, Debug)]
pub enum RuleCollectionObject {
    Blocks(RuleSet<ContentRef>),
    Units(RuleSet<ContentRef>),
    Content(RuleSet<ContentValue>),
    Flags(RuleSet<String>),
    BlockLimits(RuleMap<ContentRef, i32>),
    Tags(RuleMap<String, String>),
    /// ObjectMap.copy is inherited by StringMap and returns an ObjectMap.
    Strings(RuleMap<String, String>),
}

pub(super) const RULE_COLLECTION_FIELDS: &[&str] = &[
    "bannedBlocks", "bannedUnits", "revealedBlocks", "researched",
    "objectiveFlags", "blockLimits", "tags",
];

pub(super) fn from_rules_field(rules: &Rules, name: &str) -> Option<RuleCollectionObject> {
    Some(match name {
        "bannedBlocks" => RuleCollectionObject::Blocks(rules.banned_blocks.clone()),
        "bannedUnits" => RuleCollectionObject::Units(rules.banned_units.clone()),
        "revealedBlocks" => RuleCollectionObject::Blocks(rules.revealed_blocks.clone()),
        "researched" => RuleCollectionObject::Content(rules.researched.clone()),
        "objectiveFlags" => RuleCollectionObject::Flags(rules.objective_flags.clone()),
        "blockLimits" => RuleCollectionObject::BlockLimits(rules.block_limits.clone()),
        "tags" => RuleCollectionObject::Tags(rules.tags.clone()),
        _ => return None,
    })
}

/// Returns false only for fields outside this module's declared field table.
pub(super) fn set_rules_field(rules: &mut Rules, name: &str, value: &HostValue) -> Result<bool, HostError> {
    if !RULE_COLLECTION_FIELDS.contains(&name) { return Ok(false); }
    let HostValue::Object(HostObject::RuleCollection(value)) = value else {
        return Err(error("Expected a native Rules collection"));
    };
    match (name, value) {
        ("bannedBlocks", RuleCollectionObject::Blocks(v)) => rules.banned_blocks = v.clone(),
        ("bannedUnits", RuleCollectionObject::Units(v)) => rules.banned_units = v.clone(),
        ("revealedBlocks", RuleCollectionObject::Blocks(v)) => rules.revealed_blocks = v.clone(),
        ("researched", RuleCollectionObject::Content(v)) => rules.researched = v.clone(),
        ("objectiveFlags", RuleCollectionObject::Flags(v)) => rules.objective_flags = v.clone(),
        ("blockLimits", RuleCollectionObject::BlockLimits(v)) => rules.block_limits = v.clone(),
        ("tags", RuleCollectionObject::Tags(v)) => rules.tags = v.clone(),
        _ => return Err(error(format!("Collection type does not match Rules.{name}"))),
    }
    Ok(true)
}

fn arity(args: &[HostValue], accepted: &[usize]) -> Result<(), HostError> {
    if accepted.contains(&args.len()) { Ok(()) }
    else { Err(error(format!("Expected argument count {accepted:?}, got {}", args.len()))) }
}
fn int(value: &HostValue) -> Result<i32, HostError> { Ok(number(value)? as i32) }
fn block(value: &HostValue) -> Result<ContentRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Block(v))) => Ok(v.clone()),
        _ => Err(error("Expected Block")),
    }
}
fn unit(value: &HostValue) -> Result<ContentRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Unit(v))) => Ok(v.clone()),
        _ => Err(error("Expected UnitType")),
    }
}
fn content(value: &HostValue) -> Result<ContentValue, HostError> {
    match value {
        HostValue::Object(HostObject::Content(v)) => Ok(v.clone()),
        _ => Err(error("Expected UnlockableContent")),
    }
}
fn text(value: &HostValue) -> Result<String, HostError> { Ok(string(value)?.to_owned()) }
fn wrap(value: RuleCollectionObject) -> HostValue { object(HostObject::RuleCollection(value)) }
fn content_value(value: ContentValue) -> HostValue { object(HostObject::Content(value)) }
fn optional_string(value: Option<String>) -> HostValue { value.map_or(HostValue::Null, HostValue::String) }

#[derive(Eq, PartialEq, Hash)]
enum SetKey { Content(ContentValue), Text(String) }

impl RuleCollectionObject {
    pub fn identity_key(&self) -> String {
        let (kind, id) = match self {
            Self::Blocks(v) | Self::Units(v) => ("set", v.allocation_id()),
            Self::Content(v) => ("set", v.allocation_id()),
            Self::Flags(v) => ("set", v.allocation_id()),
            Self::BlockLimits(v) => ("intmap", v.allocation_id()),
            Self::Tags(v) | Self::Strings(v) => ("stringmap", v.allocation_id()),
        };
        format!("rulescollection:{kind}:{id}")
    }
    pub fn class_name(&self) -> &'static str {
        match self {
            Self::Blocks(_) | Self::Units(_) | Self::Content(_) | Self::Flags(_) => "arc.struct.ObjectSet",
            Self::BlockLimits(_) => "arc.struct.ObjectIntMap",
            Self::Tags(_) => "arc.struct.StringMap",
            Self::Strings(_) => "arc.struct.ObjectMap",
        }
    }
    pub fn fields(&self) -> &'static [&'static str] { &["size"] }
    pub fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Blocks(_) | Self::Units(_) | Self::Content(_) | Self::Flags(_) => &[
                "add", "addAll", "remove", "removeAll", "contains", "get", "first", "clear", "isEmpty", "notEmpty", "any", "copy", "equals", "toString", "iterator", "toSeq", "__emptyCopy", "ensureCapacity", "shrink", "hashCode",
            ],
            Self::BlockLimits(_) => &[
                "put", "putMissing", "putAll", "get", "increment", "remove", "containsKey", "containsValue", "findKey", "clear", "isEmpty", "notEmpty", "copy", "set", "equals", "toString", "iterator", "entries", "keys", "values", "ensureCapacity", "shrink", "hashCode",
            ],
            Self::Tags(_) => &[
                "put", "putMissing", "putAll", "get", "remove", "containsKey", "clear", "isEmpty", "notEmpty", "copy", "set", "merge", "equals", "toString", "getBool", "getInt", "getFloat", "getLong", "iterator", "entries", "keys", "values", "ensureCapacity", "shrink", "hashCode",
            ],
            Self::Strings(_) => &[
                "put", "putMissing", "putAll", "get", "remove", "containsKey", "clear", "isEmpty", "notEmpty", "copy", "set", "merge", "equals", "toString", "iterator", "entries", "keys", "values", "ensureCapacity", "shrink", "hashCode",
            ],
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Blocks(v) | Self::Units(v) => v.borrow().len(),
            Self::Content(v) => v.borrow().len(),
            Self::Flags(v) => v.borrow().len(),
            Self::BlockLimits(v) => v.borrow().len(),
            Self::Tags(v) | Self::Strings(v) => v.borrow().len(),
        }
    }
    pub fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match name {
            "size" => Ok(HostValue::Number(self.len() as f64)),
            _ => Err(error(format!("{} has no field '{name}'", self.class_name()))),
        }
    }
    pub fn set(&self, name: &str, _value: HostValue) -> Result<(), HostError> {
        Err(error(format!("{}.{} is not a writable collection field", self.class_name(), name)))
    }
    fn set_keys(&self) -> Option<HashSet<SetKey>> {
        Some(match self {
            Self::Blocks(v) => v.borrow().iter().cloned().map(ContentValue::Block).map(SetKey::Content).collect(),
            Self::Units(v) => v.borrow().iter().cloned().map(ContentValue::Unit).map(SetKey::Content).collect(),
            Self::Content(v) => v.borrow().iter().cloned().map(SetKey::Content).collect(),
            Self::Flags(v) => v.borrow().iter().cloned().map(SetKey::Text).collect(),
            _ => return None,
        })
    }
    fn equals(&self, other: &HostValue) -> bool {
        let HostValue::Object(HostObject::RuleCollection(other)) = other else { return false; };
        if let (Some(left), Some(right)) = (self.set_keys(), other.set_keys()) { return left == right; }
        match (self, other) {
            (Self::BlockLimits(a), Self::BlockLimits(b)) => *a.borrow() == *b.borrow(),
            (Self::Tags(a) | Self::Strings(a), Self::Tags(b) | Self::Strings(b)) => *a.borrow() == *b.borrow(),
            _ => false,
        }
    }
    pub(super) fn call(&self, runtime: &mut CanonicalRuntime<'_>, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        if matches!(name, "iterator" | "entries" | "keys" | "values") {
            arity(args, &[0])?;
            let is_set = matches!(self, Self::Blocks(_) | Self::Units(_) | Self::Content(_) | Self::Flags(_));
            let kind = match name { "iterator" if is_set => IteratorKind::Set, "iterator" | "entries" if !is_set => IteratorKind::Entries, "keys" if !is_set => IteratorKind::Keys, "values" if !is_set => IteratorKind::Values, _ => return Err(error("ObjectSet has no map view")) };
            return Ok(object(HostObject::RuleIterator(RuleIteratorObject::new(self.clone(), kind))));
        }
        if name == "toSeq" && matches!(self, Self::Blocks(_) | Self::Units(_) | Self::Content(_) | Self::Flags(_)) {
            arity(args, &[0])?;
            return RuleIteratorObject::new(self.clone(), IteratorKind::Set).call(runtime, "toSeq", &[]);
        }
        if name == "__emptyCopy" {
            arity(args, &[0])?;
            return Ok(wrap(match self { Self::Blocks(_) => Self::Blocks(RuleSet::new()), Self::Units(_) => Self::Units(RuleSet::new()), Self::Content(_) => Self::Content(RuleSet::new()), Self::Flags(_) => Self::Flags(RuleSet::new()), _ => return Err(error("Expected ObjectSet")) }));
        }
        if matches!(name, "ensureCapacity" | "shrink") {
            arity(args, &[1])?; let size = int(&args[0])?;
            macro_rules! resize { ($body:expr) => {{ let mut v = $body.borrow_mut(); if name == "ensureCapacity" { v.ensure_capacity(size); } else { v.shrink(size); } }}; }
            match self { Self::Blocks(v) | Self::Units(v) => resize!(v), Self::Content(v) => resize!(v), Self::Flags(v) => resize!(v), Self::BlockLimits(v) => resize!(v), Self::Tags(v) | Self::Strings(v) => resize!(v) }
            return Ok(HostValue::Undefined);
        }
        if name == "clear" && args.len() == 1 {
            let size=int(&args[0])?;
            match self { Self::Blocks(v) | Self::Units(v) => v.borrow_mut().clear_with_capacity(size), Self::Content(v) => v.borrow_mut().clear_with_capacity(size), Self::Flags(v) => v.borrow_mut().clear_with_capacity(size), Self::BlockLimits(v) => v.borrow_mut().clear_with_capacity(size), Self::Tags(v) | Self::Strings(v) => v.borrow_mut().clear_with_capacity(size) }
            return Ok(HostValue::Undefined);
        }
        if name == "hashCode" {
            arity(args, &[0])?;
            let hash=match self { Self::Blocks(v) | Self::Units(v) => v.borrow().hash_code(), Self::Content(v) => v.borrow().hash_code(), Self::Flags(v) => v.borrow().hash_code(), Self::BlockLimits(v) => v.borrow().iter().fold(v.len() as i32, |h,(k,v)| h.wrapping_add(k.java_hash_code()).wrapping_add(*v)), Self::Tags(v) | Self::Strings(v) => v.borrow().iter().fold(v.len() as i32, |h,(k,v)| h.wrapping_add(k.java_hash_code()).wrapping_add(v.java_hash_code())) };
            return Ok(HostValue::Number(hash as f64));
        }
        if name == "addAll" {
            arity(args, &[1])?;
            let HostValue::Object(HostObject::RuleCollection(source))=&args[0] else { return Err(error("Expected ObjectSet")); };
            match (self,source) { (Self::Blocks(a),Self::Blocks(b)) | (Self::Units(a),Self::Units(b)) => add_set(a,b), (Self::Content(a),Self::Content(b)) => add_set(a,b), (Self::Flags(a),Self::Flags(b)) => add_set(a,b), _ => return Err(error("ObjectSet element type differs")) }
            return Ok(HostValue::Undefined);
        }
        if name == "toString" {
            arity(args, &[0, 1, 2])?;
            let separator = if args.is_empty() { ", " } else { string(&args[0])? };
            let braces = if args.len() == 2 { boolean(&args[1])? } else { args.is_empty() };
            if args.len() == 2 && !matches!(self, Self::Tags(_) | Self::Strings(_)) {
                return Err(error("Only ObjectMap.toString accepts a braces argument"));
            }
            return Ok(HostValue::String(self.display_string(runtime, separator, braces)?));
        }
        if name == "equals" { arity(args, &[1])?; return Ok(HostValue::Bool(self.equals(&args[0]))); }
        if name == "isEmpty" || name == "notEmpty" || name == "any" {
            arity(args, &[0])?;
            return Ok(HostValue::Bool(if name == "isEmpty" { self.len() == 0 } else { self.len() != 0 }));
        }
        match self {
            Self::Blocks(v) => set_call(v, name, args, block, |v| content_value(ContentValue::Block(v)), Self::Blocks),
            Self::Units(v) => set_call(v, name, args, unit, |v| content_value(ContentValue::Unit(v)), Self::Units),
            Self::Content(v) => set_call(v, name, args, content, content_value, Self::Content),
            Self::Flags(v) => set_call(v, name, args, text, HostValue::String, Self::Flags),
            Self::BlockLimits(v) => self.int_map_call(v, name, args),
            Self::Tags(v) | Self::Strings(v) => self.string_map_call(v, name, args),
        }
    }
    fn int_map_call(&self, values: &RuleMap<ContentRef, i32>, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match name {
            "get" => {
                arity(args, &[1, 2])?;
                let default = if args.len() == 2 { int(&args[1])? } else { 0 };
                let value = if matches!(args[0], HostValue::Null) { default }
                    else { values.borrow().get(&block(&args[0])?).copied().unwrap_or(default) };
                HostValue::Number(value as f64)
            }
            "put" | "putMissing" => {
                arity(args, &[2, 3])?;
                let key = block(&args[0])?; let value = int(&args[1])?;
                let default = if args.len() == 3 { int(&args[2])? } else { 0 };
                let mut map = values.borrow_mut(); let previous = map.get(&key).copied();
                if name == "put" || previous.is_none() { map.insert(key, value); }
                if args.len() == 3 { HostValue::Number(previous.unwrap_or(default) as f64) } else { HostValue::Undefined }
            }
            "increment" => {
                arity(args, &[1, 2, 3])?;
                let key = block(&args[0])?;
                let (default, amount) = match args.len() { 1 => (0, 1), 2 => (0, int(&args[1])?), _ => (int(&args[1])?, int(&args[2])?) };
                let mut map = values.borrow_mut(); let previous = map.get(&key).copied().unwrap_or(default);
                map.insert(key, previous.wrapping_add(amount)); HostValue::Number(previous as f64)
            }
            "remove" => {
                arity(args, &[1, 2])?;
                let key = block(&args[0])?; let default = if args.len() == 2 { int(&args[1])? } else { 0 };
                HostValue::Number(values.borrow_mut().remove(&key).unwrap_or(default) as f64)
            }
            "containsKey" => { arity(args, &[1])?; HostValue::Bool(values.borrow().contains_key(&block(&args[0])?)) }
            "containsValue" => { arity(args, &[1])?; let value = int(&args[0])?; HostValue::Bool(values.borrow().values().any(|v| *v == value)) }
            "findKey" => {
                arity(args, &[1])?; let value = int(&args[0])?;
                values.borrow().iter().find(|(_, v)| **v == value).map_or(HostValue::Null, |(key, _)| content_value(ContentValue::Block(key.clone())))
            }
            "clear" => { arity(args, &[0])?; values.borrow_mut().clear(); HostValue::Undefined }
            "copy" => { arity(args, &[0])?; wrap(Self::BlockLimits(RuleMap::from(values.borrow().clone()))) }
            "set" | "putAll" => {
                arity(args, &[1])?;
                let HostValue::Object(HostObject::RuleCollection(Self::BlockLimits(source))) = &args[0] else { return Err(error("Expected ObjectIntMap<Block>")); };
                if name == "set" { values.borrow_mut().clear(); }
                // Borrow separately: set(this) clears the source, like Arc.
                let entries = source.borrow().clone(); values.borrow_mut().extend(entries); HostValue::Undefined
            }
            _ => return Err(error(format!("ObjectIntMap has no method '{name}'"))),
        })
    }
    fn string_map_call(&self, values: &RuleMap<String, String>, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match name {
            "get" => {
                arity(args, &[1, 2])?;
                let default = if args.len() == 2 { match &args[1] { HostValue::Null => None, value => Some(text(value)?) } } else { None };
                let value = if matches!(args[0], HostValue::Null) && args.len() == 2 { default }
                    else { values.borrow().get(string(&args[0])?).cloned().or(default) };
                optional_string(value)
            }
            "put" | "putMissing" => {
                arity(args, &[2])?; let key = text(&args[0])?; let value = text(&args[1])?;
                let mut map = values.borrow_mut(); let previous = map.get(&key).cloned();
                if name == "put" || previous.is_none() { map.insert(key, value); }
                optional_string(previous)
            }
            "remove" => { arity(args, &[1])?; optional_string(values.borrow_mut().remove(string(&args[0])?)) }
            "containsKey" => { arity(args, &[1])?; HostValue::Bool(values.borrow().contains_key(string(&args[0])?)) }
            "clear" => { arity(args, &[0])?; values.borrow_mut().clear(); HostValue::Undefined }
            "copy" => { arity(args, &[0])?; wrap(Self::Strings(RuleMap::from(values.borrow().clone()))) }
            "putAll" | "merge" | "set" => {
                arity(args, &[1])?;
                let HostValue::Object(HostObject::RuleCollection(Self::Tags(source) | Self::Strings(source))) = &args[0] else { return Err(error("Expected ObjectMap<String,String>")); };
                if name == "set" { values.borrow_mut().clear(); }
                let entries = source.borrow().clone(); values.borrow_mut().extend(entries);
                if name == "merge" { wrap(self.clone()) } else { HostValue::Undefined }
            }
            "getBool" if matches!(self, Self::Tags(_)) => {
                arity(args, &[1])?; HostValue::Bool(values.borrow().get(string(&args[0])?).is_some_and(|v| v == "true"))
            }
            "getInt" | "getFloat" | "getLong" if matches!(self, Self::Tags(_)) => {
                arity(args, &[1, 2])?;
                let default = if args.len() == 2 { number(&args[1])? } else { 0.0 };
                let map = values.borrow(); let raw = map.get(string(&args[0])?).map(String::as_str).unwrap_or("");
                HostValue::Number(match name {
                    "getInt" => crate::arc::util::strings::parse_int(raw, default as i32) as f64,
                    "getLong" => crate::arc::util::strings::parse_long(raw, default as i64) as f64,
                    _ => crate::arc::util::strings::parse_float(raw, default as f32) as f64,
                })
            }
            _ => return Err(error(format!("{} has no method '{name}'", self.class_name()))),
        })
    }
    pub(super) fn display_string(&self, runtime: &mut CanonicalRuntime<'_>, separator: &str, braces: bool) -> Result<String, HostError> {
        let content_string = |runtime: &mut CanonicalRuntime<'_>, value| -> Result<String, HostError> {
            match runtime.call(&HostObject::Content(value), "toString", &[])? {
                HostValue::String(value) => Ok(value),
                _ => unreachable!(),
            }
        };
        let parts: Vec<String> = match self {
            Self::Blocks(v) => v.borrow().iter().map(|v| content_string(runtime, ContentValue::Block(v.clone()))).collect::<Result<_,_>>()?,
            Self::Units(v) => v.borrow().iter().map(|v| content_string(runtime, ContentValue::Unit(v.clone()))).collect::<Result<_,_>>()?,
            Self::Content(v) => v.borrow().iter().map(|v| content_string(runtime, v.clone())).collect::<Result<_,_>>()?,
            Self::Flags(v) => v.borrow().iter().cloned().collect(),
            Self::BlockLimits(v) => v.borrow().iter().map(|(k,v)| Ok(format!("{}={v}", content_string(runtime, ContentValue::Block(k.clone()))?))).collect::<Result<_,HostError>>()?,
            Self::Tags(v) | Self::Strings(v) => v.borrow().iter().map(|(k,v)| format!("{k}={v}")).collect(),
        };
        let joined = parts.join(separator);
        Ok(if braces { format!("{{{joined}}}") } else { joined })
    }
}

fn set_call<T: Clone + Eq + Hash + JavaHash>(
    values: &RuleSet<T>, name: &str, args: &[HostValue],
    convert: impl Fn(&HostValue) -> Result<T, HostError>,
    result: impl Fn(T) -> HostValue,
    copy: impl Fn(RuleSet<T>) -> RuleCollectionObject,
) -> Result<HostValue, HostError> {
    Ok(match name {
        "add" => { arity(args, &[1])?; HostValue::Bool(if matches!(args[0], HostValue::Null) { false } else { values.borrow_mut().insert(convert(&args[0])?) }) }
        "remove" => { arity(args, &[1])?; HostValue::Bool(values.borrow_mut().remove(&convert(&args[0])?)) }
        "contains" => { arity(args, &[1])?; HostValue::Bool(values.borrow().contains(&convert(&args[0])?)) }
        "get" => { arity(args, &[1])?; values.borrow().get(&convert(&args[0])?).cloned().map_or(HostValue::Null, result) }
        "first" => {
            arity(args, &[0])?;
            result(values.borrow().iter().next().cloned().ok_or_else(|| error("ObjectSet is empty."))?)
        }
        "clear" => { arity(args, &[0])?; values.borrow_mut().clear(); HostValue::Undefined }
        "copy" => { arity(args, &[0])?; wrap(copy(values.copy())) }
        _ => return Err(error(format!("ObjectSet has no method '{name}'"))),
    })
}

fn add_set<T: Clone + Eq + JavaHash>(target: &RuleSet<T>, source: &RuleSet<T>) {
    target.ensure_capacity(source.len() as i32);
    let length=source.borrow().table_capacity();
    for index in 0..length {
        let key=source.borrow().key_at(index).cloned();
        if let Some(key)=key { target.insert(key); }
    }
}
