// Source: ios/src/mindustry/ios/IOSLauncher.java (IOSApplication drawable)
//! Main-thread view of the AppDelegate-owned EAGL drawable.
//!
//! The native owner allocates the color/depth renderbuffers and presents the
//! color renderbuffer explicitly. CADisplayLink only schedules frames; it does
//! not also present them. UIKit owns the physical size and the window remains
//! fullscreen for its entire lifetime, as declared by UIRequiresFullScreen.

use mindustry_client::client_surface::{ClientSurface, SurfaceCursor, SurfaceSize};
use std::{
    error::Error,
    ffi::{CStr, CString, c_char, c_void},
    io,
    marker::PhantomData,
    num::NonZeroU32,
    ptr::NonNull,
    rc::Rc,
};

unsafe extern "C" {
    fn mi_ios_surface_size(native: *mut c_void, width: *mut u32, height: *mut u32);
    fn mi_ios_surface_scale(native: *mut c_void) -> f64;
    fn mi_ios_surface_present(native: *mut c_void) -> i32;
    fn mi_ios_surface_set_vsync(native: *mut c_void, enabled: bool) -> i32;
    fn mi_ios_surface_resize(native: *mut c_void, width: u32, height: u32);
    fn mi_ios_surface_framebuffer(native: *mut c_void) -> u32;
    fn mi_ios_surface_set_cursor(native: *mut c_void, cursor: u32);
    fn mi_ios_surface_set_ime_allowed(native: *mut c_void, allowed: bool);
    fn mi_ios_surface_request_redraw(native: *mut c_void);
    fn mi_ios_gl_get_proc_address(name: *const c_char) -> *const c_void;
    fn mi_ios_native_last_error(native: *mut c_void) -> *const c_char;
}

/// This handle borrows the native owner; it never releases a UIKit object.
/// Rc's marker keeps the handle on the AppDelegate's main thread.
pub struct IosSurface {
    native: NonNull<c_void>,
    main_thread: PhantomData<Rc<()>>,
}

impl IosSurface {
    /// # Safety
    /// `native` must be the live MINativeRuntime passed to
    /// `mindustry_ios_create`, with its ES3 context current and its drawable
    /// allocated. It must outlive this surface, the client runtime and every GL
    /// resource created through `create_gl_context`. All calls and drops must
    /// occur on the UIKit main thread, before native context destruction.
    pub unsafe fn new(native: NonNull<c_void>) -> Self {
        Self {
            native,
            main_thread: PhantomData,
        }
    }

    /// Load the actual current EAGL ES3 context, without creating another one.
    ///
    /// # Safety
    /// The AppDelegate must keep this surface's EAGL context current for this
    /// call and every subsequent use of the returned GL function table.
    pub unsafe fn create_gl_context(&self) -> Rc<glow::Context> {
        Rc::new(unsafe {
            glow::Context::from_loader_function(|name| {
                let name = CString::new(name).expect("OpenGL function names contain no NUL");
                mi_ios_gl_get_proc_address(name.as_ptr())
            })
        })
    }

    fn result(&self, status: i32) -> Result<(), Box<dyn Error>> {
        if status == 0 {
            Ok(())
        } else {
            let message = unsafe {
                CStr::from_ptr(mi_ios_native_last_error(self.native.as_ptr()))
            }
            .to_string_lossy()
            .into_owned();
            Err(io::Error::other(message).into())
        }
    }
}

impl ClientSurface for IosSurface {
    fn inner_size(&self) -> SurfaceSize {
        let mut width = 0;
        let mut height = 0;
        unsafe { mi_ios_surface_size(self.native.as_ptr(), &mut width, &mut height) };
        SurfaceSize { width, height }
    }

    fn scale_factor(&self) -> f64 {
        unsafe { mi_ios_surface_scale(self.native.as_ptr()) }
    }

    fn present(&self) -> Result<(), Box<dyn Error>> {
        self.result(unsafe { mi_ios_surface_present(self.native.as_ptr()) })
    }

    fn set_vsync(&self, enabled: bool) -> Result<(), Box<dyn Error>> {
        // iOS always composites on a display boundary. The native operation
        // configures CADisplayLink for true and reports unsupported for false.
        self.result(unsafe { mi_ios_surface_set_vsync(self.native.as_ptr(), enabled) })
    }

    fn resize(&self, width: u32, height: u32) {
        // Reallocating storage belongs to UIView layout, not a Rust resize
        // notification. Native layout updates precede the client callback.
        unsafe { mi_ios_surface_resize(self.native.as_ptr(), width, height) };
    }

    fn is_fullscreen(&self) -> bool {
        true
    }

    fn set_fullscreen(&self, enabled: bool) {
        // Mobile settings must not dispatch the desktop fullscreen option.
        assert!(enabled, "The iOS application bundle requires fullscreen");
    }

    fn set_cursor_icon(&self, cursor: SurfaceCursor) {
        let style = match cursor {
            SurfaceCursor::Default => 0,
            SurfaceCursor::Pointer => 1,
        };
        unsafe { mi_ios_surface_set_cursor(self.native.as_ptr(), style) };
    }

    fn set_ime_allowed(&self, allowed: bool) {
        unsafe { mi_ios_surface_set_ime_allowed(self.native.as_ptr(), allowed) };
    }

    fn request_redraw(&self) {
        unsafe { mi_ios_surface_request_redraw(self.native.as_ptr()) };
    }

    fn screen_target(&self) -> Option<glow::Framebuffer> {
        let framebuffer = unsafe { mi_ios_surface_framebuffer(self.native.as_ptr()) };
        Some(glow::NativeFramebuffer(
            NonZeroU32::new(framebuffer).expect("The live EAGL drawable owns a framebuffer"),
        ))
    }
}
