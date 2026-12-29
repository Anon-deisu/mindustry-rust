// Source: tools/build.gradle
mod headless_setup;
mod icon_converter;
mod java_source;
mod map_fixer;
mod schema_generator;
mod script_main_generator;

use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut result = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            result.extend(files(&entry.path())?);
        } else {
            result.push(entry.path());
        }
    }
    Ok(result)
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [command, raw] if command == "icongen" => icon_converter::convert_all(Path::new(raw)),
        [command, assets] if command == "fixMaps" => map_fixer::fix_maps(Path::new(assets)),
        [command, root, arc, output @ ..] if command == "updateScripts" && output.len() <= 1 => {
            script_main_generator::generate(Path::new(root), Path::new(arc), output.first().map(Path::new))
        }
        _ => Err("Usage: mindustry-tools icongen <core/assets-raw> | fixMaps <core/assets> | updateScripts <mindustry-root> <arc-root> [rust-class-map]".into()),
    }
}
