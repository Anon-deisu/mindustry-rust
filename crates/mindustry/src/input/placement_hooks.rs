// Sources: Conveyor.java, Duct.java, Conduit.java, ItemBridge.java and Placement.java.
use crate::{
    arc::math::geom::Point2,
    core::World,
    ctype::ContentRef,
    entities::units::BuildPlanRef,
    io::type_io::Object,
    world::{
        Definition,
        blocks::{
            autotiler::direction,
            distribution::{ItemBridge, runtime::LogisticsBlock},
        },
        build::BuildContext,
    },
};
use std::rc::Rc;

#[derive(Clone, Copy)]
enum BridgeKind {
    Item,
    Direction,
}

#[derive(Clone, Copy)]
pub(super) enum Avoid {
    Conveyor,
    DuctOrConveyor,
    DuctStackOrConveyor,
    Conduit,
}

/// Retains the selected original configuration allocation. Each operation
/// borrows its current fields; no bridge configuration body is copied.
pub struct BridgeSpec {
    pub(super) block: ContentRef,
    definition: Definition<LogisticsBlock>,
    kind: BridgeKind,
}

impl Avoid {
    pub fn test(self, world: &World, block: &ContentRef) -> bool {
        let definition = world.logistics.definition(block);
        let definition = definition.as_deref();
        match self {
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
}

impl BridgeSpec {
    pub fn item(world: &World, block: &ContentRef) -> Option<Self> {
        Some(Self {
            block: block.clone(),
            definition: item_bridge(world, block)?,
            kind: BridgeKind::Item,
        })
    }

    pub fn direction(world: &World, block: &ContentRef) -> Option<Self> {
        Some(Self {
            block: block.clone(),
            definition: direction_bridge(world, block)?,
            kind: BridgeKind::Direction,
        })
    }

    pub fn positions_valid(&self, x: i32, y: i32, other_x: i32, other_y: i32) -> bool {
        let definition = self.definition.borrow();
        match self.kind {
            BridgeKind::Item => {
                let bridge = definition.item_bridge().unwrap();
                ItemBridge::positions_valid(x, y, other_x, other_y, bridge.range)
            }
            BridgeKind::Direction => definition
                .direction_bridge()
                .unwrap()
                .positions_valid(x, y, other_x, other_y),
        }
    }

    pub fn apply_to_plans(&self, cur: &BuildPlanRef, other: &BuildPlanRef) {
        let mut cur = cur.borrow_mut();
        let mut other = other.borrow_mut();
        cur.block = Some(self.block.clone());
        other.block = Some(self.block.clone());
        if matches!(self.kind, BridgeKind::Item) {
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

fn item_bridge(world: &World, block: &ContentRef) -> Option<Definition<LogisticsBlock>> {
    let definition = world.logistics.definition_handle(block)?;
    let is_item = definition.borrow().item_bridge().is_some();
    is_item.then_some(definition)
}

fn direction_bridge(world: &World, block: &ContentRef) -> Option<Definition<LogisticsBlock>> {
    let definition = world.logistics.definition_handle(block)?;
    let is_direction = definition.borrow().direction_bridge().is_some();
    is_direction.then_some(definition)
}

fn duct_junction_available(context: &BuildContext<'_>, block: &ContentRef) -> bool {
    let block = context.world.resolve_block(block);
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
) -> ContentRef {
    let req = plan.borrow();
    let block = req.block.as_ref().unwrap();
    let world = context.world;
    let definition = world.logistics.definition(block);
    let (junction, same_transport): (Option<ContentRef>, fn(Option<&LogisticsBlock>) -> bool) =
        match definition.as_deref() {
            Some(LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) => {
                (config.junction_replacement.clone(), is_conveyor)
            }
            Some(LogisticsBlock::Duct(config)) => {
                let junction = config.junction_replacement.as_ref();
                if junction.is_none_or(|reference| !duct_junction_available(context, reference)) {
                    return block.clone();
                }
                (junction.cloned(), is_duct)
            }
            Some(LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config)) => {
                (config.junction_replacement.clone(), is_conduit)
            }
            _ => return block.clone(),
        };
    drop(definition);
    let Some(junction) = junction else {
        return block.clone();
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
            .is_some_and(|tile| same_transport(world.logistics.definition(&tile.block).as_deref()))
        && (req.build(world).unwrap().rotation - req.rotation).rem_euclid(2) == 1
    {
        junction
    } else {
        block.clone()
    }
}

/// Transport handlePlacementLine dispatch. The common bridge placement
/// algorithm owns orthogonality, side-place and bridge unlock checks.
pub(super) fn bridge_spec(
    context: &BuildContext<'_>,
    block: &ContentRef,
) -> Option<(BridgeSpec, bool, Avoid)> {
    let world = context.world;
    let selected = world.logistics.definition(block)?;
    match &*selected {
        LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
            let block = config.bridge_replacement.as_ref()?;
            let (bridge, avoid) = match world.logistics.definition(block).as_deref() {
                Some(LogisticsBlock::DuctBridge(_)) => (
                    BridgeSpec::direction(world, block)?,
                    Avoid::DuctOrConveyor,
                ),
                _ => (BridgeSpec::item(world, block)?, Avoid::Conveyor),
            };
            Some((bridge, config.junction_replacement.is_some(), avoid))
        }
        LogisticsBlock::Duct(config) => {
            let block = config.bridge_replacement.as_ref()?;
            let bridge = match world.logistics.definition(block).as_deref() {
                Some(LogisticsBlock::DuctBridge(_)) => BridgeSpec::direction(world, block)?,
                _ => BridgeSpec::item(world, block)?,
            };
            let has_junction = config
                .junction_replacement
                .as_ref()
                .is_some_and(|reference| duct_junction_available(context, reference));
            Some((bridge, has_junction, Avoid::DuctStackOrConveyor))
        }
        LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
            let item = config.bridge_replacement.as_ref()?;
            let bridge = match config
                .rot_bridge_replacement
                .as_ref()
                .and_then(|block| BridgeSpec::direction(world, block))
            {
                Some(bridge) => bridge,
                None => BridgeSpec::item(world, item)
                    .expect("Conduit.bridgeReplacement is an ItemBridge after init"),
            };
            Some((bridge, true, Avoid::Conduit))
        }
        _ => None,
    }
}

/// Direct ItemBridge lines link each plan to its following reachable plan.
/// This is the selected bridge's hook, not the transport auto-bridge DP.
pub fn handle_direct_placement_line(world: &World, block: &ContentRef, plans: &[BuildPlanRef]) {
    let Some(definition) = item_bridge(world, block) else {
        return;
    };
    for pair in plans.windows(2) {
        let mut cur = pair[0].borrow_mut();
        let next = pair[1].borrow();
        let valid = {
            let definition = definition.borrow();
            let bridge = definition.item_bridge().unwrap();
            ItemBridge::positions_valid(cur.x, cur.y, next.x, next.y, bridge.range)
        };
        if valid {
            cur.config = Some(Rc::new(Object::Point2(Point2::new(
                next.x - cur.x,
                next.y - cur.y,
            ))));
        }
    }
}
