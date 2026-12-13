// Source: Arc/backends/backend-sdl/src/arc/backend/sdl/SdlInput.java
//! Converts desktop native events once; shared input consumes ClientInput.
use crate::client_input::{
    ClientInput, ElementState, KeyCode, ModifiersState, MouseButton,
    MouseScrollDelta, PhysicalPosition, Touch, TouchPhase,
};
use winit::{event::{Ime, WindowEvent}, keyboard::PhysicalKey};

fn state(value: winit::event::ElementState) -> ElementState {
    match value {
        winit::event::ElementState::Pressed => ElementState::Pressed,
        winit::event::ElementState::Released => ElementState::Released,
    }
}

fn button(value: winit::event::MouseButton) -> MouseButton {
    match value {
        winit::event::MouseButton::Left => MouseButton::Left,
        winit::event::MouseButton::Right => MouseButton::Right,
        winit::event::MouseButton::Middle => MouseButton::Middle,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(number) => MouseButton::Other(number),
    }
}

fn key(value: winit::keyboard::KeyCode) -> KeyCode {
    use winit::keyboard::KeyCode as W;
    match value {
        W::AltLeft => KeyCode::AltLeft, W::AltRight => KeyCode::AltRight,
        W::ArrowDown => KeyCode::ArrowDown, W::ArrowLeft => KeyCode::ArrowLeft,
        W::ArrowRight => KeyCode::ArrowRight, W::ArrowUp => KeyCode::ArrowUp,
        W::Backspace => KeyCode::Backspace, W::BracketLeft => KeyCode::BracketLeft,
        W::BracketRight => KeyCode::BracketRight, W::Backquote => KeyCode::Backquote,
        W::Backslash | W::IntlBackslash => KeyCode::Backslash,
        W::Equal => KeyCode::Equal, W::Quote => KeyCode::Quote,
        W::Semicolon => KeyCode::Semicolon, W::CapsLock => KeyCode::CapsLock,
        W::PageUp => KeyCode::PageUp, W::PageDown => KeyCode::PageDown,
        W::ContextMenu => KeyCode::ContextMenu, W::Pause => KeyCode::Pause,
        W::PrintScreen => KeyCode::PrintScreen, W::ScrollLock => KeyCode::ScrollLock,
        W::AudioVolumeMute => KeyCode::AudioVolumeMute, W::Power => KeyCode::Power,
        // SdlScanmap maps the keypad to the same Arc keys as the main keyboard.
        W::Comma | W::NumpadComma => KeyCode::Comma,
        W::Period | W::NumpadDecimal => KeyCode::Period,
        W::Slash | W::NumpadDivide => KeyCode::Slash,
        W::Minus | W::NumpadSubtract => KeyCode::Minus,
        W::NumpadAdd => KeyCode::NumpadAdd, W::NumpadMultiply => KeyCode::NumpadMultiply,
        W::ControlLeft => KeyCode::ControlLeft, W::ControlRight => KeyCode::ControlRight,
        W::Delete => KeyCode::Delete, W::End => KeyCode::End,
        W::Digit0 | W::Numpad0 => KeyCode::Digit0,
        W::Digit1 | W::Numpad1 => KeyCode::Digit1,
        W::Digit2 | W::Numpad2 => KeyCode::Digit2,
        W::Digit3 | W::Numpad3 => KeyCode::Digit3,
        W::Digit4 | W::Numpad4 => KeyCode::Digit4,
        W::Digit5 | W::Numpad5 => KeyCode::Digit5,
        W::Digit6 | W::Numpad6 => KeyCode::Digit6,
        W::Digit7 | W::Numpad7 => KeyCode::Digit7,
        W::Digit8 | W::Numpad8 => KeyCode::Digit8,
        W::Digit9 | W::Numpad9 => KeyCode::Digit9,
        W::Enter => KeyCode::Enter, W::Escape => KeyCode::Escape,
        W::F1 => KeyCode::F1, W::F2 => KeyCode::F2, W::F3 => KeyCode::F3,
        W::F4 => KeyCode::F4, W::F5 => KeyCode::F5, W::F6 => KeyCode::F6,
        W::F7 => KeyCode::F7, W::F8 => KeyCode::F8, W::F9 => KeyCode::F9,
        W::F10 => KeyCode::F10, W::F11 => KeyCode::F11, W::F12 => KeyCode::F12,
        W::Home => KeyCode::Home, W::Insert => KeyCode::Insert,
        W::KeyA => KeyCode::KeyA, W::KeyB => KeyCode::KeyB,
        W::KeyC => KeyCode::KeyC, W::KeyD => KeyCode::KeyD,
        W::KeyE => KeyCode::KeyE, W::KeyF => KeyCode::KeyF,
        W::KeyG => KeyCode::KeyG, W::KeyH => KeyCode::KeyH,
        W::KeyI => KeyCode::KeyI, W::KeyJ => KeyCode::KeyJ,
        W::KeyK => KeyCode::KeyK, W::KeyL => KeyCode::KeyL,
        W::KeyM => KeyCode::KeyM, W::KeyN => KeyCode::KeyN,
        W::KeyO => KeyCode::KeyO, W::KeyP => KeyCode::KeyP,
        W::KeyQ => KeyCode::KeyQ, W::KeyR => KeyCode::KeyR,
        W::KeyS => KeyCode::KeyS, W::KeyT => KeyCode::KeyT,
        W::KeyU => KeyCode::KeyU, W::KeyV => KeyCode::KeyV,
        W::KeyW => KeyCode::KeyW, W::KeyX => KeyCode::KeyX,
        W::KeyY => KeyCode::KeyY, W::KeyZ => KeyCode::KeyZ,
        W::NumpadEnter => KeyCode::NumpadEnter, W::ShiftLeft => KeyCode::ShiftLeft,
        W::ShiftRight => KeyCode::ShiftRight, W::Space => KeyCode::Space,
        W::SuperLeft => KeyCode::SuperLeft, W::SuperRight => KeyCode::SuperRight,
        W::Tab => KeyCode::Tab,
        _ => KeyCode::Unidentified,
    }
}

pub(crate) fn window_input(event: WindowEvent, text_field_focused: bool) -> Option<ClientInput> {
    Some(match event {
        WindowEvent::CloseRequested => ClientInput::CloseRequested,
        WindowEvent::Resized(size) => ClientInput::Resize { width: size.width, height: size.height },
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => ClientInput::ScaleChanged(scale_factor),
        WindowEvent::CursorMoved { position, .. } => ClientInput::PointerMoved(PhysicalPosition::new(position.x, position.y)),
        WindowEvent::CursorLeft { .. } => ClientInput::PointerLeft,
        WindowEvent::Touch(touch) => ClientInput::Touch(Touch {
            id: touch.id,
            location: PhysicalPosition::new(touch.location.x, touch.location.y),
            phase: match touch.phase {
                winit::event::TouchPhase::Started => TouchPhase::Started,
                winit::event::TouchPhase::Moved => TouchPhase::Moved,
                winit::event::TouchPhase::Ended => TouchPhase::Ended,
                winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
            },
        }),
        WindowEvent::MouseInput { state: event_state, button: event_button, .. } => ClientInput::Button {
            state: state(event_state), button: button(event_button),
        },
        WindowEvent::MouseWheel { delta, .. } => ClientInput::Scroll(match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => MouseScrollDelta::LineDelta(x, y),
            winit::event::MouseScrollDelta::PixelDelta(point) => MouseScrollDelta::PixelDelta(PhysicalPosition::new(point.x, point.y)),
        }),
        WindowEvent::KeyboardInput { event, .. } => {
            // The existing desktop handler ignores genuinely unidentified
            // physical keys, including their optional text. A known native
            // code missing from key() still reaches the shared text path.
            let PhysicalKey::Code(code) = event.physical_key else { return None; };
            ClientInput::Key { code: key(code), state: state(event.state), repeat: event.repeat, text: event.text.map(|text| text.to_string()) }
        },
        WindowEvent::ModifiersChanged(modifiers) => {
            let modifiers = modifiers.state();
            ClientInput::Modifiers(ModifiersState {
                control: modifiers.control_key(), shift: modifiers.shift_key(),
                alt: modifiers.alt_key(), super_key_pressed: modifiers.super_key(),
            })
        },
        WindowEvent::Focused(false) => ClientInput::FocusLost,
        WindowEvent::Ime(Ime::Preedit(text, cursor)) if text_field_focused => {
            // Winit offsets are UTF-8 byte positions; Arc TextField uses UTF-16.
            let cursor = cursor.map(|(start, end)| (
                text[..start].encode_utf16().count(), text[..end].encode_utf16().count(),
            ));
            ClientInput::ImePreedit { text, cursor }
        },
        WindowEvent::Ime(Ime::Commit(text)) => ClientInput::ImeCommit(text),
        WindowEvent::Ime(Ime::Disabled) if text_field_focused => ClientInput::ImeCancel,
        WindowEvent::RedrawRequested => ClientInput::RedrawRequested,
        _ => return None,
    })
}
