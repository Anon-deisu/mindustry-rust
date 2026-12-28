// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android SDK calls for the GL-thread launcher. Only the Activity global
//! reference survives a JNI invocation; JNIEnv is borrowed on the calling thread.

use crate::android_launcher::{
    AndroidClient, AndroidDocuments, AndroidHost, ContentUri, DocumentIntent, Orientation,
};
use jni::{
    JNIEnv, JavaVM,
    errors::{Error, Result as JniResult},
    objects::{GlobalRef, JByteArray, JObject, JString, JValue},
};
use std::{
    io,
    path::{Path, PathBuf},
};

pub struct JniAndroidHost<C> {
    pub client: C,
    activity: Activity,
    sdk_version: i32,
    phone_type: Option<i32>,
    files: PathBuf,
    cache: PathBuf,
}

struct Activity {
    vm: JavaVM,
    object: GlobalRef,
}

pub(crate) fn string(env: &mut JNIEnv, object: JObject) -> JniResult<String> {
    let text = JString::from(object);
    Ok(env.get_string(&text)?.into())
}

pub(crate) fn optional_string(
    env: &mut JNIEnv,
    object: &JObject,
    method: &str,
) -> JniResult<Option<String>> {
    let value = env
        .call_method(object, method, "()Ljava/lang/String;", &[])?
        .l()?;
    (!value.is_null()).then(|| string(env, value)).transpose()
}

fn directory(env: &mut JNIEnv, file: JObject) -> JniResult<PathBuf> {
    let path = env
        .call_method(file, "getAbsolutePath", "()Ljava/lang/String;", &[])?
        .l()?;
    Ok(string(env, path)?.into())
}

fn take_exception(env: &mut JNIEnv) -> JniResult<io::Error> {
    let error = env.exception_occurred()?;
    env.exception_clear()?;
    let kind = if env.is_instance_of(&error, "java/lang/SecurityException")? {
        io::ErrorKind::PermissionDenied
    } else {
        io::ErrorKind::Other
    };
    let message = env
        .call_method(error, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    Ok(io::Error::new(kind, string(env, message)?))
}

impl<C> JniAndroidHost<C> {
    pub fn new(env: &mut JNIEnv, activity: &JObject, client: C) -> JniResult<Self> {
        let files = env
            .call_method(activity, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        let cache = env
            .call_method(activity, "getCacheDir", "()Ljava/io/File;", &[])?
            .l()?;
        let phone_type = env.call_method(activity, "phoneType", "()I", &[])?.i()?;
        Ok(Self {
            client,
            activity: Activity {
                vm: env.get_java_vm()?,
                object: env.new_global_ref(activity)?,
            },
            sdk_version: env
                .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
                .i()?,
            phone_type: (phone_type >= 0).then_some(phone_type),
            files: directory(env, files)?,
            cache: directory(env, cache)?,
        })
    }
}

impl Activity {
    fn call<T>(&self, f: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<T>) -> io::Result<T> {
        let mut env = self.vm.get_env().map_err(io::Error::other)?;
        match env.with_local_frame(16, |env| f(env, self.object.as_obj())) {
            Err(Error::JavaException) => Err(take_exception(&mut env).map_err(io::Error::other)?),
            result => result.map_err(io::Error::other),
        }
    }
}

impl<C: AndroidClient> AndroidHost for JniAndroidHost<C> {
    type Client = C;

    fn client(&mut self) -> &mut C {
        &mut self.client
    }
    fn client_and_documents(&mut self) -> (&mut C, &dyn AndroidDocuments) {
        (&mut self.client, &self.activity)
    }
    fn sdk_version(&self) -> i32 {
        self.sdk_version
    }
    fn phone_type(&self) -> Option<i32> {
        self.phone_type
    }
    fn external_files_directory(&self) -> io::Result<PathBuf> {
        self.activity.call(|env, activity| {
            let file = env
                .call_method(
                    activity,
                    "getExternalFilesDir",
                    "(Ljava/lang/String;)Ljava/io/File;",
                    &[JValue::Object(&JObject::null())],
                )?
                .l()?;
            directory(env, file)
        })
    }
    fn local_storage_directory(&self) -> PathBuf {
        self.files.clone()
    }
    fn internal_files_directory(&self) -> PathBuf {
        self.files.clone()
    }
    fn cache_directory(&self) -> PathBuf {
        self.cache.clone()
    }
    fn log_error(&mut self, message: &str, error: &io::Error) -> io::Result<()> {
        self.activity.call(|env, _| {
            let tag = env.new_string("Mindustry")?;
            let message = env.new_string(format!("{message}: {error}"))?;
            env.call_static_method(
                "android/util/Log",
                "e",
                "(Ljava/lang/String;Ljava/lang/String;)I",
                &[(&tag).into(), (&message).into()],
            )?;
            Ok(())
        })
    }
    fn move_task_to_back(&mut self, non_root: bool) -> io::Result<()> {
        self.activity.call(|env, activity| {
            env.call_method(activity, "hide", "(Z)V", &[JValue::Bool(non_root.into())])?
                .v()
        })
    }
    fn show_keyboard(&self, visible: bool) -> io::Result<()> {
        self.activity.call(|env, activity| {
            env.call_method(
                activity,
                "showKeyboard",
                "(Z)V",
                &[JValue::Bool(visible.into())],
            )?
            .v()
        })
    }
    fn set_requested_orientation(&mut self, orientation: Orientation) -> io::Result<()> {
        self.activity.call(|env, activity| {
            let force = orientation == Orientation::SensorLandscape;
            env.call_method(
                activity,
                "forceLandscape",
                "(Z)V",
                &[JValue::Bool(force.into())],
            )?
            .v()
        })
    }
    fn permission_granted(&self, permission: &str) -> io::Result<bool> {
        self.activity.call(|env, activity| {
            let permission = env.new_string(permission)?;
            let result = env
                .call_method(
                    activity,
                    "checkSelfPermission",
                    "(Ljava/lang/String;)I",
                    &[(&permission).into()],
                )?
                .i()?;
            Ok(result == 0) // PackageManager.PERMISSION_GRANTED
        })
    }
    fn request_permissions(&mut self, permissions: &[&str], code: i32) -> io::Result<()> {
        self.activity.call(|env, activity| {
            let list = env.new_object_array(
                permissions.len() as i32,
                "java/lang/String",
                JObject::null(),
            )?;
            for (index, permission) in permissions.iter().enumerate() {
                env.set_object_array_element(&list, index as i32, env.new_string(*permission)?)?;
            }
            env.call_method(
                activity,
                "requestStorage",
                "([Ljava/lang/String;I)V",
                &[(&list).into(), JValue::Int(code)],
            )?
            .v()
        })
    }
    fn start_document_activity(&mut self, intent: &DocumentIntent) -> io::Result<i32> {
        self.activity.call(|env, activity| {
            let action = env.new_string(intent.action)?;
            let category = env.new_string(intent.category)?;
            let mime_type = env.new_string(intent.mime_type)?;
            let title = env.new_string(&intent.title)?;
            env.call_method(
                activity,
                "startDocument",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)I",
                &[
                    (&action).into(),
                    (&category).into(),
                    (&mime_type).into(),
                    (&title).into(),
                    JValue::Bool(intent.allow_multiple.into()),
                ],
            )?
            .i()
        })
    }
    fn consume_intent_data(&mut self) -> io::Result<()> {
        self.activity
            .call(|env, activity| env.call_method(activity, "consumeIntent", "()V", &[])?.v())
    }
    fn load_dex_jar_child_first(
        &mut self,
        jar: &Path,
        optimized_directory: &Path,
    ) -> io::Result<()> {
        self.activity.call(|env, activity| {
            let jar = env.new_string(jar.to_string_lossy())?;
            let optimized = env.new_string(optimized_directory.to_string_lossy())?;
            env.call_method(
                activity,
                "loadJar",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&jar).into(), (&optimized).into()],
            )?
            .v()
        })
    }
}

impl AndroidDocuments for Activity {
    fn read(&self, file: &ContentUri) -> io::Result<Vec<u8>> {
        self.call(|env, activity| {
            let uri = env.new_string(&file.uri)?;
            let bytes = env
                .call_method(
                    activity,
                    "readDocument",
                    "(Ljava/lang/String;)[B",
                    &[(&uri).into()],
                )?
                .l()?;
            env.convert_byte_array(JByteArray::from(bytes))
        })
    }
    fn write(&self, file: &ContentUri, bytes: &[u8]) -> io::Result<()> {
        self.call(|env, activity| {
            let uri = env.new_string(&file.uri)?;
            let mode = env.new_string("rwt")?;
            let data = env.byte_array_from_slice(bytes)?;
            env.call_method(
                activity,
                "writeDocument",
                "(Ljava/lang/String;Ljava/lang/String;[B)V",
                &[(&uri).into(), (&mode).into(), (&data).into()],
            )?
            .v()
        })
    }
}
