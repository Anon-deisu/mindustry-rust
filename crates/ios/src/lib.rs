// Source: ios/src/mindustry/ios/IOSLauncher.java
//! UIKit drives one live mobile client from the main thread. The app's Rust
//! entrypoint passes its client to `run` before entering UIApplicationMain.
pub mod ios_input;
pub mod ios_launcher;
// Host tests also check the Rust half of the C ABI; the Objective-C object
// itself is linked only into iOS apps by build.rs.
#[cfg(any(target_os = "ios", test))]
mod uikit;

pub use ios_input::{IosInput, Touch, TouchPhase};
pub use ios_launcher::{
    DeviceIdiom, Drawable, FileChooserParams, IosClient, IosConfiguration, IosHost, IosLauncher,
    IosRequest, OrientationMask,
};
pub use mindustry::input::mobile_input::{MobileClient, MobileDriver};
#[cfg(any(target_os = "ios", test))]
pub use uikit::{UIKitHost, run};
