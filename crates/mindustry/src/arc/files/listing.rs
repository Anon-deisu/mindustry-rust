// Source: Arc/arc-core/src/arc/files/Fi.java (list overloads)
use super::{Fi, FileType};
use std::{ffi::OsString, fs, io, path::Path};

impl Fi {
    /// FileFilter receives each child's file path, in the directory's order.
    /// This also uses the Windows synthetic root's retained child listing.
    pub fn list_matching(
        &self,
        mut filter: impl FnMut(&Path) -> io::Result<bool>,
    ) -> io::Result<Vec<Fi>> {
        let mut result = Vec::new();
        for child in self.list()? {
            if filter(child.path())? {
                result.push(child);
            }
        }
        Ok(result)
    }

    /// FilenameFilter receives the parent file path and the relative name.
    pub fn list_name_matching(
        &self,
        mut filter: impl FnMut(&Path, &str) -> io::Result<bool>,
    ) -> io::Result<Vec<Fi>> {
        let names = self.list_relative_names()?;
        let mut result = Vec::new();
        for name in names {
            if filter(self.disk_path()?, &name.to_string_lossy())? {
                result.push(Self::with_type(self.path().join(name), self.file_type()));
            }
        }
        Ok(result)
    }

    /// Suffix matching is case-sensitive and does not exclude directories.
    pub fn list_suffix(&self, suffix: &str) -> io::Result<Vec<Fi>> {
        let mut result = Vec::new();
        for name in self.list_relative_names()? {
            if name.to_string_lossy().ends_with(suffix) {
                result.push(Self::with_type(self.path().join(name), self.file_type()));
            }
        }
        Ok(result)
    }

    fn list_relative_names(&self) -> io::Result<Vec<OsString>> {
        if self.file_type() == FileType::Classpath {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Cannot list a classpath directory: {}", self.path_string()),
            ));
        }
        // These two overloads use File.list directly. Unlike FileFilter,
        // they are not overridden by Fi.parent's Windows synthetic root.
        // Java File.list returns null for missing/non-directory/unreadable paths.
        let entries = match fs::read_dir(self.disk_path()?) {
            Ok(entries) => entries,
            Err(_) => return Ok(Vec::new()),
        };
        entries.map(|entry| entry.map(|entry| entry.file_name())).collect()
    }
}
