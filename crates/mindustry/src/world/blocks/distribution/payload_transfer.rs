// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
use crate::world::ItemContext;
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
use super::{
    conveyor::{CAPACITY, ITEM_SPACE},
    runtime::{LogisticsBlock, LogisticsState},
};
use crate::{core::World, type_::ItemRef, world::Building};

impl LogisticsState {
    /// PayloadLoader calls acceptItem(build, item), not acceptItem(loader, item).
    /// The carried Building remains outside the world's tile/building indices.
    pub fn payload_accept_item(
        &self,
        world: &World,
        build: &Building,
        item: &ItemRef,
        _item_context: ItemContext<'_>,
    ) -> Result<bool, &'static str> {
        let block = world.resolve_block(&build.block);
        Ok(match self {
            Self::ItemSource(_) => false,
            Self::ItemVoid(state) => state.accept_item(build),
            Self::StackConveyor(state) => {
                state.accepts_stack_item(build, item)
                    && build.items.as_ref().unwrap().total() < block.item_capacity
            }
            Self::LandingPad(state) => state.accept_item(),
            Self::Accelerator(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::Accelerator(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item(config, world.resolve_block(&config.launch_block), build, item, &world.items)
            }
            Self::MassDriver(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::MassDriver(config) = &*definition_body else {
                    unreachable!()
                };
                build.items.as_ref().unwrap().total() < block.item_capacity
                    && state.link_valid_building(config, world, build)
            }
            Self::LaunchPad(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::LaunchPad(config) = &*definition_body else {
                    unreachable!("LaunchPadBuild owns LaunchPad");
                };
                state.accept_item(config, block, build, item, &world.items)
            }
            Self::Storage { linked_core: None } => {
                build.items.as_ref().unwrap().get(item) < block.item_capacity
            }
            Self::Storage {
                linked_core: Some(_),
            } => {
                return Err("linked StorageBuild cannot be carried as a payload");
            }
            Self::Conveyor(state) => {
                // Edges.getFacingEdge(source.tile, tile) returns the same
                // emptyTile for source == this; relativeTo is therefore -1.
                let direction = (-1 - build.rotation).abs();
                state.len < CAPACITY
                    && ((direction == 0 && state.min_item >= ITEM_SPACE)
                        || (direction % 2 == 1 && state.min_item > 0.7))
            }
            Self::Router(state) => {
                state.last_item.is_none() && build.items.as_ref().unwrap().total() == 0
            }
            Self::Duct(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::Duct(config) = &*definition_body else {
                    unreachable!("DuctBuild belongs to Duct");
                };
                state.current.is_none()
                    && build.items.as_ref().unwrap().total() == 0
                    && !config.armored
                    && (-1 - build.rotation).abs() != 2
            }
            // Every one of these overrides rejects source.relativeTo(tile) == -1
            // or requires that direction to equal the building's rotation.
            Self::Junction(_)
            | Self::DuctJunction(_)
            | Self::DuctRouter(_)
            | Self::StackRouter(_)
            | Self::OverflowDuct(_)
            | Self::OverflowGate
            | Self::Sorter(_) => false,
            Self::Core(state) => state.accept_item(build.items.as_ref().unwrap().get(item), _item_context.rules.core_incinerates),
            // Carried bridges have no valid link; pickup clears ItemBridge.link.
            Self::DirectionBridge(_) | Self::DuctBridge(_) | Self::ItemBridge(_) | Self::BufferedItemBridge(_) | Self::LiquidBridge(_) => false,
            // These classes do not override Building.acceptItem.
            Self::DirectionLiquidBridge(_)
            | Self::Conduit(_)
            | Self::LiquidSource(_)
            | Self::LiquidVoid
            | Self::LiquidRouter
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::PowerGenerator(_)
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::HeaterGenerator(_)
            | Self::NuclearReactor(_)
            | Self::ImpactReactor(_)
            | Self::VariableReactor(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.accept_item(block, item),
        })
    }

    pub fn payload_handle_item(
        &mut self,
        world: &mut World,
        build: &mut Building,
        item: &ItemRef,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), &'static str> {
        match self {
            Self::ItemVoid(state) => state.handle_item(item),
            Self::StackConveyor(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
                state.handle_item(build, item, |build| {
                    super::state_refs::stack_effect(&world.timers, frame, &definition, build, true);
                });
            }
            Self::Conveyor(state) => {
                if state.len >= CAPACITY {
                    return Ok(());
                }
                let angle = -1 - build.rotation;
                let x = if angle == -1 || angle == 3 {
                    1.0
                } else if angle == 1 || angle == -3 {
                    -1.0
                } else {
                    0.0
                };
                build.no_sleep();
                build.handle_item(item);
                let index = if angle.abs() == 0 { 0 } else { state.mid };
                state.add(index);
                state.xs[index] = x;
                state.ys[index] = if angle.abs() == 0 { 0.0 } else { 0.5 };
                state.ids[index] = Some(item.clone());
            }
            Self::Router(state) => {
                build.handle_item(item);
                state.last_item = Some(item.clone());
                state.time = 0.0;
                state.last_input = Some(build.tile);
            }
            Self::Duct(state) => {
                state.current = Some(item.clone());
                state.progress = -1.0;
                state.received_direction = -1;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::DuctRouter(state) => {
                state.current = Some(item.clone());
                state.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::StackRouter(state) => {
                state.router.current = Some(item.clone());
                state.router.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::OverflowDuct(state) => {
                state.current = Some(item.clone());
                state.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            // Both source overrides explicitly do nothing for source == this.
            Self::DuctJunction(_) | Self::OverflowGate => {}
            Self::Junction(_) | Self::Sorter(_) => {
                return Err("source=self is rejected by Junction/Sorter.acceptItem");
            }
            Self::Core(state) => handle_core_item(world, build, state, item, frame),
            Self::Storage {
                linked_core: Some(_),
            } => {
                return Err("linked StorageBuild cannot be carried as a payload");
            }
            // All these subclasses inherit Building.handleItem, including
            // detached StorageBuild's linkedCore == null branch.
            Self::Storage { linked_core: None }
            | Self::ItemSource(_)
            | Self::LaunchPad(_)
            | Self::LandingPad(_)
            | Self::Accelerator(_)
            | Self::MassDriver(_)
            | Self::DirectionBridge(_)
            | Self::DuctBridge(_)
            | Self::DirectionLiquidBridge(_)
            | Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_)
            | Self::Conduit(_)
            | Self::LiquidSource(_)
            | Self::LiquidVoid
            | Self::LiquidRouter
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::PowerGenerator(_)
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::HeaterGenerator(_)
            | Self::NuclearReactor(_)
            | Self::ImpactReactor(_)
            | Self::VariableReactor(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.handle_item(item),
        }
        Ok(())
    }

    pub fn payload_accept_liquid(
        &self,
        world: &World,
        build: &mut Building,
        liquid: &crate::ctype::ContentRef,
    ) -> Result<bool, &'static str> {
        Ok(match self {
            Self::LiquidVoid => build.enabled,
            Self::Conduit(_) => {
                // Conduit explicitly permits source == this; ArmoredConduit
                // additionally permits source.block instanceof Conduit.
                build.no_sleep();
                let liquids = build.liquids.as_ref().unwrap();
                liquids.current() == liquid || liquids.current_amount() < 0.2
            }
            Self::LiquidRouter => {
                let liquids = build.liquids.as_ref().unwrap();
                liquids.current() == liquid || liquids.current_amount() < 0.2
            }
            // PayloadLoader calls with source == this, whose carried tile has no bridge link.
            Self::ItemBridge(_) | Self::BufferedItemBridge(_) | Self::LiquidBridge(_) | Self::DirectionBridge(_) | Self::DirectionLiquidBridge(_) => false,
            // No acceptLiquid override exists on these subclasses.
            Self::ItemSource(_)
            | Self::ItemVoid(_)
            | Self::LiquidSource(_)
            | Self::DuctBridge(_)
            | Self::StackConveyor(_)
            | Self::LaunchPad(_)
            | Self::LandingPad(_)
            | Self::Accelerator(_)
            | Self::MassDriver(_)
            | Self::Conveyor(_)
            | Self::Router(_)
            | Self::Junction(_)
            | Self::Sorter(_)
            | Self::OverflowGate
            | Self::Duct(_)
            | Self::DuctJunction(_)
            | Self::DuctRouter(_)
            | Self::StackRouter(_)
            | Self::OverflowDuct(_)
            | Self::Storage { .. }
            | Self::Core(_)
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::PowerGenerator(_)
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::HeaterGenerator(_)
            | Self::NuclearReactor(_)
            | Self::ImpactReactor(_)
            | Self::VariableReactor(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.accept_liquid(world.resolve_block(&build.block), liquid),
        })
    }

    pub fn payload_handle_liquid(&mut self, build: &mut Building, liquid: &crate::ctype::ContentRef, amount: f32) {
        if matches!(self,Self::LiquidVoid) {crate::world::blocks::sandbox::LiquidVoid::handle_liquid(build,liquid,amount);}else{build.handle_liquid(liquid, amount);}
    }
    pub fn payload_remove_stack(
        &mut self,
        world: &mut World,
        build: &mut Building,
        item: &ItemRef,
        amount: i32,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<i32, &'static str> {
        Ok(match self {
            Self::StackConveyor(state) => {
                let definition = world.logistics.definitions[&build.block.object_id()].clone();
                state.remove_stack(build, item, amount, |build| {
                    super::state_refs::stack_effect(&world.timers, frame, &definition, build, false);
                })
            }
            Self::Conveyor(state) => state.remove_stack_from_building(build, item, amount),
            Self::Router(state) => state.remove_stack_from_building(build, item, amount),
            Self::Duct(state) => state.remove_stack_from_building(build, item, amount),
            Self::DuctRouter(state) => state.remove_stack_from_building(build, item, amount),
            Self::StackRouter(state) => {
                state.router.remove_stack_from_building(build, item, amount)
            }
            Self::DuctJunction(state) => state.remove_stack_from_building(build, item, amount),
            Self::OverflowDuct(state) => state.remove_stack_from_building(build, item, amount),
            Self::Core(_) => {
                let removed = build.remove_stack(item, amount);
                core_campaign_item(world, frame, build.team, item, -removed);
                removed
            }
            Self::Storage {
                linked_core: Some(_),
            } => {
                let removed = build.remove_stack(item, amount);
                core_campaign_item(world, frame, build.team, item, -removed);
                removed
            }
            // No removeStack override exists on these subclasses.
            Self::Storage { linked_core: None }
            | Self::ItemSource(_)
            | Self::ItemVoid(_)
            | Self::LaunchPad(_)
            | Self::LandingPad(_)
            | Self::Accelerator(_)
            | Self::MassDriver(_)
            | Self::DirectionBridge(_)
            | Self::DuctBridge(_)
            | Self::DirectionLiquidBridge(_)
            | Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_)
            | Self::Junction(_)
            | Self::OverflowGate
            | Self::Sorter(_)
            | Self::Conduit(_)
            | Self::LiquidSource(_)
            | Self::LiquidVoid
            | Self::LiquidRouter
            | Self::LiquidBlock
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::LongPowerNode(_)
            | Self::PowerVoid
            | Self::BeamNode(_)
            | Self::PowerDiode
            | Self::Battery
            | Self::PowerGenerator(_)
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::HeaterGenerator(_)
            | Self::NuclearReactor(_)
            | Self::ImpactReactor(_)
            | Self::VariableReactor(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.remove_stack(item, amount),
        })
    }
}

fn core_campaign_item(
    world: &World,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    team: crate::TeamId,
    item: &ItemRef,
    amount: i32,
) {
    if team == frame.state.rules.borrow().default_team && frame.state.is_campaign() {
        let sector = frame.state.rules.borrow().sector.unwrap();
        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
            .borrow()
            .info
            .borrow_mut()
            .handle_core_item(item.id(), amount, world.item_count);
    }
}

fn core_incinerate_effect(
    world: &mut World,
    build: &Building,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
) {
    if !crate::arc::math::Mathf::chance(&mut world.rng, 0.3) {
        return;
    }
    let tile = world.resolve_tile(build.tile_ref());
    if build.was_visible {
        frame.emit_plain_effect(
            &world.timers,
            "coreBurn",
            tile.worldx(),
            tile.worldy(),
            0.0,
            crate::arc::graphics::Color::WHITE,
        );
    }
}
fn handle_core_item(
    world: &mut World,
    build: &mut Building,
    state: &mut crate::world::blocks::storage::CoreBuild,
    item: &ItemRef,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
) {
    let rules = frame.state.rules.borrow();
    let team = build.team;
    let default_team = rules.default_team;
    let core_incinerates = rules.core_incinerates;
    let sector = rules.sector;
    drop(rules);

    let definition = world.logistics.definitions[&build.block.object_id()].clone();
    let definition_body = definition.borrow();
    let LogisticsBlock::Core(config) = &*definition_body else {
        unreachable!("CoreBuild owns CoreBlock");
    };
    let incinerate = config.incinerate_non_buildable && !world.items.resolve(item).buildable;
    drop(definition_body);

    if team == default_team {
        let count = frame.state.stats.core_item_count.entry(item.clone()).or_default();
        *count = count.wrapping_add(1);
    }

    let full = build.items.as_ref().unwrap().get(item) >= state.storage_capacity;
    let no_effect = state.no_effect;
    if frame.services.net.server() || !frame.services.net.active() {
        if team == default_team && frame.state.is_campaign() && !incinerate {
            let sector = sector.unwrap();
            frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                .borrow()
                .info
                .borrow_mut()
                .handle_core_item(item.id(), 1, world.item_count);
        }
        if full || incinerate {
            if !no_effect {
                core_incinerate_effect(world, build, frame);
            }
            state.no_effect = false;
        } else {
            build.handle_item(item);
        }
    } else if ((core_incinerates && full) || incinerate) && !no_effect {
        core_incinerate_effect(world, build, frame);
        state.no_effect = false;
    }
}
