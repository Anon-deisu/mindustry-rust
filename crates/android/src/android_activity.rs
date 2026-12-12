//! Owned JNI Activity and application class references. All SDK calls use the
//! application loader captured while Java is entering nativeCreate.
use std::{collections::BTreeMap, io};

use jni::{
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    JNIEnv, JavaVM,
};

use crate::android_launcher::AndroidConfiguration;

pub struct AndroidActivity {
    pub(crate) vm: JavaVM,
    pub(crate) activity: GlobalRef,
    classes: BTreeMap<&'static str, GlobalRef>,
}

impl AndroidActivity {
    pub fn new(env: &mut JNIEnv<'_>, activity: JObject<'_>) -> io::Result<Self> {
        let mut classes = BTreeMap::new();
        for name in [
            "mindustry/rust/RustActivity",
            "mindustry/rust/AndroidStorage",
            "mindustry/rust/AndroidServices",
            "mindustry/rust/AndroidDex",
        ] {
            let class = env.find_class(name).map_err(io::Error::other)?;
            classes.insert(name, env.new_global_ref(class).map_err(io::Error::other)?);
        }
        Ok(Self {
            vm: env.get_java_vm().map_err(io::Error::other)?,
            activity: env.new_global_ref(activity).map_err(io::Error::other)?,
            classes,
        })
    }

    pub fn class(&self, name: &str) -> &JClass<'static> {
        self.classes[name].as_obj().into()
    }

    pub fn with_env<T>(
        &self,
        call: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<T>,
    ) -> io::Result<T> {
        let mut env = self.vm.attach_current_thread().map_err(io::Error::other)?;
        env.push_local_frame(64).map_err(io::Error::other)?;
        let result = (|| {
            match call(&mut env, self.activity.as_obj()) {
                Ok(value) => Ok(value),
                Err(jni::errors::Error::JavaException) => {
                    let exception = env.exception_occurred().map_err(io::Error::other)?;
                    env.exception_clear().map_err(io::Error::other)?;
                    let text = env.call_method(exception, "toString", "()Ljava/lang/String;", &[])
                        .and_then(|value| value.l()).map_err(io::Error::other)?;
                    let text: String = env.get_string(&JString::from(text)).map_err(io::Error::other)?.into();
                    Err(io::Error::other(text))
                }
                Err(error) => Err(io::Error::other(error)),
            }
        })();
        unsafe { env.pop_local_frame(&JObject::null()) }.map_err(io::Error::other)?;
        result
    }

    pub fn configure_client(&self, configuration: &AndroidConfiguration) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_method(activity, "configureClient", "(ZZZ)V", &[
                JValue::Bool(configuration.immersive.into()),
                JValue::Bool(configuration.hide_status_bar.into()),
                JValue::Bool(configuration.use_gl30.into()),
            ])?.v()
        })
    }

    pub fn density(&self) -> io::Result<f64> {
        self.with_env(|env, activity| {
            let resources = env.call_method(activity, "getResources", "()Landroid/content/res/Resources;", &[])?.l()?;
            let metrics = env.call_method(resources, "getDisplayMetrics", "()Landroid/util/DisplayMetrics;", &[])?.l()?;
            Ok(env.get_field(metrics, "density", "F")?.f()? as f64)
        })
    }

    pub fn set_keyboard_visible(&self, visible: bool) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_method(activity, "setKeyboardVisible", "(Z)V", &[JValue::Bool(visible.into())])?.v()
        })
    }

    pub fn request_frame(&self) -> io::Result<()> {
        self.with_env(|env, activity| env.call_method(activity, "requestFrame", "()V", &[])?.v())
    }

    pub fn set_pointer_icon(&self, hand: bool) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_method(activity, "setPointerIcon", "(I)V", &[JValue::Int(if hand { 1002 } else { 1000 })])?.v()
        })
    }

    pub fn set_fullscreen(&self, fullscreen: bool) -> io::Result<()> {
        self.with_env(|env, activity| {
            env.call_method(activity, "setImmersive", "(Z)V", &[JValue::Bool(fullscreen.into())])?.v()
        })
    }
}
