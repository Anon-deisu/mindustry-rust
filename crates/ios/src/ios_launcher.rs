// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSApplication.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSFiles.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
// Source: core/src/mindustry/ClientLauncher.java
// Source: core/src/mindustry/ui/FileChooser.java
// Source: core/src/mindustry/core/Control.java
use crate::ios_input::{IosInput, Touch, hid_key};
pub use crate::startup::IosConfiguration;
use crate::startup::Launch;
use mindustry::arc::settings::SettingValue;
use mindustry::core::State;
use mindustry::input::{
    Key, MobileAction, MobileContext,
    mobile_input::{MobileClient, MobileDriver},
};
use mindustry::ui::Ui;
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

/// The application owns the one simulation and draws into the current GLES
/// framebuffer. ClientLoaded marks the point at which it can lend MobileContext.
pub trait IosClient: MobileClient {
    fn initialize(&mut self, configuration: IosConfiguration) -> io::Result<()>;
    fn pause(&mut self) -> io::Result<()>;
    fn resume(&mut self) -> io::Result<()>;
    fn dispose(&mut self) -> io::Result<()>;
    fn ui(&mut self) -> &mut Ui;
    fn resize(&mut self, drawable: Drawable) -> io::Result<()>;
    fn render(
        &mut self,
        delta_seconds: f32,
        mobile: &mindustry::input::MobileInput,
    ) -> io::Result<Vec<IosRequest>>;
    fn key(&mut self, key: Key, down: bool) -> io::Result<()>;
    fn text(&mut self, text: &str) -> io::Result<()>;
    fn choose_result(&mut self, params: &FileChooserParams, files: &[PathBuf]) -> io::Result<()>;
    fn import_file(&mut self, file: &Path) -> io::Result<()>;
}

pub trait IosHost {
    type Client: IosClient;
    fn client(&mut self) -> &mut Self::Client;
    fn device_idiom(&self) -> DeviceIdiom;
    fn machine(&self) -> String;
    fn native_scale(&self) -> f32;
    fn system_locale(&self) -> String;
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
    FinishLaunch(u8),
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
    launch: Option<Launch>,
    paused_by_scene: bool,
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
            launch: None,
            paused_by_scene: false,
        }
    }

    pub fn create_application(&mut self, drawable: Drawable) -> io::Result<()> {
        let (launch, config) = Launch::prepare(&self.host, drawable)?;
        self.launch = Some(launch);
        self.host.client().initialize(config)
    }

    pub fn on_client_load(&mut self) {
        self.client_loaded = true;
        let launch = self.launch.as_mut().unwrap();
        let ui = self.host.client().ui();
        launch.configure(ui);
        self.drawable.unwrap().resize_ui(ui, launch.base_scale);
        self.posted.push_back(Posted::InstallLandscapeOverlay(2));
        self.posted.push_back(Posted::FinishLaunch(4));
    }

    pub fn scene_will_resign_active(&mut self, now_ns: u64) -> io::Result<()> {
        if matches!(self.scene, Scene::Active(_)) {
            self.scene = Scene::Paused;
            self.finish_launch()?;
            if self.client_loaded {
                self.release_input(now_ns)?;
                self.paused_by_scene = self.host.client().with_mobile_context(|ctx| {
                    let pause = ctx.frame.state.is_playing() && background_pause(ctx);
                    if pause {
                        ctx.frame.set_state(ctx.world, ctx.units, State::Paused)?;
                    }
                    Ok(pause)
                })?;
                self.host.client().pause()?;
                let prefs = &mut self.host.client().ui().settings.settings;
                if prefs.modified() {
                    prefs.force_save()?;
                }
            }
        }
        Ok(())
    }

    fn release_input(&mut self, now_ns: u64) -> io::Result<()> {
        let client = self.host.client();
        for key in self.input.take_keys() {
            client.input_state().key_up(key);
            client.key(key, false)?;
        }
        self.input.cancel();
        self.mobile.cancel(now_ns, client)
    }

    fn accepts_input(&self) -> bool {
        self.client_loaded && !self.overlay_visible && matches!(self.scene, Scene::Active(_))
    }

    pub fn scene_did_become_active(&mut self) -> io::Result<()> {
        if self.scene == Scene::Paused {
            self.scene = Scene::Active(None);
            if self.client_loaded {
                if self.paused_by_scene {
                    self.host.client().with_mobile_context(|ctx| {
                        if ctx.frame.state.is_paused() && background_pause(ctx) {
                            ctx.frame.set_state(ctx.world, ctx.units, State::Playing)?;
                        }
                        Ok(())
                    })?;
                    self.paused_by_scene = false;
                }
                self.host.client().resume()?;
            }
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
            self.drawable = Some(drawable);
            self.resize()?;
        }
        Ok(())
    }

    fn resize(&mut self) -> io::Result<()> {
        let drawable = self.drawable.unwrap();
        let client = self.host.client();
        if self.client_loaded {
            drawable.resize_ui(client.ui(), self.launch.as_ref().unwrap().base_scale);
        }
        client.resize(drawable)
    }

    pub fn touch(&mut self, touch: Touch) -> io::Result<()> {
        if !self.accepts_input() {
            return Ok(());
        }
        if let Some(event) = self.input.touch(touch) {
            self.mobile.touch(event, self.host.client())?;
        }
        Ok(())
    }

    pub fn key(&mut self, usage: i32, down: bool) -> io::Result<()> {
        if !self.accepts_input() {
            return Ok(());
        }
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
        if self.accepts_input() {
            self.host.client().text(text)?;
        }
        Ok(())
    }

    pub fn frame(&mut self, now_ns: u64) -> io::Result<()> {
        let Some(delta_seconds) = self.scene.frame_delta(now_ns) else {
            return Ok(());
        };
        if self.client_loaded {
            self.process_posted(now_ns)?;
            let ticks = (delta_seconds * 60.0).clamp(0.0001, 4.0);
            self.mobile.update(now_ns, ticks, self.host.client())?;
        }
        let client = self.host.client();
        let requests = client.render(delta_seconds, &self.mobile.input)?;
        client.input_state().end_frame();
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

    fn process_posted(&mut self, now_ns: u64) -> io::Result<()> {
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
                Posted::FinishLaunch(delay) if delay > 1 => {
                    self.posted.push_back(Posted::FinishLaunch(delay - 1));
                }
                Posted::FinishLaunch(_) => {
                    self.resize()?;
                    self.finish_launch()?;
                }
            }
        }
        let visible = self.overlay_installed && self.forced && self.host.is_portrait();
        if self.overlay_visible != visible {
            if visible {
                self.release_input(now_ns)?;
            }
            self.host.show_landscape_overlay(visible);
            self.overlay_visible = visible;
        }
        Ok(())
    }

    pub fn show_file_chooser(&mut self, params: FileChooserParams) {
        let bundle = &self.host.client().ui().bundle;
        let cancel = bundle.get("cancel").unwrap().to_owned();
        if params.open {
            self.host
                .present_document_browser(params.allow_multiple, &cancel);
        } else {
            let title = bundle.get("filename").unwrap().to_owned();
            let accept = bundle.get("ok").unwrap().to_owned();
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

    fn finish_launch(&mut self) -> io::Result<()> {
        let launch = self.launch.as_mut().unwrap();
        if self.client_loaded {
            let settings = &mut self.host.client().ui().settings.settings;
            settings.put("lastBuild", SettingValue::Int(launch.version.build));
            settings.put(
                "lastBuildString",
                SettingValue::String(launch.version.build_string()),
            );
        }
        if let Some(marker) = launch.marker.take() {
            fs::remove_file(marker)?;
        }
        Ok(())
    }
}

fn background_pause(ctx: &MobileContext<'_, '_, '_>) -> bool {
    ctx.frame
        .services
        .settings
        .get_bool_or("backgroundpause", true)
        && !ctx.frame.services.net.active()
        && !ctx.frame.state.rules.pause_disabled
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
