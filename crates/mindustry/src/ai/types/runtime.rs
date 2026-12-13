// Source: core/src/mindustry/entities/comp/UnitComp.java (per-unit controller update ordering)
// Source: core/src/mindustry/entities/units/AIController.java
use super::*;

fn implemented(kind: UnitControllerKind) -> bool {
    matches!(
        kind,
        UnitControllerKind::Ai
            | UnitControllerKind::Ground
            | UnitControllerKind::Missile { .. }
            | UnitControllerKind::Logic(_)
            | UnitControllerKind::Command
            | UnitControllerKind::Factory(
                ControllerFactory::Flying
                    | ControllerFactory::Hug
                    | ControllerFactory::Suicide
                    | ControllerFactory::None
                    | ControllerFactory::Repair
                    | ControllerFactory::Defender
                    | ControllerFactory::FlyingFollow
                    | ControllerFactory::Miner
                    | ControllerFactory::Assembler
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
            controller.set_unit(unit.id);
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
        if let Some(mut old) = self.controllers.remove(&unit.id) {
            old.removed();
        }
        let controller = Self::loaded_controller(unit, definition, rules, time, random)?;
        self.controllers.insert(unit.id, controller);
        Ok(())
    }
    /// Updates shared request queues and publishes completed formation work, without advancing a unit.
    pub fn prepare_frame(
        &mut self,
        world: &mut World,
        units: &UnitWorld,
        state: &GameState,
        paths: &mut WorldPathfinder,
        _delta: f32,
    ) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        self.control_pathfinder.update_world(
            world,
            units,
            state,
            &paths.pathfinder.tiles,
            now_ms,
            Some(Duration::from_millis(12)),
        );
        self.controllers
            .retain(|id, _| units.units.contains_key(id));
        if self.avoidance.width != world.width() || self.avoidance.height != world.height() {
            self.avoidance.reset();
            self.avoidance.init(world.width(), world.height());
        }
        let spawns: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| tile.overlay == crate::content::Blocks::SPAWN)
            .map(|tile| Vec2::new(tile.worldx(), tile.worldy()))
            .collect();
        let spawn_positions: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| tile.overlay == crate::content::Blocks::SPAWN)
            .map(|tile| tile.x as i32 + tile.y as i32 * world.width())
            .collect();
        let ids: Vec<_> = units
            .units
            .values()
            .filter(|unit| {
                unit.is_valid() && unit.parent_segment.is_none() && implemented(unit.controller)
            })
            .map(|unit| unit.id)
            .collect();
        let required: BTreeSet<_> = ids
        .iter()
        .filter_map(|id| {
            let unit = &units.units[id];
            (matches!(unit.controller, UnitControllerKind::Ground|UnitControllerKind::Factory(ControllerFactory::Hug|ControllerFactory::Suicide)) ||
                matches!(self.controllers.get(id),Some(ControllerState::Logic(logic)) if logic.control==crate::logic::LUnitControl::AutoPathfind&&!unit.is_flying())).then_some((
                unit.team,
                path_cost(units.unit_type(unit.type_id).flowfield_path_type),
            ))
        })
        .collect();
        {
            let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
            let building_solid = |building: &Building| world.block(building.block).solid;
            let adapter = WorldPathAdapter {
                world,
                rules: &state.rules,
                status_damage: &status_damage,
                building_solid: &building_solid,
            };
            paths
                .pathfinder
                .refresh_targets(now_ms, |team, cost, _field_type| {
                    let field = self
                        .target_fields
                        .entry((team, cost))
                        .or_insert_with(|| EnemyCoreField::new(team as i32 * 6 + cost as i32));
                    adapter.core_targets(field, team, state, &spawn_positions, |building| {
                        building_status(world, building, state.tick) == BlockStatus::NoInput
                    })
                });
            for (team, cost) in required {
                let field = self
                    .target_fields
                    .entry((team, cost))
                    .or_insert_with(|| EnemyCoreField::new(team as i32 * 6 + cost as i32));
                let targets =
                    adapter.core_targets(field, team, state, &spawn_positions, |building| {
                        building_status(world, building, state.tick) == BlockStatus::NoInput
                    });
                paths.pathfinder.get_field(
                    team,
                    cost,
                    crate::ai::pathfinder::FIELD_CORE,
                    targets,
                    now_ms,
                );
            }
        }
        self.frame_spawns = spawns;
        for group in &mut self.groups {
            group.poll_formation(|id, from, to| {
                let unit = &units.units[&id];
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
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> ControllerState {
        let id = unit.id;
        let kind = unit.controller;
        match kind {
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
                logic.controller = owner;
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
            UnitControllerKind::Ai => ControllerState::Base(AIController::new(id, time, random)),
            _ => unreachable!("controller list contains only implemented kinds"),
        }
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
        if !implemented(unit.controller) {
            let UnitControllerKind::Factory(factory) = unit.controller else {
                unreachable!()
            };
            return Err(command_ai::CommandError::ControllerUnavailable(factory));
        }
        Ok(Self::create_state(unit, definition, time, random))
    }
    fn ensure_controller(&mut self, unit: &Unit, definition: &UnitType, world: &mut World) {
        if !self
            .controllers
            .get(&unit.id)
            .is_some_and(|controller| controller.matches_kind(unit.controller))
        {
            let controller = Self::create_state(unit, definition, world.time, &mut world.rng);
            self.controllers.insert(unit.id, controller);
        }
    }
    /// Called at the UnitComp priority, after StatusComp and before WeaponsComp.
    pub fn update_one(
        &mut self,
        unit: &mut Unit,
        units: &mut UnitWorld,
        world: &mut World,
        combat: &CombatWorld,
        state: &GameState,
        paths: &WorldPathfinder,
        fog: &FogControl,
        build_environment: &crate::world::build::BuildEnvironment<'_>,
        delta: f32,
    ) -> AiUpdate {
        if !unit.is_valid() || unit.parent_segment.is_some() || !implemented(unit.controller) {
            return AiUpdate::Active;
        }
        let id = unit.id;
        let definition_ref = units.unit_type_ref(unit.type_id);
        let definition = &*definition_ref;
        self.ensure_controller(unit, definition, world);
        let mut owned_controller = self.controllers.remove(&id).unwrap();
        if let ControllerState::Command(command) = &mut owned_controller {
            let time = world.time;
            let mut host = command_runtime::CommandWorld {
                world,
                units,
                state,
                paths,
                control: &mut self.control_pathfinder,
                groups: &mut self.groups,
                controllers: &mut self.controllers,
                combat,
                fog,
                spawns: &self.frame_spawns,
                avoidance: None,
                time,
                delta,
                build_environment,
            };
            match command.update(unit, definition, &mut host) {
                Ok(command_ai::CommandUpdate::EnteredPayload(building)) => {
                    return AiUpdate::EnterPayload {
                        building,
                        controller: Box::new(owned_controller),
                    };
                }
                Ok(command_ai::CommandUpdate::Active) => {}
                Err(error) => self.errors.push((id, error)),
            }
            self.controllers.insert(id, owned_controller);
            return AiUpdate::Active;
        }
        let controller = &mut owned_controller;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        if let ControllerState::FlyingFollow(follow) = controller {
            follow.prepare_fallback(unit, state, world.time, &mut world.rng);
        }
        let logic_path = if let ControllerState::Logic(logic) = controller {
            logic.requested_path(unit).map(|destination| {
                let grid = ControlPathGrid::for_unit(
                    world,
                    &state.rules,
                    &paths.pathfinder.tiles,
                    unit,
                    definition,
                );
                let status_damage = |id: ContentId| units.status_effects[id as usize].damage;
                let building_solid = |building: &Building| world.block(building.block).solid;
                let adapter = WorldPathAdapter {
                    world,
                    rules: &state.rules,
                    status_damage: &status_damage,
                    building_solid: &building_solid,
                };
                self.control_pathfinder.get_path_position(
                    unit,
                    definition,
                    world,
                    &state.rules,
                    &grid,
                    destination,
                    destination,
                    state.update_id,
                    now_ms,
                    |x, y| adapter.dangerous(x, y),
                )
            })
        } else {
            None
        };
        let requested_avoidance = matches!(controller,ControllerState::Ground(ground) if ground.stuck_time >= (ground_ai::STUCK_RANGE*2.0/definition.speed).max(1.0));
        let avoidance = if requested_avoidance {
            self.avoidance.get_avoidance()
        } else {
            None
        };
        macro_rules! view {
            () => {
                AiContext {
                    world: &*world,
                    units: &*units,
                    state,
                    paths,
                    combat,
                    fog,
                    spawns: &self.frame_spawns,
                    avoidance,
                    time: world.time,
                    delta,
                }
            };
        }
        macro_rules! unload {
            ($base:expr) => {
                if $base.should_unload_payload(unit, definition, &view!()) {
                    if let Err(error) = units.drop_last_carried_payload(
                        world,
                        unit,
                        definition,
                        &mut self.controllers,
                        build_environment,
                    ) {
                        self.errors.push((
                            id,
                            command_ai::CommandError::PayloadRuntimeUnavailable(error.block()),
                        ));
                    }
                }
            };
        }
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
            ControllerState::Missile(missile) => {
                missile.base.update_visuals(unit, definition, &view!());
                missile.update_targeting(unit, definition, &view!());
                unload!(missile.base);
                missile.update_movement(unit, definition, &view!());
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
                    unit.controller = crate::entities::units::unit_controller::assign_kind(
                        definition,
                        unit.team,
                        &state.rules,
                    );
                }
                None
            }
            ControllerState::NoAI(controller) => {
                controller.update_unit();
                None
            }
            ControllerState::Command(_) => {
                unreachable!("Command controllers are dispatched through CommandWorld")
            }
            ControllerState::Repair(repair) => {
                repair.base.update_visuals(unit, definition, &view!());
                repair.update_targeting(unit, definition, &view!());
                repair.update_movement(unit, definition, &view!(), false);
                None
            }
            ControllerState::Miner(miner) => {
                miner.base.update_visuals(unit, definition, &view!());
                miner.base.update_targeting(unit, definition, &view!());
                if let Some(transfer) = miner.update_movement(unit, definition, &view!(), None) {
                    units.mining.transfer_to_building(
                        unit,
                        world,
                        transfer.item,
                        transfer.amount,
                        transfer.x,
                        transfer.y,
                        transfer.building,
                    );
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
                if FlyingFollowAI::use_fallback(unit, state) {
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
        if let Some(radius) = radius {
            for other in units.units.values() {
                if other.team == unit.team
                    && Mathf::within(
                        other.x,
                        other.y,
                        unit.x,
                        unit.y,
                        radius + other.hit_size * 0.6,
                    )
                {
                    if let Some(ControllerState::Ground(other_ai)) =
                        self.controllers.get_mut(&other.id)
                    {
                        other_ai.stuck_x = other.x;
                        other_ai.stuck_y = other.y;
                        other_ai.stuck_time = (ground_ai::STUCK_RANGE * 2.0
                            / units.unit_type(other.type_id).speed)
                            .max(1.0)
                            + 1.0;
                    }
                }
            }
        }
        self.controllers.insert(id, owned_controller);
        AiUpdate::Active
    }
    pub fn finish_frame(&mut self, units: &UnitWorld, state: &GameState) {
        let avoidance_requests = units
            .units
            .values()
            .filter(|unit| {
                let definition = units.unit_type(unit.type_id);
                Team::get(unit.team.into()).needs_flow_field(&state.rules, state.is_campaign())
                    && unit.collision_layer(definition)
                        == crate::asyncs::physics_process::LAYER_GROUND
            })
            .map(|unit| AvoidanceRequest {
                tile_x: unit.tile_x() as i16,
                tile_y: unit.tile_y() as i16,
                radius: unit.hit_size * 0.6 / 8.0 * 2.0,
                entity_id: unit.id as i32,
            });
        self.avoidance.begin(avoidance_requests);
        self.avoidance.process();
    }
}
