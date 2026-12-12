// Source: core/src/mindustry/core/Control.java (platform-selected input).
use crate::native_mobile_input::NativeMobileInput;
use mindustry::{
    arc::math::Vec2,
    core::{World, simulation_events::SimulationEventBus},
    entities::{UnitRef, UnitWorld},
    game::SchematicHandle,
    input::{DesktopInput, InputHandler},
    world::build::BuildEnvironment,
};

pub(super) enum NativeInputController {
    Desktop(DesktopInput),
    Mobile(NativeMobileInput),
}
impl NativeInputController {
    pub fn new(mobile: bool, scale: f32, events: &SimulationEventBus) -> Self {
        if mobile {
            Self::Mobile(NativeMobileInput::new(scale, events))
        } else {
            Self::Desktop(DesktopInput::default())
        }
    }
    pub fn handler(&self) -> &InputHandler {
        match self {
            Self::Desktop(input) => &input.handler,
            Self::Mobile(input) => &input.controller.handler,
        }
    }
    pub fn handler_mut(&mut self) -> &mut InputHandler {
        match self {
            Self::Desktop(input) => &mut input.handler,
            Self::Mobile(input) => &mut input.controller.handler,
        }
    }
    pub fn is_mobile(&self) -> bool { matches!(self, Self::Mobile(_)) }
    pub fn as_desktop(&self) -> Option<&DesktopInput> {
        match self { Self::Desktop(input) => Some(input), Self::Mobile(_) => None }
    }
    pub fn as_desktop_mut(&mut self) -> Option<&mut DesktopInput> {
        match self { Self::Desktop(input) => Some(input), Self::Mobile(_) => None }
    }
    pub fn as_mobile(&self) -> Option<&NativeMobileInput> {
        match self { Self::Mobile(input) => Some(input), Self::Desktop(_) => None }
    }
    pub fn as_mobile_mut(&mut self) -> Option<&mut NativeMobileInput> {
        match self { Self::Mobile(input) => Some(input), Self::Desktop(_) => None }
    }
    pub fn pan_camera(&mut self, position: Vec2, cutscene: bool) -> Option<Vec2> {
        match self {
            Self::Desktop(input) => input.pan_camera(position, cutscene),
            Self::Mobile(input) => (!input.controller.handler.locked(cutscene)).then_some(position),
        }
    }
    pub fn spectate(&mut self, reference: UnitRef, world: &World, units: &UnitWorld) -> Vec2 {
        let unit = units.resolve_ref(world, &reference, None);
        let position = Vec2::new(unit.x, unit.y);
        self.handler_mut().spectating = Some(reference);
        position
    }
    pub fn last_schematic(&self) -> Option<&SchematicHandle> {
        match self {
            Self::Desktop(input) => input.last_schematic.as_ref(),
            Self::Mobile(input) => input.controller.last_schematic.as_ref(),
        }
    }
    pub fn use_schematic(&mut self, schematic: SchematicHandle, camera: Vec2,
        world: &World, environment: &BuildEnvironment<'_>, network_client: bool, check_hidden: bool) {
        match self {
            Self::Desktop(input) => input.use_schematic(&schematic.borrow(), input.raw_cursor_world,
                world, environment, network_client, check_hidden),
            Self::Mobile(input) => input.controller.use_schematic(schematic, camera,
                world, environment, network_client, check_hidden),
        }
    }
}
