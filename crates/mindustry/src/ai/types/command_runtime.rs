// Source: core/src/mindustry/ai/types/CommandAI.java (canonical world integration)
use super::{
    AiContext, ControllerState,
    command_ai::{CommandBehavior, CommandContext, CommandError, CommandPathResult, CommandUpdate},
    flying_ai::FlyingAI,
    ground_ai::GroundAI,
    hug_ai::HugAI,
    miner_ai::{MinerAI, MinerTransfer},
    missile_ai::MissileAI,
    no_ai::NoAI,
    repair_ai::RepairAI,
    suicide_ai::SuicideAI,
};
use crate::{
    EntityId,
    ai::{
        ControlPathfinder, UnitGroup, WorldPathfinder,
        control_pathfinder::ControlPathGrid,
        unit_command::UnitCommand,
        unit_stance::{StanceBits, UnitStance, UnitStances},
    },
    arc::math::Vec2,
    core::World,
    entities::{
        CombatWorld,
        comp::unit_comp::Unit,
        unit_world::UnitWorld,
        units::{
            ai_controller::AIController, unit_controller::UnitController,
            weapon_mount::WeaponTargetId,
        },
    },
    game::{FogControl, GameState},
    type_::{ControllerFactory, UnitType},
};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct CommandWorld<'a> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub state: &'a GameState,
    pub paths: &'a WorldPathfinder,
    pub control: &'a mut ControlPathfinder,
    pub groups: &'a mut Vec<UnitGroup>,
    pub controllers: &'a mut BTreeMap<EntityId, ControllerState>,
    pub combat: &'a CombatWorld,
    pub fog: &'a FogControl,
    pub spawns: &'a [Vec2],
    pub avoidance: Option<&'a [i32]>,
    pub time: f32,
    pub delta: f32,
    pub build_environment: &'a crate::world::build::BuildEnvironment<'a>,
}
impl CommandContext for CommandWorld<'_> {
    fn ai(&self) -> AiContext<'_> {
        AiContext {
            world: self.world,
            units: self.units,
            state: self.state,
            paths: self.paths,
            combat: self.combat,
            fog: self.fog,
            spawns: self.spawns,
            avoidance: self.avoidance,
            time: self.time,
            delta: self.delta,
        }
    }
    fn commands(&self) -> &[UnitCommand] {
        &self.world.unit_commands
    }
    fn stances(&self) -> &UnitStances {
        &self.world.unit_stances
    }
    fn network_client(&self) -> bool {
        self.units.network_client
    }
    fn create_controller(
        &mut self,
        factory: ControllerFactory,
        unit: &Unit,
    ) -> Result<Box<dyn CommandBehavior>, CommandError> {
        let controller = match factory {
            ControllerFactory::Missile => {
                NestedController::Missile(MissileAI::new(unit.id, self.time))
            }
            ControllerFactory::None => NestedController::None(NoAI::new(unit.id)),
            ControllerFactory::Ground
            | ControllerFactory::Flying
            | ControllerFactory::Hug
            | ControllerFactory::Suicide
            | ControllerFactory::Miner
            | ControllerFactory::Repair => {
                let base = AIController::new(unit.id, self.time, &mut self.world.rng);
                match factory {
                    ControllerFactory::Ground => NestedController::Ground(GroundAI::new(base)),
                    ControllerFactory::Flying => NestedController::Flying(FlyingAI::new(base)),
                    ControllerFactory::Hug => NestedController::Hug(HugAI::new(base)),
                    ControllerFactory::Suicide => NestedController::Suicide(SuicideAI::new(base)),
                    ControllerFactory::Repair => NestedController::Repair(RepairAI::new(base)),
                    ControllerFactory::Miner => NestedController::Miner(MinerAI::new(base)),
                    _ => unreachable!(),
                }
            }
            factory => return Err(CommandError::ControllerUnavailable(factory)),
        };
        Ok(Box::new(controller))
    }
    fn path_position(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        destination: Vec2,
        main_destination: Vec2,
    ) -> CommandPathResult {
        let grid = ControlPathGrid::for_unit(
            self.world,
            &self.state.rules,
            &self.paths.pathfinder.tiles,
            unit,
            definition,
        );
        let world = &*self.world;
        let statuses = &self.units.status_effects;
        let dangerous = |x, y| {
            let tile = world.tiles.getn(x, y);
            let floor = &world.floors[&tile.floor];
            !world.block(tile.block).solid
                && (floor.is_deep() || floor.damages(|id| statuses[id as usize].damage))
        };
        let result = self.control.get_path_position(
            unit,
            definition,
            world,
            &self.state.rules,
            &grid,
            destination,
            main_destination,
            self.state.update_id,
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            dangerous,
        );
        CommandPathResult {
            unreachable: result.unreachable,
            move_unit: result.move_unit,
            destination: result.destination,
            next: result.next,
        }
    }
    fn is_near_obstacle(&self, unit: &Unit, other: &Unit) -> bool {
        let grid = ControlPathGrid::for_unit(
            self.world,
            &self.state.rules,
            &self.paths.pathfinder.tiles,
            unit,
            self.units.unit_type(unit.type_id),
        );
        ControlPathfinder::is_near_obstacle(&grid, unit, other)
    }
    fn is_path_impassable(&self, unit: &Unit, definition: &UnitType, x: i32, y: i32) -> bool {
        !definition.flying
            && self.world.tile(x, y).is_some()
            && ControlPathGrid::for_unit(
                self.world,
                &self.state.rules,
                &self.paths.pathfinder.tiles,
                unit,
                definition,
            )
            .raw_cost(x + y * self.world.width())
                == crate::ai::pathfinder::IMPASSABLE
    }
    fn peer_target_position(&self, unit: EntityId) -> Option<Vec2> {
        match self.controllers.get(&unit) {
            Some(ControllerState::Command(ai)) => ai.target_pos,
            _ => None,
        }
    }
    fn formation_offset(&self, group: usize, index: usize) -> Option<Vec2> {
        self.groups[group].offset(index)
    }
    fn update_group_raycast(&mut self, unit: &Unit, group: usize, index: usize, destination: Vec2) {
        let grid = ControlPathGrid::for_unit(
            self.world,
            &self.state.rules,
            &self.paths.pathfinder.tiles,
            unit,
            self.units.unit_type(unit.type_id),
        );
        self.groups[group].update_raycast(index, destination, &grid);
    }
    fn attack_target_position(&self, target: WeaponTargetId) -> Option<Vec2> {
        if let WeaponTargetId::Unit(id) = target {
            let unit = self.units.units.get(&id)?;
            if let Some(building) = unit
                .target_dummy_building
                .and_then(|id| self.world.buildings.get(&id))
            {
                return Some(Vec2::new(building.x, building.y));
            }
        }
        self.ai().target(target).map(|target| target.position)
    }
    fn can_pickup_unit(&self, carrier: &Unit, definition: &UnitType, target: &Unit) -> bool {
        self.units
            .can_pickup_unit_payload(self.world, carrier, definition, target)
    }
    fn pickup_unit(&mut self, carrier: &mut Unit, _definition: &UnitType, target: EntityId) {
        self.units
            .pickup_unit_payload(self.world, carrier, target, self.controllers);
    }
    fn can_pickup_build_payload(
        &self,
        carrier: &Unit,
        definition: &UnitType,
        building: EntityId,
    ) -> Result<bool, CommandError> {
        self.world
            .building_payload(building)
            .map(|payload| {
                payload.is_some_and(|payload| {
                    carrier.can_pickup_payload(definition, payload, self.world)
                })
            })
            .map_err(|error| CommandError::PayloadRuntimeUnavailable(error.block()))
    }
    fn can_pickup_building(
        &self,
        carrier: &Unit,
        definition: &UnitType,
        building: EntityId,
    ) -> Result<bool, CommandError> {
        let build = &self.world.buildings[&building];
        let block = self.world.block(build.block);
        self.world
            .building_can_pickup(building)
            .map(|can_pickup| {
                can_pickup
                    && build.team == carrier.team
                    && carrier.payload_used(&self.world.blocks)
                        + (block.size * block.size * 64) as f32
                        <= definition.payload_capacity + 0.001
            })
            .map_err(|error| CommandError::PayloadRuntimeUnavailable(error.block()))
    }
    fn pickup_build_payload(
        &mut self,
        carrier: &mut Unit,
        _definition: &UnitType,
        building: EntityId,
        whole_building: bool,
    ) -> Result<(), CommandError> {
        self.units
            .pickup_build_payload(self.world, carrier, building, whole_building)
            .map_err(|error| CommandError::PayloadRuntimeUnavailable(error.block()))
    }
    fn drop_payload(
        &mut self,
        carrier: &mut Unit,
        definition: &UnitType,
    ) -> Result<(), CommandError> {
        self.units
            .drop_last_carried_payload(
                self.world,
                carrier,
                definition,
                self.controllers,
                self.build_environment,
            )
            .map(|_| ())
            .map_err(|error| CommandError::PayloadRuntimeUnavailable(error.block()))
    }
    fn can_enter_payload(&self, unit: &Unit, building: EntityId) -> Result<bool, CommandError> {
        self.world
            .can_enter_unit_payload(building, unit, self.units.unit_type(unit.type_id))
            .map_err(|error| CommandError::PayloadRuntimeUnavailable(error.block()))
    }
    fn ground_stuck(&mut self, unit: &Unit, radius: f32) {
        for other in self.units.units.values() {
            if other.team == unit.team
                && crate::arc::math::Mathf::within(
                    other.x,
                    other.y,
                    unit.x,
                    unit.y,
                    radius + other.hit_size * 0.6,
                )
            {
                if let Some(ControllerState::Ground(ai)) = self.controllers.get_mut(&other.id) {
                    ai.stuck_x = other.x;
                    ai.stuck_y = other.y;
                    ai.stuck_time = (super::ground_ai::STUCK_RANGE * 2.0
                        / self.units.unit_type(other.type_id).speed)
                        .max(1.0)
                        + 1.0;
                }
            }
        }
    }
    fn transfer_mined_items(&mut self, unit: &mut Unit, transfer: MinerTransfer) {
        self.units.mining.transfer_to_building(
            unit,
            self.world,
            transfer.item,
            transfer.amount,
            transfer.x,
            transfer.y,
            transfer.building,
        );
    }
}

enum NestedController {
    Ground(GroundAI),
    Flying(FlyingAI),
    Missile(MissileAI),
    Hug(HugAI),
    Suicide(SuicideAI),
    Repair(RepairAI),
    Miner(MinerAI),
    None(NoAI),
}
impl NestedController {
    fn base(&self) -> Option<&AIController> {
        match self {
            Self::Ground(ai) => Some(&ai.base),
            Self::Flying(ai) => Some(&ai.base),
            Self::Missile(ai) => Some(&ai.base),
            Self::Hug(ai) => Some(&ai.base),
            Self::Suicide(ai) => Some(&ai.base),
            Self::Repair(ai) => Some(&ai.base),
            Self::Miner(ai) => Some(&ai.base),
            Self::None(_) => None,
        }
    }
    fn base_mut(&mut self) -> Option<&mut AIController> {
        match self {
            Self::Ground(ai) => Some(&mut ai.base),
            Self::Flying(ai) => Some(&mut ai.base),
            Self::Missile(ai) => Some(&mut ai.base),
            Self::Hug(ai) => Some(&mut ai.base),
            Self::Suicide(ai) => Some(&mut ai.base),
            Self::Repair(ai) => Some(&mut ai.base),
            Self::Miner(ai) => Some(&mut ai.base),
            Self::None(_) => None,
        }
    }
}
impl CommandBehavior for NestedController {
    fn stance_changed(&mut self, stances: &StanceBits) {
        if let Self::Miner(ai) = self {
            ai.stance_changed(stances);
        }
    }
    fn unit(&self) -> Option<EntityId> {
        match self {
            Self::None(ai) => ai.unit(),
            _ => self.base().unwrap().unit_id,
        }
    }
    fn set_unit(&mut self, unit: EntityId) {
        match self {
            Self::None(ai) => ai.set_unit(unit),
            _ => self.base_mut().unwrap().unit_id = Some(unit),
        }
    }
    fn update(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
        stances: &StanceBits,
    ) -> Result<CommandUpdate, CommandError> {
        let mut stuck = None;
        match self {
            Self::Ground(ai) => {
                let view = context.ai();
                ai.base.update_visuals(unit, definition, &view);
                ai.base.update_targeting(unit, definition, &view);
                stuck = ai.update_movement(unit, definition, &view);
            }
            Self::Flying(ai) => {
                {
                    let view = context.ai();
                    ai.base.update_visuals(unit, definition, &view);
                    ai.update_targeting(unit, definition, &view);
                }
                if ai
                    .base
                    .should_unload_payload(unit, definition, &context.ai())
                {
                    context.drop_payload(unit, definition)?;
                }
                ai.update_movement(unit, definition, &context.ai());
            }
            Self::Missile(ai) => {
                {
                    let view = context.ai();
                    ai.base.update_visuals(unit, definition, &view);
                    ai.update_targeting(unit, definition, &view);
                }
                if ai
                    .base
                    .should_unload_payload(unit, definition, &context.ai())
                {
                    context.drop_payload(unit, definition)?;
                }
                ai.update_movement(unit, definition, &context.ai());
            }
            Self::Hug(ai) => {
                let view = context.ai();
                ai.base.update_visuals(unit, definition, &view);
                ai.base.update_targeting(unit, definition, &view);
                ai.update_movement(unit, definition, &view);
            }
            Self::Suicide(ai) => ai.update_unit(unit, definition, &context.ai()),
            Self::Repair(ai) => {
                let view = context.ai();
                ai.base.update_visuals(unit, definition, &view);
                ai.update_targeting(unit, definition, &view);
                ai.update_movement(
                    unit,
                    definition,
                    &view,
                    stances.get(UnitStance::HOLD_POSITION),
                );
            }
            Self::Miner(ai) => {
                let transfer = {
                    let view = context.ai();
                    ai.base.update_visuals(unit, definition, &view);
                    ai.base.update_targeting(unit, definition, &view);
                    ai.update_movement(unit, definition, &view, Some((stances, context.stances())))
                };
                if let Some(transfer) = transfer {
                    context.transfer_mined_items(unit, transfer);
                }
            }
            Self::None(ai) => ai.update_unit(),
        }
        if let Some(radius) = stuck {
            context.ground_stuck(unit, radius);
        }
        Ok(CommandUpdate::Active)
    }
}
