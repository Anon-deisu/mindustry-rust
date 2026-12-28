// Source: core/src/mindustry/world/blocks/liquid/ArmoredConduit.java

use super::ConduitBuild;
use crate::{ContentId, world::blocks::distribution::runtime::LogisticsBlock};

pub fn defaults() -> super::Conduit {
    super::Conduit {
        pad_corners: true,
        leaks: false,
        ..super::Conduit::default()
    }
}

pub fn accept_liquid<K: Copy + Eq>(
    state: &ConduitBuild,
    world: &impl super::LiquidWorldView<K>,
    position: K,
    source: K,
    liquid: ContentId,
) -> bool {
    let from = world.building(source);
    let to = world.building(position);
    state.accept_liquid(world, position, source, liquid)
        && (to.tile_ref_opt().is_none()
            // Java tests source.block's concrete class, not the patchable Block.subclass.
            || matches!(
                world.logistics().definition(&from.block).as_deref(),
                Some(
                    LogisticsBlock::Conduit(_)
                        | LogisticsBlock::ArmoredConduit(_)
                        | LogisticsBlock::DirectionLiquidBridge(_)
                        | LogisticsBlock::LiquidJunction
                )
            )
            || world.relative_direction(source, position) == to.rotation
            || !world.proximity_contains(source, position))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::World,
        entities::{UnitCombatAccess, UnitWorld},
        world::{
            Block, BlockClass, BlockStore, Building,
            blocks::liquid::{LiquidWorldView, transfer_refs::accept_liquid_ref},
        },
    };

    #[test]
    fn side_input_uses_the_block_definition_not_its_subclass_field() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let pipe = blocks.declare(Block::new(1, "pipe"), BlockClass::ArmoredConduit);
        let bridge = blocks.declare(Block::new(2, "bridge"), BlockClass::DirectionLiquidBridge);
        let mut router = Block::new(3, "router");
        router.subclass = Some("DirectionLiquidBridge".into());
        let router = blocks.declare(router, BlockClass::LiquidRouter);
        let mut world = World::new(blocks, 0, 1);
        world.resize(1, 3);
        world.register_logistics_block(&pipe, LogisticsBlock::ArmoredConduit(defaults()));
        world.register_logistics_block(
            &bridge,
            LogisticsBlock::DirectionLiquidBridge(Default::default()),
        );
        world.register_logistics_block(&router, LogisticsBlock::LiquidRouter(Default::default()));
        // The pipe faces east; both sources touch its sides.
        for (y, reference) in [(0, bridge), (1, pipe), (2, router)] {
            let block = world.blocks.resolve(&reference);
            let mut build = Building::new(block, 1, (0, 1), 0);
            build.set_id(y + 1);
            let tile = world.tiles.getn_mut(0, y);
            tile.block = reference;
            tile.build = Some(build.object_ref());
            build.set_tile(tile, block, 0);
            world.buildings.insert(build.id, build);
            world.initialize_new_logistics_state_for(y + 1);
        }
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let mut access = UnitCombatAccess { world: &mut units };
        let receiver = world.build(0, 1).unwrap().object_ref();
        for (y, expected) in [(0, true), (2, false)] {
            let source = world.build_mut(0, y).unwrap();
            source.proximity.push(receiver.clone());
            let source = source.object_ref();
            assert_eq!(LiquidWorldView::accept_liquid(&world, 1, y, 0), expected);
            assert_eq!(
                accept_liquid_ref(&mut world, &mut access, &receiver, &source, 0, None, None),
                expected
            );
        }
    }
}
