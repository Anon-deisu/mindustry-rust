//! The first enabled Java mod uses the desktop JDK's invocation API or the
//! Android app's existing VM. The two loader paths are mutually exclusive.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use jni::sys::{self, JNI_OK, JNI_VERSION_1_8};
use jni::{
    JNIEnv, JavaVM,
    errors::Result as JniResult,
    objects::{GlobalRef, JObject, JObjectArray, JString, JValue},
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use libloading::Library;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::{
    env,
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
    ptr,
    time::{SystemTime, UNIX_EPOCH},
};
use std::{io, sync::OnceLock};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
const ABI: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/abi.rs"));

#[cfg(windows)]
const LIBRARY: &str = "bin/server/jvm.dll";
#[cfg(target_os = "macos")]
const LIBRARY: &str = "lib/server/libjvm.dylib";
#[cfg(not(any(windows, target_os = "macos", target_os = "android", target_os = "ios")))]
const LIBRARY: &str = "lib/server/libjvm.so";

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn java_home() -> io::Result<PathBuf> {
    if let Some(home) = env::var_os("JAVA_HOME") {
        return Ok(PathBuf::from(home));
    }
    let mut homes = Vec::new();
    if let Some(path) = env::var_os("PATH") {
        for bin in env::split_paths(&path) {
            let executable = bin.join(format!("javac{}", env::consts::EXE_SUFFIX));
            if let Ok(tool) = fs::canonicalize(executable)
                && let Some(home) = tool.parent().and_then(Path::parent)
            {
                homes.push(home.to_owned());
            }
        }
    }
    // Oracle's Windows PATH entry can point at a shim rather than the JDK.
    #[cfg(windows)]
    if let Some(program_files) = env::var_os("ProgramFiles")
        && let Ok(entries) = fs::read_dir(PathBuf::from(program_files).join("Java"))
    {
        let mut jdks = entries
            .flatten()
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        jdks.sort();
        homes.extend(jdks.into_iter().rev());
    }
    homes
        .into_iter()
        .find(|home| home.join(LIBRARY).is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Java mods require a JDK; set JAVA_HOME to its installation directory",
            )
        })
}

pub(crate) struct Vm {
    #[cfg(not(target_os = "android"))]
    vm: JavaVM,
    #[cfg(target_os = "android")]
    vm: &'static JavaVM,
    // The invocation table and every GlobalRef point into this library.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    _library: Library,
    #[cfg(windows)]
    _runtime: Vec<Library>,
    pub bridge: GlobalRef,
    pub handler: GlobalRef,
    pub player: GlobalRef,
    pub plugin: GlobalRef,
    pub packer: GlobalRef,
}

impl Vm {
    pub fn get() -> io::Result<&'static Self> {
        static VM: OnceLock<Result<Vm, String>> = OnceLock::new();
        VM.get_or_init(|| Self::start().map_err(|e| e.to_string()))
            .as_ref()
            .map_err(|message| io::Error::other(message.clone()))
    }

    #[cfg(target_os = "ios")]
    fn start() -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Java class mods are not supported on iOS.",
        ))
    }

    #[cfg(target_os = "android")]
    fn start() -> io::Result<Self> {
        let vm = ART
            .get()
            .ok_or_else(|| io::Error::other("No Android Activity bound"))?;
        let [bridge, handler, player, plugin, packer] = frame(vm, |env| {
            let activity = activity(env)?;
            let loader = env
                .call_method(
                    &activity,
                    "getClassLoader",
                    "()Ljava/lang/ClassLoader;",
                    &[],
                )?
                .l()?;
            load_api(env, &loader)
        })?;
        Ok(Self {
            vm,
            bridge,
            handler,
            player,
            plugin,
            packer,
        })
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn start() -> io::Result<Self> {
        let home = java_home()?;
        let library = home.join(LIBRARY);
        #[cfg(windows)]
        let mut runtime = Vec::new();
        // Load the redistributables from the installed JDK's bin directory,
        // without changing the process-wide DLL search path.
        #[cfg(windows)]
        for file in ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"] {
            let path = home.join("bin").join(file);
            if path.is_file() {
                // SAFETY: the runtime DLLs belong to the selected JDK and
                // their handles are retained for the lifetime of the VM.
                runtime.push(unsafe { Library::new(path) }.map_err(io::Error::other)?);
            }
        }
        // SAFETY: the host loads the selected JDK's standard Invocation API.
        let lib = unsafe { Library::new(&library) }
            .map_err(|e| io::Error::other(format!("{}: {e}", library.display())))?;
        let mut option = sys::JavaVMOption {
            optionString: c"-Xrs".as_ptr().cast_mut(),
            extraInfo: ptr::null_mut(),
        };
        let mut init = sys::JavaVMInitArgs {
            version: JNI_VERSION_1_8,
            nOptions: 1,
            options: &mut option,
            ignoreUnrecognized: sys::JNI_FALSE,
        };
        let mut vm = ptr::null_mut();
        let mut env = ptr::null_mut();
        type Create = unsafe extern "system" fn(
            *mut *mut sys::JavaVM,
            *mut *mut c_void,
            *mut c_void,
        ) -> sys::jint;
        // SAFETY: parameters have the exact C layout from jni.h and remain
        // live through invocation. We take ownership only after JNI_OK.
        let code = unsafe {
            let create = lib
                .get::<Create>(b"JNI_CreateJavaVM\0")
                .map_err(io::Error::other)?;
            create(&mut vm, &mut env, ptr::from_mut(&mut init).cast())
        };
        if code != JNI_OK {
            return Err(io::Error::other(format!(
                "JNI_CreateJavaVM returned {code}"
            )));
        }
        // A JVM cannot be unloaded by dlclose, including on an ABI error.
        // Retain the module and VM as a single process resource.
        // SAFETY: JNI_CreateJavaVM returned a live JavaVM and attached this thread.
        let vm = unsafe { JavaVM::from_raw(vm) }.map_err(io::Error::other)?;
        let classes = compile_abi(&vm);
        let [bridge, handler, player, plugin, packer] = match classes {
            Ok(classes) => classes,
            Err(error) => {
                std::mem::forget(lib);
                #[cfg(windows)]
                std::mem::forget(runtime);
                return Err(error);
            }
        };
        Ok(Self {
            vm,
            _library: lib,
            #[cfg(windows)]
            _runtime: runtime,
            bridge,
            handler,
            player,
            plugin,
            packer,
        })
    }

    pub fn call<T>(&self, f: impl FnOnce(&mut JNIEnv) -> JniResult<T>) -> io::Result<T> {
        frame(&self.vm, f)
    }
}

// Source: android/src/mindustry/android/AndroidLauncher.java
#[cfg(target_os = "android")]
static ART: OnceLock<JavaVM> = OnceLock::new();
#[cfg(target_os = "android")]
thread_local! {
    static ACTIVITY: std::cell::RefCell<Option<jni::objects::WeakRef>> =
        const { std::cell::RefCell::new(None) };
}

/// Installed on the GL thread. Do not extend the Activity's lifetime after
/// the client and its loader chain are dropped.
#[cfg(target_os = "android")]
pub fn bind_android(env: &mut JNIEnv, activity: &JObject) -> JniResult<()> {
    let vm = env.get_java_vm()?;
    ART.get_or_init(|| vm);
    ACTIVITY.set(env.new_weak_ref(activity)?);
    Ok(())
}

// The platform defaults are available before the Java mod classes are loaded.
#[cfg(target_os = "android")]
fn android_frame<T>(f: impl FnOnce(&mut JNIEnv) -> JniResult<T>) -> io::Result<T> {
    let vm = ART
        .get()
        .ok_or_else(|| io::Error::other("No Android Activity bound"))?;
    frame(vm, f)
}

/// Android introduced Locale.Category.FORMAT in API 24; earlier releases have
/// one default.
#[cfg(target_os = "android")]
pub fn android_locale(format: bool) -> io::Result<String> {
    android_frame(|env| {
        let locale = if format
            && env
                .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")?
                .i()?
                >= 24
        {
            let category = env
                .get_static_field(
                    "java/util/Locale$Category",
                    "FORMAT",
                    "Ljava/util/Locale$Category;",
                )?
                .l()?;
            env.call_static_method(
                "java/util/Locale",
                "getDefault",
                "(Ljava/util/Locale$Category;)Ljava/util/Locale;",
                &[(&category).into()],
            )?
        } else {
            env.call_static_method("java/util/Locale", "getDefault", "()Ljava/util/Locale;", &[])?
        }
        .l()?;
        let tag = env
            .call_method(locale, "toLanguageTag", "()Ljava/lang/String;", &[])?
            .l()?;
        string(env, &tag.into())
    })
}

/// Keep the ID and raw offset from the same java.util.TimeZone snapshot.
#[cfg(target_os = "android")]
pub fn android_time_zone() -> io::Result<(String, i32)> {
    android_frame(|env| {
        let zone = env
            .call_static_method(
                "java/util/TimeZone",
                "getDefault",
                "()Ljava/util/TimeZone;",
                &[],
            )?
            .l()?;
        let id = env
            .call_method(&zone, "getID", "()Ljava/lang/String;", &[])?
            .l()?;
        let offset_millis = env.call_method(zone, "getRawOffset", "()I", &[])?.i()?;
        Ok((string(env, &id.into())?, offset_millis))
    })
}

#[cfg(target_os = "android")]
pub fn activity<'env>(env: &JNIEnv<'env>) -> JniResult<JObject<'env>> {
    ACTIVITY.with_borrow(|slot| {
        slot.as_ref()
            .ok_or(jni::errors::Error::NullPtr("No Android GL Activity"))?
            .upgrade_local(env)?
            .ok_or(jni::errors::Error::NullPtr("Android Activity was released"))
    })
}

pub(crate) fn string(env: &mut JNIEnv, text: &JString) -> JniResult<String> {
    env.get_string(text).map(Into::into)
}

pub(crate) fn strings<'env>(
    env: &mut JNIEnv<'env>,
    values: &[impl AsRef<str>],
) -> JniResult<JObjectArray<'env>> {
    let array = env.new_object_array(values.len() as i32, "java/lang/String", JObject::null())?;
    for (i, value) in values.iter().enumerate() {
        let item = env.auto_local(env.new_string(value.as_ref())?);
        env.set_object_array_element(&array, i as i32, &item)?;
    }
    Ok(array)
}

fn exception(env: &mut JNIEnv) -> JniResult<String> {
    let error = env.exception_occurred()?;
    env.exception_clear()?;
    let writer = env.new_object("java/io/StringWriter", "()V", &[])?;
    let print = env.new_object(
        "java/io/PrintWriter",
        "(Ljava/io/Writer;)V",
        &[(&writer).into()],
    )?;
    env.call_method(
        error,
        "printStackTrace",
        "(Ljava/io/PrintWriter;)V",
        &[(&print).into()],
    )?;
    let text = env
        .call_method(writer, "toString", "()Ljava/lang/String;", &[])?
        .l()?;
    string(env, &text.into())
}

fn frame<T>(vm: &JavaVM, f: impl FnOnce(&mut JNIEnv) -> JniResult<T>) -> io::Result<T> {
    let mut env = vm.attach_current_thread().map_err(io::Error::other)?;
    match env.with_local_frame(128, f) {
        Ok(value) => Ok(value),
        Err(jni::errors::Error::JavaException) => {
            let trace = env
                .with_local_frame(16, exception)
                .map_err(io::Error::other)?;
            Err(io::Error::other(trace.trim_end().to_owned()))
        }
        Err(error) => Err(io::Error::other(error)),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
struct SourceDir(PathBuf);
#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl Drop for SourceDir {
    fn drop(&mut self) {
        // Only the newly created, process-private directory below is owned.
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn compile_abi(vm: &JavaVM) -> io::Result<[GlobalRef; 5]> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base = env::temp_dir().join(format!("mindustry-abi-{}-{nonce}", std::process::id()));
    fs::create_dir(&base)?;
    let dir = SourceDir(base);
    let root = dir.0.to_string_lossy().into_owned();
    let mut args = vec![
        "-encoding".into(),
        "UTF-8".into(),
        "-proc:none".into(),
        "-classpath".into(),
        root.clone(),
        "-d".into(),
        root.clone(),
    ];
    for (relative, source) in ABI {
        let path = dir.0.join(relative);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, source)?;
        args.push(path.to_string_lossy().into_owned());
    }
    let (status, diagnostics) = frame(vm, |env| {
        let compiler = env
            .call_static_method(
                "javax/tools/ToolProvider",
                "getSystemJavaCompiler",
                "()Ljavax/tools/JavaCompiler;",
                &[],
            )?
            .l()?;
        if compiler.is_null() {
            return Ok((
                -1,
                "Java mods require a full JDK with the jdk.compiler module".into(),
            ));
        }
        let output = env.new_object("java/io/ByteArrayOutputStream", "()V", &[])?;
        let argv = strings(env, &args)?;
        let code = env.call_method(compiler, "run",
            "(Ljava/io/InputStream;Ljava/io/OutputStream;Ljava/io/OutputStream;[Ljava/lang/String;)I",
            &[JValue::Object(&JObject::null()), (&output).into(), (&output).into(), (&argv).into()])?.i()?;
        let message = env
            .call_method(output, "toString", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok((code, string(env, &message.into())?))
    })?;
    if status != 0 {
        return Err(io::Error::other(diagnostics));
    }
    // API classes have their own loader. It can see only the JDK platform,
    // not a Java game's class path. Load all nested classes before closing it.
    let mut names = Vec::new();
    class_names(&dir.0, &dir.0, &mut names)?;
    frame(vm, |env| {
        let path = env.new_string(root)?;
        let file = env.new_object("java/io/File", "(Ljava/lang/String;)V", &[(&path).into()])?;
        let uri = env
            .call_method(file, "toURI", "()Ljava/net/URI;", &[])?
            .l()?;
        let url = env
            .call_method(uri, "toURL", "()Ljava/net/URL;", &[])?
            .l()?;
        let urls = env.new_object_array(1, "java/net/URL", &url)?;
        let parent = env
            .call_static_method(
                "java/lang/ClassLoader",
                "getPlatformClassLoader",
                "()Ljava/lang/ClassLoader;",
                &[],
            )?
            .l()?;
        let loader = env.new_object(
            "java/net/URLClassLoader",
            "([Ljava/net/URL;Ljava/lang/ClassLoader;)V",
            &[(&urls).into(), (&parent).into()],
        )?;
        for name in names {
            load_class(env, &loader, &name)?;
        }
        let api = load_api(env, &loader)?;
        env.call_method(loader, "close", "()V", &[])?;
        Ok(api)
    })
}

pub(crate) fn load_class(env: &mut JNIEnv, loader: &JObject, name: &str) -> JniResult<GlobalRef> {
    let path = env.auto_local(env.new_string(name)?);
    let class = env
        .call_method(
            loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[(&*path).into()],
        )?
        .l()?;
    let class = env.auto_local(class);
    env.new_global_ref(&class)
}

#[cfg(not(target_os = "ios"))]
fn load_api(env: &mut JNIEnv, loader: &JObject) -> JniResult<[GlobalRef; 5]> {
    let bridge = load_class(env, loader, "mindustry.rust.Bridge")?;
    let handler = load_class(env, loader, "arc.util.CommandHandler")?;
    let player = load_class(env, loader, "mindustry.gen.Player")?;
    let plugin = load_class(env, loader, "mindustry.mod.Plugin")?;
    let packer = load_class(env, loader, "mindustry.graphics.MultiPacker")?;
    crate::callbacks::bind(env, &bridge)?;
    crate::game_view::bind(env, &bridge)?;
    Ok([bridge, handler, player, plugin, packer])
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn class_names(root: &Path, path: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let child = entry?.path();
        if child.is_dir() {
            class_names(root, &child, out)?;
        } else if child.extension().is_some_and(|ext| ext == "class") {
            out.push(
                child
                    .strip_prefix(root)
                    .unwrap()
                    .with_extension("")
                    .to_string_lossy()
                    .replace(['/', '\\'], "."),
            );
        }
    }
    Ok(())
}
