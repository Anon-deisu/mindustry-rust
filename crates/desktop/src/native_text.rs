// Source: Arc/arc-core/src/arc/scene/ui/TextField.java (clipboard and keyboard commands)
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlInput.java (native text events)
//! Single native host for Arc text commands. Windows clipboard text stays UTF-16.

use mindustry::{
    arc::scene::ui::text_field::{TextFieldCommand, TextFieldInput},
    ui::UiInput,
};
use std::error::Error;

/// Scene-owned listeners remain scene-owned. A host must route these replies to
/// the originating active scene, rather than treating them as operating-system actions.
#[derive(Debug)]
pub enum NativeTextDispatch {
    Input(UiInput),
    TraverseFocus { backwards: bool },
    Typed(u16),
    Consumed,
}

impl super::Application {
    pub(super) fn handle_native_text_command(
        &mut self,
        command: TextFieldCommand,
    ) -> Result<NativeTextDispatch, Box<dyn Error>> {
        Ok(match command {
            TextFieldCommand::CopyClipboard(text) => {
                self.write_text_clipboard(&text)?;
                NativeTextDispatch::Consumed
            }
            TextFieldCommand::RequestClipboard { field_id } => match self.read_text_clipboard()? {
                Some(text) => NativeTextDispatch::Input(UiInput::TextField(
                    TextFieldInput::ClipboardPasteUtf16 { field_id, text },
                )),
                None => NativeTextDispatch::Consumed,
            },
            TextFieldCommand::OnscreenKeyboard(visible) => {
                // Unlike SDL's active text-event stream, winit requires IME opt-in.
                // This is the native editing path, not a replacement input dialog.
                self.native
                    .as_ref()
                    .unwrap()
                    .window
                    .set_ime_allowed(visible);
                NativeTextDispatch::Consumed
            }
            TextFieldCommand::TraverseFocus { backwards } => {
                NativeTextDispatch::TraverseFocus { backwards }
            }
            TextFieldCommand::Typed(character) => NativeTextDispatch::Typed(character),
        })
    }

    #[cfg(target_os = "windows")]
    fn text_clipboard_window(&self) -> Result<*mut std::ffi::c_void, Box<dyn Error>> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let handle = self
            .native
            .as_ref()
            .unwrap()
            .window
            .window_handle()?
            .as_raw();
        let RawWindowHandle::Win32(handle) = handle else {
            unreachable!("Windows native window uses a Win32 handle")
        };
        Ok(handle.hwnd.get() as *mut std::ffi::c_void)
    }

    #[cfg(target_os = "windows")]
    fn write_text_clipboard(&mut self, text: &[u16]) -> Result<(), Box<dyn Error>> {
        windows_clipboard::write(self.text_clipboard_window()?, text)?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn read_text_clipboard(&mut self) -> Result<Option<Vec<u16>>, Box<dyn Error>> {
        Ok(windows_clipboard::read(self.text_clipboard_window()?)?)
    }

    #[cfg(not(target_os = "windows"))]
    fn write_text_clipboard(&mut self, text: &[u16]) -> Result<(), Box<dyn Error>> {
        // UTF-8 clipboard targets cannot encode an unpaired UTF-16 surrogate.
        // Surface that conversion error; never substitute replacement characters.
        self.copy_text(&String::from_utf16(text)?)
    }

    #[cfg(not(target_os = "windows"))]
    fn read_text_clipboard(&mut self) -> Result<Option<Vec<u16>>, Box<dyn Error>> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?);
        }
        match self.clipboard.as_mut().unwrap().get_text() {
            Ok(text) => Ok(Some(text.encode_utf16().collect())),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(error.into()),
        }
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
