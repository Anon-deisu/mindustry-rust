// Source: core/src/mindustry/mod/Mods.java (loadModPatches)
use super::{
    data::{Asset, AssetRef, PatchAsset},
    data_patcher::{DataPatcher, PatchContext},
    mods::{ModLoadFailure, ModLoadReport, Mods},
};
use std::{fs, path::Path};

impl Mods {
    /// Runs after content.load. Each mod gets a fresh patcher: applying the next
    /// mod must not unapply the preceding mod's changes.
    pub fn load_mod_patches(&self, context: &mut PatchContext<'_>) -> ModLoadReport {
        let mut report = ModLoadReport::default();
        for loaded in self.ordered_mods() {
            let directory = loaded.root.join("patches");
            if !directory.exists() {
                continue;
            }
            let result = (|| -> Result<(), String> {
                let mut files = super::mod_source::files_recursive(&directory)
                    .map_err(|error| error.to_string())?;
                files.retain(|file| patch_file(file));
                files.sort_by(|left, right| compare_patch_paths(left, right));
                if files.is_empty() {
                    return Ok(());
                }
                // Seq.map reads every file before apply starts. A read failure
                // therefore leaves this mod unapplied, not partially applied.
                let mut patches = files
                    .iter()
                    .map(|file| {
                        fs::read(file)
                            .map(|bytes| {
                                AssetRef::new(Asset::Patch(PatchAsset::new(
                                    String::from_utf8_lossy(&bytes).into_owned(),
                                    crate::service::random_uuid,
                                )))
                            })
                            .map_err(|error| error.to_string())
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let mut patcher = DataPatcher::default();
                let result = patcher.apply(&mut patches, &mut [], context);
                // DataPatcher catches individual patch errors itself. Keep its
                // diagnostics observable even though these assets are temporary.
                for patch in &patches {
                    let patch = patch.patch();
                    if patch.error {
                        report.failures.push(ModLoadFailure {
                            file: directory.clone(),
                            message: format!(
                                "Failed to apply patch: {}: {}",
                                patch.patch,
                                patch.warnings.join("; ")
                            ),
                        });
                    }
                }
                let applied = result?;
                report.warnings.extend(applied.warnings);
                report.warnings.extend(applied.unimplemented);
                // Dropping the patcher does not undo it, just as the original
                // local DataPatcher has no unapply call at the end of this loop.
                Ok(())
            })();
            if let Err(message) = result {
                report.failures.push(ModLoadFailure {
                    file: directory,
                    message: format!(
                        "Failed to apply patches from mod {}: {message}",
                        loaded.meta.name.as_deref().unwrap_or("null")
                    ),
                });
            }
        }
        report
    }
}

fn patch_file(file: &Path) -> bool {
    file.extension().is_some_and(|extension| {
        let extension = extension.to_string_lossy();
        extension.eq_ignore_ascii_case("json") || extension.eq_ignore_ascii_case("hjson")
    })
}

// Fi.compareTo delegates to java.io.File: WinNTFileSystem compares without
// case, UnixFileSystem compares UTF-16 strings with case.
fn compare_patch_paths(left: &Path, right: &Path) -> std::cmp::Ordering {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        left.as_os_str()
            .encode_wide()
            .map(java_case_fold)
            .cmp(right.as_os_str().encode_wide().map(java_case_fold))
    }
    #[cfg(not(windows))]
    {
        left.to_string_lossy()
            .encode_utf16()
            .cmp(right.to_string_lossy().encode_utf16())
    }
}

#[cfg(windows)]
fn java_case_fold(unit: u16) -> u16 {
    let Some(value) = char::from_u32(unit as u32) else {
        // UTF-16 surrogate units do not have Character case mappings.
        return unit;
    };
    let mut upper = value.to_uppercase();
    let first = upper.next().unwrap();
    let upper = if upper.next().is_none() { first } else { value };
    // Character.toLowerCase U+0130 is i, without the full-string combining dot.
    upper.to_lowercase().next().unwrap() as u16
}
