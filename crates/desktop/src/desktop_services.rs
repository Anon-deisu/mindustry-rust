// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (native platform services)
use crate::client_services::{ClientServices, PendingFileDialog};
use mindustry::ui::file_chooser::FileChooserRequest;
use std::{io, path::PathBuf, process::Command};

#[derive(Default)]
pub(crate) struct DesktopServices {
    clipboard: Option<arboard::Clipboard>,
}

impl DesktopServices {
    fn clipboard(&mut self) -> io::Result<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new().map_err(io::Error::other)?);
        }
        Ok(self.clipboard.as_mut().unwrap())
    }
}

impl ClientServices for DesktopServices {
    fn username(&mut self) -> io::Result<String> {
        std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).map_err(io::Error::other)
    }

    fn clipboard_text(&mut self) -> io::Result<Option<String>> {
        match self.clipboard()?.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(io::Error::other(error)),
        }
    }

    fn set_clipboard_text(&mut self, text: &str) -> io::Result<()> {
        self.clipboard()?.set_text(text).map_err(io::Error::other)
    }

    #[cfg(target_os = "windows")]
    fn clipboard_utf16(&mut self, window: usize) -> io::Result<Option<Vec<u16>>> {
        windows_clipboard::read(window as *mut std::ffi::c_void)
    }

    #[cfg(target_os = "windows")]
    fn set_clipboard_utf16(&mut self, window: usize, text: &[u16]) -> io::Result<()> {
        windows_clipboard::write(window as *mut std::ffi::c_void, text)
    }

    fn open_uri(&mut self, uri: &str) -> io::Result<()> {
        #[cfg(target_os = "windows")]
        let program = "explorer.exe";
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        let program = "xdg-open";
        Command::new(program).arg(uri).spawn()?;
        Ok(())
    }

    fn file_chooser_directory(&self) -> PathBuf {
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .expect("Desktop user home directory").into()
    }

    fn choose_file(&mut self, request: FileChooserRequest, last_directory: PathBuf) -> io::Result<Box<dyn PendingFileDialog>> {
        Ok(Box::new(crate::native_file_dialog::NativeFileDialog::launch(request, last_directory)?))
    }
}

#[cfg(target_os = "windows")]
mod windows_clipboard {
    use std::{ffi::c_void, io, ptr};

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(window: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }

    struct Clipboard;
    impl Clipboard {
        fn open(window: *mut c_void) -> io::Result<Self> {
            if unsafe { OpenClipboard(window) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self)
        }
    }
    impl Drop for Clipboard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    pub fn write(window: *mut c_void, text: &[u16]) -> io::Result<()> {
        let _clipboard = Clipboard::open(window)?;
        if unsafe { EmptyClipboard() } == 0 {
            return Err(io::Error::last_os_error());
        }
        let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, (text.len() + 1) * size_of::<u16>()) };
        if memory.is_null() {
            return Err(io::Error::last_os_error());
        }
        let target = unsafe { GlobalLock(memory) }.cast::<u16>();
        if target.is_null() {
            let error = io::Error::last_os_error();
            unsafe {
                GlobalFree(memory);
            }
            return Err(error);
        }
        unsafe {
            ptr::copy_nonoverlapping(text.as_ptr(), target, text.len());
            target.add(text.len()).write(0);
            GlobalUnlock(memory);
        }
        if unsafe { SetClipboardData(CF_UNICODETEXT, memory) }.is_null() {
            let error = io::Error::last_os_error();
            unsafe {
                GlobalFree(memory);
            }
            return Err(error);
        }
        // SetClipboardData transfers this allocation to the operating system.
        Ok(())
    }

    pub fn read(window: *mut c_void) -> io::Result<Option<Vec<u16>>> {
        let _clipboard = Clipboard::open(window)?;
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
            return Ok(None);
        }
        let memory = unsafe { GetClipboardData(CF_UNICODETEXT) };
        if memory.is_null() {
            return Err(io::Error::last_os_error());
        }
        let bytes = unsafe { GlobalSize(memory) };
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let source = unsafe { GlobalLock(memory) }.cast::<u16>();
        if source.is_null() {
            return Err(io::Error::last_os_error());
        }
        let source = unsafe { std::slice::from_raw_parts(source, bytes / size_of::<u16>()) };
        let result = source
            .iter()
            .position(|&unit| unit == 0)
            .map(|end| source[..end].to_vec())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "CF_UNICODETEXT has no terminating NUL",
                )
            });
        unsafe {
            GlobalUnlock(memory);
        }
        result.map(Some)
    }
}
