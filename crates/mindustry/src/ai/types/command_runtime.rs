// Source: core/src/mindustry/ai/types/CommandAI.java (canonical world integration)
use super::{
    AiContext, ControllerState,
    boost_ai::BoostAI,
    builder_ai::{BuilderAI, BuilderEnvironment, BuilderFallback},
    command_ai::{
        CommandBehavior, CommandContext, CommandError, CommandOwnerUpdate, CommandPathResult,
        CommandUpdate,
    },
    command_target::CommandTarget,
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
        ControlPathfinder,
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
        },
    },
    input::remote_payload::{self, PayloadCall},
    type_::{ControllerFactory, UnitType},
};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct CommandWorld<'a, 'frame, 'services> {
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub frame: &'a mut crate::core::runtime_context::UnitFrameContext<'frame, 'services>,
    pub combat: &'a mut CombatWorld,
    pub time: f32,
    pub delta: f32,
}
impl CommandWorld<'_, '_, '_> {
    pub(super) fn update_builder_controller(
        &mut self,
        controller: &mut BuilderAI,
        unit: &mut Unit,
        hold: bool,
        should_fire: bool,
    ) -> Result<(), CommandError> {
        controller.prepare_fallback(
            unit, self.units.unit_types.resolve(unit.type_ref()), self.frame.state, self.time, &mut self.world.rng,
        );
        if BuilderAI::use_fallback(unit, self.frame.state) {
            match controller.fallback.as_mut().unwrap() {
                BuilderFallback::Prebuild(ai) => {
                    let transfer = {
                        let visibility = crate::core::logic::frame_build_visibility(self.world, self.frame);
                        let environment = crate::core::logic::frame_build_environment(self.world, self.frame, &visibility);
                        let view = self.ai();
                        let definition = view.units.resolve_unit_type(unit.type_ref());
                        ai.base.update_visuals(unit, definition, &view);
                        ai.base.update_targeting(unit, definition, &view);
                        ai.update_movement(unit, definition, &view, &environment)
                    };
                    if let Some(transfer) = transfer {
                        let core = transfer.building.clone();
                        self.transfer_mined_items(unit, transfer)?;
                        ai.finish_transfer(unit, &self.ai(), &core);
                    }
                }
                BuilderFallback::Flying(ai) => {
                    {
                        let view = self.ai();
                        let definition = view.units.resolve_unit_type(unit.type_ref());
                        ai.base.update_visuals(unit, definition, &view);
                        ai.update_targeting(unit, definition, &view);
                    }
                    if ai.base.should_unload_payload(unit, self.type_definition(unit.type_ref()), &self.ai()) {
                        self.drop_payload(unit)?;
                    }
                    let definition = self.type_definition(unit.type_ref());
                    ai.update_movement(unit, definition, &self.ai());
                }
                BuilderFallback::Ground(ai) => {
                    // The retained fallback can stay Ground after rules/type changes.
                    // Request its actual field, not a fresh fallback-kind prediction.
                    {
                        let world = &*self.world;
                        let units = &*self.units;
                        let definition = units.resolve_unit_type(unit.type_ref());
                        let state = &*self.frame.state;
                        let spawn_positions: Vec<_> = units.ai.frame_spawns.iter()
                            .map(|position| World::to_tile(position.x) + World::to_tile(position.y) * world.width())
                            .collect();
                        let status_damage = |reference: &crate::type_::StatusEffectRef| units.status_effects.resolve(reference).damage;
                        let building_solid = |building: &crate::world::Building| world.resolve_block(&building.block).solid;
                        let adapter = crate::ai::WorldPathAdapter {
                            world, rules: &state.rules, status_damage: &status_damage, building_solid: &building_solid,
                        };
                        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
                        self.frame.paths.ensure_core_field(
                            &adapter, state, &spawn_positions, unit.team,
                            super::path_cost(definition.flowfield_path_type), now_ms,
                            |building| super::building_status(world, units, building, state) == crate::world::meta::BlockStatus::NoInput,
                        );
                    }
                    if ai.stuck_time >= (super::ground_ai::STUCK_RANGE * 2.0
                        / self.units.resolve_unit_type(unit.type_ref()).speed).max(1.0)
                    {
                        self.units.ai.avoidance.get_avoidance();
                    }
                    let stuck = {
                        let view = self.ai();
                        let definition = view.units.resolve_unit_type(unit.type_ref());
                        ai.base.update_visuals(unit, definition, &view);
                        ai.base.update_targeting(unit, definition, &view);
                        ai.update_movement(unit, definition, &view)
                    };
                    if let Some(radius) = stuck {
                        self.ground_stuck(unit, radius);
                    }
                }
            }
        } else {
            let visibility = crate::core::logic::frame_build_visibility(self.world, self.frame);
            let build = crate::core::logic::frame_build_environment(self.world, self.frame, &visibility);
            let environment = BuilderEnvironment {
                build: &build,
                players: &*self.frame.players,
                detached_turrets: &self.frame.detached_turrets,
            };
            let view = self.ai();
            let definition = view.units.resolve_unit_type(unit.type_ref());
            controller.base.update_visuals(unit, definition, &view);
            controller.update_targeting(
                unit, definition, &view, should_fire,
            );
            controller.update_movement(
                unit, definition, &view, &environment, hold,
            );
        }
        Ok(())
    }
}
impl CommandContext for CommandWorld<'_, '_, '_> {
    fn type_definition(&self, reference: &crate::ctype::ContentRef) -> &UnitType {
        self.units.resolve_unit_type(reference)
    }
    fn kill_unit(&mut self, unit: &mut Unit) -> Result<(), CommandError> {
        let reference = unit.unit_ref();
        crate::entities::unit_combat_access::UnitCombatAccess::new(self.units)
            .kill_ref(self.world, self.combat, self.frame, &reference, Some(unit))
            .map_err(|error| CommandError::Operation(error.to_string()))
    }
    fn ai(&self) -> AiContext<'_> {
        AiContext {
            world: self.world,
            units: self.units,
            state: self.frame.state,
            paths: self.frame.paths,
            combat: self.combat,
            fog: self.frame.fog,
            spawns: &self.units.ai.frame_spawns,
            avoidance: self.units.ai.avoidance.visible_avoidance(),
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
        self.frame.services.net.client()
    }
    fn create_controller(
        &mut self,
        factory: ControllerFactory,
        unit: &Unit,
    ) -> Result<Box<dyn CommandBehavior>, CommandError> {
        let mut controller = match factory {
            ControllerFactory::Builder { always_flee, flee_range, only_assist } => {
                let base = AIController::new(unit.id, self.time, &mut self.world.rng);
                let mut builder = BuilderAI::new(base, always_flee, flee_range, only_assist);
                builder.base.bind_unit_object(unit);
                builder.init(unit, &self.frame.state.rules.borrow());
                NestedController::Builder(builder)
            }
            ControllerFactory::Missile => {
                NestedController::Missile(MissileAI::new(unit.id, self.time))
            }
            ControllerFactory::None => NestedController::None(NoAI::new(unit.id)),
            ControllerFactory::Ground
            | ControllerFactory::Flying
            | ControllerFactory::Hug
            | ControllerFactory::Suicide
            | ControllerFactory::Boost
            | ControllerFactory::Miner
            | ControllerFactory::Repair => {
                let base = AIController::new(unit.id, self.time, &mut self.world.rng);
                match factory {
                    ControllerFactory::Ground => NestedController::Ground(GroundAI::new(base)),
                    ControllerFactory::Flying => NestedController::Flying(FlyingAI::new(base)),
                    ControllerFactory::Hug => NestedController::Hug(HugAI::new(base)),
                    ControllerFactory::Suicide => NestedController::Suicide(SuicideAI::new(base)),
                    ControllerFactory::Boost => NestedController::Boost(BoostAI::new(base)),
                    ControllerFactory::Repair => NestedController::Repair(RepairAI::new(base)),
                    ControllerFactory::Miner => NestedController::Miner(MinerAI::new(base)),
                    _ => unreachable!(),
                }
            }
            factory => return Err(CommandError::ControllerUnavailable(factory)),
        };
        if let Some(base) = controller.base_mut() {
            base.bind_unit_object(unit);
        }
        Ok(Box::new(controller))
    }
    fn update_builder(
        &mut self,
        controller: &mut BuilderAI,
        unit: &mut Unit,
        stances: &StanceBits,
    ) -> Result<(), CommandError> {
        self.update_builder_controller(
            controller,
            unit,
            stances.get(UnitStance::HOLD_POSITION),
            !stances.get(UnitStance::HOLD_FIRE),
        )
    }
    fn path_position(
        &mut self,
        unit: &Unit,
        destination: Vec2,
        main_destination: Vec2,
    ) -> CommandPathResult {
        let definition = self.units.unit_types.resolve(unit.type_ref());
        let grid = ControlPathGrid::for_unit(
            self.world,
            &self.frame.state.rules.borrow(),
            &self.frame.paths.pathfinder.tiles,
            unit,
            definition,
        );
        let world = &*self.world;
        let statuses = &self.units.status_effects;
        let dangerous = |x, y| {
            let tile = world.tiles.getn(x, y);
            let floor = world.floor(&tile.floor).unwrap();
            !world.resolve_block(&tile.block).solid
                && (floor.is_deep() || floor.damages(|reference| statuses.resolve(reference).damage))
        };
        let result = self.units.ai.control_pathfinder.get_path_position(
            unit,
            definition,
            world,
            &self.frame.state.rules.borrow(),
            &grid,
            destination,
            main_destination,
            self.frame.state.update_id,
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
            &self.frame.state.rules.borrow(),
            &self.frame.paths.pathfinder.tiles,
            unit,
            self.units.unit_types.resolve(unit.type_ref()),
        );
        ControlPathfinder::is_near_obstacle(&grid, unit, other)
    }
    fn is_path_impassable(&self, unit: &Unit, x: i32, y: i32) -> bool {
        let definition = self.units.unit_types.resolve(unit.type_ref());
        !definition.flying
            && self.world.tile(x, y).is_some()
            && ControlPathGrid::for_unit(
                self.world,
                &self.frame.state.rules.borrow(),
                &self.frame.paths.pathfinder.tiles,
                unit,
                definition,
            )
            .raw_cost(x + y * self.world.width())
                == crate::ai::pathfinder::IMPASSABLE
    }
    fn peer_target_position(&self, unit: &crate::entities::unit_ref::UnitRef) -> Option<Vec2> {
        match self.units.controller_ref(self.world, unit) {
            Some(ControllerState::Command(ai)) => ai.target_pos,
            _ => None,
        }
    }
    fn formation_offset(&self, group: usize, index: usize) -> Option<Vec2> {
        self.units.ai.groups[group].offset(index)
    }
    fn update_group_raycast(&mut self, unit: &Unit, group: usize, index: usize, destination: Vec2) {
        let grid = ControlPathGrid::for_unit(
            self.world,
            &self.frame.state.rules.borrow(),
            &self.frame.paths.pathfinder.tiles,
            unit,
            self.units.unit_types.resolve(unit.type_ref()),
        );
        self.units.ai.groups[group].update_raycast(index, destination, &grid);
    }
    fn attack_target_position(&self, target: &CommandTarget, unit: &Unit) -> Vec2 {
        target.movement_position(&self.ai(), Some(unit))
    }
    fn can_pickup_unit(
        &self,
        carrier: &Unit,
        target: &crate::entities::UnitRef,
    ) -> bool {
        let definition = self.units.unit_types.resolve(carrier.type_ref());
        let target = self.units.resolve_ref(self.world, target, Some(carrier));
        self.units
            .can_pickup_unit_payload(self.world, carrier, definition, target)
    }
    fn pickup_unit(
        &mut self,
        carrier: &mut Unit,
        target: &crate::entities::UnitRef,
    ) -> Result<(), CommandError> {
        remote_payload::call_detached(
            self.frame, self.world, self.units, self.combat,
            PayloadCall::PickedUnit { unit: Some(carrier.unit_ref()), target: Some(target.clone()) },
            Some(carrier),
        ).map_err(|error| CommandError::Operation(error.to_string()))
    }
    fn can_pickup_build_payload(
        &self,
        carrier: &Unit,
        building: EntityId,
    ) -> Result<bool, CommandError> {
        let definition = self.units.unit_types.resolve(carrier.type_ref());
        let reference = self.world.buildings[&building].object_ref();
        self.world
            .building_payload_ref(self.units, &reference, Some(carrier))
            .map(|payload| {
                payload.is_some_and(|payload| {
                    carrier.can_pickup_payload(&payload, definition, self.world, self.units)
                })
            })
            .map_err(CommandError::Payload)
    }
    fn can_pickup_building(
        &self,
        carrier: &Unit,
        building: EntityId,
    ) -> Result<bool, CommandError> {
        let definition = self.units.unit_types.resolve(carrier.type_ref());
        let build = &self.world.buildings[&building];
        let block = self.world.resolve_block(&build.block);
        self.world
            .building_can_pickup_ref(self.units, &build.object_ref(), Some(carrier))
            .map(|can_pickup| {
                can_pickup
                    && build.team == carrier.team
                    && carrier.payload_used(self.world, self.units)
                        + (block.size * block.size * 64) as f32
                        <= definition.payload_capacity + 0.001
            })
            .map_err(CommandError::Payload)
    }
    fn pickup_build_payload(
        &mut self,
        carrier: &mut Unit,
        building: EntityId,
        whole_building: bool,
    ) -> Result<(), CommandError> {
        let reference = self.world.buildings[&building].object_ref();
        remote_payload::call_detached(
            self.frame, self.world, self.units, self.combat,
            PayloadCall::PickedBuild {
                unit: Some(carrier.unit_ref()), build: Some(reference), on_ground: whole_building,
            },
            Some(carrier),
        ).map_err(|error| CommandError::Operation(error.to_string()))
    }
    fn drop_payload(
        &mut self,
        carrier: &mut Unit,
    ) -> Result<(), CommandError> {
        remote_payload::call_detached(
            self.frame, self.world, self.units, self.combat,
            PayloadCall::Dropped { unit: Some(carrier.unit_ref()), x: carrier.x, y: carrier.y },
            Some(carrier),
        ).map_err(|error| CommandError::Operation(error.to_string()))
    }
    fn can_enter_payload(
        &mut self,
        unit: &mut Unit,
        building: &crate::world::BuildingRef,
    ) -> Result<Option<crate::world::BuildingRef>, CommandError> {
        if self.world.resolve_building_ref_with_detached(self.units, building, &[], &[unit], &[]).team != unit.team {
            return Ok(None);
        }
        let definition = self.units.unit_types.resolve(unit.type_ref());
        if !self
            .world
            .can_enter_unit_payload_ref(building, unit, definition, self.units, self.frame.state)
            .map_err(CommandError::Payload)?
        {
            return Ok(None);
        }
        let receiver = building.clone();
        self.world
            .accept_unit_payload_ref_with_frame(&receiver, &receiver, unit, self.units, self.combat, self.frame)
            .map(|accepted| accepted.then_some(receiver))
            .map_err(CommandError::Payload)
    }
    fn ground_stuck(&mut self, unit: &Unit, radius: f32) {
        for reference in self.units.units_in_rect_with(
            self.world,
            Some(unit.team),
            crate::arc::math::Rect::new(
                unit.x - radius,
                unit.y - radius,
                radius * 2.0,
                radius * 2.0,
            ),
            Some(unit),
        ) {
            if reference.object_id() == unit.object_id {
                continue;
            }
            let other = self.units.resolve_ref(self.world, &reference, Some(unit));
            if other.within(unit.x, unit.y, radius + other.hit_size / 2.0)
                && crate::arc::math::Mathf::within(
                    other.x,
                    other.y,
                    unit.x,
                    unit.y,
                    radius + other.hit_size * 0.6,
                )
            {
                let (x, y) = (other.x, other.y);
                let stuck_time = (super::ground_ai::STUCK_RANGE * 2.0
                    / self.units.unit_types.resolve(other.type_ref()).speed)
                    .max(1.0)
                    + 1.0;
                let apply = |controller: &mut ControllerState| {
                    if let ControllerState::Ground(ai) = controller {
                        ai.stuck_x = x;
                        ai.stuck_y = y;
                        ai.stuck_time = stuck_time;
                    }
                };
                if let Some(controller) = self.units.controller_ref_mut(
                    self.world,
                    &reference,
                    Some(unit),
                ) {
                    apply(controller);
                }
            }
        }
    }
    fn transfer_mined_items(
        &mut self,
        unit: &mut Unit,
        transfer: MinerTransfer,
    ) -> Result<(), CommandError> {
        crate::net::item_transfer_calls::transfer_item_to(
            self.world,
            self.units,
            self.combat,
            self.frame,
            unit,
            transfer.item,
            transfer.amount,
            transfer.x,
            transfer.y,
            &transfer.building,
        )
        .map_err(|error| CommandError::Operation(error.to_string()))
    }
}

enum NestedController {
    Builder(BuilderAI),
    Ground(GroundAI),
    Flying(FlyingAI),
    Missile(MissileAI),
    Hug(HugAI),
    Suicide(SuicideAI),
    Boost(BoostAI),
    Repair(RepairAI),
    Miner(MinerAI),
    None(NoAI),
}
impl NestedController {
    fn base(&self) -> Option<&AIController> {
        match self {
            Self::Builder(ai) => Some(&ai.base),
            Self::Ground(ai) => Some(&ai.base),
            Self::Flying(ai) => Some(&ai.base),
            Self::Missile(ai) => Some(&ai.base),
            Self::Hug(ai) => Some(&ai.base),
            Self::Suicide(ai) => Some(&ai.base),
            Self::Boost(ai) => Some(&ai.base),
            Self::Repair(ai) => Some(&ai.base),
            Self::Miner(ai) => Some(&ai.base),
            Self::None(_) => None,
        }
    }
    fn base_mut(&mut self) -> Option<&mut AIController> {
        match self {
            Self::Builder(ai) => Some(&mut ai.base),
            Self::Ground(ai) => Some(&mut ai.base),
            Self::Flying(ai) => Some(&mut ai.base),
            Self::Missile(ai) => Some(&mut ai.base),
            Self::Hug(ai) => Some(&mut ai.base),
            Self::Suicide(ai) => Some(&mut ai.base),
            Self::Boost(ai) => Some(&mut ai.base),
            Self::Repair(ai) => Some(&mut ai.base),
            Self::Miner(ai) => Some(&mut ai.base),
            Self::None(_) => None,
        }
    }
}
impl CommandBehavior for NestedController {
    fn visit_target_refs(&self, visitor: &mut dyn FnMut(&crate::entities::units::weapon_mount::WeaponTargetRef)) {
        if let Some(base) = self.base() {
            if let Some(target) = &base.target { visitor(target); }
            if let Some(target) = &base.bomber_target { visitor(target); }
        }
        if let Self::Repair(ai) = self {
            if let Some(target) = &ai.avoid { visitor(target); }
        }
        if let Self::Builder(ai) = self {
            if let Some(target) = &ai.enemy { visitor(target); }
            if let Some(fallback) = &ai.fallback {
                let base = match fallback {
                    BuilderFallback::Prebuild(ai) => &ai.base,
                    BuilderFallback::Flying(ai) => &ai.base,
                    BuilderFallback::Ground(ai) => &ai.base,
                };
                if let Some(target) = &base.target { visitor(target); }
                if let Some(target) = &base.bomber_target { visitor(target); }
            }
        }
    }
    fn visit_building_refs(&self, visitor: &mut dyn FnMut(&crate::world::BuildingRef)) {
        if let Self::Repair(ai) = self {
            if let Some(target) = &ai.damaged_target { visitor(target); }
        }
    }
    fn visit_unit_refs(&self, visitor: &mut dyn FnMut(&crate::entities::UnitRef)) {
        if let Self::Builder(ai) = self {
            for reference in ai.assist_following.iter().chain(ai.following.iter()) {
                visitor(reference);
            }
        }
    }
    fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Self::Builder(BuilderAI { fallback: Some(BuilderFallback::Prebuild(ai)), .. }) = self {
            ai.visit_block_refs(visitor);
        }
    }
    fn visit_block_plan_refs(&self, visitor: &mut dyn FnMut(&crate::game::teams::BlockPlanRef)) {
        if let Self::Builder(ai) = self {
            if let Some(plan) = &ai.last_plan { visitor(plan); }
            if let Some(BuilderFallback::Prebuild(ai)) = &ai.fallback {
                if let Some(plan) = ai.last_plan_ref() { visitor(plan); }
            }
        }
    }
    fn owner_update(&self) -> Option<CommandOwnerUpdate> {
        match self {
            Self::Boost(_) => Some(BoostAI::update_command_unit),
            _ => None,
        }
    }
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
            Self::Builder(ai) => ai.set_unit(unit),
            Self::None(ai) => ai.set_unit(unit),
            _ => self.base_mut().unwrap().unit_id = Some(unit),
        }
    }
    fn update(
        &mut self,
        unit: &mut Unit,
        context: &mut dyn CommandContext,
        stances: &StanceBits,
    ) -> Result<CommandUpdate, CommandError> {
        let mut stuck = None;
        match self {
            Self::Builder(ai) => context.update_builder(ai, unit, stances)?,
            Self::Ground(ai) => {
                let view = context.ai();
                let definition = view.units.resolve_unit_type(unit.type_ref());
                ai.base.update_visuals(unit, definition, &view);
                ai.base.update_targeting(unit, definition, &view);
                stuck = ai.update_movement(unit, definition, &view);
            }
            Self::Flying(ai) => {
                {
                    let view = context.ai();
                    let definition = view.units.resolve_unit_type(unit.type_ref());
                    ai.base.update_visuals(unit, definition, &view);
                    ai.update_targeting(unit, definition, &view);
                }
                if ai
                    .base
                    .should_unload_payload(unit, context.type_definition(unit.type_ref()), &context.ai())
                {
                    context.drop_payload(unit)?;
                }
                let definition = context.type_definition(unit.type_ref());
                ai.update_movement(unit, definition, &context.ai());
            }
            Self::Missile(ai) => {
                {
                    let view = context.ai();
                    let definition = view.units.resolve_unit_type(unit.type_ref());
                    ai.base.update_visuals(unit, definition, &view);
                    ai.update_targeting(unit, definition, &view);
                }
                if ai
                    .base
                    .should_unload_payload(unit, context.type_definition(unit.type_ref()), &context.ai())
                {
                    context.drop_payload(unit)?;
                }
                let definition = context.type_definition(unit.type_ref());
                if ai.update_movement(unit, definition, &context.ai()) {
                    context.kill_unit(unit)?;
                }
            }
            Self::Hug(ai) => {
                let view = context.ai();
                let definition = view.units.resolve_unit_type(unit.type_ref());
                ai.base.update_visuals(unit, definition, &view);
                ai.base.update_targeting(unit, definition, &view);
                ai.update_movement(unit, definition, &view);
            }
            Self::Suicide(ai) => {
                let definition = context.type_definition(unit.type_ref());
                ai.update_unit(unit, definition, &context.ai());
            },
            Self::Boost(ai) => {
                let definition = context.type_definition(unit.type_ref());
                ai.update_unit(unit, definition, &context.ai());
            },
            Self::Repair(ai) => {
                let view = context.ai();
                let definition = view.units.resolve_unit_type(unit.type_ref());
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
                    let definition = view.units.resolve_unit_type(unit.type_ref());
                    ai.base.update_visuals(unit, definition, &view);
                    ai.base.update_targeting(unit, definition, &view);
                    ai.update_movement(unit, definition, &view, Some((stances, context.stances())))
                };
                if let Some(transfer) = transfer {
                    let core = transfer.building.clone();
                    context.transfer_mined_items(unit, transfer)?;
                    ai.finish_transfer(unit, &core, &context.ai());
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
