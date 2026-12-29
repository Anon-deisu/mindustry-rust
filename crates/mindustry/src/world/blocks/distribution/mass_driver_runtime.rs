// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
//! Synchronous MassDriver callbacks over the canonical building and bullet stores.
use super::{
    mass_driver::{
        DriverBulletData, DriverRelease, DriverShot, DriverState, MassDriverBuild,
        MassDriverFireContext,
    },
    runtime::{LogisticsBlock, LogisticsState},
    state_refs,
    transfer_refs::dump_accumulate_ref,
};
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        BulletSpawn, CombatWorld, Unit, UnitCombatAccess, bullet::BulletData,
        combat_world::CombatEvent, simulation_timers::SimulationTask,
    },
    world::{Building, BuildingRef, ItemContext, building_ref},
};
use std::{
    cell::{Ref, RefCell},
    io,
    rc::Rc,
};

/// Called once when the content loader registers this block's actual BulletType.
pub fn register(world: &mut World, combat: &mut CombatWorld, block: &crate::ctype::ContentRef) {
    let definition = world.logistics.definitions[&block.object_id()].clone();
    let definition_body = definition.borrow();
    let LogisticsBlock::MassDriver(config) = &*definition_body else {
        unreachable!()
    };
    let bullet = combat.allocate_definition(config.bullet.clone().into());
    world
        .logistics
        .mass_driver_bullets
        .insert(block.object_id(), bullet);
}

pub struct LiveMassDriverContext<'a, 'frame, 'services, 'units> {
    pub combat: &'a mut CombatWorld,
    pub access: &'a mut UnitCombatAccess<'units>,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
}

impl MassDriverFireContext for LiveMassDriverContext<'_, '_, '_, '_> {
    fn item_context(&self) -> ItemContext<'_> {
        ItemContext {
            rules: &self.frame.state.rules,
        }
    }
    fn building_position(&self, world: &World, reference: &BuildingRef) -> [f32; 2] {
        let building = world.resolve_building_ref(self.access.world, reference, None);
        [building.x, building.y]
    }
    fn fire(&mut self, world: &mut World, shot: DriverShot) -> io::Result<()> {
        let source = shot.data.from.clone();
        let mut spawn = BulletSpawn::new(
            world.logistics.mass_driver_bullets[&shot.block.object_id()],
            shot.team,
            shot.x,
            shot.y,
            shot.rotation,
        );
        spawn.set_owner(Some(source.clone().into()));
        spawn.damage = shot.damage;
        spawn.velocity_scale = shot.velocity_scale;
        spawn.lifetime_scale = shot.lifetime_scale;
        spawn.data = Some(BulletData::Driver(Rc::new(RefCell::new(shot.data))));
        self.combat.create(world, spawn, self.access, self.frame)?;

        // Bullet.init runs synchronously, so resume through the original building.
        let building = world.resolve_building_ref(self.access.world, &source, None);
        let definition = world.logistics.definitions[&building.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::MassDriver(config) = &*definition_body else {
            unreachable!()
        };
        let (x, y) = (building.x, building.y);
        let effect_x = x + Angles::trnsx(shot.rotation, config.translation);
        let effect_y = y + Angles::trnsy(shot.rotation, config.translation);
        self.frame.emit_plain_effect(
            &world.timers,
            &config.shoot_effect,
            effect_x,
            effect_y,
            shot.rotation,
            Color::WHITE,
        );
        self.frame.emit_plain_effect(
            &world.timers,
            &config.smoke_effect,
            effect_x,
            effect_y,
            shot.rotation,
            Color::WHITE,
        );
        self.combat.events.push(CombatEvent::Shake {
            x,
            y,
            intensity: config.shake,
            duration: config.shake,
        });
        let name = config.shoot_sound.clone();
        let volume = config.shoot_sound_volume;
        let pitch = 1.0 + world.rng.range(0.2);
        self.combat.events.push(CombatEvent::Sound {
            name,
            x,
            y,
            pitch,
            volume,
        });
        Ok(())
    }
    fn schedule_release(&mut self, world: &mut World, delay: f32, release: DriverRelease) {
        world
            .timers
            .run(delay, SimulationTask::MassDriverRelease(release));
    }
}

fn driver_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
) -> &'a MassDriverBuild {
    let LogisticsState::MassDriver(state) =
        state_refs::state(world, access, reference, None, None).unwrap()
    else {
        unreachable!("MassDriver owns its canonical MassDriverBuild");
    };
    state
}

fn driver_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
) -> &'a mut MassDriverBuild {
    let LogisticsState::MassDriver(state) =
        state_refs::state_mut(world, access, reference, None, None).unwrap()
    else {
        unreachable!("MassDriver owns its canonical MassDriverBuild");
    };
    state
}

/// All state writes occur in the canonical slot before any transfer or event.
/// In particular, no cloned work state is reinserted after BulletCreateEvent.
pub fn update(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let source = world.build_at(position).unwrap().object_ref();
    update_ref(world, combat, access, frame, source, delta)
}

pub(crate) fn update_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: BuildingRef,
    delta: f32,
) -> io::Result<()> {
    let building = world.resolve_building_ref(access.world, &source, None);
    let definition = world.logistics.definitions[&building.block.object_id()].clone();
    let config = || {
        Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::MassDriver(config) => config,
            _ => unreachable!(),
        })
    };
    let state = driver_state(world, access, &source);
    let has_link = state.link_valid_building(&config(), world, building);
    let target = world
        .build_at(state.link)
        .map(|building| building.object_ref());
    let link = target.as_ref().map(|reference| {
        world
            .resolve_building_ref(access.world, reference, None)
            .tile
    });
    let invalid_shooter = state.current_shooter().is_some_and(|reference| {
        !state.shooter_valid(&config(), world, access.world, building, reference)
    });
    let edelta = building.edelta(delta);
    let capacity = world.resolve_block(&building.block).item_capacity;
    let free_space = capacity - building.items.as_ref().unwrap().total();
    let state = driver_state_mut(world, access, &source);
    if has_link {
        state.link = link.unwrap();
    }
    if state.reload_counter > 0.0 {
        state.reload_counter = Mathf::clamp(state.reload_counter - edelta / config().reload);
    }
    if invalid_shooter {
        state.waiting_shooters.remove(0);
    }
    if state.state == DriverState::Idle {
        if !state.waiting_shooters.is_empty() && free_space >= config().min_distribute {
            state.state = DriverState::Accepting;
        } else if has_link {
            state.state = DriverState::Shooting;
        }
    }
    let dump = matches!(state.state, DriverState::Idle | DriverState::Accepting);
    if dump {
        dump_accumulate_ref(
            world, combat, access, frame, &source, None, delta, None, None,
        )?;
    }
    let building = world.resolve_building_ref(access.world, &source, None);
    if building.efficiency <= 0.0 {
        return Ok(());
    }
    let state = driver_state(world, access, &source);
    let free_space = capacity - building.items.as_ref().unwrap().total();
    let efficiency = building.efficiency;
    if state.state == DriverState::Accepting {
        if state.current_shooter().is_none() || free_space < config().min_distribute {
            driver_state_mut(world, access, &source).state = DriverState::Idle;
            return Ok(());
        }
        let shooter =
            world.resolve_building_ref(access.world, state.current_shooter().unwrap(), None);
        let target_rotation = Angles::angle_between(building.x, building.y, shooter.x, shooter.y);
        let state = driver_state_mut(world, access, &source);
        state.rotation = Angles::move_toward(
            state.rotation,
            target_rotation,
            config().rotate_speed * efficiency,
        );
    } else if state.state == DriverState::Shooting {
        if !has_link
            || (!state.waiting_shooters.is_empty() && free_space >= config().min_distribute)
        {
            driver_state_mut(world, access, &source).state = DriverState::Idle;
            return Ok(());
        }
        let target = target.unwrap();
        let other = world.resolve_building_ref(access.world, &target, None);
        let target_rotation = Angles::angle_between(building.x, building.y, other.x, other.y);
        if building.items.as_ref().unwrap().total() >= config().min_distribute
            && world.resolve_block(&other.block).item_capacity
                - other.items.as_ref().unwrap().total()
                >= config().min_distribute
        {
            let other = driver_state_mut(world, access, &target);
            if !other.waiting_shooters.contains(&source) {
                other.waiting_shooters.push(source.clone());
            }
            let state = driver_state_mut(world, access, &source);
            if state.reload_counter <= 0.0001 {
                state.rotation = Angles::move_toward(
                    state.rotation,
                    target_rotation,
                    config().rotate_speed * efficiency,
                );
                let rotation = state.rotation;
                let other = driver_state(world, access, &target);
                if other.current_shooter() == Some(&source)
                    && other.state == DriverState::Accepting
                    && Angles::near(rotation, target_rotation, 2.0)
                    && Angles::near(other.rotation, target_rotation + 180.0, 2.0)
                {
                    driver_state_mut(world, access, &source).reload_counter = 1.0;
                    let other = world.resolve_building_ref(access.world, &target, None);
                    // fire() uses tile.block().itemCapacity and tile.angleTo(target),
                    // even when the source is travelling on the shared emptyTile.
                    let building = world.resolve_building_ref(access.world, &source, None);
                    let tile = world.resolve_tile(building.tile_ref());
                    let base = world.resolve_block(&tile.block);
                    let capacity = base.item_capacity;
                    let angle = Angles::angle_between(
                        tile.drawx(base),
                        tile.drawy(base),
                        other.x,
                        other.y,
                    );
                    let item_count = world.item_count;
                    let building =
                        crate::world::blocks::defense::block_unit_world::resolve_building_mut(
                            world, access, &source, None, None,
                        );
                    let mut data = DriverBulletData {
                        from: source.clone(),
                        to: target.clone(),
                        items: vec![0; item_count],
                    };
                    let mut total_used = 0;
                    for (id, amount) in data.items.iter_mut().enumerate() {
                        let inventory = building.items.as_mut().unwrap();
                        *amount = inventory.get(id as ContentId).min(capacity - total_used);
                        total_used += *amount;
                        inventory.remove(id as ContentId, *amount);
                    }
                    let shot = DriverShot {
                        data,
                        team: building.team,
                        block: building.block.clone(),
                        source_x: building.x,
                        source_y: building.y,
                        x: building.x + Angles::trnsx(angle, config().translation),
                        y: building.y + Angles::trnsy(angle, config().translation),
                        rotation: angle,
                        damage: total_used as f32 / 2.0,
                        velocity_scale: config().bullet_speed * building.time_scale,
                        lifetime_scale: config().bullet_lifetime / building.time_scale,
                    };
                    let mut context = LiveMassDriverContext {
                        combat,
                        access,
                        frame,
                    };
                    context.fire(world, shot)?;
                    let building = world.resolve_building_ref(context.access.world, &source, None);
                    let other = world.resolve_building_ref(context.access.world, &target, None);

                    let distance = Mathf::dst(building.x, building.y, other.x, other.y);
                    let arrival = Mathf::min(
                        config().bullet_lifetime / building.time_scale,
                        distance / (config().bullet_speed * building.time_scale),
                    );
                    context.schedule_release(
                        world,
                        arrival,
                        DriverRelease {
                            from: source.clone(),
                            to: target,
                        },
                    );
                    driver_state_mut(world, context.access, &source).state = DriverState::Idle;
                }
            }
        }
    }
    Ok(())
}

/// Called while holding the bullet's shared DriverBulletData, before its remove.
/// The leaf performs transfer, this visual closure, then reloadCounter = 1.
pub fn receive(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    data: &mut DriverBulletData,
    bullet_position: [f32; 2],
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) {
    let building = world.resolve_building_ref_with_detached(
        access.world,
        reference,
        detached_building.as_deref().as_slice(),
        detached_unit.as_deref().as_slice(),
        &[],
    );
    let (block_id, id) = (building.block.clone(), building.id);
    let definition = world.logistics.definitions[&block_id.object_id()].clone();
    let config = || {
        Ref::map(definition.borrow(), |value| match value {
            LogisticsBlock::MassDriver(config) => config,
            _ => unreachable!(),
        })
    };
    let capacity = world.resolve_block(&block_id).item_capacity;
    let (building, state) = if detached_building
        .as_ref()
        .is_some_and(|building| building.reference == *reference)
    {
        let building = detached_building.unwrap();
        let state = world.logistics.states.get_ref_mut(reference).unwrap();
        (building, state)
    } else if world
        .buildings
        .get(&id)
        .is_some_and(|building| building.reference == *reference)
    {
        let building = world.buildings.get_mut(&id).unwrap();
        let state = world.logistics.states.get_ref_mut(reference).unwrap();
        (building, state)
    } else {
        let units = &mut *access.world;
        let payload = building_ref::BuildingRefPartsMut {
            buildings: &mut world.buildings,
            retired_buildings: &mut world.retired_buildings,
            payloads: &mut world.payloads.states,
            units: &mut units.units,
            block_units: &mut units.block_units,
            retired_units: &mut units.retired_units,
        }
        .find_payload(reference, detached_unit, None)
        .unwrap();
        (
            &mut payload.build,
            payload.logistics.as_deref_mut().unwrap(),
        )
    };
    let LogisticsState::MassDriver(state) = state else {
        unreachable!()
    };
    state.handle_payload(building, capacity, data, |building| {
        combat.events.push(CombatEvent::Shake {
            x: building.x,
            y: building.y,
            intensity: config().shake,
            duration: config().shake,
        });
        frame.emit_plain_effect(
            &world.timers,
            &config().receive_effect,
            bullet_position[0],
            bullet_position[1],
            0.0,
            Color::WHITE,
        );
        combat.events.push(CombatEvent::Sound {
            name: config().receive_sound.clone(),
            x: building.x,
            y: building.y,
            pitch: 1.0 + world.rng.range(0.2),
            volume: config().shoot_sound_volume,
        });
    });
}
