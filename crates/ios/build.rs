fn main() {
    println!("cargo:rerun-if-changed=native/MIAppDelegate.h");
    println!("cargo:rerun-if-changed=native/MIAppDelegate.m");
    println!("cargo:rerun-if-changed=native/MIPlatformDocuments.h");
    println!("cargo:rerun-if-changed=native/MIPlatformDocuments.m");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "ios" { return; }
    cc::Build::new()
        .files(["native/MIAppDelegate.m", "native/MIPlatformDocuments.m"])
        .include("native")
        .flag("-fobjc-arc")
        .flag("-fblocks")
        .compile("mindustry_ios_native");
    for framework in ["UIKit", "Foundation", "QuartzCore", "OpenGLES"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
