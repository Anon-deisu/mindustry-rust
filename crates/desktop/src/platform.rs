// Source: core/src/mindustry/{ClientLauncher,core/Platform,core/Control}.java
// Source: android/src/mindustry/android/AndroidLauncher.java
// Source: ios/src/mindustry/ios/IOSLauncher.java
//! Native launchers own the drawable and its event queue. They drive the same
//! ClientLauncher startup future and Application frame as the desktop window.
use crate::{
    Application, DesktopConfig, client_window::MobileWindow, gl_profiler,
    startup_launcher::{ClientLauncher, NativeDisplay},
};
use mindustry::{
    arc::input::TextInput,
    input::{Key, MobileAction, TouchEvent},
    net::crash_handler::Crash,
    ui::{Bundle, file_chooser::FileChooserRequest},
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

pub trait Clipboard {
    fn read(&self) -> io::Result<Option<String>>;
    fn write(&self, text: &str) -> io::Result<()>;
}

pub struct MobileConfig {
    pub assets: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
    pub local: PathBuf,
    pub locale: String,
    pub username: String,
    #[cfg(target_os = "android")]
    pub android_api: i32,
    #[cfg(target_os = "android")]
    pub java_version: String,
    #[cfg(target_os = "ios")]
    pub ios_version: i32,
    pub gl: fn(&str) -> *const c_void,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    /// Drawable pixels in Arc order: left, right, top, bottom.
    pub safe_insets: [i32; 4],
    pub framebuffer: u32,
    pub clipboard: Rc<dyn Clipboard>,
}

pub enum PlatformRequest {
    ClientLoaded,
    Exit,
    ShowKeyboard(bool),
    Choose(FileChooserRequest),
    FileWritten { path: PathBuf, success: bool },
    TextInput(TextInput),
    OpenUrl(String),
    ForceLandscape(bool),
    Share(PathBuf),
    Hide,
}

#[derive(Clone)]
pub(crate) struct PlatformServices {
    pub(crate) cache: PathBuf,
    #[cfg(target_os = "ios")]
    pub(crate) landscape_overlay: Rc<Cell<bool>>,
    requests: Rc<RefCell<Vec<PlatformRequest>>>,
    clipboard: Rc<dyn Clipboard>,
}

impl PlatformServices {
    pub(crate) fn request(&self, request: PlatformRequest) {
        self.requests.borrow_mut().push(request);
    }

    pub(crate) fn read_clipboard(&self) -> io::Result<Option<String>> {
        self.clipboard.read()
    }

    pub(crate) fn write_clipboard(&self, text: &str) -> io::Result<()> {
        self.clipboard.write(text)
    }
}

fn current_context(
    load: fn(&str) -> *const c_void,
    framebuffer: u32,
) -> Rc<gl_profiler::Context> {
    let context = unsafe { ::glow::Context::from_loader_function(load) };
    let gl = Rc::new(gl_profiler::Context::new(context, false));
    gl.set_default_framebuffer(framebuffer);
    gl
}

pub struct MobileClientHost {
    launcher: ClientLauncher,
    display: Rc<NativeDisplay>,
    forced_landscape: bool,
}

impl MobileClientHost {
    /// Called on the render thread with the EGL/EAGL context current.
    pub fn new(config: MobileConfig) -> io::Result<Self> {
        let platform = PlatformServices {
            cache: config.cache,
            #[cfg(target_os = "ios")]
            landscape_overlay: Rc::default(),
            requests: Rc::default(),
            clipboard: config.clipboard,
        };
        let window = Rc::new(MobileWindow::new(
            config.width,
            config.height,
            config.scale,
            config.safe_insets,
            platform.clone(),
        ));
        let display = Rc::new(NativeDisplay {
            window,
            platform,
            locale: config.locale,
            username: config.username,
            #[cfg(target_os = "ios")]
            ios_version: config.ios_version,
            local: config.local,
            gl: Rc::new(RefCell::new(current_context(config.gl, config.framebuffer))),
            pause_requested: Cell::new(false),
        });
        let launcher = ClientLauncher::new(DesktopConfig {
            assets: config.assets,
            data_directory: Some(config.data),
            width: config.width as i32,
            height: config.height as i32,
            use_discord: false,
            ..DesktopConfig::default()
        });
        #[cfg(target_os = "android")]
        {
            let mut crash = launcher.crash.borrow_mut();
            crash.android_api = Some(config.android_api);
            crash.java_version = Some(config.java_version);
        }
        let mut host = Self {
            launcher,
            display,
            forced_landscape: false,
        };
        if let Err(error) = host.launcher.start(host.display.clone()) {
            return Err(host.log_crash(Crash::from_error(error.as_ref())));
        }
        crate::mobile_crash::install(host.launcher.crash.borrow().clone());
        Ok(host)
    }

    fn log_crash(&self, crash: Crash) -> io::Error {
        let state = self.launcher.application.as_ref().map(|app| &app.logic.state);
        if let Err(error) = self.launcher.crash.borrow().log(&crash, state) {
            crate::native_log::error!("Failed to save local crash report: {error}");
        }
        io::Error::other(crash)
    }

    fn result(&mut self) -> io::Result<()> {
        match self.launcher.take_error() {
            Some(crash) => Err(self.log_crash(crash)),
            None => Ok(()),
        }
    }

    // The launchers only forward input and document callbacks after ClientLoaded.
    pub(crate) fn application_mut(&mut self) -> &mut Application {
        self.launcher.application.as_deref_mut().unwrap()
    }

    pub fn resize(
        &mut self,
        width: u32,
        height: u32,
        scale: f64,
        safe_insets: [i32; 4],
        framebuffer: u32,
    ) -> io::Result<()> {
        self.display.gl.borrow().set_default_framebuffer(framebuffer);
        self.display.window.resize(width, height, scale, safe_insets);
        if let Some(app) = self.launcher.application.as_mut() {
            app.resize_client()?;
        }
        Ok(())
    }

    /// The Android GL thread can process a final destroy event after
    /// GLSurfaceView has already detached its EGL context.
    #[cfg(target_os = "android")]
    pub fn release_gl(&self) {
        self.display.gl.borrow().mark_lost();
    }

    #[cfg(target_os = "ios")]
    pub fn set_landscape_overlay(&self, visible: bool) {
        self.display.platform.landscape_overlay.set(visible);
    }

    pub fn restore_gl(
        &mut self,
        load: fn(&str) -> *const c_void,
        framebuffer: u32,
    ) -> io::Result<()> {
        // A GLSurfaceView surface may outlive neither its context nor any of
        // its names. The old objects must never delete names in the new one.
        self.display.gl.borrow().mark_lost();
        let gl = current_context(load, framebuffer);
        self.display.gl.replace(gl.clone());
        if let Some(app) = self.launcher.application.as_mut() {
            if let Err(error) = app.restore_graphics(gl) {
                return Err(self.log_crash(Crash::from_error(error.as_ref())));
            }
        }
        // While loading, the suspended future restores its own live GPU objects
        // at its next checkpoint, before executing the pending asset task.
        Ok(())
    }

    /// AndroidGraphics.onDrawFrame and IOSGraphics.update run posted work
    /// before dispatching input. SDL runs this same queue after update.
    pub fn run_app_tasks(&mut self) -> io::Result<()> {
        self.application_mut().run_native_app_tasks()
    }

    pub fn frame(
        &mut self,
        now_ns: u64,
        delta_seconds: f32,
        framebuffer: u32,
    ) -> io::Result<Vec<PlatformRequest>> {
        self.display.gl.borrow().set_default_framebuffer(framebuffer);
        let window = self.display.window.as_ref();
        if let Some(app) = self.launcher.application.as_mut() {
            if let Err(error) = app.redraw(window, now_ns, delta_seconds) {
                return Err(self.log_crash(Crash::from_error(error.as_ref())));
            }
            self.result()?;
        } else {
            self.launcher.advance(window);
            self.result()?;
            if let Some(app) = &self.launcher.application {
                let mut crash = self.launcher.crash.borrow_mut();
                crash.record_mods(&app.mods, &app.ui.settings.settings);
                crate::mobile_crash::install(crash.clone());
                self.display.platform.request(PlatformRequest::ClientLoaded);
            }
        }
        let platform = &self.display.platform;
        if let Some(app) = &self.launcher.application {
            let landscape = app.ui.settings.settings.get_bool("landscape") || app.ui.editor.shown;
            if landscape != self.forced_landscape {
                self.forced_landscape = landscape;
                platform.request(PlatformRequest::ForceLandscape(landscape));
            }
        }
        if self.display.window.take_exit_requested() {
            platform.request(PlatformRequest::Exit);
        }
        Ok(platform.requests.take())
    }

    pub fn pause(&mut self, _now_ns: u64) -> io::Result<()> {
        if let Some(app) = self.launcher.application.as_mut() {
            mindustry::entities::application_tasks::finish_launch(
                &mut app.ui.settings.settings,
                &app.launch_id_file,
                &app.version,
            )?;
            app.change_window_focus(false)?;
            app.performance_overlay.cancel_pointer(&mut app.ui.settings.settings);
            app.performance_overlay.reset_frames();
            if !self.display.gl.borrow().is_lost() {
                app.pause_graphics();
            }
            if let Some(audio) = &app.audio {
                audio.borrow_mut().pause_all(true);
            }
            if app.ui.settings.settings.modified() {
                app.ui.settings.settings.force_save()?;
            }
        } else {
            self.launcher.pause_loading(&self.display);
        }
        self.result()
    }

    pub fn resume(&mut self) -> io::Result<()> {
        if let Some(app) = self.launcher.application.as_mut() {
            app.change_window_focus(true)?;
            if let Some(audio) = &app.audio {
                audio.borrow_mut().pause_all(false);
            }
        }
        Ok(())
    }

    pub fn dispose(&mut self) -> io::Result<()> {
        self.launcher.cancel_loading(&self.display.window);
        if let Some(app) = &mut self.launcher.application {
            app.dispose_client();
        }
        let result = self.result();
        self.launcher.application = None;
        result
    }

    pub fn mobile_touch(&mut self, event: TouchEvent) -> io::Result<()> {
        self.application_mut().mobile_touch(event)
    }

    pub fn mobile_cancel(&mut self, now_ns: u64) -> io::Result<()> {
        self.application_mut().mobile_cancel(now_ns)
    }

    pub fn mobile_reset(&mut self, now_ns: u64) -> io::Result<()> {
        self.application_mut().mobile_reset(now_ns)
    }

    pub fn mobile_action(&mut self, action: MobileAction) -> io::Result<()> {
        self.application_mut().mobile_action(action)
    }

    pub fn catch_key(&self, key: Key) -> bool {
        self.launcher.application.as_ref().unwrap().mobile_catch_key(key)
    }

    pub fn key(&mut self, key: Key, down: bool) -> io::Result<()> {
        self.application_mut().mobile_key(key, down)
    }

    pub fn text(&mut self, text: &str) -> io::Result<()> {
        self.application_mut().mobile_text(text)
    }

    pub fn text_input_result(&mut self, text: Option<String>) -> io::Result<()> {
        self.application_mut().mobile_text_input_result(text)
    }

    pub fn file_result(&mut self, result: io::Result<Vec<PathBuf>>) -> io::Result<()> {
        self.application_mut().platform_file_result(result)
    }

    pub fn import_file(&mut self, path: &Path) -> io::Result<()> {
        self.application_mut().platform_import_file(path)
    }

    pub fn confirm_connect(&mut self, host: &str, port: i32) -> io::Result<()> {
        self.application_mut().platform_confirm_connect(host, port)
    }

    pub fn show_legacy_file_chooser(
        &mut self,
        request: &FileChooserRequest,
        home: PathBuf,
    ) -> io::Result<()> {
        self.application_mut().show_legacy_file_chooser(request, home)
    }

    pub fn bundle(&self) -> &Bundle {
        &self.launcher.application.as_ref().unwrap().ui.bundle
    }

    pub fn show_exception(&mut self, error: &io::Error) {
        self.application_mut().ui.show_exception("", error);
    }
}
