// Source: Arc/arc-core/src/arc/scene/ui/TextField.java (clipboard and keyboard commands)
// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlInput.java (native text events)
// Source: Arc/backends/backend-android/src/arc/backend/android/AndroidInput.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSInput.java
// Source: core/src/mindustry/core/Control.java (setCatch)
//! Single native host for Arc text commands. Windows clipboard text stays UTF-16.

use crate::client_window::ApplicationEventLoop;
use mindustry::{
    arc::{
        scene::ui::text_field::{TextFieldCommand, TextFieldInput, TextFieldKey, TextModifiers},
        util::Time,
    },
    input::{Binding, BindingValue, Key},
    ui::UiInput,
};
use std::error::Error;
#[cfg(any(target_os = "android", target_os = "ios"))]
use mindustry::{
    arc::input::TextInput,
    io::type_io::Object,
    ui::{dialogs::message_config_dialog::MessageConfigDialog, menus::TextInputTarget},
    world::BuildingRef,
};
#[cfg(any(target_os = "android", target_os = "ios"))]
use std::io;

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(super) enum MobileTextTarget {
    Field(u64),
    Menu(TextInputTarget),
    Message(BuildingRef),
}

pub(super) fn text_clock_millis() -> u64 {
    Time::nanos_to_millis(Time::nanos()) as u64
}

fn text_key(key: Key) -> Option<TextFieldKey> {
    Some(match key {
        Key::Left => TextFieldKey::Left,
        Key::Right => TextFieldKey::Right,
        Key::Up => TextFieldKey::Up,
        Key::Down => TextFieldKey::Down,
        Key::Home => TextFieldKey::Home,
        Key::End => TextFieldKey::End,
        Key::Backspace => TextFieldKey::Backspace,
        Key::Del | Key::ForwardDel => TextFieldKey::Delete,
        Key::Enter => TextFieldKey::Enter,
        Key::Tab => TextFieldKey::Tab,
        Key::Insert => TextFieldKey::Insert,
        Key::A => TextFieldKey::A,
        Key::C => TextFieldKey::C,
        Key::V => TextFieldKey::V,
        Key::X => TextFieldKey::X,
        Key::Z => TextFieldKey::Z,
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
    /// One Arc keyboard recipient for the desktop event loop and mobile hosts.
    /// Only the platform wrapper translates physical key codes.
    pub(super) fn key_event(
        &mut self,
        key: Option<Key>,
        down: bool,
        repeat: bool,
        text: Option<&str>,
        event_loop: &dyn ApplicationEventLoop,
    ) {
        if down && self.ui.wants_key_capture() {
            if !repeat && let Some(key) = key {
                self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
            }
            return;
        }
        if let Some(key) = key {
            if !down {
                self.input.key_up(key);
            } else if !repeat {
                self.input.key_down(key);
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                self.fullscreen_key_pressed(key, event_loop);
            }
        }
        if down
            && key.is_some_and(|key| {
                self.console_action_key(key)
                    || (!self.ui.has_dialog()
                        && !self.ui.menu.visible
                        && self.ui.chat.action_key(key, &self.bindings))
            })
        {
            return;
        }
        if down && !repeat && key.is_some_and(|key| self.game_menu_pressed(key, event_loop)) {
            return;
        }
        let field_focus = self.native_text_focus();
        if !field_focus
            && down
            && !repeat
            && self.ui.content_info.shown
            && let Some(key) = key
            && self.bindings.get(Binding::BlockInfo) == BindingValue::Key(key)
        {
            self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
            return;
        }
        if !field_focus && down && !repeat && key.is_some_and(|key| self.campaign_dialog_key(key)) {
            return;
        }
        let modifiers = self.text_modifiers();
        if self.ui.editor.shown && !repeat && matches!(key, Some(Key::ShiftLeft | Key::AltLeft)) {
            let held = self.input.pressed(Key::ShiftLeft) || self.input.pressed(Key::AltLeft);
            if !held || (!field_focus && self.ui.editor_selection_active()) {
                self.ui.editor.set_pick_shortcut(held);
            }
        }
        let edit_key = key.and_then(text_key);
        if !field_focus
            && self.ui.editor.objectives.accepts_shortcuts()
            && !self.ui.logic_dialog.shown
            && down
            && !repeat
            && (modifiers.control || modifiers.command)
            && let Some(key @ (TextFieldKey::C | TextFieldKey::V)) = edit_key
        {
            self.ui_input(
                UiInput::TextField(TextFieldInput::KeyDown { key, modifiers }),
                event_loop,
            );
            return;
        }

        // Android and UIKit also send an Arc keyTyped control character.
        // Dispatch the edit only there, including IME-only delete and return.
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if down
            && matches!(
                edit_key,
                Some(
                    TextFieldKey::Backspace
                        | TextFieldKey::Delete
                        | TextFieldKey::Enter
                        | TextFieldKey::Tab
                )
            )
        {
            return;
        }

        if field_focus {
            self.ui_input(
                UiInput::TextField(TextFieldInput::Modifiers(modifiers)),
                event_loop,
            );
            self.ui_input(
                UiInput::TextField(TextFieldInput::Tick {
                    now_millis: text_clock_millis(),
                }),
                event_loop,
            );
            if let Some(key) = edit_key {
                if !down {
                    self.ui_input(UiInput::TextField(TextFieldInput::KeyUp(key)), event_loop);
                } else if !repeat
                    || matches!(
                        key,
                        TextFieldKey::Backspace
                            | TextFieldKey::Delete
                            | TextFieldKey::Enter
                            | TextFieldKey::Tab
                    )
                {
                    self.ui_input(
                        UiInput::TextField(TextFieldInput::KeyDown { key, modifiers }),
                        event_loop,
                    );
                }
                // Printable letters still arrive through the text event below.
                if !matches!(
                    key,
                    TextFieldKey::A
                        | TextFieldKey::C
                        | TextFieldKey::V
                        | TextFieldKey::X
                        | TextFieldKey::Z
                ) {
                    return;
                }
            } else if !down {
                self.ui_input(UiInput::TextField(TextFieldInput::KeyUpOther), event_loop);
            }
        }
        if down {
            if key == Some(Key::Backspace) && !field_focus {
                self.ui_input(UiInput::KeyBackspace, event_loop);
            }
            if (!modifiers.control || modifiers.alt)
                && !(cfg!(target_os = "macos") && modifiers.command)
                && let Some(text) = text
            {
                let text: String = text.chars().filter(|ch| !ch.is_control()).collect();
                if !text.is_empty() {
                    self.ui_input(UiInput::Text(text), event_loop);
                }
            }
        }
        if !down || repeat || (field_focus && edit_key.is_some()) {
            return;
        }
        let Some(key) = key else { return };
        // MapEditorDialog.doInput() reads these shortcuts before the scene's
        // generic navigation keys, using the same live Ctrl/Shift state.
        if self.ui.editor.shown
            && !self.ui.editor.menu_shown
            && !self.ui.editor.has_keyboard_focus()
            && !field_focus
            && matches!(
                key,
                Key::V | Key::I | Key::L | Key::B | Key::E | Key::G | Key::R | Key::Z
                | Key::Y | Key::S | Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4
                | Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9
            )
        {
            self.ui_input(
                UiInput::EditorKey {
                    key,
                    control: modifiers.control || modifiers.command,
                    shift: modifiers.shift,
                },
                event_loop,
            );
        }
        let event = match key {
            Key::Escape | Key::Back
                if self.logic.state.is_menu()
                    || self.ui.has_dialog()
                    || self.ui.hud.editor_blocks.focused_text_field_id().is_some() =>
            {
                UiInput::KeyEscape
            }
            Key::Enter if modifiers.shift => UiInput::KeyShiftEnter,
            Key::Enter => UiInput::KeyEnter,
            Key::Left => UiInput::KeyLeft,
            Key::Right => UiInput::KeyRight,
            Key::Home => UiInput::KeyHome,
            Key::End => UiInput::KeyEnd,
            Key::Del | Key::ForwardDel => UiInput::KeyDelete,
            Key::A if modifiers.control => UiInput::SelectAll,
            Key::Up => UiInput::KeyUp,
            Key::Down => UiInput::KeyDown,
            Key::Tab => UiInput::KeyTab,
            Key::F5 => UiInput::KeyF5,
            _ => return,
        };
        self.ui_input(event, event_loop);
    }

    pub(super) fn commit_text(&mut self, text: String, event_loop: &dyn ApplicationEventLoop) {
        let event = if self.native_text_focus() {
            UiInput::TextField(TextFieldInput::ImeCommit(text))
        } else {
            UiInput::Text(text)
        };
        self.ui_input(event, event_loop);
    }

    pub(super) fn sync_native_text_focus(&mut self) {
        let focused = self.native_text_field_id();
        if focused != self.native_text_focused_field {
            if let Some(old) = self.native_text_focused_field {
                self.ui.menus.cancel_native_repeat(old);
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                if let Some((_, dialog)) = &mut self.workshop.dialog {
                    dialog.cancel_native_repeat(old);
                }
                self.ui.load_dialog.cancel_native_repeat(old);
                self.ui.save_dialog.cancel_native_repeat(old);
                if let Some(chooser) = &mut self.ui.file_chooser {
                    chooser.cancel_native_repeat(old);
                }
                self.ui.host.cancel_native_repeat(old);
                self.ui.join.cancel_native_repeat(old);
                self.ui.database.cancel_native_repeat(old);
                self.ui.schematics.cancel_native_repeat(old);
                self.ui.planet_dialog.cancel_native_repeat(old);
                self.ui.mod_browser.cancel_native_repeat(old);
                self.ui.mods.cancel_native_repeat(old);
                self.ui.wave_info.cancel_native_repeat(old);
                self.ui.logic_dialog.cancel_native_repeat(old);
                self.ui.message_config.cancel_native_repeat(old);
                self.ui.settings.cancel_native_repeat(old);
                self.ui.controls.cancel_native_repeat(old);
                self.ui.editor.locales.cancel_native_repeat(old);
                self.ui.editor.sector_generate.cancel_native_repeat(old);
                self.ui.editor_maps.cancel_native_repeat(old);
                self.ui.custom.list.cancel_native_repeat(old);
                self.ui.editor.assets.cancel_native_repeat(old);
                self.ui.editor.objectives.cancel_native_repeat(old);
                self.ui.editor.resize_dialog.cancel_native_repeat(old);
                self.ui.editor.processors.cancel_native_repeat(old);
                self.ui.editor.info.cancel_native_repeat(old);
                self.ui.cancel_banned_repeat(old);
                self.ui.editor.info_rules.cancel_native_repeat(old);
                self.ui.game_rules.cancel_native_repeat(old);
                self.ui.custom.play.custom_rules.cancel_native_repeat(old);
                self.ui.editor.cancel_native_repeat(old);
                self.ui.hud.editor_blocks.cancel_native_repeat(old);
                self.ui.chat.cancel_native_repeat(old);
            }
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            self.native
                .as_ref()
                .unwrap()
                .window
                .set_ime_allowed(focused.is_some());
            self.native_text_focused_field = focused;
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        if self.mobile_text_target.is_none()
            && let Some((target, input)) = self.ui.menus.take_mobile_text_input(&self.ui.bundle)
        {
            self.show_mobile_text_input(MobileTextTarget::Menu(target), input);
        }
    }
    /// Follow the same modal priority as input_context_ui; focus in an obscured
    /// parent is not the native keyboard recipient.
    pub(super) fn native_text_focus(&self) -> bool {
        self.native_text_field_id().is_some()
    }

    fn native_text_field_id(&self) -> Option<u64> {
        if self.ui.loading.cancel_focused() {
            return None;
        }
        self.native_dialog_text_field_id()
            .or_else(|| self.ui.menu.console.borrow().focused_text_field_id())
            .or_else(|| {
                if self.ui.has_dialog() || self.ui.menu.visible {
                    None
                } else {
                    self.ui.chat.focused_text_field_id()
                }
            })
    }

    pub(super) fn native_dialog_text_field_id(&self) -> Option<u64> {
        let ui = &self.ui;
        if ui.loading.captures_input() || ui.error_message.shown() || ui.settings.confirming_scale() {
            return None;
        }
        if let Some(chooser) = &ui.file_chooser {
            return chooser.focused_text_field_id();
        }
        if ui.menus.shown() {
            return ui.menus.focused_text_field_id();
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some((_, dialog)) = &self.workshop.dialog {
            return dialog.focused_text_field_id();
        }
        if ui.controls.shown {
            return ui.controls.focused_text_field_id();
        }
        if ui.difficulty_guide.shown
            || ui.effects.shown
            || self.ui_actions.map_processors.icon_select.shown
        {
            return None;
        }
        if ui.logic_dialog.shown {
            return ui.logic_dialog.focused_text_field_id();
        }
        if ui.editor.processors.shown {
            return ui.editor.processors.focused_text_field_id();
        }
        if ui.message_config.shown {
            return ui.message_config.focused_text_field_id();
        }
        if ui.content_info.shown
            || ui.campaign_complete.shown
            || ui.full_text.shown
            || ui.player_palette.shown
            || ui.building_color.shown
            || ui.canvas.shown
            || ui.game_data.shown
            || ui.language.shown
            || ui.discord.shown
        {
            return None;
        }
        if ui.save_dialog.shown {
            return ui.save_dialog.focused_text_field_id();
        }
        if ui.load_dialog.shown {
            return ui.load_dialog.focused_text_field_id();
        }
        if ui.host.shown {
            return ui.host.focused_text_field_id();
        }
        if ui.join.shown {
            return ui.join.focused_text_field_id();
        }
        if ui.settings.shown {
            return ui.settings.focused_text_field_id();
        }
        if ui.mod_content.shown {
            return None;
        }
        if ui.database.shown {
            return ui.database.focused_text_field_id();
        }
        if ui.mod_browser.shown {
            return ui.mod_browser.focused_text_field_id();
        }
        if ui.mods.shown {
            return ui.mods.focused_text_field_id();
        }
        if ui.research_dialog.shown
            || ui.planet_dialog.loadouts.shown
            || ui.planet_dialog.campaign_rules.shown
        {
            return None;
        }
        if ui.planet_dialog.shown {
            return ui.planet_dialog.focused_text_field_id();
        }
        if ui.schematics.shown {
            return ui.schematics.focused_text_field_id();
        }
        if ui.wave_info.shown {
            return ui.wave_info.focused_text_field_id();
        }
        if ui.editor_maps.shown() {
            return ui.editor_maps.focused_text_field_id();
        }
        if let Some(dialog) = ui.active_banned_content() {
            return dialog.focused_text_field_id();
        }
        for rules in [&ui.editor.info_rules, &ui.game_rules, &ui.custom.play.custom_rules] {
            if rules.shown {
                return rules.focused_text_field_id();
            }
        }
        if ui.custom.list.shown && !ui.custom.play.shown {
            return ui.custom.list.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.info.shown {
            return ui.editor.info.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.sector_generate.shown {
            return ui.editor.sector_generate.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.assets.shown {
            return ui.editor.assets.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.objectives.shown {
            return ui.editor.objectives.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.resize_dialog.shown {
            return ui.editor.resize_dialog.focused_text_field_id();
        }
        if ui.editor.shown && ui.editor.locales.active() {
            return ui.editor.locales.focused_text_field_id();
        }
        if !ui.has_dialog() && !ui.chat.shown && self.logic.state.is_editor() && ui.hud.shown() {
            return ui.hud.editor_blocks.focused_text_field_id();
        }
        ui.editor.focused_text_field_id()
    }

    pub(super) fn text_modifiers(&self) -> TextModifiers {
        TextModifiers {
            control: self.native_text_modifiers.control
                || self.input.pressed(Key::ControlLeft)
                || self.input.pressed(Key::ControlRight),
            shift: self.native_text_modifiers.shift
                || self.input.pressed(Key::ShiftLeft)
                || self.input.pressed(Key::ShiftRight),
            alt: self.native_text_modifiers.alt
                || self.input.pressed(Key::AltLeft)
                || self.input.pressed(Key::AltRight),
            command: self.native_text_modifiers.command,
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
            #[cfg(any(target_os = "android", target_os = "ios"))]
            TextFieldCommand::InputDialog {
                field_id,
                text,
                multiline,
                max_length,
            } => {
                if !self.ui.settings.settings.get_bool("keyboard") && self.mobile_text_target.is_none() {
                    let mut input = TextInput {
                        text: String::from_utf16(&text)?,
                        multiline,
                        ..Default::default()
                    };
                    if max_length > 0 {
                        input.max_length = max_length as i32;
                    }
                    self.show_mobile_text_input(MobileTextTarget::Field(field_id), input);
                }
                NativeTextDispatch::Consumed
            }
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
        Ok(self.clipboard_text()?.map(|text| text.encode_utf16().collect()))
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
impl super::Application {
    fn show_mobile_text_input(&mut self, target: MobileTextTarget, input: TextInput) {
        self.mobile_text_target = Some(target);
        self.platform.request(crate::platform::PlatformRequest::TextInput(input));
    }

    pub(super) fn show_mobile_message_input(
        &mut self,
        building: BuildingRef,
    ) -> Result<(), std::string::FromUtf16Error> {
        let input = MessageConfigDialog::mobile_input(
            &building,
            &self.logic.world,
            &self.logic.units,
        )?;
        self.show_mobile_text_input(MobileTextTarget::Message(building), input);
        Ok(())
    }

    pub(super) fn mobile_text_input_result(&mut self, text: Option<String>) -> io::Result<()> {
        match self.mobile_text_target.take().unwrap() {
            MobileTextTarget::Field(field_id) => {
                let window = self.native.as_ref().unwrap().window.clone();
                window.set_ime_allowed(false);
                self.ui_input(
                    UiInput::TextField(TextFieldInput::DialogResult { field_id, text }),
                    window.as_ref(),
                );
            }
            MobileTextTarget::Menu(target) => {
                if let Some(command) = target.result(text) {
                    self.menu_command(command).map_err(|error| io::Error::other(error.to_string()))?;
                }
            }
            MobileTextTarget::Message(building) => {
                if let Some(text) = text
                    && let Some(value) = MessageConfigDialog::mobile_result(
                        &building,
                        &self.logic.world,
                        &self.logic.units,
                        text,
                    )
                {
                    self.submit_tile_configuration(building, Object::from_utf16(value))?;
                }
            }
        }
        self.sync_native_text_focus();
        self.mobile_input_result()
    }

    pub(super) fn mobile_catch_key(&self, key: Key) -> bool {
        key == Key::Back
    }

    pub(super) fn mobile_key(&mut self, key: Key, down: bool) -> io::Result<()> {
        // BaseDialog's Back handler yields to an active native prompt.
        if self.mobile_text_target.is_some() && key == Key::Back {
            return Ok(());
        }
        let window = self.native.as_ref().unwrap().window.clone();
        self.key_event(Some(key), down, false, None, window.as_ref());
        self.mobile_input_result()
    }

    pub(super) fn mobile_text(&mut self, text: &str) -> io::Result<()> {
        let window = self.native.as_ref().unwrap().window.clone();
        let modifiers = self.text_modifiers();
        let (key, event) = match text {
            "\u{8}" => (TextFieldKey::Backspace, UiInput::KeyBackspace),
            "\u{7f}" => (TextFieldKey::Delete, UiInput::KeyDelete),
            "\r" | "\n" if modifiers.shift => (TextFieldKey::Enter, UiInput::KeyShiftEnter),
            "\r" | "\n" => (TextFieldKey::Enter, UiInput::KeyEnter),
            "\t" => (TextFieldKey::Tab, UiInput::KeyTab),
            _ => {
                if !modifiers.control || modifiers.alt {
                    self.commit_text(text.to_owned(), window.as_ref());
                }
                return self.mobile_input_result();
            }
        };
        let event = if self.native_text_focus() {
            UiInput::TextField(TextFieldInput::KeyDown { key, modifiers })
        } else {
            event
        };
        self.ui_input(event, window.as_ref());
        self.mobile_input_result()
    }

    fn mobile_input_result(&self) -> io::Result<()> {
        match &self.error {
            Some(crash) => Err(io::Error::other(crash.clone())),
            None => Ok(()),
        }
    }

    pub(super) fn copy_text(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        self.platform.write_clipboard(text)?;
        Ok(())
    }

    pub(super) fn clipboard_text(&mut self) -> Result<Option<String>, Box<dyn Error>> {
        Ok(self.platform.read_clipboard()?)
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
