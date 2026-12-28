// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/defense/*.java
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    modding::{block_content_fields::assign_declared, patch_fields::Field},
    world::{
        Block, BlockClass,
        blocks::defense::{
            ForceProjector, MendProjector, OverdriveProjector, ShieldWall, Wall,
            auto_door::AutoDoor, base_shield::BaseShield, build_turret::BuildTurret, door::Door,
            radar::Radar, regen_projector::RegenProjector, runtime::DefenseBlock,
            shock_mine::ShockMine, shockwave_tower::ShockwaveTower, target_dummy::TargetDummy,
            thruster::Thruster,
        },
        consumers::ConsumerRef,
    },
};

pub(super) fn install(
    world: &mut World,
    class: BlockClass,
    id: ContentId,
    name: &str,
) -> Result<ContentRef, String> {
    let construct: fn(&mut Block) -> DefenseBlock = match class {
        BlockClass::AutoDoor => |block| DefenseBlock::AutoDoor(AutoDoor::new(block)),
        BlockClass::BaseShield => |block| DefenseBlock::BaseShield(BaseShield::new(block)),
        BlockClass::BuildTurret => |block| DefenseBlock::BuildTurret(BuildTurret::new(block)),
        BlockClass::Door => |block| DefenseBlock::Door(Door::new(block)),
        BlockClass::ForceProjector => |block| DefenseBlock::Force(ForceProjector::new(block)),
        BlockClass::MendProjector => |block| DefenseBlock::Mend(MendProjector::new(block)),
        BlockClass::OverdriveProjector => {
            |block| DefenseBlock::Overdrive(OverdriveProjector::new(block))
        }
        BlockClass::Radar => |block| DefenseBlock::Radar(Radar::new(block)),
        BlockClass::RegenProjector => |block| DefenseBlock::Regen(RegenProjector::new(block)),
        BlockClass::ShieldWall => |block| DefenseBlock::ShieldWall(ShieldWall::new(block)),
        BlockClass::ShockMine => |block| DefenseBlock::ShockMine(ShockMine::new(block)),
        BlockClass::ShockwaveTower => |block| DefenseBlock::Shockwave(ShockwaveTower::new(block)),
        BlockClass::TargetDummy => |block| DefenseBlock::TargetDummy(TargetDummy::new(block)),
        BlockClass::Thruster => |block| DefenseBlock::Thruster(Thruster::new(block)),
        BlockClass::Wall => |block| DefenseBlock::Wall(Wall::new(block)),
        _ => return Err(format!("Not a defense block class: {class:?}")),
    };
    let mut base = super::base(class, id, name);
    let definition = construct(&mut base);
    let reference = world.blocks.declare(base, class);
    world.defense.register(&reference, definition);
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
    let mut definition = world.defense.blocks[&reference.object_id()].borrow_mut();
    // The regular BlockPatch chain handles the rest, including inherited Wall
    // and BaseTurret fields. Declaration reads are not restricted by @NoPatch.
    let field = match (&mut *definition, name) {
        (DefenseBlock::BuildTurret(config), "unitType") => {
            Field::OptionalContent(&mut config.unit_type, ContentType::Unit)
        }
        (DefenseBlock::BuildTurret(config), "coolant") => {
            config.base.coolant = match value {
                Jval::Null => None,
                _ => Some(super::consumers::read_coolant(value, registry)?),
            };
            return Ok(true);
        }
        (DefenseBlock::AutoDoor(config), "timerToggle") => Field::I32(&mut config.timer_toggle),
        (DefenseBlock::Door(config), "timerToggle") => Field::I32(&mut config.timer_toggle),
        (DefenseBlock::Force(config), "timerUse") => Field::I32(&mut config.timer_use),
        (DefenseBlock::Mend(config), "timerUse") => Field::I32(&mut config.timer_use),
        (DefenseBlock::ShockMine(config), "timerDamage") => Field::I32(&mut config.timer_damage),
        (DefenseBlock::Shockwave(config), "timerCheck") => Field::I32(&mut config.timer_check),
        (DefenseBlock::TargetDummy(config), "dpsUpdateTime") => {
            Field::I32(&mut config.dps_update_time)
        }
        (DefenseBlock::Force(config), "itemConsumer" | "coolantConsumer") => {
            // Replacing a reflected Consume field does not change the list
            // populated by ForceProjector's constructor and "consumes".
            let target = if name == "itemConsumer" {
                &mut config.item_consumer
            } else {
                &mut config.coolant_consumer
            };
            *target = match value {
                Jval::Null => None,
                _ => Some(ConsumerRef::new(super::consumers::read_consumer(
                    value, registry,
                )?)),
            };
            return Ok(true);
        }
        (DefenseBlock::Regen(config), "drawer") => {
            config.drawer = super::production::read_drawer(value, registry, warnings)?;
            return Ok(true);
        }
        (DefenseBlock::AutoDoor(_) | DefenseBlock::Door(_), "openRegion")
        | (DefenseBlock::BuildTurret(_) | DefenseBlock::Radar(_), "baseRegion" | "glowRegion")
        | (DefenseBlock::ShieldWall(_), "glowRegion")
        | (DefenseBlock::ShockMine(_), "teamRegion")
        | (DefenseBlock::Shockwave(_), "heatRegion")
        | (DefenseBlock::TargetDummy(_), "tether" | "tetherEnd" | "previewRegion")
        | (
            DefenseBlock::Force(_)
            | DefenseBlock::Mend(_)
            | DefenseBlock::Overdrive(_)
            | DefenseBlock::Thruster(_),
            "topRegion",
        )
        | (
            DefenseBlock::Wall(_)
            | DefenseBlock::AutoDoor(_)
            | DefenseBlock::Door(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::Thruster(_),
            "autotileRegions",
        ) => {
            return Err(format!(
                "Defense texture field '{name}' is resolved by the renderer"
            ));
        }
        (DefenseBlock::Mend(_), "any") => {
            return Err("MendProjector.any is local to the healing pass".into());
        }
        _ => return Ok(false),
    };
    assign_declared(field, value, registry, warnings)?;
    Ok(true)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> Result<(), String> {
    let mut definition = world.defense.blocks[&reference.object_id()].borrow_mut();
    let base = world.blocks.resolve_mut(reference);
    match &mut *definition {
        DefenseBlock::Wall(wall)
        | DefenseBlock::Door(Door { wall, .. })
        | DefenseBlock::AutoDoor(AutoDoor { wall, .. })
        | DefenseBlock::Thruster(Thruster { wall })
        | DefenseBlock::ShieldWall(ShieldWall { wall, .. }) => wall.init(base),
        DefenseBlock::Force(config) => config.init(base),
        DefenseBlock::BaseShield(_)
        | DefenseBlock::Mend(_)
        | DefenseBlock::Overdrive(_)
        | DefenseBlock::Radar(_)
        | DefenseBlock::Regen(_)
        | DefenseBlock::ShockMine(_)
        | DefenseBlock::Shockwave(_)
        | DefenseBlock::TargetDummy(_) => {}
        DefenseBlock::BuildTurret(_) => {
            return Err("BuildTurret.init requires the UnitWorld initializer".into());
        }
        DefenseBlock::RepairTower(_) | DefenseBlock::RepairTurret(_) => {
            return Err("Repair blocks use the units initializer".into());
        }
    }
    base.initialize_content(&world.items, &world.liquids, false);
    // BaseShield changes clipSize *after* Block has derived lightClipSize.
    match &mut *definition {
        DefenseBlock::BaseShield(config) => config.init(base),
        DefenseBlock::ShieldWall(_) => base.draw_dynamic = true,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entities::UnitWorld,
        io::json_reader::parse_document,
        modding::block_content_fields::read_fields,
        world::{
            BlockStore, Building, blocks::defense::runtime::DefenseState, consumers::Consumer,
        },
    };

    fn world() -> World {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        World::new(blocks, 0, 0)
    }

    fn declare(world: &mut World, class: BlockClass, json: &str) -> ContentRef {
        let id = world.blocks.len() as ContentId;
        let block = install(world, class, id, &format!("mod-{class:?}")).unwrap();
        let Jval::Object(fields) = parse_document(json).unwrap() else {
            unreachable!()
        };
        let warnings = read_fields(world, &block, &fields, &ContentRegistry::new(), None).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        initialize(world, &block).unwrap();
        block
    }

    #[test]
    fn wall_subclasses_inherit_init_and_spawn_the_configured_shield() {
        let mut world = world();
        let door = declare(
            &mut world,
            BlockClass::AutoDoor,
            r#"{"size":2,"timerToggle":0,"checkInterval":31,"lightningDamage":47}"#,
        );
        let base = world.resolve_block(&door);
        assert_eq!(base.destroy_sound, "blockExplodeWall");
        assert!(base.draw_cached && !base.draw_dynamic && base.team_passable);
        assert!(matches!(
            &*world.defense.blocks[&door.object_id()].borrow(),
            DefenseBlock::AutoDoor(config) if config.timer_toggle == 0
                && config.check_interval == 31.0 && config.wall.lightning_damage == 47.0
        ));
        let wall = declare(
            &mut world,
            BlockClass::ShieldWall,
            r#"{"size":2,"shieldHealth":721,"drawDynamic":false}"#,
        );
        let base = world.blocks.resolve(&wall);
        assert!(base.draw_cached && base.draw_dynamic);
        let mut building = Building::new(base, 1, (0, 0), 0);
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        world
            .defense
            .initialize_new_state(&mut building, base, 0.0, &mut world.rng, &mut units);
        assert!(matches!(
            &world.defense.states[&building.id],
            DefenseState::ShieldWall { shield, .. } if *shield == 721.0
        ));
    }

    #[test]
    fn projectors_preserve_constructor_consumers_and_clip_in_java_order() {
        let mut world = world();
        let force = declare(
            &mut world,
            BlockClass::ForceProjector,
            r#"{"size":2,"radius":120,"phaseRadiusBoost":10,"breakSound":"door",
                "coolantConsumer":{"type":"ConsumeCoolant","amount":0.4}}"#,
        );
        let base = world.resolve_block(&force);
        assert_eq!((base.clip_size, base.light_clip_size), (282.0, 282.0));
        assert_eq!(base.break_sound, "blockBreak2");
        assert_eq!(base.consumers.len(), 1);
        assert!(matches!(&*base.consumers[0].borrow(), Consumer::Coolant(c) if c.amount == 0.1));
        {
            let definition = world.defense.blocks[&force.object_id()].borrow();
            let DefenseBlock::Force(config) = &*definition else {
                unreachable!()
            };
            assert_eq!(config.break_sound, "door");
            let coolant = config.coolant_consumer.as_ref().unwrap();
            assert!(matches!(&*coolant.borrow(), Consumer::Coolant(c) if c.amount == 0.4));
        }
        let shield = declare(
            &mut world,
            BlockClass::BaseShield,
            r#"{"size":2,"radius":120}"#,
        );
        let base = world.resolve_block(&shield);
        assert_eq!((base.clip_size, base.light_clip_size), (256.0, 16.0));
    }
}
