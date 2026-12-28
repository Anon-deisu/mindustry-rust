// Source: core/src/mindustry/world/blocks/distribution/Router.java
use super::{RouterBuild, RouterControl, runtime::LogisticsState};
use crate::{
    content::UnitTypes,
    core::World,
    entities::{UnitWorld, comp::block_unit_comp::BlockUnitComp, unit_ref::UnitRef},
    game::Rules,
    world::{Building, BuildingRef},
};

impl RouterBuild {
    pub fn control(&self, building: &Building, units: &mut UnitWorld) -> Option<RouterControl> {
        let id = self.control_unit_id?;
        if !crate::world::blocks::control_block::ControlBlock::is_controlled(self, units) {
            return None;
        }
        let unit = &mut units.block_units.get_mut(&id).unwrap().unit;
        unit.health = building.health;
        unit.ammo = if building.items.as_ref().unwrap().total() > 0 {
            1.0
        } else {
            0.0
        };
        unit.team = building.team;
        unit.x = building.x;
        unit.y = building.y;
        Some(RouterControl {
            aim_x: unit.aim_x,
            aim_y: unit.aim_y,
            shooting: unit.is_shooting,
        })
    }
}
impl World {
    pub fn router_control_unit(
        &mut self,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        rules: &Rules,
    ) -> std::io::Result<UnitRef> {
        self.router_control_unit_with_detached(units, reference, rules, None, None)
    }
    pub fn router_control_unit_with_detached(
        &mut self,
        units: &mut UnitWorld,
        reference: &BuildingRef,
        rules: &Rules,
        mut detached_unit: Option<&mut crate::entities::Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> std::io::Result<UnitRef> {
        let access = crate::entities::UnitCombatAccess::new(units);
        let LogisticsState::Router(state) = super::state_refs::state(
            self,
            &access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .unwrap() else {
            unreachable!()
        };
        if let Some(id) = state.control_unit_id {
            return Ok(access.block_units[&id].unit.unit_ref());
        }
        let team = crate::world::blocks::defense::block_unit_world::resolve_building(
            self,
            &access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .team;
        drop(access);
        let crate::entities::unit_creation::DetachedUnit { unit, controller } =
            units.create_detached(UnitTypes::BLOCK, team, rules, self)?;
        let id = unit.id;
        let mut proxy = BlockUnitComp { unit, tile: None };
        {
            let access = crate::entities::UnitCombatAccess::new(units);
            let building = crate::world::blocks::defense::block_unit_world::resolve_building(
                self,
                &access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            proxy.tile(building, self.resolve_block(&building.block));
        }
        let result = proxy.unit.unit_ref();
        units.block_units.insert(id, proxy);
        units.ai.controllers.insert(id, controller);
        let mut access = crate::entities::UnitCombatAccess::new(units);
        let LogisticsState::Router(state) = super::state_refs::state_mut(
            self,
            &mut access,
            reference,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .unwrap() else {
            unreachable!()
        };
        state.control_unit_id = Some(id);
        Ok(result)
    }
}
