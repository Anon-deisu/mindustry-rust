// Source: ios/src/mindustry/ios/IOSLauncher.java
//! One UIKit-thread owner. Native callbacks enqueue input without borrowing the
//! runtime, including callbacks triggered synchronously by IME/surface operations.
use crate::{
    ios_launcher::{DeviceIdiom, DocumentUrl, FileChooserParams, InterfaceOrientation,
        IosHost, IosLauncher, PopoverAnchor, Touch, TouchPhase},
    ios_surface::IosSurface,
    native_services::{Documents, Event, Services},
};
use mindustry_client::{
    client_input::{ClientInput, ElementState, KeyCode, PhysicalPosition,
        Touch as ClientTouch, TouchPhase as ClientTouchPhase},
    client_runtime::{ClientOutcome, ClientRuntime, ClientStartup},
    desktop_launcher::DesktopConfig,
};
use std::{cell::{Cell, RefCell}, collections::VecDeque, ffi::{c_char, c_void, CStr, CString},
    io, path::{Path, PathBuf}, ptr::NonNull, rc::Rc, time::Instant};

unsafe extern "C" {
    fn mi_ios_root_controller(native: *mut c_void) -> *mut c_void;
    fn mi_ios_bundle_assets_directory(native: *mut c_void) -> *const c_char;
    fn mi_ios_native_last_error(native: *mut c_void) -> *const c_char;
    fn mi_ios_install_crash_logging(native: *mut c_void) -> i32;
}

unsafe fn text(value: *const c_char) -> String {
    unsafe { CStr::from_ptr(value) }.to_str().unwrap().to_owned()
}
fn client_error(error: Box<dyn std::error::Error>) -> io::Error {
    io::Error::other(error.to_string())
}
struct NativeHost {
    native: NonNull<c_void>,
    runtime: Option<ClientRuntime>,
    services: Services,
    addition: f32,
    multiple: bool,
    exiting: bool,
}
impl NativeHost {
    fn runtime(&mut self) -> &mut ClientRuntime { self.runtime.as_mut().unwrap() }
    fn outcome(&mut self, result: ClientOutcome) -> io::Result<()> {
        if result == ClientOutcome::Exit {
            self.runtime().result().map_err(client_error)?;
            self.exiting = true;
        }
        Ok(())
    }
    fn input(&mut self, input: ClientInput) -> io::Result<()> {
        let result = self.runtime().input(input);
        self.outcome(result)
    }
    fn native_result(&self, status: i32) -> io::Result<()> {
        if status == 0 { Ok(()) }
        else { Err(io::Error::other(unsafe { text(mi_ios_native_last_error(self.native.as_ptr())) })) }
    }
}
impl IosHost for NativeHost {
    fn device_idiom(&self) -> DeviceIdiom {
        if self.services.documents.is_pad() { DeviceIdiom::Pad } else { DeviceIdiom::Phone }
    }
    fn documents_directory(&self) -> PathBuf { self.services.documents.directory.clone() }
    fn temporary_directory(&self) -> PathBuf { self.services.documents.temporary.clone() }
    fn set_scale_addition(&mut self, addition: f32) { self.addition = addition; }
    fn initialize_client(&mut self, use_gl30: bool) -> io::Result<()> {
        assert!(use_gl30);
        let path = unsafe { mi_ios_bundle_assets_directory(self.native.as_ptr()) };
        if path.is_null() { return self.native_result(-1); }
        let config = DesktopConfig {
            data_directory: Some(self.documents_directory()),
            assets: PathBuf::from(unsafe { text(path) }),
            gl: (3, 0), core_profile: false, ..DesktopConfig::default()
        };
        let mut runtime = ClientRuntime::with_startup(config, Box::new(self.services.clone()),
            ClientStartup { mobile: true, ios: true, scale_addition: self.addition });
        let surface = Rc::new(unsafe { IosSurface::new(self.native) });
        let gl = unsafe { surface.create_gl_context() };
        runtime.attach_surface(surface, gl).map_err(client_error)?;
        self.runtime = Some(runtime);
        Ok(())
    }
    fn client_pause(&mut self) -> io::Result<()> {
        let result = self.runtime().pause(true);
        self.outcome(result)
    }
    fn client_resume(&mut self) -> io::Result<()> {
        let result = self.runtime().resume();
        self.outcome(result)
    }
    fn client_dispose(&mut self) -> io::Result<()> {
        self.runtime().dispose();
        self.runtime().result().map_err(client_error)
    }
    fn client_resize(&mut self, width: i32, height: i32) -> io::Result<()> {
        // During loading the loader reads the same native surface dimensions.
        if self.runtime().is_loaded() {
            self.input(ClientInput::Resize { width: width as u32, height: height as u32 })?;
        }
        Ok(())
    }
    fn client_render(&mut self, _delta_seconds: f32) -> io::Result<()> {
        // Canonical ClientRuntime owns wall-clock delta and the frame limiter.
        if !self.runtime().is_loaded() {
            let result = self.runtime().poll_loading();
            return self.outcome(result);
        }
        if Instant::now() >= self.runtime().frame_deadline() {
            let result = self.runtime().frame();
            self.outcome(result)?;
        }
        Ok(())
    }
    fn client_touch(&mut self, touch: Touch) -> io::Result<()> {
        self.input(ClientInput::Touch(ClientTouch {
            id: touch.identity, location: PhysicalPosition::new(touch.x as f64, touch.y as f64),
            phase: match touch.phase {
                TouchPhase::Began => ClientTouchPhase::Started,
                TouchPhase::Moved => ClientTouchPhase::Moved,
                TouchPhase::Ended => ClientTouchPhase::Ended,
                TouchPhase::Cancelled => ClientTouchPhase::Cancelled,
            },
        }))
    }
    fn client_text(&mut self, text: &str) -> io::Result<()> {
        self.input(ClientInput::ImeCommit(text.to_owned()))
    }
    fn localized(&self, key: &str) -> String { self.runtime.as_ref().unwrap().localized(key) }
    fn ask_export_name(&mut self, title: &str) -> io::Result<()> {
        self.services.documents.export(title, &self.localized("cancel"), &self.localized("ok"))
    }
    fn present_document_browser(&mut self, creation: bool, cancel: &str) -> io::Result<()> {
        self.services.documents.browser(creation, self.multiple, cancel)
    }
    fn dismiss_document_browser(&mut self) -> io::Result<()> { self.services.documents.dismiss() }
    fn begin_security_scoped_access(&mut self, url: &DocumentUrl) -> io::Result<()> {
        self.services.documents.begin(url)
    }
    fn coordinate_read_for_uploading(&mut self, url: &DocumentUrl) -> io::Result<PathBuf> {
        self.services.documents.copy(url)
    }
    fn end_security_scoped_access(&mut self, url: &DocumentUrl) -> io::Result<()> {
        self.services.documents.end(url)
    }
    fn show_document_error(&mut self, error: io::Error) {
        self.runtime().show_native_error(error.to_string());
    }
    fn choose_result(&mut self, _params: &FileChooserParams, files: &[PathBuf]) -> io::Result<()> {
        // FileChooserParams.handleChooseResult skips the consumer if every
        // coordinated read failed. Finish the pending request without a file.
        if files.is_empty() {
            self.services.cancel()?;
            return Ok(());
        }
        self.services.selected(files)
    }
    fn import_file(&mut self, file: &Path) -> io::Result<()> { self.runtime().import_file(file) }
    fn root_view_bounds(&self) -> (f64, f64, f64, f64) {
        let b = self.services.documents.bounds(); (b.x, b.y, b.width, b.height)
    }
    fn present_activity_sheet(&mut self, file: &Path, anchor: Option<PopoverAnchor>) -> io::Result<()> {
        self.services.documents.share(file, anchor)
    }
    fn attempt_rotation_to_device_orientation(&mut self) -> io::Result<()> { self.services.documents.rotate() }
    fn status_bar_orientation(&self) -> InterfaceOrientation {
        match self.services.documents.orientation() {
            0 => InterfaceOrientation::Unknown,
            1 => InterfaceOrientation::Portrait,
            2 => InterfaceOrientation::PortraitUpsideDown,
            3 => InterfaceOrientation::LandscapeLeft,
            4 => InterfaceOrientation::LandscapeRight,
            _ => unreachable!("UIKit interface orientation"),
        }
    }
    fn show_landscape_overlay(&mut self, visible: bool, message: &str) -> io::Result<()> {
        self.services.documents.overlay(visible, message)
    }
    fn install_crash_logging(&mut self) -> io::Result<()> {
        self.native_result(unsafe { mi_ios_install_crash_logging(self.native.as_ptr()) })
    }
}

enum Input { Touch(Touch), Text(String), Client(ClientInput), Url(DocumentUrl), Resize(i32, i32) }
struct Owner {
    launcher: RefCell<IosLauncher<NativeHost>>,
    incoming: RefCell<VecDeque<Input>>,
    forced: Cell<bool>,
    error: RefCell<Option<CString>>,
}
impl Owner {
    fn frame(&self, delta: f32) -> io::Result<bool> {
        let mut launcher = self.launcher.borrow_mut();
        let loaded = launcher.host.runtime().is_loaded();
        if launcher.host.runtime().is_finished() && !launcher.client_loaded { launcher.on_client_load(); }
        if loaded {
            let forced = launcher.host.runtime().force_landscape();
            // Publish before UIKit queries orientation synchronously in rotate().
            if forced != self.forced.replace(forced) {
                if forced { launcher.begin_force_landscape()?; } else { launcher.end_force_landscape()?; }
            }
        }
        // Snapshot the queue; callbacks triggered below append for the NEXT frame.
        let incoming = std::mem::take(&mut *self.incoming.borrow_mut());
        for input in incoming {
            match input {
                Input::Url(url) => { launcher.open_url(&url)?; }
                Input::Resize(w, h) => launcher.drawable_size_changed(w, h)?,
                Input::Touch(touch) if loaded => launcher.touch(touch)?,
                Input::Text(text) if loaded => launcher.insert_text(&text)?,
                Input::Client(event) if loaded => launcher.host.input(event)?,
                // Original input has no scene receiver before first load.
                Input::Touch(_) | Input::Text(_) | Input::Client(_) => {}
            }
        }
        if loaded {
            while let Some(params) = launcher.host.services.request() {
                launcher.host.multiple = params.allow_multiple;
                if let Err(error) = launcher.show_file_chooser(params) {
                    launcher.host.services.fail(&error.to_string());
                }
            }
            while let Some(event) = launcher.host.services.documents.event() {
                let result = match event {
                    Event::Picked(urls) => launcher.did_pick_documents_at_urls(&urls),
                    Event::ExportName(name) => launcher.export_name_accepted(&name),
                    Event::Cancelled => {
                        launcher.host.services.cancel()?;
                        launcher.cancel_document_browser()
                    }
                    Event::Error(message) => {
                        if launcher.host.services.fail(&message) { launcher.chooser_failed()?; }
                        launcher.host.runtime().show_native_error(message);
                        Ok(())
                    }
                };
                if let Err(error) = result {
                    if launcher.host.services.fail(&error.to_string()) { launcher.chooser_failed()?; }
                    launcher.host.runtime().show_native_error(error.to_string());
                }
            }
        }
        launcher.frame(delta)?;
        Ok(launcher.host.exiting)
    }
}
thread_local! { static CREATE_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) }; }
fn error_string(error: impl std::fmt::Display) -> CString { CString::new(error.to_string()).unwrap() }
unsafe fn owner<'a>(pointer: *mut c_void) -> &'a Owner { unsafe { &*pointer.cast::<Owner>() } }
fn status(owner: &Owner, operation: impl FnOnce() -> io::Result<()>) -> i32 {
    match operation() {
        Ok(()) => 0,
        Err(error) => { *owner.error.borrow_mut() = Some(error_string(error)); -1 }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_create(native: *mut c_void) -> *mut c_void {
    let create = || -> io::Result<Owner> {
        let native = NonNull::new(native).unwrap();
        let documents = unsafe { Documents::new(mi_ios_root_controller(native.as_ptr())) }?;
        let host = NativeHost { native, runtime: None, services: Services::new(documents),
            addition: 0., multiple: false, exiting: false };
        let mut launcher = IosLauncher::new(host);
        launcher.create_application()?;
        Ok(Owner { launcher: RefCell::new(launcher), incoming: RefCell::default(),
            forced: Cell::new(false), error: RefCell::new(None) })
    };
    match create() {
        Ok(owner) => Box::into_raw(Box::new(owner)).cast(),
        Err(error) => {
            CREATE_ERROR.with(|slot| *slot.borrow_mut() = Some(error_string(error)));
            std::ptr::null_mut()
        }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_did_finish_launching(pointer: *mut c_void) -> i32 {
    unsafe { owner(pointer) }.launcher.borrow_mut().did_finish_launching(); 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_pause(pointer: *mut c_void) -> i32 {
    let owner = unsafe { owner(pointer) };
    status(owner, || owner.launcher.borrow_mut().application_did_enter_background())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_resume(pointer: *mut c_void) -> i32 {
    let owner = unsafe { owner(pointer) };
    status(owner, || owner.launcher.borrow_mut().application_will_enter_foreground())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_resize(pointer: *mut c_void, width: i32, height: i32) -> i32 {
    unsafe { owner(pointer) }.incoming.borrow_mut().push_back(Input::Resize(width, height)); 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_frame(pointer: *mut c_void, delta: f32) -> i32 {
    let owner = unsafe { owner(pointer) };
    match owner.frame(delta) {
        Ok(exiting) => i32::from(exiting),
        Err(error) => { *owner.error.borrow_mut() = Some(error_string(error)); -1 }
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_destroy(pointer: *mut c_void) {
    let owner = unsafe { Box::from_raw(pointer.cast::<Owner>()) };
    let result = owner.launcher.borrow_mut().application_will_terminate();
    if let Err(error) = result {
        eprintln!("iOS client disposal: {error}");
    }
    // Drop renderer/Application before native EAGL context is destroyed.
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_open_url(pointer: *mut c_void, url: *const c_char,
    path: *const c_char, component: *const c_char) -> i32 {
    unsafe { owner(pointer) }.incoming.borrow_mut().push_back(Input::Url(DocumentUrl {
        url: unsafe { text(url) }, path: PathBuf::from(unsafe { text(path) }),
        last_path_component: unsafe { text(component) },
    }));
    0 // IOSLauncher.openURL returns false even when it schedules an import.
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_orientation_mask(pointer: *mut c_void) -> u32 {
    u32::from(unsafe { owner(pointer) }.forced.get())
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_last_error(pointer: *mut c_void) -> *const c_char {
    if pointer.is_null() {
        CREATE_ERROR.with(|slot| slot.borrow().as_ref().unwrap().as_ptr())
    } else {
        unsafe { owner(pointer) }.error.borrow().as_ref().unwrap().as_ptr()
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_touch(pointer: *mut c_void, identity: u64,
    x: f32, y: f32, phase: u32) -> i32 {
    let phase = match phase { 0 => TouchPhase::Began, 1 => TouchPhase::Moved,
        2 => TouchPhase::Ended, 3 => TouchPhase::Cancelled, _ => unreachable!("UIKit touch phase") };
    unsafe { owner(pointer) }.incoming.borrow_mut().push_back(Input::Touch(Touch { identity, x, y, phase })); 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_text(pointer: *mut c_void, value: *const c_char) -> i32 {
    unsafe { owner(pointer) }.incoming.borrow_mut().push_back(Input::Text(unsafe { text(value) })); 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_preedit(pointer: *mut c_void, value: *const c_char,
    start: i32, end: i32) -> i32 {
    let cursor = (start >= 0 && end >= 0).then_some((start as usize, end as usize));
    unsafe { owner(pointer) }.incoming.borrow_mut().push_back(Input::Client(
        ClientInput::ImePreedit { text: unsafe { text(value) }, cursor })); 0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_delete_backward(pointer: *mut c_void) -> i32 {
    let owner = unsafe { owner(pointer) };
    for state in [ElementState::Pressed, ElementState::Released] {
        owner.incoming.borrow_mut().push_back(Input::Client(ClientInput::Key {
            code: KeyCode::Backspace, state, repeat: false, text: None,
        }));
    }
    0
}
