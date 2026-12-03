// Source: core/src/mindustry/logic/GlobalVars.java (VarEntry and init documentation)
// Source: core/src/mindustry/logic/GlobalVarsDialog.java
use crate::{
    logic::{GlobalVars, VarRef},
    ui::Bundle,
};

#[derive(Clone, Debug)]
pub struct GlobalEntry {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub privileged: bool,
}
impl GlobalEntry {
    pub fn section(&self) -> bool {
        self.name.starts_with("section")
    }
    pub fn description<'a>(&'a self, bundle: &'a Bundle) -> &'a str {
        if self.description.is_empty() {
            bundle.get(&format!("lglobal.{}", self.name)).unwrap_or("")
        } else {
            &self.description
        }
    }
    pub fn value(&self, globals: &GlobalVars) -> Option<VarRef> {
        globals.vars.get(&self.name).cloned()
    }
}

/// Official documentation entries, not a projection of the runtime symbol map.
/// Runtime mod registration of VarEntry metadata is not implemented here;
/// callers can supply those real entries through LogicDialog::set_global_entries.
pub fn official_entries(globals: &GlobalVars) -> Vec<GlobalEntry> {
    let mut entries = Vec::new();
    for (names, privileged) in [
        (
            &[
                "sectionProcessor",
                "@this",
                "@thisx",
                "@thisy",
                "@links",
                "@ipt",
            ][..],
            false,
        ),
        (
            &[
                "sectionGeneral",
                "false",
                "true",
                "@pi",
                "@e",
                "@degToRad",
                "@radToDeg",
            ][..],
            false,
        ),
        (
            &[
                "sectionMap",
                "@time",
                "@tick",
                "@second",
                "@minute",
                "@waveNumber",
                "@waveTime",
                "@mapw",
                "@maph",
            ][..],
            false,
        ),
        (&["sectionNetwork"][..], false),
        (
            &[
                "@server",
                "@client",
                "@clientLocale",
                "@clientUnit",
                "@clientName",
                "@clientTeam",
                "@clientMobile",
                "@clientMusicPlaying",
                "@clientCurrentMusic",
            ][..],
            true,
        ),
        (&["sectionLookup"][..], false),
    ] {
        for name in names {
            entries.push(GlobalEntry {
                name: (*name).into(),
                description: String::new(),
                icon: String::new(),
                privileged,
            });
        }
    }
    // These entries are registered only when the corresponding logicids.dat
    // count was actually loaded by the canonical GlobalVars instance.
    for name in ["@blockCount", "@unitCount", "@itemCount", "@liquidCount"] {
        if globals.vars.contains_key(name) {
            entries.push(GlobalEntry {
                name: name.into(),
                description: String::new(),
                icon: String::new(),
                privileged: false,
            });
        }
    }
    entries
}
