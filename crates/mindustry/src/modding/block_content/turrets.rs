// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/turrets/*.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    entities::{CombatWorld, UnitWorld},
    io::json_reader::Jval,
    modding::{
        block_content_fields::assign_declared,
        patch_blocks,
        patch_fields::{Field, payload_content, string},
    },
    world::{
        Block, BlockClass,
        blocks::defense::turrets::{
            BaseTurret, ContinuousLiquidTurret, ContinuousTurret, ItemTurret, LaserTurret,
            LiquidTurret, PayloadAmmoTurret, PointDefenseTurret, PowerTurret, ReloadTurret,
            TractorBeamTurret, Turret, TurretDefinition,
        },
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
    combat: Option<&CombatWorld>,
) -> Result<ContentRef, String> {
    let placeholder = || {
        combat
            .and_then(|c| c.special_bullets)
            .map(|symbols| symbols.placeholder)
            .ok_or("ContinuousTurret requires Bullets.placeholder")
    };
    let runtime = &mut world.defense.turrets;
    let mut block = super::base(class, id, name);
    // Only Turret and its subclasses have a control unit, ammunition state
    // and a DrawBlock. The other four builds have their own runtime owners.
    let definition = match class {
        BlockClass::BaseTurret => {
            let turret = BaseTurret::new(&mut block);
            let reference = world.blocks.declare(block, class);
            runtime.register_base(&reference, turret);
            return Ok(reference);
        }
        BlockClass::ReloadTurret => {
            let turret = ReloadTurret::new(&mut block);
            let reference = world.blocks.declare(block, class);
            runtime.register_reload(&reference, turret);
            return Ok(reference);
        }
        BlockClass::PointDefenseTurret => {
            let turret = PointDefenseTurret::new(&mut block);
            let reference = world.blocks.declare(block, class);
            runtime.register_point(&reference, turret);
            return Ok(reference);
        }
        BlockClass::TractorBeamTurret => {
            let turret = TractorBeamTurret::new(&mut block);
            let reference = world.blocks.declare(block, class);
            runtime.register_tractor(&reference, turret);
            return Ok(reference);
        }
        BlockClass::Turret => TurretDefinition::Base(Turret::new(&mut block)),
        BlockClass::ItemTurret => TurretDefinition::Item(ItemTurret::new(&mut block)),
        BlockClass::LiquidTurret => TurretDefinition::Liquid(LiquidTurret::new(&mut block)),
        BlockClass::PayloadAmmoTurret => {
            TurretDefinition::PayloadAmmo(PayloadAmmoTurret::new(&mut block))
        }
        BlockClass::PowerTurret => {
            let mut turret = PowerTurret::new(&mut block);
            // Unlike ContinuousTurret, PowerTurret has no default shootType.
            // Bullet ID zero is a valid projectile, not Java null.
            turret.shoot_type = -1;
            TurretDefinition::Power(turret)
        }
        BlockClass::LaserTurret => {
            let mut turret = LaserTurret::new(&mut block);
            turret.shoot_type = -1;
            TurretDefinition::Laser(turret)
        }
        BlockClass::ContinuousTurret => {
            let mut turret = ContinuousTurret::new(&mut block);
            turret.shoot_type = placeholder()?;
            TurretDefinition::Continuous(turret)
        }
        BlockClass::ContinuousLiquidTurret => {
            let mut turret = ContinuousLiquidTurret::new(&mut block);
            turret.shoot_type = placeholder()?;
            TurretDefinition::ContinuousLiquid(turret)
        }
        _ => return Err(format!("Not a turret class: {class:?}")),
    };
    let reference = world.blocks.declare(block, class);
    runtime.register(&reference, definition);
    Ok(reference)
}

pub(super) fn check_null_fields(world: &World, reference: &ContentRef) -> Result<(), String> {
    if let Some(definition) = world.defense.turrets.blocks.get(&reference.object_id()) {
        match &*definition.borrow() {
            TurretDefinition::Power(c) if c.shoot_type == -1 => {
                return Err("PowerTurret.shootType cannot be null".into());
            }
            TurretDefinition::Laser(c) if c.shoot_type == -1 => {
                return Err("LaserTurret.shootType cannot be null".into());
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) fn read_field(
    world: &mut World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    let id = reference.object_id();
    let runtime = &world.defense.turrets;
    if name == "coolant" {
        // A declaration replaces the ConsumeLiquidBase instance, even when
        // overriding a vanilla block. BaseTurret.init adds that same instance.
        let coolant = match value {
            Jval::Null => None,
            _ => Some(super::consumers::read_coolant(value, registry)?),
        };
        return patch_blocks::with_field(world, reference, name, |field| {
            let Field::TurretCoolant(target) = field else {
                unreachable!()
            };
            *target = coolant;
            Ok(true)
        });
    }
    if name == "timerTarget" {
        let mut assign =
            |timer: &mut i32| assign_declared(Field::I32(timer), value, registry, warnings);
        if let Some(turret) = runtime.blocks.get(&id) {
            assign(&mut turret.borrow_mut().timer_target)?;
        } else if let Some(turret) = runtime.point_blocks.get(&id) {
            assign(&mut turret.borrow_mut().timer_target)?;
        } else if let Some(turret) = runtime.tractor_blocks.get(&id) {
            assign(&mut turret.borrow_mut().timer_target)?;
        } else {
            return Ok(false);
        }
        return Ok(true);
    }
    if name == "baseRegion" && runtime.point_blocks.contains_key(&id) {
        return Err("PointDefenseTurret.baseRegion is atlas-owned".into());
    }
    if matches!(name, "baseRegion" | "laser" | "laserStart" | "laserEnd")
        && runtime.tractor_blocks.contains_key(&id)
    {
        return Err(format!("TractorBeamTurret.{name} is atlas-owned"));
    }
    let Some(definition) = runtime.blocks.get(&id) else {
        return Ok(false);
    };
    // The typed BlockPatch chain takes care of all ammunition maps, projectile
    // constructors and scalar fields, including the inherited ReloadTurret.
    match (name, &mut *definition.borrow_mut()) {
        ("drawer", turret) => {
            turret.drawer = super::production::read_drawer(value, registry, warnings)?;
        }
        ("ammoKeys", TurretDefinition::PayloadAmmo(turret)) => {
            let Jval::Array(keys) = value else {
                return Err("PayloadAmmoTurret.ammoKeys requires an array".into());
            };
            turret.ammo_keys = keys
                .iter()
                .map(|key| payload_content(&string(key)?, registry))
                .collect::<Result<_, _>>()?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub(super) fn initialize(
    world: &mut World,
    reference: &ContentRef,
    combat: Option<&CombatWorld>,
    units: Option<&UnitWorld>,
) -> Result<(), String> {
    let runtime = &world.defense.turrets;
    let id = reference.object_id();
    let block = world.blocks.resolve_mut(reference);
    let init_block = |block: &mut Block| {
        block.initialize_content(&world.items, &world.liquids, false);
    };
    if let Some(turret) = runtime.tractor_blocks.get(&id) {
        turret.borrow_mut().init(block, init_block);
        return Ok(());
    }
    if let Some(turret) = runtime.base_blocks.get(&id) {
        turret.borrow_mut().init(block);
    } else if let Some(turret) = runtime.reload_blocks.get(&id) {
        turret.borrow_mut().base.init(block);
    } else if let Some(turret) = runtime.point_blocks.get(&id) {
        turret.borrow_mut().init(block);
    } else if let Some(definition) = runtime.blocks.get(&id) {
        let mut config = definition.borrow_mut();
        let bullets = combat.map_or(&[][..], |c| c.bullet_types.as_slice());
        let ammo = match &*config {
            TurretDefinition::Item(c) => &c.ammo_types[..],
            TurretDefinition::Liquid(c) => &c.ammo_types[..],
            TurretDefinition::ContinuousLiquid(c) => &c.ammo_types[..],
            _ => &[],
        };
        if !ammo.is_empty() && combat.is_none() {
            return Err("Turret ammunition requires the canonical CombatWorld".into());
        }
        match &mut *config {
            TurretDefinition::Base(c) => c.init(block),
            TurretDefinition::Item(c) => c.init(block, bullets),
            TurretDefinition::Liquid(c) => c.init(block, bullets),
            TurretDefinition::Continuous(c) => c.init(block, bullets),
            TurretDefinition::ContinuousLiquid(c) => c.init(block, bullets),
            TurretDefinition::PayloadAmmo(c) => c.init(block, |id| {
                let units = units.ok_or("PayloadAmmoTurret requires the canonical UnitWorld")?;
                Ok(units.unit_type(id).reference())
            })?,
            TurretDefinition::Power(c) => c.init(block, bullets),
            TurretDefinition::Laser(c) => {
                c.init(block, bullets, init_block);
                return Ok(());
            }
        }
    } else {
        return Err(format!("Block '{}' has no turret definition", block.name));
    }
    init_block(block);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        content::Bullets,
        ctype::ContentType,
        entities::bullet::BulletDefinition,
        io::json_reader::parse_document,
        modding::block_content_fields::read_fields,
        type_::{Item, Liquid},
        world::{BlockStore, blocks::defense::turrets::TurretBuild},
    };

    fn world() -> World {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 1, 1);
        world.items.push(Item::new(0, "copper", Color::WHITE));
        world.liquids.push(Liquid::new(0, "water", Color::WHITE));
        world
    }

    #[test]
    fn item_ammo_constructs_nested_projectiles_and_drives_the_live_build() {
        let mut world = world();
        let mut registry = ContentRegistry::new();
        let copper = registry.register(ContentType::Item, "copper").unwrap();
        let mut combat = CombatWorld::default();
        let symbols = Bullets::load(&mut combat);
        let first = combat.bullet_types.len() as ContentId;
        let block = install(&mut world, BlockClass::ItemTurret, 1, "test", Some(&combat)).unwrap();
        let Jval::Object(fields) = parse_document(
            r#"{"size":3,"range":100,"reload":18,"ammoTypes":{"copper":{
                "width":6,"ammoMultiplier":3,"rangeChange":12,
                "fragBullet":[{"type":"laser"},"placeholder"]
            }}}"#,
        )
        .unwrap() else {
            unreachable!()
        };
        let warnings =
            read_fields(&mut world, &block, &fields, &registry, Some(&mut combat)).unwrap();
        assert!(warnings.is_empty());
        initialize(&mut world, &block, Some(&combat), None).unwrap();
        let base = world.resolve_block(&block);
        let config = world.defense.turrets.blocks[&block.object_id()].borrow();
        let TurretDefinition::Item(item) = &*config else {
            unreachable!()
        };
        assert_eq!(item.bullet(copper), Some(first));
        let BulletDefinition::Basic(parent) = &combat.bullet_types[first as usize] else {
            unreachable!()
        };
        assert_eq!(parent.width, 6.0);
        let BulletDefinition::Multi(frag) =
            &combat.bullet_types[parent.frag_bullet.unwrap() as usize]
        else {
            unreachable!()
        };
        assert_eq!(frag.bullets, [first + 1, symbols.placeholder]);
        assert_eq!(base.place_overlap_range, 168.0);
        assert_eq!(
            (item.shoot_y, item.recoil_time, item.tracking_range),
            (12.0, 18.0, 100.0)
        );
        let mut state = TurretBuild::new(&config, base);
        item.handle_item(&mut state, copper, false);
        assert_eq!(state.total_ammo, 3);
    }

    #[test]
    fn laser_discovers_required_liquid_after_block_init_without_making_it_optional() {
        let mut world = world();
        let mut registry = ContentRegistry::new();
        registry.register(ContentType::Liquid, "water").unwrap();
        let mut combat = CombatWorld::default();
        Bullets::load(&mut combat);
        let block = install(
            &mut world,
            BlockClass::LaserTurret,
            1,
            "laser",
            Some(&combat),
        )
        .unwrap();
        assert!(check_null_fields(&world, &block).is_err());
        let Jval::Object(fields) =
            parse_document(r#"{"shootType":"placeholder","consumes":{"liquid":"water/0.2"}}"#)
                .unwrap()
        else {
            unreachable!()
        };
        read_fields(&mut world, &block, &fields, &registry, Some(&mut combat)).unwrap();
        initialize(&mut world, &block, Some(&combat), None).unwrap();
        let config = world.defense.turrets.blocks[&block.object_id()].borrow();
        let coolant = config.coolant.as_ref().unwrap();
        let base = world.resolve_block(&block);
        assert!(base.consumers[0].ptr_eq(coolant.consumer()));
        assert!(!coolant.consumer().base().optional);
        assert_eq!(coolant.amount(), 0.2);
    }
}
