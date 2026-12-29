//! Embed the Java ABI as source. Normal Rust builds never need javac or a JDK.
use std::{env, fs, io, path::Path};

fn collect(directory: &Path, files: &mut Vec<String>) -> io::Result<()> {
    for child in fs::read_dir(directory)? {
        let path = child?.path();
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == "java") {
            files.push(
                path.strip_prefix("abi")
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
            );
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=abi");
    let mut files = Vec::new();
    collect(Path::new("abi"), &mut files)?;
    files.sort();
    let mut list = String::from("&[\n");
    for path in files {
        list.push_str(&format!(
            "({path:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/abi/{path}\"))),\n"
        ));
    }
    list.push_str("]\n");
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("abi.rs"),
        list,
    )
}
