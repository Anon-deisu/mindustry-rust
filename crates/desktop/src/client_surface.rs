// Source: core/src/mindustry/ClientLauncher.java (native drawable boundary)
use std::error::Error;

/// Physical drawable size. UI scale is applied by the existing client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceCursor {
    Default,
    Pointer,
}

/// Operations performed on the actual current native drawable.
/// Implementations remain on the same thread as the client and its GL context.
pub trait ClientSurface {
    fn inner_size(&self) -> SurfaceSize;
    fn scale_factor(&self) -> f64;
    fn present(&self) -> Result<(), Box<dyn Error>>;
    fn set_vsync(&self, enabled: bool) -> Result<(), Box<dyn Error>>;
    fn resize(&self, width: u32, height: u32);
    fn is_fullscreen(&self) -> bool;
    fn set_fullscreen(&self, enabled: bool);
    fn set_cursor_icon(&self, cursor: SurfaceCursor);
    fn set_ime_allowed(&self, allowed: bool);
    fn request_redraw(&self);
    fn screen_target(&self) -> Option<glow::Framebuffer>;
    #[cfg(target_os = "windows")]
    fn clipboard_window_handle(&self) -> Result<isize, Box<dyn Error>>;
}
