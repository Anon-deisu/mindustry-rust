// Source: Arc/arc-core/src/arc/graphics/Colors.java
use super::Color;
use std::sync::{OnceLock, RwLock, RwLockWriteGuard};

/// Arc's insertion-ordered, mutable named-color registry.
#[derive(Debug)]
pub struct ColorRegistry {
    entries: Vec<(String, Color)>,
}

impl Default for ColorRegistry {
    fn default() -> Self {
        let mut registry = Self {
            entries: Vec::new(),
        };
        registry.reset();
        registry
    }
}

impl ColorRegistry {
    pub fn get(&self, name: &str) -> Option<Color> {
        self.entries
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, color)| *color)
    }
    pub fn put(&mut self, name: impl Into<String>, color: Color) -> Option<Color> {
        let name = name.into();
        if let Some((_, previous)) = self.entries.iter_mut().find(|(key, _)| *key == name) {
            return Some(std::mem::replace(previous, color));
        }
        self.entries.push((name, color));
        None
    }
    pub fn remove(&mut self, name: &str) -> Option<Color> {
        self.entries
            .iter()
            .position(|(key, _)| key == name)
            .map(|index| self.entries.remove(index).1)
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn entries(&self) -> &[(String, Color)] {
        &self.entries
    }
    pub fn reset(&mut self) {
        self.clear();
        let predefined = [
            ("CLEAR", Color::CLEAR),
            ("BLACK", Color::BLACK),
            ("WHITE", Color::WHITE),
            ("LIGHT_GRAY", Color::LIGHT_GRAY),
            ("GRAY", Color::GRAY),
            ("DARK_GRAY", Color::DARK_GRAY),
            ("LIGHT_GREY", Color::LIGHT_GRAY),
            ("GREY", Color::GRAY),
            ("DARK_GREY", Color::DARK_GRAY),
            ("BLUE", Color::ROYAL),
            ("NAVY", Color::NAVY),
            ("ROYAL", Color::ROYAL),
            ("SLATE", Color::SLATE),
            ("SKY", Color::SKY),
            ("CYAN", Color::CYAN),
            ("TEAL", Color::TEAL),
            ("GREEN", Color::rgba8888(0x38d667ff)),
            ("ACID", Color::ACID),
            ("LIME", Color::LIME),
            ("FOREST", Color::FOREST),
            ("OLIVE", Color::OLIVE),
            ("YELLOW", Color::YELLOW),
            ("GOLD", Color::GOLD),
            ("GOLDENROD", Color::GOLDENROD),
            ("ORANGE", Color::ORANGE),
            ("BROWN", Color::BROWN),
            ("TAN", Color::TAN),
            ("BRICK", Color::BRICK),
            ("RED", Color::rgba8888(0xe55454ff)),
            ("SCARLET", Color::SCARLET),
            ("CRIMSON", Color::CRIMSON),
            ("CORAL", Color::CORAL),
            ("SALMON", Color::SALMON),
            ("PINK", Color::PINK),
            ("MAGENTA", Color::MAGENTA),
            ("PURPLE", Color::PURPLE),
            ("VIOLET", Color::VIOLET),
            ("MAROON", Color::MAROON),
        ];
        for (name, color) in predefined {
            self.put(name, color);
        }
        for (name, color) in predefined {
            self.put(name.to_ascii_lowercase().replace('_', ""), color);
        }
    }
}

static REGISTRY: OnceLock<RwLock<ColorRegistry>> = OnceLock::new();
pub struct Colors;

impl Colors {
    pub fn get(name: &str) -> Option<Color> {
        REGISTRY
            .get_or_init(|| RwLock::new(ColorRegistry::default()))
            .read()
            .unwrap()
            .get(name)
    }
    pub fn put(name: impl Into<String>, color: Color) -> Option<Color> {
        Self::get_colors().put(name, color)
    }
    pub fn reset() {
        Self::get_colors().reset();
    }
    pub fn get_colors() -> RwLockWriteGuard<'static, ColorRegistry> {
        REGISTRY
            .get_or_init(|| RwLock::new(ColorRegistry::default()))
            .write()
            .unwrap()
    }
}
