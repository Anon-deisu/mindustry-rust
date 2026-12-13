// Source: core/src/mindustry/entities/comp/BlockUnitComp.java
use crate::ai::block_indexer::BuildingIndexContext;
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/entities/comp/HealthComp.java
// Source: core/src/mindustry/world/Tile.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java
// Source: core/src/mindustry/world/blocks/defense/ShieldWall.java
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Source: Arc/arc-core/src/arc/struct/ObjectSet.java
use crate::{
    ContentId, TeamId,
    arc::math::Mathf,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{
        BulletSpawn, CombatWorld, Unit, UnitCombatAccess, UnitWorld,
        comp::block_unit_comp::BlockUnitContext,
        entity_pool::EntityHandle,
        puddles::{PuddleContext, Puddles},
        simulation_timers::SimulationTask,
    },
    game::{
        building_events::SourceTileRef,
        event_type::{BlockDestroyEvent, BuildDamageEvent, BuildTeamChangeEvent},
    },
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{
        Block, Building, BuildingRef,
        blocks::distribution::runtime::LogisticsState,
        building_ref::{BuildingRefParts, BuildingRefPartsMut},
    },
};
use std::io;

pub struct BlockUnitWorldContext<'a, 'frame, 'services> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub units: &'a mut UnitWorld,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
}

pub fn source_tile(building: &Building) -> SourceTileRef {
    building.tile_ref().clone().into()
}
pub fn building_ref_parts<'a>(
    world: &'a World,
    units: &'a UnitCombatAccess<'_>,
) -> BuildingRefParts<'a> {
    BuildingRefParts {
        buildings: &world.buildings,
        retired_buildings: &world.retired_buildings,
        payloads: &world.payloads.states,
        units: &units.world.units,
        block_units: &units.world.block_units,
        retired_units: &units.world.retired_units,
    }
}
pub fn building_ref_parts_mut<'a>(
    world: &'a mut World,
    units: &'a mut UnitCombatAccess<'_>,
) -> BuildingRefPartsMut<'a> {
    BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.world.units,
        block_units: &mut units.world.block_units,
        retired_units: &mut units.world.retired_units,
    }
}
pub fn resolve_building<'a>(
    world: &'a World,
    units: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> &'a Building {
    building_ref_parts(world, units).resolve(
        reference,
        detached_building.as_slice(),
        detached_unit.as_slice(),
        &[],
    )
}
pub fn resolve_building_mut<'a>(
    world: &'a mut World,
    units: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a mut Unit>,
    detached_building: Option<&'a mut Building>,
) -> &'a mut Building {
    building_ref_parts_mut(world, units).resolve_with_detached(
        reference,
        detached_building,
        detached_unit,
        None,
    )
}

#[derive(Clone)]
pub struct BuildingSplashTask {
    pub building: BuildingRef,
    pub liquid: crate::ctype::ContentRef,
    pub amount: f32,
}
pub fn run_building_splash(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    task: BuildingSplashTask,
    context: PuddleContext,
) -> io::Result<()> {
    let building = resolve_building(world, units, &task.building, None, None);
    let (x, y, radius) = (
        building.x,
        building.y,
        world.resolve_block(&building.block).size * 8 / 2,
    );
    let x = x + world.rng.range_int(radius) as f32;
    let y = y + world.rng.range_int(radius) as f32;
    if let Some(tile) = world.tile_world(x, y) {
        let position = tile.pos();
        Puddles::deposit(
            world,
            combat,
            units,
            frame,
            position,
            position,
            &task.liquid,
            task.amount,
            true,
            true,
            context,
            None,
        )?;
    }
    Ok(())
}

pub fn health_changed(
    world: &mut World,
    units: &UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) {
    let mut indexer = std::mem::take(&mut world.block_indexer);
    let building = resolve_building(world, units, reference, detached_unit, detached_building);
    if frame.services.net.server() {
        frame.services.net_server.build_health_update(building);
    }
    indexer.notify_health_changed(building);
    world.block_indexer = indexer;
}
pub fn heal_building_ref(
    world: &mut World,
    _combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building_mut(
        world,
        units,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    building.health += amount;
    building.health = Mathf::min(building.health, building.max_health);
    // HealthComp.clampHealth explicitly assigns zero after the Java min.
    if building.health.is_nan() {
        building.health = 0.0;
    }
    health_changed(
        world,
        units,
        frame,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    Ok(())
}

fn is_core(world: &World, building: &Building) -> bool {
    world.logistics.definitions.get(&building.block.object_id()).is_some_and(|definition| {
        matches!(&*definition.borrow(), crate::world::blocks::distribution::runtime::LogisticsBlock::Core(_))
    })
}
fn core_damage_allowed(
    world: &mut World,
    units: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    source: Option<TeamId>,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&Building>,
) -> bool {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building,
    );
    if !is_core(world, building) {
        return true;
    }
    let team = building.team;
    let state = crate::world::blocks::distribution::state_refs::state_mut(
        world,
        units,
        reference,
        detached_unit,
        None,
    )
    .unwrap();
    let LogisticsState::Core(core) = state else {
        unreachable!("Core Building owns CoreBuild")
    };
    if core.iframes > 0.0 {
        return false;
    }
    if let Some(source) = source.filter(|&source| source != team) {
        core.last_damage = source;
    }
    true
}
fn filter_damage(
    world: &mut World,
    units: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    amount: f32,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&Building>,
) -> Option<f32> {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building,
    );
    let Some(definition) = world.defense.blocks.get(&building.block.object_id()).cloned() else {
        return Some(amount);
    };
    let definition = definition.borrow();
    let super::runtime::DefenseBlock::ShieldWall(config) = &*definition else {
        return Some(amount);
    };
    let id = building.id;
    let amount = if detached_building.is_some_and(|building| building.reference == *reference) {
        super::runtime::shield_damage_fields(
            config,
            world.defense.states.get_mut(&id).unwrap(),
            detached_building.unwrap(),
            amount,
        )
    } else if world
        .buildings
        .values()
        .any(|building| building.reference == *reference)
    {
        super::runtime::shield_damage_fields(
            config,
            world.defense.states.get_mut(&id).unwrap(),
            &world.buildings[&id],
            amount,
        )
    } else {
        let payload = building_ref_parts_mut(world, units)
            .find_payload(reference, detached_unit, None)
            .unwrap();
        super::runtime::shield_damage_fields(
            config,
            payload.defense.as_mut().unwrap().defense.as_mut().unwrap(),
            &payload.build,
            amount,
        )
    };
    (amount > 0.0).then_some(amount)
}

/// Team overload, optionally wrapped by Building.damage(Bullet, Team, float).
pub fn damage_building_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    source_team: Option<TeamId>,
    source_bullet: Option<EntityHandle>,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
    detached_bullet: Option<&mut crate::entities::bullet::Bullet>,
) -> io::Result<()> {
    if core_damage_allowed(
        world,
        units,
        reference,
        source_team,
        detached_unit.as_deref_mut(),
        detached_building.as_deref(),
    ) {
        damage_building_direct_ref(
            world,
            combat,
            units,
            frame,
            reference,
            amount,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
    }
    if let Some(source) = source_bullet {
        let mut event = world.build_damage_event.clone();
        event.set(reference.clone(), source);
        frame.fire_combat_event(
            world,
            units,
            combat,
            &mut event,
            detached_unit,
            detached_building,
            detached_bullet,
        )?;
    }
    Ok(())
}
/// HealthComp.damage(float, boolean) for Building objects. BuildingComp and
/// every fixed-source override of damage(float) leave hitTime unchanged; the
/// wrapper's optional hitTime restoration therefore leaves this body unchanged.
pub fn damage_building_with_effect_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    amount: f32,
    _with_effect: bool,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    damage_building_direct_ref(
        world, combat, units, frame, reference, amount, detached_unit, detached_building,
    )
}
/// Virtual damage(float), including ShieldWall, but not Core's Team overload.
pub fn damage_building_direct_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    // CoreBuild.damage(float) notifies Control before the inherited damage body.
    let local_core = {
        let building = resolve_building(world, units, reference, detached_unit.as_deref(), detached_building.as_deref());
        is_core(world, building) && frame.services.local_player_id
            .is_some_and(|player| frame.players.player(player).team == building.team)
            && frame.services.announcements.is_some()
    };
    if local_core {
        frame.services.announcements.as_ref().unwrap().set_last_damaged_core(reference.clone());
        frame.fire_combat_trigger(world, units, combat, crate::game::event_type::Trigger::TeamCoreDamage,
            detached_unit.as_deref_mut(), detached_building.as_deref_mut())?;
    }
    if world.defense.accepts_damage(resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )) == Some(false)
    {
        return Ok(());
    }
    if let Some(amount) = filter_damage(
        world,
        units,
        reference,
        amount,
        detached_unit.as_deref_mut(),
        detached_building.as_deref(),
    ) {
        damage_building_base_ref(
            world,
            combat,
            units,
            frame,
            reference,
            amount,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
    }
    Ok(())
}
/// Inherited body for Wall overrides that have already absorbed shield damage.
pub fn damage_building_base_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if building.dead {
        return Ok(());
    }
    let multiplier = frame.state.rules.borrow().block_health(building.team);
    let damage = if Mathf::zero(multiplier) {
        building.health + 1.0
    } else {
        amount / multiplier
    };
    let time = world.time;
    let client = frame.services.net.client();
    let building = resolve_building_mut(
        world,
        units,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    building.last_damage_time = time;
    if !client {
        building.health -= damage;
    }
    health_changed(
        world,
        units,
        frame,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .health
        <= 0.0
    {
        kill_building_ref(
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit,
            detached_building,
        )?;
    }
    Ok(())
}
pub fn kill_building_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::BuildDestroyed) {
        killed(
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::BuildDestroyed) {
        let position = resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .pos();
        let packet = RpcPacket::new(RpcId::BuildDestroyed, |out| out.write_i32(position))?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}
pub fn killed(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building_mut(
        world,
        units,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    building.dead = true;
    let mut event = BlockDestroyEvent::new(source_tile(building));
    frame.fire_event(
        world,
        units,
        combat,
        &mut event,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    on_destroyed(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    let tile = source_tile(resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    ));
    if let Some(occupant) = tile.building_ref(world).cloned() {
            if detached_building
                .as_ref()
                .is_some_and(|building| building.reference == occupant)
            {
                world.remove_detached_building_with_context(
                    detached_building.as_deref_mut().unwrap(),
                    combat,
                    units,
                    frame,
                    detached_unit.as_deref_mut(),
                )?;
            } else {
                world.remove_building_with_context(
                    occupant.id(),
                    combat,
                    units,
                    frame,
                    detached_unit.as_deref_mut(),
                )?;
            }
    }
    let building = resolve_building_mut(
        world,
        units,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    if building.added {
        if let Some(group) = building.update_group.take() {
            group.remove(building.id);
        }
        building.added = false;
    }
    building.stop_sound_loop();
    after_destroyed(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit,
        detached_building,
    )
}

pub fn on_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if is_core(
        world,
        resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ),
    ) {
        return crate::world::blocks::storage::core_lifecycle::on_destroyed(
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit,
            detached_building,
        );
    }
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if world.resolve_block(&building.block).subclass.as_deref() == Some("ConstructBlock") {
        let (sound_x, sound_y) = sound_position(world, building);
        frame.emit_plain_effect(
            &world.timers,
            "blockExplosionSmoke",
            sound_x,
            sound_y,
            0.0,
            crate::arc::graphics::Color::WHITE,
        );
        let building = resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let floor = &world.resolve_tile(building.tile_ref()).floor;
        let floor_block = world.resolve_block(floor);
        let rubble = !floor_block.solid && world.floor(floor).unwrap().has_surface(floor_block);
        let (x, y, size) = (building.x, building.y, world.resolve_block(&building.block).size);
        if rubble && !frame.services.headless {
            crate::entities::decals::Decals::rubble(
                world,
                &BorrowedRegions(frame.services.regions.unwrap()),
                false,
                x,
                y,
                size,
            );
        }
        return Ok(());
    }
    crate::world::blocks::payloads::payload_lifecycle::on_destroyed(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    on_destroyed_base(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    crate::world::blocks::power::generator_explosion::dispatch_on_explosion(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    resolve_building_mut(
        world, units, reference,
        detached_unit.as_deref_mut(), detached_building.as_deref_mut(),
    ).stop_sound_loop();
    Ok(())
}
pub fn after_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if is_core(
        world,
        resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ),
    ) {
        return crate::world::blocks::storage::core_lifecycle::after_destroyed(
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit,
            detached_building,
        );
    }
    after_destroyed_base(
        world,
        combat,
        units,
        frame,
        reference,
        detached_unit,
        detached_building,
    )
}
pub fn on_destroyed_base(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let block_reference = building.block.clone();
    let block = world.resolve_block(&block_reference);
    let (x, y) = (building.x, building.y);
    let mut cap = block.item_capacity;
    let state = crate::world::blocks::distribution::state_refs::state(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if let Some(LogisticsState::Storage { linked_core }) = state {
        cap = crate::world::blocks::storage::StorageBlock::explosion_item_cap(
            cap,
            linked_core.is_some(),
        );
    }
    let mut explosiveness = block.base_explosiveness;
    let mut flammability = 0.0;
    let mut power = 0.0;
    if block.has_items {
        for item in world.items.iter() {
            let amount = building.items.as_ref().unwrap().get(&item.reference()).min(cap) as f32;
            explosiveness += item.explosiveness * amount;
            flammability += item.flammability * amount;
            power += item.charge * amount.powf(1.1) * 150.0;
        }
    }
    let mut liquids = Vec::new();
    if block.has_liquids {
        let module = building.liquids.as_ref().unwrap();
        flammability +=
            module.sum(&world.liquids, |liquid, amount| world.liquids.resolve(&liquid).flammability * amount / 2.0);
        explosiveness += module
            .sum(&world.liquids, |liquid, amount| world.liquids.resolve(&liquid).explosiveness * amount / 2.0);
        module.each(&world.liquids, |liquid, amount| liquids.push((liquid, amount)));
    }
    if let Some(consumer) = &block.cons_power {
        if consumer.power().buffered {
            power += building.power.as_ref().unwrap().status * consumer.power().capacity;
        }
    }
    if frame.state.rules.borrow().damage_explosions {
        for (liquid, amount) in liquids {
            let splash = (amount / 4.0).clamp(0.0, 10.0);
            let mut index = 0;
            while (index as f32) < (amount / 5.0).clamp(0.0, 30.0) {
                world.timers.schedule(
                    index as f32 / 2.0,
                    SimulationTask::BuildingSplash(BuildingSplashTask {
                        building: reference.clone(),
                        liquid: liquid.clone(),
                        amount: splash,
                    }),
                );
                index += 1;
            }
        }
    }
    let (flammability_scale, explosiveness_scale, size, destroy_effect, base_shake) = {
        let block = world.resolve_block(&block_reference);
        (block.flammability_scale, block.explosiveness_scale, block.size,
            block.destroy_effect.clone(), block.base_shake)
    };
    let damage_explosions = frame.state.rules.borrow().damage_explosions;
    combat.dynamic_explosion(
        world,
        x,
        y,
        flammability * flammability_scale,
        explosiveness * 3.5 * explosiveness_scale,
        power,
        8.0 * size as f32 / 2.0,
        damage_explosions,
        true,
        None,
        &destroy_effect,
        base_shake,
        frame,
    );
    let rubble = {
        let building = resolve_building(world, units, reference,
            detached_unit.as_deref(), detached_building.as_deref());
        let floor = &world.resolve_tile(building.tile_ref()).floor;
        world.resolve_block(&block_reference).create_rubble
            && !world.resolve_block(floor).solid
            && !world.floor(floor).unwrap().is_liquid
    };
    if rubble && !frame.services.headless {
        let size = world.resolve_block(&block_reference).size;
        crate::entities::decals::Decals::rubble(
            world,
            &BorrowedRegions(frame.services.regions.unwrap()),
            false,
            x,
            y,
            size,
        );
    }
    if !frame.services.headless {
        play_destroy_sound(
            world,
            combat,
            frame,
            reference,
            units,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        let additional = if explosiveness > 40.0 {
            Some(if world.rng.chance(0.5) {
                "blockExplodeExplosive"
            } else {
                "blockExplodeExplosiveAlt"
            })
        } else if flammability > 5.0 {
            Some("blockExplodeFlammable")
        } else {
            None
        };
        if let Some(sound) = additional {
            extra_destroy_sound(
                world,
                frame,
                units,
                reference,
                &block_reference,
                sound,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
        }
        if power > 30000.0 {
            extra_destroy_sound(
                world,
                frame,
                units,
                reference,
                &block_reference,
                "blockExplodeElectricBig",
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
        } else if power > 2000.0 {
            extra_destroy_sound(
                world,
                frame,
                units,
                reference,
                &block_reference,
                "blockExplodeElectric",
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
        }
    }
    Ok(())
}
fn sound_position(world: &World, building: &Building) -> (f32, f32) {
    let tile = world.resolve_tile(building.tile_ref());
    let block = world.resolve_block(&tile.block);
    (tile.drawx(block), tile.drawy(block))
}
struct BorrowedRegions<'a>(&'a dyn crate::graphics::draw::RegionSource);
impl crate::graphics::draw::RegionSource for BorrowedRegions<'_> {
    fn region(&self, name: &str) -> crate::graphics::TextureRegion {
        self.0.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.0.has_region(name)
    }
    fn is_found(&self, region: &crate::graphics::TextureRegion) -> bool {
        self.0.is_found(region)
    }
}
fn extra_destroy_sound(
    world: &mut World,
    frame: &mut UnitFrameContext<'_, '_>,
    units: &UnitCombatAccess<'_>,
    reference: &BuildingRef,
    block: &ContentRef,
    sound: &str,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) {
    let (x, y) = sound_position(
        world,
        resolve_building(world, units, reference, detached_unit, detached_building),
    );
    let block = world.blocks.resolve(block);
    let pitch = world.rng.random(block.destroy_pitch_min, block.destroy_pitch_max);
    frame.services.sound_at(&mut world.rng, sound, x, y, pitch, block.destroy_sound_volume);
}
pub fn play_destroy_sound(
    world: &mut World,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    units: &mut UnitCombatAccess<'_>,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if is_core(
        world,
        resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ),
    ) {
        return crate::world::blocks::storage::core_lifecycle::play_destroy_sound(
            world,
            combat,
            frame,
            reference,
            units,
            detached_unit,
            detached_building,
        );
    }
    play_destroy_sound_base(
        world,
        combat,
        frame,
        reference,
        units,
        detached_unit,
        detached_building,
    )
}
pub fn play_destroy_sound_base(
    world: &mut World,
    _combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    units: &mut UnitCombatAccess<'_>,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (x, y) = sound_position(world, building);
    let block_reference = building.block.clone();
    let (name, choices, pitch, volume) = {
        let block = world.blocks.resolve(&block_reference);
        let name = block.destroy_sound.clone();
        let choices = std::rc::Rc::clone(&block.destroy_sound_choices);
        let pitch = world.rng.random(block.destroy_pitch_min, block.destroy_pitch_max);
        (name, choices, pitch, block.destroy_sound_volume)
    };
    if choices.is_empty() {
        frame.services.sound_at(&mut world.rng, &name, x, y, pitch, volume);
    } else {
        frame.services.sound_random_at(&mut world.rng, &choices, x, y, pitch, volume);
    }
    Ok(())
}
pub fn after_destroyed_base(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let block = world.resolve_block(&building.block);
    if let Some(bullet) = block.destroy_bullet {
        let team = if block.destroy_bullet_same_team {
            building.team
        } else {
            0
        };
        let mut spawn = BulletSpawn::new(
            bullet,
            team,
            building.x,
            building.y,
            Mathf::random_seed_max(building.id as i64, 360.0),
        );
        spawn.owner = Some(building.id);
        spawn.owner_building = Some(reference.clone());
        spawn.damage_multiplier = frame.state.rules.borrow().block_damage(building.team);
        combat.create_with_detached(
            world,
            spawn,
            units,
            detached_unit,
            detached_building,
            frame,
        )?;
    }
    Ok(())
}

impl BlockUnitWorldContext<'_, '_, '_> {
    pub fn damage_detached_building(
        &mut self,
        building: &mut Building,
        amount: f32,
    ) -> io::Result<()> {
        let reference = building.object_ref();
        damage_building_direct_ref(
            self.world,
            self.combat,
            &mut UnitCombatAccess::new(self.units),
            self.frame,
            &reference,
            amount,
            None,
            Some(building),
        )
    }
    pub fn heal_detached_building(
        &mut self,
        building: &mut Building,
        amount: f32,
    ) -> io::Result<()> {
        let reference = building.object_ref();
        heal_building_ref(
            self.world,
            self.combat,
            &mut UnitCombatAccess::new(self.units),
            self.frame,
            &reference,
            amount,
            None,
            Some(building),
        )
    }
}
impl BlockUnitContext for BlockUnitWorldContext<'_, '_, '_> {
    fn building(&self, reference: &BuildingRef) -> &Building {
        self.world.resolve_building_ref(self.units, reference, None)
    }
    fn block(&self, reference: &ContentRef) -> &Block {
        self.world.resolve_block(reference)
    }
    fn is_building_valid(&self, reference: &BuildingRef) -> bool {
        self.world.building_is_valid(self.building(reference))
    }
    fn kill_building(&mut self, reference: &BuildingRef) -> io::Result<()> {
        kill_building_ref(
            self.world,
            self.combat,
            &mut UnitCombatAccess::new(self.units),
            self.frame,
            reference,
            None,
            None,
        )
    }
    fn damage_building(
        &mut self,
        reference: &BuildingRef,
        amount: f32,
        with_effect: bool,
    ) -> io::Result<()> {
        damage_building_with_effect_ref(
            self.world,
            self.combat,
            &mut UnitCombatAccess::new(self.units),
            self.frame,
            reference,
            amount,
            with_effect,
            None,
            None,
        )
    }
    fn change_building_team(&mut self, reference: &BuildingRef, team: TeamId) -> io::Result<()> {
        change_team(
            self.world,
            self.combat,
            self.units,
            self.frame,
            reference,
            team,
            true,
            None,
            None,
        )
    }
}

thread_local! {
    static PROXIMITY_BUILDINGS: std::cell::RefCell<crate::arc::structs::ObjectSet<BuildingRef>> =
        std::cell::RefCell::new(crate::arc::structs::ObjectSet::new());
}

pub(crate) enum BuildingRemovalStep {
    ProximityUpdate(BuildingRef),
    ProximityRebuild(BuildingRef),
    BeforeTile(crate::world::TileRef),
    AfterTile(crate::world::TileRef),
}

/// BuildingComp.tmpTiles retains its backing table across source calls.
pub(crate) fn proximity_buildings(
    world: &World,
    x: i32,
    y: i32,
    size: i32,
    team: Option<TeamId>,
) -> Vec<BuildingRef> {
    PROXIMITY_BUILDINGS.with(|scratch| {
        let mut scratch = scratch.borrow_mut();
        scratch.clear();
        for edge in crate::world::edges::get_edges(size) {
            if let Some(building) = world.build(x + edge.x, y + edge.y) {
                if team.is_none_or(|team| team == building.team) {
                    scratch.add(building.object_ref());
                }
            }
        }
        scratch.iter().cloned().collect()
    })
}
impl World {
    fn collect_building_proximity_ref(
        &mut self,
        reference: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
    ) -> Vec<BuildingRef> {
        let building = resolve_building(self, access, reference, None, None);
        let (x, y, team, size) = (
            building.tile_x(), building.tile_y(), building.team,
            self.resolve_block(&building.block).size,
        );
        resolve_building_mut(self, access, reference, None, None).proximity.clear();
        let nearby = proximity_buildings(self, x, y, size, Some(team));
        for other_ref in &nearby {
            let other = resolve_building_mut(self, access, other_ref, None, None);
            if !other.proximity.contains(reference) {
                other.proximity.push(reference.clone());
            }
        }
        resolve_building_mut(self, access, reference, None, None)
            .proximity.extend(nearby.iter().cloned());
        nearby
    }
    pub fn update_building_proximity(
        &mut self, id: crate::EntityId, access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        self.update_building_proximity_with_context(id, access, frame);
    }
    pub fn update_building_proximity_with_context(
        &mut self,
        id: crate::EntityId,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let reference = self.buildings[&id].object_ref();
        self.update_building_proximity_ref(&reference, access, frame);
    }
    pub fn update_building_proximity_ref(
        &mut self,
        reference: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let nearby = self.collect_building_proximity_ref(reference, access);
        self.building_proximity_added_ref(reference, access, frame);
        super::runtime::DefenseRuntime::door_proximity_added_ref(self, reference, access, frame);
        self.building_proximity_updated_ref(reference, access, frame);
        for other in nearby {
            self.building_proximity_updated_ref(&other, access, frame);
        }
        frame.recache_building(self, resolve_building(self, access, reference, None, None));
    }
    pub fn building_proximity_updated_with_context(
        &mut self,
        position: crate::TilePosition,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let reference = self.current_build_ref(position).unwrap();
        self.building_proximity_updated_ref(&reference, access, frame);
    }
    pub fn building_proximity_updated_ref(
        &mut self,
        reference: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let building = resolve_building(self, access, reference, None, None);
        if is_core(self, building) {
            crate::world::blocks::storage::core_lifecycle::on_proximity_update(
                self, access, frame.state, reference,
            );
        } else if self.logistics.definitions.get(&building.block.object_id()).is_some_and(|definition| {
            matches!(&*definition.borrow(), crate::world::blocks::distribution::runtime::LogisticsBlock::Unloader(_))
        }) {
            self.unloader_proximity_updated_with_context(reference, access, frame);
        } else if self.production.blocks.get(&building.block.object_id()).is_some_and(|definition| {
            matches!(&*definition.borrow(),
                crate::world::blocks::production::runtime::ProductionBlock::SolidPump(_)
                    | crate::world::blocks::production::runtime::ProductionBlock::Fracker(_))
        }) {
            // SolidPumpBuild.onProximityUpdate deliberately calls the inherited
            // onProximityAdded (power graph update), not onProximityUpdate (noSleep).
            self.power_proximity_added_ref(reference, access, frame);
            crate::world::blocks::production::ProductionRuntime::proximity_updated_ref(
                self, reference, access, frame,
            );
        } else {
            self.building_proximity_updated_ref_dispatch(reference, access, frame);
        }
    }
}

pub fn check_allow_update(
    world: &mut World,
    units: &mut UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) {
    let building = resolve_building(
        world,
        units,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let block = world.resolve_block(&building.block);
    let rules = &frame.state.rules.borrow();
    let editor_tile = world.resolve_tile(building.tile_ref()).is_editor_tile();
    let allowed = building.team != 0
        && block.supports_env(rules.env)
        && (editor_tile
            || block.privileged
            || !rules.limit_map_area
            || !rules.disable_outside_area
            || (building.tile_x() >= rules.limit_x
                && building.tile_y() >= rules.limit_y
                && building.tile_x() <= rules.limit_x + rules.limit_width
                && building.tile_y() <= rules.limit_y + rules.limit_height));
    if !allowed {
        resolve_building_mut(world, units, reference, detached_unit, detached_building).enabled =
            false;
    }
}

pub fn change_team(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    next: TeamId,
    update_power: bool,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let access = UnitCombatAccess::new(units);
    if is_core(
        world,
        resolve_building(
            world,
            &access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        ),
    ) {
        return crate::world::blocks::storage::core_lifecycle::change_team(
            world,
            combat,
            access.world,
            frame,
            reference,
            next,
            update_power,
            detached_unit,
            detached_building,
        );
    }
    change_team_base(
        world,
        combat,
        access.world,
        frame,
        reference,
        next,
        update_power,
        detached_unit,
        detached_building,
    )
}
pub fn change_team_base(
    world: &mut World,
    combat: &mut CombatWorld,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    next: TeamId,
    update_power: bool,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let mut access = UnitCombatAccess::new(units);
    let building = resolve_building(
        world,
        &access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if building.team == next {
        return Ok(());
    }
    let forced = world.resolve_block(&building.block).force_team;
    if let Some(team) = forced {
        resolve_building_mut(
            world,
            &mut access,
            reference,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .team = team;
    }
    let building = resolve_building(
        world,
        &access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (previous, id, position, has_power) = (
        building.team,
        building.id,
        building.tile,
        building.power.is_some(),
    );
    if previous == next {
        return Ok(());
    }
    let source_tile = building.tile_ref().clone();
    let valid = world.building_is_valid(building);
    if valid {
        let mut indexer = std::mem::take(&mut world.block_indexer);
        indexer.remove_index_with(
            world,
            &BuildingIndexContext::new(world, access.world).with_detached(
                detached_building.as_deref().as_slice(), detached_unit.as_deref().as_slice(), &[],
            ),
            world.resolve_tile(&source_tile),
            &combat.bullet_types,
            &frame.detached_turrets,
        );
        world.block_indexer = indexer;
    }
    resolve_building_mut(
        world,
        &mut access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )
    .team = next;
    if has_power && update_power {
        world.change_team_power_ref(reference, &mut access, detached_unit.as_deref_mut(), detached_building.as_deref_mut());
    }
    if valid {
        let mut indexer = std::mem::take(&mut world.block_indexer);
        indexer.add_index(world, &BuildingIndexContext::new(world, access.world).with_detached(
            detached_building.as_deref().as_slice(), detached_unit.as_deref().as_slice(), &[],
        ), world.resolve_tile(&source_tile), &combat.bullet_types, &frame.detached_turrets);
        world.block_indexer = indexer;
        let mut event = world.build_team_change_event.clone();
        event.set(previous, reference.clone());
        frame.fire_event(
            world,
            &mut access,
            combat,
            &mut event,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        let status_damage = |reference: &crate::type_::StatusEffectRef| access.world.status_effects.resolve(reference).damage;
        let building_solid = |building: &Building| {
            world
                .defense
                .check_solid(building)
                .unwrap_or_else(|| building.check_solid())
        };
        let adapter = crate::ai::WorldPathAdapter {
            world,
            rules: &frame.state.rules,
            status_damage: &status_damage,
            building_solid: &building_solid,
        };
        frame.paths.update_tile(
            &adapter,
            world.resolve_tile(&source_tile),
            &mut access.world.ai.control_pathfinder,
            frame.services.net.client(),
        );
        world.update_building_proximity_ref(reference, &mut access, frame);
    }
    check_allow_update(
        world,
        &mut access,
        frame,
        reference,
        detached_unit,
        detached_building,
    );
    Ok(())
}
