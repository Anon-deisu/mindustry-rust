//! Optional input playback for native inspection. It drives the same input
//! handlers as WindowEvent; it never edits tiles, inventories, or build plans.
use std::{collections::VecDeque, error::Error, fs, path::Path};
use winit::{
    event::{ElementState, MouseButton},
    keyboard::KeyCode,
};

pub enum InspectionEvent {
    Move(f64, f64),
    Scroll(f32),
    Button(MouseButton, ElementState),
    Key(KeyCode, ElementState),
    Text(String),
    Capture(String),
    Trace(String),
    Atlas { name: String, capture: Option<String> },
}
#[derive(Default)]
pub struct Inspection {
    events: VecDeque<(u64, InspectionEvent)>,
}
impl Inspection {
    pub fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut events = Vec::new();
        for (index, line) in fs::read_to_string(path)?.lines().enumerate() {
            let line = line.trim_start();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let words: Vec<_> = line.split_whitespace().collect();
            let frame = words[0].parse()?;
            let state = |word: &str| -> Result<ElementState, Box<dyn Error>> {
                match word {
                    "down" => Ok(ElementState::Pressed),
                    "up" => Ok(ElementState::Released),
                    _ => Err(format!("Invalid input state on line {}", index + 1).into()),
                }
            };
            let event = match words[1] {
                "move" => InspectionEvent::Move(words[2].parse()?, words[3].parse()?),
                "scroll" | "wheel" => InspectionEvent::Scroll(words[2].parse()?),
                "middle" => InspectionEvent::Button(MouseButton::Middle, state(words[2])?),
                "left" => InspectionEvent::Button(MouseButton::Left, state(words[2])?),
                "right" => InspectionEvent::Button(MouseButton::Right, state(words[2])?),
                "key" => InspectionEvent::Key(
                    match words[2] {
                        "1" => KeyCode::Digit1,
                        "2" => KeyCode::Digit2,
                        "3" => KeyCode::Digit3,
                        "4" => KeyCode::Digit4,
                        "5" => KeyCode::Digit5,
                        "6" => KeyCode::Digit6,
                        "7" => KeyCode::Digit7,
                        "8" => KeyCode::Digit8,
                        "9" => KeyCode::Digit9,
                        "0" => KeyCode::Digit0,
                        "left" => KeyCode::ArrowLeft,
                        "right" => KeyCode::ArrowRight,
                        "up" => KeyCode::ArrowUp,
                        "down" => KeyCode::ArrowDown,
                        "comma" => KeyCode::Comma,
                        "period" => KeyCode::Period,
                        "q" => KeyCode::KeyQ,
                        "e" => KeyCode::KeyE,
                        "r" => KeyCode::KeyR,
                        "shift" => KeyCode::ShiftLeft,
                        "ctrl" => KeyCode::ControlLeft,
                        "escape" => KeyCode::Escape,
                        "enter" => KeyCode::Enter,
                        _ => return Err(format!("Unknown inspection key {}", words[2]).into()),
                    },
                    state(words[3])?,
                ),
                "text" => {
                    let action = line[words[0].len()..].trim_start();
                    InspectionEvent::Text(action[words[1].len()..].trim_start().to_owned())
                }
                "capture" => InspectionEvent::Capture(words[2].into()),
                "trace" => InspectionEvent::Trace(words[2..].join(" ")),
                "atlas" => InspectionEvent::Atlas {
                    name: words[2].to_owned(),
                    capture: words.get(3).map(|path| (*path).to_owned()),
                },
                _ => return Err(format!("Unknown inspection action on line {}", index + 1).into()),
            };
            events.push((frame, event));
        }
        events.sort_by_key(|event| event.0);
        Ok(Self {
            events: events.into(),
        })
    }
    pub fn take(&mut self, frame: u64) -> Vec<InspectionEvent> {
        let mut events = Vec::new();
        while self.events.front().is_some_and(|event| event.0 <= frame) {
            events.push(self.events.pop_front().unwrap().1);
        }
        events
    }
}
