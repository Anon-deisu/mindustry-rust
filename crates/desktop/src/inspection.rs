//! Optional input playback for native inspection. It drives the same input
//! handlers as WindowEvent; it never edits tiles, inventories, or build plans.
use std::{collections::VecDeque, error::Error, fs, path::Path};
use winit::{
    event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase},
    keyboard::KeyCode,
};

pub enum InspectionEvent {
    Move(f64, f64),
    Scroll(f32),
    Button(MouseButton, ElementState),
    Touch(Touch),
    Key(KeyCode, ElementState),
    Text(String),
    Capture(String),
    JoinLoopback(u16),
    Trace(String),
    Atlas {
        name: String,
        capture: Option<String>,
    },
    Block(String),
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
                "touch" => InspectionEvent::Touch(Touch {
                    device_id: DeviceId::dummy(),
                    id: words[2].parse()?,
                    phase: match words[3] {
                        "down" => TouchPhase::Started,
                        "move" => TouchPhase::Moved,
                        "up" => TouchPhase::Ended,
                        "cancel" => TouchPhase::Cancelled,
                        _ => {
                            return Err(format!("Invalid touch phase on line {}", index + 1).into());
                        }
                    },
                    location: winit::dpi::PhysicalPosition::new(
                        words[4].parse()?,
                        words[5].parse()?,
                    ),
                    force: None,
                }),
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
                        "f8" => KeyCode::F8,
                        "f12" => KeyCode::F12,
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
                "join-loopback" if words.len() == 3 => InspectionEvent::JoinLoopback(words[2].parse()?),
                "trace" => InspectionEvent::Trace(words[2..].join(" ")),
                "atlas" => InspectionEvent::Atlas {
                    name: words[2].to_owned(),
                    capture: words.get(3).map(|path| (*path).to_owned()),
                },
                "block" => InspectionEvent::Block(words[2].to_owned()),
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

/// Read the running content registry and its canonical definitions. A requested
/// name may be absent: observing that absence is needed for redeclaration checks.
pub fn trace_block(
    frame: u64,
    requested: &str,
    world: &mindustry::core::World,
    content: &mindustry::content::ContentRegistry,
) {
    use mindustry::{ctype::ContentType, world::blocks::distribution::runtime::LogisticsBlock};

    let registry_match_ids: Vec<_> = content
        .names(ContentType::Block)
        .iter()
        .enumerate()
        .filter_map(|(id, name)| (name == requested).then_some(id))
        .collect();
    let world_match_ids: Vec<_> = world
        .blocks
        .iter()
        .filter_map(|block| (block.name == requested).then_some(block.id))
        .collect();
    eprintln!(
        "[BlockDefinitionTrace] frame={frame} requested={requested:?} registry_block_count={} world_block_count={} registry_lookup={:?} registry_match_ids={registry_match_ids:?} world_match_ids={world_match_ids:?}",
        content.count(ContentType::Block),
        world.blocks.len(),
        content.id(ContentType::Block, requested),
    );
    for block in world.blocks.iter().filter(|block| block.name == requested) {
        let definition_guard = world
            .logistics
            .definitions
            .get(&block.object_id())
            .map(|definition| definition.borrow());
        let definition = definition_guard.as_deref();
        let flow_timer = match definition {
            Some(LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config)) => {
                Some(config.timer_flow)
            }
            Some(LogisticsBlock::DirectionLiquidBridge(config)) => Some(config.timer_flow),
            _ => None,
        };
        let requirements: Vec<_> = block
            .requirements
            .iter()
            .map(|stack| {
                (
                    stack.item,
                    world.items[stack.item as usize].name.as_str(),
                    content.name(ContentType::Item, stack.item),
                    stack.amount,
                )
            })
            .collect();
        eprintln!(
            "[BlockDefinitionTrace] frame={frame} requested={requested:?} id={} object={} name={:?} declared_subclass={:?} logistics={definition:?} requirements={requirements:?} health={} size={} category={:?} build_visibility={:?} always_unlocked={} has_items={} item_capacity={} has_liquids={} outputs_liquid={} liquid_capacity={} liquid_pressure={} timers={} flow_timer={flow_timer:?} display_flow={} building_cache_layer={:?} no_side_blend={} rotate={} update={} ambient_sound={:?} ambient_sound_volume={}",
            block.id,
            block.reference().object_id(),
            block.name,
            block.subclass,
            block.health,
            block.size,
            block.category,
            block.build_visibility,
            block.always_unlocked,
            block.has_items,
            block.item_capacity,
            block.has_liquids,
            block.outputs_liquid,
            block.liquid_capacity,
            block.liquid_pressure,
            block.timers,
            block.display_flow,
            block.building_cache_layer,
            block.no_side_blend,
            block.rotate,
            block.update,
            block.ambient_sound,
            block.ambient_sound_volume,
        );
    }
}
