// Source: ios/src/mindustry/ios/IOSLauncher.java
use std::{
    collections::VecDeque,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceIdiom {
    Phone,
    Pad,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterfaceOrientation {
    Unknown,
    Portrait,
    PortraitUpsideDown,
    LandscapeLeft,
    LandscapeRight,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientationMask {
    All,
    Landscape,
}
#[derive(Clone, Debug)]
pub struct FileChooserParams {
    pub open: bool,
    pub extensions: Vec<String>,
    pub allow_multiple: bool,
}
#[derive(Clone, Debug)]
pub struct DocumentUrl {
    pub url: String,
    pub path: PathBuf,
    pub last_path_component: String,
}
#[derive(Clone, Copy, Debug)]
pub struct PopoverAnchor {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub arrows: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum TouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub identity: u64,
    pub x: f32,
    pub y: f32,
    pub phase: TouchPhase,
}

/// Native UIKit and canonical mobile-client operations. Required methods have
/// no desktop implementations or success-returning default methods.
pub trait IosHost {
    fn device_idiom(&self) -> DeviceIdiom;
    fn documents_directory(&self) -> PathBuf;
    fn temporary_directory(&self) -> PathBuf;
    fn set_scale_addition(&mut self, addition: f32);
    fn initialize_client(&mut self, use_gl30: bool) -> io::Result<()>;
    fn client_pause(&mut self) -> io::Result<()>;
    fn client_resume(&mut self) -> io::Result<()>;
    fn client_dispose(&mut self) -> io::Result<()>;
    fn client_resize(&mut self, width: i32, height: i32) -> io::Result<()>;
    fn client_render(&mut self, delta_seconds: f32) -> io::Result<()>;
    fn client_touch(&mut self, touch: Touch) -> io::Result<()>;
    fn client_text(&mut self, text: &str) -> io::Result<()>;
    fn ask_export_name(&mut self, localized_title: &str) -> io::Result<()>;
    fn localized(&self, key: &str) -> String;
    fn present_document_browser(
        &mut self,
        allows_creation: bool,
        cancel_title: &str,
    ) -> io::Result<()>;
    fn dismiss_document_browser(&mut self) -> io::Result<()>;
    fn begin_security_scoped_access(&mut self, url: &DocumentUrl) -> io::Result<()>;
    /// Returns the persistent Documents copy made INSIDE the coordinator accessor.
    fn coordinate_read_for_uploading(&mut self, url: &DocumentUrl) -> io::Result<PathBuf>;
    fn end_security_scoped_access(&mut self, url: &DocumentUrl) -> io::Result<()>;
    fn show_document_error(&mut self, error: io::Error);
    fn choose_result(&mut self, params: &FileChooserParams, files: &[PathBuf]) -> io::Result<()>;
    fn import_file(&mut self, file: &Path) -> io::Result<()>;
    fn root_view_bounds(&self) -> (f64, f64, f64, f64);
    fn present_activity_sheet(
        &mut self,
        file: &Path,
        popover: Option<PopoverAnchor>,
    ) -> io::Result<()>;
    fn attempt_rotation_to_device_orientation(&mut self) -> io::Result<()>;
    fn status_bar_orientation(&self) -> InterfaceOrientation;
    fn show_landscape_overlay(&mut self, visible: bool, message: &str) -> io::Result<()>;
    fn install_crash_logging(&mut self) -> io::Result<()>;
}
enum Posted {
    Import(PathBuf),
    Chosen(FileChooserParams, Vec<PathBuf>),
    InstallLandscapeOverlay(u8),
}
pub struct IosLauncher<H: IosHost> {
    pub host: H,
    pub forced: bool,
    pub client_loaded: bool,
    chooser: Option<FileChooserParams>,
    posted: VecDeque<Posted>,
    overlay_installed: bool,
}
impl<H: IosHost> IosLauncher<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            forced: false,
            client_loaded: false,
            chooser: None,
            posted: VecDeque::new(),
            overlay_installed: false,
        }
    }
    pub fn create_application(&mut self) -> io::Result<()> {
        self.host.install_crash_logging()?;
        self.host
            .set_scale_addition(if self.host.device_idiom() == DeviceIdiom::Pad {
                0.5
            } else {
                -0.5
            });
        self.host.initialize_client(true)
    }
    pub fn did_finish_launching(&mut self) {
        self.posted.push_back(Posted::InstallLandscapeOverlay(2));
    }
    pub fn on_client_load(&mut self) {
        self.client_loaded = true;
    }
    pub fn application_did_enter_background(&mut self) -> io::Result<()> {
        self.host.client_pause()
    }
    pub fn application_will_enter_foreground(&mut self) -> io::Result<()> {
        self.host.client_resume()
    }
    pub fn application_will_terminate(&mut self) -> io::Result<()> {
        self.host.client_dispose()
    }
    pub fn drawable_size_changed(&mut self, width: i32, height: i32) -> io::Result<()> {
        self.host.client_resize(width, height)
    }
    pub fn touch(&mut self, touch: Touch) -> io::Result<()> {
        self.host.client_touch(touch)
    }
    pub fn insert_text(&mut self, text: &str) -> io::Result<()> {
        self.host.client_text(text)
    }
    pub fn frame(&mut self, delta_seconds: f32) -> io::Result<()> {
        if self.client_loaded {
            let count = self.posted.len();
            for _ in 0..count {
                match self.posted.pop_front().unwrap() {
                    Posted::Import(path) => self.host.import_file(&path)?,
                    Posted::Chosen(params, files) => self.host.choose_result(&params, &files)?,
                    Posted::InstallLandscapeOverlay(delay) if delay > 1 => self
                        .posted
                        .push_back(Posted::InstallLandscapeOverlay(delay - 1)),
                    Posted::InstallLandscapeOverlay(_) => self.overlay_installed = true,
                }
            }
        }
        if self.overlay_installed {
            let visible = self.forced
                && matches!(
                    self.host.status_bar_orientation(),
                    InterfaceOrientation::Portrait | InterfaceOrientation::PortraitUpsideDown
                );
            self.host.show_landscape_overlay(
                visible,
                "Rotate the device to landscape orientation to use the editor.",
            )?;
        }
        self.host.client_render(delta_seconds)
    }
    pub fn show_file_chooser(&mut self, params: FileChooserParams) -> io::Result<()> {
        if !params.open {
            self.host
                .ask_export_name(&self.host.localized("filename"))?;
        } else {
            self.host
                .present_document_browser(false, &self.host.localized("cancel"))?;
        }
        self.chooser = Some(params);
        Ok(())
    }
    pub fn export_name_accepted(&mut self, name: &str) -> io::Result<()> {
        let params = self
            .chooser
            .take()
            .ok_or_else(|| io::Error::other("Export has no file chooser request"))?;
        let result = self
            .host
            .temporary_directory()
            .join(format!("{name}.{}", params.extensions[0]));
        // PendingFileDialog.complete(true) shares only after the actual writer.
        self.host.choose_result(&params, std::slice::from_ref(&result))
    }
    pub fn did_pick_documents_at_urls(&mut self, urls: &[DocumentUrl]) -> io::Result<()> {
        if urls.is_empty() {
            return Ok(());
        }
        let mut files = Vec::new();
        for url in urls {
            self.host.begin_security_scoped_access(url)?;
            let result = self.host.coordinate_read_for_uploading(url);
            self.host.end_security_scoped_access(url)?;
            // IOSLauncher catches coordinator/copy failures per URL and posts
            // the successful files in the order supplied by the browser.
            match result {
                Ok(file) => files.push(file),
                Err(error) => self.host.show_document_error(error),
            }
        }
        self.host.dismiss_document_browser()?;
        let params = self
            .chooser
            .take()
            .ok_or_else(|| io::Error::other("Document browser has no file chooser request"))?;
        self.posted.push_back(Posted::Chosen(params, files));
        Ok(())
    }
    pub fn cancel_document_browser(&mut self) -> io::Result<()> {
        let params = self.chooser.take().unwrap();
        if params.open { self.host.dismiss_document_browser()?; }
        Ok(())
    }
    pub fn chooser_failed(&mut self) -> io::Result<()> {
        self.cancel_document_browser()
    }
    pub fn share_file(&mut self, file: &Path) -> io::Result<()> {
        let anchor = if self.host.device_idiom() == DeviceIdiom::Pad {
            let (x, y, width, height) = self.host.root_view_bounds();
            Some(PopoverAnchor {
                x: x + width / 2.0,
                y: y + height / 2.0,
                width: 0.0,
                height: 0.0,
                arrows: false,
            })
        } else {
            None
        };
        self.host.present_activity_sheet(file, anchor)
    }
    pub fn begin_force_landscape(&mut self) -> io::Result<()> {
        self.forced = true;
        self.host.attempt_rotation_to_device_orientation()
    }
    pub fn end_force_landscape(&mut self) -> io::Result<()> {
        self.forced = false;
        self.host.attempt_rotation_to_device_orientation()
    }
    pub fn supported_interface_orientations(&self) -> OrientationMask {
        if self.forced {
            OrientationMask::Landscape
        } else {
            OrientationMask::All
        }
    }
    pub fn open_url(&mut self, url: &DocumentUrl) -> io::Result<bool> {
        let file = self
            .host
            .documents_directory()
            .join(&url.last_path_component);
        if url.path != file { fs::copy(&url.path, &file)?; }
        self.posted.push_back(Posted::Import(file));
        // IOSLauncher.openURL returns false even after scheduling the import.
        Ok(false)
    }
}
