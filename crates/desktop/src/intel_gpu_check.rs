// Source: core/src/mindustry/graphics/IntelGpuCheck.java
//! Persist the Intel GPU marker used by the desktop launcher.
//!
//! The marker is deliberately limited to Windows, matching Arc's
//! `OS.isWindows` branch. DesktopLauncher reads the previous launch's result
//! before ClientLauncher records the vendor of the current context.

use std::{fs, path::Path, sync::OnceLock};

static WAS_INTEL: OnceLock<bool> = OnceLock::new();

/// Record whether the current OpenGL vendor is Intel.
pub fn init(vendor: &str, marker: &Path) {
    if !cfg!(target_os = "windows") {
        return;
    }

    let is_intel = vendor.to_ascii_lowercase().contains("intel");
    let result = if is_intel {
        fs::write(marker, b"1")
    } else if marker.exists() {
        fs::remove_file(marker)
    } else {
        Ok(())
    };
    if let Err(error) = result {
        crate::native_log::error!(
            "[GL] Failed to update Intel GPU marker {}: {error}",
            marker.display()
        );
    }
}

/// Read the marker once for this process, exactly like `wasIntel()`'s cached
/// `checkedLastLaunch` result.
pub fn was_intel(marker: &Path) -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    *WAS_INTEL.get_or_init(|| match fs::read_to_string(marker) {
        Ok(value) => value == "1",
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            crate::native_log::error!("[GL] Failed to check whether the last launch used an Intel GPU: {error}");
            false
        }
    })
}
