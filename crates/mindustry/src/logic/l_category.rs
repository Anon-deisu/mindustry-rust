// Source: core/src/mindustry/logic/LCategory.java
use crate::{arc::graphics::Color, graphics::pal::Pal, ui::bundle::Bundle};

#[derive(Clone, Debug)]
pub struct LCategory {
    pub name: String,
    pub id: i32,
    pub color: Color,
    /// Name of the source Icon drawable in the UI icon registry.
    pub icon: Option<String>,
}
impl LCategory {
    pub fn localized<'a>(&self, bundle: &'a Bundle) -> Option<&'a str> {
        bundle.get(&format!("lcategory.{}", self.name))
    }
    pub fn description<'a>(&self, bundle: &'a Bundle) -> Option<&'a str> {
        bundle.get(&format!("lcategory.{}.description", self.name))
    }
    pub fn compare_to(&self, other: &Self) -> i32 {
        self.id.wrapping_sub(other.id)
    }
}
pub struct LCategories {
    pub all: Vec<LCategory>,
}
impl LCategories {
    pub fn new() -> Self {
        let mut result = Self { all: Vec::new() };
        for (name, color, icon) in [
            ("unknown", Pal::DARKISH_GRAY, None),
            ("io", Pal::LOGIC_IO, Some("logicSmall")),
            ("block", Pal::LOGIC_BLOCKS, Some("effectSmall")),
            ("operation", Pal::LOGIC_OPERATIONS, Some("settingsSmall")),
            ("control", Pal::LOGIC_CONTROL, Some("rotateSmall")),
            ("unit", Pal::LOGIC_UNITS, Some("unitsSmall")),
            ("world", Pal::LOGIC_WORLD, Some("terrainSmall")),
        ] {
            result.add(name, color, icon);
        }
        result
    }
    pub fn add(&mut self, name: &str, color: Color, icon: Option<&str>) -> i32 {
        let id = self.all.len() as i32;
        self.all.push(LCategory {
            name: name.into(),
            id,
            color,
            icon: icon.map(str::to_owned),
        });
        id
    }
}
impl Default for LCategories {
    fn default() -> Self {
        Self::new()
    }
}
