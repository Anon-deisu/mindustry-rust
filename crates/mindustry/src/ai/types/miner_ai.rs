// Source: core/src/mindustry/ai/types/MinerAI.java
use super::AiContext;
use crate::{
    ContentId, TilePosition,
    ai::unit_stance::{StanceBits, UnitStance, UnitStances},
    arc::math::Vec2,
    entities::{
        comp::{miner_comp::core_accept_stack, unit_comp::Unit},
        units::ai_controller::AIController,
    },
    type_::UnitType,
    world::BuildingRef,
};

#[derive(Clone, Debug)]
pub struct MinerTransfer {
    pub building: BuildingRef,
    pub item: ContentId,
    pub amount: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct MinerAI {
    pub base: AIController,
    pub mining: bool,
    pub target_item: Option<ContentId>,
    target_item_stance: Option<ContentId>,
    pub ore: Option<TilePosition>,
}
impl MinerAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            mining: true,
            target_item: None,
            target_item_stance: None,
            ore: None,
        }
    }
    pub fn stance_changed(&mut self, bits: &StanceBits) {
        if self.target_item.is_some() {
            if !bits.get(UnitStance::MINE_AUTO)
                && !self.target_item_stance.is_some_and(|id| bits.get(id))
            {
                self.mining = false;
                self.target_item = None;
                self.target_item_stance = None;
            }
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        command_stances: Option<(&StanceBits, &UnitStances)>,
    ) -> Option<MinerTransfer> {
        let world = context.world;
        let core =
            context
                .state
                .teams
                .closest_core(unit.x, unit.y, unit.team, world, context.units);
        if !unit.can_mine_any(definition, &context.state.rules) || core.is_none() {
            return None;
        }
        let core = core.unwrap();
        if !unit.valid_mine(
            unit.mine_tile.and_then(|position| world.tile_at(position)),
            true,
            definition,
            world,
        ) {
            unit.mine_tile = None;
        }
        if self.mining {
            if self.base.timer_get(1, context.time, 240.0) || self.target_item.is_none() {
                let available = |item: ContentId| {
                    ((definition.mine_floor && world.block_indexer.has_ore(item))
                        || (definition.mine_walls && world.block_indexer.has_wall_ore(item)))
                        && unit.can_mine(Some(&world.items[item as usize]), definition)
                };
                let inventory = core.items.as_ref().unwrap();
                self.target_item = if let Some((bits, stances)) =
                    command_stances.filter(|(bits, _)| !bits.get(UnitStance::MINE_AUTO))
                {
                    least_item(
                        world.items.iter().map(|item| item.id).filter(|&item| {
                            available(item)
                                && stances
                                    .get_by_item(Some(item))
                                    .is_some_and(|stance| bits.get(stance.stance.id))
                        }),
                        inventory,
                    )
                } else {
                    least_item(
                        definition
                            .mine_items
                            .iter()
                            .copied()
                            .filter(|&item| available(item)),
                        inventory,
                    )
                };
                self.target_item_stance = command_stances.and_then(|(_, stances)| {
                    stances
                        .get_by_item(self.target_item)
                        .map(|stance| stance.stance.id)
                });
            }
            if self.target_item.is_some_and(|item| {
                core_accept_stack(
                    world,
                    context.units,
                    &context.state.rules,
                    core,
                    item,
                    1,
                    unit.team,
                    Some(unit),
                ) == 0
            }) {
                unit.clear_item();
                unit.mine_tile = None;
                return None;
            }
            if unit.stack.amount >= definition.item_capacity
                || self
                    .target_item
                    .is_some_and(|item| !unit.accepts_item(item, definition))
            {
                self.mining = false;
            } else {
                if self.base.timer_get(2, context.time, 60.0) && self.target_item.is_some() {
                    let item = self.target_item.unwrap();
                    self.ore = None;
                    if definition.mine_floor {
                        self.ore = world
                            .block_indexer
                            .find_closest_ore(world, core.x, core.y, item);
                    }
                    if self.ore.is_none() && definition.mine_walls {
                        self.ore = world
                            .block_indexer
                            .find_closest_wall_ore(world, core.x, core.y, item);
                    }
                }
                if let Some(position) = self.ore {
                    let tile = world.tile_at(position).unwrap();
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        Vec2::new(tile.worldx(), tile.worldy()),
                        definition.mine_range / 2.0,
                        20.0,
                        unit.is_flying(),
                        None,
                        false,
                    );
                    if unit.within(tile.worldx(), tile.worldy(), definition.mine_range)
                        && unit.valid_mine(Some(tile), true, definition, world)
                    {
                        unit.mine_tile = Some(position);
                    }
                }
            }
        } else {
            unit.mine_tile = None;
            if unit.stack.amount == 0 {
                self.mining = true;
                return None;
            }
            if unit.within(core.x, core.y, definition.range) {
                if core_accept_stack(
                    world,
                    context.units,
                    &context.state.rules,
                    core,
                    unit.stack.item,
                    unit.stack.amount,
                    unit.team,
                    Some(unit),
                ) > 0
                {
                    return Some(MinerTransfer {
                        building: core.object_ref(),
                        item: unit.stack.item,
                        amount: unit.stack.amount,
                        x: unit.x,
                        y: unit.y,
                    });
                }
                unit.clear_item();
                self.mining = true;
            }
            self.base.circle(
                unit,
                definition,
                Vec2::new(core.x, core.y),
                definition.range / 1.8,
                self.base.pref_speed(unit, definition, context),
                context.delta,
            );
        }
        Self::update_boosting(unit, definition, context);
        None
    }
    /// Continues the original movement invocation after Call.transferItemTo
    /// returns; clearing the stack and circling must follow its synchronous body.
    pub fn finish_transfer(
        &mut self,
        unit: &mut Unit,
        core: &BuildingRef,
        context: &AiContext<'_>,
    ) {
        unit.clear_item();
        self.mining = true;
        let definition = context.units.resolve_unit_type(unit.type_ref());
        let position = {
            let core = context.world.resolve_building_ref_with_detached(
                context.units, core, &[], &[&*unit], &[],
            );
            Vec2::new(core.x, core.y)
        };
        self.base.circle(
            unit,
            definition,
            position,
            definition.range / 1.8,
            self.base.pref_speed(unit, definition, context),
            context.delta,
        );
        Self::update_boosting(unit, definition, context);
    }
    fn update_boosting(unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        if !definition.flying {
            let world = context.world;
            let air = world.block_ref(crate::content::Blocks::AIR);
            let floor_ref = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            let boost_floor = {
                let floor = world.floor(&floor_ref).unwrap();
                world.resolve_block(&floor_ref).is_duct
                    || floor.damage_taken > 0.0
                    || floor.is_deep()
            };
            unit.update_boosting(
                definition.boost_when_mining
                    || boost_floor,
                false,
                definition,
                world,
                context.units,
                context.delta,
            );
        }
    }
}
fn least_item(
    items: impl Iterator<Item = ContentId>,
    inventory: &crate::world::modules::ItemModule,
) -> Option<ContentId> {
    let mut result = None;
    let mut minimum = f32::MAX;
    // Arc Seq.min(Floatf) chooses the last item with an equal score.
    for item in items {
        let count = inventory.get(item) as f32;
        if count <= minimum {
            minimum = count;
            result = Some(item);
        }
    }
    result
}
