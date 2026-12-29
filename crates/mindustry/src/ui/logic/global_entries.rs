// Source: core/src/mindustry/logic/GlobalVarsDialog.java
pub use crate::logic::VarEntry as GlobalEntry;
use crate::ui::Bundle;

impl GlobalEntry {
    pub fn section(&self) -> bool {
        self.name.starts_with("section")
    }

    pub fn description<'a>(&'a self, bundle: &'a Bundle) -> &'a str {
        if self.section() || self.description.is_empty() {
            bundle.get(&format!("lglobal.{}", self.name)).unwrap_or("")
        } else {
            &self.description
        }
    }
}
