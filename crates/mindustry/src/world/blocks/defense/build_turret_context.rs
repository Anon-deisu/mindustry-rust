// Source: core/src/mindustry/world/blocks/defense/BuildTurret.java
// Source: core/src/mindustry/entities/comp/BuilderComp.java
// Source: core/src/mindustry/world/blocks/ControlBlock.java
use super::{block_unit_world::BlockUnitWorldContext, build_turret::BuildTurretContext};
use crate::{
    TeamId,
    ctype::ContentRef,
    arc::math::{Mathf, Rect},
    entities::{
        Unit,
        unit_ref::UnitRef,
        units::{BuildPlan, BuildPlanRef},
    },
    game::{Team, teams::BlockPlanRef},
    world::{Building, BuildingRef, build::Build},
};

/// BuildTurret keeps its Building in World during update. Only its extra subclass state
/// is borrowed out, so Build and BuilderComp see the actual turret while validating plans.
pub struct BuildTurretRuntimeContext<'a, 'b, 'frame, 'services> {
    pub core: &'a mut BlockUnitWorldContext<'b, 'frame, 'services>,
    pub delta: f32,
    pub detached_building: Option<&'a mut Building>,
    pub detached_unit: Option<&'a mut Unit>,
}
impl BuildTurretContext for BuildTurretRuntimeContext<'_, '_, '_, '_> {
    fn time(&self) -> f32 {
        self.core.world.time
    }
    fn building(&self, reference: &BuildingRef) -> &Building {
        self.core
            .world
            .resolve_building_ref_with_detached(
                self.core.units, reference,
                self.detached_building.as_deref().as_slice(),
                self.detached_unit.as_deref().as_slice(), &[],
            )
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building {
        self.core
            .world
            .resolve_building_ref_mut_with_detached(
                self.core.units, reference, self.detached_building.as_deref_mut(),
                self.detached_unit.as_deref_mut(), None,
            )
    }
    fn unit(&self, reference: &UnitRef) -> &Unit {
        self.core
            .units
            .resolve_ref(self.core.world, reference, self.detached_unit.as_deref())
    }
    fn unit_mut(&mut self, reference: &UnitRef) -> &mut Unit {
        self.core
            .units
            .resolve_ref_mut(self.core.world, reference, self.detached_unit.as_deref_mut())
    }
    fn bind_unit(&mut self, reference: &UnitRef, building: &BuildingRef) {
        let mut proxy = self.core.units.block_units.remove(&reference.id()).unwrap();
        let building = self.building(building);
        proxy.tile(building, self.core.world.resolve_block(&building.block));
        // The building already owns this team, so BlockUnit.team's forwarding condition is false.
        proxy.unit.team = building.team;
        self.core.units.block_units.insert(reference.id(), proxy);
    }
    fn actively_building(&self, reference: &UnitRef) -> bool {
        let unit = self.unit(reference);
        unit.actively_building(
            self.core.units.resolve_unit_type(unit.type_ref()),
            self.core.world,
            &self.core.frame.state.rules.borrow(),
            self.core.frame.state.is_editor(),
        )
    }
    fn can_build(&self, reference: &UnitRef) -> bool {
        let unit = self.unit(reference);
        unit.can_build(self.core.units.resolve_unit_type(unit.type_ref()))
    }
    fn valid_unit(&self, reference: &UnitRef) -> bool {
        self.unit(reference).is_valid()
    }
    fn look_at_plan(&mut self, reference: &UnitRef, plan: &BuildPlanRef) {
        let unit = self.unit(reference);
        let plan = plan.borrow();
        let angle = Mathf::angle(
            plan.draw_x(self.core.world) - unit.x,
            plan.draw_y(self.core.world) - unit.y,
        );
        let delta = self.delta;
        self.core.units.with_unit_type_mut(
            self.core.world, reference, self.detached_unit.as_deref_mut(),
            |unit, definition| unit.look_at(angle, definition, delta),
        );
    }
    fn check_suppression(&mut self, reference: &BuildingRef) -> bool {
        let building = self.building(reference);
        let block = self.core.world.resolve_block(&building.block);
        if !building.is_heal_suppressed(block.suppressable, self.core.world.time) {
            return false;
        }
        let (x, y, margin, color) = (
            building.x,
            building.y,
            block.size as f32 * 4.0 - 1.0,
            building.suppress_color,
        );
        if Mathf::chance_delta(&mut self.core.world.rng, 0.03, self.delta) {
            let x = x + self.core.world.rng.range(margin);
            let y = y + self.core.world.rng.range(margin);
            self.core.frame.emit_plain_effect(
                &self.core.world.timers,
                "regenSuppressParticle",
                x,
                y,
                0.0,
                color,
            );
        }
        true
    }
    fn controlled(&self, reference: &UnitRef) -> bool {
        self.unit(reference).is_player()
    }
    fn team_plans(&self, team: TeamId) -> Vec<BlockPlanRef> {
        self.core
            .frame
            .state
            .teams
            .get(team)
            .unwrap()
            .plans
            .borrow()
            .iter()
            .cloned()
            .collect()
    }
    fn rotate_team_plan_to_tail(&mut self, team: TeamId, index: usize) {
        let mut plans = self.core.frame.state.teams.get_mut(team).plans.borrow_mut();
        let plan = plans.remove(index).unwrap();
        plans.push_back(plan);
    }
    fn valid_place(&self, team: TeamId, x: i32, y: i32, block: &ContentRef, rotation: i32) -> bool {
        let visibility =
            crate::core::logic::frame_build_visibility(self.core.world, self.core.frame);
        let environment = crate::core::logic::frame_build_environment(
            self.core.world,
            self.core.frame,
            &visibility,
        );
        Build::valid_place_with_detached(
            &environment.context(self.core.world, self.core.units),
            block,
            team,
            x,
            y,
            rotation,
            true,
            true,
            self.detached_unit.as_deref(),
        )
    }
    fn valid_break(&self, team: TeamId, x: i32, y: i32) -> bool {
        Build::valid_break_with_rules(self.core.world, &self.core.frame.state.rules.borrow(), team, x, y)
    }
    fn can_afford(&self, team: TeamId, block: &ContentRef) -> bool {
        let rules = &self.core.frame.state.rules.borrow();
        if rules.is_infinite_resources(team) {
            return true;
        }
        let empty = crate::world::modules::ItemModule::new(self.core.world.item_count);
        Team::get(team as i32)
            .items(
                &self.core.frame.state.teams,
                self.core.world,
                &empty,
                self.core.units,
            )
            .has_stacks(
                &self.core.world.resolve_block(block).requirements,
                rules.build_cost_multiplier,
            )
    }
    fn add_team_plan(&mut self, reference: &UnitRef, plan: &BlockPlanRef) {
        let plan = plan.borrow();
        let request = BuildPlan::configured(
            plan.x as i32,
            plan.y as i32,
            plan.rotation as i32,
            self.core.world.resolve_block(&plan.block),
            plan.config.clone(),
        );
        drop(plan);
        if let Some(unit) = self.detached_unit.as_deref_mut()
            .and_then(|unit| crate::entities::unit_ref::find_in_unit_mut(unit, reference))
        {
            let definition = self.core.units.resolve_unit_type(unit.type_ref());
            unit.add_build(request, true, definition, self.core.world);
        } else {
            self.core.units.with_unit_ref_mut_access(self.core.world, reference, |unit, world, units| {
                let definition = units.resolve_unit_type(unit.type_ref());
                unit.add_build(request, true, definition, world)
            });
        }
    }
    fn nearby_units(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<UnitRef> {
        self.core
            .units
            .units_in_rect_with(
                self.core.world,
                Some(team),
                Rect::new(x - range, y - range, range * 2.0, range * 2.0),
                self.detached_unit.as_deref(),
            )
            .into_iter()
            .filter(|reference| {
                let unit = self.unit(reference);
                unit.within(x, y, range + unit.hit_size / 2.0)
            })
            .collect()
    }
    fn construction_within(&self, plan: &BuildPlan, reference: &BuildingRef, range: f32) -> bool {
        self.core.world.build(plan.x, plan.y).is_some_and(|other| {
            let building = self.building(reference);
            self.core.world.construction.states.contains_key(&other.id)
                && Mathf::within(building.x, building.y, other.x, other.y, range)
        })
    }
    fn construction_matches(&self, plan: &BuildPlan) -> bool {
        self.core
            .world
            .build(plan.x, plan.y)
            .and_then(|building| self.core.world.construction.states.get(&building.id))
            .is_some_and(|state| plan.block.as_ref() == Some(&state.current))
    }
    fn player_breaking_same_plan(&self, team: TeamId, plan: &BuildPlan) -> bool {
        self.core
            .frame
            .state
            .teams
            .get(team)
            .unwrap()
            .players
            .iter()
            .any(|&id| {
                let player = self.core.frame.players.player(id);
                let Some(reference) = player.unit.as_ref() else { return false; };
                let unit = self.unit(reference);
                if !unit.can_build(self.core.units.resolve_unit_type(unit.type_ref())) { return false; }
                if !unit.actively_building(
                    self.core.units.resolve_unit_type(unit.type_ref()),
                    self.core.world,
                    &self.core.frame.state.rules.borrow(),
                    self.core.frame.state.is_editor(),
                ) {
                    return false;
                }
                let current = unit.build_plan().unwrap();
                current.same_pos(plan) && current.breaking
            })
    }
    fn remove_team_plan(&mut self, team: TeamId, x: i32, y: i32) {
        let mut plans = self.core.frame.state.teams.get_mut(team).plans.borrow_mut();
        let index = plans.iter().position(|plan| {
            let plan = plan.borrow();
            plan.x as i32 == x && plan.y as i32 == y
        });
        if let Some(index) = index {
            plans.remove(index);
        }
    }
    fn plan_building(&self, plan: &BuildPlan) -> Option<BuildingRef> {
        self.core
            .world
            .build(plan.x, plan.y)
            .map(Building::object_ref)
    }
    fn update_build_logic(&mut self, reference: &UnitRef) -> std::io::Result<()> {
        let mut proxy = self.core.units.block_units.remove(&reference.id()).unwrap();
        let headless = self.core.frame.services.headless;
        let client = self.core.frame.services.net.client();
        let result = proxy.unit.update_build_logic(
            self.core.world,
            self.core.units,
            self.core.combat,
            self.core.frame,
            self.delta,
            headless,
            client,
        );
        self.core.units.block_units.insert(reference.id(), proxy);
        result
    }
}
