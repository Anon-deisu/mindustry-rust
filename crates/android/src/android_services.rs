//! JNI bindings for Android Activity services. Game decisions remain in Rust.
use std::io;

use jni::{
    objects::{JObject, JString, JValue},
    JNIEnv,
};

use crate::{
    android_activity::AndroidActivity,
    android_launcher::{ContentUri, IntentData, Orientation},
};

const SERVICES: &str = "mindustry/rust/AndroidServices";

impl AndroidActivity {
    pub fn install_crash_handler(&self) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_static_method(
                self.class(SERVICES),
                "installCrashHandler",
                "(Landroid/app/Activity;)V",
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
    }

    pub fn move_task_to_back(&self, non_root: bool) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_static_method(
                self.class(SERVICES),
                "moveTaskToBack",
                "(Landroid/app/Activity;Z)V",
                &[JValue::Object(activity), JValue::Bool(non_root.into())],
            )?;
            Ok(())
        })
    }

    pub fn set_requested_orientation(&self, orientation: Orientation) -> io::Result<()> {
        // ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE / SCREEN_ORIENTATION_USER.
        let value = match orientation {
            Orientation::SensorLandscape => 6,
            Orientation::User => 2,
        };
        self.with_env(|env, activity| {
            env.call_static_method(
                self.class(SERVICES),
                "setRequestedOrientation",
                "(Landroid/app/Activity;I)V",
                &[JValue::Object(activity), JValue::Int(value)],
            )?;
            Ok(())
        })
    }

    /// Read the URI from the current Activity intent without consuming it.
    /// AndroidLauncher queues its interpretation until ClientLoad.
    pub fn initial_intent(&self) -> io::Result<Option<IntentData>> {
        self.with_env(|env, activity| {
            let uri = env
                .call_static_method(
                    self.class(SERVICES),
                    "intentUri",
                    "(Landroid/app/Activity;)Landroid/net/Uri;",
                    &[JValue::Object(activity)],
                )?
                .l()?;
            if uri.is_null() {
                return Ok(None);
            }
            let text = env.call_method(&uri, "toString", "()Ljava/lang/String;", &[])?.l()?;
            let text: String = env.get_string(&JString::from(text))?.into();
            let path = env.call_method(&uri, "getPath", "()Ljava/lang/String;", &[])?.l()?;
            // Opaque URIs have no path component. ContentUri represents it as an empty path.
            let path = optional_string(env, path)?.unwrap_or_default();
            let scheme = env.call_method(&uri, "getScheme", "()Ljava/lang/String;", &[])?.l()?;
            let scheme = optional_string(env, scheme)?;
            let host = env.call_method(&uri, "getHost", "()Ljava/lang/String;", &[])?.l()?;
            let host = optional_string(env, host)?;
            let port = env.call_method(&uri, "getPort", "()I", &[])?.i()?;
            Ok(Some(IntentData {
                source: ContentUri { uri: text, path },
                scheme,
                host,
                port,
            }))
        })
    }

    pub fn consume_intent_data(&self) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_static_method(
                self.class(SERVICES),
                "consumeIntentData",
                "(Landroid/app/Activity;)V",
                &[JValue::Object(activity)],
            )?;
            Ok(())
        })
    }

    /// The Java dialog asks for consent; its accepted result re-enters the Rust runtime.
    pub fn confirm_connect(&self, host: &str, port: u16, title: &str, message: &str, cancel: &str, confirm: &str) -> io::Result<()> {
        self.with_env(|env, activity| {
            let host = env.new_string(host)?;
            let title = env.new_string(title)?;
            let message = env.new_string(message)?;
            let cancel = env.new_string(cancel)?;
            let confirm = env.new_string(confirm)?;
            env.call_static_method(self.class(SERVICES), "confirmConnect",
                "(Landroid/app/Activity;Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(activity), JValue::Object(&host), JValue::Int(port.into()),
                    JValue::Object(&title), JValue::Object(&message), JValue::Object(&cancel), JValue::Object(&confirm)])?.v()
        })
    }

    /// Deliver native failures through the installed Android uncaught-exception handler.
    pub fn report_fatal(&self, details: &str) -> io::Result<()> {
        self.with_env(|env, activity| {
            let details = env.new_string(details)?;
            env.call_static_method(
                self.class(SERVICES),
                "reportFatal",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(activity), JValue::Object(details.as_ref())],
            )?;
            Ok(())
        })
    }
}

fn optional_string(env: &mut JNIEnv<'_>, value: JObject<'_>) -> jni::errors::Result<Option<String>> {
    if value.is_null() {
        return Ok(None);
    }
    let value = JString::from(value);
    let text = env.get_string(&value)?.into();
    Ok(Some(text))
}

impl AndroidActivity {
    /// Same source as Arc OS.username: the running JVM's user.name property.
    pub fn username(&self) -> io::Result<String> {
        self.with_env(|env, _| {
            let key = env.new_string("user.name")?;
            let value = env.call_static_method("java/lang/System", "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&key)])?.l()?;
            let value = JString::from(value);
            let text = env.get_string(&value)?.into();
            Ok(text)
        })
    }
    pub fn open_uri(&self, uri: &str) -> io::Result<()> {
        self.with_env(|env, activity| {
            let uri = env.new_string(uri)?;
            env.call_static_method(self.class(SERVICES), "openUri",
                "(Landroid/app/Activity;Ljava/lang/String;)V",
                &[JValue::Object(activity), JValue::Object(&uri)])?.v()
        })
    }
    pub fn finish(&self) -> io::Result<()> {
        self.with_env(|env, activity| env.call_method(activity, "finish", "()V", &[])?.v())
    }
}
