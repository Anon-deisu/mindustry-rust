// Source: ios/src/mindustry/ios/IOSLauncher.java
//! iOS AppDelegate and document-flow policy. The UIKit/OpenGL ES native owner
//! implements IosHost on iOS. The static library is linked by native/main.m
//! in a UIKit application bundle; non-iOS builds expose only the policy.
pub mod ios_launcher;
pub use ios_launcher::{IosHost, IosLauncher};

#[cfg(target_os = "ios")]
mod ios_surface;
#[cfg(target_os = "ios")]
mod native_services;
#[cfg(target_os = "ios")]
mod native_runtime;
