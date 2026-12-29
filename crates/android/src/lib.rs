// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android Activity and GLSurfaceView host for the shared Mindustry client.
pub mod android_input;
pub mod android_rhino_context;

#[cfg(target_os = "android")]
mod android_launcher;
#[cfg(target_os = "android")]
mod jni_host;
#[cfg(target_os = "android")]
mod jni_rhino;
#[cfg(target_os = "android")]
mod jni_runtime;
