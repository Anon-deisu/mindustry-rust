// Source: Arc/arc-core/src/arc/struct/Seq.java
// Source: OpenJDK17/java.base/java/io/File.java and WinNTFileSystem.java
//! Typed file sequences retain actual Fi allocations; filter File arguments are
//! separately owned Java file-path values, not Fi receivers in disguise.
use super::{
    console_host::{HostObject, boolean, error, number, object},
    script_host::{HostError, HostValue},
};
use crate::arc::files::Fi;
use std::{cell::RefCell, path::{Path, PathBuf}, rc::{Rc, Weak}};

pub type SharedFiSeq = Rc<RefCell<Vec<Option<Fi>>>>;

#[derive(Clone, Debug)]
pub struct SharedFile {
    path: Rc<PathBuf>,
    _owner: Option<Fi>,
}

#[derive(Clone, Debug)]
pub enum FiCollection {
    Seq(SharedFiSeq),
    Iterator(FiIterator),
    File(SharedFile),
}

#[derive(Clone, Debug)]
pub struct FiIterator {
    files: SharedFiSeq,
    cursor: Rc<RefCell<Cursor>>,
}

#[derive(Debug)]
struct Cursor { index: i32, done: bool }
struct Iterators {
    files: Weak<RefCell<Vec<Option<Fi>>>>,
    slots: [Rc<RefCell<Cursor>>; 2],
}
thread_local! {
    // The sequence is weak. Its two reusable cursors do not own it, while an
    // externally retained iterator keeps both its source and cursor alive.
    static ITERATORS: RefCell<Vec<Iterators>> = const { RefCell::new(Vec::new()) };
    static FI_FILES: RefCell<Vec<(usize, Weak<PathBuf>)>> = const { RefCell::new(Vec::new()) };
}

fn value(file: Option<Fi>) -> HostValue {
    file.map_or(HostValue::Null, |file| object(HostObject::Fi(file)))
}
fn file(value: &HostValue) -> Result<Option<Fi>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(HostObject::Fi(file)) => Ok(Some(file.clone())),
        _ => Err(error("Expected Fi or null")),
    }
}
fn same(a: &Option<Fi>, b: &Option<Fi>, identity: bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => if identity { a.ptr_eq(b) } else { a == b },
        (None, None) => true,
        _ => false,
    }
}
fn index(value: &HostValue, length: usize, insert: bool) -> Result<usize, HostError> {
    let index = number(value)? as i32;
    if index < 0 || index as usize > length || (!insert && index as usize == length) {
        Err(error(format!("IndexOutOfBoundsException: {index}, size: {length}")))
    } else { Ok(index as usize) }
}
fn source(value: &HostValue) -> Result<Vec<Option<Fi>>, HostError> {
    match value {
        HostValue::Array(values) => values.iter().map(file).collect(),
        HostValue::Object(HostObject::FiCollection(FiCollection::Seq(values))) => Ok(values.borrow().clone()),
        _ => Err(error("Expected Fi sequence or array")),
    }
}

impl FiIterator {
    fn new(files: &SharedFiSeq) -> Self {
        ITERATORS.with(|registry| {
            let mut registry = registry.borrow_mut();
            registry.retain(|pool| pool.files.strong_count() > 0);
            let position = registry.iter().position(|pool| pool.files.ptr_eq(&Rc::downgrade(files)));
            let position = match position {
                Some(position) => position,
                None => {
                    registry.push(Iterators {
                        files: Rc::downgrade(files),
                        slots: std::array::from_fn(|_| Rc::new(RefCell::new(Cursor { index: 0, done: true }))),
                    });
                    registry.len() - 1
                }
            };
            for cursor in &registry[position].slots {
                if cursor.borrow().done {
                    { let mut cursor = cursor.borrow_mut(); cursor.index = 0; cursor.done = false; }
                    return Self { files: files.clone(), cursor: cursor.clone() };
                }
            }
            Self { files: files.clone(), cursor: Rc::new(RefCell::new(Cursor { index: 0, done: true })) }
        })
    }
    fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("hasNext", []) => {
                let mut cursor = self.cursor.borrow_mut();
                let has_next = cursor.index < self.files.borrow().len() as i32;
                if !has_next { cursor.done = true; }
                HostValue::Bool(has_next)
            }
            ("next", []) => {
                let mut cursor = self.cursor.borrow_mut();
                if cursor.index >= self.files.borrow().len() as i32 {
                    return Err(error(format!("NoSuchElementException: {}", cursor.index)));
                }
                if cursor.index < 0 { return Err(error(format!("ArrayIndexOutOfBoundsException: {}", cursor.index))); }
                let result = self.files.borrow()[cursor.index as usize].clone();
                cursor.index += 1;
                value(result)
            }
            ("remove", []) => {
                let mut cursor = self.cursor.borrow_mut();
                cursor.index -= 1;
                let index = index(&HostValue::Number(cursor.index as f64), self.files.borrow().len(), false)?;
                self.files.borrow_mut().remove(index);
                HostValue::Undefined
            }
            _ => return Err(error(format!("No Fi iterator.{name} overload for {} arguments", args.len()))),
        })
    }
}

impl FiCollection {
    pub(super) fn from_files(files: Vec<Fi>) -> Self {
        Self::Seq(Rc::new(RefCell::new(files.into_iter().map(Some).collect())))
    }
    pub(super) fn from_path(path: &Path) -> Self {
        Self::File(SharedFile::from_path(path))
    }
    pub(super) fn from_fi(file: &Fi) -> Self {
        Self::File(SharedFile::from_fi(file))
    }
    pub(super) fn identity_key(&self) -> String {
        match self {
            Self::Seq(files) => format!("fi-seq:{}", Rc::as_ptr(files) as usize),
            Self::Iterator(iterator) => format!("fi-iterator:{}", Rc::as_ptr(&iterator.cursor) as usize),
            Self::File(file) => format!("java-file:{}", Rc::as_ptr(&file.path) as usize),
        }
    }
    pub(super) fn class_name(&self) -> &'static str {
        match self {
            Self::Seq(_) => "arc.struct.Seq",
            Self::Iterator(_) => "arc.struct.Seq$SeqIterable$SeqIterator",
            Self::File(_) => "java.io.File",
        }
    }
    pub(super) fn fields(&self) -> &'static [&'static str] {
        match self { Self::Seq(_) => &["size"], _ => &[] }
    }
    pub(super) fn methods(&self) -> &'static [&'static str] {
        match self {
            Self::Seq(_) => &[
                "get", "set", "add", "addAll", "insert", "remove", "clear", "isEmpty", "any",
                "contains", "indexOf", "lastIndexOf", "first", "firstOpt", "peek", "pop",
                "copy", "iterator", "equals", "toString", "__references",
            ],
            Self::Iterator(_) => &["hasNext", "next", "remove", "equals", "toString"],
            Self::File(_) => &[
                "getPath", "getName", "getParent", "getParentFile", "getAbsolutePath",
                "getAbsoluteFile", "isAbsolute", "isDirectory", "isFile", "exists",
                "equals", "hashCode", "toString",
            ],
        }
    }
    pub(super) fn get(&self, name: &str) -> Result<HostValue, HostError> {
        match self {
            Self::Seq(files) if name == "size" => Ok(HostValue::Number(files.borrow().len() as f64)),
            _ => Err(error(format!("{} has no field '{name}'", self.class_name()))),
        }
    }
    pub(super) fn set(&self, name: &str, _value: HostValue) -> Result<(), HostError> {
        Err(error(format!("{}.{name} is not writable on this receiver", self.class_name())))
    }
    pub(super) fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        if let Self::File(file) = self { return file.call(name, args); }
        if name == "equals" && args.len() == 1 {
            let equal = match (self, &args[0]) {
                (Self::Seq(a), HostValue::Object(HostObject::FiCollection(Self::Seq(b)))) => {
                    let a = a.borrow(); let b = b.borrow();
                    a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| same(a, b, false))
                }
                (_, HostValue::Object(HostObject::FiCollection(other))) => self.identity_key() == other.identity_key(),
                _ => false,
            };
            return Ok(HostValue::Bool(equal));
        }
        if name == "toString" && args.is_empty() {
            return Ok(HostValue::String(match self {
                Self::Seq(files) => format!("[{}]", files.borrow().iter().map(|file| {
                    file.as_ref().map_or_else(|| "null".to_owned(), Fi::path_string)
                }).collect::<Vec<_>>().join(", ")),
                Self::Iterator(iterator) => format!("{}@{:x}", self.class_name(), Rc::as_ptr(&iterator.cursor) as usize as u32),
                Self::File(_) => unreachable!(),
            }));
        }
        match self {
            Self::Seq(files) => self.sequence_call(files, name, args),
            Self::Iterator(iterator) => iterator.call(name, args),
            Self::File(_) => unreachable!(),
        }
    }
    fn sequence_call(&self, files: &SharedFiSeq, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        let this = || object(HostObject::FiCollection(self.clone()));
        Ok(match (name, args) {
            ("get", [at]) => { let files = files.borrow(); value(files[index(at, files.len(), false)?].clone()) }
            ("set", [at, item]) => {
                let item = file(item)?; let mut files = files.borrow_mut();
                let at = index(at, files.len(), false)?; files[at] = item; HostValue::Undefined
            }
            ("set", [items]) => { let items = source(items)?; *files.borrow_mut() = items; HostValue::Undefined }
            ("addAll", []) => this(),
            ("add" | "addAll", items) if !items.is_empty() => {
                let additions = if items.len() == 1 && matches!(&items[0], HostValue::Array(_) | HostValue::Object(HostObject::FiCollection(Self::Seq(_)))) {
                    source(&items[0])?
                } else if name == "addAll" && items.len() == 3 && matches!(&items[0], HostValue::Array(_) | HostValue::Object(HostObject::FiCollection(Self::Seq(_)))) {
                    let values = source(&items[0])?; let at = index(&items[1], values.len(), true)?;
                    let count = number(&items[2])? as i32;
                    if count < 0 || at + count as usize > values.len() { return Err(error("Seq.addAll start + count must be <= size")); }
                    values[at..at + count as usize].to_vec()
                } else {
                    if name == "add" && items.len() > 4 { return Err(error("Seq.add accepts at most four values")); }
                    items.iter().map(file).collect::<Result<Vec<_>, _>>()?
                };
                files.borrow_mut().extend(additions); this()
            }
            ("insert", [at, item]) => {
                let item = file(item)?; let mut files = files.borrow_mut();
                let at = index(at, files.len(), true)?; files.insert(at, item); HostValue::Undefined
            }
            ("remove", [at @ HostValue::Number(_)]) => {
                let mut files = files.borrow_mut(); let at = index(at, files.len(), false)?; value(files.remove(at))
            }
            ("remove" | "contains" | "indexOf" | "lastIndexOf", [item]) |
            ("remove" | "contains" | "indexOf" | "lastIndexOf", [item, _]) => {
                let identity = if args.len() == 2 { boolean(&args[1])? } else { false };
                let item = file(item)?;
                let position = if name == "lastIndexOf" {
                    files.borrow().iter().rposition(|candidate| same(candidate, &item, identity))
                } else { files.borrow().iter().position(|candidate| same(candidate, &item, identity)) };
                match name {
                    "remove" => { if let Some(position) = position { files.borrow_mut().remove(position); } HostValue::Bool(position.is_some()) }
                    "contains" => HostValue::Bool(position.is_some()),
                    _ => HostValue::Number(position.map_or(-1.0, |position| position as f64)),
                }
            }
            ("clear", []) => { files.borrow_mut().clear(); this() }
            ("isEmpty", []) => HostValue::Bool(files.borrow().is_empty()),
            ("any", []) => HostValue::Bool(!files.borrow().is_empty()),
            ("first" | "firstOpt" | "peek" | "pop", []) => {
                let result = match name {
                    "first" | "firstOpt" => files.borrow().first().cloned(),
                    "peek" => files.borrow().last().cloned(),
                    _ => files.borrow_mut().pop(),
                };
                match result { Some(result) => value(result), None if name == "firstOpt" => HostValue::Null, None => return Err(error("Seq is empty.")) }
            }
            ("copy", []) => object(HostObject::FiCollection(Self::Seq(Rc::new(RefCell::new(files.borrow().clone()))))),
            ("iterator", []) => object(HostObject::FiCollection(Self::Iterator(FiIterator::new(files)))),
            ("__references", []) => HostValue::Array(files.borrow().iter().cloned().map(value).collect()),
            _ => return Err(error(format!("No Fi Seq.{name} overload for {} arguments", args.len()))),
        })
    }
}


fn normalize_file_path(path: &Path) -> PathBuf {
    let source = path.to_string_lossy();
    let separator = std::path::MAIN_SEPARATOR;
    let source = if cfg!(windows) { source.replace('/', "\\") } else { source.into_owned() };
    let mut start = 0;
    if cfg!(windows) {
        let stripped = source.trim_start_matches('\\');
        let bytes = stripped.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            start = source.len() - stripped.len();
        }
    }
    let mut normalized = String::with_capacity(source.len());
    for ch in source[start..].chars() {
        if ch == separator && normalized.ends_with(separator) {
            // Windows retains exactly two initial slashes for a UNC path.
            if !(cfg!(windows) && normalized.len() == 1) { continue; }
        }
        normalized.push(ch);
    }
    let prefix = prefix_length(&normalized);
    while normalized.len() > prefix && normalized.ends_with(separator) { normalized.pop(); }
    PathBuf::from(normalized)
}

fn prefix_length(path: &str) -> usize {
    let bytes = path.as_bytes();
    if cfg!(windows) {
        if bytes.first() == Some(&b'\\') {
            if bytes.get(1) == Some(&b'\\') { 2 } else { 1 }
        } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            if bytes.get(2) == Some(&b'\\') { 3 } else { 2 }
        } else { 0 }
    } else if bytes.first() == Some(&b'/') { 1 } else { 0 }
}

fn single_upper(ch: char) -> char {
    let mut mapped = ch.to_uppercase();
    let first = mapped.next().unwrap();
    if mapped.next().is_none() { first } else { ch }
}
fn single_lower(ch: char) -> char {
    if ch == '\u{0130}' { return 'i'; }
    let mut mapped = ch.to_lowercase();
    let first = mapped.next().unwrap();
    if mapped.next().is_none() { first } else { ch }
}
fn file_paths_equal(a: &str, b: &str) -> bool {
    if !cfg!(windows) { return a == b; }
    let mut a = a.chars(); let mut b = b.chars();
    loop {
        match (a.next(), b.next()) {
            (Some(a), Some(b)) => {
                if a != b && single_upper(a) != single_upper(b)
                    && single_lower(single_upper(a)) != single_lower(single_upper(b)) {
                    return false;
                }
            }
            (None, None) => return true,
            _ => return false,
        }
    }
}

impl SharedFile {
    pub fn from_path(path: &Path) -> Self {
        Self { path: Rc::new(normalize_file_path(path)), _owner: None }
    }
    pub fn from_fi(file: &Fi) -> Self {
        FI_FILES.with(|files| {
            let mut files = files.borrow_mut();
            files.retain(|(_, path)| path.strong_count() > 0);
            if let Some(path) = files.iter().find_map(|(id, path)| {
                (*id == file.allocation_id()).then(|| path.upgrade()).flatten()
            }) {
                return Self { path, _owner: Some(file.clone()) };
            }
            let path = Rc::new(normalize_file_path(file.path()));
            files.push((file.allocation_id(), Rc::downgrade(&path)));
            Self { path, _owner: Some(file.clone()) }
        })
    }
    pub fn path(&self) -> &Path { &self.path }
    fn path_string(&self) -> String { self.path.to_string_lossy().into_owned() }
    fn parent(&self) -> Option<String> {
        let path = self.path_string();
        let prefix = prefix_length(&path);
        match path.rfind(std::path::MAIN_SEPARATOR) {
            Some(index) if index >= prefix => Some(path[..index].to_owned()),
            _ if prefix > 0 && path.len() > prefix => Some(path[..prefix].to_owned()),
            _ => None,
        }
    }
    fn is_absolute(&self) -> bool {
        let path = self.path_string();
        let prefix = prefix_length(&path);
        if cfg!(windows) { prefix == 3 || prefix == 2 && path.starts_with('\\') }
        else { prefix == 1 }
    }
    fn absolute_path(&self) -> Result<String, HostError> {
        let path = self.path_string();
        if self.is_absolute() { return Ok(path); }
        let cwd = std::env::current_dir().map_err(|error_value| error(error_value.to_string()))?;
        let cwd = cwd.to_string_lossy();
        let prefix = prefix_length(&path);
        let join = |parent: &str, child: &str| {
            if child.is_empty() { parent.to_owned() }
            else if parent.ends_with(std::path::MAIN_SEPARATOR) { format!("{parent}{child}") }
            else { format!("{parent}{}{child}", std::path::MAIN_SEPARATOR) }
        };
        if cfg!(windows) && prefix == 1 {
            if prefix_length(&cwd) == 3 { return Ok(format!("{}{path}", &cwd[..2])); }
            return Ok(format!("{cwd}{path}"));
        }
        if cfg!(windows) && prefix == 2 {
            let drive = &path[..2];
            if prefix_length(&cwd) == 3 && cwd.starts_with(drive) { return Ok(join(&cwd, &path[2..])); }
            // Resolve only the drive's current directory, then append the
            // untouched tail so dot components are not canonicalized.
            let directory = std::path::absolute(Path::new(drive))
                .map_err(|error_value| error(error_value.to_string()))?;
            return Ok(join(&directory.to_string_lossy(), &path[2..]));
        }
        Ok(join(&cwd, &path))
    }
    fn call(&self, name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
        Ok(match (name, args) {
            ("getPath" | "toString", []) => HostValue::String(self.path_string()),
            ("getName", []) => {
                let path = self.path_string();
                let prefix = prefix_length(&path);
                let start = path.rfind(std::path::MAIN_SEPARATOR).map_or(prefix, |index| (index + 1).max(prefix));
                HostValue::String(path[start..].to_owned())
            }
            ("getParent", []) => self.parent().map_or(HostValue::Null, HostValue::String),
            ("getParentFile", []) => self.parent().map_or(HostValue::Null, |path| {
                object(HostObject::FiCollection(FiCollection::from_path(Path::new(&path))))
            }),
            ("getAbsolutePath", []) => HostValue::String(self.absolute_path()?),
            ("getAbsoluteFile", []) => object(HostObject::FiCollection(FiCollection::from_path(Path::new(&self.absolute_path()?)))),
            ("isAbsolute", []) => HostValue::Bool(self.is_absolute()),
            ("isDirectory", []) => HostValue::Bool(self.path.is_dir()),
            ("isFile", []) => HostValue::Bool(self.path.is_file()),
            ("exists", []) => HostValue::Bool(self.path.exists()),
            ("equals", [other]) => HostValue::Bool(match other {
                HostValue::Object(HostObject::FiCollection(FiCollection::File(other))) => file_paths_equal(&self.path_string(), &other.path_string()),
                _ => false,
            }),
            ("hashCode", []) => {
                let path = self.path_string();
                let path = if cfg!(windows) { path.to_lowercase() } else { path };
                let hash = path.encode_utf16().fold(0i32, |hash, ch| hash.wrapping_mul(31).wrapping_add(ch as i32));
                HostValue::Number((hash ^ 1234321) as f64)
            }
            _ => return Err(error(format!("No java.io.File.{name} overload for {} arguments", args.len()))),
        })
    }
}
