//! JNI callbacks of mindustry.android.AndroidLauncher. The Activity queues
//! callbacks on GLSurfaceView's GL thread, so an Rc-backed world stays on its
//! owner thread. Java never owns a raw Rust pointer.

use crate::{
    android_input::{Touch, android_key},
    android_launcher::{AndroidLauncher, ContentUri, IntentData},
    jni_host::{JniAndroidHost, optional_string, string},
};
use jni::{
    JNIEnv, JavaVM, NativeMethod,
    errors::Result as JniResult,
    objects::{JClass, JIntArray, JObject, JObjectArray, JString},
    sys::{JNI_ERR, JNI_VERSION_1_6, jboolean, jfloat, jint, jlong, jobject},
};
use mindustry::input::Key;
use std::{cell::RefCell, io, sync::Mutex};

thread_local! {
    static LAUNCHER: RefCell<Option<AndroidLauncher>> = const { RefCell::new(None) };
}

// The UI thread needs a synchronous key-consumption answer. Only a snapshot
// crosses the thread boundary; it never borrows the GL-thread client.
static CAUGHT_KEYS: Mutex<[bool; Key::ALL.len()]> = Mutex::new([false; Key::ALL.len()]);

fn callback(mut env: JNIEnv, run: impl FnOnce(&mut JNIEnv) -> io::Result<()>) {
    if let Err(error) = run(&mut env) {
        // A failed Java call already carries the original exception and stack.
        if !env.exception_check().unwrap() {
            env.throw_new("java/lang/RuntimeException", error.to_string())
                .unwrap();
        }
    }
}

fn dispatch(env: JNIEnv, run: impl FnOnce(&mut AndroidLauncher, &mut JNIEnv) -> io::Result<()>) {
    callback(env, |env| {
        LAUNCHER.with_borrow_mut(|slot| run(slot.as_mut().unwrap(), env))
    });
}

extern "system" fn uncaught(env: JNIEnv, _: JClass, message: JString, trace: JString) {
    callback(env, |env| {
        mindustry_client::log_native_crash(
            string(env, message.into()).map_err(io::Error::other)?,
            string(env, trace.into()).map_err(io::Error::other)?,
        );
        Ok(())
    });
}

extern "system" fn catch_key(_: JNIEnv, _: JObject, code: jint, alt: jboolean) -> jboolean {
    let caught = CAUGHT_KEYS.lock().unwrap();
    caught[android_key(code, alt != 0) as usize] as jboolean
}

fn content_uri(env: &mut JNIEnv, uri: &JObject) -> JniResult<ContentUri> {
    let text = env
        .call_method(uri, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    let path = env
        .call_method(uri, "getPath", "()Ljava/lang/String;", &[])?
        .l()?;
    Ok(ContentUri {
        uri: string(env, text)?,
        path: string(env, path)?,
    })
}

fn intent_data(env: &mut JNIEnv, uri: &JObject) -> JniResult<IntentData> {
    Ok(IntentData {
        source: content_uri(env, uri)?,
        scheme: optional_string(env, uri, "getScheme")?,
        host: optional_string(env, uri, "getHost")?,
        port: env.call_method(uri, "getPort", "()I", &[])?.i()?,
    })
}

extern "system" fn create(env: JNIEnv, activity: JObject, uri: JObject, width: jint, height: jint) {
    callback(env, |env| {
        let intent = (!uri.is_null())
            .then(|| intent_data(env, &uri))
            .transpose()
            .map_err(io::Error::other)?;
        let host = JniAndroidHost::new(env, &activity).map_err(io::Error::other)?;
        let launcher = AndroidLauncher::new(host, intent, width, height)?;
        LAUNCHER.set(Some(launcher));
        Ok(())
    });
}

extern "system" fn resize(env: JNIEnv, _: JObject, w: jint, h: jint) {
    dispatch(env, |app, _| app.on_surface_changed(w, h));
}

extern "system" fn restore_gl(env: JNIEnv, _: JObject) {
    dispatch(env, |app, _| app.restore_gl());
}

extern "system" fn frame(env: JNIEnv, _: JObject, time: jlong) {
    dispatch(env, |app, _| {
        app.on_frame(time as u64)?;
        if app.accepts_input() {
            let snapshot = Key::ALL.map(|key| app.client.catch_key(key));
            *CAUGHT_KEYS.lock().unwrap() = snapshot;
        }
        Ok(())
    });
}

extern "system" fn focus(env: JNIEnv, _: JObject, focused: jboolean, time: jlong) {
    dispatch(env, |app, _| {
        app.on_focus_changed(focused != 0, time as u64)
    });
    if focused == 0 {
        CAUGHT_KEYS.lock().unwrap().fill(false);
    }
}

extern "system" fn pause(env: JNIEnv, _: JObject, time: jlong) {
    dispatch(env, |app, _| app.on_pause(time as u64));
    CAUGHT_KEYS.lock().unwrap().fill(false);
}

extern "system" fn resume(env: JNIEnv, _: JObject) {
    dispatch(env, |app, _| app.on_resume());
}

extern "system" fn destroy(env: JNIEnv, _: JObject, time: jlong) {
    dispatch(env, |app, _| app.on_destroy(time as u64));
    LAUNCHER.set(None);
    CAUGHT_KEYS.lock().unwrap().fill(false);
}

extern "system" fn touch(
    env: JNIEnv,
    _: JObject,
    action: jint,
    pointer: jint,
    buttons: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
) {
    dispatch(env, |app, _| {
        if let Some(touch) = Touch::from_motion(action, pointer, x, y, time as u64) {
            app.on_touch(touch, buttons);
        }
        Ok(())
    });
}

extern "system" fn hover(env: JNIEnv, _: JObject, x: jint, y: jint) {
    dispatch(env, |app, _| {
        app.on_hover(x, y);
        Ok(())
    });
}

extern "system" fn scroll(env: JNIEnv, _: JObject, horizontal: jfloat, vertical: jfloat) {
    dispatch(env, |app, _| {
        app.on_scroll(horizontal, vertical);
        Ok(())
    });
}

extern "system" fn key(env: JNIEnv, _: JObject, code: jint, down: jboolean, alt: jboolean) {
    dispatch(env, |app, _| {
        app.on_key(code, down != 0, alt != 0);
        Ok(())
    });
}

extern "system" fn text(env: JNIEnv, _: JObject, value: JString) {
    dispatch(env, |app, env| {
        app.on_text(string(env, value.into()).map_err(io::Error::other)?);
        Ok(())
    });
}

extern "system" fn text_input_result(env: JNIEnv, _: JObject, value: JString) {
    dispatch(env, |app, env| {
        let result = (!value.is_null())
            .then(|| string(env, value.into()))
            .transpose()
            .map_err(io::Error::other)?;
        app.on_text_input_result(result);
        Ok(())
    });
}

extern "system" fn intent(env: JNIEnv, _: JObject, uri: JObject) {
    dispatch(env, |app, env| {
        app.on_new_intent(intent_data(env, &uri).map_err(io::Error::other)?)
    });
}

extern "system" fn documents(
    env: JNIEnv,
    _: JObject,
    request: jint,
    ok: jboolean,
    data: JObject,
    clip: JObjectArray,
) {
    dispatch(env, |app, env| {
        let uri = (!data.is_null())
            .then(|| content_uri(env, &data))
            .transpose()
            .map_err(io::Error::other)?;
        let files = if clip.is_null() {
            None
        } else {
            let count = env.get_array_length(&clip).map_err(io::Error::other)?;
            let mut files = Vec::with_capacity(count as usize);
            for i in 0..count {
                let file = env
                    .with_local_frame(8, |env| {
                        let uri = env.get_object_array_element(&clip, i)?;
                        content_uri(env, &uri)
                    })
                    .map_err(io::Error::other)?;
                files.push(file);
            }
            Some(files)
        };
        app.on_activity_result(request, ok != 0, uri, files)
    });
}

extern "system" fn permissions(env: JNIEnv, _: JObject, request: jint, results: JIntArray) {
    dispatch(env, |app, env| {
        let count = env.get_array_length(&results).map_err(io::Error::other)?;
        let mut values = vec![0; count as usize];
        env.get_int_array_region(&results, 0, &mut values)
            .map_err(io::Error::other)?;
        let granted = values
            .into_iter()
            .map(|result| result == 0)
            .collect::<Vec<_>>();
        app.on_request_permissions_result(request, &granted)
    });
}

extern "system" fn load_jar(
    mut env: JNIEnv,
    activity: JObject,
    jar: JString,
    parent: JObject,
) -> jobject {
    let path = string(&mut env, jar.into()).map_err(io::Error::other);
    match path.and_then(|path| {
        crate::jni_host::load_jar(&mut env, &activity, std::path::Path::new(&path), &parent)
    }) {
        Ok(loader) => loader.into_raw(),
        Err(error) => {
            if !env.exception_check().unwrap() {
                env.throw_new("java/io/IOException", error.to_string())
                    .unwrap();
            }
            std::ptr::null_mut()
        }
    }
}

fn register(env: &mut JNIEnv) -> JniResult<()> {
    macro_rules! method {
        ($name:literal, $sig:literal, $callback:expr) => {
            NativeMethod {
                name: $name.into(),
                sig: $sig.into(),
                fn_ptr: $callback as *mut std::ffi::c_void,
            }
        };
    }
    env.register_native_methods(
        "mindustry/android/AndroidLauncher",
        &[
            method!(
                "nativeCrash",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                uncaught
            ),
            method!(
                "loadJar",
                "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/ClassLoader;",
                load_jar
            ),
            method!("nativeCatchKey", "(IZ)Z", catch_key),
            method!("nativeCreate", "(Landroid/net/Uri;II)V", create),
            method!("nativeRestoreGl", "()V", restore_gl),
            method!("nativeResize", "(II)V", resize),
            method!("nativeFrame", "(J)V", frame),
            method!("nativeFocus", "(ZJ)V", focus),
            method!("nativePause", "(J)V", pause),
            method!("nativeResume", "()V", resume),
            method!("nativeDestroy", "(J)V", destroy),
            method!("nativeTouch", "(IIIFFJ)V", touch),
            method!("nativeHover", "(II)V", hover),
            method!("nativeScroll", "(FF)V", scroll),
            method!("nativeKey", "(IZZ)V", key),
            method!("nativeText", "(Ljava/lang/String;)V", text),
            method!(
                "nativeTextInputResult",
                "(Ljava/lang/String;)V",
                text_input_result
            ),
            method!("nativeIntent", "(Landroid/net/Uri;)V", intent),
            method!(
                "nativeDocuments",
                "(IZLandroid/net/Uri;[Landroid/net/Uri;)V",
                documents
            ),
            method!("nativePermissions", "(I[I)V", permissions),
        ],
    )?;
    crate::jni_rhino::register(env)
}

/// JNI_OnLoad runs in the application's class loader, before Activity.onCreate.
#[unsafe(no_mangle)]
pub extern "system" fn JNI_OnLoad(vm: JavaVM, _: *mut std::ffi::c_void) -> jint {
    match vm.get_env().and_then(|mut env| register(&mut env)) {
        Ok(()) => JNI_VERSION_1_6,
        Err(_) => JNI_ERR,
    }
}
