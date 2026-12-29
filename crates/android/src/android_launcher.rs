// Source: android/src/mindustry/android/AndroidLauncher.java
// Source: Arc/backends/backend-android/src/arc/backend/android/AndroidGraphics.java
use crate::{
    android_input::{AndroidInput, FrameClock, KeyboardEvent, Motion, Touch},
    jni_host::JniAndroidHost,
};
use mindustry::ui::file_chooser::FileChooserRequest;
use mindustry_client::{MobileClientHost, MobileConfig, PlatformRequest};
use std::{
    collections::{BTreeMap, VecDeque},
    ffi::{CString, c_char, c_void},
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

const PERMISSION_REQUEST_CODE: i32 = 1;
const READ_EXTERNAL_STORAGE: &str = "android.permission.READ_EXTERNAL_STORAGE";
const WRITE_EXTERNAL_STORAGE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
    fn eglGetCurrentDisplay() -> *mut c_void;
    fn eglGetCurrentContext() -> *mut c_void;
    fn eglQueryContext(
        display: *mut c_void,
        context: *mut c_void,
        attribute: i32,
        value: *mut i32,
    ) -> u32;
}
#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *const c_void;
}

fn gl_loader() -> fn(&str) -> *const c_void {
    const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
    let mut version = 0;
    unsafe {
        eglQueryContext(
            eglGetCurrentDisplay(),
            eglGetCurrentContext(),
            EGL_CONTEXT_CLIENT_VERSION,
            &mut version,
        );
    }
    if version == 2 { gl::<2> } else { gl::<3> }
}

fn gl<const VERSION: i32>(name: &str) -> *const c_void {
    // GLES exports core functions; EGL resolves per-driver extensions.
    static GLES2: OnceLock<usize> = OnceLock::new();
    static GLES3: OnceLock<usize> = OnceLock::new();
    let name = CString::new(name).unwrap();
    unsafe {
        let handle = if VERSION == 2 {
            *GLES2.get_or_init(|| dlopen(c"libGLESv2.so".as_ptr(), 2) as usize)
        } else {
            *GLES3.get_or_init(|| dlopen(c"libGLESv3.so".as_ptr(), 2) as usize)
        };
        let symbol = dlsym(handle as *mut c_void, name.as_ptr());
        if symbol.is_null() {
            eglGetProcAddress(name.as_ptr())
        } else {
            symbol
        }
    }
}

#[derive(Clone, Debug)]
pub struct DocumentIntent {
    pub action: &'static str,
    pub category: &'static str,
    pub mime_type: &'static str,
    pub title: String,
    pub allow_multiple: bool,
}
#[derive(Clone, Debug)]
pub struct ContentUri {
    pub uri: String,
    pub path: String,
}
#[derive(Clone, Debug)]
pub struct IntentData {
    pub source: ContentUri,
    pub scheme: Option<String>,
    pub host: Option<String>,
    pub port: i32,
}

enum Posted {
    ClientLoadIntent(IntentData),
    Connect(String, i32),
    Import(PathBuf),
    LegacyChooser(FileChooserRequest),
    CancelChooser,
    TextInputResult(Option<String>),
    Choose {
        delay: u8,
        request: i32,
        params: FileChooserRequest,
        files: Vec<ContentUri>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActivityState {
    Focused,
    Unfocused,
    Paused,
    Disposed,
}

// CPAL uses ndk-context for the lifetime of the client's Android audio streams.
// Field order drops the client first, then this registration, then its GlobalRef.
struct AudioContext;
impl Drop for AudioContext {
    fn drop(&mut self) {
        unsafe { ndk_context::release_android_context() }
    }
}

pub struct AndroidLauncher {
    pub client: MobileClientHost,
    _audio: AudioContext,
    host: JniAndroidHost,
    client_loaded: bool,
    input: AndroidInput,
    state: ActivityState,
    clock: FrameClock,
    chooser: Option<FileChooserRequest>,
    posted: VecDeque<Posted>,
    document_requests: BTreeMap<i32, FileChooserRequest>,
    exports: BTreeMap<PathBuf, ContentUri>,
}

impl AndroidLauncher {
    pub fn new(
        mut host: JniAndroidHost,
        intent: Option<IntentData>,
        width: i32,
        height: i32,
    ) -> io::Result<Self> {
        let data = prepare_data(&mut host)?;
        let chooser = host.cache_directory().join("chooser");
        if chooser.exists() {
            fs::remove_dir_all(chooser)?;
        }
        let (scale, safe_insets) = host.display()?;
        let config = MobileConfig {
            assets: host.assets()?,
            data,
            local: host.local_storage_directory(),
            cache: host.cache_directory(),
            locale: host.locale()?,
            username: host.system_property("user.name")?,
            android_api: host.sdk_version(),
            java_version: host.system_property("java.version")?,
            gl: gl_loader(),
            width: width as u32,
            height: height as u32,
            scale,
            safe_insets,
            framebuffer: 0,
            clipboard: host.activity.clone(),
        };
        host.activity.initialize_audio_context();
        let audio = AudioContext;
        let client = MobileClientHost::new(config)?;
        let mut input = AndroidInput::default();
        input.set_surface_height(height);
        Ok(Self {
            client,
            _audio: audio,
            host,
            input,
            client_loaded: false,
            state: ActivityState::Focused,
            clock: FrameClock::default(),
            chooser: None,
            posted: intent.into_iter().map(Posted::ClientLoadIntent).collect(),
            document_requests: BTreeMap::new(),
            exports: BTreeMap::new(),
        })
    }

    pub fn on_focus_changed(&mut self, focused: bool, now_ns: u64) -> io::Result<()> {
        match (self.state, focused) {
            (ActivityState::Focused, false) => self.state = ActivityState::Unfocused,
            (ActivityState::Unfocused, true) => {
                self.state = ActivityState::Focused;
                return Ok(());
            }
            _ => return Ok(()),
        }
        self.input.clear();
        if self.client_loaded {
            for key in self.input.take_held_keys() {
                self.client.key(key, false)?;
            }
            self.client.mobile_cancel(now_ns)?;
        }
        Ok(())
    }

    pub fn on_pause(&mut self, now_ns: u64) -> io::Result<()> {
        if matches!(self.state, ActivityState::Paused | ActivityState::Disposed) {
            return Ok(());
        }
        self.on_focus_changed(false, now_ns)?;
        self.state = ActivityState::Paused;
        self.client.pause(now_ns)
    }

    pub fn on_resume(&mut self) -> io::Result<()> {
        if self.state == ActivityState::Paused {
            self.state = ActivityState::Focused;
            self.clock.resume();
            self.client.resume()?;
        }
        Ok(())
    }

    pub fn on_destroy(&mut self, now_ns: u64) -> io::Result<()> {
        // An Activity destroyed while already stopped can have queued this
        // event after GLSurfaceView detached EGL from the render thread.
        if unsafe { eglGetCurrentContext().is_null() } {
            self.client.release_gl();
        }
        self.on_pause(now_ns)?;
        self.state = ActivityState::Disposed;
        self.client.dispose()
    }

    pub fn restore_gl(&mut self) -> io::Result<()> {
        self.client.restore_gl(gl_loader(), 0)
    }

    pub fn on_surface_changed(&mut self, width: i32, height: i32) -> io::Result<()> {
        self.input.set_surface_height(height);
        let (scale, safe_insets) = self.host.display()?;
        self.client
            .resize(width as u32, height as u32, scale, safe_insets, 0)
    }

    pub fn on_frame(&mut self, now_ns: u64) -> io::Result<()> {
        if matches!(self.state, ActivityState::Paused | ActivityState::Disposed) {
            return Ok(());
        }
        let delta_seconds = self.clock.frame(now_ns);
        if self.client_loaded {
            self.client.run_app_tasks()?;
        }
        for _ in 0..self.posted.len() {
            match self.posted.pop_front().unwrap() {
                Posted::ClientLoadIntent(intent) if self.client_loaded => {
                    self.handle_intent(intent)?
                }
                task @ Posted::ClientLoadIntent(_) => self.posted.push_back(task),
                Posted::Choose {
                    delay,
                    request,
                    params,
                    files,
                } if delay > 1 => {
                    self.posted.push_back(Posted::Choose {
                        delay: delay - 1,
                        request,
                        params,
                        files,
                    });
                }
                Posted::Choose {
                    request,
                    params,
                    files,
                    ..
                } => {
                    let result = self.stage_documents(request, &params, files);
                    self.client.file_result(result)?;
                }
                Posted::Connect(host, port) => self.client.confirm_connect(&host, port)?,
                Posted::Import(file) => self.client.import_file(&file)?,
                Posted::LegacyChooser(params) => self.show_legacy_chooser(&params)?,
                Posted::CancelChooser => self.client.file_result(Ok(Vec::new()))?,
                Posted::TextInputResult(result) => self.client.text_input_result(result)?,
            }
        }

        // AndroidGraphics orders posted tasks, keys and text, then pointer
        // events. The shared client alone advances MobileDriver and InputState.
        if self.client_loaded {
            while let Some(event) = self.input.next_key() {
                match event {
                    KeyboardEvent::Key(key, down) => self.client.key(key, down)?,
                    KeyboardEvent::Text(text) => self.client.text(&text)?,
                }
            }
            for sample in self.input.drain() {
                match sample {
                    Motion::Touch(event) => self.client.mobile_touch(event)?,
                    Motion::CancelAll { time_ns } => self.client.mobile_cancel(time_ns)?,
                    Motion::MouseMoved(position) => self.client.android_mouse_motion(position),
                    Motion::MouseButton {
                        position,
                        button,
                        down,
                    } => {
                        self.client.android_mouse_button(position, button, down);
                    }
                    Motion::Scroll {
                        horizontal,
                        vertical,
                    } => {
                        self.client.android_mouse_scroll(horizontal, vertical);
                    }
                }
            }
        }
        for request in self.client.frame(now_ns, delta_seconds, 0)? {
            match request {
                PlatformRequest::ClientLoaded => self.client_loaded = true,
                PlatformRequest::Exit => self.host.finish()?,
                PlatformRequest::ShowKeyboard(visible) => self.host.show_keyboard(visible)?,
                PlatformRequest::TextInput(input) => self.host.text_input(&input)?,
                PlatformRequest::Choose(params) => {
                    if let Err(error) = self.show_file_chooser(params) {
                        self.client.file_result(Err(error))?;
                    }
                }
                PlatformRequest::FileWritten { path, success } => {
                    let uri = self.exports.remove(&path).unwrap();
                    if success {
                        if let Err(error) = self.host.activity.write_document(&uri, &path) {
                            self.client.show_exception(&error);
                            self.host.log_error("Failed to export document", &error)?;
                        }
                    }
                    if path.is_file() {
                        fs::remove_file(path)?;
                    }
                }
                PlatformRequest::OpenUrl(url) => self.host.open_url(&url)?,
                PlatformRequest::ForceLandscape(force) => {
                    self.host.set_requested_orientation(force)?
                }
                // AndroidLauncher.shareFile is empty: exports use CREATE_DOCUMENT.
                PlatformRequest::Share(_) => {}
                PlatformRequest::Hide => self.host.move_task_to_back(true)?,
            }
        }
        Ok(())
    }

    pub fn accepts_input(&self) -> bool {
        self.client_loaded && self.state == ActivityState::Focused
    }
    pub fn on_touch(&mut self, touch: Touch, buttons: i32) {
        if self.accepts_input() {
            self.input.post_with_buttons(touch, buttons);
        }
    }
    pub fn on_hover(&mut self, x: i32, y: i32) {
        if self.accepts_input() {
            self.input.hover(x, y);
        }
    }
    pub fn on_scroll(&mut self, horizontal: f32, vertical: f32) {
        if self.accepts_input() {
            self.input.scroll(horizontal, vertical);
        }
    }
    pub fn on_key(&mut self, code: i32, down: bool, alt: bool) {
        if self.accepts_input() {
            self.input.key(code, down, alt);
        }
    }
    pub fn on_text(&mut self, text: String) {
        if self.accepts_input() {
            self.input.text(text);
        }
    }

    pub fn on_text_input_result(&mut self, result: Option<String>) {
        self.posted.push_back(Posted::TextInputResult(result));
    }

    fn show_legacy_chooser(&mut self, params: &FileChooserRequest) -> io::Result<()> {
        self.client
            .show_legacy_file_chooser(params, self.host.storage_home()?)
    }

    fn show_file_chooser(&mut self, params: FileChooserRequest) -> io::Result<()> {
        if self.host.sdk_version() >= 29 {
            let intent = DocumentIntent {
                action: if params.open {
                    "android.intent.action.OPEN_DOCUMENT"
                } else {
                    "android.intent.action.CREATE_DOCUMENT"
                },
                category: "android.intent.category.OPENABLE",
                mime_type: if !params.open
                    && params.extensions.len() == 1
                    && params.extensions[0] == "zip"
                {
                    "application/zip"
                } else {
                    "*/*"
                },
                title: params.file_name.clone(),
                allow_multiple: params.allow_multiple,
            };
            let request = self.host.start_document_activity(&intent)?;
            self.document_requests.insert(request, params);
        } else {
            let mut permissions = Vec::new();
            if self.host.sdk_version() >= 23 {
                for permission in [WRITE_EXTERNAL_STORAGE, READ_EXTERNAL_STORAGE] {
                    if !self.host.permission_granted(permission)? {
                        permissions.push(permission);
                    }
                }
            }
            if permissions.is_empty() {
                self.show_legacy_chooser(&params)?;
            } else {
                self.chooser = Some(params);
                self.host
                    .request_permissions(&permissions, PERMISSION_REQUEST_CODE)?;
            }
        }
        Ok(())
    }
    pub fn on_activity_result(
        &mut self,
        request: i32,
        result_ok: bool,
        data_uri: Option<ContentUri>,
        clip_data: Option<Vec<ContentUri>>,
    ) -> io::Result<()> {
        let params = self
            .document_requests
            .remove(&request)
            .ok_or_else(|| io::Error::other("Document activity has no file chooser request"))?;
        // AndroidLauncher requires data.getData() even when ClipData contains
        // the selected documents.
        if !result_ok {
            self.posted.push_back(Posted::CancelChooser);
            return Ok(());
        }
        let Some(data_uri) = data_uri else {
            self.posted.push_back(Posted::CancelChooser);
            return Ok(());
        };
        let files = clip_data.map_or_else(|| vec![data_uri], |files| files);
        if files.is_empty() || files[0].path.contains("(invalid)") {
            self.posted.push_back(Posted::CancelChooser);
            return Ok(());
        }
        self.posted.push_back(Posted::Choose {
            delay: 2,
            request,
            params,
            files,
        });
        Ok(())
    }

    /// Unlike an Android URI, an Arc file may be reopened by deferred editor
    /// tasks. Keep names and extensions, and isolate provider collisions.
    fn stage_documents(
        &mut self,
        request: i32,
        params: &FileChooserRequest,
        files: Vec<ContentUri>,
    ) -> io::Result<Vec<PathBuf>> {
        let directory = self
            .host
            .cache_directory()
            .join("chooser")
            .join(request.to_string());
        let mut local = Vec::new();
        let count = if params.allow_multiple {
            files.len()
        } else {
            1
        };
        for (index, file) in files.into_iter().take(count).enumerate() {
            let name = self.host.document_name(&file)?;
            let name = Path::new(&name)
                .file_name()
                .ok_or_else(|| io::Error::other("Missing document name"))?;
            let parent = directory.join(index.to_string());
            fs::create_dir_all(&parent)?;
            let path = parent.join(name);
            if params.open {
                self.host.activity.read_document(&file, &path)?;
            } else {
                self.exports.insert(path.clone(), file);
            }
            local.push(path);
        }
        Ok(local)
    }

    pub fn on_request_permissions_result(
        &mut self,
        code: i32,
        grant_results: &[bool],
    ) -> io::Result<()> {
        if code == PERMISSION_REQUEST_CODE {
            let params = self.chooser.take().unwrap();
            if grant_results.iter().all(|granted| *granted) {
                self.posted.push_back(Posted::LegacyChooser(params));
            } else {
                self.posted.push_back(Posted::CancelChooser);
            }
        }
        Ok(())
    }

    pub fn on_new_intent(&mut self, intent: IntentData) -> io::Result<()> {
        if self.client_loaded {
            self.handle_intent(intent)
        } else {
            self.posted.push_back(Posted::ClientLoadIntent(intent));
            Ok(())
        }
    }

    fn handle_intent(&mut self, intent: IntentData) -> io::Result<()> {
        if intent
            .scheme
            .as_deref()
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("mindustry"))
        {
            if let Some(host) = intent.host.filter(|host| !host.is_empty()) {
                let port = if intent.port == -1 { 6567 } else { intent.port };
                self.posted.push_back(Posted::Connect(host, port));
            }
        } else {
            let path = self.host.cache_directory().join("imported");
            match self.host.activity.read_document(&intent.source, &path) {
                Ok(()) => self.posted.push_back(Posted::Import(path)),
                Err(error) => self.host.log_error("Failed to import file", &error)?,
            }
        }
        Ok(())
    }
}

fn prepare_data(host: &mut JniAndroidHost) -> io::Result<PathBuf> {
    let local = host.local_storage_directory();
    let data = match host.external_files_directory() {
        Ok(data) => data,
        Err(error) => {
            host.log_error("Failed to set external data directory", &error)?;
            return Ok(local);
        }
    };
    let cache = data.join("cache");
    if cache.exists() {
        if let Err(error) = fs::remove_dir_all(&cache) {
            host.log_error("Failed to delete cached folder", &error)?;
        }
    }
    if !local.join("files_moved").exists() {
        let migration = (|| {
            fs::create_dir_all(&data)?;
            for entry in fs::read_dir(&local)? {
                let entry = entry?;
                copy_path(&entry.path(), &data.join(entry.file_name()))?;
            }
            fs::write(
                local.join("files_moved"),
                format!("files moved to {}", data.display()),
            )?;
            fs::write(local.join("files_moved_103"), "files moved again")
        })();
        if let Err(error) = migration {
            host.log_error("Failed to move files", &error)?;
        }
    }
    Ok(data)
}

fn copy_path(source: &Path, destination: &Path) -> io::Result<()> {
    if source.is_dir() {
        fs::create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_path(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}
