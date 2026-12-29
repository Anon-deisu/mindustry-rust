// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSApplication.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
use crate::{
    ios_input::{IosInput, Touch, hid_key},
    startup::{Drawable, Scene},
    uikit::{UIKitHost, gl},
};
use mindustry::ui::file_chooser::{FileChooser, FileChooserRequest};
use mindustry_client::{MobileClientHost, MobileConfig, PlatformRequest};
use std::{collections::VecDeque, fs, io, path::PathBuf, rc::Rc};

enum Posted {
    Import(PathBuf),
    Chosen(Vec<PathBuf>),
    InstallLandscapeOverlay(u8),
}

pub struct IosLauncher {
    client: MobileClientHost,
    host: UIKitHost,
    pub client_loaded: bool,
    input: IosInput,
    scene: Scene,
    drawable: Drawable,
    scale: f64,
    chooser: Option<FileChooserRequest>,
    posted: VecDeque<Posted>,
    forced: bool,
    overlay_installed: bool,
    overlay_visible: bool,
}

impl IosLauncher {
    pub fn new(drawable: Drawable) -> io::Result<Self> {
        let host = UIKitHost;
        let scale = f64::from(
            host.device_idiom()
                .base_scale(&host.machine(), host.native_scale()),
        );
        let data = host.local_storage_directory();
        let cache = host.cache_directory();
        fs::create_dir_all(host.documents_directory())?;
        fs::create_dir_all(data.join("tmp"))?;
        fs::create_dir_all(&cache)?;
        let client = MobileClientHost::new(MobileConfig {
            assets: host.assets_directory(),
            local: data.clone(),
            data,
            cache,
            locale: host.system_locale(),
            username: host.username(),
            ios_version: host.ios_version(),
            gl,
            width: drawable.width as u32,
            height: drawable.height as u32,
            scale,
            safe_insets: drawable.safe_insets,
            framebuffer: drawable.framebuffer,
            clipboard: Rc::new(UIKitHost),
        })?;
        Ok(Self {
            host,
            client,
            scale,
            drawable,
            client_loaded: false,
            input: IosInput::default(),
            scene: Scene::Active(None),
            chooser: None,
            posted: VecDeque::new(),
            forced: false,
            overlay_installed: false,
            overlay_visible: false,
        })
    }

    pub fn scene_will_resign_active(&mut self, now_ns: u64) -> io::Result<()> {
        if matches!(self.scene, Scene::Active(_)) {
            self.scene = Scene::Paused;
            if self.client_loaded {
                self.release_input(now_ns)?;
            }
            self.client.pause(now_ns)?;
        }
        Ok(())
    }

    fn release_input(&mut self, now_ns: u64) -> io::Result<()> {
        for key in self.input.take_keys() {
            self.client.key(key, false)?;
        }
        self.input.cancel();
        self.client.mobile_cancel(now_ns)
    }

    fn accepts_input(&self) -> bool {
        self.client_loaded && !self.overlay_visible && matches!(self.scene, Scene::Active(_))
    }

    pub fn scene_did_become_active(&mut self) -> io::Result<()> {
        if self.scene == Scene::Paused {
            self.scene = Scene::Active(None);
            self.client.resume()?;
        }
        Ok(())
    }

    pub fn application_will_terminate(&mut self, now_ns: u64) -> io::Result<()> {
        if self.scene != Scene::Disposed {
            self.scene_will_resign_active(now_ns)?;
            self.scene = Scene::Disposed;
            self.client.dispose()?;
        }
        Ok(())
    }

    pub fn drawable_size_changed(&mut self, drawable: Drawable) -> io::Result<()> {
        if self.drawable != drawable {
            self.drawable = drawable;
            self.client.resize(
                drawable.width as u32,
                drawable.height as u32,
                self.scale,
                drawable.safe_insets,
                drawable.framebuffer,
            )?;
        }
        Ok(())
    }

    pub fn run_app_tasks(&mut self, now_ns: u64) -> io::Result<()> {
        if self.client_loaded && matches!(self.scene, Scene::Active(_)) {
            self.client.run_app_tasks()?;
            self.process_posted(now_ns)?;
        }
        Ok(())
    }

    pub fn touch(&mut self, touch: Touch) -> io::Result<()> {
        if self.accepts_input() {
            if let Some(event) = self.input.touch(touch) {
                self.client.mobile_touch(event)?;
            }
        }
        Ok(())
    }

    pub fn key(&mut self, usage: i32, down: bool, characters: Option<&str>) -> io::Result<()> {
        use mindustry::input::Key;
        if self.accepts_input() {
            if let Some(key) = hid_key(usage) {
                self.input.key(key, down);
                self.client.key(key, down)?;
                if let Some(text) = characters {
                    let typed = match key {
                        Key::Del => "\u{8}",
                        Key::ForwardDel => "\u{7f}",
                        Key::Enter => "\r",
                        _ if text.encode_utf16().count() == 1 => text,
                        _ => return Ok(()),
                    };
                    self.client.text(typed)?;
                }
            }
        }
        Ok(())
    }

    pub fn insert_text(&mut self, text: &str) -> io::Result<()> {
        if self.accepts_input() {
            self.client.text(text)?;
        }
        Ok(())
    }

    pub fn text_input_result(&mut self, result: Option<String>) -> io::Result<()> {
        if self.chooser.as_ref().is_some_and(|params| !params.open) {
            return match result {
                Some(name) => self.export_name_accepted(&name),
                None => self.cancel_file_chooser(),
            };
        }
        self.client.text_input_result(result)
    }

    pub fn frame(&mut self, now_ns: u64) -> io::Result<()> {
        let Some(delta_seconds) = self.scene.frame_delta(now_ns) else {
            return Ok(());
        };
        for request in self
            .client
            .frame(now_ns, delta_seconds, self.drawable.framebuffer)?
        {
            match request {
                PlatformRequest::ClientLoaded => {
                    self.client_loaded = true;
                    self.posted.push_back(Posted::InstallLandscapeOverlay(2));
                }
                PlatformRequest::Exit => {
                    self.application_will_terminate(now_ns)?;
                    self.host.exit();
                }
                PlatformRequest::Choose(params) => self.show_file_chooser(params)?,
                PlatformRequest::FileWritten { path, success } => {
                    if success {
                        self.host.present_activity_sheet(&path);
                    }
                }
                PlatformRequest::Share(file) => self.host.present_activity_sheet(&file),
                PlatformRequest::ForceLandscape(force) => {
                    self.forced = force;
                    self.host.set_orientation_mask(force);
                }
                PlatformRequest::ShowKeyboard(visible) => self.host.show_keyboard(visible),
                PlatformRequest::TextInput(input) => self.host.text_input(&input)?,
                PlatformRequest::OpenUrl(url) => self.host.open_url(&url),
                PlatformRequest::Hide => {} // Platform.hide has no iOS override.
            }
        }
        Ok(())
    }

    fn process_posted(&mut self, now_ns: u64) -> io::Result<()> {
        for _ in 0..self.posted.len() {
            match self.posted.pop_front().unwrap() {
                Posted::Import(path) => self.client.import_file(&path)?,
                Posted::Chosen(files) => self.client.file_result(Ok(files))?,
                Posted::InstallLandscapeOverlay(delay) if delay > 1 => {
                    self.posted
                        .push_back(Posted::InstallLandscapeOverlay(delay - 1));
                }
                Posted::InstallLandscapeOverlay(_) => self.overlay_installed = true,
            }
        }
        let visible = self.overlay_installed && self.forced && self.host.is_portrait();
        if self.overlay_visible != visible {
            if visible {
                self.release_input(now_ns)?;
            }
            self.client.set_landscape_overlay(visible);
            self.overlay_visible = visible;
        }
        Ok(())
    }

    fn show_file_chooser(&mut self, params: FileChooserRequest) -> io::Result<()> {
        let bundle = self.client.bundle();
        if params.open {
            self.host
                .present_document_browser(params.allow_multiple, bundle.get("cancel").unwrap());
        } else {
            self.host.text_input(&mindustry::arc::input::TextInput {
                title: bundle.get("filename").unwrap().to_owned(),
                ..Default::default()
            })?;
        }
        self.chooser = Some(params);
        Ok(())
    }

    fn export_name_accepted(&mut self, name: &str) -> io::Result<()> {
        let params = self.chooser.take().unwrap();
        let result = FileChooser::ios_export_path(
            &self.host.local_storage_directory().join("tmp"),
            name,
            &params.extensions[0],
        );
        // UI.loadAnd writes later. Only FileWritten can present the share sheet.
        self.client.file_result(Ok(vec![result]))
    }

    pub fn did_pick_documents(&mut self, files: Vec<PathBuf>) {
        self.chooser = None;
        self.posted.push_back(Posted::Chosen(files));
    }

    pub fn document_error(&mut self, message: String) {
        self.client.show_exception(&io::Error::other(message));
    }

    pub fn cancel_file_chooser(&mut self) -> io::Result<()> {
        self.chooser = None;
        self.client.file_result(Ok(Vec::new()))
    }

    pub fn open_url(&mut self, file: PathBuf) {
        self.posted.push_back(Posted::Import(file));
    }
}
