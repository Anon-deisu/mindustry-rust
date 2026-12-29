// Source: core/src/mindustry/mod/DataAssetCache.java
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex},
};

/// A clone refers to the same Vars.assetCache. The network daemon and the
/// application thread share its index, including server file overrides.
#[derive(Clone, Debug)]
pub struct DataAssetCache(Arc<Cache>);

#[derive(Debug)]
struct Cache {
    directory: PathBuf,
    hash_to_file: Mutex<HashMap<String, PathBuf>>,
}

impl DataAssetCache {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self(Arc::new(Cache {
            directory: directory.into(),
            hash_to_file: Mutex::new(HashMap::new()),
        }))
    }
    pub fn load(&mut self) -> io::Result<()> {
        let mut files = self.0.hash_to_file.lock().unwrap();
        for file in fs::read_dir(&self.0.directory)? {
            let file = file?;
            files.insert(file.file_name().to_string_lossy().into_owned(), file.path());
        }
        Ok(())
    }
    pub fn add_override(&self, hash: String, source: PathBuf) {
        self.0.hash_to_file.lock().unwrap().insert(hash, source);
    }
    pub fn add(&self, bytes: &[u8]) -> io::Result<[u8; 32]> {
        let mut files = self.0.hash_to_file.lock().unwrap();
        let hash = Self::hash(bytes);
        let name = Self::encode_hash(&hash);
        let file = self.0.directory.join(&name);
        let length = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
            Err(error) => return Err(error),
        };
        if length != bytes.len() as u64 {
            fs::write(&file, bytes)?;
        }
        files.insert(name, file);
        Ok(hash)
    }
    pub fn has(&self, hash: &str) -> bool {
        self.0.hash_to_file.lock().unwrap().contains_key(hash)
    }
    pub fn get(&self, hash: &str) -> Option<PathBuf> {
        self.0.hash_to_file.lock().unwrap().get(hash).cloned()
    }
    pub fn get_bytes(&self, hash: &[u8; 32]) -> Option<PathBuf> {
        self.get(&Self::encode_hash(hash))
    }
    pub fn hash(bytes: &[u8]) -> [u8; 32] {
        Sha256::digest(bytes).into()
    }
    pub fn encode_hash(data: &[u8; 32]) -> String {
        const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        let mut out = String::with_capacity(52);
        for chunk in data[..30].chunks_exact(5) {
            let bits = ((chunk[0] as u64) << 32)
                | ((chunk[1] as u64) << 24)
                | ((chunk[2] as u64) << 16)
                | ((chunk[3] as u64) << 8)
                | chunk[4] as u64;
            for shift in [35, 30, 25, 20, 15, 10, 5, 0] {
                out.push(ALPHABET[((bits >> shift) & 0x1f) as usize] as char);
            }
        }
        let first = data[30] as usize;
        let second = data[31] as usize;
        for index in [
            (first >> 3) & 0x1f,
            ((first << 2) & 0x1c) | ((second >> 6) & 0x03),
            (second >> 1) & 0x1f,
            (second << 4) & 0x1f,
        ] {
            out.push(ALPHABET[index] as char);
        }
        out
    }
}
