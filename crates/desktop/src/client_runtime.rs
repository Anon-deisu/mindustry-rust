// Source: core/src/mindustry/ClientLauncher.java (retained client loading lifecycle)
//! The host supplies its current GL context and drawable. Loading remains on
//! the client owner thread and retains the same Application during reattachment.
use crate::{Application, client_surface::ClientSurface, desktop_launcher::DesktopConfig, startup_launcher::{StartupLoader, LoadingCancelled}};
use std::{cell::Cell, collections::VecDeque, error::Error, future::Future, io, path::{Path, PathBuf}, pin::Pin, rc::Rc, task::{Context, Poll, Waker}, time::Instant};
use crate::client_services::ClientServices;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientOutcome { Continue, Exit }
/// Exit requests are recorded at the exact original call site and handed to the
/// host when the current input/frame call returns. No OS-loop object enters the client.
#[derive(Default)]
pub(crate) struct ClientControl { exit: Cell<bool> }
impl ClientControl { pub(crate) fn exit(&self) { self.exit.set(true); } }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameSchedule { WaitUntil(Instant), Poll }

/// Host identity supplied before settings, UI and input-controller construction.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClientStartup {
    pub mobile: bool,
    pub ios: bool,
    pub scale_addition: f32,
}

enum LifecycleEvent { Pause, Resume }
enum ClientRequest { Import(PathBuf), Connect(String, u16) }

struct LoadFailure { error: Box<dyn Error>, application: Option<Box<Application>> }
type LoadFuture = Pin<Box<dyn Future<Output = Result<Box<Application>, LoadFailure>>>>;
pub(crate) struct Loading { future: LoadFuture, launch: Rc<crate::loading_launch::LoadingLaunch>, pub(crate) display: Rc<dyn ClientSurface>, pub(crate) next_frame: Rc<Cell<Instant>>, pub(crate) visible: bool, pub(crate) cancelled: Rc<Cell<bool>> }
pub struct ClientRuntime {
    pub(crate) config: Option<DesktopConfig>,
    pub(crate) loading: Option<Loading>,
    pub(crate) application: Option<Box<Application>>,
    pub(crate) error: Option<String>,
    control: ClientControl,
    disposed: bool,
    finished: bool,
    lifecycle: VecDeque<LifecycleEvent>,
    requests: VecDeque<ClientRequest>,
    services: Option<Box<dyn ClientServices>>,
    startup: ClientStartup,
}
impl ClientRuntime {
    #[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
    pub fn new(config: DesktopConfig) -> Self {
        Self::with_services(config, Box::new(crate::desktop_services::DesktopServices::default()))
    }
    pub fn with_services(config: DesktopConfig, services: Box<dyn ClientServices>) -> Self {
        Self::with_startup(config, services, ClientStartup::default())
    }
    pub fn with_startup(config: DesktopConfig, services: Box<dyn ClientServices>, startup: ClientStartup) -> Self {
        Self {
            config: Some(config), loading: None, application: None, error: None,
            control: ClientControl::default(), disposed: false, finished: false,
            lifecycle: VecDeque::new(), requests: VecDeque::new(),
            services: Some(services), startup,
        }
    }
    /// Core.app.post / runOnClientLoad: native paths remain owned by the host
    /// until the canonical application consumes this request on its next frame.
    pub fn import_file(&mut self, file: &Path) -> io::Result<()> {
        self.requests.push_back(ClientRequest::Import(file.to_owned()));
        Ok(())
    }
    /// The native host has already obtained the user's connection confirmation.
    pub fn connect(&mut self, host: String, port: u16) -> io::Result<()> {
        self.requests.push_back(ClientRequest::Connect(host, port));
        Ok(())
    }
    pub fn is_finished(&self) -> bool { self.finished }
    /// Native document UI reads the current locale from the canonical bundle.
    /// Hosts call these UI accessors only while is_loaded().
    pub fn localized(&self, key: &str) -> String {
        self.application.as_ref().unwrap().ui.bundle.get(key).unwrap().to_owned()
    }
    /// SettingsMenuDialog requests permanent landscape on Android, not iOS.
    /// MapEditorDialog requests temporary landscape when that setting is off.
    pub fn force_landscape(&self) -> bool {
        let app = self.application.as_ref().unwrap();
        let permanent = app.ui.settings.settings.get_bool("landscape");
        (self.startup.mobile && !self.startup.ios && permanent)
            || (app.ui.editor.shown && !permanent)
    }
    pub fn show_native_error(&mut self, message: String) {
        self.application.as_mut().unwrap().ui.show_error_message(message);
    }
    pub fn attach_surface(&mut self, display: Rc<dyn ClientSurface>, gl: Rc<glow::Context>) -> Result<(), Box<dyn Error>> {
        if self.loading.is_some() { return Ok(()); }
        let config = if let Some(app) = &self.application { &app.config } else { self.config.as_ref().unwrap() };
        let visible = config.visible;
        let next_frame = Rc::new(Cell::new(Instant::now()));
        let cancelled = Rc::new(Cell::new(false));
        let launch = Rc::new(crate::loading_launch::LoadingLaunch::default());
        if let Some(app) = &self.application { launch.marker_created(&app.launch_id_file); }
        let username = match &self.application {
            Some(app) => app.os_username.clone(),
            None => self.services.as_mut().unwrap().username()?,
        };
        let mut loader = StartupLoader::new(display.clone(), gl, &config.assets, self.application.is_some(), next_frame.clone(), cancelled.clone(), launch.clone(), self.startup, username)?;
        // Capture only the initial startup, not subsequent native resumes.
        if self.application.is_none() { loader.capture_loading = config.capture_loading.clone(); }
        let existing = self.application.take();
        let first_launch = existing.is_none();
        let config = self.config.take();
        let services = self.services.take();
        let future = Box::pin(async move {
            let mut app = match existing {
                Some(mut app) => {
                    app.refresh_ui_scale(loader.display.scale_factor() as f32);
                    if let Err(error) = loader.preferences(app.ui_scale, app.fps_cap, app.ui.settings.settings.key_size(), app.ui.settings.settings.get_bool("vsync")) {
                        return Err(LoadFailure { error, application: Some(app) });
                    }
                    loader.mods_count = Some(app.mods.mods.len());
                    loader.save_slots = Some(app.saves.get_save_slots().len());
                    if let Err(error) = loader.load_tech(&app.config.assets) { return Err(LoadFailure { error, application: Some(app) }); }
                    app
                },
                None => Application::new(config.unwrap(), &mut loader, services.unwrap()).await
                    .map_err(|error| LoadFailure { error, application: None })?,
            };
            loader.application_ready = true;
            if let Err(error) = app.create_window(&mut loader).await { return Err(LoadFailure { error, application: Some(app) }); }
            if let Err(error) = loader.finish() { return Err(LoadFailure { error, application: Some(app) }); }
            if first_launch {
                if let Err(error) = app.fire_client_load() {
                    return Err(LoadFailure { error: error.into(), application: Some(app) });
                }
            }
            eprintln!("Total time to load: {}ms", loader.began.elapsed().as_millis());
            // Final current dimensions, after the final loading await. The same
            // surface may have resized at map-previews or launch checkpoints.
            let native = app.native.as_ref().unwrap();
            let size = native.surface.inner_size();
            app.ui.resize(size.width as f32, size.height as f32, app.ui_scale);
            if !first_launch { app.resume_surface(); }
            app.last_frame = Instant::now();
            app.next_frame = Instant::now();
            Ok(app)
        });
        self.loading = Some(Loading { future, launch, display, next_frame, visible, cancelled });
        Ok(())
    }
    pub fn poll_loading(&mut self) -> ClientOutcome {
        let Some(loading) = &mut self.loading else { return ClientOutcome::Continue; };
        let mut context = Context::from_waker(Waker::noop());
        match loading.future.as_mut().poll(&mut context) {
            Poll::Pending => {},
            Poll::Ready(Ok(application)) => {
                self.application = Some(application);
                self.loading = None;
                self.finished = true;
                return self.dispatch_lifecycle();
            },
            Poll::Ready(Err(failure)) => {
                let cancelled = failure.error.is::<LoadingCancelled>();
                let error = failure.error.to_string();
                self.application = failure.application;
                if !cancelled {
                    if let Some(app) = &mut self.application { app.error = Some(error.clone()); }
                    self.error = Some(error);
                }
                self.loading = None;
                return ClientOutcome::Exit;
            },
        }
        ClientOutcome::Continue
    }
    /// Cancel the actual owner-thread loading future at its next task boundary.
    pub fn cancel_loading(&mut self) -> ClientOutcome {
        if let Some(loading) = &self.loading { loading.cancelled.set(true); }
        self.poll_loading()
    }
    pub fn loading_deadline(&self) -> Option<Instant> {
        self.loading.as_ref().map(|loading| loading.next_frame.get())
    }
    pub fn loading_surface(&self) -> Option<&Rc<dyn ClientSurface>> {
        self.loading.as_ref().map(|loading| &loading.display)
    }
    pub fn config(&self) -> &DesktopConfig {
        match &self.application { Some(app) => &app.config, None => self.config.as_ref().unwrap() }
    }
    fn outcome(&self) -> ClientOutcome {
        if self.control.exit.get() { ClientOutcome::Exit } else { ClientOutcome::Continue }
    }
    /// Dispatch an actual host input event using Arc UTF-16 IME cursor positions.
    pub fn input(&mut self, event: crate::client_input::ClientInput) -> ClientOutcome {
        if matches!(event, crate::client_input::ClientInput::RedrawRequested) {
            return if Instant::now() >= self.frame_deadline() { self.frame() } else { self.outcome() };
        }
        let app = self.application.as_mut().unwrap();
        app.client_input(event, &self.control);
        self.outcome()
    }
    /// Drive the complete original frame, including network/tasks, present,
    /// performance sampling, end-input and settings autosave in that order.
    pub fn frame(&mut self) -> ClientOutcome {
        if self.dispatch_lifecycle() == ClientOutcome::Exit { return ClientOutcome::Exit; }
        let app = self.application.as_mut().unwrap();
        // Drain only requests posted before this frame, in original post order.
        let requests = std::mem::take(&mut self.requests);
        for request in requests {
            match request {
                ClientRequest::Import(path) => app.handle_client_file_import(&path),
                ClientRequest::Connect(host, port) => {
                    if let Err(error) = app.begin_native_connect(host, port) {
                        app.ui.show_error_message(error.to_string());
                    }
                }
            }
        }
        if let Err(error) = app.redraw(&self.control) { app.fail(&self.control, error); }
        self.outcome()
    }
    pub fn frame_deadline(&self) -> Instant { self.application.as_ref().unwrap().next_frame }
    pub fn frame_schedule(&self) -> FrameSchedule {
        let app = self.application.as_ref().unwrap();
        if (1..=240).contains(&app.fps_cap) { FrameSchedule::WaitUntil(app.next_frame) } else { FrameSchedule::Poll }
    }
    pub fn surface(&self) -> Option<&Rc<dyn ClientSurface>> {
        self.application.as_ref().and_then(|app| app.native.as_ref().map(|native| &native.surface))
    }
    pub fn text_field_focused(&self) -> bool { self.application.as_ref().is_some_and(|app| app.native_text_focus()) }
    pub fn is_loaded(&self) -> bool { self.application.is_some() && self.loading.is_none() }
    /// Application background lifecycle is gated by initialization, not by
    /// whether the same Application currently resides in the reattach future.
    pub fn pause(&mut self, mobile: bool) -> ClientOutcome {
        let finished = self.finished;
        if mobile {
            if let Some(loading) = &self.loading {
                loading.launch.request_finish();
                if self.poll_loading() == ClientOutcome::Exit { return ClientOutcome::Exit; }
            } else if let Some(app) = &mut self.application {
                if let Err(error) = app.finish_mobile_launch() {
                    app.fail(&self.control, error);
                    return self.outcome();
                }
            }
        }
        if finished { self.lifecycle.push_back(LifecycleEvent::Pause); }
        self.dispatch_lifecycle()
    }
    pub fn resume(&mut self) -> ClientOutcome {
        if self.finished { self.lifecycle.push_back(LifecycleEvent::Resume); }
        self.dispatch_lifecycle()
    }
    fn dispatch_lifecycle(&mut self) -> ClientOutcome {
        // RuntimeServices borrow the real renderer. Retained-surface events
        // remain ordered until that renderer exists again; no state is copied
        // out of the pinned future and no first-launch gate discards them.
        if self.loading.is_some() || self.surface().is_none() { return self.outcome(); }
        let app = self.application.as_mut().unwrap();
        while let Some(event) = self.lifecycle.pop_front() {
            let result = match event {
                LifecycleEvent::Pause => app.pause_control_lifecycle(),
                LifecycleEvent::Resume => app.resume_control_lifecycle(),
            };
            if let Err(error) = result {
                app.fail(&self.control, error);
                break;
            }
        }
        self.outcome()
    }
    /// Surface loss pauses wall timers and releases GPU resources, retaining
    /// canonical content/world/network. Game background pause is a distinct policy.
    pub fn detach_surface(&mut self) { self.application.as_mut().unwrap().detach_surface(); }
    pub fn resume_surface(&mut self) { self.application.as_mut().unwrap().resume_surface(); }
    /// Execute original exit cleanup once; dropping/replacing a surface is not disposal.
    pub fn dispose(&mut self) {
        if !self.disposed {
            if let Some(app) = &mut self.application { app.dispose_client(); }
            self.disposed = true;
        }
    }
    pub fn result(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(error) = self.error.take().or_else(|| self.application.as_mut().and_then(|app| app.error.take())) { return Err(error.into()); }
        Ok(())
    }
}


// Source: ClientLauncher.handleFileImport. All consumers use this Application's
// content, world, saves, editor and schematic library; no import-side world.
impl Application {
    fn handle_client_file_import(&mut self, path: &Path) {
        if let Err(error) = self.import_client_file(path) {
            eprintln!("Failed to import file: {error}");
            self.ui.show_error_message(format!("{}\n{error}", self.ui.bundle.resolve("@save.import.invalid")));
        }
    }
    fn import_client_file(&mut self, path: &Path) -> Result<(), Box<dyn Error>> {
        use mindustry::{game::Schematics, io::{save_io, json_io::JsonReadContext},
            graphics::objective_marker_renderer::MarkerReadTextures,
            ui::dialogs::load_dialog::SaveDialogKind};
        if Schematics::is_schematic(path) {
            self.ui.schematics.show();
            return self.complete_native_ui_file(crate::ui_actions::NativeUiFileRequest::SchematicImport, vec![path.to_owned()]);
        }
        let meta = save_io::get_meta_file(path, &self.content, Some(&self.ui.custom.list.maps), &JsonReadContext {
            building: &|position| self.logic.world.current_build_ref(position),
            marker_textures: MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer),
            unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
        })?;
        if meta.is_map() {
            self.import_and_show_editor_catalog_map(path)?;
        } else if meta.rules.sector.is_some() {
            self.ui.show_error_message("@save.nocampaign");
        } else {
            if self.ui.editor.shown { self.ui.editor.hide_completed(); }
            if self.ui.editor_maps.shown() { self.ui.editor_maps.hide(); }
            let id = self.saves.import_save(path, &mut self.ui.settings.settings, &self.content, Some(&self.ui.custom.list.maps), &JsonReadContext {
                building: &|position| self.logic.world.current_build_ref(position),
                marker_textures: MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer),
                unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
            })?;
            self.ui.load_dialog.installed_mods = self.mods.mod_strings();
            let commands = self.ui.load_dialog.run_load_save(id, &self.saves, &self.ui.bundle);
            if let Some(label) = self.ui.load_dialog.loading_label() { self.ui.loading.show(label); }
            for command in commands { self.handle_save_command(SaveDialogKind::Load, command)?; }
        }
        Ok(())
    }
}
