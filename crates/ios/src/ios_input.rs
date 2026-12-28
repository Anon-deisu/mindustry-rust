// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSInput.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSKeymap.java
use mindustry::input::{Key, TouchEvent, TouchPhase as ArcPhase, mobile_input::MAX_TOUCHES};
use std::collections::HashSet;

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

/// A UITouch sample. The origin is the drawing view's upper-left corner in
/// UIKit points. Scale and height are sampled with the touch, before rotation.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub identity: usize,
    pub x: f64,
    pub y: f64,
    pub timestamp: f64,
    pub pixels_per_point: f64,
    pub drawable_height: i32,
    pub phase: TouchPhase,
}

pub(crate) fn nanoseconds(uptime: f64) -> u64 {
    (uptime * 1_000_000_000.0) as u64
}

#[derive(Default)]
pub struct IosInput {
    touches: [Option<usize>; MAX_TOUCHES],
    keys: HashSet<Key>,
    last_event_ns: u64,
}

impl IosInput {
    pub fn touch(&mut self, touch: Touch) -> Option<TouchEvent> {
        let (pointer, phase) = match touch.phase {
            TouchPhase::Began => {
                let slot = self
                    .touches
                    .iter()
                    .position(Option::is_none)
                    .expect("No free Arc pointer slot");
                self.touches[slot] = Some(touch.identity);
                (slot, ArcPhase::Down)
            }
            phase => {
                // UIKit may finish a cancelled gesture after the scene resigned.
                let slot = self
                    .touches
                    .iter()
                    .position(|&id| id == Some(touch.identity))?;
                if phase == TouchPhase::Moved {
                    (slot, ArcPhase::Drag)
                } else {
                    self.touches[slot] = None;
                    (
                        slot,
                        if phase == TouchPhase::Ended {
                            ArcPhase::Up
                        } else {
                            ArcPhase::Cancel
                        },
                    )
                }
            }
        };
        let x = (touch.x * touch.pixels_per_point) as i32;
        let y = touch.drawable_height - 1 - (touch.y * touch.pixels_per_point) as i32;
        // NSSet iteration order is unspecified for simultaneous fingers.
        self.last_event_ns = self.last_event_ns.max(nanoseconds(touch.timestamp));
        Some(TouchEvent {
            phase,
            pointer,
            position: [x as f32, y as f32],
            time_ns: self.last_event_ns,
        })
    }

    pub fn cancel(&mut self) {
        self.touches.fill(None);
        self.keys.clear();
    }

    pub fn key(&mut self, key: Key, down: bool) {
        if down {
            self.keys.insert(key);
        } else {
            self.keys.remove(&key);
        }
    }

    pub fn take_keys(&mut self) -> Vec<Key> {
        std::mem::take(&mut self.keys).into_iter().collect()
    }
}

/// UIKeyboardHIDUsage values, not the ordinals of Arc KeyCode.
pub(crate) fn hid_key(usage: i32) -> Option<Key> {
    use Key::*;
    const LETTERS: [Key; 26] = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    ];
    const NUMBERS: [Key; 10] = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9, Num0];
    const FUNCTION: [Key; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    Some(match usage {
        4..=29 => LETTERS[(usage - 4) as usize],
        30..=39 => NUMBERS[(usage - 30) as usize],
        40 | 158 => Enter,
        41 | 155 => Escape,
        42 | 49 => Backspace,
        43 => Tab,
        44 => Space,
        45 => Minus,
        46 | 103 | 134 => Equals,
        47 => LeftBracket,
        48 => RightBracket,
        50 => Pound,
        51 => Semicolon,
        52 => Apostrophe,
        53 => Backtick,
        54 | 133 => Comma,
        55 => Period,
        56 => Slash,
        57 => CapsLock,
        58..=69 => FUNCTION[(usage - 58) as usize],
        70 => PrintScreen,
        71 => ScrollLock,
        72 => Pause,
        73 => Insert,
        74 => Home,
        75 => PageUp,
        76 => ForwardDel,
        77 => End,
        78 => PageDown,
        79 => Right,
        80 => Left,
        81 => Down,
        82 => Up,
        89..=98 => NUMBERS[(usage - 89) as usize],
        100 => Backslash,
        101 | 118 => Menu,
        102 => Power,
        117 => F1,
        119 => ButtonSelect,
        120 => MediaStop,
        126 => Search,
        127 => Mute,
        128 => VolumeUp,
        129 => VolumeDown,
        153 => Del,
        156 => Clear,
        224 => ControlLeft,
        225 => ShiftLeft,
        226 => AltLeft,
        228 => ControlRight,
        229 => ShiftRight,
        230 => AltRight,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(identity: usize, phase: TouchPhase) -> Touch {
        Touch {
            identity,
            x: 10.75,
            y: 20.25,
            timestamp: 3.125,
            pixels_per_point: 3.0,
            drawable_height: 1170,
            phase,
        }
    }

    #[test]
    fn retina_pixels_and_lifetime_follow_the_touch_object_not_set_order() {
        use TouchPhase::*;
        let mut input = IosInput::default();
        assert_eq!(
            input.touch(sample(0x12ab, Began)),
            Some(TouchEvent {
                phase: ArcPhase::Down,
                pointer: 0,
                position: [32.0, 1109.0],
                time_ns: 3_125_000_000,
            })
        );
        assert_eq!(input.touch(sample(0x34cd, Began)).unwrap().pointer, 1);
        assert_eq!(
            input.touch(sample(0x12ab, Ended)).unwrap().phase,
            ArcPhase::Up
        );
        assert_eq!(input.touch(sample(0x56ef, Began)).unwrap().pointer, 0);
        let drag = input
            .touch(Touch {
                timestamp: 3.25,
                ..sample(0x34cd, Moved)
            })
            .unwrap();
        assert_eq!((drag.phase, drag.pointer), (ArcPhase::Drag, 1));
        let cancel = input.touch(sample(0x34cd, Cancelled)).unwrap();
        assert_eq!((cancel.phase, cancel.pointer), (ArcPhase::Cancel, 1));
        assert_eq!(cancel.time_ns, drag.time_ns);
        input.cancel();
        assert_eq!(input.touch(sample(0x56ef, Ended)), None);
        assert_eq!(input.touch(sample(0x78, Began)).unwrap().pointer, 0);
    }

    #[test]
    fn hid_usage_matches_arc_mobile_physical_keyboard_bindings() {
        use Key::*;
        assert_eq!(
            (
                hid_key(4),
                hid_key(40),
                hid_key(76),
                hid_key(224),
                hid_key(231)
            ),
            (
                Some(A),
                Some(Enter),
                Some(ForwardDel),
                Some(ControlLeft),
                None
            ),
        );
    }

    #[test]
    fn application_focus_clears_held_hardware_keys() {
        use Key::*;
        let mut input = IosInput::default();
        input.key(ShiftLeft, true);
        input.key(A, true);
        input.key(ShiftLeft, false);
        assert_eq!(input.take_keys(), [A]);
        assert!(input.take_keys().is_empty());
    }
}
