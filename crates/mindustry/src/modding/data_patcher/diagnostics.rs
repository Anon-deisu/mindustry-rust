// Source: core/src/mindustry/mod/DataPatcher.java (assign, assignValue, resolve, warnContext)
use super::{ContentAsset, PatchReport};

impl PatchReport {
    pub(super) fn content_error(&mut self, asset: &mut ContentAsset, error: String) {
        asset.errored = true;
        asset.content = None;
        if missing_implementation(&error) {
            self.unimplemented.push(error.clone());
        }
        asset.warnings.push(error);
    }

    // The caller also routes the warning to the active PatchAsset. A bad
    // path, null receiver, unknown map key or illegal index is a rejected
    // edit, not a reason for SaveVersion to abort the entire map.
    pub(super) fn resolution_error(&mut self, error: &str) {
        if missing_implementation(error)
            || error.starts_with("Missing ")
            || error.ends_with("has no live definition")
            || error.ends_with("has not been registered")
        {
            self.unimplemented.push(error.to_owned());
        }
    }
}

pub(super) fn missing_implementation(error: &str) -> bool {
    error.starts_with("Unmapped ")
        || error.contains("not implemented")
        || error.contains("has not been ported")
        || error.contains("has no typed constructor")
        || error.contains("has no typed factory")
        || error.contains("requires its typed patch provider")
        || error.contains("requires the live ")
        || error.contains("require the live ")
        || error.contains("requires the canonical ")
        || error.contains("requires the sprite atlas")
        || error.contains("resolved by the atlas")
        || error.contains("populated by the atlas")
        || error.contains("is maintained by the renderer")
        || error.contains("is resolved by the renderer")
        || error.contains("is assigned by Block.load")
        || error.contains("is atlas-owned")
        || error == "Visual weapon requires the bullet registry"
        || error == "Unit waves require the default wave table"
}
