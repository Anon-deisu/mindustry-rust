//! UIKit services. Native callbacks enqueue data; they never reenter ClientRuntime.
use crate::ios_launcher::{DocumentUrl, FileChooserParams, PopoverAnchor};
use mindustry::ui::file_chooser::FileChooserRequest;
use mindustry_client::client_services::{ClientServices, FileSelection, PendingFileDialog};
use std::{cell::RefCell, collections::VecDeque, ffi::{c_char, c_void, CStr, CString}, io, path::{Path, PathBuf}, ptr::NonNull, rc::Rc, task::Poll};

#[repr(C)]
struct NativeUrl { url: *const c_char, path: *const c_char, last_path_component: *const c_char }
#[repr(C)]
struct Callbacks {
    documents_picked: unsafe extern "C" fn(*mut c_void, *const NativeUrl, usize),
    chooser_cancelled: unsafe extern "C" fn(*mut c_void),
    export_name: unsafe extern "C" fn(*mut c_void, *const c_char),
    service_error: unsafe extern "C" fn(*mut c_void, *const c_char),
}
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(crate) struct Rect { pub x: f64, pub y: f64, pub width: f64, pub height: f64 }
unsafe extern "C" {
    fn mi_ios_documents_create(root: *mut c_void, context: *mut c_void, callbacks: Callbacks) -> *mut c_void;
    fn mi_ios_documents_destroy(service: *mut c_void);
    fn mi_ios_documents_last_error(service: *mut c_void) -> *const c_char;
    fn mi_ios_documents_free_string(value: *mut c_char);
    fn mi_ios_documents_present_browser(service: *mut c_void, creation: bool, multiple: bool, cancel: *const c_char) -> i32;
    fn mi_ios_documents_dismiss_browser(service: *mut c_void) -> i32;
    fn mi_ios_documents_ask_export(service: *mut c_void, title: *const c_char, cancel: *const c_char, accept: *const c_char) -> i32;
    fn mi_ios_documents_begin_scope(service: *mut c_void, url: *const c_char) -> i32;
    fn mi_ios_documents_coordinate_copy(service: *mut c_void, url: *const c_char, path: *mut *mut c_char) -> i32;
    fn mi_ios_documents_end_scope(service: *mut c_void, url: *const c_char) -> i32;
    fn mi_ios_documents_share(service: *mut c_void, path: *const c_char, has_anchor: bool, anchor: Rect, arrows: bool) -> i32;
    fn mi_ios_documents_directory(service: *mut c_void, path: *mut *mut c_char) -> i32;
    fn mi_ios_documents_temporary_directory(service: *mut c_void, path: *mut *mut c_char) -> i32;
    fn mi_ios_documents_device_idiom(service: *mut c_void) -> i32;
    fn mi_ios_documents_root_bounds(service: *mut c_void) -> Rect;
    fn mi_ios_documents_orientation(service: *mut c_void) -> i32;
    fn mi_ios_documents_attempt_rotation(service: *mut c_void) -> i32;
    fn mi_ios_documents_landscape_overlay(service: *mut c_void, visible: bool, message: *const c_char) -> i32;
    fn mi_ios_documents_username(service: *mut c_void, text: *mut *mut c_char) -> i32;
    fn mi_ios_documents_clipboard_get(service: *mut c_void, text: *mut *mut c_char) -> i32;
    fn mi_ios_documents_clipboard_set(service: *mut c_void, text: *const c_char) -> i32;
    fn mi_ios_documents_open_url(service: *mut c_void, url: *const c_char) -> i32;
}
pub(crate) enum Event { Picked(Vec<DocumentUrl>), Cancelled, ExportName(String), Error(String) }
type Events = RefCell<VecDeque<Event>>;
unsafe fn string(value: *const c_char) -> String { unsafe { CStr::from_ptr(value) }.to_string_lossy().into_owned() }
unsafe fn events<'a>(context: *mut c_void) -> &'a Events { unsafe { &*context.cast::<Events>() } }
unsafe extern "C" fn picked(context: *mut c_void, urls: *const NativeUrl, count: usize) {
    let urls = unsafe { std::slice::from_raw_parts(urls, count) }.iter().map(|url| DocumentUrl {
        url: unsafe { string(url.url) }, path: PathBuf::from(unsafe { string(url.path) }),
        last_path_component: unsafe { string(url.last_path_component) },
    }).collect();
    unsafe { events(context) }.borrow_mut().push_back(Event::Picked(urls));
}
unsafe extern "C" fn cancelled(context: *mut c_void) { unsafe { events(context) }.borrow_mut().push_back(Event::Cancelled); }
unsafe extern "C" fn export_name(context: *mut c_void, name: *const c_char) { unsafe { events(context) }.borrow_mut().push_back(Event::ExportName(unsafe { string(name) })); }
unsafe extern "C" fn service_error(context: *mut c_void, message: *const c_char) { unsafe { events(context) }.borrow_mut().push_back(Event::Error(unsafe { string(message) })); }
pub(crate) fn cstring(value: &str) -> io::Result<CString> { CString::new(value).map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error)) }

pub(crate) struct Documents {
    native: NonNull<c_void>,
    // Box address passed to UIKit remains stable until native delegates detach.
    events: Box<Events>,
    pub directory: PathBuf,
    pub temporary: PathBuf,
}
impl Documents {
    pub unsafe fn new(root: *mut c_void) -> io::Result<Rc<Self>> {
        let mut events = Box::new(RefCell::new(VecDeque::new()));
        let native = NonNull::new(unsafe { mi_ios_documents_create(root, (&mut *events as *mut Events).cast(), Callbacks {
            documents_picked: picked, chooser_cancelled: cancelled, export_name, service_error,
        }) }).ok_or_else(|| io::Error::other("UIKit document service creation failed"))?;
        let mut docs = Self { native, events, directory: PathBuf::new(), temporary: PathBuf::new() };
        docs.directory = PathBuf::from(docs.owned_string(mi_ios_documents_directory)?.expect("Documents directory output"));
        docs.temporary = PathBuf::from(docs.owned_string(mi_ios_documents_temporary_directory)?.expect("Temporary directory output"));
        Ok(Rc::new(docs))
    }
    fn ptr(&self) -> *mut c_void { self.native.as_ptr() }
    fn check(&self, status: i32) -> io::Result<()> {
        if status == 0 { Ok(()) } else { Err(io::Error::other(unsafe { string(mi_ios_documents_last_error(self.ptr())) })) }
    }
    fn owned_string(&self, call: unsafe extern "C" fn(*mut c_void, *mut *mut c_char) -> i32) -> io::Result<Option<String>> {
        let mut output = std::ptr::null_mut();
        self.check(unsafe { call(self.ptr(), &mut output) })?;
        if output.is_null() { return Ok(None); }
        let value = unsafe { string(output) };
        unsafe { mi_ios_documents_free_string(output) };
        Ok(Some(value))
    }
    pub fn event(&self) -> Option<Event> { self.events.borrow_mut().pop_front() }
    pub fn is_pad(&self) -> bool { unsafe { mi_ios_documents_device_idiom(self.ptr()) == 1 } }
    pub fn bounds(&self) -> Rect { unsafe { mi_ios_documents_root_bounds(self.ptr()) } }
    pub fn orientation(&self) -> i32 { unsafe { mi_ios_documents_orientation(self.ptr()) } }
    pub fn rotate(&self) -> io::Result<()> { self.check(unsafe { mi_ios_documents_attempt_rotation(self.ptr()) }) }
    pub fn overlay(&self, visible: bool, message: &str) -> io::Result<()> {
        self.check(unsafe { mi_ios_documents_landscape_overlay(self.ptr(), visible, cstring(message)?.as_ptr()) })
    }
    pub fn browser(&self, creation: bool, multiple: bool, cancel: &str) -> io::Result<()> {
        self.check(unsafe { mi_ios_documents_present_browser(self.ptr(), creation, multiple, cstring(cancel)?.as_ptr()) })
    }
    pub fn dismiss(&self) -> io::Result<()> { self.check(unsafe { mi_ios_documents_dismiss_browser(self.ptr()) }) }
    pub fn export(&self, title: &str, cancel: &str, accept: &str) -> io::Result<()> {
        self.check(unsafe { mi_ios_documents_ask_export(self.ptr(), cstring(title)?.as_ptr(), cstring(cancel)?.as_ptr(), cstring(accept)?.as_ptr()) })
    }
    pub fn begin(&self, url: &DocumentUrl) -> io::Result<()> { self.check(unsafe { mi_ios_documents_begin_scope(self.ptr(), cstring(&url.url)?.as_ptr()) }) }
    pub fn copy(&self, url: &DocumentUrl) -> io::Result<PathBuf> {
        let mut output = std::ptr::null_mut();
        self.check(unsafe { mi_ios_documents_coordinate_copy(self.ptr(), cstring(&url.url)?.as_ptr(), &mut output) })?;
        let path = PathBuf::from(unsafe { string(output) });
        unsafe { mi_ios_documents_free_string(output) };
        Ok(path)
    }
    pub fn end(&self, url: &DocumentUrl) -> io::Result<()> { self.check(unsafe { mi_ios_documents_end_scope(self.ptr(), cstring(&url.url)?.as_ptr()) }) }
    pub fn share(&self, path: &Path, anchor: Option<PopoverAnchor>) -> io::Result<()> {
        let rect = anchor.map(|a| Rect { x: a.x, y: a.y, width: a.width, height: a.height }).unwrap_or_default();
        self.check(unsafe { mi_ios_documents_share(self.ptr(), cstring(&path.to_string_lossy())?.as_ptr(), anchor.is_some(), rect, anchor.is_some_and(|a| a.arrows)) })
    }
    fn share_export(&self, path: &Path) -> io::Result<()> {
        let anchor = self.is_pad().then(|| { let b = self.bounds(); PopoverAnchor { x: b.x + b.width / 2., y: b.y + b.height / 2., width: 0., height: 0., arrows: false } });
        self.share(path, anchor)
    }
}
impl Drop for Documents { fn drop(&mut self) { unsafe { mi_ios_documents_destroy(self.ptr()) }; } }

#[derive(Default)]
struct DialogResult { selection: Option<io::Result<Option<FileSelection>>> }
struct ActiveDialog { result: Rc<RefCell<DialogResult>>, export: bool }
#[derive(Default)]
struct DialogQueue { requests: VecDeque<FileChooserParams>, active: Option<ActiveDialog> }
#[derive(Clone)]
pub(crate) struct Services { pub documents: Rc<Documents>, queue: Rc<RefCell<DialogQueue>> }
impl Services {
    pub fn new(documents: Rc<Documents>) -> Self { Self { documents, queue: Rc::default() } }
    pub fn request(&self) -> Option<FileChooserParams> { self.queue.borrow_mut().requests.pop_front() }
    pub fn selected(&self, files: &[PathBuf]) -> io::Result<()> {
        let mut queue = self.queue.borrow_mut();
        let active = queue.active.take().ok_or_else(|| io::Error::other("No active native file request"))?;
        let first = &files[0];
        let directory = first.parent().expect("Native document has an absolute path").to_owned();
        active.result.borrow_mut().selection = Some(Ok(Some(FileSelection { files: files.to_vec(), last_directory: directory })));
        Ok(())
    }
    pub fn fail(&self, message: &str) -> bool {
        if let Some(active) = self.queue.borrow_mut().active.take() {
            active.result.borrow_mut().selection = Some(Err(io::Error::other(message.to_owned())));
            true
        } else { false }
    }
    pub fn cancel(&self) -> io::Result<bool> {
        let active = self.queue.borrow_mut().active.take().ok_or_else(|| io::Error::other("No active native file request"))?;
        active.result.borrow_mut().selection = Some(Ok(None));
        Ok(active.export)
    }
}
struct Pending { documents: Rc<Documents>, result: Rc<RefCell<DialogResult>>, export: bool, files: Vec<PathBuf> }
impl PendingFileDialog for Pending {
    fn poll(&mut self) -> Poll<io::Result<Option<FileSelection>>> {
        match self.result.borrow_mut().selection.take() {
            Some(result) => {
                if let Ok(Some(selection)) = &result { self.files = selection.files.clone(); }
                Poll::Ready(result)
            },
            None => Poll::Pending,
        }
    }
    fn complete(self: Box<Self>, succeeded: bool) -> io::Result<()> {
        // Called only after the canonical consumer has finished writing the export.
        if succeeded && self.export { self.documents.share_export(&self.files[0])?; }
        Ok(())
    }
}
impl ClientServices for Services {
    fn username(&mut self) -> io::Result<String> {
        self.documents.owned_string(mi_ios_documents_username)?
            .ok_or_else(|| io::Error::other("Foundation NSUserName returned no account name"))
    }
    fn clipboard_text(&mut self) -> io::Result<Option<String>> { self.documents.owned_string(mi_ios_documents_clipboard_get) }
    fn set_clipboard_text(&mut self, text: &str) -> io::Result<()> { self.documents.check(unsafe { mi_ios_documents_clipboard_set(self.documents.ptr(), cstring(text)?.as_ptr()) }) }
    fn open_uri(&mut self, uri: &str) -> io::Result<()> { self.documents.check(unsafe { mi_ios_documents_open_url(self.documents.ptr(), cstring(uri)?.as_ptr()) }) }
    fn file_chooser_directory(&self) -> PathBuf { self.documents.directory.clone() }
    fn choose_file(&mut self, request: FileChooserRequest, _last_directory: PathBuf) -> io::Result<Box<dyn PendingFileDialog>> {
        let mut queue = self.queue.borrow_mut();
        if queue.active.is_some() { return Err(io::Error::other("A UIKit file request is already active")); }
        let result = Rc::new(RefCell::new(DialogResult::default()));
        let export = !request.open;
        queue.active = Some(ActiveDialog { result: result.clone(), export });
        queue.requests.push_back(FileChooserParams { open: request.open, extensions: request.extensions, allow_multiple: request.allow_multiple });
        Ok(Box::new(Pending { documents: self.documents.clone(), result, export, files: Vec::new() }))
    }
}
