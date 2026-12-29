// Source: tools/src/mindustry/tools/HeadlessSetup.java
use crate::Result;
use mindustry::{content::Blocks, editor::MapEditor, ui::Bundle};
use mindustry_server::ServerRuntime;
use std::path::{Path, PathBuf};

/// Tool listeners initialize on the calling thread. Do not enter ServerLauncher,
/// start a terminal, host a socket, or run the 60 Hz application loop.
pub struct HeadlessSetup {
    pub runtime: ServerRuntime,
    pub editor: MapEditor,
}

impl HeadlessSetup {
    pub fn setup(assets: &Path) -> Result<Self> {
        Self::setup_with_maps(assets, None)
    }

    pub fn setup_with_maps(assets: &Path, builtin_files: Option<Vec<PathBuf>>) -> Result<Self> {
        let assets = std::path::absolute(assets)?;
        let data = assets
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("tools/build/test_data");
        let base = Bundle::parse(&std::fs::read_to_string(
            assets.join("bundles/bundle.properties"),
        )?)?;
        let english = assets.join("bundles/bundle_en.properties");
        let bundle = if english.exists() {
            let mut bundle = Bundle::with_parent("en", base);
            bundle.overlay(&std::fs::read_to_string(english)?)?;
            bundle
        } else {
            base
        };
        let runtime = ServerRuntime::initialize_for_tools(data, assets, bundle, builtin_files)?;
        let editor = MapEditor::new(runtime.logic.world.block_ref(Blocks::STONE));
        Ok(Self { runtime, editor })
    }
}
