// Source: core/src/mindustry/ClientLauncher.java (native input lifecycle)
//! Host-normalized input. Window-system event types stop at the host adapter.

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum KeyCode {
    AltLeft, AltRight, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace,
    BracketLeft, BracketRight, Comma, ControlLeft, ControlRight, Delete,
    Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    End, Enter, Escape, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, Home, Insert,
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM,
    KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    Backquote, Backslash, Equal, Minus, NumpadAdd, NumpadMultiply, Quote, Semicolon, Slash,
    AudioVolumeMute, CapsLock, ContextMenu, PageDown, PageUp, Pause, Power, PrintScreen, ScrollLock,
    NumpadEnter, Period, ShiftLeft, ShiftRight, Space, SuperLeft, SuperRight,
    Tab,
    /// A native physical code exists but has no game-specific key mapping.
    /// Its accompanying text still follows the normal text-input path.
    Unidentified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ElementState { Pressed, Released }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum MouseButton { Left, Right, Middle, Back, Forward, Other(u16) }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum TouchPhase { Started, Moved, Ended, Cancelled }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicalPosition { pub x: f64, pub y: f64 }
impl PhysicalPosition {
    pub const fn new(x: f64, y: f64) -> Self { Self { x, y } }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch { pub id: u64, pub location: PhysicalPosition, pub phase: TouchPhase }

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct ModifiersState {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    pub super_key_pressed: bool,
}
impl ModifiersState {
    pub const fn empty() -> Self {
        Self { control: false, shift: false, alt: false, super_key_pressed: false }
    }
    pub const fn control_key(self) -> bool { self.control }
    pub const fn shift_key(self) -> bool { self.shift }
    pub const fn alt_key(self) -> bool { self.alt }
    pub const fn super_key(self) -> bool { self.super_key_pressed }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MouseScrollDelta { LineDelta(f32, f32), PixelDelta(PhysicalPosition) }

#[derive(Clone, Debug, PartialEq)]
pub enum ClientInput {
    CloseRequested,
    Resize { width: u32, height: u32 },
    ScaleChanged(f64),
    PointerMoved(PhysicalPosition),
    PointerLeft,
    Touch(Touch),
    Button { state: ElementState, button: MouseButton },
    Scroll(MouseScrollDelta),
    Key { code: KeyCode, state: ElementState, repeat: bool, text: Option<String> },
    Modifiers(ModifiersState),
    FocusLost,
    /// Cursor offsets use UTF-16 code units, as consumed by Arc TextField.
    ImePreedit { text: String, cursor: Option<(usize, usize)> },
    ImeCommit(String),
    ImeCancel,
    RedrawRequested,
}
