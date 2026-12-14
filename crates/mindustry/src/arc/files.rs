// Source: Arc/arc-core/src/arc/files/Fi.java
//! Retained desktop file handles. A cloned handle keeps the original Fi object.
use std::{
    cmp::Ordering,
    fs::{self, OpenOptions},
    io::{self, Write},
    ops::Deref,
    path::{Path, PathBuf},
    rc::Rc,
    time::UNIX_EPOCH,
};

mod listing;
mod deletion;
mod traversal;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileType {
    Classpath,
    Internal,
    External,
    Absolute,
    Local,
}
impl FileType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classpath => "classpath",
            Self::Internal => "internal",
            Self::External => "external",
            Self::Absolute => "absolute",
            Self::Local => "local",
        }
    }
    pub fn ordinal(self) -> i32 { self as i32 }
}

#[derive(Debug)]
struct FiBody {
    path: PathBuf,
    file_type: FileType,
    drive_root: bool,
}

#[derive(Clone, Debug)]
pub struct Fi(Rc<FiBody>);

impl Fi {
    /// Fi(String) chooses FileType.absolute without resolving relative paths.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_type(path, FileType::Absolute)
    }
    pub fn with_type(path: impl Into<PathBuf>, file_type: FileType) -> Self {
        Self(Rc::new(FiBody { path: path.into(), file_type, drive_root: false }))
    }
    pub fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub fn path(&self) -> &Path { &self.0.path }
    pub fn file_type(&self) -> FileType { self.0.file_type }
    pub fn path_string(&self) -> String { self.path().to_string_lossy().replace('\\', "/") }
    pub fn absolute_path(&self) -> io::Result<String> {
        Ok(std::path::absolute(self.path())?.to_string_lossy().replace('\\', "/"))
    }
    pub fn name(&self) -> String {
        match self.path().file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self.path().to_string_lossy().into_owned(),
        }
    }
    pub fn extension(&self) -> String {
        self.name().rsplit_once('.').map_or(String::new(), |(_, ext)| ext.to_owned())
    }
    pub fn ext_equals(&self, extension: &str) -> bool {
        self.extension().eq_ignore_ascii_case(extension)
    }
    pub fn name_without_extension(&self) -> String {
        let name = self.name();
        name.rsplit_once('.').map_or_else(|| name.clone(), |(stem, _)| stem.to_owned())
    }
    pub fn path_without_extension(&self) -> String {
        let path = self.path_string();
        path.rsplit_once('.').map_or_else(|| path.clone(), |(stem, _)| stem.to_owned())
    }
    pub fn child(&self, name: &str) -> Self {
        if self.0.drive_root { return Self::new(name); }
        Self::with_type(self.path().join(name), self.file_type())
    }
    pub fn sibling(&self, name: &str) -> io::Result<Self> {
        if self.path().as_os_str().is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Cannot get the sibling of the root."));
        }
        let parent = self.path().parent().unwrap_or(Path::new(""));
        Ok(Self::with_type(parent.join(name), self.file_type()))
    }
    pub fn parent(&self) -> Self {
        if self.0.drive_root { return self.clone(); }
        if let Some(parent) = self.path().parent().filter(|path| !path.as_os_str().is_empty()) {
            return Self::with_type(parent, self.file_type());
        }
        if cfg!(windows) {
            // Fi.parent's Windows root is a retained directory listing drive roots.
            Self(Rc::new(FiBody { path: PathBuf::new(), file_type: self.file_type(), drive_root: true }))
        } else {
            Self::with_type(if self.file_type() == FileType::Absolute { "/" } else { "" }, self.file_type())
        }
    }
    fn disk_path(&self) -> io::Result<&Path> {
        match self.file_type() {
            FileType::Absolute | FileType::Local => Ok(self.path()),
            kind => Err(io::Error::new(io::ErrorKind::Unsupported,
                format!("Fi {} requires the platform Files backend", kind.as_str()))),
        }
    }
    fn writable_path(&self) -> io::Result<&Path> {
        match self.file_type() {
            FileType::Classpath | FileType::Internal => Err(io::Error::new(io::ErrorKind::PermissionDenied,
                format!("Cannot write to a {} file: {}", self.file_type().as_str(), self.path_string()))),
            _ => self.disk_path(),
        }
    }
    pub fn read_bytes(&self) -> io::Result<Vec<u8>> { fs::read(self.disk_path()?) }
    /// Arc's default readString uses UTF-8; Java replaces malformed sequences.
    pub fn read_string(&self) -> io::Result<String> {
        Ok(String::from_utf8_lossy(&self.read_bytes()?).into_owned())
    }
    pub fn write_bytes(&self, bytes: &[u8], append: bool) -> io::Result<()> {
        let path = self.writable_path()?;
        if let Some(parent) = path.parent().filter(|value| !value.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new().write(true).create(true).append(append).truncate(!append).open(path)?;
        file.write_all(bytes)
    }
    pub fn write_string(&self, value: &str, append: bool) -> io::Result<()> {
        self.write_bytes(value.as_bytes(), append)
    }
    pub fn exists(&self) -> io::Result<bool> {
        if self.0.drive_root { return Ok(true); }
        Ok(self.disk_path()?.exists())
    }
    pub fn is_directory(&self) -> io::Result<bool> {
        if self.0.drive_root { return Ok(true); }
        if self.file_type() == FileType::Classpath { return Ok(false); }
        Ok(self.disk_path()?.is_dir())
    }
    pub fn length(&self) -> io::Result<u64> {
        // java.io.File.length returns zero for missing/unreadable files.
        Ok(fs::metadata(self.disk_path()?).map(|metadata| if metadata.is_file() { metadata.len() } else { 0 }).unwrap_or(0))
    }
    pub fn last_modified(&self) -> io::Result<i64> {
        // java.io.File.lastModified returns zero when the file cannot be queried.
        Ok(fs::metadata(self.disk_path()?).and_then(|metadata| metadata.modified())
            .map(|time| match time.duration_since(UNIX_EPOCH) {
                Ok(delta) => delta.as_millis() as i64,
                Err(before) => -(before.duration().as_millis() as i64),
            }).unwrap_or(0))
    }
    pub fn mkdirs(&self) -> io::Result<bool> {
        let path = self.writable_path()?;
        if self.0.drive_root || path.is_dir() { return Ok(false); }
        Ok(fs::create_dir_all(path).is_ok())
    }
    pub fn delete(&self) -> io::Result<bool> {
        let path = self.writable_path()?;
        Ok(if path.is_dir() { fs::remove_dir(path) } else { fs::remove_file(path) }.is_ok())
    }
    pub fn list(&self) -> io::Result<Vec<Self>> {
        if self.0.drive_root {
            return Ok((b'A'..=b'Z').map(|letter| Self::new(format!("{}:/", letter as char)))
                .filter(|drive| drive.path().exists()).collect());
        }
        if self.file_type() == FileType::Classpath {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Cannot list a classpath directory"));
        }
        // File.list returns null for a missing/non-directory/unreadable path.
        let entries = match fs::read_dir(self.disk_path()?) { Ok(entries) => entries, Err(_) => return Ok(Vec::new()) };
        entries.map(|entry| entry.map(|entry| Self::with_type(entry.path(), self.file_type()))).collect()
    }
    pub fn copy_to(&self, destination: &Self) -> io::Result<()> {
        if !self.is_directory()? {
            let destination = if destination.is_directory()? { destination.child(&self.name()) } else { destination.clone() };
            return destination.write_bytes(&self.read_bytes()?, false);
        }
        if destination.exists()? {
            if !destination.is_directory()? {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, "Destination exists but is not a directory"));
            }
        } else {
            destination.mkdirs()?;
            if !destination.is_directory()? {
                return Err(io::Error::other("Destination directory cannot be created"));
            }
        }
        self.copy_directory_to(&destination.child(&self.name()))
    }
    fn copy_directory_to(&self, destination: &Self) -> io::Result<()> {
        destination.mkdirs()?;
        for child in self.list()? {
            let target = destination.child(&child.name());
            if child.is_directory()? { child.copy_directory_to(&target)?; }
            else { target.write_bytes(&child.read_bytes()?, false)?; }
        }
        Ok(())
    }
    pub fn move_to(&self, destination: &Self) -> io::Result<()> {
        let source = self.writable_path()?;
        let target = destination.writable_path()?;
        if self.file_type() == FileType::Absolute && fs::rename(source, target).is_ok() { return Ok(()); }
        self.copy_to(destination)?;
        self.delete()?;
        if self.exists()? && self.is_directory()? { fs::remove_dir_all(source)?; }
        Ok(())
    }
    pub fn compare_to(&self, other: &Self) -> Ordering {
        if cfg!(windows) { self.path_string().to_lowercase().cmp(&other.path_string().to_lowercase()) }
        else { self.path_string().cmp(&other.path_string()) }
    }
}
impl Deref for Fi {
    type Target = Path;
    fn deref(&self) -> &Self::Target { self.path() }
}
impl AsRef<Path> for Fi { fn as_ref(&self) -> &Path { self.path() } }
impl PartialEq for Fi {
    fn eq(&self, other: &Self) -> bool {
        self.file_type() == other.file_type() && self.path_string() == other.path_string()
    }
}
impl Eq for Fi {}
impl std::fmt::Display for Fi {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { formatter.write_str(&self.path_string()) }
}
