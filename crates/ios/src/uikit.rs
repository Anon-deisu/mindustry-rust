// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSSceneDelegate.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSFiles.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
use crate::{
    Touch,
    ios_input::nanoseconds,
    ios_launcher::IosLauncher,
    startup::{DeviceIdiom, Drawable},
};
use mindustry_client::Clipboard;
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
    io,
    path::{Path, PathBuf},
};

// The view, scene callbacks, and UIApplicationMain all run on the main thread.
// Keep the C ABI limited to scalars, the two repr(C) samples and UTF-8 strings.
#[repr(i32)]
#[expect(dead_code, reason = "MITick values are constructed by UIKit")]
#[derive(Clone, Copy)]
enum Tick {
    Connect,
    Draw,
    ResignActive,
    BecomeActive,
    Terminate,
}

#[repr(i32)]
#[expect(dead_code, reason = "MIMessage values are constructed by UIKit")]
enum Message {
    KeyDown,
    KeyUp,
    Text,
    Import,
    Selected,
    Cancel,
    TextInputResult,
    DocumentError,
}

#[repr(C)]
struct Delegate {
    context: *const c_void,
    tick: unsafe extern "C" fn(*const c_void, Tick, f64, Drawable) -> bool,
    touch: unsafe extern "C" fn(*const c_void, Touch),
    message: unsafe extern "C" fn(*const c_void, Message, i32, *const c_char),
}

unsafe extern "C" {
    fn mi_application_main(argc: i32, argv: *mut *mut c_char, callbacks: Delegate) -> i32;
    fn mi_log_crash(message: *const c_char);
    fn mi_is_pad() -> bool;
    fn mi_machine() -> *const c_char;
    fn mi_native_scale() -> f32;
    fn mi_username() -> *const c_char;
    fn mi_ios_version() -> i32;
    fn mi_system_locale() -> *const c_char;
    fn mi_directory(index: i32) -> *const c_char;
    fn mi_open_browser(multiple: bool, cancel_title: *const c_char);
    fn mi_share(path: *const c_char);
    fn mi_force_landscape(force: bool);
    fn mi_is_portrait() -> bool;
    fn mi_show_keyboard(visible: bool);
    fn mi_text_input(
        title: *const c_char,
        message: *const c_char,
        text: *const c_char,
        multiline: bool,
        numeric: bool,
    );
    fn mi_pasteboard() -> *const c_char;
    fn mi_copy(text: *const c_char);
    fn mi_open_url(url: *const c_char);
    fn mi_exit();
    fn mi_gl_proc(name: *const c_char) -> *const c_void;
    fn mi_error(title: *const c_char, message: *const c_char);
}

pub struct UIKitHost;

pub fn gl(name: &str) -> *const c_void {
    let name = CString::new(name).unwrap();
    unsafe { mi_gl_proc(name.as_ptr()) }
}

impl Clipboard for UIKitHost {
    fn read(&self) -> io::Result<Option<String>> {
        let text = unsafe { mi_pasteboard() };
        if text.is_null() {
            return Ok(None);
        }
        let text = unsafe { CStr::from_ptr(text) };
        Ok(Some(text.to_str().map_err(io::Error::other)?.to_owned()))
    }

    fn write(&self, text: &str) -> io::Result<()> {
        let text = CString::new(text).map_err(io::Error::other)?;
        unsafe { mi_copy(text.as_ptr()) }
        Ok(())
    }
}

fn directory(index: i32) -> PathBuf {
    // The native owner retains the NSString paths for the app lifetime.
    let path = unsafe { CStr::from_ptr(mi_directory(index)) };
    PathBuf::from(path.to_str().unwrap())
}

impl UIKitHost {
    pub fn open_url(&self, url: &str) {
        let url = CString::new(url).unwrap();
        unsafe { mi_open_url(url.as_ptr()) }
    }

    pub fn exit(&self) {
        unsafe { mi_exit() }
    }

    pub fn device_idiom(&self) -> DeviceIdiom {
        if unsafe { mi_is_pad() } {
            DeviceIdiom::Pad
        } else {
            DeviceIdiom::Phone
        }
    }

    pub fn machine(&self) -> String {
        unsafe { CStr::from_ptr(mi_machine()) }
            .to_str()
            .unwrap()
            .to_owned()
    }

    pub fn native_scale(&self) -> f32 {
        unsafe { mi_native_scale() }
    }

    pub fn username(&self) -> String {
        unsafe { CStr::from_ptr(mi_username()) }
            .to_str()
            .unwrap()
            .to_owned()
    }

    pub fn ios_version(&self) -> i32 {
        unsafe { mi_ios_version() }
    }

    pub fn system_locale(&self) -> String {
        unsafe { CStr::from_ptr(mi_system_locale()) }
            .to_str()
            .unwrap()
            .to_owned()
    }

    pub fn assets_directory(&self) -> PathBuf {
        directory(0)
    }

    pub fn documents_directory(&self) -> PathBuf {
        directory(1)
    }

    pub fn local_storage_directory(&self) -> PathBuf {
        directory(2)
    }

    pub fn cache_directory(&self) -> PathBuf {
        directory(3)
    }

    pub fn present_document_browser(&mut self, multiple: bool, cancel_title: &str) {
        let title = CString::new(cancel_title).unwrap();
        unsafe { mi_open_browser(multiple, title.as_ptr()) }
    }

    pub fn present_activity_sheet(&mut self, file: &Path) {
        let path = CString::new(file.as_os_str().as_encoded_bytes()).unwrap();
        unsafe { mi_share(path.as_ptr()) }
    }

    pub fn set_orientation_mask(&mut self, force: bool) {
        unsafe { mi_force_landscape(force) }
    }

    pub fn is_portrait(&self) -> bool {
        unsafe { mi_is_portrait() }
    }

    pub fn show_keyboard(&mut self, visible: bool) {
        unsafe { mi_show_keyboard(visible) }
    }

    pub fn text_input(&self, input: &mindustry::arc::input::TextInput) -> io::Result<()> {
        let title = CString::new(input.title.as_str()).map_err(io::Error::other)?;
        let message = CString::new(input.message.as_str()).map_err(io::Error::other)?;
        let text = CString::new(input.text.as_str()).map_err(io::Error::other)?;
        unsafe {
            mi_text_input(
                title.as_ptr(),
                message.as_ptr(),
                text.as_ptr(),
                input.multiline,
                input.numeric,
            );
        }
        Ok(())
    }

    pub fn show_error(&mut self, message: &str) {
        let title = CString::new("Mindustry").unwrap();
        let message = CString::new(message).unwrap();
        unsafe { mi_error(title.as_ptr(), message.as_ptr()) }
    }
}

enum KeyboardEvent {
    Key(i32, bool, Option<String>),
    Text(String),
}

enum Event {
    Import(PathBuf),
    Selected(PathBuf, bool),
    Cancel,
    TextInputResult(Option<String>),
    DocumentError(String),
}

struct Application {
    launcher: RefCell<Option<IosLauncher>>,
    // UIKit may send touchesCancelled synchronously while presenting a sheet.
    // Buffer independently from the client that currently owns the framebuffer.
    events: RefCell<Vec<Event>>,
    touches: RefCell<Vec<Touch>>,
    keyboard: RefCell<Vec<KeyboardEvent>>,
}

impl Application {
    fn tick(&self, kind: Tick, now_ns: u64, drawable: Drawable) -> io::Result<()> {
        if matches!(kind, Tick::Connect) {
            self.launcher.replace(Some(IosLauncher::new(drawable)?));
            return Ok(());
        }
        let mut slot = self.launcher.borrow_mut();
        let launcher = slot.as_mut().unwrap();
        match kind {
            Tick::Connect => unreachable!(),
            Tick::Draw => {
                launcher.drawable_size_changed(drawable)?;
                let mut files = Vec::new();
                let events = self.events.take();
                for event in events {
                    match event {
                        Event::Import(path) => launcher.open_url(path),
                        Event::Selected(path, last) => {
                            files.push(path);
                            if last {
                                launcher.did_pick_documents(std::mem::take(&mut files));
                            }
                        }
                        Event::Cancel => launcher.cancel_file_chooser()?,
                        Event::TextInputResult(result) => launcher.text_input_result(result)?,
                        Event::DocumentError(message) => launcher.document_error(message),
                    }
                }
                // IOSGraphics.update drains application tasks, then
                // IOSInput.processEvents drains touches before hardware keys.
                launcher.run_app_tasks(now_ns)?;
                for touch in self.touches.take() {
                    launcher.touch(touch)?;
                }
                for event in self.keyboard.take() {
                    match event {
                        KeyboardEvent::Key(usage, down, characters) => {
                            launcher.key(usage, down, characters.as_deref())?
                        }
                        KeyboardEvent::Text(text) => launcher.insert_text(&text)?,
                    }
                }
                launcher.frame(now_ns)
            }
            Tick::ResignActive => {
                self.touches.borrow_mut().clear();
                self.keyboard.borrow_mut().clear();
                launcher.scene_will_resign_active(now_ns)
            }
            Tick::BecomeActive => launcher.scene_did_become_active(),
            Tick::Terminate => launcher.application_will_terminate(now_ns),
        }
    }
}

unsafe extern "C" fn tick(
    context: *const c_void,
    kind: Tick,
    uptime: f64,
    drawable: Drawable,
) -> bool {
    let application = unsafe { &*context.cast::<Application>() };
    if let Err(error) = application.tick(kind, nanoseconds(uptime), drawable) {
        UIKitHost.show_error(&error.to_string());
        return application
            .launcher
            .borrow()
            .as_ref()
            .is_some_and(|launcher| launcher.client_loaded);
    }
    true
}

unsafe extern "C" fn touch(context: *const c_void, touch: Touch) {
    let application = unsafe { &*context.cast::<Application>() };
    application.touches.borrow_mut().push(touch);
}

unsafe extern "C" fn message(
    context: *const c_void,
    kind: Message,
    code: i32,
    value: *const c_char,
) {
    let application = unsafe { &*context.cast::<Application>() };
    let text = || unsafe { CStr::from_ptr(value) }.to_str().unwrap();
    let event = match kind {
        Message::KeyDown | Message::KeyUp => {
            application.keyboard.borrow_mut().push(KeyboardEvent::Key(
                code,
                matches!(kind, Message::KeyDown),
                (!value.is_null()).then(|| text().to_owned()),
            ));
            return;
        }
        Message::Text => {
            application
                .keyboard
                .borrow_mut()
                .push(KeyboardEvent::Text(text().to_owned()));
            return;
        }
        Message::Import => Event::Import(PathBuf::from(text())),
        Message::Selected => Event::Selected(PathBuf::from(text()), code != 0),
        Message::Cancel => Event::Cancel,
        Message::TextInputResult => {
            Event::TextInputResult((!value.is_null()).then(|| text().to_owned()))
        }
        Message::DocumentError => Event::DocumentError(text().to_owned()),
    };
    application.events.borrow_mut().push(event);
}

#[unsafe(no_mangle)]
unsafe extern "C" fn mindustry_ios_exception(message: *const c_char, trace: *const c_char) {
    mindustry_client::log_native_crash(
        unsafe { CStr::from_ptr(message) }
            .to_string_lossy()
            .into_owned(),
        unsafe { CStr::from_ptr(trace) }
            .to_string_lossy()
            .into_owned(),
    );
}

/// Called by xcode/main.m on UIKit's main thread with its original argv.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mindustry_ios_main(argc: i32, argv: *mut *mut c_char) -> i32 {
    std::panic::set_hook(Box::new(|info| {
        let message = CString::new(info.to_string()).unwrap();
        unsafe { mi_log_crash(message.as_ptr()) };
    }));
    let application = Application {
        launcher: RefCell::new(None),
        events: RefCell::new(Vec::new()),
        touches: RefCell::new(Vec::new()),
        keyboard: RefCell::new(Vec::new()),
    };
    let delegate = Delegate {
        context: std::ptr::from_ref(&application).cast(),
        tick,
        touch,
        message,
    };
    // The delegate is installed only for this synchronous UIApplicationMain call.
    unsafe { mi_application_main(argc, argv, delegate) }
}
