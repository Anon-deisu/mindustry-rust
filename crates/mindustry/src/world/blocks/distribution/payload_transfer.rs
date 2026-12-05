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
use crate::{ContentId, core::World, world::Building};

impl LogisticsState {
    /// PayloadLoader calls acceptItem(build, item), not acceptItem(loader, item).
    /// The carried Building remains outside the world's tile/building indices.
    pub fn payload_accept_item(
        &self,
        world: &World,
        build: &Building,
        item: ContentId,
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
                state.accept_item(config, world.resolve_block(&config.launch_block), build, item)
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
                state.accept_item(config, block, build, item)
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
            Self::Core(_) => return Err("CoreBuild payload item transfer is not ported"),
            Self::DuctBridge(_)
            | Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_) => {
                return Err("bridge payload item link acceptance is not ported");
            }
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
        item: ContentId,
        _item_context: ItemContext<'_>,
    ) -> Result<(), &'static str> {
        match self {
            Self::ItemVoid(state) => state.handle_item(item),
            Self::StackConveyor(state) => {
                if state.handle_item(build, item) {
                    let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::StackConveyor(config) = &*definition_body else {
                        unreachable!("StackConveyor owns StackConveyorBuild");
                    };
                    world.logistics.power_events.push(
                        crate::world::blocks::power::PowerEvent::Effect {
                            position: build.tile,
                            name: config.load_effect.clone(),
                            x: build.x,
                            y: build.y,
                        },
                    );
                }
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
                state.ids[index] = item;
            }
            Self::Router(state) => {
                build.handle_item(item);
                state.last_item = Some(item);
                state.time = 0.0;
                state.last_input = Some(build.tile);
            }
            Self::Duct(state) => {
                state.current = Some(item);
                state.progress = -1.0;
                state.received_direction = -1;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::DuctRouter(state) => {
                state.current = Some(item);
                state.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::StackRouter(state) => {
                state.router.current = Some(item);
                state.router.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            Self::OverflowDuct(state) => {
                state.current = Some(item);
                state.progress = -1.0;
                build.handle_item(item);
                build.no_sleep();
            }
            // Both source overrides explicitly do nothing for source == this.
            Self::DuctJunction(_) | Self::OverflowGate => {}
            Self::Junction(_) | Self::Sorter(_) => {
                return Err("source=self is rejected by Junction/Sorter.acceptItem");
            }
            Self::Core(_) => return Err("CoreBuild payload item transfer is not ported"),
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
        liquid: ContentId,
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
            Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_)
            | Self::DirectionLiquidBridge(_) => {
                return Err("bridge payload liquid link acceptance is not ported");
            }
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

    pub fn payload_handle_liquid(&mut self, build: &mut Building, liquid: ContentId, amount: f32) {
        if matches!(self,Self::LiquidVoid) {crate::world::blocks::sandbox::LiquidVoid::handle_liquid(build,liquid,amount);}else{build.handle_liquid(liquid, amount);}
    }
    pub fn payload_remove_stack(
        &mut self,
        world: &mut World,
        build: &mut Building,
        item: ContentId,
        amount: i32,
    ) -> Result<i32, &'static str> {
        Ok(match self {
            Self::StackConveyor(state) => {
                let (removed, poof) = state.remove_stack(build, item, amount);
                if poof {
                    let definition = world.logistics.definitions[&build.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::StackConveyor(config) = &*definition_body else {
                        unreachable!("StackConveyor owns StackConveyorBuild");
                    };
                    world.logistics.power_events.push(
                        crate::world::blocks::power::PowerEvent::Effect {
                            position: build.tile,
                            name: config.unload_effect.clone(),
                            x: build.x,
                            y: build.y,
                        },
                    );
                }
                removed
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
            Self::Core(_)
            | Self::Storage {
                linked_core: Some(_),
            } => return Err("core-linked removeStack campaign accounting is not ported"),
            // No removeStack override exists on these subclasses.
            Self::Storage { linked_core: None }
            | Self::ItemSource(_)
            | Self::ItemVoid(_)
            | Self::LaunchPad(_)
            | Self::LandingPad(_)
            | Self::Accelerator(_)
            | Self::MassDriver(_)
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
