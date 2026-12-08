// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Native display construction retained from the existing desktop loading path.
use crate::{
    DesktopConfig,
    client_surface::{ClientSurface, SurfaceCursor, SurfaceSize},
};
use glutin::{
    config::{ConfigTemplateBuilder, GlConfig},
    context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version},
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use glutin_winit::DisplayBuilder;
use raw_window_handle::HasWindowHandle;
use std::{error::Error, ffi::CString, num::NonZeroU32, rc::Rc};
use winit::{
    dpi::LogicalSize,
    event_loop::ActiveEventLoop,
    window::{CursorIcon, Fullscreen, Icon, Window},
};

pub(crate) struct DesktopSurface {
    context: Rc<PossiblyCurrentContext>,
    surface: Rc<Surface<WindowSurface>>,
    window: Rc<Window>,
}

impl DesktopSurface {
    pub(crate) fn create(
        config: &DesktopConfig,
        event_loop: &ActiveEventLoop,
    ) -> Result<(Rc<Self>, Rc<glow::Context>), Box<dyn Error>> {
        let icon = image::open(config.assets.join("icons/icon.png"))?.into_rgba8();
        let icon = Icon::from_rgba(icon.as_raw().clone(), icon.width(), icon.height())?;
        let attributes = Window::default_attributes().with_title("Mindustry")
            .with_inner_size(LogicalSize::new(config.width, config.height))
            .with_maximized(config.maximized).with_visible(config.visible).with_window_icon(Some(icon));
        let mut template = ConfigTemplateBuilder::new().with_alpha_size(8);
        if config.samples != 0 { template = template.with_multisampling(config.samples); }
        let (window, gl_config) = DisplayBuilder::new().with_window_attributes(Some(attributes))
            .build(event_loop, template, |configs| configs.max_by_key(|c| c.num_samples()).expect("OpenGL configuration"))?;
        let window = window.expect("DisplayBuilder was given window attributes");
        let raw = window.window_handle()?.as_raw();
        let display = gl_config.display();
        let attributes = ContextAttributesBuilder::new()
            .with_profile(if config.core_profile { GlProfile::Core } else { GlProfile::Compatibility })
            .with_context_api(ContextApi::OpenGl(Some(Version::new(config.gl.0, config.gl.1)))).build(Some(raw));
        let context = unsafe { display.create_context(&gl_config, &attributes)? };
        let size = window.inner_size();
        let attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(raw, NonZeroU32::new(size.width).unwrap(), NonZeroU32::new(size.height).unwrap());
        let surface = unsafe { display.create_window_surface(&gl_config, &attributes)? };
        let context = context.make_current(&surface)?;
        let gl = unsafe { glow::Context::from_loader_function(|name| display.get_proc_address(&CString::new(name).unwrap())) };
        Ok((Rc::new(Self { context: Rc::new(context), surface: Rc::new(surface), window: Rc::new(window) }), Rc::new(gl)))
    }

    pub(crate) fn window(&self) -> &Window { &self.window }
}

impl ClientSurface for DesktopSurface {
    fn inner_size(&self) -> SurfaceSize {
        let size = self.window.inner_size();
        SurfaceSize { width: size.width, height: size.height }
    }

    fn scale_factor(&self) -> f64 { self.window.scale_factor() }

    fn present(&self) -> Result<(), Box<dyn Error>> {
        self.surface.swap_buffers(&self.context)?;
        Ok(())
    }

    fn set_vsync(&self, enabled: bool) -> Result<(), Box<dyn Error>> {
        self.surface.set_swap_interval(&self.context, if enabled {
            SwapInterval::Wait(NonZeroU32::new(1).unwrap())
        } else {
            SwapInterval::DontWait
        })?;
        Ok(())
    }

    fn resize(&self, width: u32, height: u32) {
        if width != 0 && height != 0 {
            self.surface.resize(&self.context, NonZeroU32::new(width).unwrap(), NonZeroU32::new(height).unwrap());
        }
    }

    fn is_fullscreen(&self) -> bool { self.window.fullscreen().is_some() }

    fn set_fullscreen(&self, enabled: bool) {
        self.window.set_fullscreen(if enabled { Some(Fullscreen::Borderless(None)) } else { None });
    }

    fn set_cursor_icon(&self, cursor: SurfaceCursor) {
        self.window.set_cursor(match cursor {
            SurfaceCursor::Default => CursorIcon::Default,
            SurfaceCursor::Pointer => CursorIcon::Pointer,
        });
    }

    fn set_ime_allowed(&self, allowed: bool) { self.window.set_ime_allowed(allowed); }

    fn request_redraw(&self) { self.window.request_redraw(); }

    fn screen_target(&self) -> Option<glow::Framebuffer> { None }

    #[cfg(target_os = "windows")]
    fn clipboard_window_handle(&self) -> Result<isize, Box<dyn Error>> {
        let raw_window_handle::RawWindowHandle::Win32(handle) = self.window.window_handle()?.as_raw() else {
            unreachable!("Windows native window uses a Win32 handle")
        };
        Ok(handle.hwnd.get())
    }
}
