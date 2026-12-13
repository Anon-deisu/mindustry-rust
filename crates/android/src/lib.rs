// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android launcher, owner-thread JNI lifecycle and platform services.
pub mod android_launcher;
pub mod android_rhino_context;
pub use android_launcher::{AndroidHost, AndroidLauncher};
#[cfg(target_os = "android")]
mod android_activity;
#[cfg(target_os = "android")]
mod android_storage;
#[cfg(target_os = "android")]
mod android_services;
#[cfg(target_os = "android")]
mod android_surface;
#[cfg(target_os = "android")]
mod android_entry;
#[cfg(target_os = "android")]
mod android_client_services;
#[cfg(target_os = "android")]
pub mod android_dex_native;
