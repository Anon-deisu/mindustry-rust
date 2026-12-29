// Source: core/src/mindustry/input/Binding.java
use crate::arc::settings::{SettingValue, Settings};
use std::{
    cell::{Cell, Ref, RefCell},
    collections::HashSet,
    rc::Rc,
};

// Source: Arc/arc-core/src/arc/input/KeyCode.java
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Key {
    ControllerA,
    ControllerB,
    ControllerX,
    ControllerY,
    ControllerGuide,
    ControllerLBumper,
    ControllerRBumper,
    ControllerBack,
    ControllerStart,
    ControllerLStick,
    ControllerRStick,
    ControllerdPadUp,
    ControllerdPadDown,
    ControllerdPadLeft,
    ControllerdPadRight,
    ControllerLTrigger,
    ControllerRTrigger,
    ControllerLStickYAxis,
    ControllerLStickXAxis,
    ControllerRStickYAxis,
    ControllerRStickXAxis,
    MouseLeft,
    MouseRight,
    MouseMiddle,
    MouseBack,
    MouseForward,
    Scroll,
    AnyKey,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    A,
    AltLeft,
    AltRight,
    Apostrophe,
    At,
    B,
    Back,
    Backslash,
    C,
    Call,
    Camera,
    Clear,
    Comma,
    D,
    Del,
    Backspace,
    ForwardDel,
    DpadCenter,
    DpadDown,
    DpadLeft,
    DpadRight,
    DpadUp,
    Center,
    Down,
    Left,
    Right,
    Up,
    E,
    Endcall,
    Enter,
    Envelope,
    Equals,
    Explorer,
    F,
    Focus,
    G,
    Backtick,
    H,
    HeadsetHook,
    Home,
    I,
    J,
    K,
    L,
    LeftBracket,
    M,
    MediaFastForward,
    MediaNext,
    MediaPlayPause,
    MediaPrevious,
    MediaRewind,
    MediaStop,
    Menu,
    Minus,
    Mute,
    N,
    Notification,
    Num,
    O,
    P,
    Period,
    Plus,
    Pound,
    Power,
    Q,
    R,
    RightBracket,
    S,
    Search,
    Semicolon,
    ShiftLeft,
    ShiftRight,
    Slash,
    SoftLeft,
    SoftRight,
    Space,
    Star,
    Sym,
    T,
    Tab,
    U,
    Unknown,
    V,
    VolumeDown,
    VolumeUp,
    W,
    X,
    Y,
    Z,
    MetaAltLeftOn,
    MetaAltOn,
    MetaAltRightOn,
    MetaShiftLeftOn,
    MetaShiftOn,
    MetaShiftRightOn,
    MetaSymOn,
    ControlLeft,
    ControlRight,
    Escape,
    End,
    Insert,
    PageUp,
    PageDown,
    PictSymbols,
    SwitchCharset,
    ButtonCircle,
    ButtonA,
    ButtonB,
    ButtonC,
    ButtonX,
    ButtonY,
    ButtonZ,
    ButtonL1,
    ButtonR1,
    ButtonL2,
    ButtonR2,
    ButtonThumbL,
    ButtonThumbR,
    ButtonStart,
    ButtonSelect,
    ButtonMode,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    Colon,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Unset,
    Application,
    Asterisk,
    CapsLock,
    Pause,
    PrintScreen,
    ScrollLock,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyType {
    Key,
    Mouse,
    Controller,
    Scroll,
}
impl Key {
    pub const ALL: [Self; 189] = [
        Self::ControllerA,
        Self::ControllerB,
        Self::ControllerX,
        Self::ControllerY,
        Self::ControllerGuide,
        Self::ControllerLBumper,
        Self::ControllerRBumper,
        Self::ControllerBack,
        Self::ControllerStart,
        Self::ControllerLStick,
        Self::ControllerRStick,
        Self::ControllerdPadUp,
        Self::ControllerdPadDown,
        Self::ControllerdPadLeft,
        Self::ControllerdPadRight,
        Self::ControllerLTrigger,
        Self::ControllerRTrigger,
        Self::ControllerLStickYAxis,
        Self::ControllerLStickXAxis,
        Self::ControllerRStickYAxis,
        Self::ControllerRStickXAxis,
        Self::MouseLeft,
        Self::MouseRight,
        Self::MouseMiddle,
        Self::MouseBack,
        Self::MouseForward,
        Self::Scroll,
        Self::AnyKey,
        Self::Num0,
        Self::Num1,
        Self::Num2,
        Self::Num3,
        Self::Num4,
        Self::Num5,
        Self::Num6,
        Self::Num7,
        Self::Num8,
        Self::Num9,
        Self::A,
        Self::AltLeft,
        Self::AltRight,
        Self::Apostrophe,
        Self::At,
        Self::B,
        Self::Back,
        Self::Backslash,
        Self::C,
        Self::Call,
        Self::Camera,
        Self::Clear,
        Self::Comma,
        Self::D,
        Self::Del,
        Self::Backspace,
        Self::ForwardDel,
        Self::DpadCenter,
        Self::DpadDown,
        Self::DpadLeft,
        Self::DpadRight,
        Self::DpadUp,
        Self::Center,
        Self::Down,
        Self::Left,
        Self::Right,
        Self::Up,
        Self::E,
        Self::Endcall,
        Self::Enter,
        Self::Envelope,
        Self::Equals,
        Self::Explorer,
        Self::F,
        Self::Focus,
        Self::G,
        Self::Backtick,
        Self::H,
        Self::HeadsetHook,
        Self::Home,
        Self::I,
        Self::J,
        Self::K,
        Self::L,
        Self::LeftBracket,
        Self::M,
        Self::MediaFastForward,
        Self::MediaNext,
        Self::MediaPlayPause,
        Self::MediaPrevious,
        Self::MediaRewind,
        Self::MediaStop,
        Self::Menu,
        Self::Minus,
        Self::Mute,
        Self::N,
        Self::Notification,
        Self::Num,
        Self::O,
        Self::P,
        Self::Period,
        Self::Plus,
        Self::Pound,
        Self::Power,
        Self::Q,
        Self::R,
        Self::RightBracket,
        Self::S,
        Self::Search,
        Self::Semicolon,
        Self::ShiftLeft,
        Self::ShiftRight,
        Self::Slash,
        Self::SoftLeft,
        Self::SoftRight,
        Self::Space,
        Self::Star,
        Self::Sym,
        Self::T,
        Self::Tab,
        Self::U,
        Self::Unknown,
        Self::V,
        Self::VolumeDown,
        Self::VolumeUp,
        Self::W,
        Self::X,
        Self::Y,
        Self::Z,
        Self::MetaAltLeftOn,
        Self::MetaAltOn,
        Self::MetaAltRightOn,
        Self::MetaShiftLeftOn,
        Self::MetaShiftOn,
        Self::MetaShiftRightOn,
        Self::MetaSymOn,
        Self::ControlLeft,
        Self::ControlRight,
        Self::Escape,
        Self::End,
        Self::Insert,
        Self::PageUp,
        Self::PageDown,
        Self::PictSymbols,
        Self::SwitchCharset,
        Self::ButtonCircle,
        Self::ButtonA,
        Self::ButtonB,
        Self::ButtonC,
        Self::ButtonX,
        Self::ButtonY,
        Self::ButtonZ,
        Self::ButtonL1,
        Self::ButtonR1,
        Self::ButtonL2,
        Self::ButtonR2,
        Self::ButtonThumbL,
        Self::ButtonThumbR,
        Self::ButtonStart,
        Self::ButtonSelect,
        Self::ButtonMode,
        Self::Numpad0,
        Self::Numpad1,
        Self::Numpad2,
        Self::Numpad3,
        Self::Numpad4,
        Self::Numpad5,
        Self::Numpad6,
        Self::Numpad7,
        Self::Numpad8,
        Self::Numpad9,
        Self::Colon,
        Self::F1,
        Self::F2,
        Self::F3,
        Self::F4,
        Self::F5,
        Self::F6,
        Self::F7,
        Self::F8,
        Self::F9,
        Self::F10,
        Self::F11,
        Self::F12,
        Self::Unset,
        Self::Application,
        Self::Asterisk,
        Self::CapsLock,
        Self::Pause,
        Self::PrintScreen,
        Self::ScrollLock,
    ];
    pub fn ordinal(self) -> i32 {
        self as i32
    }
    pub fn by_ordinal(id: i32) -> std::io::Result<Self> {
        Self::ALL.get(id as usize).copied().ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Invalid key code: {id}"),
            )
        })
    }
    // Source: Arc/backends/backend-sdl3/src/arc/backend/sdl/SdlInput.java (getKeyName)
    // Source: Arc/backends/backend-sdl3/src/arc/backend/sdl/SdlScanmap.java
    // SDL uses the first matching physical scancode, not the typed character.
    // Shared keypad keys therefore keep the main keyboard's names.
    pub fn display_name(self) -> &'static str {
        if cfg!(any(target_os = "android", target_os = "ios")) {
            return self.value();
        }
        match self {
            Self::Enter => "Return",
            Self::Backspace => "Backspace",
            Self::CapsLock => "CapsLock",
            Self::PrintScreen => "PrintScreen",
            Self::ScrollLock => "ScrollLock",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Asterisk => "Keypad *",
            Self::Plus => "Keypad +",
            Self::Colon => "Keypad :",
            Self::At => "Keypad @",
            Self::ControlLeft => "Left Ctrl",
            Self::ControlRight => "Right Ctrl",
            Self::ShiftLeft => "Left Shift",
            Self::ShiftRight => "Right Shift",
            Self::AltLeft => "Left Alt",
            Self::AltRight => "Right Alt",
            Self::Sym => "Left GUI",
            _ => self.value(),
        }
    }

    /// KeyCode.value is the enum literal, independent of the display backend.
    pub fn value(self) -> &'static str {
        match self {
            Self::ControllerA => "A",
            Self::ControllerB => "B",
            Self::ControllerX => "X",
            Self::ControllerY => "Y",
            Self::ControllerGuide => "Guide",
            Self::ControllerLBumper => "L Bumper",
            Self::ControllerRBumper => "R Bumper",
            Self::ControllerBack => "Back",
            Self::ControllerStart => "Start",
            Self::ControllerLStick => "L Stick",
            Self::ControllerRStick => "R Stick",
            Self::ControllerdPadUp => "D-Pad Up",
            Self::ControllerdPadDown => "D-Pad Down",
            Self::ControllerdPadLeft => "D-Pad Left",
            Self::ControllerdPadRight => "D-Pad Right",
            Self::ControllerLTrigger => "L Trigger",
            Self::ControllerRTrigger => "R Trigger",
            Self::ControllerLStickYAxis => "L Stick Y Axis",
            Self::ControllerLStickXAxis => "L Stick X Axis",
            Self::ControllerRStickYAxis => "R Stick Y Axis",
            Self::ControllerRStickXAxis => "R Stick X Axis",
            Self::MouseLeft => "Mouse Left",
            Self::MouseRight => "Mouse Right",
            Self::MouseMiddle => "Mouse Middle",
            Self::MouseBack => "Mouse Back",
            Self::MouseForward => "Mouse Forward",
            Self::Scroll => "Scrollwheel",
            Self::AnyKey => "Any Key",
            Self::Num0 => "0",
            Self::Num1 => "1",
            Self::Num2 => "2",
            Self::Num3 => "3",
            Self::Num4 => "4",
            Self::Num5 => "5",
            Self::Num6 => "6",
            Self::Num7 => "7",
            Self::Num8 => "8",
            Self::Num9 => "9",
            Self::A => "A",
            Self::AltLeft => "L-Alt",
            Self::AltRight => "R-Alt",
            Self::Apostrophe => "'",
            Self::At => "@",
            Self::B => "B",
            Self::Back => "Back",
            Self::Backslash => "\\",
            Self::C => "C",
            Self::Call => "Call",
            Self::Camera => "Camera",
            Self::Clear => "Clear",
            Self::Comma => ",",
            Self::D => "D",
            Self::Del => "Delete",
            Self::Backspace => "Delete",
            Self::ForwardDel => "Forward Delete",
            Self::DpadCenter => "Center",
            Self::DpadDown => "Down",
            Self::DpadLeft => "Left",
            Self::DpadRight => "Right",
            Self::DpadUp => "Up",
            Self::Center => "Center",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Up => "Up",
            Self::E => "E",
            Self::Endcall => "End Call",
            Self::Enter => "Enter",
            Self::Envelope => "Envelope",
            Self::Equals => "=",
            Self::Explorer => "Explorer",
            Self::F => "F",
            Self::Focus => "Focus",
            Self::G => "G",
            Self::Backtick => "`",
            Self::H => "H",
            Self::HeadsetHook => "Headset Hook",
            Self::Home => "Home",
            Self::I => "I",
            Self::J => "J",
            Self::K => "K",
            Self::L => "L",
            Self::LeftBracket => "[",
            Self::M => "M",
            Self::MediaFastForward => "Fast Forward",
            Self::MediaNext => "Next Media",
            Self::MediaPlayPause => "Play/Pause",
            Self::MediaPrevious => "Prev Media",
            Self::MediaRewind => "Rewind",
            Self::MediaStop => "Stop Media",
            Self::Menu => "Menu",
            Self::Minus => "-",
            Self::Mute => "Mute",
            Self::N => "N",
            Self::Notification => "Notification",
            Self::Num => "Num",
            Self::O => "O",
            Self::P => "P",
            Self::Period => ".",
            Self::Plus => "Plus",
            Self::Pound => "#",
            Self::Power => "Power",
            Self::Q => "Q",
            Self::R => "R",
            Self::RightBracket => "]",
            Self::S => "S",
            Self::Search => "Search",
            Self::Semicolon => ";",
            Self::ShiftLeft => "L-Shift",
            Self::ShiftRight => "R-Shift",
            Self::Slash => "/",
            Self::SoftLeft => "Soft Left",
            Self::SoftRight => "Soft Right",
            Self::Space => "Space",
            Self::Star => "*",
            Self::Sym => "SYM",
            Self::T => "T",
            Self::Tab => "Tab",
            Self::U => "U",
            Self::Unknown => "Unknown",
            Self::V => "V",
            Self::VolumeDown => "Volume Down",
            Self::VolumeUp => "Volume Up",
            Self::W => "W",
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::MetaAltLeftOn => "9",
            Self::MetaAltOn => "Soft Right",
            Self::MetaAltRightOn => "D",
            Self::MetaShiftLeftOn => "Explorer",
            Self::MetaShiftOn => "Soft Left",
            Self::MetaShiftRightOn => "null",
            Self::MetaSymOn => "Back",
            Self::ControlLeft => "L-Ctrl",
            Self::ControlRight => "R-Ctrl",
            Self::Escape => "Escape",
            Self::End => "End",
            Self::Insert => "Insert",
            Self::PageUp => "Page Up",
            Self::PageDown => "Page Down",
            Self::PictSymbols => "PICTSYMBOLS",
            Self::SwitchCharset => "switchCharset",
            Self::ButtonCircle => "F12",
            Self::ButtonA => "A Button",
            Self::ButtonB => "B Button",
            Self::ButtonC => "C Button",
            Self::ButtonX => "X Button",
            Self::ButtonY => "Y Button",
            Self::ButtonZ => "Z Button",
            Self::ButtonL1 => "L1 Button",
            Self::ButtonR1 => "R1 Button",
            Self::ButtonL2 => "L2 Button",
            Self::ButtonR2 => "R2 Button",
            Self::ButtonThumbL => "Left Thumb",
            Self::ButtonThumbR => "Right Thumb",
            Self::ButtonStart => "Start",
            Self::ButtonSelect => "Select",
            Self::ButtonMode => "Button Mode",
            Self::Numpad0 => "Numpad 0",
            Self::Numpad1 => "Numpad 1",
            Self::Numpad2 => "Numpad 2",
            Self::Numpad3 => "Numpad 3",
            Self::Numpad4 => "Numpad 4",
            Self::Numpad5 => "Numpad 5",
            Self::Numpad6 => "Numpad 6",
            Self::Numpad7 => "Numpad 7",
            Self::Numpad8 => "Numpad 8",
            Self::Numpad9 => "Numpad 9",
            Self::Colon => ":",
            Self::F1 => "F1",
            Self::F2 => "F2",
            Self::F3 => "F3",
            Self::F4 => "F4",
            Self::F5 => "F5",
            Self::F6 => "F6",
            Self::F7 => "F7",
            Self::F8 => "F8",
            Self::F9 => "F9",
            Self::F10 => "F10",
            Self::F11 => "F11",
            Self::F12 => "F12",
            Self::Unset => "Unset",
            Self::Application => "Application",
            Self::Asterisk => "*",
            Self::CapsLock => "Caps Lock",
            Self::Pause => "Pause",
            Self::PrintScreen => "Print Screen",
            Self::ScrollLock => "Scroll Lock",
        }
    }
    pub fn is_axis(self) -> bool {
        matches!(
            self,
            Self::ControllerLTrigger
                | Self::ControllerRTrigger
                | Self::ControllerLStickYAxis
                | Self::ControllerLStickXAxis
                | Self::ControllerRStickYAxis
                | Self::ControllerRStickXAxis
                | Self::Scroll
        )
    }
    pub fn key_type(self) -> KeyType {
        match self {
            Self::ControllerA => KeyType::Controller,
            Self::ControllerB => KeyType::Controller,
            Self::ControllerX => KeyType::Controller,
            Self::ControllerY => KeyType::Controller,
            Self::ControllerGuide => KeyType::Controller,
            Self::ControllerLBumper => KeyType::Controller,
            Self::ControllerRBumper => KeyType::Controller,
            Self::ControllerBack => KeyType::Controller,
            Self::ControllerStart => KeyType::Controller,
            Self::ControllerLStick => KeyType::Controller,
            Self::ControllerRStick => KeyType::Controller,
            Self::ControllerdPadUp => KeyType::Controller,
            Self::ControllerdPadDown => KeyType::Controller,
            Self::ControllerdPadLeft => KeyType::Controller,
            Self::ControllerdPadRight => KeyType::Controller,
            Self::ControllerLTrigger => KeyType::Controller,
            Self::ControllerRTrigger => KeyType::Controller,
            Self::ControllerLStickYAxis => KeyType::Controller,
            Self::ControllerLStickXAxis => KeyType::Controller,
            Self::ControllerRStickYAxis => KeyType::Controller,
            Self::ControllerRStickXAxis => KeyType::Controller,
            Self::MouseLeft => KeyType::Mouse,
            Self::MouseRight => KeyType::Mouse,
            Self::MouseMiddle => KeyType::Mouse,
            Self::MouseBack => KeyType::Mouse,
            Self::MouseForward => KeyType::Mouse,
            Self::Scroll => KeyType::Scroll,
            Self::AnyKey => KeyType::Key,
            Self::Num0 => KeyType::Key,
            Self::Num1 => KeyType::Key,
            Self::Num2 => KeyType::Key,
            Self::Num3 => KeyType::Key,
            Self::Num4 => KeyType::Key,
            Self::Num5 => KeyType::Key,
            Self::Num6 => KeyType::Key,
            Self::Num7 => KeyType::Key,
            Self::Num8 => KeyType::Key,
            Self::Num9 => KeyType::Key,
            Self::A => KeyType::Key,
            Self::AltLeft => KeyType::Key,
            Self::AltRight => KeyType::Key,
            Self::Apostrophe => KeyType::Key,
            Self::At => KeyType::Key,
            Self::B => KeyType::Key,
            Self::Back => KeyType::Key,
            Self::Backslash => KeyType::Key,
            Self::C => KeyType::Key,
            Self::Call => KeyType::Key,
            Self::Camera => KeyType::Key,
            Self::Clear => KeyType::Key,
            Self::Comma => KeyType::Key,
            Self::D => KeyType::Key,
            Self::Del => KeyType::Key,
            Self::Backspace => KeyType::Key,
            Self::ForwardDel => KeyType::Key,
            Self::DpadCenter => KeyType::Key,
            Self::DpadDown => KeyType::Key,
            Self::DpadLeft => KeyType::Key,
            Self::DpadRight => KeyType::Key,
            Self::DpadUp => KeyType::Key,
            Self::Center => KeyType::Key,
            Self::Down => KeyType::Key,
            Self::Left => KeyType::Key,
            Self::Right => KeyType::Key,
            Self::Up => KeyType::Key,
            Self::E => KeyType::Key,
            Self::Endcall => KeyType::Key,
            Self::Enter => KeyType::Key,
            Self::Envelope => KeyType::Key,
            Self::Equals => KeyType::Key,
            Self::Explorer => KeyType::Key,
            Self::F => KeyType::Key,
            Self::Focus => KeyType::Key,
            Self::G => KeyType::Key,
            Self::Backtick => KeyType::Key,
            Self::H => KeyType::Key,
            Self::HeadsetHook => KeyType::Key,
            Self::Home => KeyType::Key,
            Self::I => KeyType::Key,
            Self::J => KeyType::Key,
            Self::K => KeyType::Key,
            Self::L => KeyType::Key,
            Self::LeftBracket => KeyType::Key,
            Self::M => KeyType::Key,
            Self::MediaFastForward => KeyType::Key,
            Self::MediaNext => KeyType::Key,
            Self::MediaPlayPause => KeyType::Key,
            Self::MediaPrevious => KeyType::Key,
            Self::MediaRewind => KeyType::Key,
            Self::MediaStop => KeyType::Key,
            Self::Menu => KeyType::Key,
            Self::Minus => KeyType::Key,
            Self::Mute => KeyType::Key,
            Self::N => KeyType::Key,
            Self::Notification => KeyType::Key,
            Self::Num => KeyType::Key,
            Self::O => KeyType::Key,
            Self::P => KeyType::Key,
            Self::Period => KeyType::Key,
            Self::Plus => KeyType::Key,
            Self::Pound => KeyType::Key,
            Self::Power => KeyType::Key,
            Self::Q => KeyType::Key,
            Self::R => KeyType::Key,
            Self::RightBracket => KeyType::Key,
            Self::S => KeyType::Key,
            Self::Search => KeyType::Key,
            Self::Semicolon => KeyType::Key,
            Self::ShiftLeft => KeyType::Key,
            Self::ShiftRight => KeyType::Key,
            Self::Slash => KeyType::Key,
            Self::SoftLeft => KeyType::Key,
            Self::SoftRight => KeyType::Key,
            Self::Space => KeyType::Key,
            Self::Star => KeyType::Key,
            Self::Sym => KeyType::Key,
            Self::T => KeyType::Key,
            Self::Tab => KeyType::Key,
            Self::U => KeyType::Key,
            Self::Unknown => KeyType::Key,
            Self::V => KeyType::Key,
            Self::VolumeDown => KeyType::Key,
            Self::VolumeUp => KeyType::Key,
            Self::W => KeyType::Key,
            Self::X => KeyType::Key,
            Self::Y => KeyType::Key,
            Self::Z => KeyType::Key,
            Self::MetaAltLeftOn => KeyType::Key,
            Self::MetaAltOn => KeyType::Key,
            Self::MetaAltRightOn => KeyType::Key,
            Self::MetaShiftLeftOn => KeyType::Key,
            Self::MetaShiftOn => KeyType::Key,
            Self::MetaShiftRightOn => KeyType::Key,
            Self::MetaSymOn => KeyType::Key,
            Self::ControlLeft => KeyType::Key,
            Self::ControlRight => KeyType::Key,
            Self::Escape => KeyType::Key,
            Self::End => KeyType::Key,
            Self::Insert => KeyType::Key,
            Self::PageUp => KeyType::Key,
            Self::PageDown => KeyType::Key,
            Self::PictSymbols => KeyType::Key,
            Self::SwitchCharset => KeyType::Key,
            Self::ButtonCircle => KeyType::Key,
            Self::ButtonA => KeyType::Key,
            Self::ButtonB => KeyType::Key,
            Self::ButtonC => KeyType::Key,
            Self::ButtonX => KeyType::Key,
            Self::ButtonY => KeyType::Key,
            Self::ButtonZ => KeyType::Key,
            Self::ButtonL1 => KeyType::Key,
            Self::ButtonR1 => KeyType::Key,
            Self::ButtonL2 => KeyType::Key,
            Self::ButtonR2 => KeyType::Key,
            Self::ButtonThumbL => KeyType::Key,
            Self::ButtonThumbR => KeyType::Key,
            Self::ButtonStart => KeyType::Key,
            Self::ButtonSelect => KeyType::Key,
            Self::ButtonMode => KeyType::Key,
            Self::Numpad0 => KeyType::Key,
            Self::Numpad1 => KeyType::Key,
            Self::Numpad2 => KeyType::Key,
            Self::Numpad3 => KeyType::Key,
            Self::Numpad4 => KeyType::Key,
            Self::Numpad5 => KeyType::Key,
            Self::Numpad6 => KeyType::Key,
            Self::Numpad7 => KeyType::Key,
            Self::Numpad8 => KeyType::Key,
            Self::Numpad9 => KeyType::Key,
            Self::Colon => KeyType::Key,
            Self::F1 => KeyType::Key,
            Self::F2 => KeyType::Key,
            Self::F3 => KeyType::Key,
            Self::F4 => KeyType::Key,
            Self::F5 => KeyType::Key,
            Self::F6 => KeyType::Key,
            Self::F7 => KeyType::Key,
            Self::F8 => KeyType::Key,
            Self::F9 => KeyType::Key,
            Self::F10 => KeyType::Key,
            Self::F11 => KeyType::Key,
            Self::F12 => KeyType::Key,
            Self::Unset => KeyType::Key,
            Self::Application => KeyType::Key,
            Self::Asterisk => KeyType::Key,
            Self::CapsLock => KeyType::Key,
            Self::Pause => KeyType::Key,
            Self::PrintScreen => KeyType::Key,
            Self::ScrollLock => KeyType::Key,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingValue {
    Key(Key),
    Axis(Key, Key),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Binding {
    MoveX,
    MoveY,
    MouseMove,
    Pan,
    Boost,
    Respawn,
    Control,
    Select,
    Deselect,
    BreakBlock,
    PickupCargo,
    DropCargo,
    ClearBuilding,
    PauseBuilding,
    Rotate,
    RotatePlaced,
    DiagonalPlacement,
    Pick,
    Ping,
    RebuildSelect,
    SchematicSelect,
    SchematicFlipX,
    SchematicFlipY,
    SchematicMenu,
    CommandMode,
    CommandQueue,
    CreateControlGroup,
    SelectAllUnits,
    SelectAllUnitFactories,
    SelectAllUnitTransport,
    SelectAcrossScreen,
    CancelOrders,
    UnitStanceHoldFire,
    UnitStancePursueTarget,
    UnitStancePatrol,
    UnitStanceRam,
    UnitStanceBoost,
    UnitStanceHoldPosition,
    UnitCommandMove,
    UnitCommandRepair,
    UnitCommandRebuild,
    UnitCommandAssist,
    UnitCommandMine,
    UnitCommandEnterPayload,
    UnitCommandLoadUnits,
    UnitCommandLoadBlocks,
    UnitCommandUnloadPayload,
    UnitCommandLoopPayload,
    CategoryPrev,
    CategoryNext,
    BlockSelectLeft,
    BlockSelectRight,
    BlockSelectUp,
    BlockSelectDown,
    BlockSelect01,
    BlockSelect02,
    BlockSelect03,
    BlockSelect04,
    BlockSelect05,
    BlockSelect06,
    BlockSelect07,
    BlockSelect08,
    BlockSelect09,
    BlockSelect10,
    Zoom,
    DetachCamera,
    TeleportCursor,
    Menu,
    Fullscreen,
    Pause,
    SkipWave,
    Minimap,
    Research,
    PlanetMap,
    BlockInfo,
    ToggleMenus,
    Screenshot,
    TogglePowerLines,
    ToggleBlockStatus,
    PlayerList,
    Chat,
    ChatHistoryPrev,
    ChatHistoryNext,
    ChatScroll,
    ChatMode,
    Console,
    DebugHitboxes,
    PerformanceMetrics,
}
impl From<Binding> for usize {
    fn from(binding: Binding) -> Self {
        binding as usize
    }
}
impl Binding {
    pub fn is_axis(self) -> bool {
        matches!(
            self,
            Self::MoveX | Self::MoveY | Self::Rotate | Self::Zoom | Self::ChatScroll
        )
    }
    pub const ALL: [Self; 88] = [
        Self::MoveX,
        Self::MoveY,
        Self::MouseMove,
        Self::Pan,
        Self::Boost,
        Self::Respawn,
        Self::Control,
        Self::Select,
        Self::Deselect,
        Self::BreakBlock,
        Self::PickupCargo,
        Self::DropCargo,
        Self::ClearBuilding,
        Self::PauseBuilding,
        Self::Rotate,
        Self::RotatePlaced,
        Self::DiagonalPlacement,
        Self::Pick,
        Self::Ping,
        Self::RebuildSelect,
        Self::SchematicSelect,
        Self::SchematicFlipX,
        Self::SchematicFlipY,
        Self::SchematicMenu,
        Self::CommandMode,
        Self::CommandQueue,
        Self::CreateControlGroup,
        Self::SelectAllUnits,
        Self::SelectAllUnitFactories,
        Self::SelectAllUnitTransport,
        Self::SelectAcrossScreen,
        Self::CancelOrders,
        Self::UnitStanceHoldFire,
        Self::UnitStancePursueTarget,
        Self::UnitStancePatrol,
        Self::UnitStanceRam,
        Self::UnitStanceBoost,
        Self::UnitStanceHoldPosition,
        Self::UnitCommandMove,
        Self::UnitCommandRepair,
        Self::UnitCommandRebuild,
        Self::UnitCommandAssist,
        Self::UnitCommandMine,
        Self::UnitCommandEnterPayload,
        Self::UnitCommandLoadUnits,
        Self::UnitCommandLoadBlocks,
        Self::UnitCommandUnloadPayload,
        Self::UnitCommandLoopPayload,
        Self::CategoryPrev,
        Self::CategoryNext,
        Self::BlockSelectLeft,
        Self::BlockSelectRight,
        Self::BlockSelectUp,
        Self::BlockSelectDown,
        Self::BlockSelect01,
        Self::BlockSelect02,
        Self::BlockSelect03,
        Self::BlockSelect04,
        Self::BlockSelect05,
        Self::BlockSelect06,
        Self::BlockSelect07,
        Self::BlockSelect08,
        Self::BlockSelect09,
        Self::BlockSelect10,
        Self::Zoom,
        Self::DetachCamera,
        Self::TeleportCursor,
        Self::Menu,
        Self::Fullscreen,
        Self::Pause,
        Self::SkipWave,
        Self::Minimap,
        Self::Research,
        Self::PlanetMap,
        Self::BlockInfo,
        Self::ToggleMenus,
        Self::Screenshot,
        Self::TogglePowerLines,
        Self::ToggleBlockStatus,
        Self::PlayerList,
        Self::Chat,
        Self::ChatHistoryPrev,
        Self::ChatHistoryNext,
        Self::ChatScroll,
        Self::ChatMode,
        Self::Console,
        Self::DebugHitboxes,
        Self::PerformanceMetrics,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::MoveX => "move_x",
            Self::MoveY => "move_y",
            Self::MouseMove => "mouse_move",
            Self::Pan => "pan",
            Self::Boost => "boost",
            Self::Respawn => "respawn",
            Self::Control => "control",
            Self::Select => "select",
            Self::Deselect => "deselect",
            Self::BreakBlock => "break_block",
            Self::PickupCargo => "pickupCargo",
            Self::DropCargo => "dropCargo",
            Self::ClearBuilding => "clear_building",
            Self::PauseBuilding => "pause_building",
            Self::Rotate => "rotate",
            Self::RotatePlaced => "rotateplaced",
            Self::DiagonalPlacement => "diagonal_placement",
            Self::Pick => "pick",
            Self::Ping => "ping",
            Self::RebuildSelect => "rebuild_select",
            Self::SchematicSelect => "schematic_select",
            Self::SchematicFlipX => "schematic_flip_x",
            Self::SchematicFlipY => "schematic_flip_y",
            Self::SchematicMenu => "schematic_menu",
            Self::CommandMode => "command_mode",
            Self::CommandQueue => "command_queue",
            Self::CreateControlGroup => "create_control_group",
            Self::SelectAllUnits => "select_all_units",
            Self::SelectAllUnitFactories => "select_all_unit_factories",
            Self::SelectAllUnitTransport => "select_all_unit_transport",
            Self::SelectAcrossScreen => "select_across_screen",
            Self::CancelOrders => "cancel_orders",
            Self::UnitStanceHoldFire => "unit_stance_hold_fire",
            Self::UnitStancePursueTarget => "unit_stance_pursue_target",
            Self::UnitStancePatrol => "unit_stance_patrol",
            Self::UnitStanceRam => "unit_stance_ram",
            Self::UnitStanceBoost => "unit_stance_boost",
            Self::UnitStanceHoldPosition => "unit_stance_hold_position",
            Self::UnitCommandMove => "unit_command_move",
            Self::UnitCommandRepair => "unit_command_repair",
            Self::UnitCommandRebuild => "unit_command_rebuild",
            Self::UnitCommandAssist => "unit_command_assist",
            Self::UnitCommandMine => "unit_command_mine",
            Self::UnitCommandEnterPayload => "unit_command_enter_payload",
            Self::UnitCommandLoadUnits => "unit_command_load_units",
            Self::UnitCommandLoadBlocks => "unit_command_load_blocks",
            Self::UnitCommandUnloadPayload => "unit_command_unload_payload",
            Self::UnitCommandLoopPayload => "unit_command_loop_payload",
            Self::CategoryPrev => "category_prev",
            Self::CategoryNext => "category_next",
            Self::BlockSelectLeft => "block_select_left",
            Self::BlockSelectRight => "block_select_right",
            Self::BlockSelectUp => "block_select_up",
            Self::BlockSelectDown => "block_select_down",
            Self::BlockSelect01 => "block_select_01",
            Self::BlockSelect02 => "block_select_02",
            Self::BlockSelect03 => "block_select_03",
            Self::BlockSelect04 => "block_select_04",
            Self::BlockSelect05 => "block_select_05",
            Self::BlockSelect06 => "block_select_06",
            Self::BlockSelect07 => "block_select_07",
            Self::BlockSelect08 => "block_select_08",
            Self::BlockSelect09 => "block_select_09",
            Self::BlockSelect10 => "block_select_10",
            Self::Zoom => "zoom",
            Self::DetachCamera => "detach_camera",
            Self::TeleportCursor => "teleport_cursor",
            Self::Menu => "menu",
            Self::Fullscreen => "fullscreen",
            Self::Pause => "pause",
            Self::SkipWave => "skip_wave",
            Self::Minimap => "minimap",
            Self::Research => "research",
            Self::PlanetMap => "planet_map",
            Self::BlockInfo => "block_info",
            Self::ToggleMenus => "toggle_menus",
            Self::Screenshot => "screenshot",
            Self::TogglePowerLines => "toggle_power_lines",
            Self::ToggleBlockStatus => "toggle_block_status",
            Self::PlayerList => "player_list",
            Self::Chat => "chat",
            Self::ChatHistoryPrev => "chat_history_prev",
            Self::ChatHistoryNext => "chat_history_next",
            Self::ChatScroll => "chat_scroll",
            Self::ChatMode => "chat_mode",
            Self::Console => "console",
            Self::DebugHitboxes => "debug_hitboxes",
            Self::PerformanceMetrics => "performance_metrics",
        }
    }
    pub fn category(self) -> Option<&'static str> {
        match self {
            Self::MoveX => Some("general"),
            Self::CommandMode => Some("command"),
            Self::CategoryPrev => Some("blocks"),
            Self::Zoom => Some("view"),
            Self::PlayerList => Some("multiplayer"),
            _ => None,
        }
    }
    pub fn default_value(self, android: bool) -> BindingValue {
        match self {
            Self::MoveX => BindingValue::Axis(Key::A, Key::D),
            Self::MoveY => BindingValue::Axis(Key::S, Key::W),
            Self::MouseMove => BindingValue::Key(Key::MouseBack),
            Self::Pan => BindingValue::Key(Key::MouseForward),
            Self::Boost => BindingValue::Key(Key::ShiftLeft),
            Self::Respawn => BindingValue::Key(Key::V),
            Self::Control => BindingValue::Key(Key::ControlLeft),
            Self::Select => BindingValue::Key(Key::MouseLeft),
            Self::Deselect => BindingValue::Key(Key::MouseRight),
            Self::BreakBlock => BindingValue::Key(Key::MouseRight),
            Self::PickupCargo => BindingValue::Key(Key::LeftBracket),
            Self::DropCargo => BindingValue::Key(Key::RightBracket),
            Self::ClearBuilding => BindingValue::Key(Key::Q),
            Self::PauseBuilding => BindingValue::Key(Key::E),
            Self::Rotate => BindingValue::Key(Key::Scroll),
            Self::RotatePlaced => BindingValue::Key(Key::R),
            Self::DiagonalPlacement => BindingValue::Key(Key::ControlLeft),
            Self::Pick => BindingValue::Key(Key::MouseMiddle),
            Self::Ping => BindingValue::Key(Key::P),
            Self::RebuildSelect => BindingValue::Key(Key::B),
            Self::SchematicSelect => BindingValue::Key(Key::F),
            Self::SchematicFlipX => BindingValue::Key(Key::Z),
            Self::SchematicFlipY => BindingValue::Key(Key::X),
            Self::SchematicMenu => BindingValue::Key(Key::T),
            Self::CommandMode => BindingValue::Key(Key::ShiftLeft),
            Self::CommandQueue => BindingValue::Key(Key::MouseMiddle),
            Self::CreateControlGroup => BindingValue::Key(Key::ControlLeft),
            Self::SelectAllUnits => BindingValue::Key(Key::G),
            Self::SelectAllUnitFactories => BindingValue::Key(Key::H),
            Self::SelectAllUnitTransport => BindingValue::Key(Key::Unset),
            Self::SelectAcrossScreen => BindingValue::Key(Key::AltLeft),
            Self::CancelOrders => BindingValue::Key(Key::Unset),
            Self::UnitStanceHoldFire => BindingValue::Key(Key::Unset),
            Self::UnitStancePursueTarget => BindingValue::Key(Key::Unset),
            Self::UnitStancePatrol => BindingValue::Key(Key::Unset),
            Self::UnitStanceRam => BindingValue::Key(Key::Unset),
            Self::UnitStanceBoost => BindingValue::Key(Key::Unset),
            Self::UnitStanceHoldPosition => BindingValue::Key(Key::Unset),
            Self::UnitCommandMove => BindingValue::Key(Key::Unset),
            Self::UnitCommandRepair => BindingValue::Key(Key::Unset),
            Self::UnitCommandRebuild => BindingValue::Key(Key::Unset),
            Self::UnitCommandAssist => BindingValue::Key(Key::Unset),
            Self::UnitCommandMine => BindingValue::Key(Key::Unset),
            Self::UnitCommandEnterPayload => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoadUnits => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoadBlocks => BindingValue::Key(Key::Unset),
            Self::UnitCommandUnloadPayload => BindingValue::Key(Key::Unset),
            Self::UnitCommandLoopPayload => BindingValue::Key(Key::Unset),
            Self::CategoryPrev => BindingValue::Key(Key::Comma),
            Self::CategoryNext => BindingValue::Key(Key::Period),
            Self::BlockSelectLeft => BindingValue::Key(Key::Left),
            Self::BlockSelectRight => BindingValue::Key(Key::Right),
            Self::BlockSelectUp => BindingValue::Key(Key::Up),
            Self::BlockSelectDown => BindingValue::Key(Key::Down),
            Self::BlockSelect01 => BindingValue::Key(Key::Num1),
            Self::BlockSelect02 => BindingValue::Key(Key::Num2),
            Self::BlockSelect03 => BindingValue::Key(Key::Num3),
            Self::BlockSelect04 => BindingValue::Key(Key::Num4),
            Self::BlockSelect05 => BindingValue::Key(Key::Num5),
            Self::BlockSelect06 => BindingValue::Key(Key::Num6),
            Self::BlockSelect07 => BindingValue::Key(Key::Num7),
            Self::BlockSelect08 => BindingValue::Key(Key::Num8),
            Self::BlockSelect09 => BindingValue::Key(Key::Num9),
            Self::BlockSelect10 => BindingValue::Key(Key::Num0),
            Self::Zoom => BindingValue::Key(Key::Scroll),
            Self::DetachCamera => BindingValue::Key(Key::Unset),
            Self::TeleportCursor => BindingValue::Key(Key::Unset),
            Self::Menu => BindingValue::Key(if android { Key::Back } else { Key::Escape }),
            Self::Fullscreen => BindingValue::Key(Key::F11),
            Self::Pause => BindingValue::Key(Key::Space),
            Self::SkipWave => BindingValue::Key(Key::Unset),
            Self::Minimap => BindingValue::Key(Key::M),
            Self::Research => BindingValue::Key(Key::J),
            Self::PlanetMap => BindingValue::Key(Key::N),
            Self::BlockInfo => BindingValue::Key(Key::F1),
            Self::ToggleMenus => BindingValue::Key(Key::C),
            Self::Screenshot => BindingValue::Key(Key::F12),
            Self::TogglePowerLines => BindingValue::Key(Key::F5),
            Self::ToggleBlockStatus => BindingValue::Key(Key::F6),
            Self::PlayerList => BindingValue::Key(Key::Tab),
            Self::Chat => BindingValue::Key(Key::Enter),
            Self::ChatHistoryPrev => BindingValue::Key(Key::Up),
            Self::ChatHistoryNext => BindingValue::Key(Key::Down),
            Self::ChatScroll => BindingValue::Key(Key::Scroll),
            Self::ChatMode => BindingValue::Key(Key::Tab),
            Self::Console => BindingValue::Key(Key::F8),
            Self::DebugHitboxes => BindingValue::Key(Key::Unset),
            Self::PerformanceMetrics => BindingValue::Key(Key::Unset),
        }
    }
}

// Source: Arc/arc-core/src/arc/input/KeyBind.java
pub struct KeyBind {
    pub name: String,
    pub category: Option<String>,
    pub default_value: BindingValue,
    // new Axis(scroll) and a bare KeyCode.scroll are different defaults.
    pub axis: bool,
    value: Cell<BindingValue>,
    pending_reset: Cell<Option<bool>>,
}

impl KeyBind {
    fn new(name: String, category: Option<String>, default_value: BindingValue, axis: bool) -> Self {
        Self {
            name,
            category,
            default_value,
            axis,
            value: Cell::new(default_value),
            pending_reset: Cell::new(None),
        }
    }
    pub fn value(&self) -> BindingValue {
        self.value.get()
    }
    pub fn is_default(&self) -> bool {
        self.value() == self.default_value
    }
    /// Assigning value or calling unset does not write Arc settings until save().
    pub fn set_value(&self, value: BindingValue) {
        self.value.set(value);
    }
    pub fn load(&self, settings: &Settings) -> std::io::Result<()> {
        let key = format!("keybind-default-keyboard-{}", self.name);
        if settings.get_bool_or(&format!("{key}-single"), true) {
            let ordinal = settings.get_int_or(&format!("{key}-key"), -1);
            if ordinal >= 0 {
                self.set_value(BindingValue::Key(Key::by_ordinal(ordinal)?));
            }
        } else {
            let min = Key::by_ordinal(
                settings.get_int_or(&format!("{key}-min"), Key::Unset.ordinal()),
            )?;
            let max = Key::by_ordinal(
                settings.get_int_or(&format!("{key}-max"), Key::Unset.ordinal()),
            )?;
            if min != Key::Unset && max != Key::Unset {
                self.set_value(BindingValue::Axis(min, max));
            }
        }
        Ok(())
    }
    pub fn save(&self, settings: &mut Settings) {
        let key = format!("keybind-default-keyboard-{}", self.name);
        match self.value() {
            BindingValue::Key(value) => {
                settings.put(format!("{key}-single"), SettingValue::Bool(true));
                settings.put(format!("{key}-key"), SettingValue::Int(value.ordinal()));
            }
            BindingValue::Axis(min, max) => {
                settings.put(format!("{key}-single"), SettingValue::Bool(false));
                settings.put(format!("{key}-min"), SettingValue::Int(min.ordinal()));
                settings.put(format!("{key}-max"), SettingValue::Int(max.ordinal()));
            }
        }
        self.pending_reset.set(None);
    }
    pub fn reset_to_default(&self, settings: &mut Settings) {
        let key = format!("keybind-default-keyboard-{}", self.name);
        for suffix in ["-single", "-key", "-min", "-max"] {
            settings.remove(&format!("{key}{suffix}"));
        }
        self.set_value(self.default_value);
        self.pending_reset.set(None);
    }
}

/// One ordered KeyBind.all per client. The Binding constants form the initial
/// prefix; scripts append to this same table before the controls menu is shown.
#[derive(Clone)]
pub struct KeyBindings {
    entries: Rc<RefCell<Vec<KeyBind>>>,
}
impl KeyBindings {
    pub fn new(android: bool) -> Self {
        let entries = Binding::ALL
            .into_iter()
            .map(|binding| {
                KeyBind::new(
                    binding.name().to_owned(),
                    binding.category().map(str::to_owned),
                    binding.default_value(android),
                    binding.is_axis(),
                )
            })
            .collect();
        Self { entries: Rc::new(RefCell::new(entries)) }
    }
    pub fn all(&self) -> Ref<'_, [KeyBind]> {
        Ref::map(self.entries.borrow(), Vec::as_slice)
    }
    pub fn add(
        &self,
        name: String,
        category: Option<String>,
        default_value: BindingValue,
        axis: bool,
        settings: &Settings,
    ) -> std::io::Result<usize> {
        let binding = KeyBind::new(name, category, default_value, axis);
        binding.load(settings)?;
        let mut entries = self.entries.borrow_mut();
        let id = entries.len();
        entries.push(binding);
        Ok(id)
    }
    pub fn get(&self, binding: Binding) -> BindingValue {
        self.entries.borrow()[binding as usize].value()
    }
    pub fn set(&mut self, binding: impl Into<usize>, value: BindingValue) {
        let entries = self.entries.borrow();
        let entry = &entries[binding.into()];
        entry.set_value(value);
        entry.pending_reset.set(Some(false));
    }
    pub fn reset(&mut self, binding: impl Into<usize>) {
        let entries = self.entries.borrow();
        let entry = &entries[binding.into()];
        entry.set_value(entry.default_value);
        entry.pending_reset.set(Some(true));
    }
    pub fn reset_all(&mut self) {
        for entry in self.all().iter() {
            entry.set_value(entry.default_value);
            entry.pending_reset.set(Some(true));
        }
    }
    pub fn load(&mut self, settings: &Settings) -> std::io::Result<()> {
        for entry in self.all().iter() {
            entry.load(settings)?;
        }
        Ok(())
    }
    /// Commit explicitly changed bindings; disk persistence belongs to Settings.autosave.
    pub fn save(&mut self, settings: &mut Settings) -> std::io::Result<()> {
        for entry in self.all().iter() {
            match entry.pending_reset.get() {
                Some(true) => entry.reset_to_default(settings),
                Some(false) => entry.save(settings),
                None => {}
            }
        }
        Ok(())
    }
    pub fn is_default(&self, binding: Binding) -> bool {
        self.entries.borrow()[binding as usize].is_default()
    }
}
impl Default for KeyBindings {
    fn default() -> Self {
        Self::new(cfg!(target_os = "android"))
    }
}

#[derive(Clone, Default)]
pub struct InputState {
    pub pointer: [f32; 2],
    pub scroll: f32,
    /// Horizontal component of the current native scroll event, before scene dispatch.
    pub scroll_event_x: f32,
    held: HashSet<Key>,
    tapped: HashSet<Key>,
    released: HashSet<Key>,
}
impl InputState {
    pub fn key_down(&mut self, key: Key) {
        // KeyboardDevice records every keyDown event in justPressed; native
        // repeat events therefore retain Arc's tap semantics as well.
        self.held.insert(key);
        self.tapped.insert(key);
    }
    pub fn key_up(&mut self, key: Key) {
        self.held.remove(&key);
        self.released.insert(key);
    }
    pub fn pressed(&self, key: Key) -> bool {
        key != Key::Unset
            && (key == Key::AnyKey && !self.held.is_empty()
                || key != Key::AnyKey && self.held.contains(&key))
    }
    /// Arc Input.ctrl() checks physical modifiers, not Binding.control.
    pub fn ctrl(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.pressed(Key::Sym)
        } else {
            self.pressed(Key::ControlLeft) || self.pressed(Key::ControlRight)
        }
    }
    pub fn tapped(&self, key: Key) -> bool {
        key != Key::Unset && self.tapped.contains(&key)
    }
    pub fn released(&self, key: Key) -> bool {
        key != Key::Unset && self.released.contains(&key)
    }
    fn key_axis(&self, key: Key) -> f32 {
        // Arc's KeyboardDevice only publishes an axis value for scroll.
        match key {
            Key::Scroll => self.scroll,
            _ => 0.0,
        }
    }
    pub fn axis(&self, bindings: &KeyBindings, binding: Binding) -> f32 {
        self.axis_value(bindings.get(binding))
    }
    pub fn axis_value(&self, value: BindingValue) -> f32 {
        match value {
            BindingValue::Key(key) => self.key_axis(key),
            BindingValue::Axis(min, max) => {
                self.pressed(max) as i32 as f32 - self.pressed(min) as i32 as f32
            }
        }
    }
    pub fn axis_tap(&self, bindings: &KeyBindings, binding: Binding) -> f32 {
        self.axis_tap_value(bindings.get(binding))
    }
    pub fn axis_tap_value(&self, value: BindingValue) -> f32 {
        match value {
            BindingValue::Key(key) => self.key_axis(key),
            BindingValue::Axis(min, _) if self.tapped(min) => -1.0,
            BindingValue::Axis(_, max) if self.tapped(max) => 1.0,
            BindingValue::Axis(_, _) => 0.0,
        }
    }
    pub fn down(&self, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => self.pressed(key),
            // Arc's keyDown(KeyBind) only accepts the single-key variant;
            // callers needing a two-key axis use axis() instead.
            BindingValue::Axis(_, _) => false,
        }
    }
    pub fn tap(&self, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => self.tapped(key),
            // KeyBind.keyTap() returns false for a two-key Axis value.
            BindingValue::Axis(_, _) => false,
        }
    }
    pub fn release(&self, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => self.released(key),
            BindingValue::Axis(_, _) => false,
        }
    }
    pub fn end_frame(&mut self) {
        self.tapped.clear();
        self.released.clear();
        self.scroll = 0.0;
        self.scroll_event_x = 0.0;
    }
    pub fn release_all(&mut self) {
        self.released.extend(self.held.drain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_tap_prefers_min_while_held_axis_cancels() {
        let mut bindings = KeyBindings::default();
        let mut input = InputState::default();
        input.scroll = 0.5;
        assert_eq!(input.axis_tap(&bindings, Binding::Zoom), 0.5);

        bindings.set(Binding::Zoom, BindingValue::Axis(Key::A, Key::D));
        input.key_down(Key::D);
        input.key_down(Key::A);
        assert_eq!(input.axis_tap(&bindings, Binding::Zoom), -1.0);
        assert_eq!(input.axis(&bindings, Binding::Zoom), 0.0);

        input.end_frame();
        assert_eq!(input.axis_tap(&bindings, Binding::Zoom), 0.0);
        input.key_down(Key::D);
        assert_eq!(input.axis_tap(&bindings, Binding::Zoom), 1.0);
    }
}
