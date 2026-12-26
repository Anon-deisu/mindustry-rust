// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android-specific launcher policy. A JNI Activity/ContentResolver/OpenGL ES
//! backend must implement AndroidHost; this crate is not an installable APK.
pub mod android_launcher;
pub mod android_rhino_context;
pub use android_launcher::{AndroidHost, AndroidLauncher};
