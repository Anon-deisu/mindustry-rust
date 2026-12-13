// Source: core/src/mindustry/logic/GlobalVars.java (VarEntry and init documentation)
// Source: core/src/mindustry/logic/GlobalVarsDialog.java
use crate::{
    logic::{GlobalVars, VarRef},
    ui::Bundle,
};

#[derive(Clone, Debug)]
pub struct GlobalEntry {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub privileged: bool,
}
impl GlobalEntry {
    pub fn section(&self) -> bool {
        self.name.starts_with("section")
    }
    pub fn description<'a>(&'a self, bundle: &'a Bundle) -> &'a str {
        match self.description.as_deref() {
            None | Some("") => bundle.get(&format!("lglobal.{}", self.name)).unwrap_or(""),
            Some(description) => description,
        }
    }
    pub fn value(&self, globals: &GlobalVars) -> Option<VarRef> {
        globals.vars.get(&self.name).cloned()
    }
}

/// Captures the current ordered documentation entries for a Globals UI setup.
/// Names and descriptions are copied when the actors are rebuilt, as in Java.
pub fn official_entries(globals: &GlobalVars) -> Vec<GlobalEntry> {
    entries_view(&globals.get_entries())
}

/// Rebuilds display values from the dialog's retained documentation sequence.
pub fn entries_view(entries: &crate::logic::global_vars::VarEntriesRef) -> Vec<GlobalEntry> {
    let entries = entries.borrow();
    entries
        .iter()
        .map(|entry| {
            let entry = entry.as_ref().unwrap().borrow();
            GlobalEntry {
                name: entry.name.clone().unwrap(),
                description: entry.description.clone(),
                icon: entry.icon.clone(),
                privileged: entry.privileged,
            }
        })
        .collect()
}
