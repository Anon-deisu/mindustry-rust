// Source: android/src/mindustry/android/AndroidLauncher.java
use std::{
    collections::{BTreeMap, VecDeque},
    fs, io,
    path::{Path, PathBuf},
};

pub const PERMISSION_REQUEST_CODE: i32 = 1;
pub const READ_EXTERNAL_STORAGE: &str = "android.permission.READ_EXTERNAL_STORAGE";
pub const WRITE_EXTERNAL_STORAGE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";

#[derive(Clone, Debug)]
pub struct AndroidConfiguration {
    pub immersive: bool,
    pub hide_status_bar: bool,
    pub use_gl30: bool,
}
#[derive(Clone, Debug)]
pub struct FileChooserParams {
    pub request_id: u64,
    pub open: bool,
    pub extensions: Vec<String>,
    pub file_name: String,
    pub allow_multiple: bool,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    SensorLandscape,
    User,
}
#[derive(Clone, Copy, Debug)]
pub enum TouchPhase {
    Down,
    Dragged,
    Up,
    Cancelled,
}
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub pointer: i32,
    pub x: f32,
    pub y: f32,
    pub phase: TouchPhase,
}

/// Required Android SDK and canonical ClientLauncher operations. No desktop
/// backend or default implementation is substituted for an absent JNI owner.
pub trait AndroidHost {
    type ScriptContext;
    type JarClassLoader;
    fn sdk_version(&self) -> i32;
    fn phone_type(&self) -> Option<i32>;
    fn external_files_directory(&self) -> io::Result<PathBuf>;
    fn local_storage_directory(&self) -> PathBuf;
    fn cache_directory(&self) -> PathBuf;
    fn install_crash_handler(&mut self) -> io::Result<()>;
    fn set_scale_addition(&mut self, addition: f32);
    fn initialize_client(&mut self, configuration: &AndroidConfiguration) -> io::Result<()>;
    fn set_data_directory(&mut self, directory: &Path) -> io::Result<()>;
    fn pause_client(&mut self) -> io::Result<()>;
    fn resume_client(&mut self) -> io::Result<()>;
    fn resize_client(&mut self, width: i32, height: i32) -> io::Result<()>;
    fn render_client(&mut self, delta_seconds: f32) -> io::Result<()>;
    fn dispose_client(&mut self) -> io::Result<()>;
    fn touch_client(&mut self, event: Touch) -> io::Result<()>;
    fn key_client(&mut self, android_key_code: i32, down: bool) -> io::Result<()>;
    fn text_client(&mut self, text: &str) -> io::Result<()>;
    fn move_task_to_back(&mut self, non_root: bool) -> io::Result<()>;
    fn set_requested_orientation(&mut self, orientation: Orientation) -> io::Result<()>;
    fn permission_granted(&self, permission: &str) -> io::Result<bool>;
    fn request_permissions(&mut self, permissions: &[&str], code: i32) -> io::Result<()>;
    fn start_document_activity(&mut self, intent: &DocumentIntent) -> io::Result<i32>;
    fn show_legacy_file_chooser(&mut self, params: &FileChooserParams) -> io::Result<i32>;
    fn cancel_choose(&mut self, params: &FileChooserParams);
    fn log_error(&self, error: &io::Error);
    fn read_content_uri(&mut self, uri: &str) -> io::Result<Vec<u8>>;
    fn write_content_uri(&mut self, uri: &str, mode: &str, bytes: &[u8]) -> io::Result<()>;
    fn choose_result(
        &mut self,
        params: &FileChooserParams,
        files: Vec<ContentUri>,
    ) -> io::Result<()>;
    fn consume_intent_data(&mut self) -> io::Result<()>;
    fn confirm_connect(&mut self, host: &str, port: u16) -> io::Result<()>;
    fn import_file(&mut self, file: &Path) -> io::Result<()>;
    fn load_dex_jar_child_first(
        &mut self,
        jar: &Path,
        parent: Option<&Self::JarClassLoader>,
    ) -> io::Result<Self::JarClassLoader>;
    fn internal_files_directory(&self) -> PathBuf;
    fn enter_android_script_context(&mut self, cache_directory: &Path) -> io::Result<Self::ScriptContext>;
}

enum Posted<H: AndroidHost> {
    ClientLoadIntent(IntentData),
    Connect(String, u16),
    Import(PathBuf),
    LegacyChooser(FileChooserParams),
    PermissionCallback(Box<dyn FnOnce(&mut H) -> io::Result<()>>),
    Choose {
        delay: u8,
        params: FileChooserParams,
        files: Vec<ContentUri>,
    },
}
pub struct AndroidLauncher<H: AndroidHost> {
    pub host: H,
    pub double_scale_tablets: bool,
    pub client_loaded: bool,
    chooser: Option<FileChooserParams>,
    permission_callback: Option<Box<dyn FnOnce(&mut H) -> io::Result<()>>>,
    posted: VecDeque<Posted<H>>,
    document_requests: BTreeMap<i32, FileChooserParams>,
    next_import: u64,
}
impl<H: AndroidHost> AndroidLauncher<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            double_scale_tablets: true,
            client_loaded: false,
            chooser: None,
            permission_callback: None,
            posted: VecDeque::new(),
            document_requests: BTreeMap::new(),
            next_import: 0,
        }
    }
    pub fn on_create(&mut self, intent: Option<IntentData>) -> io::Result<()> {
        self.host.install_crash_handler()?;
        if self.double_scale_tablets && self.host.phone_type() == Some(0) {
            self.host.set_scale_addition(0.5);
        }
        self.host.initialize_client(&AndroidConfiguration {
            immersive: true,
            hide_status_bar: true,
            use_gl30: true,
        })?;
        if let Some(intent) = intent {
            self.posted.push_back(Posted::ClientLoadIntent(intent));
        }
        // Upstream logs storage migration failures while retaining the running client.
        if let Err(error) = self.migrate_storage() { self.host.log_error(&error); }
        Ok(())
    }
    fn migrate_storage(&mut self) -> io::Result<()> {
        let data = self.host.external_files_directory()?;
        self.host.set_data_directory(&data)?;
        let cache = data.join("cache");
        if cache.exists() {
            if let Err(error) = fs::remove_dir_all(&cache) { self.host.log_error(&error); }
        }
        let local = self.host.local_storage_directory();
        if !local.join("files_moved").exists() {
            fs::create_dir_all(&data)?;
            for entry in fs::read_dir(&local)? {
                let entry = entry?;
                copy_path(&entry.path(), &data.join(entry.file_name()))?;
            }
            fs::write(
                local.join("files_moved"),
                format!("files moved to {}", data.display()),
            )?;
            fs::write(local.join("files_moved_103"), "files moved again")?;
        }
        Ok(())
    }
    pub fn on_client_load(&mut self) {
        self.client_loaded = true;
    }
    pub fn on_pause(&mut self) -> io::Result<()> {
        self.host.pause_client()
    }
    pub fn on_resume(&mut self) -> io::Result<()> {
        self.host.resume_client()
    }
    pub fn on_destroy(&mut self) -> io::Result<()> {
        self.host.dispose_client()
    }
    pub fn on_surface_changed(&mut self, width: i32, height: i32) -> io::Result<()> {
        self.host.resize_client(width, height)
    }
    pub fn on_frame(&mut self, delta_seconds: f32) -> io::Result<()> {
        let tasks = self.posted.len();
        for _ in 0..tasks {
            match self.posted.pop_front().unwrap() {
                Posted::ClientLoadIntent(intent) if self.client_loaded => {
                    self.handle_intent(intent)?
                }
                task @ Posted::ClientLoadIntent(_) => self.posted.push_back(task),
                Posted::Choose {
                    delay,
                    params,
                    files,
                } if delay > 1 => self.posted.push_back(Posted::Choose {
                    delay: delay - 1,
                    params,
                    files,
                }),
                Posted::Choose { params, files, .. } => self.host.choose_result(&params, files)?,
                Posted::Connect(host, port) => self.host.confirm_connect(&host, port)?,
                Posted::Import(file) => self.host.import_file(&file)?,
                Posted::LegacyChooser(params) => {
                    let request = self.host.show_legacy_file_chooser(&params)?;
                    self.document_requests.insert(request, params);
                }
                Posted::PermissionCallback(callback) => callback(&mut self.host)?,
            }
        }
        self.host.render_client(delta_seconds)
    }
    pub fn on_touch(&mut self, touch: Touch) -> io::Result<()> {
        self.host.touch_client(touch)
    }
    pub fn on_key(&mut self, code: i32, down: bool) -> io::Result<()> {
        self.host.key_client(code, down)
    }
    pub fn on_text(&mut self, text: &str) -> io::Result<()> {
        self.host.text_client(text)
    }
    pub fn hide(&mut self) -> io::Result<()> {
        self.host.move_task_to_back(true)
    }
    pub fn get_script_context(&mut self) -> io::Result<H::ScriptContext> {
        self.host
            .enter_android_script_context(&self.host.cache_directory())
    }
    pub fn begin_force_landscape(&mut self) -> io::Result<()> {
        self.host
            .set_requested_orientation(Orientation::SensorLandscape)
    }
    pub fn end_force_landscape(&mut self) -> io::Result<()> {
        self.host.set_requested_orientation(Orientation::User)
    }
    pub fn show_file_chooser(&mut self, params: FileChooserParams) -> io::Result<()> {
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
        } else if self.host.sdk_version() >= 23
            && (!self.host.permission_granted(WRITE_EXTERNAL_STORAGE)?
                || !self.host.permission_granted(READ_EXTERNAL_STORAGE)?)
        {
            let mut permissions = Vec::new();
            for permission in [WRITE_EXTERNAL_STORAGE, READ_EXTERNAL_STORAGE] {
                if !self.host.permission_granted(permission)? { permissions.push(permission); }
            }
            self.chooser = Some(params);
            self.host
                .request_permissions(&permissions, PERMISSION_REQUEST_CODE)?;
        } else {
            let request = self.host.show_legacy_file_chooser(&params)?;
            self.document_requests.insert(request, params);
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
        if !result_ok || data_uri.is_none() {
            self.host.cancel_choose(&params);
            return Ok(());
        }
        let files = match clip_data {
            Some(files) => files,
            None => vec![data_uri.unwrap()],
        };
        if files.is_empty() || files[0].path.contains("(invalid)") {
            self.host.cancel_choose(&params);
            return Ok(());
        }
        self.posted.push_back(Posted::Choose {
            delay: 2,
            params,
            files,
        });
        Ok(())
    }
    pub fn read_document(&mut self, file: &ContentUri) -> io::Result<Vec<u8>> {
        self.host.read_content_uri(&file.uri)
    }
    pub fn write_document(&mut self, file: &ContentUri, bytes: &[u8]) -> io::Result<()> {
        self.host.write_content_uri(&file.uri, "rwt", bytes)
    }
    pub fn on_request_permissions_result(
        &mut self,
        code: i32,
        grant_results: &[bool],
    ) -> io::Result<()> {
        if code == PERMISSION_REQUEST_CODE && grant_results.iter().all(|granted| *granted) {
            if let Some(params) = self.chooser.take() {
                self.posted.push_back(Posted::LegacyChooser(params));
            }
        } else if code == PERMISSION_REQUEST_CODE {
            if let Some(params) = self.chooser.take() { self.host.cancel_choose(&params); }
            if let Some(callback) = self.permission_callback.take() {
                self.posted.push_back(Posted::PermissionCallback(callback));
            }
        }
        Ok(())
    }
    pub fn set_permission_callback(
        &mut self,
        callback: impl FnOnce(&mut H) -> io::Result<()> + 'static,
    ) {
        self.permission_callback = Some(Box::new(callback));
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
        self.host.consume_intent_data()?;
        if intent
            .scheme
            .as_deref()
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("mindustry"))
        {
            if let Some(host) = intent.host.filter(|host| !host.is_empty()) {
                let port = if intent.port == -1 {
                    6567
                } else {
                    u16::try_from(intent.port).map_err(io::Error::other)?
                };
                self.posted.push_back(Posted::Connect(host, port));
            }
        } else {
            self.next_import += 1;
            let file = self.host.cache_directory().join(format!("imported-{}", self.next_import));
            fs::write(&file, self.host.read_content_uri(&intent.source.uri)?)?;
            self.posted.push_back(Posted::Import(file));
        }
        Ok(())
    }
    pub fn load_jar(&mut self, jar: &Path, parent: Option<&H::JarClassLoader>) -> io::Result<H::JarClassLoader> {
        // SecurityException must remain distinguishable from IOException; the SDK
        // bridge performs upstream's Android 14 private-cache retry before JNI translation.
        self.host.load_dex_jar_child_first(jar, parent)
    }
    /// The upstream Android override is intentionally empty; Android exports
    /// files through ACTION_CREATE_DOCUMENT, unlike iOS's activity sheet.
    pub fn share_file(&mut self, _file: &Path) {}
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
