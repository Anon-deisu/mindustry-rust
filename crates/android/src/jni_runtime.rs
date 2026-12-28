//! JNI callbacks of mindustry.android.AndroidLauncher. The Activity queues
//! callbacks on GLSurfaceView's GL thread, so an Rc-backed world stays on its
//! owner thread. Java never owns a raw Rust pointer.

use crate::{
    AndroidClient, AndroidLauncher, JniAndroidHost,
    android_input::android_key,
    android_launcher::{CONFIGURATION, ContentUri, IntentData, Touch},
    jni_host::{optional_string, string},
};
use jni::{
    JNIEnv, JavaVM, NativeMethod,
    errors::Result as JniResult,
    objects::{JIntArray, JObject, JObjectArray, JString},
    sys::{JNI_ERR, JNI_VERSION_1_6, jboolean, jfloat, jint, jlong},
};
use mindustry::input::Key;
use std::{any::Any, cell::RefCell, io, sync::Mutex};

/// Construct the game client with the current EGL context. The same instance
/// supplies every MobileContext and renders the resulting world.
pub trait AndroidApplication: AndroidClient + Sized + 'static {
    fn create(env: &mut JNIEnv, activity: &JObject) -> io::Result<Self>;
}

type Launcher<C> = AndroidLauncher<JniAndroidHost<C>>;

thread_local! {
    static LAUNCHER: RefCell<Option<Box<dyn Any>>> = const { RefCell::new(None) };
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

fn dispatch<C: AndroidApplication>(
    env: JNIEnv,
    run: impl FnOnce(&mut Launcher<C>, &mut JNIEnv) -> io::Result<()>,
) {
    callback(env, |env| {
        LAUNCHER.with_borrow_mut(|slot| {
            // All callbacks are registered together for the same C.
            let launcher = slot
                .as_mut()
                .unwrap()
                .downcast_mut::<Launcher<C>>()
                .unwrap();
            run(launcher, env)
        })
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

extern "system" fn configuration(_: JNIEnv, _: JObject) -> jint {
    i32::from(CONFIGURATION.immersive)
        | i32::from(CONFIGURATION.hide_status_bar) << 1
        | i32::from(CONFIGURATION.use_gl30) << 2
}

extern "system" fn create<C: AndroidApplication>(
    env: JNIEnv,
    activity: JObject,
    uri: JObject,
    width: jint,
    height: jint,
    gl30: jboolean,
) {
    callback(env, |env| {
        let intent = (!uri.is_null())
            .then(|| intent_data(env, &uri))
            .transpose()
            .map_err(io::Error::other)?;
        let client = C::create(env, &activity)?;
        let host = JniAndroidHost::new(env, &activity, client).map_err(io::Error::other)?;
        let mut launcher = AndroidLauncher::new(host);
        launcher.on_create(intent, gl30 != 0)?;
        launcher.on_surface_changed(width, height)?;
        LAUNCHER.set(Some(Box::new(launcher)));
        Ok(())
    });
}

extern "system" fn resize<C: AndroidApplication>(env: JNIEnv, _: JObject, w: jint, h: jint) {
    dispatch::<C>(env, |app, _| app.on_surface_changed(w, h));
}

extern "system" fn restore_gl<C: AndroidApplication>(env: JNIEnv, _: JObject, gl30: jboolean) {
    dispatch::<C>(env, |app, _| app.host.client.restore_gl(gl30 != 0));
}

extern "system" fn frame<C: AndroidApplication>(env: JNIEnv, _: JObject, time: jlong) {
    dispatch::<C>(env, |app, _| {
        app.on_frame(time as u64)?;
        if app.accepts_input() {
            let snapshot = Key::ALL.map(|key| app.host.client.catch_key(key));
            *CAUGHT_KEYS.lock().unwrap() = snapshot;
        }
        Ok(())
    });
}

extern "system" fn focus<C: AndroidApplication>(
    env: JNIEnv,
    _: JObject,
    focused: jboolean,
    time: jlong,
) {
    dispatch::<C>(env, |app, _| {
        app.on_focus_changed(focused != 0, time as u64)
    });
    if focused == 0 {
        CAUGHT_KEYS.lock().unwrap().fill(false);
    }
}

extern "system" fn pause<C: AndroidApplication>(env: JNIEnv, _: JObject, time: jlong) {
    dispatch::<C>(env, |app, _| app.on_pause(time as u64));
    CAUGHT_KEYS.lock().unwrap().fill(false);
}

extern "system" fn resume<C: AndroidApplication>(env: JNIEnv, _: JObject) {
    dispatch::<C>(env, |app, _| app.on_resume());
}

extern "system" fn destroy<C: AndroidApplication>(env: JNIEnv, _: JObject, time: jlong) {
    dispatch::<C>(env, |app, _| app.on_destroy(time as u64));
    LAUNCHER.set(None);
    CAUGHT_KEYS.lock().unwrap().fill(false);
}

extern "system" fn touch<C: AndroidApplication>(
    env: JNIEnv,
    _: JObject,
    action: jint,
    pointer: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
) {
    dispatch::<C>(env, |app, _| {
        if let Some(touch) = Touch::from_motion(action, pointer, x, y, time as u64) {
            app.on_touch(touch);
        }
        Ok(())
    });
}

extern "system" fn key<C: AndroidApplication>(
    env: JNIEnv,
    _: JObject,
    code: jint,
    down: jboolean,
    alt: jboolean,
) {
    dispatch::<C>(env, |app, _| {
        app.on_key(code, down != 0, alt != 0);
        Ok(())
    });
}

extern "system" fn text<C: AndroidApplication>(env: JNIEnv, _: JObject, value: JString) {
    dispatch::<C>(env, |app, env| {
        app.on_text(string(env, value.into()).map_err(io::Error::other)?);
        Ok(())
    });
}

extern "system" fn intent<C: AndroidApplication>(env: JNIEnv, _: JObject, uri: JObject) {
    dispatch::<C>(env, |app, env| {
        app.on_new_intent(intent_data(env, &uri).map_err(io::Error::other)?)
    });
}

extern "system" fn documents<C: AndroidApplication>(
    env: JNIEnv,
    _: JObject,
    request: jint,
    ok: jboolean,
    data: JObject,
    clip: JObjectArray,
) {
    dispatch::<C>(env, |app, env| {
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

extern "system" fn permissions<C: AndroidApplication>(
    env: JNIEnv,
    _: JObject,
    request: jint,
    results: JIntArray,
) {
    dispatch::<C>(env, |app, env| {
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

fn register<C: AndroidApplication>(env: &mut JNIEnv) -> JniResult<()> {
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
            method!("nativeConfiguration", "()I", configuration),
            method!("nativeCatchKey", "(IZ)Z", catch_key),
            method!("nativeCreate", "(Landroid/net/Uri;IIZ)V", create::<C>),
            method!("nativeRestoreGl", "(Z)V", restore_gl::<C>),
            method!("nativeResize", "(II)V", resize::<C>),
            method!("nativeFrame", "(J)V", frame::<C>),
            method!("nativeFocus", "(ZJ)V", focus::<C>),
            method!("nativePause", "(J)V", pause::<C>),
            method!("nativeResume", "()V", resume::<C>),
            method!("nativeDestroy", "(J)V", destroy::<C>),
            method!("nativeTouch", "(IIFFJ)V", touch::<C>),
            method!("nativeKey", "(IZZ)V", key::<C>),
            method!("nativeText", "(Ljava/lang/String;)V", text::<C>),
            method!("nativeIntent", "(Landroid/net/Uri;)V", intent::<C>),
            method!(
                "nativeDocuments",
                "(IZLandroid/net/Uri;[Landroid/net/Uri;)V",
                documents::<C>
            ),
            method!("nativePermissions", "(I[I)V", permissions::<C>),
        ],
    )
}

/// JNI_OnLoad runs in the application's class loader, before Activity.onCreate.
pub fn on_load<C: AndroidApplication>(vm: JavaVM) -> jint {
    match vm.get_env().and_then(|mut env| register::<C>(&mut env)) {
        Ok(()) => JNI_VERSION_1_6,
        Err(_) => JNI_ERR,
    }
}

/// The game's Android cdylib supplies the concrete AndroidApplication type.
#[macro_export]
macro_rules! android_main {
    ($client:ty) => {
        #[unsafe(no_mangle)]
        pub extern "system" fn JNI_OnLoad(
            vm: $crate::jni::JavaVM,
            _: *mut std::ffi::c_void,
        ) -> $crate::jni::sys::jint {
            $crate::jni_runtime::on_load::<$client>(vm)
        }
    };
}
