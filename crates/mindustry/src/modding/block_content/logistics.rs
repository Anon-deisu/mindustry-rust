// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/{distribution,liquid}/*.java
// Source: core/src/mindustry/world/blocks/sandbox/{ItemSource,ItemVoid,LiquidSource,LiquidVoid}.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    entities::{CombatWorld, bullet::BulletDefinition},
    io::json_reader::Jval,
    modding::{conveyor_content, liquid_content, patch_bullets},
    world::{
        BlockClass,
        blocks::{
            distribution::{
                mass_driver_runtime,
                runtime::{LogisticsBlock, LogisticsBlockKind as Kind},
                transport_init,
            },
            sandbox,
        },
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
    combat: Option<&mut CombatWorld>,
) -> Result<ContentRef, String> {
    let mut driver_combat = None;
    let definition = match class {
        BlockClass::Conveyor | BlockClass::ArmoredConveyor => {
            let (base, definition) =
                conveyor_content::construct(id, name, class == BlockClass::ArmoredConveyor);
            return Ok(super::install_logistics(world, class, base, definition));
        }
        BlockClass::LiquidBlock
        | BlockClass::Conduit
        | BlockClass::ArmoredConduit
        | BlockClass::LiquidRouter
        | BlockClass::LiquidJunction => {
            let short_name = class.java_name().unwrap().rsplit('.').next().unwrap();
            let (base, definition) = liquid_content::construct(short_name, id, name);
            return Ok(super::install_logistics(world, class, base, definition));
        }
        BlockClass::ItemBridge => LogisticsBlock::ItemBridge(Default::default()),
        BlockClass::BufferedItemBridge => LogisticsBlock::BufferedItemBridge(Default::default()),
        BlockClass::LiquidBridge => LogisticsBlock::LiquidBridge(Default::default()),
        BlockClass::DirectionBridge => LogisticsBlock::DirectionBridge(Default::default()),
        BlockClass::DuctBridge => LogisticsBlock::DuctBridge(Default::default()),
        BlockClass::DirectionLiquidBridge => {
            LogisticsBlock::DirectionLiquidBridge(Default::default())
        }
        BlockClass::DirectionalUnloader => LogisticsBlock::DirectionalUnloader(Default::default()),
        BlockClass::Duct => LogisticsBlock::Duct(Default::default()),
        BlockClass::DuctJunction => LogisticsBlock::DuctJunction(Default::default()),
        BlockClass::DuctRouter => LogisticsBlock::DuctRouter(Default::default()),
        BlockClass::OverflowDuct => LogisticsBlock::OverflowDuct(Default::default()),
        BlockClass::Router => LogisticsBlock::Router(Default::default()),
        BlockClass::Junction => LogisticsBlock::Junction(Default::default()),
        BlockClass::Sorter => LogisticsBlock::Sorter(Default::default()),
        BlockClass::OverflowGate => LogisticsBlock::OverflowGate(Default::default()),
        BlockClass::StackConveyor => LogisticsBlock::StackConveyor(Default::default()),
        BlockClass::StackRouter => LogisticsBlock::StackRouter(Default::default()),
        BlockClass::MassDriver => {
            driver_combat = Some(combat.ok_or("MassDriver requires the canonical CombatWorld")?);
            LogisticsBlock::MassDriver(Default::default())
        }
        BlockClass::ItemSource => LogisticsBlock::ItemSource(Default::default()),
        BlockClass::ItemVoid => LogisticsBlock::ItemVoid(sandbox::ItemVoid),
        BlockClass::LiquidSource => LogisticsBlock::LiquidSource(sandbox::LiquidSource),
        BlockClass::LiquidVoid => LogisticsBlock::LiquidVoid(sandbox::LiquidVoid),
        _ => return Err(format!("Not a transport block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    definition.apply(&mut base);
    let reference = super::install_logistics(world, class, base, definition);
    if let Some(combat) = driver_combat {
        mass_driver_runtime::register(world, combat, &reference);
    }
    Ok(reference)
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
    combat: Option<&mut CombatWorld>,
) -> Result<bool, String> {
    let id = reference.object_id();
    let mut definition = world.logistics.definitions[&id].borrow_mut();
    match (name, &mut *definition) {
        ("bullet", LogisticsBlock::MassDriver(driver)) => {
            // ContentParser constructs a fresh MassDriverBolt, rather than
            // patching the default instance already registered at install.
            let combat = combat.ok_or("MassDriver.bullet requires the canonical CombatWorld")?;
            let bullet_id = patch_bullets::allocate_mass_driver(
                value,
                registry,
                combat.special_bullets,
                combat,
                warnings,
            )?;
            let BulletDefinition::MassDriver(bolt) = &combat.bullet_types[bullet_id as usize]
            else {
                unreachable!()
            };
            driver.bullet = bolt.clone();
            world.logistics.mass_driver_bullets.insert(id, bullet_id);
        }
        ("lastBuild", definition) => {
            let bridge = match definition {
                LogisticsBlock::ItemBridge(bridge) => bridge,
                LogisticsBlock::BufferedItemBridge(config) => &mut config.bridge,
                LogisticsBlock::LiquidBridge(config) => &mut config.bridge,
                _ => return Ok(false),
            };
            if !matches!(value, Jval::Null) {
                return Err("ItemBridgeBuild requires an enclosing ItemBridge instance".into());
            }
            bridge.last_build = None;
        }
        ("otherDst" | "planFinder", config) if config.direction_bridge().is_some() => {
            return Err(format!(
                "DirectionBridge.{name} is private placement search state"
            ));
        }
        (_, config) if is_render_field(config.kind(), name) => {
            return Err(format!(
                "{:?}.{name} is resolved by the renderer, not stored on the block",
                config.kind()
            ));
        }
        _ => return Ok(false),
    }
    Ok(true)
}

// ContentRegions.loadRegions overwrites @Load fields. Conduit.load also
// rebuilds rotateRegions from the renderer's fluid animation frames.
pub(in crate::modding) fn is_render_field(kind: Kind, name: &str) -> bool {
    use Kind::*;
    matches!(
        (kind, name),
        (Conduit | ArmoredConduit, "rotateRegions")
            | (Conveyor | ArmoredConveyor | StackConveyor, "regions")
            | (
                Duct | Conduit | ArmoredConduit,
                "topRegions" | "botRegions" | "capRegion"
            )
            | (DuctJunction, "bottomRegion" | "topRegion")
            | (DuctRouter | StackRouter | OverflowDuct, "topRegion")
            | (StackRouter, "glowRegion")
            | (
                StackConveyor,
                "edgeRegion" | "stackRegion" | "glowRegion" | "edgeGlowRegion"
            )
            | (
                DirectionalUnloader,
                "centerRegion" | "topRegion" | "arrowRegion"
            )
            | (MassDriver, "baseRegion")
            | (Sorter, "cross")
            | (LiquidSource, "crossRegion" | "bottomRegion")
            | (DirectionLiquidBridge, "bottomRegion")
            | (
                DirectionBridge | DuctBridge | DirectionLiquidBridge,
                "bridgeRegion"
                    | "bridgeBotRegion"
                    | "bridgeLiquidRegion"
                    | "arrowRegion"
                    | "dirRegion",
            )
            | (
                ItemBridge | BufferedItemBridge | LiquidBridge,
                "endRegion" | "bridgeRegion" | "arrowRegion",
            )
            | (
                LiquidBlock | Conduit | ArmoredConduit | LiquidJunction | LiquidRouter,
                "liquidRegion" | "bottomRegion" | "topRegion",
            )
    )
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    use Kind::*;
    let definition = &world.logistics.definitions[&reference.object_id()];
    let kind = definition.borrow().kind();
    let base = world.blocks.resolve_mut(reference);
    match kind {
        Conveyor | ArmoredConveyor => conveyor_content::initialize(world, reference),
        LiquidBlock | LiquidRouter | LiquidJunction | Conduit | ArmoredConduit => {
            liquid_content::initialize(world, reference);
        }
        Duct => transport_init::initialize(world, reference),
        // DirectionBridge expands clipSize before Block.init derives lightClipSize.
        // DuctJunction similarly sets itemCapacity before the superclass call.
        DirectionBridge | DuctBridge | DirectionLiquidBridge | DuctJunction => {
            definition.borrow_mut().init(base);
            base.initialize_content(&world.items, &world.liquids, false);
        }
        ItemBridge | BufferedItemBridge | LiquidBridge => {
            base.initialize_content(&world.items, &world.liquids, false);
            definition.borrow_mut().init(base);
        }
        // Only Item/Liquid configuration handlers accept UnlockableContent.
        Sorter | DuctRouter | StackRouter | DirectionalUnloader | ItemSource | LiquidSource => {
            base.initialize_content(&world.items, &world.liquids, true);
        }
        Router | Junction | OverflowGate | OverflowDuct | StackConveyor | MassDriver | ItemVoid
        | LiquidVoid => base.initialize_content(&world.items, &world.liquids, false),
        _ => return Err(format!("Not a transport block: {kind:?}")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ctype::{ContentType, ContentValue},
        modding::{
            block_content_fields::read_fields,
            content_parser::{self, ContentParser},
            data::ContentAsset,
        },
        world::{
            Block, BlockStore, Building,
            blocks::{distribution::runtime::LogisticsState, liquid::LiquidWorld},
        },
    };

    fn declare(json: &str, combat: &mut CombatWorld) -> (World, ContentRef) {
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let mut world = World::new(blocks, 0, 0);
        let mut asset = ContentAsset::new("test.json", ContentType::Block, json.into());
        let pending =
            ContentParser::declare(&mut asset, 0, &mut world, None, &mut registry, Some(combat))
                .unwrap();
        let ContentValue::Block(reference) = &pending.target else {
            unreachable!()
        };
        let warnings = read_fields(
            &mut world,
            reference,
            &pending.fields,
            &registry,
            Some(combat),
        )
        .unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        content_parser::initialize(
            &mut world,
            None,
            &pending.target,
            &mut registry,
            Some(combat),
        )
        .unwrap();
        (world, reference.clone())
    }

    fn place(world: &mut World, reference: &ContentRef) {
        let mut building = Building::new(world.blocks.resolve(reference), 1, (1, 1), 0);
        let tile = world.resize(1, 1).getn_mut(0, 0);
        tile.block = reference.clone();
        tile.build = Some(building.object_ref());
        building.bind_tile_ref(tile.object_ref());
        world.buildings.insert(building.id, building);
    }

    #[test]
    fn liquid_bridges_inherit_opposite_clip_order_and_distinct_runtime_state() {
        let (mut world, reference) = declare(
            r#"{"type":"LiquidBridge","range":7,"drawLiquidLight":false,"hasPower":false,
                "arrowTimeScl":9,"subclass":"DirectionLiquidBridge"}"#,
            &mut CombatWorld::default(),
        );
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.clip_size, base.light_clip_size), (128.0, 8.0));
        assert!(base.has_liquids && base.outputs_liquid && !base.has_items && !base.has_power);
        assert_eq!(base.timers, 2);
        let definition = world.logistics.definition(&reference).unwrap();
        assert!(
            matches!(&*definition, LogisticsBlock::LiquidBridge(c) if c.bridge.arrow_time_scale == 9.0)
        );
        assert!(matches!(
            definition.state(0, &mut world.rng),
            LogisticsState::LiquidBridge(_)
        ));

        let (mut world, reference) = declare(
            r#"{"type":"DirectionLiquidBridge","range":7,"drawLiquidLight":false,
                "timers":4,"timerFlow":2,"speed":4,"liquidPadding":3}"#,
            &mut CombatWorld::default(),
        );
        let base = world.blocks.resolve(&reference);
        assert_eq!((base.clip_size, base.light_clip_size), (128.0, 128.0));
        assert_eq!((base.region_rotated1, base.liquid_capacity), (2, 20.0));
        let definition = world.logistics.definition(&reference).unwrap();
        assert!(
            matches!(&*definition, LogisticsBlock::DirectionLiquidBridge(c) if c.speed == 4.0 && c.liquid_padding == 3.0)
        );
        assert!(matches!(
            definition.state(0, &mut world.rng),
            LogisticsState::DirectionLiquidBridge(_)
        ));
        drop(definition);
        place(&mut world, &reference);
        world.time = 2.0;
        assert!(world.flow_timer(0, 1.0));
        assert_eq!(world.build_at(0).unwrap().timers, [0.0, 0.0, 2.0, 0.0]);
    }

    #[test]
    fn buffered_bridge_uses_the_declared_buffer_and_inherited_move_timer() {
        let (mut world, reference) = declare(
            r#"{"type":"BufferedItemBridge","bufferCapacity":1,"timers":5,
                "timerCheckMoved":3,"timerAccept":0}"#,
            &mut CombatWorld::default(),
        );
        place(&mut world, &reference);
        let handle = world.logistics.definitions[&reference.object_id()].clone();
        let definition = handle.borrow();
        let LogisticsBlock::BufferedItemBridge(config) = &*definition else {
            unreachable!()
        };
        assert_eq!(config.timer_accept, 0);
        let LogisticsState::BufferedItemBridge(mut state) = definition.state(1, &mut world.rng)
        else {
            unreachable!()
        };
        state.buffer.accept(0, 0.0);
        assert!(!state.buffer.accepts());
        state.bridge.moved = true;
        world.time = 30.0;
        assert_eq!(
            state.bridge.update_base(&config.bridge, &mut world, 0, 1.0),
            None
        );
        assert!(state.bridge.was_moved && !state.bridge.moved);
        assert_eq!(
            world.build_at(0).unwrap().timers,
            [0.0, 0.0, 0.0, 30.0, 0.0]
        );
    }

    #[test]
    fn driver_registers_its_default_bolt_then_the_declared_bolt_before_children() {
        let mut combat = CombatWorld::default();
        let (world, reference) = declare(
            r#"{"type":"MassDriver","bullet":{"damage":103,"width":14,"fragBullet":{"damage":9}}}"#,
            &mut combat,
        );
        assert_eq!(combat.bullet_types.len(), 3);
        assert_eq!(combat.bullet_types[0].damage, 75.0);
        assert_eq!(
            world.logistics.mass_driver_bullets[&reference.object_id()],
            1
        );
        let BulletDefinition::MassDriver(bolt) = &combat.bullet_types[1] else {
            unreachable!()
        };
        assert_eq!(
            (bolt.damage, bolt.width, bolt.frag_bullet),
            (103.0, 14.0, Some(2))
        );
        assert_eq!(combat.bullet_types[2].damage, 9.0);
    }
}
