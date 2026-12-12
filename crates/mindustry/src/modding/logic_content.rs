// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/logic/{MemoryBlock,SwitchBlock,MessageBlock,LogicDisplay}.java
// Source: core/src/mindustry/world/blocks/logic/{CanvasBlock,TileableLogicDisplay}.java
use super::patch_fields::Field;
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::logic::{
            CanvasBlock, LogicDisplay, MemoryBlock, MessageBlock, SwitchBlock, TileableLogicDisplay,
            runtime::LogicDefinition,
        },
    },
};

mod processor;

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str,
) -> ContentRef {
    let mut base = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::LogicBlock => ("LogicBlock", Some(processor::construct(&mut base))),
        BlockClass::MemoryBlock => {
            let memory = MemoryBlock::default();
            memory.apply(&mut base);
            ("MemoryBlock", Some(LogicDefinition::Memory(memory)))
        }
        BlockClass::SwitchBlock => {
            // SwitchBuild stores its Boolean configuration on Building.enabled.
            SwitchBlock::apply(&mut base);
            ("SwitchBlock", None)
        }
        BlockClass::MessageBlock => {
            let message = MessageBlock::default();
            message.apply(&mut base);
            ("MessageBlock", Some(LogicDefinition::Message(message)))
        }
        BlockClass::CanvasBlock => {
            let canvas = CanvasBlock::default();
            canvas.apply(&mut base);
            ("CanvasBlock", Some(LogicDefinition::Canvas(canvas)))
        }
        BlockClass::LightBlock => {
            let light = crate::world::blocks::power::LightBlock::default();
            light.apply(&mut base);
            ("LightBlock", Some(LogicDefinition::Light(light)))
        }
        BlockClass::TileableLogicDisplay => {
            let tileable = TileableLogicDisplay::default();
            tileable.apply(&mut base);
            ("TileableLogicDisplay", Some(LogicDefinition::TileableDisplay(tileable)))
        }
        BlockClass::LogicDisplay => {
            let display = LogicDisplay::default();
            display.apply(&mut base);
            ("LogicDisplay", Some(LogicDefinition::Display(display)))
        }
        _ => unreachable!(),
    };
    base.subclass = Some(subclass.into());
    let reference = world.blocks.declare(base, class);
    if let Some(definition) = definition {
        world.processors.register(&reference, definition);
    }
    reference
}

pub(super) fn begin_declaration(world: &World, reference: &ContentRef, headless: bool) {
    let Some(handle) = world.processors.definitions.get(&reference.object_id()) else { return };
    let mut definition = handle.borrow_mut();
    if let LogicDefinition::Canvas(canvas) = &mut *definition {
        // The two built-in canvases ran init before no-type mod overrides.
        // Rebuild the reverse lookup from the final palette in CanvasBlock.init.
        canvas.color_to_index.clear();
    }
    if let Some(display) = display_mut(&mut definition) {
        // Control.loadAsync sets Draw.scl from the four-pixel scale_marker.
        // Headless keeps Arc's initial value. The logic font loads after init.
        display.draw_scale = if headless { 1.0 } else { 0.25 };
    }
}

pub(super) fn read_text_limit(
    world: &World, reference: &ContentRef, value: &Jval, registry: &ContentRegistry,
) -> Result<bool, String> {
    let Some(handle) = world.processors.definitions.get(&reference.object_id()) else { return Ok(false) };
    let mut definition = handle.borrow_mut();
    let LogicDefinition::Message(message) = &mut *definition else { return Ok(false) };
    // @NoPatch restricts transactions only. Mod and map content declarations
    // both run ContentParser.readFields before the new building is created.
    Field::Usize(&mut message.max_text_length).assign(value, registry)?;
    Ok(true)
}

// Arc reads palette as int[], including negative packed RGBA values.
// CanvasPixmap uses the same bits in an unsigned word.
pub(super) fn palette_color(value: &Jval) -> Result<u32, String> {
    if let Jval::Array(names) = value {
        let mut bits = 0;
        for name in names {
            let Jval::String(name) = name else {
                return Err("Integer bitfield values must all be strings".into());
            };
            bits |= super::block_content_fields::env_bits(name)?;
        }
        return Ok(bits as u32);
    }
    Ok(super::patch_fields::integer(value)? as u32)
}

fn display_mut(definition: &mut LogicDefinition) -> Option<&mut LogicDisplay> {
    match definition {
        LogicDefinition::Display(display) => Some(display),
        LogicDefinition::TileableDisplay(tileable) => Some(&mut tileable.display),
        _ => None,
    }
}

pub(super) fn field<'a>(
    definition: &'a mut LogicDefinition, name: &str,
) -> Result<Option<Field<'a>>, String> {
    Ok(Some(match (definition, name) {
        (LogicDefinition::Processor(config), name) => return Ok(processor::field(config, name)),
        (LogicDefinition::Memory(memory), "memoryCapacity") => Field::Usize(&mut memory.memory_capacity),
        (LogicDefinition::Message(_), "maxTextLength") => {
            return Err("Cannot patch @NoPatch field: maxTextLength".into());
        }
        (LogicDefinition::Message(message), "maxNewlines") => Field::I32(&mut message.max_newlines),
        (LogicDefinition::Light(light), "brightness") => Field::F32(&mut light.brightness),
        (LogicDefinition::Light(light), "radius") => Field::F32(&mut light.radius),
        (LogicDefinition::Canvas(canvas), "canvasSize") => Field::I32(&mut canvas.canvas_size),
        (LogicDefinition::Canvas(canvas), "padding") => Field::F32(&mut canvas.padding),
        (LogicDefinition::Canvas(canvas), "palette") => Field::CanvasPalette(&mut canvas.palette),
        (LogicDefinition::Canvas(canvas), "bitsPerPixel") => Field::Usize(&mut canvas.bits_per_pixel),
        (LogicDefinition::TileableDisplay(tileable), "maxDisplayDimensions") => {
            Field::I32(&mut tileable.max_display_dimensions)
        }
        (LogicDefinition::TileableDisplay(tileable), "frameSize") => Field::I32(&mut tileable.frame_size),
        (definition, name) => {
            let Some(display) = display_mut(definition) else { return Ok(None) };
            match name {
                "displaySize" => Field::I32(&mut display.display_size),
                "maxSides" => Field::I32(&mut display.max_sides),
                "scaleFactor" => Field::F32(&mut display.scale_factor),
                "backgroundColor" => Field::Color(&mut display.background_color),
                _ => return Ok(None),
            }
        }
    }))
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let base = world.blocks.resolve_mut(reference);
    let mut definition = world.processors.definitions.get(&reference.object_id()).map(|handle| handle.borrow_mut());
    match definition.as_deref_mut() {
        Some(LogicDefinition::Processor(_) | LogicDefinition::Memory(_) | LogicDefinition::Message(_)) => {}
        Some(LogicDefinition::Canvas(canvas)) => {
            base.initialize_content(&world.items, &world.liquids, false);
            canvas.init(base);
            return true;
        }
        Some(LogicDefinition::TileableDisplay(tileable)) => {
            base.initialize_content(&world.items, &world.liquids, false);
            // The inherited LogicDisplay.init runs before any placed building
            // joins its neighbors through the existing proximity callbacks.
            tileable.display.init(base);
            return true;
        }
        Some(LogicDefinition::Display(display)) => {
            base.initialize_content(&world.items, &world.liquids, false);
            display.init(base);
            return true;
        }
        // LightBlock sets its radius and clipping before Block.init.
        Some(LogicDefinition::Light(light)) => light.init(base),
        None if base.switch.is_some() => {}
        _ => return false,
    }
    // These classes inherit Block.init and have no UnlockableContent configuration handler.
    base.initialize_content(&world.items, &world.liquids, false);
    true
}
