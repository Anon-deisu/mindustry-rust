// Source: core/src/mindustry/world/blocks/defense/BuildTurret.java
use super::{
    lerp_delta, read_f32,
    turrets::base_turret::{BaseTurret, BaseTurretBuild},
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::graphics::Color,
    entities::{
        Unit,
        unit_ref::UnitRef,
        units::{BuildPlan, BuildPlanRef},
    },
    game::teams::BlockPlanRef,
    graphics::{
        draw::{DrawList, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    type_::{UnitType, unit_type::UnitEntityKind},
    world::{Block, Building, BuildingRef, meta::BlockGroup},
};
use std::{
    collections::VecDeque,
    io::{Read, Write},
};

#[derive(Clone, Debug)]
pub struct BuildTurret {
    pub base: BaseTurret,
    pub timer_target: i32,
    pub timer_target2: i32,
    pub target_interval: i32,
    pub build_speed: f32,
    pub build_beam_offset: f32,
    pub unit_type: Option<ContentId>,
    pub elevation: f32,
    pub heat_color: Color,
}
impl BuildTurret {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut base = BaseTurret::new(id, name);
        let timer_target = base.block.timers;
        base.block.timers += 1;
        let timer_target2 = base.block.timers;
        base.block.timers += 1;
        base.block.group = BlockGroup::Turrets;
        base.block.sync = false;
        base.rotate_speed = 10.0;
        base.block.suppressable = true;
        let mut heat_color = Pal::ACCENT;
        heat_color.a = 0.9;
        Self {
            base,
            timer_target,
            timer_target2,
            target_interval: 15,
            build_speed: 1.0,
            build_beam_offset: 5.0,
            unit_type: None,
            elevation: -1.0,
            heat_color,
        }
    }
    /// Blocks initialize before units. Register the returned definition in the canonical content registry.
    pub fn init(&mut self, unit_id: ContentId) -> UnitType {
        self.base.init();
        self.init_after_block(unit_id)
    }
    /// Source's post-super phase. The canonical content init pass runs BaseTurret's
    /// pre-init and Block.init once before creating this internal unit definition.
    pub fn init_after_block(&mut self, unit_id: ContentId) -> UnitType {
        if self.elevation < 0.0 {
            self.elevation = self.base.block.size as f32 / 2.0;
        }
        let mut unit = UnitType::new(unit_id, format!("turret-unit-{}", self.base.block.name));
        unit.hidden = true;
        unit.internal = true;
        unit.speed = 0.0;
        unit.hit_size = 0.0;
        unit.health = 1.0;
        unit.item_capacity = 0;
        unit.constructor = UnitEntityKind::Block;
        self.after_patch(&mut unit);
        self.unit_type = Some(unit_id);
        unit
    }
    pub fn after_patch(&self, unit: &mut UnitType) {
        unit.rotate_speed = self.base.rotate_speed;
        unit.build_beam_offset = self.build_beam_offset;
        unit.build_range = self.base.range;
        unit.build_speed = self.build_speed;
    }
}

pub trait BuildTurretContext {
    fn time(&self) -> f32;
    fn building(&self, building: &BuildingRef) -> &Building;
    fn building_mut(&mut self, building: &BuildingRef) -> &mut Building;
    fn unit(&self, unit: &UnitRef) -> &Unit;
    fn unit_mut(&mut self, unit: &UnitRef) -> &mut Unit;
    /// BlockUnit.tile(building), followed by Unit.team(building.team).
    fn bind_unit(&mut self, unit: &UnitRef, building: &BuildingRef, block: &Block);
    fn actively_building(&self, unit: &UnitRef) -> bool;
    fn can_build(&self, unit: &UnitRef) -> bool;
    fn valid_unit(&self, unit: &UnitRef) -> bool;
    fn look_at_plan(&mut self, unit: &UnitRef, plan: &BuildPlanRef);
    fn check_suppression(&mut self, building: &BuildingRef) -> bool;
    fn controlled(&self, unit: &UnitRef) -> bool;
    fn team_plans(&self, team: TeamId) -> Vec<BlockPlanRef>;
    fn rotate_team_plan_to_tail(&mut self, team: TeamId, index: usize);
    fn valid_place(&self, team: TeamId, x: i32, y: i32, block: ContentId, rotation: i32) -> bool;
    fn valid_break(&self, team: TeamId, x: i32, y: i32) -> bool;
    /// Rules.infiniteResources || team.rules.infiniteResources || team.items.has(requirements,costMultiplier).
    fn can_afford(&self, team: TeamId, block: ContentId) -> bool;
    /// Constructs the BuildPlan and routes Unit.addBuild, including progress and duplicate handling.
    fn add_team_plan(&mut self, unit: &UnitRef, plan: &BlockPlanRef);
    fn nearby_units(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<UnitRef>;
    fn construction_within(&self, plan: &BuildPlan, building: &BuildingRef, range: f32) -> bool;
    fn construction_matches(&self, plan: &BuildPlan) -> bool;
    fn player_breaking_same_plan(&self, team: TeamId, plan: &BuildPlan) -> bool;
    fn remove_team_plan(&mut self, team: TeamId, x: i32, y: i32);
    fn plan_building(&self, plan: &BuildPlan) -> Option<EntityId>;
    fn update_build_logic(&mut self, unit: &UnitRef) -> std::io::Result<()>;
}

#[derive(Clone, Debug)]
pub struct BuildTurretBuild {
    pub base: BaseTurretBuild,
    pub unit: UnitRef,
    pub following: Option<UnitRef>,
    pub last_plan: Option<BlockPlanRef>,
    pub warmup: f32,
}
impl BuildTurretBuild {
    /// `unit` is the live BlockUnit object created from BuildTurret.unitType, not in Groups.unit.
    pub fn new(unit: UnitRef, context: &mut impl BuildTurretContext) -> Self {
        context.unit_mut(&unit).rotation = 90.0;
        Self {
            base: BaseTurretBuild::default(),
            unit,
            following: None,
            last_plan: None,
            warmup: 0.0,
        }
    }
    pub fn can_control(&self) -> bool {
        true
    }
    pub fn build_rotation(&self, context: &impl BuildTurretContext) -> f32 {
        context.unit(&self.unit).rotation
    }
    pub fn unit(
        &self,
        building: &BuildingRef,
        block: &BuildTurret,
        context: &mut impl BuildTurretContext,
    ) -> UnitRef {
        context.bind_unit(&self.unit, building, &block.base.block);
        self.unit.clone()
    }
    pub fn should_consume(&self, suppressed: bool, context: &impl BuildTurretContext) -> bool {
        !context.unit(&self.unit).plans.is_empty() && !suppressed
    }
    pub fn update_tile(
        &mut self,
        building: &BuildingRef,
        block: &BuildTurret,
        delta: f32,
        context: &mut impl BuildTurretContext,
    ) -> std::io::Result<()> {
        context.bind_unit(&self.unit, building, &block.base.block);
        self.base.rotation = context.unit(&self.unit).rotation;
        if context.actively_building(&self.unit) {
            let plan = context.unit(&self.unit).plans.front().unwrap().clone();
            context.look_at_plan(&self.unit, &plan);
        }
        if context.check_suppression(building) {
            context.building_mut(building).efficiency = 0.0;
            context.building_mut(building).potential_efficiency = 0.0;
        }
        let source = context.building(building);
        let (id, team, x, y, efficiency, speed_multiplier) = (
            source.id,
            source.team,
            source.x,
            source.y,
            source.efficiency,
            source.potential_efficiency * source.time_scale,
        );
        let time = context.time();
        let unit = context.unit_mut(&self.unit);
        unit.build_speed_multiplier = speed_multiplier;
        unit.speed_multiplier = speed_multiplier;
        self.warmup = lerp_delta(
            self.warmup,
            if context.actively_building(&self.unit) {
                efficiency
            } else {
                0.0
            },
            0.1,
            delta,
        );
        if !context.controlled(&self.unit) {
            context.unit_mut(&self.unit).update_building = true;
            if let Some(following) = self.following.clone() {
                if !context.valid_unit(&following) || !context.actively_building(&following) {
                    self.following = None;
                    context.unit_mut(&self.unit).plans.clear();
                } else {
                    let plan = context.unit(&following).plans.front().unwrap().clone();
                    let unit = context.unit_mut(&self.unit);
                    unit.plans.clear();
                    unit.plans.push_front(plan);
                    self.last_plan = None;
                }
            } else if context.unit(&self.unit).plans.is_empty()
                && context.building_mut(building).timer(
                    block.timer_target as usize,
                    block.target_interval as f32,
                    time,
                )
            {
                for (index, plan) in context.team_plans(team).into_iter().enumerate() {
                    let candidate = plan.borrow();
                    let tx = candidate.x as i32;
                    let ty = candidate.y as i32;
                    if (x - tx as f32 * 8.0).powi(2) + (y - ty as f32 * 8.0).powi(2)
                        < block.base.range.powi(2)
                        && context.valid_place(
                            team,
                            tx,
                            ty,
                            candidate.block,
                            candidate.rotation as i32,
                        )
                        && context.can_afford(team, candidate.block)
                    {
                        drop(candidate);
                        context.add_team_plan(&self.unit, &plan);
                        context.rotate_team_plan_to_tail(team, index);
                        self.last_plan = Some(plan);
                        break;
                    }
                }
                if context.unit(&self.unit).plans.is_empty() {
                    self.following = None;
                    for other in context.nearby_units(team, x, y, block.base.range) {
                        if context.can_build(&other) && context.actively_building(&other) {
                            let plan = context.unit(&other).plans.front().unwrap().borrow();
                            if context.construction_within(&plan, building, block.base.range) {
                                drop(plan);
                                self.following = Some(other);
                                break;
                            }
                        }
                    }
                }
            } else if let Some(plan) = context.unit(&self.unit).plans.front().cloned() {
                let request = plan.borrow();
                if !request.breaking
                    && context.building_mut(building).timer(
                        block.timer_target2 as usize,
                        30.0,
                        time,
                    )
                    && context.player_breaking_same_plan(team, &request)
                {
                    context.unit_mut(&self.unit).plans.pop_front();
                    context.remove_team_plan(team, request.x, request.y);
                    return Ok(());
                }
                let valid = !self
                    .last_plan
                    .as_ref()
                    .is_some_and(|plan| plan.borrow().removed)
                    && (context.construction_matches(&request)
                        || if request.breaking {
                            context.valid_break(team, request.x, request.y)
                        } else {
                            context.valid_place(
                                team,
                                request.x,
                                request.y,
                                request.block.unwrap(),
                                request.rotation,
                            )
                        });
                if !valid {
                    context.unit_mut(&self.unit).plans.pop_front();
                    self.last_plan = None;
                }
            }
        } else {
            self.following = None;
            self.last_plan = None;
        }
        // Queue.remove(Boolf) removes the first matching plan, not every match.
        let own_plan = context
            .unit(&self.unit)
            .plans
            .iter()
            .position(|plan| context.plan_building(&plan.borrow()) == Some(id));
        if let Some(index) = own_plan {
            context.unit_mut(&self.unit).plans.remove(index);
        }
        context.update_build_logic(&self.unit)
    }
    /// Runtime invokes the unit's drawBuilding immediately after this pass when efficiency > 0.
    pub fn draw(
        &self,
        building: &Building,
        block: &BuildTurret,
        base: &TextureRegion,
        region: &TextureRegion,
        glow: Option<&TextureRegion>,
        draw: &mut DrawList,
    ) {
        draw.sprite(
            &base.name,
            building.x,
            building.y,
            base.width * base.scale,
            base.height * base.scale,
            0.0,
        );
        draw.reset();
        draw.z = Layer::TURRET;
        Drawf::shadow_region(
            draw,
            region,
            building.x - block.elevation,
            building.y - block.elevation,
            self.base.rotation - 90.0,
        );
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            self.base.rotation - 90.0,
        );
        if let Some(glow) = glow {
            Drawf::additive(
                draw,
                glow,
                block.heat_color,
                self.warmup,
                building.x,
                building.y,
                self.base.rotation - 90.0,
                Layer::TURRET_HEAT,
            );
        }
    }
    pub fn write_state<W: Write>(
        &self,
        write: &mut W,
        unit: &Unit,
        write_plans: impl FnOnce(&mut W, &VecDeque<BuildPlanRef>) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        crate::io::data::Writes::new(&mut *write).write_f32(self.base.rotation)?;
        write_plans(write, &unit.plans)
    }
    pub fn read_state<R: Read>(
        &mut self,
        read: &mut R,
        unit: &mut Unit,
        read_plans: impl FnOnce(&mut R) -> std::io::Result<Option<Vec<Option<BuildPlanRef>>>>,
    ) -> std::io::Result<()> {
        self.base.rotation = read_f32(read)?;
        unit.rotation = self.base.rotation;
        unit.plans.clear();
        if let Some(plans) = read_plans(read)? {
            for plan in plans {
                unit.plans.push_back(plan.ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "BuildTurret queue contains a null BuildPlan",
                    )
                })?);
            }
        }
        Ok(())
    }
}
