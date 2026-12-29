// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/logic/*.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_blocks::BlockPatch,
        patch_fields::{Field, PatchObject},
    },
    world::{
        Block, BlockClass,
        blocks::logic::{SwitchBlock, TileableLogicDisplay, runtime::LogicDefinition},
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let definition = match class {
        BlockClass::CanvasBlock => LogicDefinition::Canvas(Default::default()),
        BlockClass::LogicBlock => LogicDefinition::Processor(Default::default()),
        BlockClass::LogicDisplay => LogicDefinition::Display(Default::default()),
        BlockClass::MemoryBlock => LogicDefinition::Memory(Default::default()),
        BlockClass::MessageBlock => LogicDefinition::Message(Default::default()),
        BlockClass::TileableLogicDisplay => LogicDefinition::TileableDisplay(Default::default()),
        BlockClass::SwitchBlock => {
            // SwitchBuild uses Building.enabled rather than a separate processor state.
            let mut base = super::base(class, id, name);
            SwitchBlock::apply(&mut base);
            return Ok(world.blocks.declare(base, class));
        }
        _ => return Err(format!("Not a logic block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    match &definition {
        LogicDefinition::Canvas(config) => config.apply(&mut base),
        LogicDefinition::Processor(config) => config.apply(&mut base),
        LogicDefinition::Display(config) => config.apply(&mut base),
        LogicDefinition::Memory(config) => config.apply(&mut base),
        LogicDefinition::Message(config) => config.apply(&mut base),
        LogicDefinition::TileableDisplay(config) => config.apply(&mut base),
        LogicDefinition::Light(_) => unreachable!(),
    }
    let reference = world.blocks.declare(base, class);
    world.processors.register(&reference, definition);
    Ok(reference)
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    if world.blocks.resolve(reference).switch.is_some() {
        if name == "onRegion" {
            return Err(format!("Unmapped SwitchBlock field '{name}'"));
        }
        return Ok(false);
    }
    let mut definition = world.processors.definitions[&reference.object_id()].borrow_mut();
    match (&mut *definition, name) {
        (LogicDefinition::Canvas(config), "colorToIndex") => {
            config.color_to_index = color_index(value, registry, warnings)?;
        }
        (
            LogicDefinition::Canvas(_),
            "side1" | "side2" | "corner1" | "corner2" | "previewPixmap" | "previewTexture"
            | "tempBlend",
        ) => return Err(format!("Unmapped CanvasBlock field '{name}'")),
        (LogicDefinition::TileableDisplay(_), "tileRegion" | "backRegion") => {
            return Err(format!("Unmapped TileableLogicDisplay field '{name}'"));
        }
        // @NoPatch only applies to DataPatcher, not declaration reads.
        (LogicDefinition::Message(config), "maxTextLength") => {
            assign_declared(
                Field::Usize(&mut config.max_text_length),
                value,
                registry,
                warnings,
            )?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

// Deferred declarations and DataPatcher resolve the same objects and fields.
impl BlockPatch for LogicDefinition {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match (self, name) {
            (LogicDefinition::Canvas(config), "padding") => Field::F32(&mut config.padding),
            (LogicDefinition::Canvas(config), "canvasSize") => Field::I32(&mut config.canvas_size),
            (LogicDefinition::Canvas(config), "bitsPerPixel") => {
                Field::Usize(&mut config.bits_per_pixel)
            }
            (LogicDefinition::Canvas(config), "palette") => Field::PackedInts(&mut config.palette),
            (LogicDefinition::Processor(config), "maxInstructionScale") => {
                Field::I32(&mut config.max_instruction_scale)
            }
            (LogicDefinition::Processor(config), "instructionsPerTick") => {
                Field::I32(&mut config.instructions_per_tick)
            }
            (LogicDefinition::Processor(config), "maxInstructionsPerTick") => {
                Field::I32(&mut config.max_instructions_per_tick)
            }
            (LogicDefinition::Processor(config), "range") => Field::F32(&mut config.range),
            (LogicDefinition::Memory(config), "memoryCapacity") => {
                Field::Usize(&mut config.memory_capacity)
            }
            (LogicDefinition::Message(_), "maxTextLength") => {
                return Err("Field 'maxTextLength' cannot be edited (@NoPatch)".into());
            }
            (LogicDefinition::Message(config), "maxNewlines") => {
                Field::I32(&mut config.max_newlines)
            }
            (LogicDefinition::TileableDisplay(config), "maxDisplayDimensions") => {
                Field::I32(&mut config.max_display_dimensions)
            }
            (LogicDefinition::TileableDisplay(config), "frameSize") => {
                Field::I32(&mut config.frame_size)
            }
            (LogicDefinition::Light(config), "brightness") => Field::F32(&mut config.brightness),
            (LogicDefinition::Light(config), "radius") => Field::F32(&mut config.radius),
            (
                LogicDefinition::Display(display)
                | LogicDefinition::TileableDisplay(TileableLogicDisplay { display, .. }),
                _,
            ) => match name {
                "maxSides" => Field::I32(&mut display.max_sides),
                "displaySize" => Field::I32(&mut display.display_size),
                "scaleFactor" => Field::F32(&mut display.scale_factor),
                "backgroundColor" => Field::Color(&mut display.background_color),
                _ => return base.field(name),
            },
            _ => return base.field(name),
        })
    }
}

// Arc Json.readValue reflects IntIntMap fields, unlike the ObjectIntMap key/value
// parser. CanvasBlock.init then adds the palette to this map without clearing it.
fn color_index(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<std::collections::HashMap<u32, i32>, String> {
    let Jval::Object(entries) = value else {
        return Err("CanvasBlock.colorToIndex requires an IntIntMap object".into());
    };
    let mut keys = Vec::new();
    let mut values = vec![0; 64]; // IntIntMap() allocates 64 slots.
    let mut has_zero = false;
    let mut zero = 0;
    for (name, value) in entries {
        let field = match name.as_str() {
            "keyTable" => Field::I32Vec(&mut keys),
            "valueTable" => Field::I32Vec(&mut values),
            "zeroValue" => Field::I32(&mut zero),
            "hasZeroValue" => Field::Bool(&mut has_zero),
            "size" | "loadFactor" | "threshold" | "shift" | "mask" => {
                return Err(format!("Unmapped IntIntMap layout field '{name}'"));
            }
            _ => continue,
        };
        assign_declared(field, value, registry, warnings)?;
    }
    let mut map = std::collections::HashMap::new();
    if has_zero {
        map.insert(0, zero);
    }
    for (i, key) in keys.into_iter().enumerate() {
        if key != 0 {
            let index = values.get(i).ok_or("IntIntMap entry outside valueTable")?;
            map.insert(key as u32, *index);
        }
    }
    Ok(map)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let base = world.blocks.resolve_mut(reference);
    // None of the logic configurations accept UnlockableContent. Both Java
    // init overrides modify clipSize only after Block.init derived lightClipSize.
    base.initialize_content(&world.items, &world.liquids, false);
    if base.switch.is_some() {
        return Ok(());
    }
    let mut definition = world.processors.definitions[&reference.object_id()].borrow_mut();
    match &mut *definition {
        LogicDefinition::Canvas(canvas) => canvas.init(base),
        LogicDefinition::TileableDisplay(display) => display.init(base),
        LogicDefinition::Display(display) => {
            base.clip_size = base
                .clip_size
                .max(display.scale_factor * 0.25 * display.display_size as f32);
        }
        LogicDefinition::Processor(_)
        | LogicDefinition::Memory(_)
        | LogicDefinition::Message(_) => {}
        LogicDefinition::Light(_) => return Err("LightBlock uses the power initializer".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ctype::{ContentType, ContentValue},
        modding::{
            content_parser::{self, ContentParser},
            data::ContentAsset,
        },
        world::{Block, BlockStore, Building, blocks::logic::runtime::LogicState},
    };

    fn declare(json: &str) -> (World, ContentRef) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, 0, 0);
        let mut asset = ContentAsset::new("test.json", ContentType::Block, json.into());
        let pending =
            ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, None).unwrap();
        let warnings = ContentParser::read_definition_fields(
            &mut world,
            None,
            &pending.target,
            &pending.fields,
            &registry,
            None,
            None,
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        content_parser::initialize(&mut world, None, &pending.target, &mut registry, None).unwrap();
        let ContentValue::Block(reference) = pending.target else {
            unreachable!()
        };
        let build = Building::new(world.blocks.resolve(&reference), 1, (0, 0), 0);
        world
            .processors
            .created(&build.reference, &reference, false);
        world.buildings.insert(build.id, build);
        (world, reference)
    }

    #[test]
    fn patch_updates_live_logic_definitions_and_restores_them_in_place() {
        use crate::{
            content::{Blocks, SectorPresets},
            core::ContentLoader,
            modding::{
                data::PatchAsset,
                data_patcher::{DataPatcher, PatchContext},
            },
        };
        let mut loader = ContentLoader::new();
        let mut base = loader.create_base_content().unwrap();
        let memory = base.world.block_ref(Blocks::MEMORY_CELL);
        let definition = |block| {
            base.world.processors.definitions[&base.world.block_ref(block).object_id()].clone()
        };
        let message = definition(Blocks::MESSAGE);
        let processor = definition(Blocks::MICRO_PROCESSOR);
        let tile = definition(Blocks::TILE_LOGIC_DISPLAY);
        let canvas = definition(Blocks::CANVAS);
        let values = || {
            let LogicDefinition::Message(msg) = &*message.borrow() else {
                unreachable!()
            };
            let LogicDefinition::Processor(cpu) = &*processor.borrow() else {
                unreachable!()
            };
            let LogicDefinition::TileableDisplay(panel) = &*tile.borrow() else {
                unreachable!()
            };
            let LogicDefinition::Canvas(canvas) = &*canvas.borrow() else {
                unreachable!()
            };
            (
                msg.max_newlines,
                msg.max_text_length,
                cpu.instructions_per_tick,
                panel.frame_size,
                panel.display.display_size,
                canvas.palette.clone(),
            )
        };
        let original = values();
        let mut context = PatchContext {
            world: &mut base.world,
            units: None,
            combat: None,
            effects: None,
            weather: None,
            registry: &mut loader.registry,
            planets: &mut base.planets,
            sector_presets: &mut SectorPresets {
                all: vec![],
                submissions: Default::default(),
            },
            headless: true,
            editor: false,
            planet: None,
            world_lifecycle: None,
            content_array_fix: Default::default(),
        };
        let mut patcher = DataPatcher::default();
        let mut patches = vec![PatchAsset::new(
            "block.memory-cell.memoryCapacity: 99\n\
             block.message.maxNewlines: 5\n\
             block.message.maxTextLength: 17\n\
             block.micro-processor.instructionsPerTick: 3\n\
             block.tile-logic-display.frameSize: 4\n\
             block.tile-logic-display.displaySize: 38\n\
             block.canvas.palette: [-1, 10, 20, 30]\n\
             block.canvas.palette.1: -2"
                .into(),
            || "logic".into(),
        )];
        let report = patcher.apply(&mut patches, &mut [], &mut context).unwrap();
        assert!(report.unimplemented.is_empty(), "{report:?}");
        assert_eq!(report.warnings.len(), 1, "{report:?}");
        assert!(report.warnings[0].contains("@NoPatch"));
        assert_eq!(
            values(),
            (
                5,
                original.1,
                3,
                4,
                38,
                vec![u32::MAX, u32::MAX - 1, 20, 30]
            )
        );
        assert_eq!(context.world.processors.memory_capacity(&memory), 99.0);
        let build = Building::new(context.world.resolve_block(&memory), 1, (0, 0), 0);
        context
            .world
            .processors
            .created(&build.reference, &memory, false);
        patcher.unapply(&mut context).unwrap();
        assert_eq!(values(), original);
        assert_eq!(context.world.processors.memory_capacity(&memory), 64.0);
        let LogicState::Memory(state) = &context.world.processors.states[&build.id] else {
            unreachable!()
        };
        assert_eq!(state.memory.len(), 99);
    }

    #[test]
    fn canvas_init_uses_deferred_palette_before_constructing_pixel_storage() {
        let (world, reference) = declare(
            r#"{
            "type":"CanvasBlock","size":2,"padding":-2.5,"canvasSize":3,
            "bitsPerPixel":8,"palette":[-1,10,20,30,-1],
            "colorToIndex":{"hasZeroValue":true,"zeroValue":2}
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.clip_size, base.light_clip_size), (18.5, 16.0));
        let definition = world.processors.definitions[&reference.object_id()].borrow();
        let LogicDefinition::Canvas(canvas) = &*definition else {
            unreachable!()
        };
        assert_eq!(canvas.bits_per_pixel, 3);
        assert_eq!(canvas.color_to_index[&u32::MAX], 4);
        assert_eq!(canvas.color_to_index[&0], 2);
        let LogicState::Canvas(build) = &world.processors.states[&0] else {
            unreachable!()
        };
        assert_eq!(build.data.len(), 4);
    }

    #[test]
    fn displays_apply_inherited_fields_and_clip_after_block_init() {
        let (world, reference) =
            declare(r#"{"type":"LogicDisplay","displaySize":128,"scaleFactor":2}"#);
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.clip_size, base.light_clip_size), (64.0, 8.0));
        let (world, reference) = declare(
            r#"{
            "type":"TileableLogicDisplay","maxSides":18,"displaySize":160,"scaleFactor":1.5,
            "backgroundColor":"112233ff","maxDisplayDimensions":9,"frameSize":4,
            "allowRectanglePlacement":false
        }"#,
        );
        let base = world.blocks.resolve(&reference);
        assert!(!base.allow_rectangle_placement);
        assert_eq!((base.clip_size, base.light_clip_size), (60.0, 8.0));
        let definition = world.processors.definitions[&reference.object_id()].borrow();
        let LogicDefinition::TileableDisplay(tile) = &*definition else {
            unreachable!()
        };
        assert_eq!(
            (
                tile.display.max_sides,
                tile.max_display_dimensions,
                tile.frame_size
            ),
            (18, 9, 4)
        );
        assert_eq!(
            tile.display.background_color,
            crate::arc::graphics::Color::rgba8888(0x112233ff)
        );
        assert_eq!(world.processors.displays, [0]);
    }

    #[test]
    fn processor_memory_and_message_use_declared_limits() {
        let (world, reference) = declare(
            r#"{
            "type":"LogicBlock","instructionsPerTick":13,"maxInstructionsPerTick":72,
            "maxInstructionScale":4,"range":135.5,"update":false
        }"#,
        );
        assert!(!world.blocks.resolve(&reference).update);
        let LogicState::Processor(processor) = &world.processors.states[&0] else {
            unreachable!()
        };
        assert_eq!(processor.ipt, 13);
        assert!(matches!(
            &*world.processors.definitions[&reference.object_id()].borrow(),
            LogicDefinition::Processor(config) if config.max_instructions_per_tick == 72
                && config.max_instruction_scale == 4 && config.range == 135.5
        ));
        let (world, _) = declare(r#"{"type":"MemoryBlock","memoryCapacity":55}"#);
        let LogicState::Memory(memory) = &world.processors.states[&0] else {
            unreachable!()
        };
        assert_eq!(memory.memory.len(), 55);
        let (world, reference) =
            declare(r#"{"type":"MessageBlock","maxTextLength":3,"maxNewlines":1}"#);
        let definition = world.processors.definitions[&reference.object_id()].borrow();
        let LogicDefinition::Message(message) = &*definition else {
            unreachable!()
        };
        assert_eq!((message.max_text_length, message.max_newlines), (3, 1));
    }

    #[test]
    fn anonymous_overrides_keep_their_original_definition_without_a_subclass_label() {
        use crate::{content::Blocks, core::ContentLoader};
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        for (id, name, value) in [
            (
                Blocks::SWITCH_BLOCK,
                "clickSound",
                Jval::String("door".into()),
            ),
            (
                Blocks::LOGIC_DISPLAY,
                "displaySize",
                Jval::Number(256.into()),
            ),
        ] {
            let reference = world.block_ref(id);
            assert!(matches!(
                world.blocks.class(&reference),
                BlockClass::Anonymous(_)
            ));
            world.blocks.resolve_mut(&reference).subclass = None;
            let target = ContentValue::Block(reference);
            let warnings = ContentParser::read_definition_fields(
                &mut world,
                None,
                &target,
                &[(name.into(), value)],
                &loader.registry,
                None,
                None,
            )
            .unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
            content_parser::initialize(&mut world, None, &target, &mut loader.registry, None)
                .unwrap();
        }
        assert_eq!(world.block(Blocks::LOGIC_DISPLAY).clip_size, 64.0);
        assert_eq!(
            world
                .block(Blocks::SWITCH_BLOCK)
                .switch
                .as_ref()
                .unwrap()
                .click_sound,
            "door"
        );
        let privileged = world.block(Blocks::WORLD_SWITCH);
        assert_eq!(privileged.configure_sound, "none");
        assert_eq!(privileged.switch.as_ref().unwrap().click_sound, "click");
    }

    #[test]
    fn switch_tap_uses_its_own_sound_not_the_configure_sound() {
        use crate::ui::fragments::block_config_fragment::{
            BlockConfigFragment, BuildingConfigCommand, BuildingConfigContext, BuildingConfigValue,
        };
        let (world, reference) = declare(r#"{"type":"SwitchBlock","clickSound":"door"}"#);
        assert_eq!(world.blocks.resolve(&reference).configure_sound, "none");
        let units = crate::entities::UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let game = crate::game::GameState::default();
        let context = BuildingConfigContext {
            units: &units,
            game: &game,
            visibility: &crate::core::logic::build_visibility_for(&world, &game, false),
            advanced_launch_pad_unlocked: false,
            planet: 0,
            sun: 0,
        };
        let unlocks = crate::ctype::RuntimeUnlockContext {
            state: &game,
            network_client: false,
            settings: &mut crate::arc::settings::Settings::new(),
            unlocked_event: |_| {},
        };
        let mut panel = BlockConfigFragment::default();
        assert!(!panel.show_config(&world, 0, &unlocks, &context));
        assert_eq!(
            panel.take_actions(),
            [BuildingConfigCommand::ConfigureWithSound {
                building: world.buildings[&0].object_ref(),
                value: BuildingConfigValue::Boolean(false),
                sound: "door".into(),
            }]
        );
    }
}
