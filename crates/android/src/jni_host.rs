// Source: android/src/mindustry/android/AndroidLauncher.java
//! Android SDK calls for the GL-thread launcher. Only the Activity global
//! reference survives a JNI invocation; JNIEnv is borrowed on the calling thread.

use crate::android_launcher::{ContentUri, DocumentIntent};
use jni::{
    JNIEnv, JavaVM,
    errors::{Error, Result as JniResult},
    objects::{GlobalRef, JIntArray, JObject, JString, JValue},
};
use mindustry_client::Clipboard;
use std::{
    io,
    path::{Path, PathBuf},
};

pub struct JniAndroidHost {
    pub activity: std::rc::Rc<Activity>,
    sdk_version: i32,
    phone_type: Option<i32>,
    files: PathBuf,
    cache: PathBuf,
}

pub struct Activity {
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

pub(crate) fn directory(env: &mut JNIEnv, file: JObject) -> JniResult<PathBuf> {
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

impl JniAndroidHost {
    pub fn new(env: &mut JNIEnv, activity: &JObject) -> JniResult<Self> {
        mindustry::modding::java_mod::bind_android(env, activity)?;
        let files = env
            .call_method(activity, "getFilesDir", "()Ljava/io/File;", &[])?
            .l()?;
        let cache = env
            .call_method(activity, "getCacheDir", "()Ljava/io/File;", &[])?
            .l()?;
        let phone_type = env.call_method(activity, "phoneType", "()I", &[])?.i()?;
        let activity = std::rc::Rc::new(Activity {
            vm: env.get_java_vm()?,
            object: env.new_global_ref(activity)?,
        });
        Ok(Self {
            activity,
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

impl JniAndroidHost {
    pub fn sdk_version(&self) -> i32 {
        self.sdk_version
    }
    pub fn phone_type(&self) -> Option<i32> {
        self.phone_type
    }
    pub fn external_files_directory(&self) -> io::Result<PathBuf> {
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
    pub fn local_storage_directory(&self) -> PathBuf {
        self.files.clone()
    }

    pub fn cache_directory(&self) -> PathBuf {
        self.cache.clone()
    }
    pub fn log_error(&mut self, message: &str, error: &io::Error) -> io::Result<()> {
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
    pub fn move_task_to_back(&mut self, non_root: bool) -> io::Result<()> {
        self.activity.call(|env, activity| {
            env.call_method(activity, "hide", "(Z)V", &[JValue::Bool(non_root.into())])?
                .v()
        })
    }
    pub fn show_keyboard(&self, visible: bool) -> io::Result<()> {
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
    pub fn text_input(&self, input: &mindustry::arc::input::TextInput) -> io::Result<()> {
        self.activity.call(|env, activity| {
            let title = env.new_string(&input.title)?;
            let message = env.new_string(&input.message)?;
            let text = env.new_string(&input.text)?;
            env.call_method(
                activity,
                "textInput",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZZZI)V",
                &[
                    (&title).into(),
                    (&message).into(),
                    (&text).into(),
                    JValue::Bool(input.multiline.into()),
                    JValue::Bool(input.allow_empty.into()),
                    JValue::Bool(input.numeric.into()),
                    JValue::Int(input.max_length),
                ],
            )?
            .v()
        })
    }
    pub fn set_requested_orientation(&self, force: bool) -> io::Result<()> {
        self.activity.call(|env, activity| {
            env.call_method(
                activity,
                "forceLandscape",
                "(Z)V",
                &[JValue::Bool(force.into())],
            )?
            .v()
        })
    }
    pub fn permission_granted(&self, permission: &str) -> io::Result<bool> {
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
    pub fn request_permissions(&mut self, permissions: &[&str], code: i32) -> io::Result<()> {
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
    pub fn start_document_activity(&mut self, intent: &DocumentIntent) -> io::Result<i32> {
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
    pub fn finish(&self) -> io::Result<()> {
        self.activity
            .call(|env, activity| env.call_method(activity, "exit", "()V", &[])?.v())
    }

    pub fn open_url(&self, url: &str) -> io::Result<()> {
        self.activity.call(|env, activity| {
            let url = env.new_string(url)?;
            env.call_method(
                activity,
                "openUrl",
                "(Ljava/lang/String;)V",
                &[(&url).into()],
            )?
            .v()
        })
    }

    pub fn storage_home(&self) -> io::Result<PathBuf> {
        self.activity.call(|env, _| {
            let path = env
                .call_static_method(
                    "android/os/Environment",
                    "getExternalStorageDirectory",
                    "()Ljava/io/File;",
                    &[],
                )?
                .l()?;
            directory(env, path)
        })
    }

    pub fn locale(&self) -> io::Result<String> {
        self.activity.call(|env, activity| {
            let locale = env
                .call_method(activity, "locale", "()Ljava/lang/String;", &[])?
                .l()?;
            string(env, locale)
        })
    }

    pub fn system_property(&self, name: &str) -> io::Result<String> {
        self.activity.call(|env, _| {
            let key = env.new_string(name)?;
            let value = env
                .call_static_method(
                    "java/lang/System",
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[(&key).into()],
                )?
                .l()?;
            string(env, value)
        })
    }

    pub fn display(&self) -> io::Result<(f64, [i32; 4])> {
        let (density, insets) = self.activity.call(|env, activity| {
            let density = env.call_method(activity, "density", "()F", &[])?.f()?;
            let array = env.call_method(activity, "safeInsets", "()[I", &[])?.l()?;
            let mut insets = [0; 4];
            env.get_int_array_region(JIntArray::from(array), 0, &mut insets)?;
            Ok((density, insets))
        })?;
        let addition = if self.phone_type() == Some(0) {
            0.5
        } else {
            0.0
        };
        let scale = (((density / 1.5 + addition) * 2.0).round() * 0.5).max(1.0);
        Ok((f64::from(scale), insets))
    }

    /// The game's file tree requires real paths, including for raw sprites.
    /// Android stores the base module's assets inside the installed APK.
    pub fn assets(&self) -> io::Result<PathBuf> {
        let (apk, root, installed) = self.activity.call(|env, activity| {
            let package = env
                .call_method(activity, "getPackageCodePath", "()Ljava/lang/String;", &[])?
                .l()?;
            let root = env
                .call_method(activity, "getNoBackupFilesDir", "()Ljava/io/File;", &[])?
                .l()?;
            let installed = env.call_method(activity, "installedAt", "()J", &[])?.j()?;
            Ok((
                string(env, package)?,
                directory(env, root)?,
                installed.to_string(),
            ))
        })?;
        unpack_assets(Path::new(&apk), &root, &installed)
    }

    pub fn document_name(&self, file: &ContentUri) -> io::Result<String> {
        self.activity.call(|env, activity| {
            let uri = env.new_string(&file.uri)?;
            let name = env
                .call_method(
                    activity,
                    "documentName",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[(&uri).into()],
                )?
                .l()?;
            string(env, name)
        })
    }
}

fn unpack_assets(apk: &Path, root: &Path, installed: &str) -> io::Result<PathBuf> {
    use std::fs;
    let target = root.join("assets");
    let marker = root.join("assets.updated");
    if marker.exists() && fs::read_to_string(&marker)? == installed {
        return Ok(target);
    }
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    let mut archive = zip::ZipArchive::new(fs::File::open(apk)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() || !entry.name().starts_with("assets/") {
            continue;
        }
        let relative = entry
            .enclosed_name()
            .ok_or_else(|| io::Error::other(entry.name().to_owned()))?;
        let output = root.join(relative);
        fs::create_dir_all(output.parent().unwrap())?;
        io::copy(&mut entry, &mut fs::File::create(output)?)?;
    }
    fs::write(marker, installed)?;
    Ok(target)
}

impl Activity {
    /// CPAL's Oboe backend needs this JVM and a global Android context before
    /// constructing its first stream. The GL-thread client owns the lifetime.
    pub fn initialize_audio_context(&self) {
        unsafe {
            ndk_context::initialize_android_context(
                self.vm.get_java_vm_pointer().cast(),
                self.object.as_obj().as_raw().cast(),
            )
        }
    }

    pub fn read_document(&self, file: &ContentUri, path: &Path) -> io::Result<()> {
        self.transfer_document("readDocument", file, path)
    }
    pub fn write_document(&self, file: &ContentUri, path: &Path) -> io::Result<()> {
        self.transfer_document("writeDocument", file, path)
    }
    fn transfer_document(&self, method: &str, file: &ContentUri, path: &Path) -> io::Result<()> {
        self.call(|env, activity| {
            let uri = env.new_string(&file.uri)?;
            let path = env.new_string(path.to_string_lossy())?;
            env.call_method(
                activity,
                method,
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&uri).into(), (&path).into()],
            )?
            .v()
        })
    }
}

impl Clipboard for Activity {
    fn read(&self) -> io::Result<Option<String>> {
        self.call(|env, activity| optional_string(env, activity, "readClipboard"))
    }

    fn write(&self, text: &str) -> io::Result<()> {
        self.call(|env, activity| {
            let text = env.new_string(text)?;
            env.call_method(
                activity,
                "writeClipboard",
                "(Ljava/lang/String;)V",
                &[(&text).into()],
            )?
            .v()
        })
    }
}

// Mod initialization calls back into this Activity while MobileClientHost is
// still being built. Use the current JNI frame rather than borrowing LAUNCHER.
pub fn load_jar<'local>(
    env: &mut JNIEnv<'local>,
    activity: &JObject,
    path: &Path,
    parent: &JObject,
) -> io::Result<JObject<'local>> {
    use std::fs;
    let error = match create_loader(env, activity, path, parent) {
        Ok(loader) => return Ok(loader),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => error,
        Err(error) => return Err(error),
    };
    let sdk = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .and_then(|value| value.i())
        .map_err(io::Error::other)?;
    if sdk < 27 {
        return Err(error);
    }

    // Some Android 14 filesystems ignore read-only flags on external
    // storage. As in AndroidLauncher, load a read-only internal cache copy.
    let cache = env
        .call_method(activity, "getCacheDir", "()Ljava/io/File;", &[])
        .and_then(|file| file.l())
        .map_err(io::Error::other)?;
    let folder = directory(env, cache)
        .map_err(io::Error::other)?
        .join("mods")
        .join(path.file_stem().unwrap());
    if path.parent() == Some(folder.as_path()) {
        return Err(error);
    }
    fs::create_dir_all(&folder)?;
    let metadata = fs::metadata(path)?;
    let modified = metadata
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis();
    let cached = folder.join(format!("{modified:x}.zip"));
    if !cached.exists() || metadata.len() != fs::metadata(&cached)?.len() {
        fs::copy(path, &cached)?;
    }
    create_loader(env, activity, &cached, parent)
}

fn create_loader<'local>(
    env: &mut JNIEnv<'local>,
    activity: &JObject,
    path: &Path,
    parent: &JObject,
) -> io::Result<JObject<'local>> {
    let jar = env
        .new_string(path.to_string_lossy())
        .map_err(io::Error::other)?;
    let result = env
        .call_method(
            activity,
            "createLoader",
            "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/ClassLoader;",
            &[(&jar).into(), parent.into()],
        )
        .and_then(|loader| loader.l());
    match result {
        Ok(loader) => Ok(loader),
        Err(Error::JavaException) => Err(take_exception(env).map_err(io::Error::other)?),
        Err(other) => Err(io::Error::other(other)),
    }
}
