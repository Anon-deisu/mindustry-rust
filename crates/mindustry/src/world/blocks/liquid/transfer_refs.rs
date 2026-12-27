// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java
//! Synchronous liquid calls retain each receiver across unlock and damage listeners.
use super::LiquidWorldView;
use crate::{
    ContentId,
    arc::{graphics::Color, math::Mathf},
    core::{World, runtime_context::UnitFrameContext},
    ctype::RuntimeUnlockContext,
    entities::{CombatWorld, Unit, UnitCombatAccess},
    game::event_type::UnlockEvent,
    world::{
        Building, BuildingRef, Tile,
        blocks::{
            defense::block_unit_world::{
                damage_building_direct_ref, resolve_building, resolve_building_mut,
            },
            distribution::{
                ItemWorldView,
                item_bridge::BridgeWorldView,
                runtime::{LogisticsBlock, LogisticsState},
                transfer_refs::{RefKey, TransferView, increment_dump},
            },
            payloads::runtime::PayloadDefinition,
        },
    },
};
use std::io;

impl LiquidWorldView<RefKey> for TransferView<'_, '_> {
    fn building(&self, key: RefKey) -> &Building {
        ItemWorldView::building(self, key)
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &crate::world::Block {
        self.world.resolve_block(reference)
    }
    fn nearby(&self, key: RefKey, direction: i32) -> Option<RefKey> {
        self.nearby_key(key, direction)
    }
    fn relative_direction(&self, source: RefKey, destination: RefKey) -> i32 {
        TransferView::relative_direction(self, source, destination)
    }
    fn proximity_contains(&self, source: RefKey, destination: RefKey) -> bool {
        ItemWorldView::building(self, source)
            .proximity
            .iter()
            .any(|reference| *reference == ItemWorldView::building(self, destination).object_ref())
    }
    fn is_conduit(&self, key: RefKey) -> bool {
        matches!(self.state(key), Some(LogisticsState::Conduit(_)))
    }
    fn is_liquid_junction(&self, key: RefKey) -> bool {
        matches!(self.state(key), Some(LogisticsState::LiquidJunction))
    }
    fn accept_liquid(&self, destination: RefKey, source: RefKey, liquid: ContentId) -> bool {
        let building = ItemWorldView::building(self, destination);
        if let Some(result) = self.world.defense.accept_liquid(building, liquid) {
            return result;
        }
        if let Some(state) = self.production_state(destination) {
            if let Some(result) = self.world.production.accept_liquid_state(
                building,
                state,
                &self.world.liquids[liquid as usize],
            ) {
                return result;
            }
        }
        let payload_definition = self
            .world
            .payloads
            .definitions
            .get(&building.block.object_id())
            .map(|definition| definition.borrow());
        match payload_definition.as_deref() {
            Some(PayloadDefinition::Loader(config)) => {
                return config.accept_liquid(building, liquid, self.source_is_unloader(source));
            }
            Some(PayloadDefinition::Unloader(config)) => return config.accept_liquid(),
            _ => {}
        }
        if let (Some(config), Some(state)) = (
            self.bridge_definition(destination),
            self.bridge_state(destination),
        ) {
            return self.world.resolve_block(&building.block).has_liquids
                && state.accept_liquid(&config, self, destination, source, liquid);
        }
        match self.state(destination) {
            Some(LogisticsState::LiquidVoid) => {
                crate::world::blocks::sandbox::LiquidVoid::accept_liquid(building)
            }
            Some(LogisticsState::DirectionLiquidBridge(state)) => {
                let definition =
                    self.world.logistics.definitions[&building.block.object_id()].borrow();
                let LogisticsBlock::DirectionLiquidBridge(config) = &*definition else {
                    unreachable!()
                };
                let source_definition = self
                    .world
                    .logistics
                    .definitions
                    .get(&ItemWorldView::building(self, source).block.object_id())
                    .map(|definition| definition.borrow());
                config.accept_liquid_buildings(
                    state,
                    self.world,
                    building,
                    ItemWorldView::building(self, source),
                    match source_definition.as_deref() {
                        Some(LogisticsBlock::DuctBridge(config)) => Some(&config.bridge),
                        Some(LogisticsBlock::DirectionLiquidBridge(config)) => Some(&config.bridge),
                        _ => None,
                    },
                    liquid,
                )
            }
            Some(LogisticsState::Conduit(state)) => {
                if self
                    .world
                    .logistics
                    .definitions
                    .get(&building.block.object_id())
                    .is_some_and(|definition| {
                        matches!(&*definition.borrow(), LogisticsBlock::ArmoredConduit(_))
                    })
                {
                    super::armored_conduit::accept_liquid(state, self, destination, source, liquid)
                } else {
                    state.accept_liquid(self, destination, source, liquid)
                }
            }
            Some(LogisticsState::LiquidRouter) => {
                super::LiquidRouterBuild::accept_liquid(self, destination, liquid)
            }
            _ => building.accept_liquid(self.world.resolve_block(&building.block), liquid),
        }
    }
    fn liquid_destination(&self, destination: RefKey, source: RefKey, liquid: ContentId) -> RefKey {
        if self.is_liquid_junction(destination) {
            super::LiquidJunctionBuild::liquid_destination(self, destination, source, liquid)
        } else {
            destination
        }
    }
}

pub fn accept_liquid_ref(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    liquid: ContentId,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> bool {
    let conduit = {
        let view = TransferView::new(
            world,
            access,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        view.is_conduit(view.capture(destination))
    };
    if conduit {
        // Conduit.acceptLiquid wakes before testing either liquid or direction.
        resolve_building_mut(
            world,
            access,
            destination,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .no_sleep();
    }
    let view = TransferView::new(
        world,
        access,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    view.accept_liquid(view.capture(destination), view.capture(source), liquid)
}
pub fn liquid_destination_ref(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    liquid: ContentId,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> BuildingRef {
    let next = {
        let view = TransferView::new(
            world,
            access,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let receiver = view.capture(destination);
        if !view.is_liquid_junction(receiver) || !ItemWorldView::building(&view, receiver).enabled {
            return destination.clone();
        }
        let direction = (view.relative_direction(view.capture(source), receiver) + 4) % 4;
        view.nearby_key(receiver, direction)
            .map(|next| view.reference(next))
    };
    let Some(next) = next else {
        return destination.clone();
    };
    let accepted = accept_liquid_ref(
        world,
        access,
        &next,
        destination,
        liquid,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    if !accepted {
        let view = TransferView::new(
            world,
            access,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        if !view.is_liquid_junction(view.capture(&next)) {
            return destination.clone();
        }
    }
    liquid_destination_ref(
        world,
        access,
        &next,
        destination,
        liquid,
        detached_unit,
        detached_building,
    )
}
pub fn handle_liquid_ref(
    world: &mut World,
    _combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    destination: &BuildingRef,
    _source: &BuildingRef,
    liquid: ContentId,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (block, id, x, y) = (building.block.clone(), building.id, building.x, building.y);
    if world
        .logistics
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::LiquidVoid(_)))
    {
        crate::world::blocks::sandbox::LiquidVoid::handle_liquid(
            resolve_building_mut(world, access, destination, detached_unit, detached_building),
            liquid,
            amount,
        );
        return Ok(());
    }
    let turret_cool = world
        .defense
        .turrets
        .blocks
        .get(&block.object_id())
        .is_some_and(|config| {
            let config = config.borrow();
            config.coolant.is_some() && building.liquids.as_ref().unwrap().current_amount() <= 0.001
        });
    if world.production.handle_incineration_at(
        &mut world.rng,
        &block,
        id,
        x,
        y,
        true,
        &world.timers,
        frame,
    ) {
        return Ok(());
    }
    if turret_cool {
        frame.fire_trigger_with_detached(
            world,
            access,
            crate::game::event_type::Trigger::TurretCool,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
    }
    let building =
        resolve_building_mut(world, access, destination, detached_unit, detached_building);
    building.handle_liquid(liquid, amount);
    Ok(())
}
pub fn transfer_liquid_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    destination: &BuildingRef,
    liquid: ContentId,
    amount: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<f32> {
    let next = resolve_building(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let capacity = world.resolve_block(&next.block).liquid_capacity;
    let flow = Mathf::min(capacity - next.liquids.as_ref().unwrap().get(liquid), amount);
    if accept_liquid_ref(
        world,
        access,
        destination,
        source,
        liquid,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    ) {
        handle_liquid_ref(
            world,
            combat,
            access,
            frame,
            destination,
            source,
            liquid,
            flow,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        resolve_building_mut(
            world,
            access,
            source,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .liquids
        .as_mut()
        .unwrap()
        .remove(liquid, flow);
        Ok(flow)
    } else {
        Ok(0.0)
    }
}

pub fn dump_liquid_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    liquid: ContentId,
    scaling: f32,
    output_dir: i32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        access,
        source,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let dump = building.cdump as usize;
    if building.liquids.as_ref().unwrap().get(liquid) <= 0.0001 {
        return Ok(());
    }
    if !frame.services.net.client()
        && frame.state.is_campaign()
        && building.team == frame.state.rules.default_team
    {
        let mut unlocked = None;
        world.liquids[liquid as usize]
            .unlockable
            .unlock(&mut RuntimeUnlockContext {
                state: frame.state,
                network_client: false,
                settings: frame.services.settings,
                unlocked_event: |content| unlocked = Some(content),
            });
        if let Some(content) = unlocked {
            frame.fire_combat_event(
                world,
                access,
                combat,
                &mut UnlockEvent { content },
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
                None,
            )?;
        }
    }
    let mut i = 0;
    loop {
        let building = resolve_building(
            world,
            access,
            source,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        if i >= building.proximity.len() {
            break;
        }
        increment_dump(
            world,
            access,
            source,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        );
        let building = resolve_building(
            world,
            access,
            source,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let target = building.proximity[(i + dump) % building.proximity.len()].clone();
        let other = resolve_building(
            world,
            access,
            &target,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let direction = Tile::relative_float(building.x, building.y, other.x, other.y) as i32;
        i += 1;
        if output_dir != -1 && (output_dir + building.rotation) % 4 != direction {
            continue;
        }
        let target = liquid_destination_ref(
            world,
            access,
            &target,
            source,
            liquid,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        );
        let amount = {
            let view = TransferView::new(
                world,
                access,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let from = view.capture(source);
            let to = view.capture(&target);
            let a = ItemWorldView::building(&view, from);
            let b = ItemWorldView::building(&view, to);
            let block = world.resolve_block(&b.block);
            if block.has_liquids
                && view.bridge_state(from).is_none_or(|state| {
                    state.check_dump(&view.bridge_definition(from).unwrap(), &view, from, to)
                })
                && b.liquids.is_some()
            {
                let other_fraction =
                    b.liquids.as_ref().unwrap().get(liquid) / block.liquid_capacity;
                let capacity = world.resolve_block(&a.block).liquid_capacity;
                let fraction = a.liquids.as_ref().unwrap().get(liquid) / capacity;
                (other_fraction < fraction)
                    .then_some((fraction - other_fraction) * capacity / scaling)
            } else {
                None
            }
        };
        if let Some(amount) = amount {
            transfer_liquid_ref(
                world,
                combat,
                access,
                frame,
                source,
                &target,
                liquid,
                amount,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
    }
    Ok(())
}

pub fn move_liquid_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    destination: &BuildingRef,
    liquid: ContentId,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<f32> {
    let destination = liquid_destination_ref(
        world,
        access,
        destination,
        source,
        liquid,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    let (other_fraction, fraction, flow) = {
        let a = resolve_building(
            world,
            access,
            source,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let b = resolve_building(
            world,
            access,
            &destination,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let ab = world.resolve_block(&a.block);
        let bb = world.resolve_block(&b.block);
        let amount = a.liquids.as_ref().unwrap().get(liquid);
        if !(b.team == a.team && bb.has_liquids && amount > 0.0) {
            return Ok(0.0);
        }
        let other_amount = b.liquids.as_ref().unwrap().get(liquid);
        let other_fraction = other_amount / bb.liquid_capacity;
        let fraction = amount / ab.liquid_capacity * ab.liquid_pressure;
        let flow = Mathf::min(
            Mathf::clamp(fraction - other_fraction) * ab.liquid_capacity,
            amount,
        );
        let flow = Mathf::min(flow, bb.liquid_capacity - other_amount);
        (other_fraction, fraction, flow)
    };
    if flow > 0.0
        && other_fraction <= fraction
        && accept_liquid_ref(
            world,
            access,
            &destination,
            source,
            liquid,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
    {
        handle_liquid_ref(
            world,
            combat,
            access,
            frame,
            &destination,
            source,
            liquid,
            flow,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        resolve_building_mut(
            world,
            access,
            source,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .liquids
        .as_mut()
        .unwrap()
        .remove(liquid, flow);
        return Ok(flow);
    }
    let a = resolve_building(
        world,
        access,
        source,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let b = resolve_building(
        world,
        access,
        &destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let bb = world.resolve_block(&b.block);
    if !bb.consumes_liquid(liquid)
        && b.liquids.as_ref().unwrap().current_amount() / bb.liquid_capacity > 0.1
        && fraction > 0.1
    {
        let (x, y) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let other = &world.liquids[b.liquids.as_ref().unwrap().current() as usize];
        let current = &world.liquids[liquid as usize];
        let burns = other.block_reactive
            && current.block_reactive
            && ((other.flammability > 0.3 && current.temperature > 0.7)
                || (current.flammability > 0.3 && other.temperature > 0.7));
        let steams = other.block_reactive
            && current.block_reactive
            && ((current.temperature > 0.7 && other.temperature < 0.55)
                || (other.temperature > 0.7 && current.temperature < 0.55));
        let effect = if burns {
            damage_building_direct_ref(
                world,
                combat,
                access,
                frame,
                source,
                delta,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
            damage_building_direct_ref(
                world,
                combat,
                access,
                frame,
                &destination,
                delta,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
            Mathf::chance_delta(&mut world.rng, 0.1, delta).then_some("fire")
        } else if steams {
            let inventory = resolve_building_mut(
                world,
                access,
                source,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )
            .liquids
            .as_mut()
            .unwrap();
            inventory.remove(liquid, Mathf::min(inventory.get(liquid), 0.7 * delta));
            Mathf::chance_delta(&mut world.rng, 0.2f32 as f64, delta).then_some("steam")
        } else {
            None
        };
        if let Some(name) = effect {
            frame.emit_plain_effect(&world.timers, name, x, y, 0.0, Color::WHITE);
        }
    }
    Ok(0.0)
}

/// Tile.nearby is a geometric query; only the returned build is captured as a receiver.
pub fn move_liquid_forward_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    leaks: bool,
    liquid: ContentId,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<f32> {
    let building = resolve_building(
        world,
        access,
        source,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (dx, dy) = match building.rotation {
        0 => (1, 0),
        1 => (0, 1),
        2 => (-1, 0),
        3 => (0, -1),
        _ => return Ok(0.0),
    };
    let Some(next) = world.tile(building.tile_x() + dx, building.tile_y() + dy) else {
        return Ok(0.0);
    };
    if let Some(destination) = next.build.clone() {
        return move_liquid_ref(
            world,
            combat,
            access,
            frame,
            source,
            &destination,
            liquid,
            delta,
            detached_unit,
            detached_building,
        );
    }
    if leaks
        && !world.resolve_block(&next.block).solid
        && !world.resolve_block(&next.block).has_liquids
    {
        let target = next.pos();
        let source_tile = building.tile;
        let amount = building.liquids.as_ref().unwrap().get(liquid) / 1.5;
        let context = crate::entities::PuddleContext::from_state(
            frame.state,
            delta,
            frame.services.net.client(),
            frame.services.headless,
        );
        crate::entities::Puddles::deposit_with_detached(
            world,
            combat,
            access,
            frame,
            target,
            source_tile,
            liquid,
            amount,
            true,
            true,
            context,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        resolve_building_mut(world, access, source, detached_unit, detached_building)
            .liquids
            .as_mut()
            .unwrap()
            .remove(liquid, amount);
    }
    Ok(0.0)
}
