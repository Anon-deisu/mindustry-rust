// Source: core/src/mindustry/ClientLauncher.java (pause before finished gate)
// Source: core/src/mindustry/Vars.java (checkLaunch, finishLaunch)
use mindustry::{arc::settings::{SettingValue, Settings}, core::Version};
use std::{cell::{Cell, RefCell}, io, path::{Path, PathBuf}};

/// A host request reaches the canonical Settings borrowed by the loading future.
/// This handle stores no settings copy and never exposes a reference into a future.
#[derive(Default)]
pub(crate) struct LoadingLaunch {
    finish_requested: Cell<bool>,
    marker: RefCell<Option<PathBuf>>,
}

impl LoadingLaunch {
    pub(crate) fn request_finish(&self) {
        self.finish_requested.set(true);
    }

    /// Called at the original checkLaunch point, after its failed-launch check
    /// and marker creation. Earlier finishLaunch calls must not delete an old
    /// marker before that check or prevent a later checkLaunch from creating it.
    pub(crate) fn marker_created(&self, path: &Path) {
        *self.marker.borrow_mut() = Some(path.to_owned());
    }

    /// Runs while stage_settings owns the same Settings as the current app.
    /// The caller returns Pending immediately after true, so a host pause does
    /// not advance the asset queue merely to execute finishLaunch.
    pub(crate) fn finish_requested(&self, settings: &mut Settings) -> io::Result<bool> {
        if !self.finish_requested.replace(false) {
            return Ok(false);
        }
        let version = Version::current();
        settings.put("lastBuild", SettingValue::Int(version.build));
        settings.put("lastBuildString", SettingValue::String(version.build_string()));
        if let Some(path) = self.marker.borrow().as_deref() {
            if path.try_exists()? {
                std::fs::remove_file(path)?;
            }
        }
        Ok(true)
    }
}
