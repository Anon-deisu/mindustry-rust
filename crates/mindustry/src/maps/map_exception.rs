// Source: core/src/mindustry/maps/MapException.java
use super::Map;
use std::{error::Error, fmt};

#[derive(Debug)]
pub struct MapException {
    pub map: Map,
    pub message: String,
}

impl MapException {
    pub fn new(map: Map, message: impl Into<String>) -> Self {
        Self {
            map,
            message: message.into(),
        }
    }
}

impl fmt::Display for MapException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl Error for MapException {}
