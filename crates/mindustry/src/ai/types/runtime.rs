// Source: core/src/mindustry/entities/comp/UnitComp.java (per-unit controller update ordering)
// Source: core/src/mindustry/entities/units/AIController.java
use super::*;

fn implemented(kind: &UnitControllerKind) -> bool {
    matches!(
        kind,
        UnitControllerKind::Ai
            | UnitControllerKind::Ground
            | UnitControllerKind::Missile { .. }
            | UnitControllerKind::Logic(_)
            | UnitControllerKind::Command
            | UnitControllerKind::Factory(
                ControllerFactory::Flying
                    | ControllerFactory::Boost
                    | ControllerFactory::Builder { .. }
                    | ControllerFactory::Hug
                    | ControllerFactory::Suicide
                    | ControllerFactory::None
                    | ControllerFactory::Repair
                    | ControllerFactory::Defender
                    | ControllerFactory::FlyingFollow
                    | ControllerFactory::Miner
                    | ControllerFactory::Assembler
                    | ControllerFactory::Cargo
            )
    )
}
impl AiRuntime {
    /// UnitComp.afterRead preserves only AIController.keepState implementations.
    pub fn controller_keeps_state(&self, id: EntityId) -> bool {
        matches!(
            self.controllers.get(&id),
            Some(ControllerState::Command(_) | ControllerState::Logic(_))
        )
    }
    pub fn after_read(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        world: &mut World,
        rules: &crate::game::Rules,
    ) -> Result<(), command_ai::CommandError> {
        if let Some(controller) = self.controllers.get_mut(&unit.id) {
            controller.bind_sync_unit(unit, definition, rules);
        }
        if !self.controller_keeps_state(unit.id) {
            self.controllers.remove(&unit.id);
            let controller =
                Self::loaded_controller(unit, definition, rules, world.time, &mut world.rng)?;
            self.controllers.insert(unit.id, controller);
        }
        Ok(())
    }
    pub fn after_read_all(&mut self, id: EntityId, units: &UnitWorld) {
        if let Some(ControllerState::Command(controller)) = self.controllers.get_mut(&id) {
            controller.after_read_units(units);
        }
    }
    pub fn reset_unit_controller(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        rules: &crate::game::Rules,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> Result<(), command_ai::CommandError> {
        self.controllers.remove(&unit.id);
        let controller = Self::loaded_controller(unit, definition, rules, time, random)?;
        self.controllers.insert(unit.id, controller);
        Ok(())
    }
    /// Updates shared request queues and publishes completed formation work, without advancing a unit.
    pub fn prepare_frame(
        &mut self,
        world: &mut World,
        units: &UnitWorld,
        combat: &CombatWorld,
        state: &GameState,
        paths: &mut WorldPathfinder,
        spawner: &crate::ai::WaveSpawner,
    ) {
        let now_ms = simulation_time_ms(state.tick);
        self.control_pathfinder.update_world(
            world,
            units,
            state,
            &paths.pathfinder.tiles,
            now_ms,
            Some(Duration::from_millis(12)),
        );
        let spawn_positions: Vec<_> = spawner
            .get_spawns()
            .iter()
            .map(|&pos| world.tile_at(pos).unwrap().array(world.width()) as i32)
            .collect();
        let references: Vec<_> = units
            .unit_group
            .copy()
            .into_iter()
            .filter(|reference| {
                let unit = units.group_unit(reference);
                unit.is_valid() && unit.parent_segment.is_none() && implemented(&unit.controller)
            })
            .collect();
        let required: BTreeSet<_> = references
            .iter()
            .filter_map(|reference| {
                let unit = units.group_unit(reference);
                let definition = units.unit_type(unit.type_id);
                let controller = units
                    .retired_controllers
                    .get(&unit.object_id)
                    .map(Box::as_ref)
                    .or_else(|| {
                        self.controllers.get(&unit.id).filter(|controller| {
                            controller.bound_unit_object() == Some(unit.object_id)
                        })
                    });
                let needs_field = match &unit.controller {
                    UnitControllerKind::Ground
                    | UnitControllerKind::Factory(
                        ControllerFactory::Hug | ControllerFactory::Suicide,
                    ) => true,
                    UnitControllerKind::Logic(_) => {
                        matches!(controller, Some(ControllerState::Logic(logic))
                            if logic.control == crate::logic::LUnitControl::AutoPathfind && !unit.is_flying())
                    }
                    UnitControllerKind::Factory(ControllerFactory::Builder { .. }) => {
                        let builder = match controller {
                            Some(ControllerState::Builder(ai)) => Some(ai),
                            _ => None,
                        };
                        BuilderAI::needs_ground_field(builder, unit, definition, state)
                    }
                    UnitControllerKind::Command => {
                        let command = match controller {
                            Some(ControllerState::Command(ai)) => Some(ai),
                            _ => None,
                        };
                        let id = command
                            .and_then(|ai| ai.command)
                            .or(definition.default_command)
                            .or_else(|| definition.commands.first().copied());
                        let factory = id.and_then(|id| world.unit_commands[id as usize].controller);
                        match factory {
                            Some(ControllerFactory::Builder { .. }) => {
                                let builder = command
                                    .filter(|ai| ai.last_command == id)
                                    .and_then(|ai| ai.command_controller.as_ref()?.builder());
                                BuilderAI::needs_ground_field(builder, unit, definition, state)
                            }
                            Some(ControllerFactory::Ground | ControllerFactory::Hug | ControllerFactory::Suicide) => true,
                            _ => false,
                        }
                    }
                    _ => false,
                };
                needs_field.then(|| (unit.team, path_cost(definition.flowfield_path_type)))
            })
            .collect();
        {
            let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
            let building_solid = |building: &Building| world.resolve_block(&building.block).solid;
            let adapter = WorldPathAdapter {
                world,
                rules: &state.rules,
                status_damage: &status_damage,
                building_solid: &building_solid,
            };
            paths.refresh_core_targets(&adapter, state, &spawn_positions, now_ms, |building| {
                building_status(world, units, combat, building, state) == BlockStatus::NoInput
            });
            for (team, cost) in required {
                paths.ensure_core_field(
                    &adapter,
                    state,
                    &spawn_positions,
                    team,
                    cost,
                    now_ms,
                    |building| {
                        building_status(world, units, combat, building, state) == BlockStatus::NoInput
                    },
                );
            }
        }
        for group in &mut self.groups {
            group.poll_formation(|reference, from, to| {
                let unit = units.resolve_ref(world, reference, None);
                let grid = ControlPathGrid::for_unit(
                    world,
                    &state.rules,
                    &paths.pathfinder.tiles,
                    unit,
                    units.unit_type(unit.type_id),
                );
                grid.raycast_fast_avoid(
                    (World::to_tile(from.x), World::to_tile(from.y)),
                    (World::to_tile(to.x), World::to_tile(to.y)),
                )
            });
        }
    }
    fn create_state(
        unit: &Unit,
        definition: &UnitType,
        rules: &crate::game::Rules,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> ControllerState {
        let id = unit.id;
        let kind = &unit.controller;
        let mut controller = match kind {
            UnitControllerKind::Command => ControllerState::Command(command_ai::CommandAI::new(
                AIController::new(id, time, random),
                definition,
            )),
            UnitControllerKind::Ground => {
                ControllerState::Ground(GroundAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Flying) => {
                ControllerState::Flying(FlyingAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Boost) => {
                ControllerState::Boost(BoostAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Builder {
                always_flee,
                flee_range,
                only_assist,
            }) => ControllerState::Builder(BuilderAI::new(
                AIController::new(id, time, random),
                *always_flee,
                *flee_range,
                *only_assist,
            )),
            UnitControllerKind::Missile { .. } => {
                ControllerState::Missile(MissileAI::new(id, time))
            }
            UnitControllerKind::Factory(ControllerFactory::Hug) => {
                ControllerState::Hug(HugAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Suicide) => {
                ControllerState::Suicide(SuicideAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Logic(owner) => {
                let mut logic = LogicAI::new(AIController::new(id, time, random));
                logic.controller = owner.clone();
                ControllerState::Logic(logic)
            }
            UnitControllerKind::Factory(ControllerFactory::None) => {
                ControllerState::NoAI(NoAI::new(id))
            }
            UnitControllerKind::Factory(ControllerFactory::Repair) => {
                ControllerState::Repair(RepairAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Defender) => {
                ControllerState::Defender(DefenderAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::FlyingFollow) => {
                ControllerState::FlyingFollow(FlyingFollowAI::new(AIController::new(
                    id, time, random,
                )))
            }
            UnitControllerKind::Factory(ControllerFactory::Miner) => {
                ControllerState::Miner(MinerAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Assembler) => {
                ControllerState::Assembler(AssemblerAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Cargo) => {
                ControllerState::Cargo(CargoAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Ai => ControllerState::Base(AIController::new(id, time, random)),
            _ => unreachable!("controller list contains only implemented kinds"),
        };
        controller.bind_sync_unit(unit, definition, rules);
        controller
    }
    pub fn loaded_controller(
        unit: &mut Unit,
        definition: &UnitType,
        rules: &crate::game::Rules,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> Result<ControllerState, command_ai::CommandError> {
        unit.controller =
            crate::entities::units::unit_controller::assign_kind(definition, unit.team, rules);
        if !implemented(&unit.controller) {
            let UnitControllerKind::Factory(factory) = &unit.controller else {
                unreachable!()
            };
            return Err(command_ai::CommandError::ControllerUnavailable(*factory));
        }
        Ok(Self::create_state(unit, definition, rules, time, random))
    }
    fn take_update_controller(
        unit: &Unit,
        units: &mut UnitWorld,
        definition: &UnitType,
        world: &mut World,
        rules: &crate::game::Rules,
    ) -> (ControllerState, bool) {
        let (previous, retired) =
            if let Some(controller) = units.retired_controllers.remove(&unit.object_id) {
                (Some(*controller), true)
            } else if units
                .ai
                .controllers
                .get(&unit.id)
                .is_some_and(|controller| controller.bound_unit_object() == Some(unit.object_id))
            {
                (units.ai.controllers.remove(&unit.id), false)
            } else {
                // No controller belonging to this object: create the kind requested
                // by its own Unit state without taking another same-ID object's AI.
                (None, units.ai.controllers.contains_key(&unit.id))
            };
        let controller = match previous {
            Some(controller) if controller.matches_kind(&unit.controller) => controller,
            _ => Self::create_state(unit, definition, rules, world.time, &mut world.rng),
        };
        (controller, retired)
    }
    fn restore_update_controller(
        unit: &Unit,
        units: &mut UnitWorld,
        controller: ControllerState,
        retired: bool,
    ) {
        // A callback may replace this Unit's controller while the previous
        // controller is still running. Do not overwrite that explicit assignment.
        if units.retired_controllers.contains_key(&unit.object_id)
            || units
                .ai
                .controllers
                .get(&unit.id)
                .is_some_and(|current| current.bound_unit_object() == Some(unit.object_id))
        {
            return;
        }
        if retired || !unit.added || units.ai.controllers.contains_key(&unit.id) {
            units
                .retired_controllers
                .insert(unit.object_id, Box::new(controller));
        } else {
            units.ai.controllers.insert(unit.id, controller);
        }
    }
    /// Called at the UnitComp priority, after StatusComp and before WeaponsComp.
    pub fn update_one(
        unit: &mut Unit,
        units: &mut UnitWorld,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> std::io::Result<AiUpdate> {
        if !unit.is_valid() || unit.parent_segment.is_some() {
            return Ok(AiUpdate::Active);
        }
        if matches!(unit.controller, UnitControllerKind::Uninitialized) {
            panic!("Uninitialized unit controller updated before afterSync");
        }
        if !implemented(&unit.controller) {
            if let UnitControllerKind::Factory(factory) = &unit.controller {
                units.ai.errors.push((
                    unit.id,
                    command_ai::CommandError::ControllerUnavailable(*factory),
                ));
            }
            return Ok(AiUpdate::Active);
        }
        let id = unit.id;
        let definition_ref = units.unit_type_ref(unit.type_id);
        let definition = &*definition_ref;
        let (mut owned_controller, retired_controller) =
            Self::take_update_controller(unit, units, definition, world, &frame.state.rules);
        if matches!(
            owned_controller,
            ControllerState::Command(_)
                | ControllerState::Builder(_)
                | ControllerState::Miner(_)
                | ControllerState::Missile(_)
        ) {
            use command_ai::{CommandContext, CommandUpdate};
            let time = world.time;
            let mut host = command_runtime::CommandWorld {
                world,
                units,
                frame,
                combat,
                time,
                delta,
            };
            let result = match &mut owned_controller {
                ControllerState::Command(command) => command.update(unit, definition, &mut host),
                ControllerState::Missile(missile) => missile.update(unit, definition, &mut host),
                ControllerState::Builder(builder) => host
                    .update_builder(builder, unit, definition, None)
                    .map(|()| CommandUpdate::Active),
                ControllerState::Miner(miner) => {
                    let view = host.ai();
                    miner.base.update_visuals(unit, definition, &view);
                    miner.base.update_targeting(unit, definition, &view);
                    miner
                        .update_movement(unit, definition, &mut host, None)
                        .map(|()| CommandUpdate::Active)
                }
                _ => unreachable!(),
            };
            match result {
                Ok(CommandUpdate::EnteredPayload(building)) => {
                    return Ok(AiUpdate::EnterPayload {
                        building,
                        controller: Box::new(owned_controller),
                    });
                }
                Ok(CommandUpdate::MissileImpact) => {
                    Self::restore_update_controller(
                        unit,
                        units,
                        owned_controller,
                        retired_controller,
                    );
                    let reference = unit.unit_ref();
                    crate::entities::UnitCombatAccess::new(units).kill_ref(
                        world,
                        combat,
                        frame,
                        &reference,
                        Some(unit),
                    )?;
                    return Ok(AiUpdate::Active);
                }
                Ok(CommandUpdate::Active) => {}
                Err(error) => {
                    Self::restore_update_controller(
                        unit,
                        units,
                        owned_controller,
                        retired_controller,
                    );
                    return Err(std::io::Error::other(error));
                }
            }
            Self::restore_update_controller(unit, units, owned_controller, retired_controller);
            return Ok(AiUpdate::Active);
        }
        let controller = &mut owned_controller;
        let now_ms = simulation_time_ms(frame.state.tick);
        if let ControllerState::FlyingFollow(follow) = controller {
            follow.prepare_fallback(unit, frame.state, world.time, &mut world.rng);
        }
        let logic_path = if let ControllerState::Logic(logic) = controller {
            logic.requested_path(unit).map(|destination| {
                let grid = ControlPathGrid::for_unit(
                    world,
                    &frame.state.rules,
                    &frame.paths.pathfinder.tiles,
                    unit,
                    definition,
                );
                let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
                let building_solid =
                    |building: &Building| world.resolve_block(&building.block).solid;
                let adapter = WorldPathAdapter {
                    world,
                    rules: &frame.state.rules,
                    status_damage: &status_damage,
                    building_solid: &building_solid,
                };
                units.ai.control_pathfinder.get_path_position(
                    unit,
                    definition,
                    world,
                    &frame.state.rules,
                    &grid,
                    destination,
                    destination,
                    frame.state.update_id,
                    now_ms,
                    |x, y| adapter.dangerous(x, y),
                )
            })
        } else {
            None
        };
        let requested_avoidance = matches!(controller,ControllerState::Ground(ground) if ground.stuck_time >= (ground_ai::STUCK_RANGE*2.0/definition.speed).max(1.0));
        if requested_avoidance {
            units.ai.avoidance.get_avoidance();
        }
        macro_rules! view {
            () => {
                AiContext {
                    world: &*world,
                    units: &*units,
                    state: &*frame.state,
                    paths: &*frame.paths,
                    combat: &*combat,
                    fog: &*frame.fog,
                    spawns: frame.spawner.get_spawns(),
                    avoidance: if requested_avoidance {
                        units.ai.avoidance.visible_avoidance()
                    } else {
                        None
                    },
                    time: world.time,
                    delta,
                }
            };
        }
        macro_rules! unload {
            ($base:expr) => {
                if $base.should_unload_payload(unit, definition, &view!()) {
                    if let Err(error) =
                        units.drop_last_carried_payload(world, combat, unit, definition, frame)
                    {
                        units
                            .ai
                            .errors
                            .push((id, command_ai::CommandError::Operation(error.to_string())));
                    }
                }
            };
        }
        let mut reset_after_logic = false;
        let radius = match controller {
            ControllerState::Base(base) => {
                base.update_visuals(unit, definition, &view!());
                base.update_targeting(unit, definition, &view!());
                None
            }
            ControllerState::Ground(ground) => {
                ground.base.update_visuals(unit, definition, &view!());
                ground.base.update_targeting(unit, definition, &view!());
                ground.update_movement(unit, definition, &view!())
            }
            ControllerState::Flying(flying) => {
                flying.base.update_visuals(unit, definition, &view!());
                flying.update_targeting(unit, definition, &view!());
                unload!(flying.base);
                flying.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Boost(boost) => {
                boost.update_unit(unit, definition, &view!());
                None
            }
            ControllerState::Hug(hug) => {
                hug.base.update_visuals(unit, definition, &view!());
                hug.base.update_targeting(unit, definition, &view!());
                hug.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Suicide(suicide) => {
                suicide.update_unit(unit, definition, &view!());
                None
            }
            ControllerState::Logic(logic) => {
                logic.base.update_visuals(unit, definition, &view!());
                logic.update_targeting(unit, definition, &view!());
                if !logic.update_movement(unit, definition, &view!(), logic_path) {
                    reset_after_logic = true;
                }
                None
            }
            ControllerState::NoAI(controller) => {
                controller.update_unit();
                None
            }
            ControllerState::Command(_)
            | ControllerState::Builder(_)
            | ControllerState::Missile(_)
            | ControllerState::Miner(_) => {
                unreachable!("These controllers are dispatched through CommandWorld")
            }
            ControllerState::Repair(repair) => {
                repair.base.update_visuals(unit, definition, &view!());
                repair.update_targeting(unit, definition, &view!());
                repair.update_movement(unit, definition, &view!(), false);
                None
            }
            ControllerState::Cargo(cargo) => {
                cargo.base.update_visuals(unit, definition, &view!());
                cargo.base.update_targeting(unit, definition, &view!());
                let mut context = cargo_ai::CargoWorld {
                    world,
                    units,
                    combat,
                    frame,
                    delta,
                };
                if let Err(error) = cargo.update_movement(unit, definition, &mut context) {
                    Self::restore_update_controller(
                        unit,
                        units,
                        owned_controller,
                        retired_controller,
                    );
                    return Err(error);
                }
                None
            }
            ControllerState::Assembler(assembler) => {
                assembler.base.update_visuals(unit, definition, &view!());
                assembler.base.update_targeting(unit, definition, &view!());
                assembler.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Defender(defender) => {
                defender.base.update_visuals(unit, definition, &view!());
                defender.update_targeting(unit, definition, &view!());
                unload!(defender.base);
                defender.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::FlyingFollow(follow) => {
                if FlyingFollowAI::use_fallback(unit, frame.state) {
                    let fallback = follow.fallback.as_mut().unwrap();
                    fallback.base.update_visuals(unit, definition, &view!());
                    fallback.update_targeting(unit, definition, &view!());
                    unload!(fallback.base);
                    fallback.update_movement(unit, definition, &view!());
                } else {
                    follow.update_visuals(unit, definition, &view!());
                    follow.flying.update_targeting(unit, definition, &view!());
                    unload!(follow.flying.base);
                    follow.update_movement(unit, definition, &view!());
                }
                None
            }
        };
        if reset_after_logic {
            let previous_kind = unit.controller.clone();
            match Self::loaded_controller(
                unit,
                definition,
                &frame.state.rules,
                world.time,
                &mut world.rng,
            ) {
                Ok(controller) => owned_controller = controller,
                Err(error) => {
                    unit.controller = previous_kind;
                    Self::restore_update_controller(
                        unit,
                        units,
                        owned_controller,
                        retired_controller,
                    );
                    return Err(std::io::Error::other(error));
                }
            }
        }
        if let Some(radius) = radius {
            for reference in units.units_in_rect_with(
                world,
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
                let other = units.resolve_ref(world, &reference, Some(unit));
                if other.within(unit.x, unit.y, radius + other.hit_size / 2.0)
                    && Mathf::within(
                        other.x,
                        other.y,
                        unit.x,
                        unit.y,
                        radius + other.hit_size * 0.6,
                    )
                {
                    let (x, y) = (other.x, other.y);
                    let stuck_time = (ground_ai::STUCK_RANGE * 2.0
                        / units.unit_type(other.type_id).speed)
                        .max(1.0)
                        + 1.0;
                    let apply = |controller: &mut ControllerState| {
                        if let ControllerState::Ground(other_ai) = controller {
                            other_ai.stuck_x = x;
                            other_ai.stuck_y = y;
                            other_ai.stuck_time = stuck_time;
                        }
                    };
                    if let Some(controller) =
                        units.controller_ref_mut(world, &reference, Some(unit))
                    {
                        apply(controller);
                    }
                }
            }
        }
        Self::restore_update_controller(unit, units, owned_controller, retired_controller);
        Ok(AiUpdate::Active)
    }
    pub fn begin_avoidance(&mut self, world: &World, units: &UnitWorld, state: &GameState) {
        if self.avoidance.width != world.width() || self.avoidance.height != world.height() {
            self.avoidance.reset();
            self.avoidance.init(world.width(), world.height());
        }
        let avoidance_requests = state
            .teams
            .present
            .iter()
            .copied()
            .filter(|&team| {
                Team::get(team.into()).needs_flow_field(&state.rules, state.is_campaign())
            })
            .flat_map(|team| &state.teams.get(team).unwrap().units)
            .map(|reference| units.resolve_ref(world, reference, None))
            .filter(|unit| {
                let definition = units.unit_type(unit.type_id);
                unit.collision_layer(definition) == crate::asyncs::physics_process::LAYER_GROUND
            })
            .map(|unit| AvoidanceRequest {
                tile_x: unit.tile_x() as i16,
                tile_y: unit.tile_y() as i16,
                radius: unit.hit_size * 0.6 / 8.0 * 2.0,
                entity_id: unit.id as i32,
            });
        self.avoidance.begin(avoidance_requests);
        if self.avoidance.should_process() {
            self.avoidance.process();
        }
    }
    pub fn end_avoidance(&mut self) {
        self.avoidance.end();
    }
}
