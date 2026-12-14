use crate::ui::menu_builder::NodeBuilder;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

pub struct UiHotReload {
    path: PathBuf,
    last_modified: Option<SystemTime>,
    dirty_since: Option<Instant>,
    builder: Option<NodeBuilder>,
    error: Option<String>,
}

impl UiHotReload {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            last_modified: None,
            dirty_since: None,
            builder: None,
            error: None,
        }
    }

    pub fn load(&mut self) -> Result<NodeBuilder, String> {
        self.dirty_since = None;

        let result = (|| {
            let modified = fs::metadata(&self.path)
                .and_then(|metadata| metadata.modified())
                .map_err(|error| error.to_string())?;
            self.last_modified = Some(modified);
            let source = fs::read_to_string(&self.path).map_err(|error| error.to_string())?;
            NodeBuilder::parse(&source).map_err(|error| error.to_string())
        })();

        match result {
            Ok(builder) => {
                self.builder = Some(builder.clone());
                self.error = None;
                Ok(builder)
            }
            Err(error) => {
                self.error = Some(error.clone());
                Err(error)
            }
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn reload_if_changed(&mut self) -> Option<Result<NodeBuilder, String>> {
        let modified = match fs::metadata(&self.path)
            .and_then(|metadata| metadata.modified())
            .map_err(|error| error.to_string())
        {
            Ok(modified) => modified,
            Err(error) => {
                self.error = Some(error.clone());
                return Some(Err(error));
            }
        };

        if self.last_modified != Some(modified) {
            self.last_modified = Some(modified);
            self.dirty_since = Some(Instant::now());
        }

        let dirty_since = self.dirty_since?;
        if dirty_since.elapsed() < Duration::from_millis(100) {
            return None;
        }

        self.dirty_since = None;
        Some(self.load())
    }
}
