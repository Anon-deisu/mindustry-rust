// Source: core/src/mindustry/game/SectorInfo.java (ExportStat and statistic maps)
// Source: arc-core/src/arc/struct/ObjectMap.java (map, cached cursors, Entry)
//! Hosts retain the actual statistic object and Arc table. A cursor borrows
//! its table only for one native operation; script callbacks run after return.
use crate::{
    arc::util::floating_decimal::float_to_java_string,
    ctype::ContentValue,
    game::{ExportStatRef, SectorStatMap, rules_collections::RuleMapCursorRef},
    modding::{
        console_host::{CanonicalRuntime, HostObject, boolean, error, number, object, string},
        console_sector_children::SectorChildObject,
        script_host::{HostError, HostRuntime, HostValue},
    },
    type_::ItemRef,
};
use std::{cell::RefCell, rc::Rc};

type StatEntry = Rc<RefCell<(Option<ItemRef>, Option<ExportStatRef>)>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CursorKind { Entries, Keys, Values }

#[derive(Clone, Debug)]
pub struct SectorStatsIterator {
    map: SectorStatMap,
    cursor: RuleMapCursorRef<ItemRef, ExportStatRef>,
    kind: CursorKind,
}

#[derive(Clone, Debug)]
pub enum SectorStatsObject {
    Stat(ExportStatRef),
    Map(SectorStatMap),
    Cursor(SectorStatsIterator),
    Entry(StatEntry),
}

fn host(value: SectorStatsObject) -> HostValue {
    object(HostObject::SectorChild(SectorChildObject::Stats(value)))
}

fn item(value: &HostValue) -> Result<ItemRef, HostError> {
    match value {
        HostValue::Object(HostObject::Content(ContentValue::Item(value))) => Ok(value.clone()),
        _ => Err(error("Expected Item")),
    }
}

fn stat(value: &HostValue) -> Result<ExportStatRef, HostError> {
    match value {
        HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(SectorStatsObject::Stat(value)))) => Ok(value.clone()),
        _ => Err(error("Expected non-null ExportStat")),
    }
}

fn map(value: &HostValue) -> Result<SectorStatMap, HostError> {
    match value {
        HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(SectorStatsObject::Map(value)))) => Ok(value.clone()),
        _ => Err(error("Expected Item-to-ExportStat ObjectMap")),
    }
}

fn item_value(value: Option<ItemRef>) -> HostValue {
    value.map_or(HostValue::Null, |value| object(HostObject::Content(ContentValue::Item(value))))
}

fn stat_value(value: Option<ExportStatRef>) -> HostValue {
    value.map_or(HostValue::Null, |value| host(SectorStatsObject::Stat(value)))
}

impl SectorStatsObject {
    pub(in crate::modding) fn identity_key(&self) -> String {
        match self {
            Self::Stat(value) => format!("exportstat:{}", value.allocation_id()),
            Self::Map(value) => format!("sectormap:{}", value.allocation_id()),
            Self::Cursor(value) => format!("sectorstatcursor:{}", Rc::as_ptr(&value.cursor) as usize),
            Self::Entry(value) => format!("sectorstatentry:{}", Rc::as_ptr(value) as usize),
        }
    }

    pub(in crate::modding) fn class_name(&self) -> &'static str {
        match self {
            Self::Stat(_) => "mindustry.game.SectorInfo$ExportStat",
            Self::Map(_) => "arc.struct.ObjectMap",
            Self::Cursor(value) => match value.kind {
                CursorKind::Entries => "arc.struct.ObjectMap$Entries",
                CursorKind::Keys => "arc.struct.ObjectMap$Keys",
                CursorKind::Values => "arc.struct.ObjectMap$Values",
            },
            Self::Entry(_) => "arc.struct.ObjectMap$Entry",
        }
    }

    pub(in crate::modding) fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::Stat(_) => &["counter", "loaded", "mean"],
            Self::Map(_) => &["size"],
            Self::Cursor(_) => &[],
            Self::Entry(_) => &["key", "value"],
        }
    }

    pub(in crate::modding) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Stat(_) | Self::Entry(_) => &["equals", "toString"],
            Self::Map(_) => &[
                "get", "put", "putAll", "remove", "containsKey", "containsValue", "findKey",
                "clear", "isEmpty", "notEmpty", "copy", "entries", "keys", "values", "iterator",
                "ensureCapacity", "shrink", "equals", "toString",
            ],
            Self::Cursor(value) if value.kind == CursorKind::Entries => &[
                "hasNext", "next", "remove", "reset", "iterator",
            ],
            Self::Cursor(_) => &["hasNext", "next", "remove", "reset", "iterator", "toSeq"],
        }
    }

    pub(in crate::modding) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match self {
            Self::Stat(value) => {
                let value = value.borrow();
                match name {
                    "counter" => Ok(HostValue::Number(value.counter as f64)),
                    "loaded" => Ok(HostValue::Bool(value.loaded)),
                    "mean" => Ok(HostValue::Number(value.mean as f64)),
                    _ => Err(error(format!("ExportStat has no field '{name}'"))),
                }
            }
            Self::Map(value) if name == "size" => Ok(HostValue::Number(value.len() as f64)),
            Self::Entry(value) => {
                let value = value.borrow();
                match name {
                    "key" => Ok(item_value(value.0.clone())),
                    "value" => Ok(stat_value(value.1.clone())),
                    _ => Err(error(format!("Entry has no field '{name}'"))),
                }
            }
            _ => Err(error(format!("{} has no field '{name}'", self.class_name()))),
        }
    }

    pub(in crate::modding) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match self {
            Self::Stat(reference) => {
                let mut stat = reference.borrow_mut();
                match name {
                    "counter" => stat.counter = number(&value)? as f32,
                    "loaded" => stat.loaded = boolean(&value)?,
                    "mean" => stat.mean = number(&value)? as f32,
                    _ => return Err(error(format!("ExportStat has no field '{name}'"))),
                }
            }
            Self::Entry(reference) => match name {
                "key" => reference.borrow_mut().0 = match value {
                    HostValue::Null => None,
                    value => Some(item(&value)?),
                },
                "value" => reference.borrow_mut().1 = match value {
                    HostValue::Null => None,
                    value => Some(stat(&value)?),
                },
                _ => return Err(error(format!("Entry has no field '{name}'"))),
            },
            _ => return Err(error(format!("{}.{} assignment is not bound", self.class_name(), name))),
        }
        Ok(())
    }

    pub(in crate::modding) fn call(
        &self, runtime: &mut CanonicalRuntime<'_>, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        match self {
            Self::Map(value) => map_call(value, runtime, name, args),
            Self::Cursor(value) => value.call(runtime, name, args),
            Self::Stat(value) => match (name, args) {
                ("equals", [other]) => Ok(HostValue::Bool(matches!(other,
                    HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(Self::Stat(other))))
                        if value.ptr_eq(other)))),
                ("toString", []) => Ok(HostValue::String(float_to_java_string(value.borrow().mean))),
                _ => Err(error(format!("No ExportStat.{name} overload for {} arguments", args.len()))),
            },
            Self::Entry(value) => match (name, args) {
                ("equals", [other]) => Ok(HostValue::Bool(matches!(other,
                    HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(Self::Entry(other))))
                        if Rc::ptr_eq(value, other)))),
                ("toString", []) => Ok(HostValue::String(self.display_string(runtime))),
                _ => Err(error(format!("No Entry.{name} overload for {} arguments", args.len()))),
            },
        }
    }

    pub(in crate::modding) fn display_string(&self, _runtime: &CanonicalRuntime<'_>) -> String {
        match self {
            Self::Stat(value) => float_to_java_string(value.borrow().mean),
            Self::Map(value) => map_string(value, ", ", true),
            Self::Cursor(value) => format!("{}@{:x}", self.class_name(), Rc::as_ptr(&value.cursor) as usize),
            Self::Entry(value) => {
                let value = value.borrow();
                format!("{}={}",
                    value.0.as_ref().map_or("null", |key| key.declared_name()),
                    value.1.as_ref().map_or_else(|| "null".to_owned(), |value| float_to_java_string(value.borrow().mean)))
            }
        }
    }
}

fn map_call(
    value: &SectorStatMap, _runtime: &mut CanonicalRuntime<'_>, name: &str, args: &[HostValue],
) -> Result<HostValue, HostError> {
    Ok(match (name, args) {
        ("get", [key]) => stat_value(value.borrow().get(&item(key)?).cloned()),
        ("get", [key, default]) => {
            let result = value.borrow().get(&item(key)?).cloned();
            match result {
                Some(result) => host(SectorStatsObject::Stat(result)),
                None => match default {
                    HostValue::Null => HostValue::Null,
                    value => host(SectorStatsObject::Stat(stat(value)?)),
                },
            }
        }
        ("put", [key, new]) => stat_value(value.insert(item(key)?, stat(new)?)),
        ("putAll", [source]) => {
            let source = map(source)?;
            let source_size = source.len();
            value.borrow_mut().ensure_capacity(source_size as i32);
            if !value.ptr_eq(&source) {
                // Native putAll performs no callback. Both maps retain their
                // original tables; copied entries keep the same Stat objects.
                let source = source.borrow();
                let mut target = value.borrow_mut();
                for (key, stat) in source.iter() { target.insert(key.clone(), stat.clone()); }
            }
            HostValue::Undefined
        }
        ("remove", [key]) => stat_value(value.remove(&item(key)?)),
        ("containsKey", [key]) => HostValue::Bool(value.contains_key(&item(key)?)),
        ("containsValue", [probe, identity]) => {
            boolean(identity)?;
            let probe = match probe { HostValue::Null => None, probe => Some(stat(probe)?) };
            HostValue::Bool(probe.is_some_and(|probe| value.borrow().values().any(|entry| entry.ptr_eq(&probe))))
        }
        ("findKey", [probe, identity]) => {
            boolean(identity)?;
            let probe = match probe { HostValue::Null => None, probe => Some(stat(probe)?) };
            let found = probe.and_then(|probe| value.borrow().iter()
                .filter(|(_, entry)| entry.ptr_eq(&probe)).map(|(key, _)| key.clone()).last());
            item_value(found)
        }
        ("clear", []) => { value.clear(); HostValue::Undefined }
        ("clear", [capacity]) => {
            value.borrow_mut().clear_with_capacity(number(capacity)? as i32);
            HostValue::Undefined
        }
        ("isEmpty", []) => HostValue::Bool(value.is_empty()),
        ("notEmpty", []) => HostValue::Bool(!value.is_empty()),
        ("copy", []) => host(SectorStatsObject::Map(SectorStatMap::from(value.borrow().clone()))),
        ("iterator" | "entries", []) => host(SectorStatsObject::Cursor(SectorStatsIterator::new(value.clone(), CursorKind::Entries))),
        ("keys", []) => host(SectorStatsObject::Cursor(SectorStatsIterator::new(value.clone(), CursorKind::Keys))),
        ("values", []) => host(SectorStatsObject::Cursor(SectorStatsIterator::new(value.clone(), CursorKind::Values))),
        ("ensureCapacity", [capacity]) => {
            value.borrow_mut().ensure_capacity(number(capacity)? as i32);
            HostValue::Undefined
        }
        ("shrink", [capacity]) => {
            value.borrow_mut().shrink(number(capacity)? as i32);
            HostValue::Undefined
        }
        ("equals", [other]) => {
            let equal = match other {
                HostValue::Object(HostObject::SectorChild(SectorChildObject::Stats(SectorStatsObject::Map(other)))) => {
                    value.ptr_eq(other) || *value.borrow() == *other.borrow()
                }
                _ => false,
            };
            HostValue::Bool(equal)
        }
        ("toString", []) => HostValue::String(map_string(value, ", ", true)),
        ("toString", [separator]) => HostValue::String(map_string(value, string(separator)?, false)),
        ("toString", [separator, braces]) => HostValue::String(map_string(value, string(separator)?, boolean(braces)?)),
        _ => return Err(error(format!("No statistic ObjectMap.{name} overload for {} arguments", args.len()))),
    })
}

fn map_string(value: &SectorStatMap, separator: &str, braces: bool) -> String {
    // ObjectMap.toString visits occupied backing slots in descending order.
    // This local formatting allocation is not a retained map or iterator.
    let mut parts = value.borrow().iter().map(|(key, stat)| {
        format!("{}={}", key.declared_name(), float_to_java_string(stat.borrow().mean))
    }).collect::<Vec<_>>();
    parts.reverse();
    let joined = parts.join(separator);
    if braces { format!("{{{joined}}}") } else { joined }
}

impl SectorStatsIterator {
    fn new(map: SectorStatMap, kind: CursorKind) -> Self {
        let index = match kind { CursorKind::Entries => 0, CursorKind::Keys => 1, CursorKind::Values => 2 };
        let cursor = map.iterator_cursor(index);
        Self { map, cursor, kind }
    }

    fn has_next(&self) -> Result<bool, HostError> {
        let cursor = self.cursor.borrow();
        if !cursor.position.valid { return Err(error("#iterator() cannot be used nested.")); }
        Ok(cursor.position.has_next)
    }

    fn next(&self) -> Result<HostValue, HostError> {
        let mut cursor = self.cursor.borrow_mut();
        if !cursor.position.has_next { return Err(error("NoSuchElementException")); }
        if !cursor.position.valid { return Err(error("#iterator() cannot be used nested.")); }
        self.map.cursor_next(&mut cursor);
        let entry = cursor.entry.clone();
        drop(cursor);
        let (key, value) = {
            let body = entry.borrow();
            (body.0.clone(), body.1.clone())
        };
        Ok(match self.kind {
            CursorKind::Entries => host(SectorStatsObject::Entry(entry)),
            CursorKind::Keys => item_value(key),
            CursorKind::Values => stat_value(value),
        })
    }

    fn call(&self, runtime: &mut CanonicalRuntime<'_>, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("hasNext", []) => HostValue::Bool(self.has_next()?),
            ("next", []) => self.next()?,
            ("remove", []) => {
                let mut cursor = self.cursor.borrow_mut();
                if cursor.position.current_index < 0 { return Err(error("next must be called before remove.")); }
                self.map.cursor_remove(&mut cursor);
                HostValue::Undefined
            }
            ("reset", []) => {
                self.map.cursor_reset(&mut self.cursor.borrow_mut());
                HostValue::Undefined
            }
            ("iterator", []) => host(SectorStatsObject::Cursor(self.clone())),
            ("toSeq", []) if self.kind != CursorKind::Entries => {
                let sequence = HostObject::RuleSequence(crate::modding::console_rule_iterators::RuleSequenceObject::new());
                while self.has_next()? { runtime.call(&sequence, "add", &[self.next()?])?; }
                object(sequence)
            }
            ("toSeq", [HostValue::Object(sequence)]) if self.kind != CursorKind::Entries => {
                while self.has_next()? { runtime.call(sequence, "add", &[self.next()?])?; }
                object(sequence.clone())
            }
            _ => return Err(error(format!("No statistic map cursor.{name} overload for {} arguments", args.len()))),
        })
    }
}
