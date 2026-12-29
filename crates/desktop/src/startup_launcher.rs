// Source: core/src/mindustry/ClientLauncher.java and graphics/LoadRenderer.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlApplication.java
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlGraphics.java
// Loading is a main-thread future: original Rc/World/GL objects never cross a
// worker boundary. Each await is an actual completed asset-task boundary.
use crate::{Application, DesktopConfig, load_renderer_gpu::LoadRendererGpu};
use crate::gl_profiler as glow;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use std::{ffi::CString, num::NonZeroU32};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use mindustry::net::crash_handler::Runtime;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use glutin::{
    config::{ConfigTemplateBuilder, GlConfig},
    context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version},
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use glutin_winit::DisplayBuilder;
use mindustry::{
    core::Version as GameVersion,
    graphics::load_renderer::{LoadInput, LoadMetrics, LoadPlatform, LoadRenderer, LoadedAsset},
    net::crash_handler::{Crash, CrashHandler},
    ui::fragments::hud_fragment::HudMemory,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use raw_window_handle::HasWindowHandle;
use std::{
    cell::{Cell, RefCell},
    error::Error,
    future::Future,
    path::Path,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow},
    window::{Icon, Window, WindowId},
};

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) struct NativeDisplay {
    pub window: Rc<crate::client_window::MobileWindow>,
    pub platform: crate::platform::PlatformServices,
    pub gl: Rc<RefCell<Rc<glow::Context>>>,
    pub locale: String,
    pub username: String,
    #[cfg(target_os = "ios")]
    pub ios_version: i32,
    pub local: std::path::PathBuf,
    pub pause_requested: Cell<bool>,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(super) struct NativeDisplay {
    pub cursors: Rc<super::native_cursor::NativeCursors>,
    pub context: Rc<PossiblyCurrentContext>,
    pub surface: Rc<Surface<WindowSurface>>,
    pub window: Rc<Window>,
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl NativeDisplay {
    fn create(
        config: &DesktopConfig,
        version: &GameVersion,
        intel: bool,
        event_loop: &ActiveEventLoop,
    ) -> Result<(Rc<Self>, Rc<glow::Context>), Box<dyn Error>> {
        let icon = if cfg!(target_os = "macos") && version.build != -1 {
            None
        } else {
            let icon = image::open(config.assets.join("icons/icon.png"))?.into_rgba8();
            let (width, height) = icon.dimensions();
            Some(Icon::from_rgba(icon.into_raw(), width, height)?)
        };
        let cursors = Rc::new(super::native_cursor::NativeCursors::load(&config.assets, event_loop)?);
        let attributes = Window::default_attributes()
            .with_cursor(cursors.arrow())
            .with_title("Mindustry")
            .with_inner_size(LogicalSize::new(config.width, config.height))
            .with_maximized(config.maximized)
            .with_visible(config.visible)
            .with_window_icon(icon);
        let mut template = ConfigTemplateBuilder::new().with_alpha_size(8);
        if config.samples != 0 {
            template = template.with_multisampling(config.samples);
        }
        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(attributes))
            .build(event_loop, template, |configs| {
                configs
                    .max_by_key(|c| c.num_samples())
                    .expect("OpenGL configuration")
            })
            .map_err(|error| format!("Couldn't create window: {error}"))?;
        let window = window.expect("DisplayBuilder was given window attributes");
        let raw = window.window_handle()?.as_raw();
        let display = gl_config.display();
        let core = cfg!(target_os = "macos") || config.core_profile.unwrap_or(!intel);
        let mut versions = config.gl_versions(intel).iter().peekable();
        let context = loop {
            let &(major, minor) = versions.next().unwrap();
            let profile = if major != 2 && core {
                GlProfile::Core
            } else {
                GlProfile::Compatibility
            };
            let attributes = ContextAttributesBuilder::new()
                .with_profile(profile)
                .with_context_api(ContextApi::OpenGl(Some(Version::new(major, minor))))
                .build(Some(raw));
            match unsafe { display.create_context(&gl_config, &attributes) } {
                Ok(context) => break context,
                Err(error) => {
                    crate::native_log::error!("Failed to initialize OpenGL {major}.{minor}: {error}");
                    if versions.peek().is_none() {
                        return Err(format!("Couldn't create window: {error}").into());
                    }
                }
            }
        };
        // A window can report a zero extent while it is being created (for
        // example when restored from a minimized state).  Winit/glutin
        // requires non zero surface dimensions, so keep the initial surface
        // valid and let the first non zero resize update it afterwards.
        let size = window.inner_size();
        let width = NonZeroU32::new(size.width.max(1)).unwrap();
        let height = NonZeroU32::new(size.height.max(1)).unwrap();
        let attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(raw, width, height);
        let surface = unsafe { display.create_window_surface(&gl_config, &attributes)? };
        let context = context.make_current(&surface)?;
        let gl = unsafe {
            ::glow::Context::from_loader_function(|name| {
                let address = display.get_proc_address(&CString::new(name).unwrap());
                // GL_EXT_framebuffer_object exposes the same operations
                // under EXT names on OpenGL 2.x.
                if address.is_null() && matches!(name,
                    "glGenFramebuffers" | "glBindFramebuffer" | "glDeleteFramebuffers" |
                    "glCheckFramebufferStatus" | "glFramebufferTexture2D" | "glFramebufferRenderbuffer" |
                    "glGenRenderbuffers" | "glBindRenderbuffer" | "glRenderbufferStorage" |
                    "glDeleteRenderbuffers" | "glGenerateMipmap")
                {
                    display.get_proc_address(&CString::new(format!("{name}EXT")).unwrap())
                } else {
                    address
                }
            })
        };
        Ok((
            Rc::new(Self {
                cursors,
                context: Rc::new(context),
                surface: Rc::new(surface),
                window: Rc::new(window),
            }),
            Rc::new(glow::Context::with_profile(gl, config.gl_trace, !intel || config.gl.is_some())),
        ))
    }
    fn resize(&self, size: winit::dpi::PhysicalSize<u32>) {
        if size.width != 0 && size.height != 0 {
            self.surface.resize(
                &self.context,
                NonZeroU32::new(size.width).unwrap(),
                NonZeroU32::new(size.height).unwrap(),
            );
        }
    }
}

// These are queued loadRun/Loadable equivalents, each completed only after its
// real operation succeeds. There is no simulated time-based progress.
const TASKS: &[(&str, &str)] = &[
    ("settings", "Settings"),
    ("bundles", "I18NBundle"),
    ("tech", "Font"),
    ("assetCache", "DataAssetCache"),
    ("mods", "Mods"),
    ("contentcreate", "Content"),
    ("sector-presets", "SectorPreset"),
    ("runtime", "Logic"),
    ("scripts", "Scripts"),
    ("modcontent", "Content"),
    ("research", "TechTree"),
    ("maps", "Map"),
    ("menu", "MenuRenderer"),
    ("audio", "SoundControl"),
    ("control", "Control"),
    ("renderer", "Renderer"),
    ("mod-atlas", "PixmapPacker"),
    ("mod-icons", "Texture"),
    ("fonts", "Font"),
    ("ui", "UI"),
    ("contentinit", "ContentLoader"),
    ("saves", "Saves"),
    ("contenticons", "Content"),
    ("contentload", "ContentLoader"),
    ("blockicons", "Texture"),
    ("modpatches", "DataPatcher"),
    ("uiicons", "Texture"),
    ("planets", "PlanetRenderer"),
    ("world", "BlockRenderer"),
    ("map-previews", "MapPreviewLoader"),
    ("launch", "ClientLauncher"),
];
const RENDERER_TASK: usize = 15;

// ClientLauncher.update advances an absolute clock. A cap change starts a
// new schedule immediately instead of adding a frame to the old deadline.
pub(super) fn next_frame_deadline(
    previous: Instant,
    now: Instant,
    fps: i32,
    last_target: &mut i32,
) -> Instant {
    let fps = if cfg!(target_os = "ios") { 0 } else { fps };
    let changed = *last_target != -1 && *last_target != fps;
    *last_target = fps;
    if (1..=240).contains(&fps) && !changed {
        previous + Duration::from_nanos(1_000_000_000 / fps as u64)
    } else {
        now
    }
}

// Android's render thread has no winit WaitUntil. ClientLauncher delays
// presentation there; on iOS the display link supplies the frame rate.
#[cfg(target_os = "android")]
pub(super) fn wait_for_frame(deadline: Instant) {
    let now = Instant::now();
    if deadline > now {
        std::thread::sleep(deadline - now);
    }
}

pub(super) struct StartupLoader {
    pub(super) crash: Rc<RefCell<CrashHandler>>,
    gpu: Option<LoadRendererGpu>,
    scene: LoadRenderer,
    pub gl: Rc<glow::Context>,
    pub display: Rc<NativeDisplay>,
    tasks: &'static [(&'static str, &'static str)],
    current: Option<usize>,
    completed: usize,
    pub ui_scale: f32,
    pub fps_cap: i32,
    last_target_fps: i32,
    pub settings_keys: usize,
    pub mods_count: Option<usize>,
    pub save_slots: Option<usize>,
    pub(super) username: String,
    pub(super) version: GameVersion,
    version_string: String,
    cores: usize,
    gles: bool,
    gl_major: i32,
    gl_minor: i32,
    began: Instant,
    last_render: Option<Instant>,
    next_frame: Rc<Cell<Instant>>,
    cancelled: Rc<Cell<bool>>,
    assets: std::path::PathBuf,
    tech_scale: Option<f32>,
    application_ready: bool,
    capture_loading: Option<std::path::PathBuf>,
}
impl StartupLoader {
    fn new(
        display: Rc<NativeDisplay>,
        gl: Rc<glow::Context>,
        assets: &Path,
        version: GameVersion,
        resuming: bool,
        crash: Rc<RefCell<CrashHandler>>,
        next_frame: Rc<Cell<Instant>>,
        cancelled: Rc<Cell<bool>>,
    ) -> Result<Self, Box<dyn Error>> {
        let gl_version = gl.version();
        let (gles, gl_major, gl_minor) = (
            gl_version.is_embedded,
            gl_version.major as i32,
            gl_version.minor as i32,
        );
        Ok(Self {
            crash,
            gpu: Some(LoadRendererGpu::new(&gl, assets)?),
            scene: LoadRenderer::new(),
            gl,
            tasks: if resuming {
                &TASKS[RENDERER_TASK..]
            } else {
                TASKS
            },
            current: None,
            completed: 0,
            ui_scale: 1.0,
            fps_cap: 120,
            last_target_fps: -1,
            settings_keys: 0,
            mods_count: None,
            save_slots: None,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            username: std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })?,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            username: display.username.clone(),
            display,
            version_string: version.build_string(),
            version,
            cores: std::thread::available_parallelism()?.get(),
            gles,
            gl_major,
            gl_minor,
            began: Instant::now(),
            last_render: None,
            next_frame,
            cancelled,
            assets: assets.to_owned(),
            tech_scale: None,
            application_ready: false,
            capture_loading: None,
        })
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn log_platform(&self) -> Result<(), Box<dyn Error>> {
        let crash = self.crash.borrow();
        crate::mobile_crash::install(crash.clone());
        #[cfg(target_os = "android")]
        {
            crate::native_log::info!("[JAVA] Version: {}", crash.java_version.as_ref().unwrap());
            crate::native_log::info!("[ANDROID] API level: {}", crash.android_api.unwrap());
            let bytes = with_android_runtime(|env, runtime| {
                env.call_method(runtime, "maxMemory", "()J", &[])?.j()
            })?;
            crate::native_log::info!(
                "[RAM] Available: {}",
                mindustry::arc::util::strings::format_byte_count(bytes)
            );
        }
        #[cfg(target_os = "ios")]
        crate::native_log::info!("[iOS] OS version: {}", self.display.ios_version);
        Ok(())
    }
    pub async fn stage(&mut self, name: &str) -> Result<(), Box<dyn Error>> {
        // The OS can recreate EGL before the first frame is ever drawn.
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.restore_loading_context()?;
        self.checkpoint(name, None).await
    }
    async fn checkpoint(
        &mut self,
        name: &str,
        _settings: Option<&mut mindustry::arc::settings::Settings>,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(index) = self.current.take() {
            self.completed = index + 1;
        }
        assert_eq!(self.tasks[self.completed].0, name);
        self.current = Some(self.completed);
        // AssetManager.update(1000/20) can run several short tasks in one frame.
        // A single long original task is not split or moved to a worker thread.
        if self
            .last_render
            .is_none_or(|time| time.elapsed() >= Duration::from_millis(50))
        {
            self.render()?;
            YieldFrame(false).await;
            // ClientLauncher.pause also finishes the launch while the startup
            // future owns the only Settings, without starting the next task.
            #[cfg(any(target_os = "android", target_os = "ios"))]
            {
                let mut settings = _settings;
                while self.display.pause_requested.replace(false) {
                    if let Some(settings) = settings.as_deref_mut() {
                        self.finish_launch(settings)?;
                    }
                    YieldFrame(false).await;
                }
            }
        }
        if self.cancelled.get() {
            return Err(Box::new(LoadingCancelled));
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.restore_loading_context()?;
        Ok(())
    }
    fn finish_launch(
        &self,
        settings: &mut mindustry::arc::settings::Settings,
    ) -> Result<(), Box<dyn Error>> {
        let path = settings.get_data_directory().join("launchid.dat");
        mindustry::entities::application_tasks::finish_launch(settings, &path, &self.version)?;
        settings.force_save()?;
        Ok(())
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn restore_loading_context(&mut self) -> Result<(), Box<dyn Error>> {
        if self.gl.is_lost() {
            let gl = self.display.gl.borrow().clone();
            crate::planet_gpu::NativeCubemap::restore_all(&self.gl, &gl)?;
            self.gpu.take().unwrap().dispose(&self.gl);
            self.gl = gl;
            let version = self.gl.version();
            self.gles = version.is_embedded;
            self.gl_major = version.major as i32;
            self.gl_minor = version.minor as i32;
            self.gpu = Some(LoadRendererGpu::new(&self.gl, &self.assets)?);
            if self.tech_scale.is_some() {
                let scale = self.display.window.scale_factor() as f32 * self.ui_scale;
                self.gpu.as_mut().unwrap().load_tech(&self.gl, &self.assets, scale)?;
                self.tech_scale = Some(scale);
            }
        }
        Ok(())
    }
    pub async fn stage_settings(
        &mut self,
        name: &str,
        settings: &mut mindustry::arc::settings::Settings,
    ) -> Result<(), Box<dyn Error>> {
        self.settings_keys = settings.key_size();
        match self.checkpoint(name, Some(settings)).await {
            Err(error) if error.is::<LoadingCancelled>() => {
                if !self.application_ready {
                    self.finish_launch(settings)?;
                }
                Err(error)
            }
            result => result,
        }
    }
    /// The renderer is a local in create_window until the first world cache is
    /// complete. Restore that renderer, not a new application, across EGL loss.
    pub async fn stage_renderer(
        &mut self,
        name: &str,
        app: &mut Application,
        _renderer: Option<&mut crate::Renderer>,
    ) -> Result<(), Box<dyn Error>> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let previous = self.gl.clone();
        self.stage_settings(name, &mut app.ui.settings.settings).await?;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if previous.is_lost() {
            if let Some(renderer) = _renderer {
                app.restore_loading_renderer(renderer, self.gl.clone(), name)?;
            } else {
                app.restore_graphics(self.gl.clone())?;
            }
        }
        Ok(())
    }
    pub fn preferences(
        &mut self,
        scale: f32,
        fps_cap: i32,
        settings_keys: usize,
        _vsync: bool,
    ) -> Result<(), Box<dyn Error>> {
        self.ui_scale = scale;
        self.fps_cap = fps_cap;
        self.settings_keys = settings_keys;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.display.surface.set_swap_interval(
            &self.display.context,
            if _vsync {
                SwapInterval::Wait(NonZeroU32::new(1).unwrap())
            } else {
                SwapInterval::DontWait
            },
        )?;
        Ok(())
    }
    pub fn load_tech(&mut self, assets: &Path) -> Result<(), Box<dyn Error>> {
        let scale = self.display.window.scale_factor() as f32 * self.ui_scale;
        self.gpu
            .as_mut()
            .unwrap()
            .load_tech(&self.gl, assets, scale)?;
        self.tech_scale = Some(scale);
        Ok(())
    }
    fn render(&mut self) -> Result<(), Box<dyn Error>> {
        let size = self.display.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let scale = self.display.window.scale_factor() as f32 * self.ui_scale;
        if self.tech_scale.is_some_and(|loaded| loaded != scale) {
            self.gpu
                .as_mut()
                .unwrap()
                .load_tech(&self.gl, &self.assets, scale)?;
            self.tech_scale = Some(scale);
        }
        let loaded: Vec<_> = self.tasks[..self.completed]
            .iter()
            .map(|(name, type_name)| LoadedAsset { name, type_name })
            .collect();
        let metrics = LoadMetrics {
            cores: self.cores,
            gles: self.gles,
            heap_bytes: heap_bytes()?,
            version_build: self.version.build,
            version_modifier: &self.version.modifier,
            version_build_string: &self.version_string,
            platform: if cfg!(windows) {
                LoadPlatform::Windows
            } else if cfg!(target_os = "linux") {
                LoadPlatform::Linux
            } else if cfg!(target_os = "macos") {
                LoadPlatform::Mac
            } else {
                LoadPlatform::Other
            },
            save_slots: self.save_slots,
            settings_keys: self.settings_keys,
            mods_count: self.mods_count,
            gl_major: self.gl_major,
            gl_minor: self.gl_minor,
        };
        let gpu = self.gpu.as_ref().unwrap();
        let input = LoadInput {
            size: [size.width, size.height],
            ui_scale: self.display.window.scale_factor() as f32 * self.ui_scale,
            now_millis: self.began.elapsed().as_millis() as i64,
            assets_ready: true,
            loaded_count: self.completed,
            loaded_assets: &loaded,
            progress: self.completed as f32 / self.tasks.len() as f32,
            current_loading: self.current.map(|index| self.tasks[index].0),
            username: &self.username,
            metrics,
            render_stencil: gpu.render_stencil(),
            tech_font: gpu.tech_metrics(),
        };
        let frame = self.scene.draw(&input);
        self.gpu.as_mut().unwrap().render(&self.gl, &frame)?;
        // Observe only this real completed GPU draw, before its buffer swap.
        if let Some(directory) = &self.capture_loading {
            self.capture_frame(directory, [size.width, size.height])?;
        }
        self.gl.end_frame();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.display.surface.swap_buffers(&self.display.context)?;
        self.last_render = Some(Instant::now());
        self.next_frame.set(next_frame_deadline(
            self.next_frame.get(), Instant::now(), self.fps_cap, &mut self.last_target_fps,
        ));
        #[cfg(target_os = "android")]
        wait_for_frame(self.next_frame.get());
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
                0,
                0,
                size[0] as i32,
                size[1] as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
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
        let metadata = format!(
            r#"{{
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
"#,
            completed = self.completed,
            remaining = self.tasks.len() - self.completed,
            total = self.tasks.len(),
            width = size[0],
            height = size[1],
            scale_factor = self.display.window.scale_factor(),
            ui_scale = self.ui_scale,
            elapsed_ms = self.began.elapsed().as_millis()
        );
        std::fs::write(&metadata_path, metadata)?;
        eprintln!(
            "[LoadingCapture] stage_index={stage_index} stage={stage_name} completed={}/{} image={} metadata={}",
            self.completed,
            self.tasks.len(),
            image_path.display(),
            metadata_path.display()
        );
        Ok(())
    }
    pub fn finish(&mut self) -> Result<(), Box<dyn Error>> {
        self.completed = self.current.take().unwrap() + 1;
        assert_eq!(self.completed, self.tasks.len());
        self.render()?;
        self.gpu.take().unwrap().dispose(&self.gl);
        crate::native_log::info!("Total time to load: {}ms", self.began.elapsed().as_millis());
        Ok(())
    }
}
impl Drop for StartupLoader {
    fn drop(&mut self) {
        if let Some(gpu) = self.gpu.take() {
            gpu.dispose(&self.gl);
        }
    }
}
struct YieldFrame(bool);
impl Future for YieldFrame {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

// System's default Windows heap is the Rust runtime heap, not process working
// set or system RAM. The allocation statistic is queried, never synthesized.
#[cfg(windows)]
pub(super) fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    #[repr(C)]
    struct NativeHeapSummary {
        size: u32,
        allocated: usize,
        committed: usize,
        reserved: usize,
        max_reserve: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessHeap() -> *mut std::ffi::c_void;
        fn HeapSummary(
            heap: *mut std::ffi::c_void,
            flags: u32,
            summary: *mut NativeHeapSummary,
        ) -> i32;
    }
    let mut summary = NativeHeapSummary {
        size: std::mem::size_of::<NativeHeapSummary>() as u32,
        allocated: 0,
        committed: 0,
        reserved: 0,
        max_reserve: 0,
    };
    if unsafe { HeapSummary(GetProcessHeap(), 0, &mut summary) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(Some(summary.allocated as u64))
}
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(super) fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    // glibc's arena allocation count excludes its separately mmap'd blocks.
    #[repr(C)]
    struct MallInfo {
        arena: usize,
        ordblks: usize,
        smblks: usize,
        hblks: usize,
        hblkhd: usize,
        usmblks: usize,
        fsmblks: usize,
        uordblks: usize,
        fordblks: usize,
        keepcost: usize,
    }
    unsafe extern "C" {
        fn mallinfo2() -> MallInfo;
    }
    let info = unsafe { mallinfo2() };
    Ok(Some((info.uordblks + info.hblkhd) as u64))
}

#[cfg(target_vendor = "apple")]
pub(super) fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    #[repr(C)]
    #[derive(Default)]
    struct MallocStatistics {
        blocks_in_use: u32,
        size_in_use: usize,
        max_size_in_use: usize,
        size_allocated: usize,
    }
    unsafe extern "C" {
        fn malloc_zone_statistics(zone: *mut std::ffi::c_void, stats: *mut MallocStatistics);
    }
    let mut stats = MallocStatistics::default();
    // A null zone asks libmalloc for the aggregate across all zones.
    unsafe { malloc_zone_statistics(std::ptr::null_mut(), &mut stats) };
    Ok(Some(stats.size_in_use as u64))
}

#[cfg(not(any(
    windows,
    target_vendor = "apple",
    target_os = "android",
    all(target_os = "linux", target_env = "gnu")
)))]
pub(super) fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    Ok(None)
}

#[cfg(not(target_os = "android"))]
pub(super) fn hud_heaps() -> Result<Option<HudMemory>, Box<dyn Error>> {
    Ok(heap_bytes()?.map(HudMemory::Single))
}

#[cfg(target_os = "android")]
fn with_android_runtime<T>(
    action: impl FnOnce(&mut jni::JNIEnv<'_>, &jni::objects::JObject<'_>) -> jni::errors::Result<T>,
) -> jni::errors::Result<T> {
    // The Activity initializes ndk-context before starting the GL-thread client.
    let vm = unsafe { jni::JavaVM::from_raw(ndk_context::android_context().vm().cast())? };
    let mut env = vm.get_env()?;
    env.with_local_frame(8, |env| {
        let runtime = env
            .call_static_method("java/lang/Runtime", "getRuntime", "()Ljava/lang/Runtime;", &[])?
            .l()?;
        action(env, &runtime)
    })
}

// Arc Application.getJavaHeap and AndroidApplication.getNativeHeap.
#[cfg(target_os = "android")]
fn android_heaps() -> jni::errors::Result<(u64, u64)> {
    with_android_runtime(|env, runtime| {
        let total = env.call_method(runtime, "totalMemory", "()J", &[])?.j()?;
        let free = env.call_method(runtime, "freeMemory", "()J", &[])?.j()?;
        let native = env
            .call_static_method("android/os/Debug", "getNativeHeapAllocatedSize", "()J", &[])?
            .j()?;
        Ok(((total - free) as u64, native as u64))
    })
}

#[cfg(target_os = "android")]
pub(super) fn heap_bytes() -> Result<Option<u64>, Box<dyn Error>> {
    Ok(Some(android_heaps()?.0))
}

#[cfg(target_os = "android")]
pub(super) fn hud_heaps() -> Result<Option<HudMemory>, Box<dyn Error>> {
    let (java, native) = android_heaps()?;
    Ok(Some(HudMemory::Android { java, native }))
}

#[derive(Debug)]
struct LoadingCancelled;
impl std::fmt::Display for LoadingCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loading closed by user")
    }
}
impl Error for LoadingCancelled {}
struct LoadFailure {
    error: Box<dyn Error>,
    application: Option<Box<Application>>,
}
type LoadFuture = Pin<Box<dyn Future<Output = Result<Box<Application>, LoadFailure>>>>;
struct Loading {
    future: LoadFuture,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    started: bool,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    display: Rc<NativeDisplay>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    next_frame: Rc<Cell<Instant>>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    visible: bool,
    cancelled: Rc<Cell<bool>>,
}
pub(super) struct ClientLauncher {
    config: Option<DesktopConfig>,
    loading: Option<Loading>,
    pub(super) application: Option<Box<Application>>,
    error: Option<Crash>,
    pub(super) crash: Rc<RefCell<CrashHandler>>,
}
impl ClientLauncher {
    pub fn new(config: DesktopConfig) -> Self {
        let directory = config.resolved_data_directory();
        Self {
            crash: Rc::new(RefCell::new(CrashHandler::new(directory, false))),
            config: Some(config),
            loading: None,
            application: None,
            error: None,
        }
    }
    pub(super) fn start(
        &mut self,
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        event_loop: &ActiveEventLoop,
        #[cfg(any(target_os = "android", target_os = "ios"))]
        display: Rc<NativeDisplay>,
    ) -> Result<(), Box<dyn Error>> {
        if self.loading.is_some() {
            return Ok(());
        }
        let (config, _directory, version) = if let Some(app) = &self.application {
            (&app.config, app.config.resolved_data_directory(), app.version.clone())
        } else {
            let config = self.config.as_mut().unwrap();
            let version = GameVersion::load(&config.assets)?;
            // Vars.loadSettings uses the Steam edition's local data directory
            // even when the client isn't running. Explicit paths take priority.
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if version.is_steam && config.data_directory.is_none() {
                config.data_directory = Some(std::env::current_dir()?.join("saves"));
            }
            let directory = config.resolved_data_directory();
            let mut crash = self.crash.borrow_mut();
            crash.version = version.clone();
            crash.data_directory.clone_from(&directory);
            std::fs::create_dir_all(&directory)?;
            crate::native_log::load_file_logger(&directory);
            (&*config, directory, version)
        };
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let intel = crate::intel_gpu_check::was_intel(&_directory.join("was_intel_gpu"));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let (display, gl) = NativeDisplay::create(config, &version, intel, event_loop)?;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let visible = config.visible;
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let gl = display.gl.borrow().clone();
        let next_frame = Rc::new(Cell::new(Instant::now()));
        let cancelled = Rc::new(Cell::new(false));
        let mut loader = StartupLoader::new(
            display.clone(),
            gl,
            &config.assets,
            version,
            self.application.is_some(),
            self.crash.clone(),
            next_frame.clone(),
            cancelled.clone(),
        )?;
        // Capture only the initial startup, not subsequent native resumes.
        if self.application.is_none() {
            loader.capture_loading = config.capture_loading.clone();
        }
        let existing = self.application.take();
        let config = self.config.take();
        let future = Box::pin(async move {
            let mut app = match existing {
                Some(app) => {
                    if let Err(error) = loader.preferences(
                        app.ui_scale,
                        app.fps_cap,
                        app.ui.settings.settings.key_size(),
                        app.ui.settings.settings.get_bool("vsync"),
                    ) {
                        return Err(LoadFailure {
                            error,
                            application: Some(app),
                        });
                    }
                    loader.mods_count = Some(app.mods.mods.len());
                    loader.save_slots = Some(app.saves.get_save_slots().len());
                    if let Err(error) = loader.load_tech(&app.config.assets) {
                        return Err(LoadFailure {
                            error,
                            application: Some(app),
                        });
                    }
                    app
                }
                None => Application::new(config.unwrap(), &mut loader)
                    .await
                    .map_err(|error| LoadFailure {
                        error,
                        application: None,
                    })?,
            };
            loader.application_ready = true;
            if let Err(error) = app.create_window(&mut loader).await {
                return Err(LoadFailure {
                    error,
                    application: Some(app),
                });
            }
            if let Err(error) = loader.finish() {
                return Err(LoadFailure {
                    error,
                    application: Some(app),
                });
            }
            // Final current dimensions, after the final loading await. The same
            // surface may have resized at map-previews or launch checkpoints.
            if let Err(error) = app.resize_client() {
                return Err(LoadFailure {
                    error: error.into(),
                    application: Some(app),
                });
            }
            app.last_frame = Instant::now();
            app.next_frame = Instant::now();
            Ok(app)
        });
        self.loading = Some(Loading {
            future,
            #[cfg(any(target_os = "android", target_os = "ios"))]
            started: false,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            display,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            next_frame,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            visible,
            cancelled,
        });
        Ok(())
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn pause_loading(&mut self, display: &NativeDisplay) {
        if self.loading.as_ref().is_some_and(|loading| loading.started) {
            display.pause_requested.set(true);
            self.advance(display.window.as_ref());
        }
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn cancel_loading(&mut self, window: &crate::client_window::MobileWindow) {
        if let Some(loading) = &self.loading {
            if loading.started {
                loading.cancelled.set(true);
                self.advance(window);
            } else {
                self.loading = None;
            }
        }
    }
    pub(super) fn advance(&mut self, event_loop: &dyn crate::client_window::ApplicationEventLoop) {
        let Some(loading) = &mut self.loading else {
            return;
        };
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            loading.started = true;
        }
        let mut context = Context::from_waker(Waker::noop());
        match loading.future.as_mut().poll(&mut context) {
            Poll::Pending => {}
            Poll::Ready(Ok(application)) => {
                self.application = Some(application);
                self.loading = None;
            }
            Poll::Ready(Err(failure)) => {
                let cancelled = failure.error.is::<LoadingCancelled>();
                self.application = failure.application;
                if !cancelled {
                    let error = Crash::from_error(failure.error.as_ref());
                    if let Some(app) = &mut self.application {
                        app.error = Some(error.clone());
                    }
                    self.error = Some(error);
                }
                self.loading = None;
                event_loop.exit();
            }
        }
    }
    pub(super) fn take_error(&mut self) -> Option<Crash> {
        let application_error = self.application.as_mut().and_then(|app| app.error.take());
        self.error.take().or(application_error)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn result(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(error) = self.take_error() {
            return Err(error.into());
        }
        Ok(())
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn handle_crash(&mut self, visible: bool, crash: &Crash) -> std::process::ExitCode {
        let mut handler = self.crash.borrow_mut();
        let runtime = self.application.as_mut().map(|app| Runtime {
            mods: &app.mods,
            settings: &mut app.ui.settings.settings,
            state: &app.logic.state,
            net: &mut app.net,
        });
        crate::error_dialog::crash(visible, crash, &mut handler, runtime)
    }
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl ApplicationHandler for ClientLauncher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self
            .application
            .as_ref()
            .is_some_and(|app| app.native.is_some())
        {
            return;
        }
        if let Err(error) = self.start(event_loop) {
            self.error = Some(Crash::from_error(error.as_ref()));
            event_loop.exit();
        }
    }
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(app) = &mut self.application {
            app.suspended(event_loop);
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(app) = &mut self.application {
            app.window_event(event_loop, id, event);
            return;
        }
        let Some(loading) = &self.loading else {
            return;
        };
        if id != loading.display.window.id() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                loading.cancelled.set(true);
                self.advance(event_loop);
            }
            WindowEvent::Resized(size) => loading.display.resize(size),
            WindowEvent::RedrawRequested => self.advance(event_loop),
            _ => {}
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(app) = &mut self.application {
            app.about_to_wait(event_loop);
            return;
        }
        let Some(loading) = &self.loading else {
            return;
        };
        let due = Instant::now() >= loading.next_frame.get();
        if due && !loading.visible {
            self.advance(event_loop);
        }
        if let Some(loading) = &self.loading {
            if due {
                loading.display.window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(loading.next_frame.get()));
        }
    }
    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(app) = &mut self.application {
            app.exiting(event_loop);
        }
    }
}
