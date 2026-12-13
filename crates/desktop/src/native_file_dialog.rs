// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (showFileChooser)
//! Desktop native open/save dialogs. The application owns the worker and handles the result
//! on its event-loop thread, as Core.app.post does in the original launcher.
use mindustry::ui::file_chooser::FileChooserRequest;
use crate::client_services::{FileSelection, PendingFileDialog};
use std::{
    io,
    path::{Path, PathBuf},
    task::Poll,
    thread::{self, JoinHandle},
};

pub struct NativeFileDialog {
    worker: Option<JoinHandle<Option<FileSelection>>>,
    saving: bool,
}
impl NativeFileDialog {
    pub fn launch(request: FileChooserRequest, last_directory: PathBuf) -> std::io::Result<Self> {
        let saving = !request.open;
        let last_directory = if saving {
            std::path::absolute(last_directory)?
        } else {
            last_directory
        };
        let worker = thread::Builder::new()
            .name("Mindustry file chooser".into())
            .spawn(move || choose(&request, &last_directory))?;
        Ok(Self { worker: Some(worker), saving })
    }
}

impl PendingFileDialog for NativeFileDialog {
    fn poll(&mut self) -> Poll<io::Result<Option<FileSelection>>> {
        if !self.worker.as_ref().unwrap().is_finished() {
            return Poll::Pending;
        }
        match self.worker.take().unwrap().join() {
            Ok(selection) => Poll::Ready(Ok(selection)),
            Err(_) if self.saving => Poll::Ready(Err(io::Error::other(
                "Failed to execute native file chooser",
            ))),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    fn complete(self: Box<Self>, _succeeded: bool) -> io::Result<()> {
        // Desktop selections are direct filesystem destinations, not staged documents.
        Ok(())
    }
}

pub fn choose(request: &FileChooserRequest, last_directory: &Path) -> Option<FileSelection> {
    let extensions: Vec<&str> = request.extensions.iter().map(String::as_str).collect();
    let mut dialog = rfd::FileDialog::new()
        .set_title(&request.title)
        .set_directory(last_directory)
        .add_filter(format!(".{} files", request.extensions[0]), &extensions);
    let files = if request.open {
        if request.allow_multiple {
            dialog.pick_files()?
        } else {
            vec![dialog.pick_file()?]
        }
    } else {
        dialog = dialog.set_file_name(&request.file_name);
        vec![dialog.save_file()?]
    };
    // DesktopLauncher remembers the selection before correcting the save suffix.
    let first = &files[0];
    let directory = if first.is_dir() {
        first.clone()
    } else {
        first
            .parent()
            .expect("Native file selections are absolute paths")
            .to_owned()
    };
    Some(FileSelection {
        files: request.native_result(files),
        last_directory: directory,
    })
}
