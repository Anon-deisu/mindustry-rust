// Source: core/src/mindustry/core/Platform.java (native clipboard, URI and file chooser services)
//! Services belong to the native host, independently of the current GL surface.
//! Every call is made on the client owner thread. Hosts marshal to their system UI
//! thread when required; file chooser completion is polled without blocking frames.
use mindustry::ui::file_chooser::FileChooserRequest;
use std::{io, path::PathBuf, task::Poll};

#[derive(Debug)]
pub struct FileSelection {
    /// Real readable/writable local paths, not Android content URIs or NSURL text.
    pub files: Vec<PathBuf>,
    pub last_directory: PathBuf,
}

pub trait PendingFileDialog {
    /// Return Pending while the native chooser is open, Ready(Ok(None)) only for
    /// user cancellation, and Ready(Err(..)) for an actual system error.
    /// The client stops polling after the first Ready result.
    fn poll(&mut self) -> Poll<io::Result<Option<FileSelection>>>;

    /// Called once after consuming the selected paths, or with false on cancel/error.
    /// Mobile exports commit their staged file to the selected system document only
    /// on success. Desktop paths already name the destination written by the client.
    /// Imports may be consumed by queued editor work: keep imported staging files
    /// readable for the host session rather than deleting them in this callback.
    fn complete(self: Box<Self>, succeeded: bool) -> io::Result<()>;
}

pub trait ClientServices {
    /// Native runtime account name (Arc OS.username / Java user.name), not player name.
    fn username(&mut self) -> io::Result<String>;
    /// None means the system clipboard currently has no text content.
    fn clipboard_text(&mut self) -> io::Result<Option<String>>;
    fn set_clipboard_text(&mut self, text: &str) -> io::Result<()>;
    /// Arc text fields retain UTF-16 code units on Windows. The HWND belongs to
    /// the current surface and is supplied per operation, never retained here.
    #[cfg(target_os = "windows")]
    fn clipboard_utf16(&mut self, window: usize) -> io::Result<Option<Vec<u16>>>;
    #[cfg(target_os = "windows")]
    fn set_clipboard_utf16(&mut self, window: usize, text: &[u16]) -> io::Result<()>;
    fn open_uri(&mut self, uri: &str) -> io::Result<()>;
    /// Native starting directory: desktop home or the mobile app's documents area.
    fn file_chooser_directory(&self) -> PathBuf;
    fn choose_file(
        &mut self,
        request: FileChooserRequest,
        last_directory: PathBuf,
    ) -> io::Result<Box<dyn PendingFileDialog>>;
}

// Source: Arc/arc-core/src/arc/scene/ui/layout/Scl.java
// Pinned source recovered and blob-verified in wave154/root-evidence/Scl.java.
/// Effective UI scale; native density and pointer coordinates remain unchanged.
pub(crate) fn ui_scale(mobile: bool, density: f32, addition: f32, product: f32) -> f32 {
    if !mobile {
        return product;
    }
    let steps = ((density / 1.5_f32 + addition) as f64 / 0.5_f64 + 0.5_f64).floor() as i64;
    (steps as f32 * 0.5_f32).max(1.0_f32) * product
}
