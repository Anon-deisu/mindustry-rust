// Source: core/src/mindustry/ai/types/CargoAI.java
use super::AiContext;
use crate::{
    ContentId,
    arc::math::Vec2,
    entities::{comp::unit_comp::Unit, units::ai_controller::AIController},
    world::{Building, BuildingRef, meta::BlockFlag},
};
use std::io;

pub const EMPTY_WAIT_TIME: f32 = 120.0;
pub const DROP_SPACING: f32 = 90.0;
pub const TRANSFER_RANGE: f32 = 20.0;
pub const MOVE_RANGE: f32 = 6.0;
pub const MOVE_SMOOTHING: f32 = 20.0;

/// Accesses the actual BuildingTetherComp and UnitCargoUnloadPoint runtime state.
pub trait CargoContext {
    fn ai(&self) -> AiContext<'_>;
    fn tethered_building(&self, unit: &Unit) -> Option<BuildingRef>;
    fn building<'a>(&'a self, reference: &BuildingRef, unit: &'a Unit) -> &'a Building;
    fn unload_item(&self, building: &BuildingRef) -> Option<ContentId>;
    fn unload_stale(&self, building: &BuildingRef) -> bool;
    fn is_payload(&self, building: &BuildingRef, unit: &Unit) -> bool;
    fn accept_stack(&self, building: &BuildingRef, unit: &Unit) -> i32;
    fn take_items(
        &mut self,
        building: &BuildingRef,
        item: ContentId,
        amount: i32,
        unit: &mut Unit,
    ) -> io::Result<()>;
    fn transfer_items(
        &mut self,
        unit: &mut Unit,
        item: ContentId,
        amount: i32,
        building: &BuildingRef,
    ) -> io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct CargoAI {
    pub base: AIController,
    pub unload_target: Option<BuildingRef>,
    pub item_target: Option<ContentId>,
    pub no_destination_timer: f32,
    pub target_index: usize,
}
impl CargoAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            unload_target: None,
            item_target: None,
            no_destination_timer: 0.0,
            target_index: 0,
        }
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        context: &mut impl CargoContext,
    ) -> io::Result<()> {
        let Some(building_id) = context.tethered_building(unit) else {
            return Ok(());
        };
        if context.building(&building_id, unit).items.is_none() {
            return Ok(());
        }
        if !unit.has_item() {
            let ai = context.ai();
            let definition = ai.units.resolve_unit_type(unit.type_ref());
            let build = context.building(&building_id, unit);
            let (x, y) = (build.x, build.y);
            self.base.move_to(
                unit,
                definition,
                &ai,
                Vec2::new(x, y),
                MOVE_RANGE,
                MOVE_SMOOTHING,
                unit.is_flying(),
                None,
                false,
            );
            if context
                .building(&building_id, unit)
                .items
                .as_ref()
                .unwrap()
                .any()
                && unit.within(x, y, TRANSFER_RANGE)
                && self.base.retarget(ai.time)
            {
                self.find_any_target(unit, &building_id, context);
                if self.unload_target.is_some() {
                    let item = self.item_target.unwrap();
                    let amount = definition.item_capacity.min(
                        context
                            .building(&building_id, unit)
                            .items
                            .as_ref()
                            .unwrap()
                            .get(item),
                    );
                    context.take_items(&building_id, item, amount, unit)?;
                }
            }
        } else if self.unload_target.is_none() {
            if self.base.retarget(context.ai().time) {
                self.find_drop_target(unit, unit.stack.item, 0, None, context);
                if self.unload_target.is_none() {
                    unit.clear_item();
                }
            }
        } else {
            let target_id = self.unload_target.as_ref().unwrap().clone();
            if context.unload_item(&target_id) != self.item_target
                || context.is_payload(&target_id, unit)
            {
                self.unload_target = None;
                return Ok(());
            }
            let ai = context.ai();
            let definition = ai.units.resolve_unit_type(unit.type_ref());
            let target = context.building(&target_id, unit);
            let (x, y) = (target.x, target.y);
            self.base.move_to(
                unit,
                definition,
                &ai,
                Vec2::new(x, y),
                MOVE_RANGE,
                MOVE_SMOOTHING,
                unit.is_flying(),
                None,
                false,
            );
            if unit.within(x, y, TRANSFER_RANGE) && self.base.timer_get(1, ai.time, DROP_SPACING) {
                let amount = context.accept_stack(&target_id, unit);
                if amount > 0 {
                    let item = unit.stack.item;
                    context.transfer_items(unit, item, amount, &target_id)?;
                }
                let find_new_target = if !unit.has_item() {
                    true
                } else {
                    self.no_destination_timer += DROP_SPACING;
                    self.no_destination_timer >= EMPTY_WAIT_TIME
                };
                if find_new_target {
                    self.target_index = self.find_drop_target(
                        unit,
                        unit.stack.item,
                        self.target_index,
                        Some(&target_id),
                        context,
                    );
                    self.no_destination_timer = 0.0;
                    if self.unload_target.is_none() {
                        unit.clear_item();
                    }
                }
            }
        }
        Ok(())
    }
    pub fn find_drop_target(
        &mut self,
        unit: &Unit,
        item: ContentId,
        offset: usize,
        _ignore: Option<&BuildingRef>,
        context: &impl CargoContext,
    ) -> usize {
        self.unload_target = None;
        self.item_target = Some(item);
        let ai = context.ai();
        let targets: Vec<_> = ai
            .world
            .block_indexer
            .flagged(unit.team, BlockFlag::UnitCargoUnloadPoint)
            .iter()
            .map(|id| ai.world.buildings[id].object_ref())
            .filter(|reference| context.unload_item(reference) == Some(item))
            .collect();
        if targets.is_empty() {
            return 0;
        }
        for i in 0..targets.len() {
            let index = (i + offset + 1) % targets.len();
            let target = &targets[index];
            if !context.unload_stale(target) {
                self.unload_target = Some(target.clone());
                return index;
            }
        }
        self.unload_target = Some(targets[0].clone());
        0
    }
    pub fn find_any_target(
        &mut self,
        unit: &Unit,
        building: &BuildingRef,
        context: &impl CargoContext,
    ) {
        self.unload_target = None;
        self.item_target = None;
        let ai = context.ai();
        let targets: Vec<_> = ai
            .world
            .block_indexer
            .flagged(unit.team, BlockFlag::UnitCargoUnloadPoint)
            .iter()
            .map(|id| ai.world.buildings[id].object_ref())
            .collect();
        if targets.is_empty() {
            return;
        }
        let items = context.building(building, unit).items.as_ref().unwrap();
        let mut ordered_items: Vec<_> = ai
            .world
            .items
            .iter()
            .map(|item| item.id)
            .filter(|&id| items.get(id) > 0)
            .collect();
        ordered_items
            .sort_by(|&a, &b| (-(items.get(a) as f32)).total_cmp(&(-(items.get(b) as f32))));
        let mut last_stale = None;
        'items: for item in ordered_items {
            let item_targets: Vec<_> = targets
                .iter()
                .filter(|reference| context.unload_item(reference) == Some(item))
                .collect();
            if !item_targets.is_empty() {
                self.item_target = Some(item);
            }
            for i in 0..item_targets.len() {
                let target = item_targets[(i + self.target_index) % item_targets.len()];
                last_stale = Some(target.clone());
                if !context.unload_stale(target) {
                    self.unload_target = Some(target.clone());
                    break 'items;
                }
            }
        }
        if self.unload_target.is_none() && last_stale.is_some() {
            self.unload_target = last_stale;
        }
    }
    pub fn sort_targets(targets: &mut [BuildingRef], unit: &Unit, context: &impl CargoContext) {
        targets.sort_by(|a, b| {
            let a = context.building(a, unit);
            let b = context.building(b, unit);
            a.items
                .as_ref()
                .unwrap()
                .total()
                .cmp(&b.items.as_ref().unwrap().total())
                .then_with(|| {
                    crate::arc::math::Mathf::dst2(a.x, a.y, unit.x, unit.y)
                        .total_cmp(&crate::arc::math::Mathf::dst2(b.x, b.y, unit.x, unit.y))
                })
        });
    }
}

/// Canonical mutable host used while UnitWorld temporarily owns the same Unit
/// outside its live map during UnitComp.update.
pub struct CargoWorld<'a, 'frame, 'services> {
    pub world: &'a mut crate::core::World,
    pub units: &'a mut crate::entities::UnitWorld,
    pub combat: &'a mut crate::entities::CombatWorld,
    pub frame: &'a mut crate::core::runtime_context::UnitFrameContext<'frame, 'services>,
    pub delta: f32,
}
impl CargoContext for CargoWorld<'_, '_, '_> {
    fn ai(&self) -> AiContext<'_> {
        AiContext {
            world: self.world,
            units: self.units,
            state: self.frame.state,
            paths: self.frame.paths,
            combat: self.combat,
            fog: self.frame.fog,
            spawns: &self.units.ai.frame_spawns,
            avoidance: None,
            time: self.world.time,
            delta: self.delta,
        }
    }
    fn tethered_building(&self, unit: &Unit) -> Option<BuildingRef> {
        (unit.entity_kind == crate::type_::UnitEntityKind::BuildingTetherPayload)
            .then(|| unit.tether_building.clone())
            .flatten()
    }
    fn building<'a>(&'a self, reference: &BuildingRef, unit: &'a Unit) -> &'a Building {
        self.world
            .resolve_building_ref_with_detached(self.units, reference, &[], &[unit], &[])
    }
    fn unload_item(&self, building: &BuildingRef) -> Option<ContentId> {
        let body = self.world.cargo.state_ref(building);
        let state = body.borrow();
        let crate::world::blocks::units::cargo_runtime::CargoState::UnloadPoint(state) = &*state
        else {
            unreachable!("CargoAI target is UnitCargoUnloadPointBuild");
        };
        state.item
    }
    fn unload_stale(&self, building: &BuildingRef) -> bool {
        let body = self.world.cargo.state_ref(building);
        let state = body.borrow();
        let crate::world::blocks::units::cargo_runtime::CargoState::UnloadPoint(state) = &*state
        else {
            unreachable!("CargoAI target is UnitCargoUnloadPointBuild");
        };
        state.stale
    }
    fn is_payload(&self, building: &BuildingRef, unit: &Unit) -> bool {
        self.building(building, unit).tile_ref() == &self.world.empty_tile_ref()
    }
    fn accept_stack(&self, building: &BuildingRef, unit: &Unit) -> i32 {
        let building = self.building(building, unit);
        let definition = self.world.cargo.definitions[&building.block.object_id()].borrow();
        let crate::world::blocks::units::cargo_runtime::CargoDefinition::UnloadPoint(config) =
            &*definition
        else {
            unreachable!("CargoAI target is UnitCargoUnloadPointBuild");
        };
        config.accept_stack(self.world.resolve_block(&building.block), building, unit.stack.amount)
    }
    fn take_items(
        &mut self,
        building: &BuildingRef,
        item: ContentId,
        amount: i32,
        unit: &mut Unit,
    ) -> io::Result<()> {
        crate::net::item_transfer_calls::take_items(
            self.world,
            self.units,
            self.combat,
            self.frame,
            building,
            item,
            amount,
            unit,
        )
    }
    fn transfer_items(
        &mut self,
        unit: &mut Unit,
        item: ContentId,
        amount: i32,
        building: &BuildingRef,
    ) -> io::Result<()> {
        let (x, y) = (unit.x, unit.y);
        crate::net::item_transfer_calls::transfer_item_to(
            self.world,
            self.units,
            self.combat,
            self.frame,
            unit,
            item,
            amount,
            x,
            y,
            building,
        )
    }
}
