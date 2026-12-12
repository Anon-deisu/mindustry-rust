//! Android SDK storage, permissions, document providers, and clipboard calls.
use std::{io, path::{Path, PathBuf}};

use jni::{objects::{JByteArray, JObject, JObjectArray, JString, JValue}, JNIEnv};

use crate::{android_activity::AndroidActivity, android_launcher::{DocumentIntent, FileChooserParams}};

const STORAGE: &str = "mindustry/rust/AndroidStorage";

fn strings<'local>(env: &mut JNIEnv<'local>, values: &[&str]) -> jni::errors::Result<JObjectArray<'local>> {
    let array = env.new_object_array(values.len() as i32, "java/lang/String", JObject::null())?;
    for (index, value) in values.iter().enumerate() {
        let value = env.new_string(value)?;
        env.set_object_array_element(&array, index as i32, &value)?;
        env.delete_local_ref(value)?;
    }
    Ok(array)
}

impl AndroidActivity {
    pub fn sdk_version(&self) -> io::Result<i32> {
        self.with_env(|env, activity| {
            env.call_static_method(self.class(STORAGE), "sdkVersion", "(Landroid/app/Activity;)I", &[JValue::Object(activity)])?.i()
        })
    }

    pub fn phone_type(&self) -> io::Result<Option<i32>> {
        self.with_env(|env, activity| {
            let value = env.call_static_method(self.class(STORAGE), "phoneType", "(Landroid/app/Activity;)I", &[JValue::Object(activity)])?.i()?;
            Ok((value != -1).then_some(value))
        })
    }

    fn storage_directory(&self, method: &str) -> io::Result<PathBuf> {
        self.with_env(|env, activity| {
            let result = JString::from(env.call_static_method(self.class(STORAGE), method, "(Landroid/app/Activity;)Ljava/lang/String;", &[JValue::Object(activity)])?.l()?);
            let path: String = env.get_string(&result)?.into();
            Ok(PathBuf::from(path))
        })
    }

    pub fn external_files_directory(&self) -> io::Result<PathBuf> {
        self.storage_directory("externalFilesDirectory")
    }

    pub fn local_storage_directory(&self) -> io::Result<PathBuf> {
        self.storage_directory("localStorageDirectory")
    }

    pub fn cache_directory(&self) -> io::Result<PathBuf> {
        self.storage_directory("cacheDirectory")
    }

    /// Materializes APK assets for the shared Rust runtime's filesystem loader.
    pub fn install_assets(&self) -> io::Result<PathBuf> {
        self.storage_directory("installAssets")
    }

    pub fn permission_granted(&self, permission: &str) -> io::Result<bool> {
        self.with_env(|env, activity| {
            let permission = env.new_string(permission)?;
            env.call_static_method(self.class(STORAGE), "permissionGranted", "(Landroid/app/Activity;Ljava/lang/String;)Z", &[JValue::Object(activity), JValue::Object(&permission)])?.z()
        })
    }

    pub fn request_permissions(&self, permissions: &[&str], code: i32) -> io::Result<()> {
        self.with_env(|env, activity| {
            let permissions = strings(env, permissions)?;
            env.call_static_method(self.class(STORAGE), "requestPermissions", "(Landroid/app/Activity;[Ljava/lang/String;I)V", &[JValue::Object(activity), JValue::Object(&permissions), JValue::Int(code)])?.v()
        })
    }

    pub fn start_document_activity(&self, intent: &DocumentIntent) -> io::Result<i32> {
        self.with_env(|env, activity| {
            let action = env.new_string(intent.action)?;
            let category = env.new_string(intent.category)?;
            let mime = env.new_string(intent.mime_type)?;
            let title = env.new_string(&intent.title)?;
            env.call_static_method(self.class(STORAGE), "startDocumentActivity", "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)I", &[
                JValue::Object(activity), JValue::Object(&action), JValue::Object(&category), JValue::Object(&mime), JValue::Object(&title), JValue::Bool(intent.allow_multiple.into()),
            ])?.i()
        })
    }

    pub fn show_legacy_file_chooser(&self, params: &FileChooserParams) -> io::Result<i32> {
        self.with_env(|env, activity| {
            let extensions: Vec<_> = params.extensions.iter().map(String::as_str).collect();
            let extensions = strings(env, &extensions)?;
            let name = env.new_string(&params.file_name)?;
            env.call_static_method(self.class(STORAGE), "showLegacyFileChooser", "(Landroid/app/Activity;Z[Ljava/lang/String;Ljava/lang/String;Z)I", &[
                JValue::Object(activity), JValue::Bool(params.open.into()), JValue::Object(&extensions), JValue::Object(&name), JValue::Bool(params.allow_multiple.into()),
            ])?.i()
        })
    }

    pub fn show_legacy_file_chooser_at(&self, params: &FileChooserParams, directory: &Path) -> io::Result<i32> {
        let directory = directory.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Android file chooser directory is not UTF-8"))?;
        self.with_env(|env, activity| {
            let extensions: Vec<_> = params.extensions.iter().map(String::as_str).collect();
            let extensions = strings(env, &extensions)?;
            let name = env.new_string(&params.file_name)?;
            let directory = env.new_string(directory)?;
            env.call_static_method(self.class(STORAGE), "showLegacyFileChooserAt", "(Landroid/app/Activity;Z[Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)I", &[
                JValue::Object(activity), JValue::Bool(params.open.into()), JValue::Object(&extensions), JValue::Object(&name), JValue::Bool(params.allow_multiple.into()), JValue::Object(&directory),
            ])?.i()
        })
    }

    pub fn read_content_uri(&self, uri: &str) -> io::Result<Vec<u8>> {
        self.with_env(|env, activity| {
            let uri = env.new_string(uri)?;
            let bytes = JByteArray::from(env.call_static_method(self.class(STORAGE), "readContentUri", "(Landroid/app/Activity;Ljava/lang/String;)[B", &[JValue::Object(activity), JValue::Object(&uri)])?.l()?);
            env.convert_byte_array(&bytes)
        })
    }

    pub fn write_content_uri(&self, uri: &str, mode: &str, bytes: &[u8]) -> io::Result<()> {
        self.with_env(|env, activity| {
            let uri = env.new_string(uri)?;
            let mode = env.new_string(mode)?;
            let bytes = env.byte_array_from_slice(bytes)?;
            env.call_static_method(self.class(STORAGE), "writeContentUri", "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/String;[B)V", &[
                JValue::Object(activity), JValue::Object(&uri), JValue::Object(&mode), JValue::Object(&bytes),
            ])?.v()
        })
    }

    pub fn get_clipboard(&self) -> io::Result<String> {
        self.with_env(|env, activity| {
            let value = JString::from(env.call_static_method(self.class(STORAGE), "getClipboard", "(Landroid/app/Activity;)Ljava/lang/String;", &[JValue::Object(activity)])?.l()?);
            let text = env.get_string(&value)?.into();
            Ok(text)
        })
    }

    pub fn get_clipboard_text(&self) -> io::Result<Option<String>> {
        self.with_env(|env, activity| {
            let value = env.call_static_method(self.class(STORAGE), "getClipboardText", "(Landroid/app/Activity;)Ljava/lang/String;", &[JValue::Object(activity)])?.l()?;
            if value.is_null() {
                return Ok(None);
            }
            let value = JString::from(value);
            let text = env.get_string(&value)?.into();
            Ok(Some(text))
        })
    }

    pub fn set_clipboard(&self, text: &str) -> io::Result<()> {
        self.with_env(|env, activity| {
            let text = env.new_string(text)?;
            env.call_static_method(self.class(STORAGE), "setClipboard", "(Landroid/app/Activity;Ljava/lang/String;)V", &[JValue::Object(activity), JValue::Object(&text)])?.v()
        })
    }
}
