fn main() {
    println!("cargo::rerun-if-changed=src/uikit.m");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "ios" {
        cc::Build::new()
            .file("src/uikit.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("mindustry_uikit");
        println!("cargo::rustc-link-lib=objc");
        for framework in [
            "Foundation",
            "CoreGraphics",
            "UIKit",
            "GLKit",
            "OpenGLES",
            "QuartzCore",
        ] {
            println!("cargo::rustc-link-lib=framework={framework}");
        }
    }
}
