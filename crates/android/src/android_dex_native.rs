//! JNI/dx translation. Global references preserve JVM class and loader identity.
use std::{io, path::Path};
use jni::{JNIEnv, JavaVM, objects::{GlobalRef, JObject, JByteArray, JValue}};
use crate::android_rhino_context::AndroidDexHost;

pub struct NativeAndroidDexHost { vm: JavaVM, bridge: GlobalRef }
impl NativeAndroidDexHost {
    pub fn new(env: &mut JNIEnv<'_>, parent: GlobalRef) -> jni::errors::Result<Self> {
        let bridge = env.new_object("mindustry/rust/AndroidDex", "(Ljava/lang/ClassLoader;)V", &[JValue::Object(parent.as_obj())])?;
        Ok(Self { vm: env.get_java_vm()?, bridge: env.new_global_ref(bridge)? })
    }
    fn call<T>(&self, action: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<T>) -> io::Result<T> {
        let mut env = self.vm.attach_current_thread().map_err(io::Error::other)?;
        env.with_local_frame(32, |env| {
            match action(env, self.bridge.as_obj()) {
                Err(jni::errors::Error::JavaException) => {
                    let exception = env.exception_occurred()?;
                    env.exception_clear()?;
                    let text = jni::objects::JString::from(env.call_method(exception, "toString", "()Ljava/lang/String;", &[])?.l()?);
                    let message: String = env.get_string(&text)?.into();
                    Ok(Err(io::Error::other(message)))
                }
                other => Ok(other.map_err(io::Error::other)),
            }
        }).map_err(|e: jni::errors::Error| io::Error::other(e))?
    }
}
impl AndroidDexHost for NativeAndroidDexHost {
    type Class = GlobalRef;
    fn translate_java_class(&mut self, name: &str, bytecode: &[u8]) -> io::Result<Vec<u8>> {
        self.call(|env, bridge| {
            let name = env.new_string(name)?;
            let bytes = env.byte_array_from_slice(bytecode)?;
            let result = env.call_method(bridge, "translate", "(Ljava/lang/String;[B)[B", &[JValue::Object(&name), JValue::Object(&bytes)])?.l()?;
            env.convert_byte_array(JByteArray::from(result))
        })
    }
    fn merge_dex_keep_first(&mut self, new_dex: &[u8], previous: &[u8]) -> io::Result<Vec<u8>> {
        self.call(|env, bridge| {
            let fresh = env.byte_array_from_slice(new_dex)?;
            let old = env.byte_array_from_slice(previous)?;
            let result = env.call_method(bridge, "merge", "([B[B)[B", &[JValue::Object(&fresh), JValue::Object(&old)])?.l()?;
            env.convert_byte_array(JByteArray::from(result))
        })
    }
    fn load_in_memory_dex(&mut self, name: &str, dex: &[u8]) -> io::Result<GlobalRef> {
        self.call(|env, bridge| {
            let name = env.new_string(name)?;
            let dex = env.byte_array_from_slice(dex)?;
            let class = env.call_method(bridge, "memory", "(Ljava/lang/String;[B)Ljava/lang/Class;", &[JValue::Object(&name), JValue::Object(&dex)])?.l()?;
            env.new_global_ref(class)
        })
    }
    fn load_file_dex(&mut self, name: &str, dex: &Path, code_cache: &Path) -> io::Result<GlobalRef> {
        self.call(|env, bridge| {
            let name = env.new_string(name)?;
            let dex = env.new_string(dex.to_str().unwrap())?;
            let cache = env.new_string(code_cache.to_str().unwrap())?;
            let class = env.call_method(bridge, "file", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name), JValue::Object(&dex), JValue::Object(&cache)])?.l()?;
            env.new_global_ref(class)
        })
    }
    fn find_loaded_class(&mut self, name: &str) -> io::Result<Option<GlobalRef>> {
        self.call(|env, bridge| {
            let name = env.new_string(name)?;
            let class = env.call_method(bridge, "loaded", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?.l()?;
            if class.is_null() { Ok(None) } else { Ok(Some(env.new_global_ref(class)?)) }
        })
    }
    fn parent_load_class(&mut self, name: &str) -> io::Result<GlobalRef> {
        self.call(|env, bridge| {
            let name = env.new_string(name)?;
            let class = env.call_method(bridge, "parent", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?.l()?;
            env.new_global_ref(class)
        })
    }
}
