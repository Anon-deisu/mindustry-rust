// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSSceneDelegate.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSFiles.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
use crate::{
    DeviceIdiom, Drawable, IosClient, IosHost, IosLauncher, OrientationMask, Touch,
    ios_input::nanoseconds,
};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
    io,
    path::{Path, PathBuf},
};

// The view, scene callbacks, and UIApplicationMain all run on the main thread.
// Keep the C ABI limited to scalars, the two repr(C) samples and UTF-8 strings.
#[repr(i32)]
enum Tick {
    Connect,
    Draw,
    ResignActive,
    BecomeActive,
    Terminate,
}

#[repr(i32)]
enum Message {
    KeyDown,
    KeyUp,
    Text,
    Import,
    Selected,
    Cancel,
    Export,
}

#[repr(C)]
struct Delegate {
    context: *const c_void,
    tick: unsafe extern "C" fn(*const c_void, Tick, f64, Drawable),
    touch: unsafe extern "C" fn(*const c_void, Touch),
    message: unsafe extern "C" fn(*const c_void, Message, i32, *const c_char),
}

unsafe extern "C" {
    fn mi_application_main(callbacks: Delegate) -> i32;
    fn mi_log_crash(message: *const c_char);
    fn mi_is_pad() -> bool;
    fn mi_directory(index: i32) -> *const c_char;
    fn mi_export_name(
        title: *const c_char,
        cancel_title: *const c_char,
        accept_title: *const c_char,
    );
    fn mi_open_browser(multiple: bool, cancel_title: *const c_char);
    fn mi_share(path: *const c_char);
    fn mi_force_landscape(force: bool);
    fn mi_is_portrait() -> bool;
    fn mi_landscape_overlay(visible: bool);
    fn mi_show_keyboard(visible: bool);
    fn mi_error(title: *const c_char, message: *const c_char);
}

pub struct UIKitHost<C> {
    client: C,
}

fn directory(index: i32) -> PathBuf {
    // The native owner retains the three NSString paths for the app lifetime.
    let path = unsafe { CStr::from_ptr(mi_directory(index)) };
    PathBuf::from(path.to_str().unwrap())
}

impl<C: IosClient> IosHost for UIKitHost<C> {
    type Client = C;

    fn client(&mut self) -> &mut C {
        &mut self.client
    }

    fn device_idiom(&self) -> DeviceIdiom {
        if unsafe { mi_is_pad() } {
            DeviceIdiom::Pad
        } else {
            DeviceIdiom::Phone
        }
    }

    fn assets_directory(&self) -> PathBuf {
        directory(0)
    }

    fn documents_directory(&self) -> PathBuf {
        directory(1)
    }

    fn local_storage_directory(&self) -> PathBuf {
        directory(2)
    }

    fn ask_export_name(&mut self, localized_title: &str, cancel_title: &str, accept_title: &str) {
        let title = CString::new(localized_title).unwrap();
        let cancel = CString::new(cancel_title).unwrap();
        let accept = CString::new(accept_title).unwrap();
        unsafe { mi_export_name(title.as_ptr(), cancel.as_ptr(), accept.as_ptr()) }
    }

    fn present_document_browser(&mut self, multiple: bool, cancel_title: &str) {
        let title = CString::new(cancel_title).unwrap();
        unsafe { mi_open_browser(multiple, title.as_ptr()) }
    }

    fn present_activity_sheet(&mut self, file: &Path) {
        let path = CString::new(file.as_os_str().as_encoded_bytes()).unwrap();
        unsafe { mi_share(path.as_ptr()) }
    }

    fn set_orientation_mask(&mut self, mask: OrientationMask) {
        unsafe { mi_force_landscape(mask == OrientationMask::Landscape) }
    }

    fn is_portrait(&self) -> bool {
        unsafe { mi_is_portrait() }
    }

    fn show_landscape_overlay(&mut self, visible: bool) {
        unsafe { mi_landscape_overlay(visible) }
    }

    fn show_keyboard(&mut self, visible: bool) {
        unsafe { mi_show_keyboard(visible) }
    }

    fn show_error(&mut self, message: &str) {
        let title = CString::new("Mindustry").unwrap();
        let message = CString::new(message).unwrap();
        unsafe { mi_error(title.as_ptr(), message.as_ptr()) }
    }
}

enum Event {
    Touch(Touch),
    Key(i32, bool),
    Text(String),
    Import(PathBuf),
    Selected(PathBuf, bool),
    Cancel,
    Export(String),
}

struct Application<C: IosClient> {
    launcher: RefCell<IosLauncher<UIKitHost<C>>>,
    // UIKit may send touchesCancelled synchronously while presenting a sheet.
    // Buffer independently from the client that currently owns the framebuffer.
    events: RefCell<Vec<Event>>,
}

impl<C: IosClient> Application<C> {
    fn tick(&self, kind: Tick, now_ns: u64, drawable: Drawable) -> io::Result<()> {
        let mut launcher = self.launcher.borrow_mut();
        match kind {
            Tick::Connect => {
                launcher.create_application(drawable)?;
                launcher.drawable_size_changed(drawable)
            }
            Tick::Draw => {
                launcher.drawable_size_changed(drawable)?;
                let mut files = Vec::new();
                let events = self.events.take();
                for event in events {
                    match event {
                        Event::Touch(touch) => launcher.touch(touch)?,
                        Event::Key(usage, down) => launcher.key(usage, down)?,
                        Event::Text(text) => launcher.insert_text(&text)?,
                        Event::Import(path) => launcher.open_url(path),
                        Event::Selected(path, last) => {
                            files.push(path);
                            if last {
                                launcher.did_pick_documents(std::mem::take(&mut files));
                            }
                        }
                        Event::Cancel => launcher.cancel_file_chooser(),
                        Event::Export(name) => launcher.export_name_accepted(&name)?,
                    }
                }
                launcher.frame(now_ns)
            }
            Tick::ResignActive => {
                self.events.borrow_mut().retain(|event| {
                    !matches!(event, Event::Touch(_) | Event::Key(..) | Event::Text(_))
                });
                launcher.scene_will_resign_active(now_ns)
            }
            Tick::BecomeActive => launcher.scene_did_become_active(),
            Tick::Terminate => launcher.application_will_terminate(now_ns),
        }
    }
}

unsafe extern "C" fn tick<C: IosClient>(
    context: *const c_void,
    kind: Tick,
    uptime: f64,
    drawable: Drawable,
) {
    let application = unsafe { &*context.cast::<Application<C>>() };
    if let Err(error) = application.tick(kind, nanoseconds(uptime), drawable) {
        application
            .launcher
            .borrow_mut()
            .host
            .show_error(&error.to_string());
    }
}

unsafe extern "C" fn touch<C: IosClient>(context: *const c_void, touch: Touch) {
    let application = unsafe { &*context.cast::<Application<C>>() };
    application.events.borrow_mut().push(Event::Touch(touch));
}

unsafe extern "C" fn message<C: IosClient>(
    context: *const c_void,
    kind: Message,
    code: i32,
    value: *const c_char,
) {
    let application = unsafe { &*context.cast::<Application<C>>() };
    let text = || unsafe { CStr::from_ptr(value) }.to_str().unwrap();
    let event = match kind {
        Message::KeyDown => Event::Key(code, true),
        Message::KeyUp => Event::Key(code, false),
        Message::Text => Event::Text(text().to_owned()),
        Message::Import => Event::Import(PathBuf::from(text())),
        Message::Selected => Event::Selected(PathBuf::from(text()), code != 0),
        Message::Cancel => Event::Cancel,
        Message::Export => Event::Export(text().to_owned()),
    };
    application.events.borrow_mut().push(event);
}

/// Enter UIApplicationMain from the application's main thread. UIKit calls
/// the supplied client only while the GLKView's ES3 context is current.
pub fn run<C: IosClient>(client: C) -> i32 {
    std::panic::set_hook(Box::new(|info| {
        let message = CString::new(info.to_string()).unwrap();
        unsafe { mi_log_crash(message.as_ptr()) };
    }));
    let application = Application {
        launcher: RefCell::new(IosLauncher::new(UIKitHost { client })),
        events: RefCell::new(Vec::new()),
    };
    let delegate = Delegate {
        context: std::ptr::from_ref(&application).cast(),
        tick: tick::<C>,
        touch: touch::<C>,
        message: message::<C>,
    };
    // The delegate is installed only for this synchronous UIApplicationMain call.
    unsafe { mi_application_main(delegate) }
}
