// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PointDefenseTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/TractorBeamTurret.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    world::{
        Block, BlockClass,
        blocks::defense::turrets::{
            ContinuousLiquidTurret, ContinuousTurret, ItemTurret, LaserTurret, LiquidTurret,
            PayloadAmmoTurret, PointDefenseTurret, PowerTurret, TractorBeamTurret, TurretDefinition,
        },
        meta::BlockFlag,
    },
};

pub(super) fn construct_standard(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Option<ContentRef> {
    let mut block = Block::new(id, name);
    let (subclass, definition) = match class {
        BlockClass::ItemTurret => ("ItemTurret", TurretDefinition::Item(ItemTurret::new(&mut block))),
        BlockClass::PowerTurret => ("PowerTurret", TurretDefinition::Power(PowerTurret::new(&mut block))),
        BlockClass::LiquidTurret => ("LiquidTurret", TurretDefinition::Liquid(LiquidTurret::new(&mut block))),
        BlockClass::ContinuousTurret => (
            "ContinuousTurret",
            TurretDefinition::Continuous(ContinuousTurret::new(&mut block)),
        ),
        BlockClass::ContinuousLiquidTurret => (
            "ContinuousLiquidTurret",
            TurretDefinition::ContinuousLiquid(ContinuousLiquidTurret::new(&mut block)),
        ),
        BlockClass::LaserTurret => ("LaserTurret", TurretDefinition::Laser(LaserTurret::new(&mut block))),
        BlockClass::PayloadAmmoTurret => (
            "PayloadAmmoTurret",
            TurretDefinition::PayloadAmmo(PayloadAmmoTurret::new(&mut block)),
        ),
        _ => return None,
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.defense.turrets.register(&reference, definition);
    Some(reference)
}

pub(super) fn initialize_standard(
    world: &mut World,
    reference: &ContentRef,
    bullets: Option<&[crate::entities::bullet::BulletDefinition]>,
) -> bool {
    let Some(definition) = world.defense.turrets.blocks.get(&reference.object_id()) else {
        return false;
    };
    let block = world.blocks.resolve_mut(reference);
    let mut initialized = false;
    match &mut *definition.borrow_mut() {
        TurretDefinition::Item(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.turret.init(block)
        },
        TurretDefinition::Power(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.turret.init(block)
        },
        TurretDefinition::Liquid(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.turret.init(block)
        },
        TurretDefinition::Continuous(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.turret.init(block)
        },
        TurretDefinition::ContinuousLiquid(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.continuous.turret.init(block)
        },
        TurretDefinition::Laser(config) => if let Some(bullets) = bullets {
            config.init(block, bullets, |block| {
                block.initialize_content(&world.items, &world.liquids, false);
                initialized = true;
            })
        } else {
            config.power.turret.init(block)
        },
        TurretDefinition::PayloadAmmo(config) => if let Some(bullets) = bullets {
            config.init(block, bullets)
        } else {
            config.turret.init(block)
        },
        TurretDefinition::Base(_) => return false,
    }
    if !initialized {
        block.initialize_content(&world.items, &world.liquids, false);
    }
    true
}

pub(super) fn finalize_standard(world: &mut World, bullets: &[crate::entities::bullet::BulletDefinition]) {
    let references: Vec<_> = world
        .defense
        .turrets
        .blocks
        .values()
        .map(|definition| definition.content_ref().clone())
        .filter(|reference| {
            matches!(
                world.blocks.class(reference),
                BlockClass::ItemTurret
                    | BlockClass::PowerTurret
                    | BlockClass::LiquidTurret
                    | BlockClass::ContinuousTurret
                    | BlockClass::ContinuousLiquidTurret
                    | BlockClass::LaserTurret
                    | BlockClass::PayloadAmmoTurret
            )
        })
        .collect();
    for reference in references {
        initialize_standard(world, &reference, Some(bullets));
    }
}

pub(super) fn construct_point(world: &mut World, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let turret = PointDefenseTurret::new(&mut block);
    block.subclass = Some("PointDefenseTurret".into());
    let reference = world.blocks.declare(block, BlockClass::PointDefenseTurret);
    world.defense.turrets.register_point(&reference, turret);
    reference
}

pub(super) fn construct_tractor(
    world: &mut World,
    id: ContentId,
    name: &str,
    registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let turret = TractorBeamTurret::new(&mut block, registry);
    block.subclass = Some("TractorBeamTurret".into());
    let reference = world.blocks.declare(block, BlockClass::TractorBeamTurret);
    world.defense.turrets.register_tractor(&reference, turret);
    reference
}

// Segment and Parallax have already run init. Reopen the values derived
// from range, size and requirements before any of the deferred reads.
pub(super) fn begin_override(world: &mut World, reference: &ContentRef) {
    let id = reference.object_id();
    let turrets = &world.defense.turrets;
    if !matches!(world.blocks.class(reference), BlockClass::Anonymous(_))
        || !(turrets.point_blocks.contains_key(&id) || turrets.tractor_blocks.contains_key(&id))
    {
        return;
    }
    let block = world.blocks.resolve_mut(reference);
    block.place_overlap_range = 50.0;
    block.fog_radius = -1;
    block.flags.retain(|flag| *flag != BlockFlag::HasFogRadius);
    block.clip_size = -1.0;
    block.light_clip_size = 0.0;
    block.liquid_capacity = -1.0;
    block.health = -1;
    block.build_time = -1.0;
    block.destroy_sound_choices = Default::default();
    block.place_sound = "unset".into();
    block.break_sound = "unset".into();
}

// Block.load and @Load replace these fields. The drawing code resolves
// the regions from the atlas using the final block name and size.
pub(super) fn read_region(
    tractor: bool, name: &str, value: &Jval, headless: bool,
) -> Result<bool, String> {
    match name {
        "baseRegion" | "uiIcon" | "fullIcon" => {}
        "laser" | "laserStart" | "laserEnd" if tractor => {}
        "region" | "customShadowRegion" | "teamRegion" | "teamRegions"
        | "variantRegions" | "variantShadowRegions" => {
            return super::door_content::read_region(name, value, headless);
        }
        _ => return Ok(false),
    }
    if !headless {
        super::patch_fields::string(value)?;
    }
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    // Built-in overrides have anonymous classes but share these definitions.
    let turrets = &world.defense.turrets;
    let id = reference.object_id();
    if let Some(turret) = turrets.point_blocks.get(&id) {
        let block = world.blocks.resolve_mut(reference);
        turret.borrow_mut().init(block);
        block.initialize_content(&world.items, &world.liquids, false);
    } else if let Some(turret) = turrets.tractor_blocks.get(&id) {
        let block = world.blocks.resolve_mut(reference);
        turret.borrow_mut().init(block, |block| {
            block.initialize_content(&world.items, &world.liquids, false);
        });
    } else {
        return false;
    }
    true
}
