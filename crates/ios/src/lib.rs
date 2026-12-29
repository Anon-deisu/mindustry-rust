// Source: ios/src/mindustry/ios/IOSLauncher.java
//! One shared game client, driven by the main-thread UIKit scene.
pub mod ios_input;
pub use ios_input::{IosInput, Touch, TouchPhase};

#[cfg(target_os = "ios")]
mod ios_launcher;
#[cfg(any(target_os = "ios", test))]
mod startup;
#[cfg(target_os = "ios")]
mod uikit;
