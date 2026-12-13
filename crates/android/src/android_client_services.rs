//! The Application owns one provider. Chooser commands cross a queue, never a
//! recursive borrow of the native owner while it is running ClientRuntime.
use std::{cell::RefCell, collections::{BTreeMap, VecDeque}, fs, io,
    path::PathBuf, rc::Rc, task::Poll};
use mindustry::ui::file_chooser::FileChooserRequest;
use mindustry_client::client_services::{ClientServices, FileSelection, PendingFileDialog};
use crate::{android_activity::AndroidActivity,
    android_launcher::{ContentUri, FileChooserParams}};

pub(crate) struct Dialog {
    directory: PathBuf,
    result: Option<io::Result<Option<FileSelection>>>,
    export: Option<(PathBuf, String)>,
}
#[derive(Default)]
pub(crate) struct Choosers {
    next: u64,
    pub commands: VecDeque<FileChooserParams>,
    dialogs: BTreeMap<u64, Rc<RefCell<Dialog>>>,
}
impl Choosers {
    pub fn directory(&self, id: u64) -> PathBuf { self.dialogs[&id].borrow().directory.clone() }
    pub fn fail(&mut self, id: u64, error: io::Error) {
        self.dialogs.remove(&id).unwrap().borrow_mut().result = Some(Err(error));
    }
    pub fn cancel(&mut self, id: u64) {
        self.dialogs.remove(&id).unwrap().borrow_mut().result = Some(Ok(None));
    }
    pub fn selected(&mut self, activity: &AndroidActivity, cache: &std::path::Path,
        params: &FileChooserParams, files: Vec<ContentUri>)
    {
        let ticket = self.dialogs.remove(&params.request_id).unwrap();
        let mut dialog = ticket.borrow_mut();
        let result = (|| {
            let staging = cache.join(format!("chooser-{}", params.request_id));
            fs::create_dir_all(&staging)?;
            let mut paths = Vec::new();
            for (index, file) in files.into_iter().enumerate() {
                if index == 0 && file.uri.starts_with("file:") {
                    dialog.directory = std::path::Path::new(&file.path).parent().unwrap().to_owned();
                }
                // A document-provider display name is a name, never a directory.
                let name = std::path::Path::new(&file.path).file_name()
                    .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Document has no file name"))?;
                let directory = staging.join(index.to_string());
                fs::create_dir_all(&directory)?;
                let path = directory.join(name);
                if params.open {
                    fs::write(&path, activity.read_content_uri(&file.uri)?)?;
                } else {
                    dialog.export = Some((path.clone(), file.uri));
                }
                paths.push(path);
            }
            Ok(Some(FileSelection { files: paths, last_directory: dialog.directory.clone() }))
        })();
        dialog.result = Some(result);
    }
}
pub(crate) struct AndroidClientServices {
    pub activity: Rc<AndroidActivity>,
    pub choosers: Rc<RefCell<Choosers>>,
    pub directory: PathBuf,
}
struct Pending {
    activity: Rc<AndroidActivity>,
    dialog: Rc<RefCell<Dialog>>,
}
impl PendingFileDialog for Pending {
    fn poll(&mut self) -> Poll<io::Result<Option<FileSelection>>> {
        match self.dialog.borrow_mut().result.take() {
            Some(result) => Poll::Ready(result),
            None => Poll::Pending,
        }
    }
    fn complete(self: Box<Self>, succeeded: bool) -> io::Result<()> {
        if succeeded {
            if let Some((path, uri)) = &self.dialog.borrow().export {
                self.activity.write_content_uri(uri, "rwt", &fs::read(path)?)?;
            }
        }
        // Open paths remain readable for canonical queued editor/import work.
        Ok(())
    }
}
impl ClientServices for AndroidClientServices {
    fn username(&mut self) -> io::Result<String> { self.activity.username() }
    fn clipboard_text(&mut self) -> io::Result<Option<String>> { self.activity.get_clipboard_text() }
    fn set_clipboard_text(&mut self, text: &str) -> io::Result<()> { self.activity.set_clipboard(text) }
    fn open_uri(&mut self, uri: &str) -> io::Result<()> { self.activity.open_uri(uri) }
    fn file_chooser_directory(&self) -> PathBuf { self.directory.clone() }
    fn choose_file(&mut self, request: FileChooserRequest, last_directory: PathBuf)
        -> io::Result<Box<dyn PendingFileDialog>>
    {
        let dialog = Rc::new(RefCell::new(Dialog {
            directory: last_directory, result: None, export: None,
        }));
        let mut state = self.choosers.borrow_mut();
        state.next += 1;
        let request_id = state.next;
        state.dialogs.insert(request_id, dialog.clone());
        state.commands.push_back(FileChooserParams {
            request_id, open: request.open, extensions: request.extensions,
            file_name: request.file_name, allow_multiple: request.allow_multiple,
        });
        Ok(Box::new(Pending { activity: self.activity.clone(), dialog }))
    }
}
