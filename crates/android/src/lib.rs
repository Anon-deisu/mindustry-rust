// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android Activity, OpenGL ES lifecycle and Arc input for an application-owned
//! game client. The Android cdylib registers its client via `android_main!`.
pub mod android_input;
pub mod android_launcher;
pub mod android_rhino_context;
pub mod jni_host;
pub mod jni_runtime;
pub use android_launcher::{
    AndroidClient, AndroidDocuments, AndroidHost, AndroidLauncher, AndroidRequest,
};
pub use jni;
pub use jni_host::JniAndroidHost;
pub use jni_runtime::AndroidApplication;
pub use mindustry::input::mobile_input::{MobileClient, MobileDriver};
