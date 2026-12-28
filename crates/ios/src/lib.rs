// Source: ios/src/mindustry/ios/IOSLauncher.java
//! UIKit drives one live mobile client from the main thread. The app's Rust
//! entrypoint passes its client to `run` before entering UIApplicationMain.
pub mod ios_input;
pub mod ios_launcher;
mod startup;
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
#[doc(hidden)]
pub use uikit::run_from_main;
#[cfg(any(target_os = "ios", test))]
pub use uikit::{UIKitHost, run};

/// Export the entrypoint used by xcode/main.m from the game client's staticlib.
/// The constructor runs on the main thread; GL initialization belongs in
/// IosClient::initialize after the UIWindowScene has created its drawable.
#[cfg(target_os = "ios")]
#[macro_export]
macro_rules! ios_main {
    ($client:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn mindustry_ios_main(
            argc: i32,
            argv: *mut *mut std::ffi::c_char,
        ) -> i32 {
            unsafe { $crate::run_from_main($client, argc, argv) }
        }
    };
}
