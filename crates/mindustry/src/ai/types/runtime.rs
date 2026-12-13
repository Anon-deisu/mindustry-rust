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
                ControllerFactory::Builder { .. }
                    | ControllerFactory::Flying
                    | ControllerFactory::Boost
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
        } else if matches!(unit.controller, UnitControllerKind::Uninitialized) {
            // UnitComp.setType creates a missing controller before the
            // afterRead keepState check, including its constructor timers.
            let controller =
                Self::loaded_controller(unit, definition, rules, world.time, &mut world.rng)?;
            self.controllers.insert(unit.id, controller);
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
        let spawn = world.block_ref(crate::content::Blocks::SPAWN);
        let spawns: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| tile.overlay == spawn)
            .map(|tile| Vec2::new(tile.worldx(), tile.worldy()))
            .collect();
        let spawn_positions: Vec<_> = world
            .tiles
            .iter()
            .filter(|tile| tile.overlay == spawn)
            .map(|tile| tile.x as i32 + tile.y as i32 * world.width())
            .collect();
        let references: Vec<_> = units.unit_group.copy()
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
            let controller = units.retired_controllers.get(&unit.object_id).map(Box::as_ref)
                .or_else(|| self.controllers.get(&unit.id)
                    .filter(|controller| controller.bound_unit_object() == Some(unit.object_id)));
            let definition = units.resolve_unit_type(unit.type_ref());
            let builder = matches!(unit.controller, UnitControllerKind::Factory(ControllerFactory::Builder { .. }))
                || matches!(controller, Some(ControllerState::Command(command)) if
                    matches!(command.command.and_then(|id| world.unit_commands[id as usize].controller),
                        Some(ControllerFactory::Builder { .. })));
            let builder_ground = builder
                && BuilderAI::use_fallback(unit, state)
                && BuilderAI::fallback_kind(unit, definition, state) == builder_ai::BuilderFallbackKind::Ground;
            (builder_ground
                || matches!(unit.controller, UnitControllerKind::Ground|UnitControllerKind::Factory(ControllerFactory::Hug|ControllerFactory::Suicide))
                || matches!(controller,Some(ControllerState::Logic(logic)) if logic.control==crate::logic::LUnitControl::AutoPathfind&&!unit.is_flying())).then_some((
                unit.team,
                path_cost(definition.flowfield_path_type),
            ))
        })
        .collect();
        {
            let status_damage = |reference: &crate::type_::StatusEffectRef| units.status_effects.resolve(reference).damage;
            let building_solid = |building: &Building| world.resolve_block(&building.block).solid;
            let adapter = WorldPathAdapter {
                world,
                rules: &state.rules,
                status_damage: &status_damage,
                building_solid: &building_solid,
            };
            paths.refresh_core_targets(&adapter, state, &spawn_positions, now_ms, |building| {
                building_status(world, units, building, state) == BlockStatus::NoInput
            });
            for (team, cost) in required {
                paths.ensure_core_field(
                    &adapter,
                    state,
                    &spawn_positions,
                    team,
                    cost,
                    now_ms,
                    |building| building_status(world, units, building, state) == BlockStatus::NoInput,
                );
            }
        }
        self.frame_spawns = spawns;
        for group in &mut self.groups {
            group.poll_formation(|reference, from, to| {
                let unit = units.resolve_ref(world, reference, None);
                let grid = ControlPathGrid::for_unit(
                    world,
                    &state.rules.borrow(),
                    &paths.pathfinder.tiles,
                    unit,
                    units.unit_types.resolve(unit.type_ref()),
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
            UnitControllerKind::Factory(ControllerFactory::Builder { always_flee, flee_range, only_assist }) => {
                ControllerState::Builder(BuilderAI::new(
                    AIController::new(id, time, random), *always_flee, *flee_range, *only_assist,
                ))
            }
            UnitControllerKind::Command => ControllerState::Command(
                command_ai::CommandAI::new_uninitialized(AIController::new(id, time, random)),
            ),
            UnitControllerKind::Ground => {
                ControllerState::Ground(GroundAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Flying) => {
                ControllerState::Flying(FlyingAI::new(AIController::new(id, time, random)))
            }
            UnitControllerKind::Factory(ControllerFactory::Boost) => {
                ControllerState::Boost(BoostAI::new(AIController::new(id, time, random)))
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
        world: &mut World,
        rules: &crate::game::Rules,
    ) -> (ControllerState, bool) {
        let (previous, retired) = if let Some(controller) = units.retired_controllers.remove(&unit.object_id) {
            (Some(*controller), true)
        } else if units.ai.controllers.get(&unit.id)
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
            _ => Self::create_state(unit, units.unit_types.resolve(unit.type_ref()), rules, world.time, &mut world.rng),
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
            || units.ai.controllers.get(&unit.id)
                .is_some_and(|current| current.bound_unit_object() == Some(unit.object_id))
        {
            return;
        }
        if retired || !unit.added || units.ai.controllers.contains_key(&unit.id) {
            units.retired_controllers.insert(unit.object_id, Box::new(controller));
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
        let (mut owned_controller, retired_controller) =
            Self::take_update_controller(unit, units, world, &frame.state.rules.borrow());
        if let ControllerState::Command(command) = &mut owned_controller {
            let time = world.time;
            let mut host = command_runtime::CommandWorld {
                world,
                units,
                frame,
                combat,
                time,
                delta,
            };
            match command.update(unit, &mut host) {
                Ok(command_ai::CommandUpdate::EnteredPayload(building)) => {
                    return Ok(AiUpdate::EnterPayload {
                        building,
                        controller: Box::new(owned_controller),
                    });
                }
                Ok(command_ai::CommandUpdate::Active) => {}
                Err(error) => {
                    Self::restore_update_controller(unit, units, owned_controller, retired_controller);
                    return Err(std::io::Error::other(error));
                }
            }
            Self::restore_update_controller(unit, units, owned_controller, retired_controller);
            return Ok(AiUpdate::Active);
        }
        if let ControllerState::Builder(builder) = &mut owned_controller {
            let time = world.time;
            let mut host = command_runtime::CommandWorld {
                world, units, frame, combat, time, delta,
            };
            // A direct BuilderAI has no CommandAI stances: hasStance is false,
            // and BuilderAI.shouldFire is true. The controller identity stays Builder.
            let result = host.update_builder_controller(builder, unit, false, true);
            Self::restore_update_controller(unit, units, owned_controller, retired_controller);
            result.map_err(std::io::Error::other)?;
            return Ok(AiUpdate::Active);
        }
        let controller = &mut owned_controller;
        if let ControllerState::FlyingFollow(follow) = controller {
            follow.prepare_fallback(unit, frame.state, world.time, &mut world.rng);
        }
        let requested_avoidance = matches!(controller,ControllerState::Ground(ground) if ground.stuck_time >= (ground_ai::STUCK_RANGE*2.0/units.unit_types.resolve(unit.type_ref()).speed).max(1.0));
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
                    spawns: &units.ai.frame_spawns,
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
                if $base.should_unload_payload(unit, units.unit_types.resolve(unit.type_ref()), &view!()) {
                    if let Err(error) =
                        units.drop_last_carried_payload(world, combat, unit, frame)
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
                let definition = units.unit_types.resolve(unit.type_ref());
                base.update_visuals(unit, definition, &view!());
                base.update_targeting(unit, definition, &view!());
                None
            }
            ControllerState::Ground(ground) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                ground.base.update_visuals(unit, definition, &view!());
                ground.base.update_targeting(unit, definition, &view!());
                ground.update_movement(unit, definition, &view!())
            }
            ControllerState::Flying(flying) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                flying.base.update_visuals(unit, definition, &view!());
                flying.update_targeting(unit, definition, &view!());
                unload!(flying.base);
                let definition = units.unit_types.resolve(unit.type_ref());
                flying.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Boost(boost) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                boost.update_unit(unit, definition, &view!());
                None
            }
            ControllerState::Missile(missile) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                missile.base.update_visuals(unit, definition, &view!());
                missile.update_targeting(unit, definition, &view!());
                unload!(missile.base);
                let definition = units.unit_types.resolve(unit.type_ref());
                if missile.update_movement(unit, definition, &view!()) {
                    let reference = unit.unit_ref();
                    if let Err(error) =
                        crate::entities::unit_combat_access::UnitCombatAccess::new(units)
                            .kill_ref(world, combat, frame, &reference, Some(&mut *unit))
                    {
                        Self::restore_update_controller(
                            unit, units, owned_controller, retired_controller,
                        );
                        return Err(error);
                    }
                }
                None
            }
            ControllerState::Hug(hug) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                hug.base.update_visuals(unit, definition, &view!());
                hug.base.update_targeting(unit, definition, &view!());
                hug.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Suicide(suicide) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                suicide.update_unit(unit, definition, &view!());
                None
            }
            ControllerState::Logic(logic) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                logic.base.update_visuals(unit, definition, &view!());
                logic.update_targeting(unit, definition, &view!());
                if logic.begin_movement(unit, &view!()) {
                    let path = logic.requested_path(unit).map(|destination| {
                        let grid = ControlPathGrid::for_unit(
                            world,
                            &frame.state.rules.borrow(),
                            &frame.paths.pathfinder.tiles,
                            unit,
                            definition,
                        );
                        let status_damage = |reference: &crate::type_::StatusEffectRef| {
                            units.status_effects.resolve(reference).damage
                        };
                        let building_solid = |building: &Building| world.resolve_block(&building.block).solid;
                        let adapter = WorldPathAdapter {
                            world,
                            rules: &frame.state.rules,
                            status_damage: &status_damage,
                            building_solid: &building_solid,
                        };
                        let now_ms = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap()
                            .as_millis() as u64;
                        units.ai.control_pathfinder.get_path_position(
                            unit,
                            definition,
                            world,
                            &frame.state.rules.borrow(),
                            &grid,
                            destination,
                            destination,
                            frame.state.update_id,
                            now_ms,
                            |x, y| adapter.dangerous(x, y),
                        )
                    });
                    logic.apply_movement(unit, definition, &view!(), path);
                } else {
                    reset_after_logic = true;
                }
                None
            }
            ControllerState::NoAI(controller) => {
                controller.update_unit();
                None
            }
            ControllerState::Command(_) | ControllerState::Builder(_) => {
                unreachable!("Command and Builder controllers are dispatched through CommandWorld")
            }
            ControllerState::Repair(repair) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                repair.base.update_visuals(unit, definition, &view!());
                repair.update_targeting(unit, definition, &view!());
                repair.update_movement(unit, definition, &view!(), false);
                None
            }
            ControllerState::Miner(miner) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                miner.base.update_visuals(unit, definition, &view!());
                miner.base.update_targeting(unit, definition, &view!());
                if let Some(transfer) = miner.update_movement(unit, definition, &view!(), None) {
                    if let Err(error) = crate::net::item_transfer_calls::transfer_item_to(
                        world,
                        units,
                        combat,
                        frame,
                        unit,
                        transfer.item,
                        transfer.amount,
                        transfer.x,
                        transfer.y,
                        &transfer.building,
                    ) {
                        Self::restore_update_controller(unit, units, owned_controller, retired_controller);
                        return Err(error);
                    }
                    miner.finish_transfer(unit, &transfer.building, &view!());
                }
                None
            }
            ControllerState::Cargo(cargo) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                cargo.base.update_visuals(unit, definition, &view!());
                cargo.base.update_targeting(unit, definition, &view!());
                let mut context = cargo_ai::CargoWorld { world, units, combat, frame, delta };
                if let Err(error) = cargo.update_movement(unit, &mut context) {
                    Self::restore_update_controller(unit, units, owned_controller, retired_controller);
                    return Err(error);
                }
                None
            }
            ControllerState::Assembler(assembler) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                assembler.base.update_visuals(unit, definition, &view!());
                assembler.base.update_targeting(unit, definition, &view!());
                assembler.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::Defender(defender) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                defender.base.update_visuals(unit, definition, &view!());
                defender.update_targeting(unit, definition, &view!());
                unload!(defender.base);
                let definition = units.unit_types.resolve(unit.type_ref());
                defender.update_movement(unit, definition, &view!());
                None
            }
            ControllerState::FlyingFollow(follow) => {
                let definition = units.unit_types.resolve(unit.type_ref());
                if FlyingFollowAI::use_fallback(unit, frame.state) {
                    let fallback = follow.fallback.as_mut().unwrap();
                    fallback.base.update_visuals(unit, definition, &view!());
                    fallback.update_targeting(unit, definition, &view!());
                    unload!(fallback.base);
                    let definition = units.unit_types.resolve(unit.type_ref());
                    fallback.update_movement(unit, definition, &view!());
                } else {
                    follow.update_visuals(unit, definition, &view!());
                    follow.flying.update_targeting(unit, definition, &view!());
                    unload!(follow.flying.base);
                    let definition = units.unit_types.resolve(unit.type_ref());
                    follow.update_movement(unit, definition, &view!());
                }
                None
            }
        };
        if reset_after_logic {
            let definition = units.unit_types.resolve(unit.type_ref());
            let previous_kind = unit.controller.clone();
            match Self::loaded_controller(
                unit,
                definition,
                &frame.state.rules.borrow(),
                world.time,
                &mut world.rng,
            ) {
                Ok(controller) => owned_controller = controller,
                Err(error) => {
                    unit.controller = previous_kind;
                    Self::restore_update_controller(unit, units, owned_controller, retired_controller);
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
                        / units.unit_types.resolve(other.type_ref()).speed)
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
                Team::get(team.into()).needs_flow_field(&state.rules.borrow(), state.is_campaign())
            })
            .flat_map(|team| &state.teams.get(team).unwrap().units)
            .map(|reference| units.resolve_ref(world, reference, None))
            .filter(|unit| {
                let definition = units.unit_types.resolve(unit.type_ref());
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
