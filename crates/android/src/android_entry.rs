//! Owner-thread JNI entry. Only this module owns the AndroidLauncher/runtime;
//! Activity and ClientServices references outlive each individual EGL surface.
use std::{cell::RefCell, ffi::c_void, io, path::{Path, PathBuf}, rc::Rc};
use jni::{JNIEnv, objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JBooleanArray, JValue},
    sys::{jboolean, jint, jfloat, JNI_TRUE}};
use mindustry_client::{
    client_input::{ClientInput, ElementState, KeyCode, ModifiersState, MouseButton, MouseScrollDelta,
        PhysicalPosition, Touch as ClientTouch, TouchPhase as Phase},
    client_runtime::{ClientRuntime, ClientStartup, ClientOutcome},
    client_surface::ClientSurface, desktop_launcher::DesktopConfig,
};
use crate::{android_activity::AndroidActivity,
    android_client_services::{AndroidClientServices, Choosers},
    android_launcher::*, android_surface::AndroidSurface,
    android_rhino_context::{self, AndroidScriptContext}, android_dex_native::NativeAndroidDexHost};

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(env: *mut jni::sys::JNIEnv, surface: jni::sys::jobject) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}
pub(crate) struct NativeWindow(*mut c_void);
impl NativeWindow {
    fn from_surface(env: &mut JNIEnv<'_>, surface: &JObject<'_>) -> io::Result<Self> {
        let raw = unsafe { ANativeWindow_fromSurface(env.get_native_interface(), surface.as_raw()) };
        if raw.is_null() { return Err(io::Error::other("Surface has no native window")); }
        Ok(Self(raw))
    }
    pub fn as_ptr(&self) -> *mut c_void { self.0 }
}
impl Drop for NativeWindow {
    fn drop(&mut self) { unsafe { ANativeWindow_release(self.0); } }
}

struct NativeHost {
    activity: Rc<AndroidActivity>,
    choosers: Rc<RefCell<Choosers>>,
    runtime: Option<ClientRuntime>,
    surface: Option<Rc<AndroidSurface>>,
    sdk: i32,
    phone: Option<i32>,
    local: PathBuf,
    external: PathBuf,
    cache: PathBuf,
    startup: ClientStartup,
    landscape: bool,
    // Android IDs are 0..31. Reserve 32 for the mouse's primary contact.
    contacts: u64,
    mouse_buttons: i32,
}
impl NativeHost {
    fn new(activity: Rc<AndroidActivity>) -> io::Result<Self> {
        Ok(Self {
            sdk: activity.sdk_version()?, phone: activity.phone_type()?,
            local: activity.local_storage_directory()?, external: activity.external_files_directory()?,
            cache: activity.cache_directory()?, activity, runtime: None, surface: None,
            choosers: Rc::new(RefCell::new(Choosers::default())),
            startup: ClientStartup { mobile: true, ios: false, scale_addition: 0.0 },
            landscape: false,
            contacts: 0, mouse_buttons: 0,
        })
    }
    fn outcome(&mut self, outcome: ClientOutcome) -> io::Result<()> {
        if outcome == ClientOutcome::Exit {
            self.runtime.as_mut().unwrap().result().map_err(|e| io::Error::other(e.to_string()))?;
            self.activity.finish()?;
        }
        Ok(())
    }
    fn attach(&mut self, window: NativeWindow) -> io::Result<()> {
        if self.runtime.is_none() {
            let config = DesktopConfig {
                data_directory: Some(self.external.clone()),
                assets: self.activity.install_assets()?,
                core_profile: false, gl: (3, 0), ..DesktopConfig::default()
            };
            let services = Box::new(AndroidClientServices {
                activity: self.activity.clone(), choosers: self.choosers.clone(),
                directory: self.external.clone(),
            });
            self.runtime = Some(ClientRuntime::with_startup(config, services, self.startup));
        }
        if let Some(surface) = &self.surface {
            surface.bind_window(window, self.activity.density()?)?;
            let size = surface.inner_size();
            let density = surface.scale_factor();
            self.input(ClientInput::ScaleChanged(density))?;
            return self.resize_client(size.width as i32, size.height as i32);
        }
        let surface = Rc::new(AndroidSurface::new(window, self.activity.clone(), self.activity.density()?)?);
        let gl = surface.gl();
        self.runtime.as_mut().unwrap().attach_surface(surface.clone(), gl)
            .map_err(|e| io::Error::other(e.to_string()))?;
        self.surface = Some(surface);
        Ok(())
    }
    fn detach(&mut self) -> io::Result<()> {
        // Ordinary SurfaceHolder loss is NOT ClientRuntime::detach_surface:
        // its future/Application and GPU resources retain this exact context.
        self.input(ClientInput::FocusLost)?;
        self.surface.as_ref().unwrap().release_window()
    }
    fn input(&mut self, event: ClientInput) -> io::Result<()> {
        if let Some(runtime) = &mut self.runtime {
            if runtime.is_loaded() && self.surface.as_ref().is_some_and(|surface| surface.has_window()) {
                match &event {
                    ClientInput::Touch(touch) => {
                        // A DOWN during asset loading or prior to a focus change
                        // has no matching gesture in the shared client.
                        let bit = 1u64 << touch.id;
                        match touch.phase {
                            // AndroidInput.maxTouches
                            Phase::Started if self.contacts.count_ones() == 20 => return Ok(()),
                            Phase::Started => self.contacts |= bit,
                            _ if self.contacts & bit == 0 => return Ok(()),
                            Phase::Ended | Phase::Cancelled => self.contacts &= !bit,
                            Phase::Moved => {}
                        }
                    }
                    ClientInput::FocusLost => {
                        self.contacts = 0;
                        self.mouse_buttons = 0;
                    }
                    _ => {}
                }
                let outcome = runtime.input(event);
                self.outcome(outcome)?;
            }
        }
        Ok(())
    }
    fn mouse(&mut self, x: f32, y: f32, buttons: i32) -> io::Result<()> {
        // Android reports the same transition through both touch and generic
        // motion callbacks. Dispatch each changed button once, including chords.
        let changed = self.mouse_buttons ^ buttons;
        self.mouse_buttons = buttons;
        let location = position(x, y);
        // Keep primary drags and long presses on the same gesture path as
        // fingers. It dispatches scene clicks before world interactions.
        if (buttons | changed) & 1 != 0 {
            let phase = if changed & 1 == 0 { Phase::Moved }
                else if buttons & 1 != 0 { Phase::Started } else { Phase::Ended };
            self.input(ClientInput::Touch(ClientTouch { id: 32, location, phase }))?;
        } else {
            self.input(ClientInput::PointerMoved(location))?;
        }
        for (mask, button) in [(2, MouseButton::Right), (4, MouseButton::Middle),
            (8, MouseButton::Back), (16, MouseButton::Forward)]
        {
            if changed & mask != 0 {
                let state = if buttons & mask == 0 { ElementState::Released } else { ElementState::Pressed };
                self.input(ClientInput::Button { button, state })?;
            }
        }
        Ok(())
    }
}
// Arc truncates MotionEvent coordinates and uses height - 1 - y. The shared
// client performs the height - y transform for both pointers and touches.
fn position(x: f32, y: f32) -> PhysicalPosition {
    PhysicalPosition::new(x.trunc() as f64, y.trunc() as f64 + 1.0)
}
impl AndroidHost for NativeHost {
    type ScriptContext = AndroidScriptContext<NativeAndroidDexHost>;
    type JarClassLoader = GlobalRef;
    fn sdk_version(&self) -> i32 { self.sdk }
    fn phone_type(&self) -> Option<i32> { self.phone }
    fn external_files_directory(&self) -> io::Result<PathBuf> { Ok(self.external.clone()) }
    fn local_storage_directory(&self) -> PathBuf { self.local.clone() }
    fn internal_files_directory(&self) -> PathBuf { self.local.clone() }
    fn cache_directory(&self) -> PathBuf { self.cache.clone() }
    fn install_crash_handler(&mut self) -> io::Result<()> { self.activity.install_crash_handler() }
    fn set_scale_addition(&mut self, addition: f32) { self.startup.scale_addition = addition; }
    fn initialize_client(&mut self, config: &AndroidConfiguration) -> io::Result<()> {
        // Actual runtime construction waits until migration sets data_directory.
        self.activity.configure_client(config)
    }
    fn set_data_directory(&mut self, directory: &Path) -> io::Result<()> {
        self.external = directory.to_owned(); Ok(())
    }
    fn pause_client(&mut self) -> io::Result<()> {
        self.input(ClientInput::FocusLost)?;
        if let Some(runtime) = &mut self.runtime {
            let outcome = runtime.pause(true);
            self.outcome(outcome)?;
        }
        Ok(())
    }
    fn resume_client(&mut self) -> io::Result<()> {
        if let Some(runtime) = &mut self.runtime {
            let outcome = runtime.resume();
            self.outcome(outcome)?;
        }
        Ok(())
    }
    fn resize_client(&mut self, width: i32, height: i32) -> io::Result<()> {
        if let Some(surface) = &self.surface { surface.resize(width as u32, height as u32); }
        self.input(ClientInput::Resize { width: width as u32, height: height as u32 })
    }
    fn render_client(&mut self, _delta_seconds: f32) -> io::Result<()> {
        // ClientRuntime owns wall-clock delta and scheduling, not the JNI caller.
        let runtime = self.runtime.as_mut().unwrap();
        let outcome = if runtime.loading_surface().is_some() {
            runtime.poll_loading()
        } else {
            runtime.input(ClientInput::RedrawRequested)
        };
        self.outcome(outcome)?;
        let runtime = self.runtime.as_ref().unwrap();
        if runtime.is_loaded() {
            let landscape = runtime.force_landscape();
            if landscape != self.landscape {
                self.activity.set_requested_orientation(if landscape {
                    Orientation::SensorLandscape
                } else { Orientation::User })?;
                self.landscape = landscape;
            }
        }
        Ok(())
    }
    fn dispose_client(&mut self) -> io::Result<()> {
        if let Some(mut runtime) = self.runtime.take() {
            // Activity destruction is terminal, unlike window detachment.
            if runtime.loading_surface().is_some() { runtime.cancel_loading(); }
            runtime.dispose();
            runtime.result().map_err(|error| io::Error::other(error.to_string()))?;
        }
        self.surface = None;
        Ok(())
    }
    fn touch_client(&mut self, event: Touch) -> io::Result<()> {
        self.input(ClientInput::Touch(ClientTouch {
            id: event.pointer as u64, location: position(event.x, event.y),
            phase: match event.phase { TouchPhase::Down => Phase::Started, TouchPhase::Dragged => Phase::Moved,
                TouchPhase::Up => Phase::Ended, TouchPhase::Cancelled => Phase::Cancelled },
        }))
    }
    fn key_client(&mut self, code: i32, down: bool) -> io::Result<()> {
        self.input(ClientInput::Key { code: key_code(code),
            state: if down { ElementState::Pressed } else { ElementState::Released },
            repeat: false, text: None })
    }
    fn text_client(&mut self, text: &str) -> io::Result<()> { self.input(ClientInput::ImeCommit(text.into())) }
    fn move_task_to_back(&mut self, non_root: bool) -> io::Result<()> { self.activity.move_task_to_back(non_root) }
    fn set_requested_orientation(&mut self, value: Orientation) -> io::Result<()> { self.activity.set_requested_orientation(value) }
    fn permission_granted(&self, permission: &str) -> io::Result<bool> { self.activity.permission_granted(permission) }
    fn request_permissions(&mut self, permissions: &[&str], code: i32) -> io::Result<()> {
        self.activity.request_permissions(permissions, code)
    }
    fn start_document_activity(&mut self, intent: &DocumentIntent) -> io::Result<i32> { self.activity.start_document_activity(intent) }
    fn show_legacy_file_chooser(&mut self, params: &FileChooserParams) -> io::Result<i32> {
        self.activity.show_legacy_file_chooser_at(params, &self.choosers.borrow().directory(params.request_id))
    }
    fn cancel_choose(&mut self, params: &FileChooserParams) { self.choosers.borrow_mut().cancel(params.request_id); }
    fn log_error(&self, error: &io::Error) { eprintln!("AndroidLauncher: {error}"); }
    fn read_content_uri(&mut self, uri: &str) -> io::Result<Vec<u8>> { self.activity.read_content_uri(uri) }
    fn write_content_uri(&mut self, uri: &str, mode: &str, bytes: &[u8]) -> io::Result<()> { self.activity.write_content_uri(uri, mode, bytes) }
    fn choose_result(&mut self, params: &FileChooserParams, files: Vec<ContentUri>) -> io::Result<()> {
        self.choosers.borrow_mut().selected(&self.activity, &self.cache, params, files);
        Ok(())
    }
    fn consume_intent_data(&mut self) -> io::Result<()> { self.activity.consume_intent_data() }
    fn confirm_connect(&mut self, host: &str, port: u16) -> io::Result<()> {
        let runtime = self.runtime.as_ref().unwrap();
        let message = runtime.localized("servers.connect.confirm").replace("{0}", host)
            .replace("[accent]", "").replace("[]", "");
        self.activity.confirm_connect(host, port, &runtime.localized("confirm"), &message,
            &runtime.localized("cancel"), &runtime.localized("ok"))
    }
    fn import_file(&mut self, file: &Path) -> io::Result<()> { self.runtime.as_mut().unwrap().import_file(file) }
    fn load_dex_jar_child_first(&mut self, jar: &Path, parent: Option<&GlobalRef>) -> io::Result<GlobalRef> {
        self.activity.with_env(|env, activity| {
            let parent = match parent {
                Some(parent) => parent.clone(),
                None => {
                    let loader = env.call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
                    env.new_global_ref(loader)?
                }
            };
            let path = env.new_string(jar.to_str().unwrap())?;
            let loader = env.call_static_method(self.activity.class("mindustry/rust/AndroidDex"), "jar",
                "(Landroid/app/Activity;Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/ClassLoader;",
                &[JValue::Object(activity), JValue::Object(&path), JValue::Object(parent.as_obj())])?.l()?;
            env.new_global_ref(loader)
        })
    }
    fn enter_android_script_context(&mut self, cache: &Path) -> io::Result<Self::ScriptContext> {
        android_rhino_context::enter(cache, &self.activity)
    }
}
thread_local! {
    static OWNER: RefCell<Option<AndroidLauncher<NativeHost>>> = const { RefCell::new(None) };
}
fn owner(action: impl FnOnce(&mut AndroidLauncher<NativeHost>) -> io::Result<()>) -> io::Result<()> {
    OWNER.with(|slot| action(slot.borrow_mut().as_mut().unwrap()))
}
// No Rust unwind crosses the JNI ABI. Java's installed crash handler receives
// failures on the same owner Looper; SDK exceptions remain Java exceptions.
fn boundary<'local>(env: &mut JNIEnv<'local>, action: impl FnOnce(&mut JNIEnv<'local>) -> io::Result<()>) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| action(env)));
    let error = match result {
        Ok(Ok(())) => return,
        Ok(Err(error)) => error.to_string(),
        Err(payload) => match payload.downcast_ref::<String>() {
            Some(text) => text.clone(),
            None => payload.downcast_ref::<&str>().copied().unwrap_or("Rust panic in Android host").to_owned(),
        },
    };
    if !env.exception_check().expect("JNI exception state") {
        env.throw_new("java/lang/RuntimeException", error).expect("JNI throw RuntimeException");
    }
}
fn string(env: &mut JNIEnv<'_>, text: JString<'_>) -> io::Result<String> {
    Ok(env.get_string(&text).map_err(io::Error::other)?.into())
}
fn optional_string(env: &mut JNIEnv<'_>, text: JString<'_>) -> io::Result<Option<String>> {
    if text.is_null() { Ok(None) } else { string(env, text).map(Some) }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeCreate(mut env: JNIEnv, _: JClass, activity: JObject) {
    boundary(&mut env, |env| {
        let activity = Rc::new(AndroidActivity::new(env, activity)?);
        let intent = activity.initial_intent()?;
        let mut launcher = AndroidLauncher::new(NativeHost::new(activity)?);
        launcher.on_create(intent)?;
        OWNER.with(|slot| *slot.borrow_mut() = Some(launcher));
        Ok(())
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeDestroy(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| {
        OWNER.with(|slot| slot.borrow_mut().take().unwrap().on_destroy())
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeSurfaceCreated(mut env: JNIEnv, _: JClass, surface: JObject) {
    boundary(&mut env, |env| {
        let window = NativeWindow::from_surface(env, &surface)?;
        owner(|launcher| launcher.host.attach(window))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeSurfaceChanged(mut env: JNIEnv, _: JClass, width: jint, height: jint) {
    boundary(&mut env, |_| owner(|launcher| launcher.on_surface_changed(width, height)));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeSurfaceDestroyed(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| owner(|launcher| launcher.host.detach()));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativePause(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| owner(AndroidLauncher::on_pause));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeResume(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| owner(AndroidLauncher::on_resume));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeFrame(mut env: JNIEnv, _: JClass, delta: jfloat) {
    boundary(&mut env, |_| owner(|launcher| {
        let requests = std::mem::take(&mut launcher.host.choosers.borrow_mut().commands);
        for request in requests {
            if let Err(error) = launcher.show_file_chooser(request.clone()) {
                launcher.host.choosers.borrow_mut().fail(request.request_id, error);
            }
        }
        launcher.on_frame(delta)?;
        if !launcher.client_loaded && launcher.host.runtime.as_ref().unwrap().is_finished() {
            launcher.on_client_load();
        }
        Ok(())
    }));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeTouch(mut env: JNIEnv, _: JClass, pointer: jint, x: jfloat, y: jfloat, phase: jint) {
    boundary(&mut env, |_| owner(|launcher| launcher.on_touch(Touch {
        pointer, x, y, phase: match phase { 0 => TouchPhase::Down, 1 => TouchPhase::Dragged,
            2 => TouchPhase::Up, 3 => TouchPhase::Cancelled, _ => unreachable!("Android touch phase") },
    })));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeFocusLost(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| owner(|launcher| launcher.host.input(ClientInput::FocusLost)));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeMouse(mut env: JNIEnv, _: JClass,
    x: jfloat, y: jfloat, buttons: jint)
{
    boundary(&mut env, |_| owner(|launcher| launcher.host.mouse(x, y, buttons)));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativePointerLeft(mut env: JNIEnv, _: JClass) {
    boundary(&mut env, |_| owner(|launcher| launcher.host.input(ClientInput::PointerLeft)));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeScroll(mut env: JNIEnv, _: JClass,
    horizontal: jfloat, vertical: jfloat)
{
    // ClientRuntime converts positive-up wheel deltas to Arc's positive-down scroll.
    boundary(&mut env, |_| owner(|launcher| launcher.host.input(ClientInput::Scroll(
        MouseScrollDelta::LineDelta(horizontal, vertical)))));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeModifiers(mut env: JNIEnv, _: JClass,
    control: jboolean, shift: jboolean, alt: jboolean, meta: jboolean)
{
    boundary(&mut env, |_| owner(|launcher| launcher.host.input(ClientInput::Modifiers(ModifiersState {
        control: control == JNI_TRUE, shift: shift == JNI_TRUE, alt: alt == JNI_TRUE,
        super_key_pressed: meta == JNI_TRUE,
    }))));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeKey(mut env: JNIEnv, _: JClass, code: jint, down: jboolean) {
    boundary(&mut env, |_| owner(|launcher| launcher.on_key(code, down == JNI_TRUE)));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativePreedit(mut env: JNIEnv, _: JClass,
    text: JString, cursor: jint)
{
    boundary(&mut env, |env| {
        let text = string(env, text)?;
        let event = if text.is_empty() {
            ClientInput::ImeCancel
        } else {
            ClientInput::ImePreedit { text, cursor: Some((cursor as usize, cursor as usize)) }
        };
        owner(|launcher| launcher.host.input(event))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeText(mut env: JNIEnv, _: JClass, text: JString) {
    boundary(&mut env, |env| {
        let text = string(env, text)?;
        owner(|launcher| launcher.on_text(&text))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeNewIntent(mut env: JNIEnv, _: JClass,
    uri: JString, path: JString, scheme: JString, host: JString, port: jint)
{
    boundary(&mut env, |env| {
        let intent = IntentData { source: ContentUri { uri: string(env, uri)?, path: string(env, path)? },
            scheme: optional_string(env, scheme)?, host: optional_string(env, host)?, port };
        owner(|launcher| launcher.on_new_intent(intent))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeConfirmConnect(mut env: JNIEnv, _: JClass, host: JString, port: jint) {
    boundary(&mut env, |env| {
        let host = string(env, host)?;
        let port = u16::try_from(port).map_err(io::Error::other)?;
        owner(|launcher| launcher.host.runtime.as_mut().unwrap().connect(host, port))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativeDocumentResult(mut env: JNIEnv, _: JClass,
    request: jint, ok: jboolean, uris: JObjectArray, paths: JObjectArray)
{
    boundary(&mut env, |env| {
        let mut files = Vec::new();
        for index in 0..env.get_array_length(&uris).map_err(io::Error::other)? {
            let uri = env.get_object_array_element(&uris, index).map_err(io::Error::other)?;
            let path = env.get_object_array_element(&paths, index).map_err(io::Error::other)?;
            files.push(ContentUri { uri: string(env, uri.into())?, path: string(env, path.into())? });
        }
        let first = files.first().cloned();
        owner(|launcher| launcher.on_activity_result(request, ok == JNI_TRUE, first, Some(files)))
    });
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_mindustry_rust_RustActivity_nativePermissionsResult(mut env: JNIEnv, _: JClass,
    request: jint, granted: JBooleanArray)
{
    boundary(&mut env, |env| {
        let mut values = vec![0; env.get_array_length(&granted).map_err(io::Error::other)? as usize];
        env.get_boolean_array_region(&granted, 0, &mut values).map_err(io::Error::other)?;
        let granted: Vec<_> = values.into_iter().map(|value| value == JNI_TRUE).collect();
        owner(|launcher| launcher.on_request_permissions_result(request, &granted))
    });
}
fn key_code(code: i32) -> KeyCode {
    use KeyCode::*;
    match code {
        4 | 111 => Escape, 19 => ArrowUp, 20 => ArrowDown, 21 => ArrowLeft, 22 => ArrowRight,
        7 | 144 => Digit0, 8 | 145 => Digit1, 9 | 146 => Digit2, 10 | 147 => Digit3,
        11 | 148 => Digit4, 12 | 149 => Digit5, 13 | 150 => Digit6, 14 | 151 => Digit7,
        15 | 152 => Digit8, 16 | 153 => Digit9,
        26 => Power,
        29 => KeyA, 30 => KeyB, 31 => KeyC, 32 => KeyD, 33 => KeyE, 34 => KeyF,
        35 => KeyG, 36 => KeyH, 37 => KeyI, 38 => KeyJ, 39 => KeyK, 40 => KeyL,
        41 => KeyM, 42 => KeyN, 43 => KeyO, 44 => KeyP, 45 => KeyQ, 46 => KeyR,
        47 => KeyS, 48 => KeyT, 49 => KeyU, 50 => KeyV, 51 => KeyW, 52 => KeyX,
        53 => KeyY, 54 => KeyZ,
        55 | 159 => Comma, 56 | 158 => Period, 57 => AltLeft, 58 => AltRight,
        59 => ShiftLeft, 60 => ShiftRight, 61 => Tab, 62 => Space, 66 => Enter,
        67 => Backspace, 68 => Backquote, 69 | 156 => Minus, 70 | 161 => Equal,
        71 => BracketLeft, 72 => BracketRight, 73 => Backslash, 74 => Semicolon,
        75 => Quote, 76 | 154 => Slash, 81 | 157 => NumpadAdd, 82 => ContextMenu,
        91 => AudioVolumeMute, 92 => PageUp, 93 => PageDown, 112 => Delete,
        113 => ControlLeft, 114 => ControlRight, 115 => CapsLock, 116 => ScrollLock,
        117 => SuperLeft, 118 => SuperRight, 120 => PrintScreen, 121 => Pause,
        122 => Home, 123 => End, 124 => Insert,
        131 => F1, 132 => F2, 133 => F3, 134 => F4, 135 => F5, 136 => F6,
        137 => F7, 138 => F8, 139 => F9, 140 => F10, 141 => F11, 142 => F12,
        155 => NumpadMultiply, 160 => NumpadEnter,
        _ => Unidentified,
    }
}
