// Source: core/src/mindustry/ClientLauncher.java (retained client loading lifecycle)
//! The host supplies its current GL context and drawable. Loading remains on
//! the client owner thread and retains the same Application during reattachment.
use crate::{Application, client_surface::ClientSurface, desktop_launcher::DesktopConfig, startup_launcher::{StartupLoader, LoadingCancelled}};
use std::{cell::Cell, error::Error, future::Future, pin::Pin, rc::Rc, task::{Context, Poll, Waker}, time::Instant};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClientOutcome { Continue, Exit }
/// Exit requests are recorded at the exact original call site and handed to the
/// host when the current input/frame call returns. No OS-loop object enters the client.
#[derive(Default)]
pub(crate) struct ClientControl { exit: Cell<bool> }
impl ClientControl { pub(crate) fn exit(&self) { self.exit.set(true); } }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameSchedule { WaitUntil(Instant), Poll }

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
    resume_after_attach: Rc<Cell<bool>>,
}
impl ClientRuntime {
    pub fn new(config: DesktopConfig) -> Self { Self { config: Some(config), loading: None, application: None, error: None, control: ClientControl::default(), disposed: false, resume_after_attach: Rc::new(Cell::new(false)) } }
    pub fn attach_surface(&mut self, display: Rc<dyn ClientSurface>, gl: Rc<glow::Context>) -> Result<(), Box<dyn Error>> {
        if self.loading.is_some() { return Ok(()); }
        let config = if let Some(app) = &self.application { &app.config } else { self.config.as_ref().unwrap() };
        let visible = config.visible;
        let next_frame = Rc::new(Cell::new(Instant::now()));
        let cancelled = Rc::new(Cell::new(false));
        let launch = Rc::new(crate::loading_launch::LoadingLaunch::default());
        if let Some(app) = &self.application { launch.marker_created(&app.launch_id_file); }
        let mut loader = StartupLoader::new(display.clone(), gl, &config.assets, self.application.is_some(), next_frame.clone(), cancelled.clone(), launch.clone())?;
        // Capture only the initial startup, not subsequent native resumes.
        if self.application.is_none() { loader.capture_loading = config.capture_loading.clone(); }
        let existing = self.application.take();
        let first_launch = existing.is_none();
        let config = self.config.take();
        let resume_after_attach = self.resume_after_attach.clone();
        let future = Box::pin(async move {
            let mut app = match existing {
                Some(app) => {
                    if let Err(error) = loader.preferences(app.ui_scale, app.fps_cap, app.ui.settings.settings.key_size(), app.ui.settings.settings.get_bool("vsync")) {
                        return Err(LoadFailure { error, application: Some(app) });
                    }
                    loader.mods_count = Some(app.mods.mods.len());
                    loader.save_slots = Some(app.saves.get_save_slots().len());
                    if let Err(error) = loader.load_tech(&app.config.assets) { return Err(LoadFailure { error, application: Some(app) }); }
                    app
                },
                None => Application::new(config.unwrap(), &mut loader).await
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
            app.ui.resize(size.width as f32, size.height as f32, native.surface.scale_factor() as f32 * app.ui_scale);
            if !first_launch { app.resume_surface(); }
            if resume_after_attach.replace(false) {
                if let Err(error) = app.resume_control_lifecycle() {
                    return Err(LoadFailure { error: error.into(), application: Some(app) });
                }
            }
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
            Poll::Ready(Ok(application)) => { self.application = Some(application); self.loading = None; },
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
        let app = self.application.as_mut().unwrap();
        app.client_input(event, &self.control);
        self.outcome()
    }
    /// Drive the complete original frame, including network/tasks, present,
    /// performance sampling, end-input and settings autosave in that order.
    pub fn frame(&mut self) -> ClientOutcome {
        let app = self.application.as_mut().unwrap();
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
    /// Application background lifecycle is separate from drawable loss.
    /// A mobile host calls this before releasing its surface.
    pub fn pause(&mut self, mobile: bool) -> ClientOutcome {
        let finished = self.is_loaded();
        if mobile {
            if let Some(loading) = &self.loading {
                // The paused loading future owns the canonical Settings borrow.
                // Poll that same future so its checkpoint services this request.
                loading.launch.request_finish();
                if self.poll_loading() == ClientOutcome::Exit { return ClientOutcome::Exit; }
            } else if let Some(app) = &mut self.application {
                if let Err(error) = app.finish_mobile_launch() {
                    app.fail(&self.control, error);
                    return self.outcome();
                }
            }
        }
        if finished {
            let app = self.application.as_mut().unwrap();
            if let Err(error) = app.pause_control_lifecycle() { app.fail(&self.control, error); }
        }
        self.outcome()
    }
    /// Original module resume dispatch occurs only after loading finishes.
    pub fn resume(&mut self) -> ClientOutcome {
        if self.is_loaded() {
            let app = self.application.as_mut().unwrap();
            if app.native.is_none() {
                // Real RuntimeServices require the recreated renderer and viewport.
                // Complete this callback at successful retained-surface attachment.
                self.resume_after_attach.set(true);
            } else if let Err(error) = app.resume_control_lifecycle() { app.fail(&self.control, error); }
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
