// Source: core/src/mindustry/logic/LExecutor.java (SetPropI)
// Source: core/src/mindustry/entities/comp/{UnitComp,BuildingComp,BulletComp}.java
// Source: core/src/mindustry/world/blocks/{distribution/Conveyor,defense/ForceProjector}.java
use crate::{
    TeamId,
    arc::{math::Mathf, util::Time},
    content::StatusEffects,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitRef, UnitWorld, entity_pool::EntityHandle},
    logic::{LAccess, LogicExecutionError, LogicObject, VarRef},
    type_::UnitEntityKind,
    world::{BuildingRef, TILE_SIZE, blocks::{
        defense::{block_unit_world, runtime::{DefenseBlock, DefenseState}},
        distribution::{runtime::LogisticsState, stack_refs, state_refs},
        liquid::transfer_refs,
        payloads::{BuildPayload, BuildingOwnedState, Payload, PayloadRef, UnitPayload},
    }},
};

enum Receiver {
    Building(BuildingRef),
    Unit(UnitRef),
    Bullet(EntityHandle),
}

/// LExecutor captures the Settable receiver before it reads the property/value.
/// Every captured handle still addresses that same object after synchronous calls.
pub fn run(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    property: &VarRef,
    of: &VarRef,
    value: &VarRef,
) -> Result<(), LogicExecutionError> {
    let receiver = match of.borrow().obj() {
        Some(LogicObject::Building(reference)) => Receiver::Building(reference.clone()),
        Some(LogicObject::Unit(reference)) => Receiver::Unit(reference.clone()),
        Some(LogicObject::Bullet(reference)) => Receiver::Bullet(reference.clone()),
        _ => return Ok(()),
    };
    let key = property.borrow().obj().cloned();
    match key {
        Some(LogicObject::Access(property)) => {
            let value = value.borrow();
            if value.isobj {
                let object = value.objval.clone();
                drop(value);
                match receiver {
                    Receiver::Building(reference) => {
                        if property == LAccess::Team {
                            if let Some(LogicObject::Team(team)) = object {
                                building_team(world, units, combat, frame, &reference, team)?;
                            }
                        }
                    }
                    Receiver::Unit(reference) => {
                        unit_object(world, units, frame, &reference, property, object)?;
                    }
                    Receiver::Bullet(reference) => {
                        if property == LAccess::Team {
                            if let Some(LogicObject::Team(team)) = object {
                                combat.captured_bullet_mut(&reference).team = team;
                            }
                        }
                    }
                }
            } else {
                // SetPropI passes raw numval here, not LVar.num().
                let number = value.numval;
                drop(value);
                match receiver {
                    Receiver::Building(reference) => {
                        building_number(world, units, combat, frame, &reference, property, number)?;
                    }
                    Receiver::Unit(reference) => {
                        unit_number(world, units, combat, frame, &reference, property, number)?;
                    }
                    Receiver::Bullet(reference) => {
                        bullet_number(combat, &reference, property, number);
                    }
                }
            }
        }
        Some(LogicObject::Item(item)) => {
            let number = value.borrow().num();
            match receiver {
                Receiver::Building(reference) => building_item(world, units, combat, frame, &reference, &item, number)?,
                Receiver::Unit(reference) => {
                    let capacity = units.resolve_unit_type(units.resolve_ref(world, &reference, None).type_ref()).item_capacity;
                    let unit = units.resolve_ref_mut(world, &reference, None);
                    let mut stack = unit.stack.borrow_mut();
                    stack.item = Some(item);
                    stack.amount = Mathf::clamp_int(number as i32, 0, capacity);
                },
                Receiver::Bullet(_) => {}
            }
        }
        Some(LogicObject::Liquid(liquid)) => {
            let number = value.borrow().num();
            if let Receiver::Building(reference) = receiver {
                building_liquid(world, units, &reference, &liquid, number);
            }
        }
        Some(LogicObject::Status(effect)) => {
            let number = value.borrow().num();
            if let Receiver::Unit(reference) = receiver {
                units.set_status_duration_ref(world, combat, &reference, &effect, number as f32 * 60.0, None, frame)?;
            }
        }
        Some(LogicObject::Content { .. }) => {
            let _ = value.borrow().num();
        }
        // Block is UnlockableContent, but none of the three source setters
        // has a Block case. Its supplied value is nevertheless evaluated.
        Some(LogicObject::Block(_) | LogicObject::UnitType(_)) => { let _ = value.borrow().num(); }
        _ => {}
    }
    Ok(())
}

fn health_value(value: f64, max_health: f32) -> f32 {
    // Java Math.max(Math.min(value, maxHealth), 0d), including NaN and signed zero.
    let min = if value.is_nan() || value <= max_health as f64 { value } else { max_health as f64 };
    let max = if min.is_nan() || min > 0.0 { min } else { 0.0 };
    max as f32
}

fn building_team(
    world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>, reference: &BuildingRef, team: TeamId,
) -> std::io::Result<()> {
    if world.resolve_building_ref(units, reference, None).team != team {
        block_unit_world::change_team(world, combat, units, frame, reference, team, true, None, None)?;
    }
    Ok(())
}

fn building_number(
    world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>, reference: &BuildingRef,
    property: LAccess, value: f64,
) -> std::io::Result<()> {
    match property {
        LAccess::Health => {
            let mut access = UnitCombatAccess::new(units);
            let build = block_unit_world::resolve_building_mut(world, &mut access, reference, None, None);
            build.health = health_value(value, build.max_health);
            if build.health <= 0.0 {
                if !build.dead {
                    block_unit_world::kill_building_ref(world, combat, &mut access, frame, reference, None, None)?;
                }
            } else {
                block_unit_world::health_changed(world, &access, frame, reference, None, None);
            }
        }
        LAccess::Team => building_team(world, units, combat, frame, reference, value as i32 as u8)?,
        LAccess::TotalPower => {
            let status = {
                let build = world.resolve_building_ref(units, reference, None);
                let block = world.resolve_block(&build.block);
                if build.power.is_some() {
                    block.cons_power.as_ref().and_then(|consumer| {
                        let power = consumer.power();
                        power.buffered.then(|| Mathf::clamp((value / power.capacity as f64) as f32))
                    })
                } else { None }
            };
            if let Some(status) = status {
                world.resolve_building_ref_mut(units, reference, None).power.as_mut().unwrap().status = status;
                    }
        }
        LAccess::Shield => {
            crate::world::building_ref::with_building_ref(world, units, reference, |target, world, _| {
                use crate::world::building_ref::BuildingRefTarget;
                let (base, state) = match target {
                    BuildingRefTarget::Live(id) => (&world.buildings[&id], world.defense.states.get_mut(&id)),
                    BuildingRefTarget::Payload(payload) => (&payload.build, payload.defense.as_deref_mut().and_then(|state| state.defense.as_mut())),
                };
                if let Some(DefenseState::Force { buildup, phase_heat, .. }) = state {
                    let definition = world.defense.blocks[&base.block.object_id()].borrow();
                    if let DefenseBlock::Force(config) = &*definition {
                        *buildup = Mathf::max(config.shield_health + config.phase_shield_boost * *phase_heat - value as f32, 0.0);
                    }
                }
            });
        }
        _ => {}
    }
    Ok(())
}

fn building_item(
    world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>, reference: &BuildingRef,
    content: &crate::ctype::ContentRef, value: f64,
) -> std::io::Result<()> {
    let mut access = UnitCombatAccess::new(units);
    {
        let build = block_unit_world::resolve_building(world, &access, reference, None, None);
        if let Some(items) = &build.items {
            let conveyor = matches!(state_refs::state(world, &access, reference, None, None), Some(LogisticsState::Conveyor(_)));
            let amount = if conveyor { (value as i32).min(crate::world::blocks::distribution::conveyor::CAPACITY as i32) } else { value as i32 };
            if items.get(content) != amount {
                if items.get(content) < amount {
                    let offered = amount.wrapping_sub(items.get(content));
                    let accepted = if conveyor { offered } else {
                        stack_refs::accept_stack_ref(world, &access, frame, reference, content, offered, None, None, None)
                    };
                    stack_refs::handle_stack_ref(world, combat, &mut access, frame, reference, content, accepted, None, None, None)?;
                } else if amount >= 0 {
                    let removed = items.get(content).wrapping_sub(amount);
                    stack_refs::remove_stack_ref(world, &mut access, frame, reference, content, removed, None, None);
                }
            }
        }
    }
    Ok(())
}

fn building_liquid(world: &mut World, units: &mut UnitWorld, reference: &BuildingRef,
    liquid: &crate::ctype::ContentRef, value: f64) {
    let mut access = UnitCombatAccess::new(units);
    let build = block_unit_world::resolve_building(world, &access, reference, None, None);
    if let Some(liquids) = &build.liquids {
        let amount = Mathf::clamp_range(value as f32, 0.0, world.resolve_block(&build.block).liquid_capacity);
        let decreasing = amount < liquids.get(liquid);
        let accepted = decreasing || (transfer_refs::accept_liquid_ref(world, &mut access, reference, reference, liquid, None, None) && {
            let build = block_unit_world::resolve_building(world, &access, reference, None, None);
            let liquids = build.liquids.as_ref().unwrap();
            liquids.current() == liquid || liquids.current_amount() <= 0.1 || world.resolve_block(&build.block).consumes_liquid(liquid)
        });
        if accepted {
            block_unit_world::resolve_building_mut(world, &mut access, reference, None, None)
                .liquids.as_mut().unwrap().set(liquid, amount);
        }
    }
}

fn unit_team(
    world: &mut World, units: &mut UnitWorld, frame: &mut UnitFrameContext<'_, '_>,
    reference: &UnitRef, team: TeamId,
) {
    let player = match &units.resolve_ref(world, reference, None).controller {
        crate::entities::units::UnitControllerKind::Player(player) => Some(player.clone()),
        _ => None,
    };
    if let Some(player) = player {
        frame.players.resolve_handle_mut(&player).set_team(team, world, units);
    }
    units.resolve_ref_mut(world, reference, None).team = team;
}

fn unit_number(
    world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>, reference: &UnitRef,
    property: LAccess, value: f64,
) -> std::io::Result<()> {
    match property {
        LAccess::Health => {
            let unit = units.resolve_ref_mut(world, reference, None);
            unit.health = health_value(value, unit.max_health);
            if unit.health <= 0.0 && !unit.dead {
                UnitCombatAccess::new(units).kill_ref(world, combat, frame, reference, None)?;
            }
        }
        LAccess::Shield => units.resolve_ref_mut(world, reference, None).shield_comp.shield = Mathf::max(value as f32, 0.0),
        LAccess::X | LAccess::Y => {
            let local = {
                let unit = units.resolve_ref_mut(world, reference, None);
                if property == LAccess::X { unit.x = value as f32 * TILE_SIZE; } else { unit.y = value as f32 * TILE_SIZE; }
                unit.local
            };
            if !local {
                let class = {
                    let unit = units.resolve_ref(world, reference, None);
                    crate::io::entity_save::EntityWriter { world, units, registry: frame.services.registry, fog: frame.state.rules.borrow().fog }.class_id(unit)?
                };
                crate::io::entity_sync::snap_unit_interpolation(units.resolve_ref_mut(world, reference, None), class, Time::millis())?;
            }
        }
        LAccess::VelocityX => units.resolve_ref_mut(world, reference, None).vel.x = (value * TILE_SIZE as f64 / 60.0) as f32,
        LAccess::VelocityY => units.resolve_ref_mut(world, reference, None).vel.y = (value * TILE_SIZE as f64 / 60.0) as f32,
        LAccess::Rotation => units.resolve_ref_mut(world, reference, None).rotation = value as f32,
        LAccess::Team => if !frame.services.net.client() { unit_team(world, units, frame, reference, value as i32 as u8); },
        LAccess::Flag => units.resolve_ref_mut(world, reference, None).flag = value,
        LAccess::Speed | LAccess::Armor => {
            let unit = crate::entities::unit_ref::resolve_parts_mut(
                &mut units.units, &mut units.block_units, &mut units.retired_units,
                &mut world.payloads.states, &mut world.retired_buildings, reference, None,
            );
            let definition = units.unit_types.resolve(unit.type_ref());
            let dynamic = frame.services.registry.status_builtin_reference(StatusEffects::DYNAMIC);
            let entry = unit.apply_dynamic_status(&dynamic, &units.status_effects, definition, &world.timers, frame);
            let mut entry = entry.borrow_mut();
            if property == LAccess::Speed {
                entry.speed_multiplier = Mathf::clamp_range(value as f32, 0.0, 1000.0) / (definition.speed * 60.0 / TILE_SIZE);
            } else {
                entry.armor_override = Mathf::max(value as f32, 0.0);
            }
        }
        _ => {}
    }
    Ok(())
}

fn unit_object(
    world: &mut World, units: &mut UnitWorld, frame: &mut UnitFrameContext<'_, '_>,
    reference: &UnitRef, property: LAccess, value: Option<LogicObject>,
) -> std::io::Result<()> {
    match property {
        LAccess::Team => {
            if let Some(LogicObject::Team(team)) = value {
                if !frame.services.net.client() { unit_team(world, units, frame, reference, team); }
            }
        }
        LAccess::PayloadType => {
            if !matches!(units.resolve_ref(world, reference, None).entity_kind, UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload) || frame.services.net.client() {
                return Ok(());
            }
            match value {
                Some(LogicObject::Block(block)) if world.resolve_block(&block).synthetic() => {
                    let team = units.resolve_ref(world, reference, None).team;
                    let graph_id = if world.resolve_block(&block).has_power {
                        let graph = crate::world::blocks::power::PowerGraph::new();
                        let id = graph.id(); world.logistics.graphs.insert(id, graph); id
                    } else { 0 };
                    let mut owned = BuildingOwnedState::new(world.resolve_block(&block), team, (world.item_count, world.liquid_count), graph_id, world.empty_tile_ref(), &world.liquids);
                    if owned.build.power.is_some() {
                        world.logistics.graphs.get_mut(&graph_id).unwrap()
                            .add_building(&mut owned.build, world.blocks.resolve(&block));
                    }
                    owned.initialize_state(world, units);
                    let carrier = units.resolve_ref(world, reference, None);
                    let definition = units.resolve_unit_type(carrier.type_ref());
                    let accepted = carrier.payload_used(world, units) + (world.resolve_block(&owned.build.block).size.pow(2) as f32 * TILE_SIZE * TILE_SIZE)
                        <= definition.payload_capacity + 0.001
                        && build_payload_can_pickup(world, &owned) && owned.build.team == carrier.team;
                    let build = owned.build.object_ref();
                    world.retain_removed_building(owned);
                    if accepted {
                        units.resolve_ref_mut(world, reference, None)
                            .add_payload(PayloadRef::new(Payload::Build(BuildPayload::new(build))));
                    }
                }
                Some(LogicObject::UnitType(unit_type)) => {
                    let team = units.resolve_ref(world, reference, None).team;
                    let created = units.create_detached_ref(&unit_type, team, &frame.state.rules.borrow(), world)?;
                    let carrier = units.resolve_ref(world, reference, None);
                    let accepted = carrier.can_pickup_unit_payload(units.resolve_unit_type(carrier.type_ref()), &created.unit, units.resolve_unit_type(created.unit.type_ref()), world, units);
                    let unit = created.unit.unit_ref();
                    units.retain_removed_with_controller(created.unit, Some(Box::new(created.controller)));
                    if accepted {
                        units.resolve_ref_mut(world, reference, None)
                            .add_payload(PayloadRef::new(Payload::Unit(UnitPayload::new(unit))));
                    }
                }
                None => {
                    let unit = units.resolve_ref_mut(world, reference, None);
                    if !unit.payloads.is_empty() {
                        unit.payloads.pop();
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
    Ok(())
}

fn build_payload_can_pickup(world: &World, payload: &BuildingOwnedState) -> bool {
    use crate::world::blocks::logic::runtime::LogicState;
    if matches!(payload.logic.as_deref(), Some(LogicState::Processor(_) | LogicState::Memory(_) | LogicState::Message(_))) { return false; }
    if matches!(payload.defense.as_deref().and_then(|state| state.defense.as_ref()), Some(DefenseState::TargetDummy(_) | DefenseState::Radar(_))) { return false; }
    if let Some(LogisticsState::Storage { linked_core }) = payload.logistics.as_deref() { return linked_core.is_none(); }
    let block = world.resolve_block(&payload.build.block);
    if world.blocks.class(&payload.build.block) == crate::world::BlockClass::SwitchBlock { return !block.privileged; }
    block.allowed_in_payloads
}

fn bullet_number(combat: &mut CombatWorld, reference: &EntityHandle, property: LAccess, value: f64) {
    let bullet = combat.captured_bullet_mut(reference);
    match property {
        LAccess::Health => bullet.damage = value as f32,
        LAccess::X => bullet.x = value as f32 * TILE_SIZE,
        LAccess::Y => bullet.y = value as f32 * TILE_SIZE,
        LAccess::VelocityX => bullet.vel.x = (value * TILE_SIZE as f64 / 60.0) as f32,
        LAccess::VelocityY => bullet.vel.y = (value * TILE_SIZE as f64 / 60.0) as f32,
        LAccess::Rotation => bullet.rotation = value as f32,
        LAccess::Team => bullet.team = value as i32 as u8,
        LAccess::Speed => { bullet.vel.set_length(value as f32 * 8.0); }
        LAccess::BulletLifetime => bullet.lifetime = value as f32,
        LAccess::BulletTime => bullet.time = value as f32,
        _ => {}
    }
}
