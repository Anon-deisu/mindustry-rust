// Source: core/src/mindustry/world/blocks/storage/{StorageBlock,CoreBlock,Unloader}.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    entities::UnitWorld,
    io::json_reader::Jval,
    world::{
        BlockClass,
        blocks::{
            distribution::runtime::LogisticsBlock,
            storage::{CoreBlock, StorageBlock, Unloader},
        },
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let definition = match class {
        BlockClass::StorageBlock => LogisticsBlock::Storage(StorageBlock::default()),
        BlockClass::CoreBlock => LogisticsBlock::Core(CoreBlock::default()),
        BlockClass::Unloader => LogisticsBlock::Unloader(Unloader::default()),
        _ => return Err(format!("Not a storage block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    definition.apply(&mut base);
    if class == BlockClass::Unloader {
        // Item configuration is registered in the constructor, but Block.init
        // exposes it to logic only after the declaration fields are read.
        base.logic_configurable = false;
    }
    Ok(super::install_logistics(world, class, base, definition))
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    _value: &Jval,
    _registry: &ContentRegistry,
    _warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let definition = world.logistics.definitions[&reference.object_id()].borrow();
    match (&*definition, name) {
        (LogisticsBlock::Core(_), "thruster1" | "thruster2")
        | (LogisticsBlock::Unloader(_), "centerRegion") => {
            // ContentRegions.loadRegions replaces these @Load fields in Block.load.
            // CoreRegions and the Unloader renderer perform that atlas lookup.
            Err(format!("Texture region '{name}' is assigned by Block.load"))
        }
        _ => Ok(false),
    }
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let definition = world.logistics.definitions[&reference.object_id()].borrow();
    let base = world.blocks.resolve_mut(reference);
    let item_configuration = match &*definition {
        LogisticsBlock::Core(core) => {
            core.init(base);
            false
        }
        LogisticsBlock::Storage(_) => false,
        // UnloaderBuild iterates the current World item ordinals directly,
        // rather than retaining Java's allItems array across content changes.
        LogisticsBlock::Unloader(_) => true,
        _ => return Err(format!("Not a storage block: '{}'", base.name)),
    };
    base.initialize_content(&world.items, &world.liquids, item_configuration);
    Ok(())
}

pub(super) fn post_init(
    world: &mut World,
    reference: &ContentRef,
    units: Option<&mut UnitWorld>,
) -> Result<(), String> {
    let definition = world.logistics.definitions[&reference.object_id()].borrow();
    if let LogisticsBlock::Core(core) = &*definition {
        core.post_init(
            world.blocks.resolve(reference),
            units.ok_or("CoreBlock.postInit requires the spawn unit owner")?,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::{Blocks, Planets, UnitTypes},
        core::ContentLoader,
        ctype::ContentType,
        modding::{
            content_parser::{self, ContentParser},
            data::ContentAsset,
            data_patcher::PatchTarget,
        },
        type_::UnitType,
        world::{blocks::distribution::runtime::LogisticsState, meta::BlockFlag},
    };

    fn declare(
        world: &mut World,
        registry: &mut ContentRegistry,
        filename: &str,
        json: &str,
    ) -> ContentRef {
        let mut asset = ContentAsset::new(filename, ContentType::Block, json.into());
        let pending = ContentParser::declare(&mut asset, 0, world, None, registry, None).unwrap();
        registry.set_data_patch_namespace(false, world.processors.globals.vars.keys());
        let warnings = ContentParser::read_definition_fields(
            world,
            None,
            &pending.target,
            &pending.fields,
            registry,
            None,
            None,
        )
        .unwrap();
        registry.set_current_mod(None);
        assert!(warnings.is_empty(), "{warnings:?}");
        let PatchTarget::Block(reference) = pending.target else {
            panic!("expected a block declaration");
        };
        assert_eq!(registry.block_reference(pending.key.id), reference);
        reference
    }

    #[test]
    fn core_uses_declared_size_and_spawn_unit_in_distinct_init_phases() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let core = declare(
            &mut world,
            &mut loader.registry,
            "hub.json",
            r#"{"type":"CoreBlock","size":4,"coreMerge":false,"unitType":"beta",
                "shownPlanets":["serpulo"],"captureInvicibility":45,"launchEffect":"spawn",
                "launchSound":"click","landSoundVolume":0.5,"landZoomInterp":"linear"}"#,
        );
        assert_eq!(world.blocks.class(&core), BlockClass::CoreBlock);
        assert!(!world.resolve_block(&core).emit_light);
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            loader.registry.count(ContentType::Unit),
        );
        let mut spawn = UnitType::new(UnitTypes::BETA, "beta");
        spawn.shown_planets.insert(Planets::EREKIR);
        units.unit_types.insert(spawn.id, spawn.into());
        content_parser::initialize(
            &mut world,
            Some(&mut units),
            &PatchTarget::Block(core.clone()),
            &mut loader.registry,
            None,
        )
        .unwrap();
        let block = world.resolve_block(&core);
        assert_eq!((block.light_radius, block.light_clip_size), (110.0, 220.0));
        assert_eq!(block.fog_radius, 54);
        assert!(block.flags.contains(&BlockFlag::HasFogRadius));
        let definition = world.logistics.definition(&core).unwrap();
        let LogisticsBlock::Core(config) = &*definition else {
            panic!("expected CoreBlock");
        };
        assert!(!config.storage.core_merge);
        assert_eq!(config.capture_invincibility, 45.0);
        assert_eq!(config.launch_effect, "spawn");
        assert_eq!(config.launch_sound, "click");
        assert_eq!(config.land_sound_volume, 0.5);
        assert_eq!(config.land_zoom_interp.apply(0.5), 0.5);
        assert_eq!(
            units.unit_type(UnitTypes::BETA).shown_planets,
            [Planets::SERPULO, Planets::EREKIR].into()
        );
    }

    #[test]
    fn anonymous_core_override_uses_the_live_definition_and_preserves_larger_fog() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let core = world.block_ref(Blocks::CORE_SHARD);
        assert!(matches!(
            world.blocks.class(&core),
            BlockClass::Anonymous(_)
        ));
        let block = world.resolve_block_mut(&core);
        block.subclass = Some("Unloader".into());
        block.size = 6;
        block.fog_radius = 90;
        content_parser::initialize_init(
            &mut world,
            None,
            &PatchTarget::Block(core.clone()),
            &mut loader.registry,
            None,
        )
        .unwrap();
        let block = world.resolve_block(&core);
        assert_eq!((block.light_radius, block.light_clip_size), (150.0, 300.0));
        assert_eq!(block.fog_radius, 90);
        assert!(!block.logic_configurable);
    }

    #[test]
    fn storage_and_unloader_keep_their_deferred_fields_and_build_states() {
        let mut loader = ContentLoader::new();
        let mut world = loader.create_base_content().unwrap().world;
        let store = declare(
            &mut world,
            &mut loader.registry,
            "silo.json",
            r#"{"type":"StorageBlock","coreMerge":false,"itemCapacity":450}"#,
        );
        let unloader = declare(
            &mut world,
            &mut loader.registry,
            "output.json",
            r#"{"type":"Unloader","speed":3.5,"allowCoreUnload":false,"health":125}"#,
        );
        assert!(!world.resolve_block(&unloader).logic_configurable);
        for reference in [&store, &unloader] {
            content_parser::initialize(
                &mut world,
                None,
                &PatchTarget::Block(reference.clone()),
                &mut loader.registry,
                None,
            )
            .unwrap();
        }
        let block = world.resolve_block(&store);
        assert_eq!(block.item_capacity, 450);
        assert!(block.separate_item_capacity && block.flags.contains(&BlockFlag::Synced));
        let definition = world.logistics.definition(&store).unwrap();
        assert!(matches!(&*definition, LogisticsBlock::Storage(v) if !v.core_merge));
        assert!(matches!(
            definition.state(world.item_count, &mut world.rng),
            LogisticsState::Storage { linked_core: None }
        ));
        let block = world.resolve_block(&unloader);
        assert_eq!((block.health, block.item_capacity), (125, 0));
        assert!(block.logic_configurable && block.clear_on_double_tap);
        let definition = world.logistics.definition(&unloader).unwrap();
        assert!(
            matches!(&*definition, LogisticsBlock::Unloader(v) if v.speed == 3.5 && !v.allow_core_unload)
        );
        assert!(matches!(
            definition.state(world.item_count, &mut world.rng),
            LogisticsState::Unloader(_)
        ));
    }
}
