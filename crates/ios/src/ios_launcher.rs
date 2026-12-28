// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSApplication.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSFiles.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
// Source: core/src/mindustry/ClientLauncher.java
// Source: core/src/mindustry/ui/FileChooser.java
use crate::ios_input::{IosInput, Touch, hid_key};
use mindustry::arc::settings::Settings;
use mindustry::input::{
    Key, MobileAction,
    mobile_input::{MobileClient, MobileDriver},
};
use mindustry::ui::file_chooser::FileChooser;
pub use mindustry::ui::file_chooser::FileChooserParams;
use std::{
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceIdiom {
    Phone,
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientationMask {
    All,
    Landscape,
}

pub struct IosConfiguration {
    pub assets: PathBuf,
    pub documents: PathBuf,
    pub temporary: PathBuf,
    pub settings: Settings,
    pub scale_addition: f32,
    pub use_gl30: bool,
    pub script_optimization_level: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawable {
    pub width: i32,
    pub height: i32,
    /// Arc's order is left, right, top, bottom, in backbuffer pixels.
    pub safe_insets: [i32; 4],
    pub gl30: bool,
}

/// Requests produced by the client while processing scene events or drawing.
pub enum IosRequest {
    ClientLoaded,
    Reset,
    Action(MobileAction),
    Choose(FileChooserParams),
    Share(PathBuf),
    ForceLandscape(bool),
    ShowKeyboard(bool),
}

/// The application owns the one simulation and draws into the current ES3
/// framebuffer. ClientLoaded marks the point at which it can lend MobileContext.
pub trait IosClient: MobileClient {
    fn initialize(&mut self, configuration: IosConfiguration) -> io::Result<()>;
    fn pause(&mut self) -> io::Result<()>;
    fn resume(&mut self) -> io::Result<()>;
    fn dispose(&mut self) -> io::Result<()>;
    fn client_loaded(&self) -> bool;
    fn resize(&mut self, drawable: Drawable) -> io::Result<()>;
    fn render(
        &mut self,
        delta_seconds: f32,
        mobile: &mindustry::input::MobileInput,
    ) -> io::Result<Vec<IosRequest>>;
    fn key(&mut self, key: Key, down: bool) -> io::Result<()>;
    fn text(&mut self, text: &str) -> io::Result<()>;
    fn localized(&self, key: &str) -> String;
    fn choose_result(&mut self, params: &FileChooserParams, files: &[PathBuf]) -> io::Result<()>;
    fn import_file(&mut self, file: &Path) -> io::Result<()>;
}

pub trait IosHost {
    type Client: IosClient;
    fn client(&mut self) -> &mut Self::Client;
    fn device_idiom(&self) -> DeviceIdiom;
    fn assets_directory(&self) -> PathBuf;
    fn documents_directory(&self) -> PathBuf;
    fn local_storage_directory(&self) -> PathBuf;
    fn ask_export_name(&mut self, localized_title: &str, cancel_title: &str, accept_title: &str);
    fn present_document_browser(&mut self, multiple: bool, cancel_title: &str);
    fn present_activity_sheet(&mut self, file: &Path);
    fn set_orientation_mask(&mut self, mask: OrientationMask);
    fn is_portrait(&self) -> bool;
    fn show_landscape_overlay(&mut self, visible: bool);
    fn show_keyboard(&mut self, visible: bool);
    fn show_error(&mut self, message: &str);
}

enum Posted {
    Import(PathBuf),
    Chosen(FileChooserParams, Vec<PathBuf>),
    InstallLandscapeOverlay(u8),
}

#[derive(PartialEq, Eq)]
enum Scene {
    Active(Option<u64>),
    Paused,
    Disposed,
}

impl Scene {
    fn frame_delta(&mut self, now_ns: u64) -> Option<f32> {
        let Self::Active(last) = self else {
            return None;
        };
        Some(match last.replace(now_ns) {
            Some(previous) if previous != now_ns => (now_ns - previous) as f32 / 1e9,
            // IOSGraphics resumes without simulating time spent in the background.
            _ => 1.0 / 60.0,
        })
    }
}

pub struct IosLauncher<H: IosHost> {
    pub host: H,
    pub mobile: MobileDriver,
    pub client_loaded: bool,
    input: IosInput,
    scene: Scene,
    drawable: Option<Drawable>,
    chooser: Option<FileChooserParams>,
    posted: VecDeque<Posted>,
    forced: bool,
    overlay_installed: bool,
    overlay_visible: bool,
}

impl<H: IosHost> IosLauncher<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            mobile: MobileDriver::default(),
            client_loaded: false,
            input: IosInput::default(),
            scene: Scene::Active(None),
            drawable: None,
            chooser: None,
            posted: VecDeque::new(),
            forced: false,
            overlay_installed: false,
            overlay_visible: false,
        }
    }

    pub fn create_application(&mut self, drawable: Drawable) -> io::Result<()> {
        let documents = self.host.documents_directory();
        let local = self.host.local_storage_directory();
        let temporary = local.join("tmp");
        fs::create_dir_all(&documents)?;
        fs::create_dir_all(&local)?;
        fs::create_dir_all(&temporary)?;
        let mut settings = Settings::new();
        settings.set_app_name("Mindustry");
        settings.set_data_directory(local);
        let config = IosConfiguration {
            assets: self.host.assets_directory(),
            documents,
            temporary,
            settings,
            scale_addition: match self.host.device_idiom() {
                DeviceIdiom::Pad => 0.5,
                DeviceIdiom::Phone => -0.5,
            },
            use_gl30: drawable.gl30,
            script_optimization_level: -1,
        };
        self.host.client().initialize(config)
    }

    pub fn on_client_load(&mut self) {
        if !self.client_loaded {
            self.client_loaded = true;
            self.posted.push_back(Posted::InstallLandscapeOverlay(2));
        }
    }

    pub fn scene_will_resign_active(&mut self, now_ns: u64) -> io::Result<()> {
        if matches!(self.scene, Scene::Active(_)) {
            self.scene = Scene::Paused;
            for key in self.input.take_keys() {
                let client = self.host.client();
                client.input_state().key_up(key);
                client.key(key, false)?;
            }
            self.input.cancel();
            if self.client_loaded {
                self.mobile.cancel(now_ns, self.host.client())?;
            }
            self.host.client().pause()?;
        }
        Ok(())
    }

    pub fn scene_did_become_active(&mut self) -> io::Result<()> {
        if self.scene == Scene::Paused {
            self.scene = Scene::Active(None);
            self.host.client().resume()?;
        }
        Ok(())
    }

    pub fn application_will_terminate(&mut self, now_ns: u64) -> io::Result<()> {
        if self.scene != Scene::Disposed {
            self.scene_will_resign_active(now_ns)?;
            self.scene = Scene::Disposed;
            self.host.client().dispose()?;
        }
        Ok(())
    }

    pub fn drawable_size_changed(&mut self, drawable: Drawable) -> io::Result<()> {
        if self.drawable != Some(drawable) {
            self.host.client().resize(drawable)?;
            self.drawable = Some(drawable);
        }
        Ok(())
    }

    pub fn touch(&mut self, touch: Touch) -> io::Result<()> {
        if !self.client_loaded || !matches!(self.scene, Scene::Active(_)) {
            return Ok(());
        }
        if let Some(event) = self.input.touch(touch) {
            self.mobile.touch(event, self.host.client())?;
        }
        Ok(())
    }

    pub fn key(&mut self, usage: i32, down: bool) -> io::Result<()> {
        if let Some(key) = hid_key(usage) {
            self.input.key(key, down);
            let client = self.host.client();
            if down {
                client.input_state().key_down(key);
            } else {
                client.input_state().key_up(key);
            }
            client.key(key, down)?;
        }
        Ok(())
    }

    pub fn insert_text(&mut self, text: &str) -> io::Result<()> {
        self.host.client().text(text)
    }

    pub fn frame(&mut self, now_ns: u64) -> io::Result<()> {
        if self.scene == Scene::Disposed {
            return Ok(());
        }
        let Some(delta_seconds) = self.scene.frame_delta(now_ns) else {
            return Ok(());
        };
        if !self.client_loaded && self.host.client().client_loaded() {
            self.on_client_load();
        }
        if self.client_loaded {
            self.process_posted()?;
            let ticks = (delta_seconds * 60.0).clamp(0.0001, 4.0);
            self.mobile.update(now_ns, ticks, self.host.client())?;
        }
        let client = self.host.client();
        let requests = client.render(delta_seconds, &self.mobile.input)?;
        let loaded = client.client_loaded();
        client.input_state().end_frame();
        if loaded {
            self.on_client_load();
        }
        for request in requests {
            match request {
                IosRequest::ClientLoaded => self.on_client_load(),
                IosRequest::Reset => {
                    self.input.cancel();
                    self.mobile.reset(now_ns, self.host.client())?;
                }
                IosRequest::Action(action) => self.mobile.action(action, self.host.client())?,
                IosRequest::Choose(params) => self.show_file_chooser(params),
                IosRequest::Share(file) => self.host.present_activity_sheet(&file),
                IosRequest::ForceLandscape(forced) => {
                    self.forced = forced;
                    self.host
                        .set_orientation_mask(self.supported_interface_orientations());
                }
                IosRequest::ShowKeyboard(visible) => self.host.show_keyboard(visible),
            }
        }
        Ok(())
    }

    fn process_posted(&mut self) -> io::Result<()> {
        for _ in 0..self.posted.len() {
            match self.posted.pop_front().unwrap() {
                Posted::Import(path) => self.host.client().import_file(&path)?,
                Posted::Chosen(params, files) => {
                    self.host.client().choose_result(&params, &files)?
                }
                Posted::InstallLandscapeOverlay(delay) if delay > 1 => {
                    self.posted
                        .push_back(Posted::InstallLandscapeOverlay(delay - 1));
                }
                Posted::InstallLandscapeOverlay(_) => self.overlay_installed = true,
            }
        }
        let visible = self.overlay_installed && self.forced && self.host.is_portrait();
        if self.overlay_visible != visible {
            self.host.show_landscape_overlay(visible);
            self.overlay_visible = visible;
        }
        Ok(())
    }

    pub fn show_file_chooser(&mut self, params: FileChooserParams) {
        if params.open {
            let title = self.host.client().localized("cancel");
            self.host
                .present_document_browser(params.allow_multiple, &title);
        } else {
            let title = self.host.client().localized("filename");
            let cancel = self.host.client().localized("cancel");
            let accept = self.host.client().localized("ok");
            self.host.ask_export_name(&title, &cancel, &accept);
        }
        self.chooser = Some(params);
    }

    pub fn export_name_accepted(&mut self, name: &str) -> io::Result<()> {
        let params = self.chooser.take().unwrap();
        let result = FileChooser::ios_export_path(
            &self.host.local_storage_directory().join("tmp"),
            name,
            &params.extensions[0],
        );
        self.host
            .client()
            .choose_result(&params, std::slice::from_ref(&result))?;
        self.host.present_activity_sheet(&result);
        Ok(())
    }

    /// The native NSFileCoordinator accessor has already copied these files
    /// into Documents, while the security-scoped URLs were still accessible.
    pub fn did_pick_documents(&mut self, files: Vec<PathBuf>) {
        let params = self.chooser.take().unwrap();
        self.posted.push_back(Posted::Chosen(params, files));
    }

    pub fn cancel_document_browser(&mut self) {
        self.chooser = None;
    }

    pub fn cancel_file_chooser(&mut self) {
        self.chooser = None;
    }

    pub fn supported_interface_orientations(&self) -> OrientationMask {
        if self.forced {
            OrientationMask::Landscape
        } else {
            OrientationMask::All
        }
    }

    pub fn open_url(&mut self, file: PathBuf) {
        self.posted.push_back(Posted::Import(file));
    }
}

#[cfg(test)]
mod tests {
    use super::Scene;

    #[test]
    fn resumed_display_link_excludes_suspension_time() {
        let mut scene = Scene::Active(None);
        assert_eq!(scene.frame_delta(100_000_000), Some(1.0 / 60.0));
        assert_eq!(scene.frame_delta(125_000_000), Some(0.025));
        scene = Scene::Paused;
        assert_eq!(scene.frame_delta(3_000_000_000), None);
        scene = Scene::Active(None);
        assert_eq!(scene.frame_delta(8_000_000_000), Some(1.0 / 60.0));
    }

    #[test]
    fn nanoseconds_near_the_device_uptime_limit_keep_single_tick_delta() {
        let mut scene = Scene::Active(None);
        let first = 8_640_000.0_f64.mul_add(1_000_000_000.0, 0.0) as u64;
        assert_eq!(scene.frame_delta(first), Some(1.0 / 60.0));
        assert_eq!(scene.frame_delta(first + 16_666_667), Some(0.016666668));
    }
}
