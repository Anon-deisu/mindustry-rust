// Source: Arc/extensions/freetype/build.gradle (revision 7445105cd2683daf5b9ac7033ebb07265d3e814d)
//! The original 15 C units and five modules, built from the pinned FreeType source.
use std::{env, fs, path::PathBuf};

const SOURCES: &[&str] = &[
    "base/ftsystem.c",
    "base/ftinit.c",
    "base/ftdebug.c",
    "base/ftbase.c",
    "base/ftbbox.c",
    "base/ftglyph.c",
    "base/ftbitmap.c",
    "base/ftstroke.c",
    "base/ftmm.c",
    "truetype/truetype.c",
    "sfnt/sfnt.c",
    "smooth/smooth.c",
    "autofit/autofit.c",
    "gzip/ftgzip.c",
    "psnames/psnames.c",
];

const MODULES: &str = "\
/* Source: Arc/extensions/freetype/build.gradle, preJni ftmodule.h. */
FT_USE_MODULE( FT_Module_Class, autofit_module_class )
FT_USE_MODULE( FT_Driver_ClassRec, tt_driver_class )
FT_USE_MODULE( FT_Module_Class, psnames_module_class )
FT_USE_MODULE( FT_Module_Class, sfnt_module_class )
FT_USE_MODULE( FT_Renderer_Class, ft_smooth_renderer_class )
";

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let source = manifest.join("../../../vendor/freetype-2.14.3");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(output.join("arc_ftmodule.h"), MODULES).unwrap();

    let mut build = cc::Build::new();
    build
        .include(&output)
        .include(source.join("include"))
        .include(source.join("include/freetype"))
        .include(source.join("include/freetype/config"))
        .include(source.join("include/freetype/internal"))
        .include(source.join("include/freetype/internal/services"))
        .define("FT2_BUILD_LIBRARY", None)
        // Arc overwrites ftmodule.h. This equivalent override leaves the
        // authenticated vendor bytes unchanged and stays inside OUT_DIR.
        .define("FT_CONFIG_MODULES_H", Some("\"arc_ftmodule.h\""))
        .files(SOURCES.iter().map(|unit| source.join("src").join(unit)))
        .compile("freetype");

    println!("cargo:rerun-if-changed=build.rs");
    println!(
        "cargo:rerun-if-changed={}",
        source.join("include").display()
    );
    println!("cargo:rerun-if-changed={}", source.join("src").display());
    println!("cargo:include={}", source.join("include").display());
}
