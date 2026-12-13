// Source: core/src/mindustry/ClientLauncher.java and graphics/LoadRenderer.java
// Loading is a main-thread future: original Rc/World/GL objects never cross a
// worker boundary. Each await is an actual completed asset-task boundary.
use crate::{client_surface::ClientSurface, load_renderer_gpu::LoadRendererGpu};
use glow::HasContext;
use mindustry::{core::Version as GameVersion, graphics::load_renderer::{LoadInput, LoadedAsset, LoadMetrics, LoadPlatform, LoadRenderer}};
use std::{cell::Cell, error::Error, future::Future, path::Path, pin::Pin, rc::Rc, task::{Context, Poll}, time::{Duration, Instant}};

// These are queued loadRun/Loadable equivalents, each completed only after its
// real operation succeeds. There is no simulated time-based progress.
const TASKS: &[(&str, &str)] = &[
    ("settings", "Settings"), ("bundles", "I18NBundle"), ("tech", "Font"),
    ("assetCache", "DataAssetCache"), ("mods", "Mods"),
    ("contentcreate", "Content"), ("sector-presets", "SectorPreset"),
    ("runtime", "Logic"), ("scripts", "Scripts"), ("modcontent", "Content"),
    ("research", "TechTree"), ("maps", "Map"), ("menu", "MenuRenderer"),
    ("audio", "SoundControl"), ("control", "Control"),
    ("renderer", "Renderer"), ("mod-atlas", "PixmapPacker"),
    ("mod-icons", "Texture"), ("fonts", "Font"), ("ui", "UI"),
    ("contentinit", "ContentLoader"), ("saves", "Saves"),
    ("contenticons", "Content"), ("contentload", "ContentLoader"),
    ("blockicons", "Texture"), ("modpatches", "DataPatcher"),
    ("uiicons", "Texture"), ("planets", "PlanetRenderer"),
    ("world", "BlockRenderer"), ("map-previews", "MapPreviewLoader"),
    ("launch", "ClientLauncher"),
];
const RENDERER_TASK: usize = 15;

#[derive(Debug)]
pub(crate) struct LoadingCancelled;
impl std::fmt::Display for LoadingCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loading closed by user")
    }
}
impl Error for LoadingCancelled {}

pub(crate) struct StartupLoader {
    gpu: Option<LoadRendererGpu>,
    scene: LoadRenderer,
    pub gl: Rc<glow::Context>,
    pub display: Rc<dyn ClientSurface>,
    tasks: &'static [(&'static str, &'static str)],
    current: Option<usize>,
    completed: usize,
    pub ui_scale: f32,
    pub fps_cap: i32,
    pub settings_keys: usize,
    pub mods_count: Option<usize>,
    pub save_slots: Option<usize>,
    pub(crate) username: String,
    version: GameVersion,
    version_string: String,
    cores: usize,
    gles: bool,
    gl_major: i32,
    gl_minor: i32,
    pub(crate) began: Instant,
    last_render: Option<Instant>,
    next_frame: Rc<Cell<Instant>>,
    cancelled: Rc<Cell<bool>>,
    pub(crate) launch: Rc<crate::loading_launch::LoadingLaunch>,
    assets: std::path::PathBuf,
    tech_scale: Option<f32>,
    pub(crate) application_ready: bool,
    pub(crate) startup: crate::client_runtime::ClientStartup,
    pub(crate) capture_loading: Option<std::path::PathBuf>,
}
impl StartupLoader {
    pub(crate) fn new(display: Rc<dyn ClientSurface>, gl: Rc<glow::Context>, assets: &Path, native_only: bool, next_frame: Rc<Cell<Instant>>, cancelled: Rc<Cell<bool>>, launch: Rc<crate::loading_launch::LoadingLaunch>, startup: crate::client_runtime::ClientStartup, username: String) -> Result<Self, Box<dyn Error>> {
        let version = GameVersion::current();
        let gl_version = gl.version();
        let (gles, gl_major, gl_minor) = (gl_version.is_embedded, gl_version.major as i32, gl_version.minor as i32);
        let ui_scale = crate::client_services::ui_scale(startup.mobile, display.scale_factor() as f32, startup.scale_addition, 1.0);
        Ok(Self {
            gpu: Some(LoadRendererGpu::new_with_target(&gl, assets, display.screen_target())?), scene: LoadRenderer::new(),
            gl, display, tasks: if native_only { &TASKS[RENDERER_TASK..] } else { TASKS },
            current: None, completed: 0, ui_scale, fps_cap: 120, settings_keys: 0,
            mods_count: None, save_slots: None,
            username,
            version_string: version.build_string(), version, cores: std::thread::available_parallelism()?.get(),
            gles, gl_major, gl_minor, began: Instant::now(), last_render: None, next_frame, cancelled, launch, assets: assets.to_owned(), tech_scale: None, application_ready: false, startup, capture_loading: None,
        })
    }
    pub async fn stage(&mut self, name: &str) -> Result<(), Box<dyn Error>> {
        if let Some(index) = self.current.take() { self.completed = index + 1; }
        assert_eq!(self.tasks[self.completed].0, name);
        self.current = Some(self.completed);
        // AssetManager.update(1000/20) can run several short tasks in one frame.
        // A single long original task is not split or moved to a worker thread.
        if self.last_render.is_none_or(|time| time.elapsed() >= Duration::from_millis(50)) {
            self.render()?;
            YieldFrame(false).await;
        }
        if self.cancelled.get() { return Err(Box::new(LoadingCancelled)); }
        Ok(())
    }
    pub async fn stage_settings(&mut self, name: &str, settings: &mut mindustry::arc::settings::Settings) -> Result<(), Box<dyn Error>> {
        self.settings_keys = settings.key_size();
        let result = {
            let launch = self.launch.clone();
            let mut stage = std::pin::pin!(self.stage(name));
            std::future::poll_fn(|cx| {
                // This future still owns the one canonical mutable Settings.
                // A pause request must not advance the asset queue.
                match launch.finish_requested(settings) {
                    Err(error) => return Poll::Ready(Err(Box::new(error) as Box<dyn Error>)),
                    Ok(true) => return Poll::Pending,
                    Ok(false) => {},
                }
                stage.as_mut().poll(cx)
            }).await
        };
        match result {
            Err(error) if error.is::<LoadingCancelled>() => {
                if !self.application_ready {
                    let path = settings.get_data_directory().join("launchid.dat");
                    mindustry::entities::application_tasks::finish_launch(settings, &path, &self.version)?;
                    settings.force_save()?;
                }
                Err(error)
            }
            result => result,
        }
    }
    pub fn preferences(&mut self, scale: f32, fps_cap: i32, settings_keys: usize, vsync: bool) -> Result<(), Box<dyn Error>> {
        self.ui_scale = scale; self.fps_cap = fps_cap; self.settings_keys = settings_keys;
        self.display.set_vsync(vsync)?;
        Ok(())
    }
    pub fn load_tech(&mut self, assets: &Path) -> Result<(), Box<dyn Error>> {
        let scale = self.ui_scale;
        self.gpu.as_mut().unwrap().load_tech(&self.gl, assets, scale)?;
        self.tech_scale = Some(scale);
        Ok(())
    }
    fn render(&mut self) -> Result<(), Box<dyn Error>> {
        let size = self.display.inner_size();
        if size.width == 0 || size.height == 0 { return Ok(()); }
        let scale = self.ui_scale;
        if self.tech_scale.is_some_and(|loaded| loaded != scale) {
            self.gpu.as_mut().unwrap().load_tech(&self.gl, &self.assets, scale)?;
            self.tech_scale = Some(scale);
        }
        let loaded: Vec<_> = self.tasks[..self.completed].iter().map(|(name, type_name)| LoadedAsset { name, type_name }).collect();
        let metrics = LoadMetrics {
            cores: self.cores, gles: self.gles, heap_bytes: heap_bytes()?,
            version_build: self.version.build, version_modifier: &self.version.modifier,
            version_build_string: &self.version_string,
            platform: if cfg!(windows) { LoadPlatform::Windows } else if cfg!(target_os="linux") { LoadPlatform::Linux } else if cfg!(target_os="macos") { LoadPlatform::Mac } else { LoadPlatform::Other },
            save_slots: self.save_slots, settings_keys: self.settings_keys, mods_count: self.mods_count,
            gl_major: self.gl_major, gl_minor: self.gl_minor,
        };
        let gpu = self.gpu.as_ref().unwrap();
        let input = LoadInput {
            size: [size.width, size.height], ui_scale: self.ui_scale,
            now_millis: self.began.elapsed().as_millis() as i64, assets_ready: true,
            loaded_count: self.completed, loaded_assets: &loaded,
            progress: self.completed as f32 / self.tasks.len() as f32,
            current_loading: self.current.map(|index| self.tasks[index].0), username: &self.username,
            metrics, render_stencil: gpu.render_stencil(), tech_font: gpu.tech_metrics(),
        };
        let frame = self.scene.draw(&input);
        self.gpu.as_mut().unwrap().set_screen_target(self.display.screen_target());
        self.gpu.as_mut().unwrap().render(&self.gl, &frame)?;
        // Observe only this real completed GPU draw, before its buffer swap.
        if let Some(directory) = &self.capture_loading {
            self.capture_frame(directory, [size.width, size.height])?;
        }
        self.display.present()?;
        self.last_render = Some(Instant::now());
        self.next_frame.set(if self.fps_cap > 0 && self.fps_cap <= 240 { Instant::now() + Duration::from_secs_f64(1.0 / self.fps_cap as f64) } else { Instant::now() });
        Ok(())
    }
    // stage() renders each current task at most once; finish() renders the
    // completed queue once. This observes at most TASKS.len() + 1 frames and
    // never requests a render, advances a task, or waits for a named stage.
    fn capture_frame(&self, directory: &Path, size: [u32; 2]) -> Result<(), Box<dyn Error>> {
        let (stage_index, stage_name) = match self.current {
            Some(index) => (index, self.tasks[index].0),
            None => (self.tasks.len(), "complete"),
        };
        let name = format!("loading-{stage_index:02}-{stage_name}");
        std::fs::create_dir_all(directory)?;
        let image_path = directory.join(format!("{name}.png"));
        let metadata_path = directory.join(format!("{name}.json"));
        let mut pixels = vec![0u8; (size[0] * size[1] * 4) as usize];
        unsafe {
            self.gl.read_pixels(
                0, 0, size[0] as i32, size[1] as i32, glow::RGBA,
                glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        let mut image = image::RgbaImage::from_raw(size[0], size[1], pixels).unwrap();
        image::imageops::flip_vertical_in_place(&mut image);
        image.save(&image_path)?;
        // Task names/types are the fixed ASCII descriptors in the real queue.
        let tasks = self.tasks.iter().enumerate().map(|(index, (task, type_name))| {
            let status = if index < self.completed { "completed" }
                else if self.current == Some(index) { "current" } else { "queued" };
            format!(r#"    {{"index": {index}, "name": "{task}", "type": "{type_name}", "status": "{status}"}}"#)
        }).collect::<Vec<_>>().join(",\n");
        let metadata = format!(r#"{{
  "source": "real-default-framebuffer-before-swap",
  "stage_index": {stage_index},
  "stage_name": "{stage_name}",
  "completed_tasks": {completed},
  "remaining_tasks": {remaining},
  "total_tasks": {total},
  "width": {width},
  "height": {height},
  "scale_factor": {scale_factor},
  "ui_scale": {ui_scale},
  "elapsed_ms": {elapsed_ms},
  "tasks": [
{tasks}
  ]
}}
"#, completed = self.completed, remaining = self.tasks.len() - self.completed,
            total = self.tasks.len(), width = size[0], height = size[1],
            scale_factor = self.display.scale_factor(), ui_scale = self.ui_scale,
            elapsed_ms = self.began.elapsed().as_millis());
        std::fs::write(&metadata_path, metadata)?;
        eprintln!("[LoadingCapture] stage_index={stage_index} stage={stage_name} completed={}/{} image={} metadata={}",
            self.completed, self.tasks.len(), image_path.display(), metadata_path.display());
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), Box<dyn Error>> {
        self.completed = self.current.take().unwrap() + 1;
        assert_eq!(self.completed, self.tasks.len());
        self.render()?;
        self.gpu.take().unwrap().dispose(&self.gl);
        Ok(())
    }
}
impl Drop for StartupLoader {
    fn drop(&mut self) { if let Some(gpu) = self.gpu.take() { gpu.dispose(&self.gl); } }
}
struct YieldFrame(bool);
impl Future for YieldFrame {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 { Poll::Ready(()) } else { self.0 = true; Poll::Pending }
    }
}

// System's default Windows heap is the Rust runtime heap, not process working
// set or system RAM. The allocation statistic is queried, never synthesized.
#[cfg(windows)]
fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    #[repr(C)] struct NativeHeapSummary { size: u32, allocated: usize, committed: usize, reserved: usize, max_reserve: usize }
    #[link(name="kernel32")] unsafe extern "system" {
        fn GetProcessHeap() -> *mut std::ffi::c_void;
        fn HeapSummary(heap: *mut std::ffi::c_void, flags: u32, summary: *mut NativeHeapSummary) -> i32;
    }
    let mut summary = NativeHeapSummary { size: std::mem::size_of::<NativeHeapSummary>() as u32, allocated: 0, committed: 0, reserved: 0, max_reserve: 0 };
    if unsafe { HeapSummary(GetProcessHeap(), 0, &mut summary) } == 0 { return Err(std::io::Error::last_os_error().into()); }
    Ok(Some(summary.allocated as u64))
}
#[cfg(not(windows))]
fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> { Ok(None) }



// The desktop adapter owns WindowId and the concrete native window; the retained
// client and loading future only own the common current-surface operations.
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
pub(super) struct ClientLauncher {
    runtime: crate::client_runtime::ClientRuntime,
    desktop: Option<std::rc::Rc<crate::desktop_surface::DesktopSurface>>,
}
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
impl ClientLauncher {
    pub fn new(config: crate::desktop_launcher::DesktopConfig) -> Self {
        Self { runtime: crate::client_runtime::ClientRuntime::new(config), desktop: None }
    }
    fn start(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        if self.runtime.loading.is_some() { return Ok(()); }
        let (desktop, gl) = crate::desktop_surface::DesktopSurface::create(self.runtime.config(), event_loop)?;
        self.runtime.attach_surface(desktop.clone(), gl)?;
        self.desktop = Some(desktop);
        Ok(())
    }
    fn advance(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.runtime.poll_loading() == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); }
    }
    pub fn result(&mut self) -> Result<(), Box<dyn Error>> { self.runtime.result() }
}
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
impl winit::application::ApplicationHandler for ClientLauncher {
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.runtime.resume() == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); return; }
        if self.runtime.surface().is_some() { return; }
        if let Err(error) = self.start(event_loop) { self.runtime.error = Some(error.to_string()); event_loop.exit(); }
    }
    fn suspended(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.runtime.pause(false) == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); }
        if self.runtime.is_loaded() {
            self.runtime.detach_surface();
            self.desktop.take();
        }
    }
    fn window_event(&mut self, event_loop: &winit::event_loop::ActiveEventLoop, id: winit::window::WindowId, event: winit::event::WindowEvent) {
        let Some(desktop) = &self.desktop else { return; };
        if id != desktop.window().id() { return; }
        // SDL_EVENT_DROP_FILE calls ClientLauncher.fileDropped, not input.
        // Queue before the loaded gate so the retained runtime posts imports
        // received during startup/reattachment to its canonical application.
        if let winit::event::WindowEvent::DroppedFile(path) = event {
            let file = mindustry::arc::files::Fi::new(path);
            if file.ext_equals("msav") || file.ext_equals("msch") {
                if let Err(error) = self.runtime.import_file(file.path()) {
                    self.runtime.error = Some(error.to_string());
                    event_loop.exit();
                }
            }
            return;
        }
        // SDL dispatches focus changes to ApplicationListener pause/resume.
        // Keep forwarding Focused(false) below for the original input cleanup.
        if let winit::event::WindowEvent::Focused(focused) = &event {
            let outcome = if *focused { self.runtime.resume() } else { self.runtime.pause(false) };
            if outcome == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); return; }
        }
        if self.runtime.is_loaded() {
            if let Some(input) = crate::desktop_input_adapter::window_input(event, self.runtime.text_field_focused()) {
                if self.runtime.input(input) == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); }
            }
            return;
        }
        let Some(loading) = &self.runtime.loading else { return; };
        match event {
            winit::event::WindowEvent::CloseRequested => { loading.cancelled.set(true); self.advance(event_loop); },
            winit::event::WindowEvent::Resized(size) => loading.display.resize(size.width, size.height),
            winit::event::WindowEvent::RedrawRequested => self.advance(event_loop),
            _ => {},
        }
    }
    fn about_to_wait(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        if self.runtime.is_loaded() {
            if !self.runtime.config().visible && self.runtime.surface().is_some() && Instant::now() >= self.runtime.frame_deadline() {
                if self.runtime.frame() == crate::client_runtime::ClientOutcome::Exit { event_loop.exit(); return; }
            }
            if let Some(surface) = self.runtime.surface() {
                if Instant::now() >= self.runtime.frame_deadline() { surface.request_redraw(); }
                event_loop.set_control_flow(match self.runtime.frame_schedule() {
                    crate::client_runtime::FrameSchedule::WaitUntil(deadline) => winit::event_loop::ControlFlow::WaitUntil(deadline),
                    crate::client_runtime::FrameSchedule::Poll => winit::event_loop::ControlFlow::Poll,
                });
            }
            return;
        }
        let Some(loading) = &self.runtime.loading else { return; };
        let due = Instant::now() >= loading.next_frame.get();
        if due && !loading.visible { self.advance(event_loop); }
        if let Some(loading) = &self.runtime.loading {
            if due { loading.display.request_redraw(); }
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(loading.next_frame.get()));
        }
    }
    fn exiting(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) { self.runtime.dispose(); }
}
