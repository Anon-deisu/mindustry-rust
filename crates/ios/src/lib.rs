// Source: ios/src/mindustry/ios/IOSLauncher.java
//! iOS AppDelegate and document-flow policy. The UIKit/OpenGL ES native owner
//! must implement IosHost; this crate alone is not an iOS application bundle.
pub mod ios_launcher;
pub use ios_launcher::{IosHost, IosLauncher};
