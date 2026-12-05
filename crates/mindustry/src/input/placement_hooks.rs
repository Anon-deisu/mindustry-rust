// Sources: Conveyor.java, Duct.java, Conduit.java, ItemBridge.java and Placement.java.
use crate::{
    ContentId,
    arc::math::geom::Point2,
    core::World,
    entities::units::BuildPlanRef,
    io::type_io::Object,
    world::{
        blocks::{
            autotiler::direction,
            distribution::{DirectionBridge, ItemBridge, runtime::LogisticsBlock},
        },
        build::BuildContext,
    },
};
use std::rc::Rc;

enum BridgeDefinition<'a> {
    Item(&'a ItemBridge),
    Direction(&'a DirectionBridge),
}

#[derive(Clone, Copy)]
enum Avoid {
    Conveyor,
    DuctOrConveyor,
    DuctStackOrConveyor,
    Conduit,
}

/// Borrows the selected canonical bridge definition; the plans retain their
/// original reference identities when a bridge changes their block/config.
pub struct BridgeSpec<'a> {
    pub block: ContentId,
    pub has_junction: bool,
    definition: BridgeDefinition<'a>,
    avoid: Avoid,
}

impl BridgeSpec<'_> {
    pub fn avoids(&self, world: &World, block: ContentId) -> bool {
        let definition = world.logistics.definitions.get(&block);
        match self.avoid {
            Avoid::Conveyor => is_conveyor(definition),
            Avoid::DuctOrConveyor => is_duct(definition) || is_conveyor(definition),
            Avoid::DuctStackOrConveyor => {
                is_duct(definition)
                    || is_conveyor(definition)
                    || matches!(definition, Some(LogisticsBlock::StackConveyor(_)))
            }
            Avoid::Conduit => is_conduit(definition),
        }
    }

    pub fn positions_valid(&self, x: i32, y: i32, other_x: i32, other_y: i32) -> bool {
        match self.definition {
            BridgeDefinition::Item(bridge) => {
                ItemBridge::positions_valid(x, y, other_x, other_y, bridge.range)
            }
            BridgeDefinition::Direction(bridge) => bridge.positions_valid(x, y, other_x, other_y),
        }
    }

    pub fn apply_to_plans(&self, cur: &BuildPlanRef, other: &BuildPlanRef) {
        let mut cur = cur.borrow_mut();
        let mut other = other.borrow_mut();
        cur.block = Some(self.block);
        other.block = Some(self.block);
        if matches!(self.definition, BridgeDefinition::Item(_)) {
            other.config = Some(Rc::new(Object::Point2(Point2::new(
                cur.x - other.x,
                cur.y - other.y,
            ))));
        }
    }
}

fn is_conveyor(definition: Option<&LogisticsBlock>) -> bool {
    matches!(
        definition,
        Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_))
    )
}

fn is_duct(definition: Option<&LogisticsBlock>) -> bool {
    matches!(definition, Some(LogisticsBlock::Duct(_)))
}

fn is_conduit(definition: Option<&LogisticsBlock>) -> bool {
    matches!(
        definition,
        Some(LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_))
    )
}

fn item_bridge(world: &World, block: ContentId) -> Option<&ItemBridge> {
    match world.logistics.definitions.get(&block) {
        Some(LogisticsBlock::ItemBridge(bridge)) => Some(bridge),
        Some(LogisticsBlock::BufferedItemBridge(bridge)) => Some(&bridge.bridge),
        Some(LogisticsBlock::LiquidBridge(bridge)) => Some(&bridge.bridge),
        _ => None,
    }
}

fn direction_bridge(world: &World, block: ContentId) -> Option<&DirectionBridge> {
    match world.logistics.definitions.get(&block) {
        Some(LogisticsBlock::DuctBridge(bridge)) => Some(&bridge.bridge),
        Some(LogisticsBlock::DirectionLiquidBridge(bridge)) => Some(&bridge.bridge),
        _ => None,
    }
}

fn duct_junction_available(context: &BuildContext<'_>, block: ContentId) -> bool {
    let block = context.world.block(block);
    block.content.unlocked_now_rules(
        context.state.is_campaign(),
        context.units.network_client,
        &context.state.rules.researched,
    ) && !block.is_hidden(
        &context.state.rules,
        Some(context.visibility),
        context.advanced_launch_pad_unlocked,
    )
}

/// Block.getReplacement dispatch, including each transport subclass's exact
/// junction eligibility. The caller applies the common unlockedNow gate.
pub fn get_replacement(
    context: &BuildContext<'_>,
    plan: &BuildPlanRef,
    plans: &[BuildPlanRef],
) -> ContentId {
    let req = plan.borrow();
    let block = req.block.unwrap();
    let world = context.world;
    let definition = world.logistics.definitions.get(&block);
    let (junction, same_transport): (Option<ContentId>, fn(Option<&LogisticsBlock>) -> bool) =
        match definition {
            Some(LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) => {
                (config.junction_replacement, is_conveyor)
            }
            Some(LogisticsBlock::Duct(config)) => {
                let junction = config.junction_replacement;
                if junction.is_none_or(|id| !duct_junction_available(context, id)) {
                    return block;
                }
                (junction, is_duct)
            }
            Some(LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config)) => {
                (config.junction_replacement, is_conduit)
            }
            _ => return block,
        };
    let Some(junction) = junction else {
        return block;
    };

    // The pinned Java predicate checks req.block, not the neighboring o.block.
    // At this dispatch req is the respective transport subclass; adjacent plans
    // therefore only need to occupy the two original forward/back coordinates.
    let continued = |rotation| {
        let [dx, dy] = direction(rotation);
        plans.iter().any(|other| {
            let other = other.borrow();
            other.x == req.x + dx && other.y == req.y + dy
        })
    };
    if continued(req.rotation)
        && continued(req.rotation - 2)
        && req
            .tile(world)
            .is_some_and(|tile| same_transport(world.logistics.definitions.get(&tile.block)))
        && (req.build(world).unwrap().rotation - req.rotation).rem_euclid(2) == 1
    {
        junction
    } else {
        block
    }
}

/// Transport handlePlacementLine dispatch. The common bridge placement
/// algorithm owns orthogonality, side-place and bridge unlock checks.
pub fn bridge_spec<'a>(context: &BuildContext<'a>, block: ContentId) -> Option<BridgeSpec<'a>> {
    let world = context.world;
    match world.logistics.definitions.get(&block)? {
        LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
            let block = config.bridge_replacement?;
            let (definition, avoid) = match world.logistics.definitions.get(&block) {
                Some(LogisticsBlock::DuctBridge(bridge)) => (
                    BridgeDefinition::Direction(&bridge.bridge),
                    Avoid::DuctOrConveyor,
                ),
                _ => (
                    BridgeDefinition::Item(item_bridge(world, block)?),
                    Avoid::Conveyor,
                ),
            };
            Some(BridgeSpec {
                block,
                has_junction: config.junction_replacement.is_some(),
                definition,
                avoid,
            })
        }
        LogisticsBlock::Duct(config) => {
            let block = config.bridge_replacement?;
            let definition = match world.logistics.definitions.get(&block) {
                Some(LogisticsBlock::DuctBridge(bridge)) => {
                    BridgeDefinition::Direction(&bridge.bridge)
                }
                _ => BridgeDefinition::Item(item_bridge(world, block)?),
            };
            Some(BridgeSpec {
                block,
                has_junction: config
                    .junction_replacement
                    .is_some_and(|id| duct_junction_available(context, id)),
                definition,
                avoid: Avoid::DuctStackOrConveyor,
            })
        }
        LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
            let item = config.bridge_replacement?;
            let (block, definition) = match config
                .rot_bridge_replacement
                .and_then(|block| direction_bridge(world, block).map(|bridge| (block, bridge)))
            {
                Some((block, bridge)) => (block, BridgeDefinition::Direction(bridge)),
                None => (
                    item,
                    BridgeDefinition::Item(
                        item_bridge(world, item)
                            .expect("Conduit.bridgeReplacement is an ItemBridge after init"),
                    ),
                ),
            };
            Some(BridgeSpec {
                block,
                has_junction: true,
                definition,
                avoid: Avoid::Conduit,
            })
        }
        _ => None,
    }
}

/// Direct ItemBridge lines link each plan to its following reachable plan.
/// This is the selected bridge's hook, not the transport auto-bridge DP.
pub fn handle_direct_placement_line(world: &World, block: ContentId, plans: &[BuildPlanRef]) {
    let Some(bridge) = item_bridge(world, block) else {
        return;
    };
    for pair in plans.windows(2) {
        let mut cur = pair[0].borrow_mut();
        let next = pair[1].borrow();
        if ItemBridge::positions_valid(cur.x, cur.y, next.x, next.y, bridge.range) {
            cur.config = Some(Rc::new(Object::Point2(Point2::new(
                next.x - cur.x,
                next.y - cur.y,
            ))));
        }
    }
}
