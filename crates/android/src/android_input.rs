// Source: Arc backends/backend-android/src/arc/backend/android/AndroidInput.java
// Source: Arc backends/backend-android/src/arc/backend/android/AndroidGraphics.java
use mindustry::input::{Key, TouchEvent, TouchPhase, mobile_input::MAX_TOUCHES};
use std::collections::VecDeque;

/// One MotionEvent sample. The Android pointer ID is stable across index
/// changes; the raw coordinates are view-local, in pixels from the top left.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub pointer: i32,
    pub x: f32,
    pub y: f32,
    pub phase: TouchPhase,
    pub time_ns: u64,
}

impl Touch {
    /// MotionEvent.getActionMasked(): POINTER_DOWN/UP differ from DOWN/UP
    /// only in which Android pointer index the listener samples.
    pub fn from_motion(action: i32, pointer: i32, x: f32, y: f32, time_ns: u64) -> Option<Self> {
        let phase = match action {
            0 | 5 => TouchPhase::Down,
            2 => TouchPhase::Drag,
            1 | 4 | 6 => TouchPhase::Up,
            3 => TouchPhase::Cancel,
            _ => return None,
        };
        Some(Self {
            pointer,
            x,
            y,
            phase,
            time_ns,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Touch(TouchEvent),
    MouseMoved([f32; 2]),
    MouseButton {
        position: [f32; 2],
        button: Key,
        down: bool,
    },
    Scroll {
        horizontal: f32,
        vertical: f32,
    },
    /// The Android action ends the whole stream, not just the sampled ID.
    CancelAll {
        time_ns: u64,
    },
}

/// Owned by the GL thread. Slots are Arc pointer indices, not Android IDs or
/// the transient indices of the MotionEvent that delivered a sample.
pub struct AndroidInput {
    height: i32,
    contacts: [Option<(i32, Key)>; MAX_TOUCHES],
    mouse_last: [i32; 2],
    pending: VecDeque<Motion>,
    keys: VecDeque<KeyboardEvent>,
    held_keys: [bool; Key::ALL.len()],
}

impl Default for AndroidInput {
    fn default() -> Self {
        Self {
            height: 0,
            contacts: [None; MAX_TOUCHES],
            mouse_last: [0; 2],
            pending: VecDeque::new(),
            keys: VecDeque::new(),
            held_keys: [false; Key::ALL.len()],
        }
    }
}

impl AndroidInput {
    pub fn set_surface_height(&mut self, height: i32) {
        self.height = height;
    }

    pub fn post(&mut self, sample: Touch) {
        self.post_with_buttons(sample, 0);
    }

    /// MotionEvent reports the released button as zero on UP. Arc remembers
    /// the button from DOWN alongside the pointer ID for the entire drag.
    pub fn post_with_buttons(&mut self, sample: Touch, buttons: i32) {
        let pointer = match sample.phase {
            TouchPhase::Down => self.contacts.iter().position(Option::is_none),
            TouchPhase::Drag | TouchPhase::Up => self
                .contacts
                .iter()
                .position(|slot| slot.is_some_and(|(id, _)| id == sample.pointer)),
            TouchPhase::Cancel => {
                // MobileDriver has the last coordinates and scene owner of
                // every contact. Cancel it once after the preceding moves,
                // before any following Down can reuse slot zero.
                if self.contacts.iter().any(Option::is_some) {
                    self.contacts.fill(None);
                    self.pending.push_back(Motion::CancelAll {
                        time_ns: sample.time_ns,
                    });
                }
                return;
            }
        };
        // Arc ignores excess contacts and their subsequent move/up samples.
        let Some(pointer) = pointer else { return };
        let position = [
            sample.x as i32 as f32,
            (self.height - 1 - sample.y as i32) as f32,
        ];
        let button = if sample.phase == TouchPhase::Down {
            match buttons {
                0 | 1 => Key::MouseLeft,
                2 => Key::MouseRight,
                4 => Key::MouseMiddle,
                8 => Key::MouseBack,
                16 => Key::MouseForward,
                _ => Key::Unknown,
            }
        } else {
            self.contacts[pointer].unwrap().1
        };
        self.contacts[pointer] =
            (sample.phase != TouchPhase::Up).then_some((sample.pointer, button));
        if button != Key::MouseLeft {
            if sample.phase == TouchPhase::Drag {
                self.pending.push_back(Motion::MouseMoved(position));
            } else if button != Key::Unknown {
                self.pending.push_back(Motion::MouseButton {
                    position,
                    button,
                    down: sample.phase == TouchPhase::Down,
                });
            }
            return;
        }
        self.pending.push_back(Motion::Touch(TouchEvent {
            phase: sample.phase,
            pointer,
            position,
            time_ns: sample.time_ns,
        }));
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        if self.mouse_last != [x, y] {
            self.mouse_last = [x, y];
            self.pending
                .push_back(Motion::MouseMoved([x as f32, (self.height - 1 - y) as f32]));
        }
    }

    pub fn scroll(&mut self, horizontal: f32, vertical: f32) {
        // AndroidInput negates the signed axes and KeyboardDevice negates
        // amountY again. The shared client consumes the SDL-style raw units.
        let axis = |v: f32| f32::from((v > 0.0) as i8 - (v < 0.0) as i8);
        self.pending.push_back(Motion::Scroll {
            horizontal: axis(horizontal),
            vertical: axis(vertical),
        });
    }

    pub fn drain(&mut self) -> impl Iterator<Item = Motion> + '_ {
        self.pending.drain(..)
    }

    pub fn clear(&mut self) {
        self.contacts.fill(None);
        self.pending.clear();
        self.keys.clear();
    }

    pub(crate) fn take_held_keys(&mut self) -> impl Iterator<Item = Key> + '_ {
        Key::ALL
            .into_iter()
            .filter(|key| std::mem::take(&mut self.held_keys[*key as usize]))
    }

    pub fn key(&mut self, code: i32, down: bool, alt: bool) {
        self.keys
            .push_back(KeyboardEvent::Key(android_key(code, alt), down));
    }

    pub fn text(&mut self, text: String) {
        self.keys.push_back(KeyboardEvent::Text(text));
    }

    /// Commit held state only when the client receives the event. A focus
    /// change between queueEvent and onDrawFrame may drop queued input.
    pub(crate) fn next_key(&mut self) -> Option<KeyboardEvent> {
        let event = self.keys.pop_front()?;
        if let KeyboardEvent::Key(key, down) = event {
            self.held_keys[key as usize] = down;
        }
        Some(event)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum KeyboardEvent {
    Key(Key, bool),
    Text(String),
}

// Source: Arc/backends/backend-android/src/arc/backend/android/AndroidInputMap.java
pub fn android_key(code: i32, alt: bool) -> Key {
    use Key::*;
    const DIGITS: [Key; 10] = [Num0, Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9];
    const LETTERS: [Key; 26] = [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    ];
    const FUNCTION: [Key; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    const KEYPAD: [Key; 10] = [
        Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    ];
    match code {
        -1 => AnyKey,
        1 => SoftLeft,
        2 => SoftRight,
        3 => Home,
        4 if alt => ButtonCircle, // Xperia Play
        4 => Back,
        5 => Call,
        6 => Endcall,
        7..=16 => DIGITS[(code - 7) as usize],
        17 => Star,
        18 => Pound,
        19 => Up,
        20 => Down,
        21 => Left,
        22 => Right,
        23 => Center,
        24 => VolumeUp,
        25 => VolumeDown,
        26 => Power,
        27 => Camera,
        28 => Clear,
        29..=54 => LETTERS[(code - 29) as usize],
        55 => Comma,
        56 => Period,
        57 => AltLeft,
        58 => AltRight,
        59 => ShiftLeft,
        60 => ShiftRight,
        61 => Tab,
        62 => Space,
        63 => Sym,
        64 => MetaShiftLeftOn,
        65 => Envelope,
        66 => Enter,
        67 => Backspace,
        68 => Backtick,
        69 => Minus,
        70 => Equals,
        71 => LeftBracket,
        72 => RightBracket,
        73 => Backslash,
        74 => Semicolon,
        75 => Apostrophe,
        76 => Slash,
        77 => At,
        78 => Num,
        79 => HeadsetHook,
        80 => Focus,
        81 => Plus,
        82 => Menu,
        83 => Notification,
        84 => Search,
        85 => MediaPlayPause,
        86 => MediaStop,
        87 => MediaNext,
        88 => MediaPrevious,
        89 => MediaRewind,
        90 => MediaFastForward,
        91 => Mute,
        92 => PageUp,
        93 => PageDown,
        94 => PictSymbols,
        95 => SwitchCharset,
        96 => ButtonA,
        97 => ButtonB,
        98 | 255 => ButtonC,
        99 => ButtonX,
        100 => ButtonY,
        101 => ButtonZ,
        102 | 103 => ButtonL1,
        104 | 105 => ButtonL2,
        106 => ButtonThumbL,
        107 => ButtonThumbR,
        108 => ButtonStart,
        109 => ButtonSelect,
        110 => ButtonMode,
        111 => Escape,
        112 => ForwardDel,
        123 => End,
        124 => Insert,
        128 => MetaShiftRightOn,
        129 => ControlLeft,
        130 => ControlRight,
        131..=142 => FUNCTION[(code - 131) as usize],
        144..=153 => KEYPAD[(code - 144) as usize],
        243 => Colon,
        _ => Unknown,
    }
}

#[derive(Default)]
pub(crate) struct FrameClock {
    last_frame_ns: Option<u64>,
}

impl FrameClock {
    pub fn frame(&mut self, now_ns: u64) -> f32 {
        match self.last_frame_ns.replace(now_ns) {
            Some(previous) if previous != now_ns => (now_ns - previous) as f32 / 1_000_000_000.0,
            // AndroidGraphics uses a single tick on the first resumed frame.
            _ => 1.0 / 60.0,
        }
    }

    pub fn resume(&mut self) {
        self.last_frame_ns = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;

    fn sample(phase: TouchPhase, pointer: i32, x: f32, y: f32, time_ns: u64) -> Touch {
        Touch {
            pointer,
            x,
            y,
            phase,
            time_ns,
        }
    }

    fn contact(motion: Motion) -> TouchEvent {
        let Motion::Touch(event) = motion else {
            panic!("expected a touch, got a stream cancellation")
        };
        event
    }

    #[test]
    fn motion_actions_and_keyboard_codes_follow_the_android_backend() {
        let phases = (0..=6)
            .map(|action| Touch::from_motion(action, 7, 0.0, 0.0, 1).unwrap().phase)
            .collect::<Vec<_>>();
        assert_eq!(phases, [Down, Up, Drag, Cancel, Up, Down, Up]);
        assert!(Touch::from_motion(7, 7, 0.0, 0.0, 1).is_none());
        assert_eq!(android_key(4, true), Key::ButtonCircle);
        assert_eq!(android_key(4, false), Key::Back);
        assert_eq!(android_key(54, false), Key::Z);
        assert_eq!(android_key(67, false), Key::Backspace);
        assert_eq!(android_key(142, false), Key::F12);
        assert_eq!(android_key(153, false), Key::Numpad9);
    }

    #[test]
    fn android_ids_survive_index_changes_and_reuse_the_first_free_arc_slot() {
        let mut input = AndroidInput::default();
        input.set_surface_height(720);
        input.post(sample(Down, 27, 9.75, 0.99, 3_000_000_000));
        input.post(sample(Down, 12, 20.1, 719.7, 3_000_000_033));
        input.post(sample(Drag, 12, 30.9, 40.2, 3_000_000_055));
        input.post(sample(Drag, 27, 11.3, 14.5, 3_000_000_055));
        input.post(sample(Up, 27, 11.3, 14.5, 3_000_000_061));
        input.post(sample(Drag, 12, 31.2, 30.8, 3_000_000_063));
        input.post(sample(Down, 8, 55.0, 2.0, 3_000_000_099));
        input.set_surface_height(1080);
        input.post(sample(Up, 8, 55.0, 2.0, 3_000_000_120));
        let events = input.drain().map(contact).collect::<Vec<_>>();
        assert_eq!(
            events
                .iter()
                .map(|e| (e.pointer, e.phase))
                .collect::<Vec<_>>(),
            [
                (0, Down),
                (1, Down),
                (1, Drag),
                (0, Drag),
                (0, Up),
                (1, Drag),
                (0, Down),
                (0, Up)
            ]
        );
        assert_eq!(events[0].position, [9.0, 719.0]);
        assert_eq!(events[1].position, [20.0, 0.0]);
        assert_eq!(events[2].time_ns, 3_000_000_055);
        assert_eq!(events[3].time_ns, events[2].time_ns);
        assert_eq!(events[6].position, [55.0, 717.0]);
        assert_eq!(events[7].position, [55.0, 1077.0]);
    }

    #[test]
    fn cancel_ends_the_whole_stream_once_before_slot_reuse() {
        let mut input = AndroidInput::default();
        input.set_surface_height(240);
        input.post(sample(Down, 3, 20.0, 10.0, 1));
        input.post(sample(Down, 19, 1.0, 8.0, 2));
        input.post(sample(Drag, 3, 0.0, 100.0, 3));
        input.post(sample(Cancel, 3, 0.0, 0.0, 4));
        input.post(sample(Cancel, 19, 0.0, 0.0, 4));
        input.post(sample(Up, 19, 1.0, 7.0, 5));
        input.post(sample(Down, 9, 0.0, 0.0, 6));
        let events = input.drain().collect::<Vec<_>>();
        assert_eq!(events.len(), 5);
        assert_eq!(contact(events[1]).pointer, 1);
        assert_eq!(contact(events[2]).position, [0.0, 139.0]);
        assert_eq!(events[3], Motion::CancelAll { time_ns: 4 });
        assert_eq!(
            contact(events[4]),
            TouchEvent {
                phase: Down,
                pointer: 0,
                position: [0.0, 239.0],
                time_ns: 6,
            }
        );
    }

    #[test]
    fn pause_discards_queued_gestures_and_excess_ids_cannot_claim_a_freed_slot() {
        let mut input = AndroidInput::default();
        input.set_surface_height(1080);
        for id in 0..=20 {
            input.post(sample(Down, id, 100.0, 90.0, 0));
        }
        input.post(sample(Up, 0, 100.0, 90.0, 1));
        input.post(sample(Drag, 20, 1.0, 1.0, 2));
        assert_eq!(input.drain().count(), MAX_TOUCHES + 1);
        input.post(sample(Drag, 5, 12.0, 5.0, 3));
        input.clear();
        input.post(sample(Up, 5, 11.0, 9.0, 4));
        assert_eq!(input.drain().count(), 0);
        input.post(sample(Down, 8, 0.0, 0.0, 5));
        assert_eq!(contact(input.drain().next().unwrap()).pointer, 0);
    }

    #[test]
    fn focus_loss_releases_only_keys_previously_delivered_to_the_client() {
        let mut input = AndroidInput::default();
        input.key(29, true, false);
        assert_eq!(input.next_key(), Some(KeyboardEvent::Key(Key::A, true)));
        input.key(29, false, false);
        input.key(30, true, false);
        input.text("b".into());
        input.clear();
        assert_eq!(input.next_key(), None);
        assert_eq!(input.take_held_keys().collect::<Vec<_>>(), [Key::A]);
        assert_eq!(input.take_held_keys().count(), 0);

        input.key(67, true, false);
        input.key(67, false, false);
        input.text("\u{8}".into());
        assert_eq!(
            input.next_key(),
            Some(KeyboardEvent::Key(Key::Backspace, true))
        );
        assert_eq!(
            input.next_key(),
            Some(KeyboardEvent::Key(Key::Backspace, false))
        );
        assert_eq!(input.next_key(), Some(KeyboardEvent::Text("\u{8}".into())));
        assert_eq!(input.take_held_keys().count(), 0);
    }

    #[test]
    fn frame_delta_uses_nanoseconds_and_excludes_time_in_background() {
        let mut clock = FrameClock::default();
        assert_eq!(clock.frame(9_000_000_000), 1.0 / 60.0);
        assert_eq!(clock.frame(9_008_000_000), 0.008);
        clock.resume();
        assert_eq!(clock.frame(300_000_000_000), 1.0 / 60.0);
    }
}
