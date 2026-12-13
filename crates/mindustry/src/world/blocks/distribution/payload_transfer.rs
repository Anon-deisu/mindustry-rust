// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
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
    ) -> Result<bool, &'static str> {
        let block = world.block(build.block);
        Ok(match self {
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
                let LogisticsBlock::Duct(config) = &world.logistics.definitions[&build.block]
                else {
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
            | Self::LiquidRouter
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::PowerDiode
            | Self::Battery
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.accept_item(block, item),
        })
    }

    pub fn payload_handle_item(
        &mut self,
        build: &mut Building,
        item: ContentId,
    ) -> Result<(), &'static str> {
        match self {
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
            | Self::DuctBridge(_)
            | Self::DirectionLiquidBridge(_)
            | Self::ItemBridge(_)
            | Self::BufferedItemBridge(_)
            | Self::LiquidBridge(_)
            | Self::Conduit(_)
            | Self::LiquidRouter
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::PowerDiode
            | Self::Battery
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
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
            Self::DuctBridge(_)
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
            | Self::LiquidJunction
            | Self::PowerNode
            | Self::PowerDiode
            | Self::Battery
            | Self::SolarGenerator(_)
            | Self::ThermalGenerator(_)
            | Self::ConsumeGenerator(_)
            | Self::Unloader(_)
            | Self::DirectionalUnloader(_) => build.accept_liquid(world.block(build.block), liquid),
        })
    }

    /// None of the current logistics subclasses overrides handleLiquid.
    pub fn payload_handle_liquid(&mut self, build: &mut Building, liquid: ContentId, amount: f32) {
        build.handle_liquid(liquid, amount);
    }
}
