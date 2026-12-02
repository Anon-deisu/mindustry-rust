// Source: core/src/mindustry/mod/DataAssetCache.java
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct DataAssetCache {
    pub directory: PathBuf,
    hash_to_file: HashMap<String, PathBuf>,
}

impl DataAssetCache {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            hash_to_file: HashMap::new(),
        }
    }
    pub fn load(&mut self) -> io::Result<()> {
        for file in fs::read_dir(&self.directory)? {
            let file = file?;
            self.hash_to_file
                .insert(file.file_name().to_string_lossy().into_owned(), file.path());
        }
        Ok(())
    }
    pub fn add_override(&mut self, hash: String, source: PathBuf) {
        self.hash_to_file.insert(hash, source);
    }
    pub fn add(&mut self, bytes: &[u8]) -> io::Result<[u8; 32]> {
        let hash = Self::hash(bytes);
        let name = Self::encode_hash(&hash);
        let file = self.directory.join(&name);
        let length = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
            Err(error) => return Err(error),
        };
        if length != bytes.len() as u64 {
            fs::write(&file, bytes)?;
        }
        self.hash_to_file.insert(name, file);
        Ok(hash)
    }
    pub fn has(&self, hash: &str) -> bool {
        self.get(hash).is_some()
    }
    pub fn get(&self, hash: &str) -> Option<&Path> {
        self.hash_to_file.get(hash).map(PathBuf::as_path)
    }
    pub fn get_bytes(&self, hash: &[u8; 32]) -> Option<&Path> {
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
