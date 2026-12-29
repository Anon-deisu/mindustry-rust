// Source: android/src/mindustry/android/AndroidRhinoContext.java
//! DEX class-loader lifecycle. Java bytecode translation and Android VM class
//! definition are required host operations; no Rust/desktop script stand-in exists.
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

pub trait AndroidDexHost {
    type Class;
    fn translate_java_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<Vec<u8>>;
    fn merge_dex_keep_first(&mut self, new_dex: &[u8], previous: &[u8]) -> io::Result<Vec<u8>>;
    fn load_in_memory_dex(&mut self, name: &str, dex: &[u8]) -> io::Result<Self::Class>;
    fn load_file_dex(
        &mut self,
        name: &str,
        dex: &Path,
        code_cache: &Path,
    ) -> io::Result<Self::Class>;
    fn find_loaded_class(&mut self, name: &str) -> io::Result<Option<Self::Class>>;
    fn parent_load_class(&mut self, name: &str) -> io::Result<Self::Class>;
}
pub enum DexStorage {
    InMemory(Option<Vec<u8>>),
    File { path: PathBuf, code_cache: PathBuf },
}
pub struct AndroidClassLoader<H: AndroidDexHost> {
    pub host: H,
    pub storage: DexStorage,
}
impl<H: AndroidDexHost> AndroidClassLoader<H> {
    pub fn new(host: H, sdk: i32, cache: &Path, code_cache: PathBuf) -> io::Result<Self> {
        static NEXT_ID: AtomicU32 = AtomicU32::new(0);
        let storage = if sdk >= 26 {
            DexStorage::InMemory(None)
        } else {
            fs::create_dir_all(cache)?;
            DexStorage::File {
                path: cache.join(format!("{}.dex", NEXT_ID.fetch_add(1, Ordering::Relaxed))),
                code_cache,
            }
        };
        let mut loader = Self { host, storage };
        loader.reset()?;
        Ok(loader)
    }
    fn previous(&self) -> io::Result<Option<Vec<u8>>> {
        match &self.storage {
            DexStorage::InMemory(bytes) => Ok(bytes.clone()),
            DexStorage::File { path, .. } => {
                if path.exists() {
                    Ok(Some(fs::read(path)?))
                } else {
                    Ok(None)
                }
            }
        }
    }
    pub fn define_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<H::Class> {
        let mut dex = self.host.translate_java_class(name, bytecode)?;
        if let Some(previous) = self.previous()? {
            dex = self.host.merge_dex_keep_first(&dex, &previous)?;
        }
        self.load_dex(name, dex)
    }
    fn load_dex(&mut self, name: &str, dex: Vec<u8>) -> io::Result<H::Class> {
        match &mut self.storage {
            DexStorage::InMemory(last) => {
                *last = Some(dex);
                self.host.load_in_memory_dex(name, last.as_ref().unwrap())
            }
            DexStorage::File { path, code_cache } => {
                fs::write(&*path, dex)?;
                self.host.load_file_dex(name, path, code_cache)
            }
        }
    }
    pub fn load_class(&mut self, name: &str) -> io::Result<H::Class> {
        if let Some(class) = self.host.find_loaded_class(name)? {
            return Ok(class);
        }
        if let Some(dex) = self.previous()? {
            return self.load_dex(name, dex);
        }
        self.host.parent_load_class(name)
    }
    pub fn reset(&mut self) -> io::Result<()> {
        match &mut self.storage {
            DexStorage::InMemory(last) => *last = None,
            DexStorage::File { path, .. } => {
                if path.exists() {
                    fs::remove_file(path)?;
                }
            }
        }
        Ok(())
    }
}
