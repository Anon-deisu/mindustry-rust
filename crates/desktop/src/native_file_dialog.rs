// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (showFileChooser)
//! Cross-platform native open/save dialogs. The application owns the worker and handles the result
//! on its event-loop thread, as Core.app.post does in the original launcher.
#![cfg(not(any(target_os = "android", target_os = "ios")))]
use mindustry::ui::file_chooser::FileChooserRequest;
use std::{
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

#[derive(Debug)]
pub struct FileSelection {
    pub files: Vec<PathBuf>,
    pub last_directory: PathBuf,
}

pub struct NativeFileDialog {
    worker: JoinHandle<Option<FileSelection>>,
}
impl NativeFileDialog {
    pub fn launch(request: FileChooserRequest, last_directory: PathBuf) -> std::io::Result<Self> {
        let worker = thread::Builder::new()
            .name("Mindustry file chooser".into())
            .spawn(move || choose(&request, &last_directory))?;
        Ok(Self { worker })
    }
    pub fn is_finished(&self) -> bool {
        self.worker.is_finished()
    }
    /// None is native user cancellation; thread failure is propagated as the native join error.
    pub fn finish(self) -> thread::Result<Option<FileSelection>> {
        self.worker.join()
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
