// Source: Arc/arc-core/src/arc/files/Fi.java (walk, findAll, seq, copyFilesTo)
use super::Fi;
use std::io;

impl Fi {
    /// Visits files depth-first in the backend's listing order, without visiting directories.
    /// A non-directory receiver is passed as the original retained handle.
    pub fn walk(&self, mut visitor: impl FnMut(&Fi) -> io::Result<()>) -> io::Result<()> {
        fn visit<F: FnMut(&Fi) -> io::Result<()>>(file: &Fi, visitor: &mut F) -> io::Result<()> {
            if file.is_directory()? {
                for child in file.list()? {
                    visit(&child, visitor)?;
                }
                Ok(())
            } else {
                visitor(file)
            }
        }
        visit(self, &mut visitor)
    }

    /// Arc findAll(): retain each visited file in a newly allocated collection.
    pub fn find_all(&self) -> io::Result<Vec<Fi>> {
        self.find_all_matching(|_| Ok(true))
    }

    /// Arc findAll(Boolf): the predicate sees only files, in walk order.
    pub fn find_all_matching(
        &self,
        mut predicate: impl FnMut(&Fi) -> io::Result<bool>,
    ) -> io::Result<Vec<Fi>> {
        let mut found = Vec::new();
        self.walk(|file| {
            if predicate(file)? {
                found.push(file.clone());
            }
            Ok(())
        })?;
        Ok(found)
    }

    /// Arc seq(): immediate children, represented by the existing Rust Fi collection type.
    pub fn seq(&self) -> io::Result<Vec<Fi>> {
        self.list()
    }

    /// Copies this directory's children into destination, not the directory itself.
    pub fn copy_files_to(&self, destination: &Fi) -> io::Result<()> {
        if !self.is_directory()? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Source folder must be a directory: {self}"),
            ));
        }
        if destination.exists()? && !destination.is_directory()? {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Destination folder must be a directory: {destination}"),
            ));
        }
        destination.mkdirs()?;
        self.copy_directory_to(destination)
    }
}
