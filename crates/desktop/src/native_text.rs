// Source: Arc/arc-core/src/arc/scene/ui/TextField.java (clipboard and keyboard commands)
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlInput.java (native text events)
//! Single native host for Arc text commands. Windows clipboard text stays UTF-16.

use mindustry::{
    arc::scene::ui::text_field::{TextFieldCommand, TextFieldInput},
    ui::UiInput,
};
use std::{error::Error, sync::OnceLock, time::Instant};
use mindustry::arc::scene::ui::text_field::{TextFieldKey, TextModifiers};
use winit::keyboard::KeyCode;

pub(super) fn text_clock_millis() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

pub(super) fn text_key(code: KeyCode) -> Option<TextFieldKey> {
    Some(match code {
        KeyCode::ArrowLeft => TextFieldKey::Left,
        KeyCode::ArrowRight => TextFieldKey::Right,
        KeyCode::ArrowUp => TextFieldKey::Up,
        KeyCode::ArrowDown => TextFieldKey::Down,
        KeyCode::Home => TextFieldKey::Home,
        KeyCode::End => TextFieldKey::End,
        KeyCode::Backspace => TextFieldKey::Backspace,
        KeyCode::Delete => TextFieldKey::Delete,
        KeyCode::Enter | KeyCode::NumpadEnter => TextFieldKey::Enter,
        KeyCode::Tab => TextFieldKey::Tab,
        KeyCode::Insert => TextFieldKey::Insert,
        KeyCode::KeyA => TextFieldKey::A,
        KeyCode::KeyC => TextFieldKey::C,
        KeyCode::KeyV => TextFieldKey::V,
        KeyCode::KeyX => TextFieldKey::X,
        KeyCode::KeyZ => TextFieldKey::Z,
        _ => return None,
    })
}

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
    pub(super) fn sync_native_text_focus(&mut self) {
        let focused = self.native_text_field_id();
        if focused != self.native_text_focused_field {
            if let Some(old) = self.native_text_focused_field {
                self.ui.console.cancel_native_repeat(old);
                self.ui.database.cancel_native_repeat(old);
                self.ui.mod_browser.cancel_native_repeat(old);
                self.ui.wave_info.cancel_native_repeat(old);
                self.ui.logic_dialog.cancel_native_repeat(old);
                self.ui.message_config.cancel_native_repeat(old);
                self.ui.settings.cancel_native_repeat(old);
                self.ui.editor.locales.cancel_native_repeat(old);
                self.ui.editor.sector_generate.cancel_native_repeat(old);
                self.ui.editor_maps.cancel_native_repeat(old);
                self.ui.editor.assets.cancel_native_repeat(old);
                self.ui.editor.objectives.cancel_native_repeat(old);
                self.ui.editor.resize_dialog.cancel_native_repeat(old);
                self.ui.editor.processors.cancel_native_repeat(old);
                self.ui.editor.info.cancel_native_repeat(old);
                self.ui.schematics.cancel_native_repeat(old);
                self.ui.chat.cancel_native_repeat(old);
                self.ui.mods.cancel_native_repeat(old);
                self.ui.join.cancel_native_repeat(old);
                self.ui.host.cancel_native_repeat(old);
                self.ui.load_dialog.cancel_native_repeat(old);
                self.ui.save_dialog.cancel_native_repeat(old);
                self.ui.editor.info_rules.cancel_native_repeat(old);
                self.ui.game_rules.cancel_native_repeat(old);
                self.ui.custom.play.custom_rules.cancel_native_repeat(old);
                self.ui.planet_dialog.loadouts.cancel_native_repeat(old);
            }
            self.native.as_ref().unwrap().window.set_ime_allowed(focused.is_some());
            self.native_text_focused_field = focused;
        }
    }
    /// Follow the same modal priority as input_context_ui; focus in an obscured
    /// parent is not the native keyboard recipient.
    pub(super) fn native_text_focus(&self) -> bool {
        self.native_text_field_id().is_some()
    }

    fn native_text_field_id(&self) -> Option<u64> {
        let ui = &self.ui;
        if let Some(field) = ui.console.focused_text_field_id() { return Some(field); }
        if ui.loading.captures_input() || ui.error_message.text.is_some()
            || ui.menus.shown() || ui.controls.shown || ui.difficulty_guide.shown || ui.effects.shown
        { return None; }
        if self.ui_actions.map_processors.icon_select.shown { return None; }
        if ui.logic_dialog.shown { return ui.logic_dialog.focused_text_field_id(); }
        if ui.editor.processors.shown { return ui.editor.processors.focused_text_field_id(); }
        if ui.message_config.shown { return ui.message_config.focused_text_field_id(); }
        if ui.content_info.shown || ui.campaign_complete.shown || ui.full_text.shown
            || ui.player_palette.shown || ui.building_color.shown || ui.canvas.shown
            || ui.game_data.shown || ui.language.shown || ui.discord.shown
        { return None; }
        if ui.save_dialog.shown { return ui.save_dialog.focused_text_field_id(); }
        if ui.load_dialog.shown { return ui.load_dialog.focused_text_field_id(); }
        if ui.settings.shown { return ui.settings.focused_text_field_id(); }
        if ui.mod_content.shown { return None; }
        if ui.database.shown { return ui.database.focused_text_field_id(); }
        if ui.mod_browser.shown { return ui.mod_browser.focused_text_field_id(); }
        if ui.restart.shown { return None; }
        if ui.planet_dialog.loadouts.shown { return ui.planet_dialog.loadouts.focused_text_field_id(); }
        if ui.planet_dialog.shown || ui.research_dialog.shown
            || ui.planet_dialog.campaign_rules.shown
        { return None; }
        if ui.schematics.shown { return ui.schematics.focused_text_field_id(); }
        if ui.wave_info.shown { return ui.wave_info.focused_text_field_id(); }
        if ui.editor_maps.shown() { return ui.editor_maps.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.info.shown { return ui.editor.info.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.sector_generate.shown { return ui.editor.sector_generate.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.assets.shown { return ui.editor.assets.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.objectives.shown { return ui.editor.objectives.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.resize_dialog.shown { return ui.editor.resize_dialog.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.locales.active() { return ui.editor.locales.focused_text_field_id(); }
        if ui.editor.shown && ui.editor.info_rules.shown { return ui.editor.info_rules.focused_text_field_id(); }
        if ui.editor.shown && ui.custom.play.custom_rules.shown { return ui.custom.play.custom_rules.focused_text_field_id(); }
        if ui.editor.shown || ui.minimapfrag.shown()
        { return None; }
        if ui.game_rules.shown { return ui.game_rules.focused_text_field_id(); }
        if ui.custom.play.custom_rules.has_content_child() { return ui.custom.play.custom_rules.focused_text_field_id(); }
        if ui.mods.shown { return ui.mods.focused_text_field_id(); }
        if self.native_chat_input_ready() { return ui.chat.focused_text_field_id(); }
        if ui.traces.shown || ui.players.shown || ui.admins.shown || ui.bans.shown {
            return None;
        }
        if ui.host.shown { return ui.host.focused_text_field_id(); }
        if ui.join.shown { return ui.join.focused_text_field_id(); }
        if ui.paused_dialog.shown || ui.about.shown { return None; }
        if ui.custom.play.custom_rules.shown { return ui.custom.play.custom_rules.focused_text_field_id(); }
        None
    }

    /// Chat is below context dialogs and the simple dialogs that precede it in
    /// UI.input; later simple dialogs retain their original relative priority.
    pub(super) fn native_chat_input_ready(&self) -> bool {
        let ui = &self.ui;
        ui.chat.shown && !ui.minimapfrag.shown()
            && !ui.loading.captures_input() && ui.error_message.text.is_none()
            && !ui.menus.shown() && !ui.controls.shown && !ui.difficulty_guide.shown
            && !ui.effects.shown && !self.ui_actions.map_processors.icon_select.shown
            && !ui.logic_dialog.shown && !ui.editor.processors.shown && !ui.message_config.shown
            && !ui.content_info.shown && !ui.campaign_complete.shown && !ui.full_text.shown
            && !ui.player_palette.shown && !ui.building_color.shown && !ui.canvas.shown
            && !ui.game_data.shown && !ui.language.shown && !ui.discord.shown
            && !ui.load_dialog.shown && !ui.save_dialog.shown && !ui.settings.shown
            && !ui.mod_content.shown && !ui.database.shown && !ui.mod_browser.shown
            && !ui.restart.shown && !ui.planet_dialog.shown && !ui.research_dialog.shown
            && !ui.planet_dialog.loadouts.shown && !ui.planet_dialog.campaign_rules.shown
            && !ui.schematics.shown && !ui.wave_info.shown && !ui.editor_maps.shown()
            && !ui.editor.shown && !ui.game_rules.shown && !ui.custom.play.custom_rules.shown
            && !ui.mods.shown && !ui.traces.shown && !ui.players.shown
    }

    pub(super) fn text_modifiers(&self) -> TextModifiers {
        use mindustry::input::Key;
        TextModifiers {
            control: self.native_text_modifiers.control_key()
                || self.input.pressed(Key::ControlLeft) || self.input.pressed(Key::ControlRight),
            shift: self.native_text_modifiers.shift_key()
                || self.input.pressed(Key::ShiftLeft) || self.input.pressed(Key::ShiftRight),
            alt: self.native_text_modifiers.alt_key()
                || self.input.pressed(Key::AltLeft) || self.input.pressed(Key::AltRight),
            command: self.native_text_modifiers.super_key(),
        }
    }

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
