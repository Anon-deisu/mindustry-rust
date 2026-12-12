//! EGL owns the Android native window on the same thread as ClientRuntime.
use std::{cell::{Cell, RefCell}, error::Error, ffi::{c_char, c_void, CString}, io, ptr, rc::Rc};

use mindustry_client::client_surface::{ClientSurface, SurfaceCursor, SurfaceSize};

use crate::{android_activity::AndroidActivity, android_entry::NativeWindow};

type Handle = *mut c_void;
const EGL_NONE: i32 = 0x3038;
const EGL_WIDTH: i32 = 0x3057;
const EGL_HEIGHT: i32 = 0x3056;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(native: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut i32, minor: *mut i32) -> u32;
    fn eglTerminate(display: Handle) -> u32;
    fn eglChooseConfig(display: Handle, attributes: *const i32, configs: *mut Handle, size: i32, count: *mut i32) -> u32;
    fn eglBindAPI(api: u32) -> u32;
    fn eglCreateContext(display: Handle, config: Handle, shared: Handle, attributes: *const i32) -> Handle;
    fn eglDestroyContext(display: Handle, context: Handle) -> u32;
    fn eglCreateWindowSurface(display: Handle, config: Handle, window: Handle, attributes: *const i32) -> Handle;
    fn eglDestroySurface(display: Handle, surface: Handle) -> u32;
    fn eglCreatePbufferSurface(display: Handle, config: Handle, attributes: *const i32) -> Handle;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglSwapInterval(display: Handle, interval: i32) -> u32;
    fn eglQuerySurface(display: Handle, surface: Handle, attribute: i32, value: *mut i32) -> u32;
    fn eglGetError() -> i32;
    fn eglGetProcAddress(name: *const c_char) -> *const c_void;
}

fn egl_error(operation: &str) -> io::Error {
    io::Error::other(format!("{operation}: EGL error 0x{:04x}", unsafe { eglGetError() }))
}

struct Display(Handle);
impl Drop for Display {
    fn drop(&mut self) { unsafe { eglTerminate(self.0); } }
}

struct Context { display: Rc<Display>, raw: Handle }
impl Drop for Context {
    fn drop(&mut self) { unsafe { eglDestroyContext(self.display.0, self.raw); } }
}

struct WindowTarget { display: Rc<Display>, raw: Handle, _window: NativeWindow }
impl Drop for WindowTarget {
    fn drop(&mut self) { unsafe { eglDestroySurface(self.display.0, self.raw); } }
}
struct ParkingTarget { display: Rc<Display>, raw: Handle }
impl Drop for ParkingTarget {
    fn drop(&mut self) { unsafe { eglDestroySurface(self.display.0, self.raw); } }
}

/// Window targets come and go; context, GL objects and ClientSurface identity
/// remain alive. A 1x1 pbuffer keeps lifecycle calls on the same current context.
pub struct AndroidSurface {
    context: Context,
    config: Handle,
    parking: ParkingTarget,
    target: RefCell<Option<WindowTarget>>,
    activity: Rc<AndroidActivity>,
    size: Cell<SurfaceSize>,
    scale: Cell<f64>,
    fullscreen: Cell<bool>,
}
impl Drop for AndroidSurface {
    fn drop(&mut self) {
        unsafe { eglMakeCurrent(self.context.display.0, ptr::null_mut(), ptr::null_mut(), ptr::null_mut()); }
    }
}

impl AndroidSurface {
    pub fn new(window: NativeWindow, activity: Rc<AndroidActivity>, scale: f64) -> io::Result<Self> {
        unsafe {
            let raw_display = eglGetDisplay(ptr::null_mut());
            if raw_display.is_null() { return Err(egl_error("eglGetDisplay")); }
            if eglInitialize(raw_display, ptr::null_mut(), ptr::null_mut()) == 0 { return Err(egl_error("eglInitialize")); }
            let display = Rc::new(Display(raw_display));
            if eglBindAPI(0x30a0) == 0 { return Err(egl_error("eglBindAPI(OpenGL ES)")); }
            // EGL_WINDOW_BIT | EGL_PBUFFER_BIT, ES3, RGBA8 and depth24/stencil8.
            let attributes = [0x3033, 5, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3025, 24, 0x3026, 8, EGL_NONE];
            let mut config = ptr::null_mut();
            let mut count = 0;
            if eglChooseConfig(display.0, attributes.as_ptr(), &mut config, 1, &mut count) == 0 { return Err(egl_error("eglChooseConfig")); }
            if count != 1 { return Err(io::Error::other("No Android OpenGL ES 3 RGBA8 window configuration")); }
            let context_attributes = [0x3098, 3, EGL_NONE];
            let raw_context = eglCreateContext(display.0, config, ptr::null_mut(), context_attributes.as_ptr());
            if raw_context.is_null() { return Err(egl_error("eglCreateContext(ES3)")); }
            let context = Context { display, raw: raw_context };
            let raw_parking = eglCreatePbufferSurface(context.display.0, config,
                [EGL_WIDTH, 1, EGL_HEIGHT, 1, EGL_NONE].as_ptr());
            if raw_parking.is_null() { return Err(egl_error("eglCreatePbufferSurface")); }
            let parking = ParkingTarget { display: context.display.clone(), raw: raw_parking };
            let surface = Self {
                context, config, parking, target: RefCell::new(None), activity,
                size: Cell::new(SurfaceSize { width: 1, height: 1 }),
                scale: Cell::new(scale), fullscreen: Cell::new(true),
            };
            surface.bind_window(window, scale)?;
            Ok(surface)
        }
    }

    pub fn bind_window(&self, window: NativeWindow, density: f64) -> io::Result<()> {
        unsafe {
            let raw = eglCreateWindowSurface(self.context.display.0, self.config,
                window.as_ptr(), [EGL_NONE].as_ptr());
            if raw.is_null() { return Err(egl_error("eglCreateWindowSurface")); }
            let target = WindowTarget { display: self.context.display.clone(), raw, _window: window };
            if eglMakeCurrent(self.context.display.0, raw, raw, self.context.raw) == 0 {
                return Err(egl_error("eglMakeCurrent(window)"));
            }
            let mut width = 0;
            let mut height = 0;
            if eglQuerySurface(self.context.display.0, raw, EGL_WIDTH, &mut width) == 0 ||
                eglQuerySurface(self.context.display.0, raw, EGL_HEIGHT, &mut height) == 0 {
                return Err(egl_error("eglQuerySurface"));
            }
            self.size.set(SurfaceSize { width: width as u32, height: height as u32 });
            self.scale.set(density);
            *self.target.borrow_mut() = Some(target);
            Ok(())
        }
    }
    pub fn release_window(&self) -> io::Result<()> {
        if unsafe { eglMakeCurrent(self.context.display.0, self.parking.raw, self.parking.raw, self.context.raw) } == 0 {
            return Err(egl_error("eglMakeCurrent(parking)"));
        }
        self.target.borrow_mut().take();
        Ok(())
    }
    pub fn has_window(&self) -> bool { self.target.borrow().is_some() }

    pub fn gl(&self) -> Rc<glow::Context> {
        Rc::new(unsafe { glow::Context::from_loader_function(|name| {
            let name = CString::new(name).expect("OpenGL symbol contains no NUL");
            eglGetProcAddress(name.as_ptr())
        }) })
    }
}

impl ClientSurface for AndroidSurface {
    fn inner_size(&self) -> SurfaceSize { self.size.get() }
    fn scale_factor(&self) -> f64 { self.scale.get() }
    fn present(&self) -> Result<(), Box<dyn Error>> {
        if unsafe { eglSwapBuffers(self.context.display.0, self.target.borrow().as_ref().unwrap().raw) } == 0 { return Err(egl_error("eglSwapBuffers").into()); }
        Ok(())
    }
    fn set_vsync(&self, enabled: bool) -> Result<(), Box<dyn Error>> {
        if unsafe { eglSwapInterval(self.context.display.0, i32::from(enabled)) } == 0 { return Err(egl_error("eglSwapInterval").into()); }
        Ok(())
    }
    fn resize(&self, width: u32, height: u32) { self.size.set(SurfaceSize { width, height }); }
    fn is_fullscreen(&self) -> bool { self.fullscreen.get() }
    fn set_fullscreen(&self, enabled: bool) {
        self.activity.set_fullscreen(enabled).expect("Android immersive mode");
        self.fullscreen.set(enabled);
    }
    fn set_cursor_icon(&self, cursor: SurfaceCursor) {
        self.activity.set_pointer_icon(cursor == SurfaceCursor::Pointer).expect("Android pointer icon");
    }
    fn set_ime_allowed(&self, allowed: bool) { self.activity.set_keyboard_visible(allowed).expect("Android input method"); }
    fn request_redraw(&self) { self.activity.request_frame().expect("Android frame request"); }
    fn screen_target(&self) -> Option<glow::Framebuffer> { None }
}
