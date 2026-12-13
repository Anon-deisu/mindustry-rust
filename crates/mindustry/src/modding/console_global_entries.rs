// Source: core/src/mindustry/logic/GlobalVars.java (VarEntry/getEntries)
// Source: arc-core/src/arc/struct/Seq.java (ordered entries and SeqIterable)
use super::{
    console_host::{HostObject, boolean, error, number, object, string},
    script_host::{HostError, HostValue},
};
use crate::logic::global_vars::{VarEntriesRef, VarEntry, VarEntryRef};
use std::{cell::RefCell, rc::{Rc, Weak}};

#[derive(Clone, Debug)]
pub enum EntryObject {
    EntryClass,
    Entry(VarEntryRef),
    Entries(VarEntriesRef),
    Iterator(EntryIterator),
}

#[derive(Clone, Debug)]
pub struct EntryIterator {
    entries: VarEntriesRef,
    cursor: Rc<RefCell<Cursor>>,
}

#[derive(Debug)]
struct Cursor {
    index: i32,
    done: bool,
}

struct Iterators {
    entries: Weak<RefCell<Vec<Option<VarEntryRef>>>>,
    slots: [Rc<RefCell<Cursor>>; 2],
}

thread_local! {
    // The sequence is weak; cached cursors do not retain it. This mirrors its
    // two persistent SeqIterable cursors without making an Rc ownership cycle.
    static ITERATORS: RefCell<Vec<Iterators>> = const { RefCell::new(Vec::new()) };
}

fn value(entry: Option<VarEntryRef>) -> HostValue {
    match entry {
        Some(entry) => object(HostObject::LogicEntries(EntryObject::Entry(entry))),
        None => HostValue::Null,
    }
}

fn entry(value: &HostValue) -> Result<Option<VarEntryRef>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::LogicEntries(EntryObject::Entry(entry))) => Ok(Some(entry.clone())),
        _ => Err(error("Expected GlobalVars.VarEntry or null")),
    }
}

fn nullable_string(value: &HostValue) -> Result<Option<String>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        _ => Ok(Some(string(value)?.to_owned())),
    }
}

fn string_value(value: Option<String>) -> HostValue {
    value.map_or(HostValue::Null, HostValue::String)
}

fn same(a: &Option<VarEntryRef>, b: &Option<VarEntryRef>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn index(value: &HostValue, length: usize, insert: bool) -> Result<usize, HostError> {
    let index = number(value)? as i32;
    if index < 0 || index as usize > length || (!insert && index as usize == length) {
        Err(error(format!("IndexOutOfBoundsException: {index}, size: {length}")))
    } else {
        Ok(index as usize)
    }
}

fn source(value: &HostValue) -> Result<Vec<Option<VarEntryRef>>, HostError> {
    match value {
        HostValue::Array(values) => values.iter().map(entry).collect(),
        HostValue::Object(HostObject::LogicEntries(EntryObject::Entries(values))) => Ok(values.borrow().clone()),
        _ => Err(error("Expected VarEntry sequence or array")),
    }
}

impl EntryIterator {
    fn new(entries: &VarEntriesRef) -> Self {
        ITERATORS.with(|registry| {
            let mut registry = registry.borrow_mut();
            registry.retain(|pool| pool.entries.strong_count() > 0);
            let position = registry.iter().position(|pool| pool.entries.ptr_eq(&Rc::downgrade(entries)));
            let position = match position {
                Some(position) => position,
                None => {
                    registry.push(Iterators {
                        entries: Rc::downgrade(entries),
                        slots: std::array::from_fn(|_| Rc::new(RefCell::new(Cursor { index: 0, done: true }))),
                    });
                    registry.len() - 1
                }
            };
            for cursor in &registry[position].slots {
                if cursor.borrow().done {
                    { let mut cursor = cursor.borrow_mut(); cursor.index = 0; cursor.done = false; }
                    return Self { entries: entries.clone(), cursor: cursor.clone() };
                }
            }
            // Third and deeper nested iterators are not installed in either slot.
            Self { entries: entries.clone(), cursor: Rc::new(RefCell::new(Cursor { index: 0, done: true })) }
        })
    }

    fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("hasNext", []) => {
                let mut cursor = self.cursor.borrow_mut();
                let has_next = cursor.index < self.entries.borrow().len() as i32;
                if !has_next { cursor.done = true; }
                HostValue::Bool(has_next)
            }
            ("next", []) => {
                let mut cursor = self.cursor.borrow_mut();
                if cursor.index >= self.entries.borrow().len() as i32 {
                    return Err(error(format!("NoSuchElementException: {}", cursor.index)));
                }
                if cursor.index < 0 { return Err(error(format!("ArrayIndexOutOfBoundsException: {}", cursor.index))); }
                let result = self.entries.borrow()[cursor.index as usize].clone();
                cursor.index += 1;
                value(result)
            }
            ("remove", []) => {
                let mut cursor = self.cursor.borrow_mut();
                cursor.index -= 1;
                let index = index(&HostValue::Number(cursor.index as f64), self.entries.borrow().len(), false)?;
                self.entries.borrow_mut().remove(index);
                HostValue::Undefined
            }
            _ => return Err(error(format!("No VarEntry iterator.{name} overload for {} arguments", args.len()))),
        })
    }
}

impl EntryObject {
    pub(super) fn identity_key(&self) -> String {
        match self {
            Self::EntryClass => "globalvar-entry-class".to_owned(),
            Self::Entry(value) => format!("globalvar-entry:{}", Rc::as_ptr(value) as usize),
            Self::Entries(value) => format!("globalvar-entries:{}", Rc::as_ptr(value) as usize),
            Self::Iterator(value) => format!("globalvar-iterator:{}", Rc::as_ptr(&value.cursor) as usize),
        }
    }

    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Self::EntryClass | Self::Entry(_) => "mindustry.logic.GlobalVars.VarEntry",
            Self::Entries(_) => "arc.struct.Seq",
            Self::Iterator(_) => "arc.struct.Seq$SeqIterable$SeqIterator",
        }
    }

    pub(super) fn fields(&self) -> &'static [&'static str] {
        match self {
            Self::Entry(_) => &["name", "description", "icon", "privileged"],
            Self::Entries(_) => &["size"],
            _ => &[],
        }
    }

    pub(super) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::EntryClass => &["<init>"],
            Self::Entry(_) => &["equals", "hashCode", "toString"],
            Self::Entries(_) => &[
                "get", "set", "add", "addAll", "insert", "remove", "clear", "isEmpty", "any",
                "contains", "indexOf", "lastIndexOf", "first", "firstOpt", "peek", "pop",
                "copy", "iterator", "equals", "hashCode", "toString", "__references",
            ],
            Self::Iterator(_) => &["hasNext", "next", "remove", "equals", "hashCode", "toString"],
        }
    }

    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match self {
            Self::Entry(entry) => {
                let entry = entry.borrow();
                Ok(match name {
                    "name" => string_value(entry.name.clone()),
                    "description" => string_value(entry.description.clone()),
                    "icon" => string_value(entry.icon.clone()),
                    "privileged" => HostValue::Bool(entry.privileged),
                    _ => return Err(error(format!("VarEntry has no field '{name}'"))),
                })
            }
            Self::Entries(entries) if name == "size" => Ok(HostValue::Number(entries.borrow().len() as f64)),
            _ => Err(error(format!("{} has no field '{name}'", self.class_name()))),
        }
    }

    pub(super) fn set(&self, name: &str, value: HostValue) -> Result<(), HostError> {
        match self {
            Self::Entry(entry) => {
                match name {
                    "name" => entry.borrow_mut().name = nullable_string(&value)?,
                    "description" => entry.borrow_mut().description = nullable_string(&value)?,
                    "icon" => entry.borrow_mut().icon = nullable_string(&value)?,
                    "privileged" => entry.borrow_mut().privileged = boolean(&value)?,
                    _ => return Err(error(format!("VarEntry has no field '{name}'"))),
                }
                Ok(())
            }
            _ => Err(error(format!("{}.{name} is not writable on this receiver", self.class_name()))),
        }
    }

    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        if name == "equals" && args.len() == 1 {
            let equal = match (self, &args[0]) {
                (Self::Entries(a), HostValue::Object(HostObject::LogicEntries(Self::Entries(b)))) => {
                    let a = a.borrow(); let b = b.borrow();
                    a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| same(a, b))
                }
                (_, HostValue::Object(HostObject::LogicEntries(other))) => self.identity_key() == other.identity_key(),
                _ => false,
            };
            return Ok(HostValue::Bool(equal));
        }
        if name == "hashCode" && args.is_empty() {
            let hash = match self {
                Self::Entries(entries) => entries.borrow().iter().fold(1i32, |hash, entry| {
                    hash.wrapping_mul(31).wrapping_add(entry.as_ref().map_or(0, |entry| Rc::as_ptr(entry) as usize as i32))
                }),
                Self::Entry(entry) => Rc::as_ptr(entry) as usize as i32,
                Self::Iterator(cursor) => Rc::as_ptr(&cursor.cursor) as usize as i32,
                Self::EntryClass => return Err(error("VarEntry class has no hashCode method")),
            };
            return Ok(HostValue::Number(hash as f64));
        }
        if name == "toString" && args.is_empty() {
            let text = match self {
                Self::Entry(entry) => format!("mindustry.logic.GlobalVars$VarEntry@{:x}", Rc::as_ptr(entry) as usize as u32),
                Self::Iterator(cursor) => format!("{}@{:x}", self.class_name(), Rc::as_ptr(&cursor.cursor) as usize as u32),
                Self::Entries(entries) => format!("[{}]", entries.borrow().iter().map(|entry| match entry {
                    Some(entry) => format!("mindustry.logic.GlobalVars$VarEntry@{:x}", Rc::as_ptr(entry) as usize as u32),
                    None => "null".to_owned(),
                }).collect::<Vec<_>>().join(", ")),
                Self::EntryClass => format!("class {}", self.class_name()),
            };
            return Ok(HostValue::String(text));
        }
        match self {
            Self::EntryClass => {
                let entry = match (name, args) {
                    ("<init>", []) => VarEntry::default(),
                    ("<init>", [name, description, icon, privileged]) => VarEntry {
                        name: nullable_string(name)?, description: nullable_string(description)?,
                        icon: nullable_string(icon)?, privileged: boolean(privileged)?,
                    },
                    _ => return Err(error(format!("No VarEntry.{name} overload for {} arguments", args.len()))),
                };
                Ok(value(Some(Rc::new(RefCell::new(entry)))))
            }
            Self::Entries(entries) => self.sequence_call(entries, name, args),
            Self::Iterator(cursor) => cursor.call(name, args),
            Self::Entry(_) => Err(error(format!("No VarEntry.{name} overload for {} arguments", args.len()))),
        }
    }

    fn sequence_call(&self, entries: &VarEntriesRef, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        let this = || object(HostObject::LogicEntries(self.clone()));
        Ok(match (name, args) {
            ("get", [at]) => {
                let entries = entries.borrow();
                value(entries[index(at, entries.len(), false)?].clone())
            }
            ("set", [at, item]) => {
                let item = entry(item)?; let mut entries = entries.borrow_mut();
                let at = index(at, entries.len(), false)?; entries[at] = item; HostValue::Undefined
            }
            ("set", [items]) => { let items = source(items)?; *entries.borrow_mut() = items; HostValue::Undefined }
            ("addAll", []) => this(),
            ("add" | "addAll", items) if !items.is_empty() => {
                let additions = if items.len() == 1 && matches!(&items[0], HostValue::Array(_) | HostValue::Object(HostObject::LogicEntries(Self::Entries(_)))) {
                    source(&items[0])?
                } else if name == "addAll" && items.len() == 3 && matches!(&items[0], HostValue::Array(_) | HostValue::Object(HostObject::LogicEntries(Self::Entries(_)))) {
                    let values = source(&items[0])?; let at = index(&items[1], values.len(), true)?;
                    let count = number(&items[2])? as i32;
                    if count < 0 || at + count as usize > values.len() { return Err(error("Seq.addAll start + count must be <= size")); }
                    values[at..at + count as usize].to_vec()
                } else {
                    if name == "add" && items.len() > 4 { return Err(error("Seq.add accepts at most four values")); }
                    items.iter().map(entry).collect::<Result<Vec<_>, _>>()?
                };
                entries.borrow_mut().extend(additions); this()
            }
            ("insert", [at, item]) => {
                let item = entry(item)?; let mut entries = entries.borrow_mut();
                let at = index(at, entries.len(), true)?; entries.insert(at, item); HostValue::Undefined
            }
            ("remove", [at @ HostValue::Number(_)]) => {
                let mut entries = entries.borrow_mut(); let at = index(at, entries.len(), false)?; value(entries.remove(at))
            }
            ("remove" | "contains" | "indexOf" | "lastIndexOf", [item]) |
            ("remove" | "contains" | "indexOf" | "lastIndexOf", [item, _]) => {
                if args.len() == 2 { boolean(&args[1])?; }
                let item = entry(item)?;
                let position = if name == "lastIndexOf" {
                    entries.borrow().iter().rposition(|candidate| same(candidate, &item))
                } else { entries.borrow().iter().position(|candidate| same(candidate, &item)) };
                match name {
                    "remove" => { if let Some(position) = position { entries.borrow_mut().remove(position); } HostValue::Bool(position.is_some()) }
                    "contains" => HostValue::Bool(position.is_some()),
                    _ => HostValue::Number(position.map_or(-1.0, |position| position as f64)),
                }
            }
            ("clear", []) => { entries.borrow_mut().clear(); this() }
            ("isEmpty", []) => HostValue::Bool(entries.borrow().is_empty()),
            ("any", []) => HostValue::Bool(!entries.borrow().is_empty()),
            ("first" | "firstOpt" | "peek" | "pop", []) => {
                let result = match name {
                    "first" | "firstOpt" => entries.borrow().first().cloned(),
                    "peek" => entries.borrow().last().cloned(),
                    _ => entries.borrow_mut().pop(),
                };
                match result { Some(result) => value(result), None if name == "firstOpt" => HostValue::Null, None => return Err(error("Seq is empty.")) }
            }
            ("copy", []) => object(HostObject::LogicEntries(Self::Entries(Rc::new(RefCell::new(entries.borrow().clone()))))),
            ("iterator", []) => object(HostObject::LogicEntries(Self::Iterator(EntryIterator::new(entries)))),
            ("__references", []) => HostValue::Array(entries.borrow().iter().cloned().map(value).collect()),
            _ => return Err(error(format!("No VarEntry Seq.{name} overload for {} arguments", args.len()))),
        })
    }
}
