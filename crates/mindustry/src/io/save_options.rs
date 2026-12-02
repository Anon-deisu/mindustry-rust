// Source: core/src/mindustry/io/SaveOptions.java
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct SaveOptions {
    pub embed_assets: bool,
    pub extra_tags: Option<BTreeMap<String, String>>,
}
