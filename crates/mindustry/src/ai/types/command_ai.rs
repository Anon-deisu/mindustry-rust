// Source: core/src/mindustry/ai/types/CommandAI.java
use super::{AiContext, command_target::CommandTarget};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    ai::{
        unit_command::UnitCommand,
        unit_stance::{StanceBits, UnitStance, UnitStances},
    },
    arc::math::{Angles, Mathf, Rect, Vec2},
    core::World,
    entities::{
        comp::unit_comp::Unit,
        units::{
            ai_controller::{AIController, AITargeting},
            unit_controller::UnitController,
            weapon_mount::WeaponTargetRef,
        },
    },
    game::{Rules, Team, Teams},
    type_::{ControllerFactory, UnitEntityKind, UnitType},
    world::{Building, edges, meta::BuildVisibility},
};

pub const MAX_COMMAND_QUEUE_SIZE: usize = 50;
pub const AVOID_INTERVAL: f32 = 10.0;

#[derive(Clone, Debug, PartialEq)]
pub enum CommandPosition {
    Position(Vec2),
    Target(CommandTarget),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransferState {
    #[default]
    None,
    Load,
    Unload,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandPathResult {
    pub unreachable: bool,
    pub move_unit: bool,
    pub destination: Vec2,
    pub next: Option<(i32, i32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    ControllerUnavailable(ControllerFactory),
    PayloadRuntimeUnavailable(ContentId),
    Payload(crate::world::blocks::payloads::PayloadRuntimeError),
    Operation(String),
}
impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Operation(error) => f.write_str(error),
            Self::Payload(error) => std::fmt::Display::fmt(error, f),
            Self::PayloadRuntimeUnavailable(block) => {
                write!(f, "Payload runtime for block {block} is not implemented")
            }
            Self::ControllerUnavailable(factory) => {
                write!(f, "Controller {factory:?} has no runtime implementation")
            }
        }
    }
}
impl std::error::Error for CommandError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandUpdate {
    Active,
    EnteredPayload(crate::world::BuildingRef),
}

/// An update that calls back into its owning CommandAI without moving either
/// controller out of the owner's live command-controller slot.
pub type CommandOwnerUpdate = fn(
    &mut CommandAI,
    &mut Unit,
    &UnitType,
    &mut dyn CommandContext,
) -> Result<CommandUpdate, CommandError>;

/// A command owns the same concrete controller state used by standalone units.
pub trait CommandBehavior {
    fn unit(&self) -> Option<EntityId>;
    fn set_unit(&mut self, unit: EntityId);
    fn owner_update(&self) -> Option<CommandOwnerUpdate>;
    fn update(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
        stances: &StanceBits,
    ) -> Result<CommandUpdate, CommandError>;
    fn stance_changed(&mut self, _stances: &StanceBits) {}
    fn command_position(&mut self, _position: Vec2) {}
    fn command_target(&mut self, _target: CommandTarget) {}
    fn visit_target_refs(&self, visitor: &mut dyn FnMut(&WeaponTargetRef));
    fn visit_building_refs(&self, visitor: &mut dyn FnMut(&crate::world::BuildingRef));
    fn visit_unit_refs(&self, visitor: &mut dyn FnMut(&crate::entities::UnitRef));
    fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef));
    fn visit_block_plan_refs(&self, visitor: &mut dyn FnMut(&crate::game::teams::BlockPlanRef));
}

/// Concrete world operations are provided by the canonical runtime. This trait
/// has no substitute pathfinding, pickup, payload-transfer, or controller behavior.
pub trait CommandContext {
    fn ai(&self) -> AiContext<'_>;
    fn kill_unit(&mut self, unit: &mut Unit, definition: &UnitType);
    fn commands(&self) -> &[UnitCommand];
    fn stances(&self) -> &UnitStances;
    fn network_client(&self) -> bool;
    fn create_controller(
        &mut self,
        factory: ControllerFactory,
        unit: &Unit,
    ) -> Result<Box<dyn CommandBehavior>, CommandError>;
    fn update_builder(
        &mut self,
        controller: &mut super::builder_ai::BuilderAI,
        unit: &mut Unit,
        definition: &UnitType,
        stances: &StanceBits,
    ) -> Result<(), CommandError>;
    fn path_position(
        &mut self,
        unit: &Unit,
        definition: &UnitType,
        destination: Vec2,
        main_destination: Vec2,
    ) -> CommandPathResult;
    fn is_near_obstacle(&self, unit: &Unit, other: &Unit) -> bool;
    fn is_path_impassable(&self, unit: &Unit, definition: &UnitType, x: i32, y: i32) -> bool;
    fn peer_target_position(&self, unit: &crate::entities::unit_ref::UnitRef) -> Option<Vec2>;
    fn formation_offset(&self, group: usize, index: usize) -> Option<Vec2>;
    fn update_group_raycast(&mut self, unit: &Unit, group: usize, index: usize, destination: Vec2);
    fn attack_target_position(&self, target: &CommandTarget, unit: &Unit) -> Vec2;
    fn can_pickup_unit(
        &self,
        carrier: &Unit,
        definition: &UnitType,
        target: &crate::entities::UnitRef,
    ) -> bool;
    fn pickup_unit(
        &mut self,
        carrier: &mut Unit,
        definition: &UnitType,
        target: &crate::entities::UnitRef,
    ) -> Result<(), CommandError>;
    fn can_pickup_build_payload(
        &self,
        carrier: &Unit,
        definition: &UnitType,
        building: EntityId,
    ) -> Result<bool, CommandError>;
    fn can_pickup_building(
        &self,
        carrier: &Unit,
        definition: &UnitType,
        building: EntityId,
    ) -> Result<bool, CommandError>;
    fn pickup_build_payload(
        &mut self,
        carrier: &mut Unit,
        definition: &UnitType,
        building: EntityId,
        whole_building: bool,
    ) -> Result<(), CommandError>;
    fn drop_payload(
        &mut self,
        carrier: &mut Unit,
        definition: &UnitType,
    ) -> Result<(), CommandError>;
    fn can_enter_payload(
        &mut self,
        unit: &mut Unit,
        building: &crate::world::BuildingRef,
    ) -> Result<Option<crate::world::BuildingRef>, CommandError>;
    fn ground_stuck(&mut self, unit: &Unit, radius: f32);
    fn transfer_mined_items(
        &mut self,
        unit: &mut Unit,
        transfer: super::miner_ai::MinerTransfer,
    ) -> Result<(), CommandError>;
}

pub struct CommandAI {
    pub base: AIController,
    pub command_queue: Vec<CommandPosition>,
    pub target_pos: Option<Vec2>,
    pub target_build: Option<crate::world::BuildingRef>,
    pub attack_target: Option<CommandTarget>,
    pub group: Option<usize>,
    pub group_index: usize,
    pub unreachable_buildings: Vec<TilePosition>,
    pub read_attack_target: i32,
    pub stop_at_target: bool,
    pub stop_when_in_range: bool,
    pub last_target_pos: Option<Vec2>,
    pub blocking_unit: bool,
    pub time_spent_blocked: f32,
    pub payload_pickup_cooldown: f32,
    pub transfer_state: TransferState,
    pub command: Option<ContentId>,
    pub stances: StanceBits,
    pub command_controller: Option<Box<dyn CommandBehavior>>,
    pub last_command: Option<ContentId>,
}
impl CommandAI {
    pub fn new(base: AIController, definition: &UnitType) -> Self {
        let unit = base.unit_id;
        let bound_object = base.bound_object;
        let mut value = Self::new_uninitialized(base);
        value.base.unit_id = unit;
        value.base.bound_object = bound_object;
        value.init(definition);
        value
    }
    pub fn new_uninitialized(mut base: AIController) -> Self {
        base.unit_id = None;
        base.bound_object = None;
        Self {
            base,
            command_queue: Vec::with_capacity(5),
            target_pos: None,
            target_build: None,
            attack_target: None,
            group: None,
            group_index: 0,
            unreachable_buildings: Vec::with_capacity(8),
            read_attack_target: -1,
            stop_at_target: false,
            stop_when_in_range: false,
            last_target_pos: None,
            blocking_unit: false,
            time_spent_blocked: 0.0,
            payload_pickup_cooldown: 0.0,
            transfer_state: TransferState::None,
            command: None,
            stances: StanceBits::default(),
            command_controller: None,
            last_command: None,
        }
    }
    pub fn current_command(&self) -> ContentId {
        self.command.unwrap_or(UnitCommand::MOVE)
    }
    pub fn init(&mut self, definition: &UnitType) {
        if self.command.is_none() {
            self.command = definition
                .default_command
                .or_else(|| definition.commands.first().copied())
                .or(Some(UnitCommand::MOVE));
        }
    }
    pub fn command(&mut self, command: ContentId, unit: &mut Unit, definition: &UnitType) {
        if definition.commands.contains(&command) {
            unit.mine_tile = None;
            unit.clear_building();
            self.command = Some(command);
        }
    }
    pub fn has_stance(&self, stance: Option<ContentId>) -> bool {
        stance.is_some_and(|id| self.stances.get(id))
    }
    pub fn set_stance_enabled(&mut self, stance: &UnitStance, enabled: bool) {
        if enabled {
            self.set_stance(stance);
        } else {
            self.disable_stance(stance.id);
        }
    }
    pub fn set_stance(&mut self, stance: &UnitStance) {
        if stance.id == UnitStance::STOP {
            return;
        }
        self.stances.and_not(&stance.incompatible_stance_bits);
        self.stances.set(stance.id);
        self.stance_changed();
    }
    pub fn disable_stance(&mut self, stance: ContentId) {
        self.stances.clear(stance);
        self.stance_changed();
    }
    pub fn stance_changed(&mut self) {
        if let Some(controller) = &mut self.command_controller {
            controller.stance_changed(&self.stances);
        }
    }
    pub fn should_boost(&self) -> bool {
        self.stances.get(UnitStance::BOOST) || self.command == Some(UnitCommand::ENTER_PAYLOAD)
    }
    pub fn should_fire(&self) -> bool {
        !self.stances.get(UnitStance::HOLD_FIRE)
    }
    pub fn has_command(&self) -> bool {
        self.target_pos.is_some()
    }
    pub fn keep_state(&self) -> bool {
        true
    }
    pub fn is_attacking(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> bool {
        self.base
            .target
            .as_ref().map(|reference| context.target_with_detached(reference, Some(unit)))
            .is_some_and(|target| {
                unit.within(
                    target.position.x,
                    target.position.y,
                    definition.max_range + 10.0,
                )
            })
    }
    pub fn clear_commands(&mut self) {
        self.command_queue.clear();
        self.target_pos = None;
        self.attack_target = None;
    }
    pub fn setup_last_pos(&mut self) {
        self.last_target_pos = self.target_pos;
    }
    pub fn command_target(&mut self, target: CommandTarget, stop_at_target: bool) {
        self.attack_target = Some(target);
        self.stop_at_target = stop_at_target;
    }
    pub fn command_target_forwarded(&mut self, target: CommandTarget) {
        self.command_target(target.clone(), false);
        if let Some(controller) = &mut self.command_controller {
            controller.command_target(target);
        }
    }
    pub fn command_position(
        &mut self,
        position: Vec2,
        stop_when_in_range: bool,
        unit: &Unit,
        context: &dyn CommandContext,
    ) {
        self.command_position_world(
            position,
            stop_when_in_range,
            unit,
            context.ai().world,
            context.commands(),
        );
    }
    pub fn command_position_world(
        &mut self,
        position: Vec2,
        stop_when_in_range: bool,
        unit: &Unit,
        world: &World,
        commands: &[UnitCommand],
    ) {
        let mut target = position;
        if self
            .command
            .is_some_and(|id| commands[id as usize].snap_to_building)
        {
            if let Some(building) = world.build_world(position.x, position.y) {
                if building.team == unit.team {
                    target = Vec2::new(building.x, building.y);
                }
            }
        }
        self.target_pos = Some(target);
        self.last_target_pos = Some(target);
        self.attack_target = None;
        self.stop_when_in_range = stop_when_in_range;
    }
    pub fn command_position_forwarded(
        &mut self,
        position: Vec2,
        unit: &Unit,
        context: &dyn CommandContext,
    ) {
        self.command_position_forwarded_world(
            position,
            unit,
            context.ai().world,
            context.commands(),
        );
    }
    pub fn command_position_forwarded_world(
        &mut self,
        position: Vec2,
        unit: &Unit,
        world: &World,
        commands: &[UnitCommand],
    ) {
        self.command_position_world(position, false, unit, world, commands);
        if let Some(controller) = &mut self.command_controller {
            controller.command_position(position);
        }
    }
    pub fn queue(&mut self, location: CommandPosition, unit: &Unit, context: &dyn CommandContext) {
        self.queue_world(location, unit, context.ai().world, context.commands());
    }
    pub fn queue_world(
        &mut self,
        location: CommandPosition,
        unit: &Unit,
        world: &World,
        commands: &[UnitCommand],
    ) {
        if self.target_pos.is_none() && self.attack_target.is_none() {
            match location {
                CommandPosition::Target(target) => self.command_target(target, self.stop_at_target),
                CommandPosition::Position(position) => {
                    self.command_position_forwarded_world(position, unit, world, commands)
                }
            }
        } else if self.command_queue.len() < MAX_COMMAND_QUEUE_SIZE
            && !self.command_queue.contains(&location)
        {
            self.command_queue.push(location);
        }
    }
    pub fn after_read(&mut self, context: &AiContext<'_>) {
        self.after_read_units(context.units);
    }
    pub fn after_read_units(&mut self, units: &crate::entities::unit_world::UnitWorld) {
        if self.read_attack_target != -1 {
            let id = self.read_attack_target as EntityId;
            self.attack_target = units.unit_ref(id).map(CommandTarget::Unit);
            self.read_attack_target = -1;
        }
    }
    pub fn hit_owner(
        &mut self,
        owner: Option<CommandTarget>,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        let Some(owner) = owner else {
            return;
        };
        let target = owner.view(context, Some(unit));
        let unit_check_target = match &owner {
            CommandTarget::Unit(_) => owner.check_target(
                definition.target_air,
                definition.target_ground,
                context,
                Some(unit),
            ),
            CommandTarget::Building(_) => true,
        };
        self.hit_owner_fields(
            owner,
            target.team,
            unit_check_target,
            unit.team,
            &context.state.rules,
            context.state.is_campaign(),
            context.time,
        );
    }
    /// Synchronous Bullet owner facts supplied by the actual combat context;
    /// no AI world projection or replacement controller is constructed.
    pub fn hit_owner_fields(
        &mut self,
        owner: CommandTarget,
        owner_team: TeamId,
        owner_unit_check_target: bool,
        unit_team: TeamId,
        rules: &Rules,
        campaign: bool,
        time: f32,
    ) {
        if !Team::get(unit_team.into()).is_ai(rules, campaign)
            || owner_team == unit_team
            || self.attack_target.is_some()
            || matches!(owner, CommandTarget::Unit(_)) && !owner_unit_check_target
        {
            return;
        }
        if self.base.timer_get(3, time, 600.0) {
            self.command_target(owner, true);
        }
    }

    pub fn update(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
    ) -> Result<CommandUpdate, CommandError> {
        if self.command == Some(UnitCommand::MINE)
            && !self.stances.get(UnitStance::MINE_AUTO)
            && !context
                .stances()
                .item_stances()
                .any(|stance| self.stances.get(stance.id))
        {
            self.set_stance(&context.stances().all[UnitStance::MINE_AUTO as usize]);
        }
        if self.stances.get(UnitStance::PURSUE_TARGET)
            && !self.stances.get(UnitStance::PATROL)
            && self.attack_target.is_none()
            && self.target_pos.is_none()
        {
            if let Some(target) = &self.base.target {
                let target = CommandTarget::from_target(target);
                self.command_target(target, false);
            }
        }
        if self.stances.get(UnitStance::PATROL)
            && self.stances.get(UnitStance::PURSUE_TARGET)
            && self.attack_target.is_none()
        {
            if let Some(target) = &self.base.target {
                let target = CommandTarget::from_target(target);
                if let Some(position) = self.target_pos {
                    self.command_queue.push(CommandPosition::Position(position));
                }
                self.command_target(target, false);
            }
        }
        self.command_queue.retain(|location| match location {
            CommandPosition::Position(_) => true,
            CommandPosition::Target(target) => target.is_valid(&context.ai(), Some(unit)),
        });
        if self.command.is_none() && !definition.commands.is_empty() {
            self.command = definition
                .default_command
                .or_else(|| definition.commands.first().copied());
        }
        if self.last_command != self.command {
            let controller = match self
                .command
                .and_then(|id| context.commands()[id as usize].controller)
            {
                Some(factory) => Some(context.create_controller(factory, unit)?),
                None => None,
            };
            self.last_command = self.command;
            self.command_controller = controller;
        }
        if let Some(controller) = &mut self.command_controller {
            if controller.unit() != Some(unit.id) {
                controller.set_unit(unit.id);
            }
            match controller.owner_update() {
                Some(update) => update(self, unit, definition, context),
                None => controller.update(unit, definition, context, &self.stances),
            }
        } else {
            let outcome = self.default_behavior(unit, definition, context)?;
            let ai = context.ai();
            if self.should_boost() && definition.can_boost {
                let near_attack =
                    self.attack_target
                        .as_ref()
                        .is_some_and(|target| {
                            let position = target.position(&ai, Some(unit));
                            unit.within(position.x, position.y, definition.max_range)
                        });
                let near_patrol = self.stances.get(UnitStance::PATROL)
                    && self
                        .base
                        .target
                        .as_ref().map(|reference| ai.target_with_detached(reference, Some(unit)))
                        .is_some_and(|target| {
                            unit.within(target.position.x, target.position.y, definition.max_range)
                        });
                unit.update_boosting(
                    !(near_attack || near_patrol),
                    !(near_attack || near_patrol),
                    definition,
                    ai.world,
                    ai.units,
                    ai.delta,
                );
            } else {
                unit.update_boosting(false, false, definition, ai.world, ai.units, ai.delta);
            }
            Ok(outcome)
        }
    }

    fn try_pickup_unit(
        &self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
    ) -> Result<(), CommandError> {
        let target = {
            let ai = context.ai();
            ai.closest_ally(
                unit,
                definition.hit_size * 2.0,
                |other| {
                    other.is_ai()
                        && other.reference != unit.reference
                        && other.is_grounded()
                        && context.can_pickup_unit(unit, definition, &other.reference)
                        && other.within(unit.x, unit.y, other.hit_size + unit.hit_size)
                },
                |other| Mathf::dst2(other.x, other.y, unit.x, unit.y),
            )
        };
        if let Some(target) = target {
            context.pickup_unit(unit, definition, &target)?;
        }
        Ok(())
    }
    fn payload_capable(definition: &UnitType) -> bool {
        matches!(
            definition.constructor,
            UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
        )
    }

    pub fn default_behavior(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
    ) -> Result<CommandUpdate, CommandError> {
        if !context.network_client() && Self::payload_capable(definition) {
            self.payload_pickup_cooldown -= context.ai().delta;
            if self.command == Some(UnitCommand::UNLOAD_PAYLOAD) && unit.has_payload() {
                context.drop_payload(unit, definition)?;
            }
            if self.command == Some(UnitCommand::LOAD_UNITS) {
                self.try_pickup_unit(unit, definition, context)?;
            }
            if self.command == Some(UnitCommand::LOAD_BLOCKS)
                && self
                    .target_pos
                    .is_none_or(|target| unit.within(target.x, target.y, 1.0))
            {
                let building = {
                    let ai = context.ai();
                    ai.world
                        .build_world(unit.x, unit.y)
                        .filter(|building| Teams::can_interact(unit.team, building.team))
                        .map(|building| building.id)
                };
                if let Some(building) = building {
                    if context.can_pickup_build_payload(unit, definition, building)? {
                        context.pickup_build_payload(unit, definition, building, false)?;
                    } else if !matches!(
                        context
                            .ai()
                            .world
                            .resolve_block(&context.ai().world.buildings[&building].block)
                            .build_visibility,
                        BuildVisibility::Hidden
                    ) && context.can_pickup_building(unit, definition, building)?
                    {
                        context.pickup_build_payload(unit, definition, building, true)?;
                    }
                }
            }
        }
        if !context.network_client()
            && self.command == Some(UnitCommand::ENTER_PAYLOAD)
            && definition.allowed_in_payloads
        {
            let building = if self.target_pos.is_none() {
                context
                    .ai()
                    .world
                    .build_world(unit.x, unit.y)
                    .map(|building| building.object_ref())
            } else {
                self.target_build.clone()
            };
            if let Some(building) = building {
                if let Some(building) = context.can_enter_payload(unit, &building)? {
                    return Ok(CommandUpdate::EnteredPayload(building));
                }
            }
        }
        {
            let ai = context.ai();
            self.base.update_visuals(unit, definition, &ai);
            if !definition.weapons.is_empty() {
                let targeting = CommandTargeting {
                    attack_target: self.attack_target.as_ref(),
                    target_pos: self.target_pos,
                    stances: &self.stances,
                };
                self.base
                    .update_weapons_with(unit, definition, &ai, &targeting);
            }
        }
        if self.attack_target.as_ref().is_some_and(|target| target.invalid_for(unit, &context.ai())) {
            self.attack_target = None;
            self.target_pos = None;
        }
        if self.attack_target.is_none() && self.target_pos.is_none() {
            self.finish_path(unit, definition, context)?;
        }
        let ramming = self.stances.get(UnitStance::RAM);
        if let Some(target) = &self.attack_target {
            self.target_pos = Some(context.attack_target_position(target, unit));
            self.last_target_pos = self.target_pos;
            if unit.is_grounded() && definition.path_cost_id != 2 && !ramming {
                if let CommandTarget::Building(reference) = target {
                    let ai = context.ai();
                    let building = ai.world.resolve_building_ref_with_detached(
                        ai.units, reference, &[], &[unit], &[],
                    );
                    if ai.world.solid(building.tile_x(), building.tile_y()) {
                        if let Some(edge) = closest_edge(ai.world, building, unit) {
                            self.target_pos = Some(edge);
                            self.last_target_pos = self.target_pos;
                        }
                    }
                }
            }
        }
        let mut always_arrive = false;
        let engage_range = definition.range - 10.0;
        let within_attack_range = !ramming
            && self
                .attack_target
                .as_ref()
                .is_some_and(|target| {
                    let position = target.position(&context.ai(), Some(unit));
                    unit.within(position.x, position.y, engage_range)
                });
        if let Some(target_position) = self.target_pos {
            let mut do_move = true;
            let mut final_point = self.command_queue.is_empty();
            let mut destination = target_position;
            self.target_build = context
                .ai()
                .world
                .build_world(target_position.x, target_position.y)
                .map(|building| building.object_ref());
            if unit.is_grounded() && definition.path_cost_id != 2 && !ramming {
                if let Some(reference) = &self.target_build {
                    let ai = context.ai();
                    let building = ai.world.resolve_building_ref_with_detached(ai.units, reference, &[], &[unit], &[]);
                    let block = ai.world.resolve_block(&building.block);
                    if ai.world.solid(building.tile_x(), building.tile_y())
                        && block.accepts_unit_payloads
                    {
                        if let Some(edge) = closest_edge(ai.world, building, unit) {
                            destination = edge;
                        }
                    }
                }
            }
            let mut move_target = destination;
            let mut offset_destination = destination;
            if self.command != Some(UnitCommand::ENTER_PAYLOAD) {
                if let Some(group) = self.group {
                    if let Some(offset) = context.formation_offset(group, self.group_index) {
                        offset_destination.add(offset);
                    }
                }
            }
            let close_building = self.target_build.as_ref().is_some_and(|reference| {
                let ai = context.ai();
                let building = ai.world.resolve_building_ref_with_detached(ai.units, reference, &[], &[unit], &[]);
                !definition.circle_target
                    && unit.within(
                        building.x,
                        building.y,
                        ai.world.resolve_block(&building.block).size as f32 * 4.0 * 0.9,
                    )
            });
            let patrol_stop = self.stances.get(UnitStance::PATROL)
                && !self.stances.get(UnitStance::PURSUE_TARGET)
                && !definition.circle_target
                && self
                    .base
                    .target
                    .as_ref().map(|reference| context.ai().target_with_detached(reference, Some(unit)))
                    .is_some_and(|target| {
                        unit.within(target.position.x, target.position.y, definition.range - 2.0)
                    });
            if patrol_stop
                || (self.command == Some(UnitCommand::ENTER_PAYLOAD)
                    && unit.within(destination.x, destination.y, 4.0))
                || close_building
                || (self.command == Some(UnitCommand::LOOP_PAYLOAD)
                    && unit.within(offset_destination.x, offset_destination.y, 10.0))
            {
                do_move = false;
            }
            if unit.is_grounded() && !ramming {
                if self.base.timer_get(2, context.ai().time, AVOID_INTERVAL) {
                    self.blocking_unit = self.find_blocking_unit(unit, target_position, context);
                }
                if self.blocking_unit {
                    self.time_spent_blocked += context.ai().delta;
                    if self.time_spent_blocked >= 600.0 {
                        self.time_spent_blocked = 0.0;
                    }
                } else {
                    self.time_spent_blocked = 0.0;
                }
                let mut unreachable = false;
                if within_attack_range {
                    do_move = true;
                    move_target = offset_destination;
                } else {
                    let result =
                        context.path_position(unit, definition, offset_destination, destination);
                    unreachable = result.unreachable;
                    do_move &= result.move_unit
                        && (!self.blocking_unit || self.time_spent_blocked > 300.0);
                    if result.move_unit {
                        move_target = result.destination;
                    }
                    if definition.naval
                        && do_move
                        && result.next.is_some_and(|(x, y)| {
                            !unit.can_pass(x, y, definition, context.ai().world)
                        })
                        && context
                            .ai()
                            .world
                            .tile_world(move_target.x, move_target.y)
                            .is_some_and(|tile| {
                                tile.x as i32 == unit.tile_x() && tile.y as i32 == unit.tile_y()
                            })
                    {
                        do_move = false;
                    }
                }
                always_arrive = move_target.epsilon_equals(
                    Vec2::new(unit.tile_x() as f32 * 8.0, unit.tile_y() as f32 * 8.0),
                    0.000001,
                );
                final_point &= offset_destination.epsilon_equals(move_target, 4.1);
                let ai = context.ai();
                if Team::get(unit.team.into()).is_ai(&ai.state.rules, ai.state.is_campaign())
                    && (unreachable
                        || context.is_path_impassable(
                            unit,
                            definition,
                            World::to_tile(offset_destination.x),
                            World::to_tile(offset_destination.y),
                        ))
                {
                    if let Some(CommandTarget::Building(reference)) = &self.attack_target {
                        let pos = ai.world.resolve_building_ref_with_detached(
                            ai.units, reference, &[], &[unit], &[],
                        ).tile;
                        if !self.unreachable_buildings.contains(&pos) {
                            self.unreachable_buildings.push(pos);
                        }
                    }
                    self.attack_target = None;
                    self.finish_path(unit, definition, context)?;
                    return Ok(CommandUpdate::Active);
                }
            } else {
                move_target = offset_destination;
            }
            if self.command == Some(UnitCommand::LOOP_PAYLOAD) {
                always_arrive = true;
            }
            if do_move {
                let ai = context.ai();
                if definition.circle_target && self.attack_target.is_some() {
                    self.base.target = self.attack_target.as_ref().map(CommandTarget::target_ref);
                    self.base
                        .circle_attack(unit, definition, &ai, definition.circle_target_radius);
                } else {
                    let radius = if within_attack_range {
                        engage_range
                    } else if unit.is_grounded() {
                        0.0
                    } else if self.attack_target.is_some() && !ramming {
                        engage_range
                    } else {
                        0.0
                    };
                    self.base.move_to(
                        unit,
                        definition,
                        &ai,
                        move_target,
                        radius,
                        if unit.is_flying() { 40.0 } else { 100.0 },
                        false,
                        None,
                        final_point || always_arrive,
                    );
                }
            }
            if self.stop_at_target
                && self
                    .attack_target
                    .as_ref()
                    .is_some_and(|target| {
                        let position = target.position(&context.ai(), Some(unit));
                        unit.within(position.x, position.y, engage_range - 1.0)
                    })
            {
                self.attack_target = None;
            }
            if unit.is_flying()
                && do_move
                && !(definition.circle_target && !definition.omni_movement)
                && self
                    .attack_target
                    .as_ref()
                    .is_none_or(|target| {
                        let position = target.position(&context.ai(), Some(unit));
                        !unit.within(position.x, position.y, definition.range)
                    })
            {
                unit.look_at(
                    Angles::angle_between(
                        unit.x,
                        unit.y,
                        offset_destination.x,
                        offset_destination.y,
                    ),
                    definition,
                    context.ai().delta,
                );
            } else {
                self.base.face_target(unit, definition, &context.ai());
            }
            let exact = context.commands()[self.current_command() as usize].exact_arrival;
            let arrival_radius = if exact && self.command_queue.is_empty() {
                1.0
            } else {
                5.0_f32.max(unit.hit_size / 2.0)
            };
            let circling_arrived = !definition.omni_movement
                && definition.flying
                && !definition.rotate_move_first
                && !exact
                && Angles::angle_dist(
                    Angles::angle_between(
                        unit.x,
                        unit.y,
                        offset_destination.x,
                        offset_destination.y,
                    ),
                    unit.rotation,
                ) > 60.0
                && unit.within(
                    offset_destination.x,
                    offset_destination.y,
                    50.0_f32.min(
                        360.0 / definition.rotate_speed * definition.speed
                            / (std::f32::consts::PI * 2.0),
                    ),
                );
            if self.attack_target.is_none()
                && (unit.within(offset_destination.x, offset_destination.y, arrival_radius)
                    || circling_arrived)
            {
                self.finish_path(unit, definition, context)?;
            }
            if self.stop_when_in_range
                && self.target_pos.is_some()
                && unit.within(
                    offset_destination.x,
                    offset_destination.y,
                    engage_range * 0.9,
                )
            {
                self.finish_path(unit, definition, context)?;
                self.stop_when_in_range = false;
            }
        } else if self.base.target.is_some() {
            if definition.circle_target && self.should_fire() {
                self.base.circle_attack(
                    unit,
                    definition,
                    &context.ai(),
                    definition.circle_target_radius,
                );
            } else {
                self.base.face_target(unit, definition, &context.ai());
            }
        }
        Ok(CommandUpdate::Active)
    }
    fn find_blocking_unit(&self, unit: &Unit, target: Vec2, context: &dyn CommandContext) -> bool {
        let offset = Vec2::new(
            Angles::trnsx(unit.rotation, unit.hit_size / 2.0),
            Angles::trnsy(unit.rotation, unit.hit_size / 2.0),
        );
        let radius = 7.0_f32.max(unit.hit_size / 2.0);
        let area = Rect::new(
            unit.x + offset.x - radius / 2.0,
            unit.y + offset.y - radius / 2.0,
            radius,
            radius,
        );
        let ai = context.ai();
        ai.units
            .units_in_rect_with(ai.world, None, area, Some(unit))
            .iter()
            .any(|reference| {
                let other = ai.units.resolve_ref(ai.world, reference, Some(unit));
                other.object_id != unit.object_id
                    && other.within(
                        unit.x,
                        unit.y,
                        other.hit_size / 2.0 + unit.hit_size / 2.0 + 4.0,
                    )
                    && context.peer_target_position(reference) == Some(target)
                    && Mathf::dst2(other.x, other.y, target.x, target.y)
                        < Mathf::dst2(unit.x, unit.y, target.x, target.y)
                    && !Angles::within(unit.rotation, other.rotation, 15.0)
                    && context.is_near_obstacle(unit, other)
            })
    }
    pub fn finish_path(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &mut dyn CommandContext,
    ) -> Result<(), CommandError> {
        if self.command == Some(UnitCommand::ENTER_PAYLOAD)
            && self.command_queue.is_empty()
            && self.target_pos.is_some_and(|position| {
                let ai = context.ai();
                ai.world
                    .build_world(position.x, position.y)
                    .is_some_and(|building| ai.world.resolve_block(&building.block).accepts_unit_payloads)
            })
        {
            return Ok(());
        }
        if !context.network_client()
            && self.command == Some(UnitCommand::LOOP_PAYLOAD)
            && Self::payload_capable(definition)
        {
            if self.transfer_state == TransferState::None {
                self.transfer_state = if unit.has_payload() {
                    TransferState::Unload
                } else {
                    TransferState::Load
                };
            }
            if self.payload_pickup_cooldown > 0.0 {
                return Ok(());
            }
            match self.transfer_state {
                TransferState::Unload => {
                    let mut previous = None;
                    while unit.has_payload() && previous != Some(unit.payloads.len()) {
                        previous = Some(unit.payloads.len());
                        context.drop_payload(unit, definition)?;
                    }
                    if unit.has_payload() {
                        return Ok(());
                    }
                    self.payload_pickup_cooldown = 60.0;
                }
                TransferState::Load => {
                    let mut previous = None;
                    while previous != Some(unit.payloads.len()) {
                        previous = Some(unit.payloads.len());
                        self.try_pickup_unit(unit, definition, context)?;
                    }
                    if !unit.has_payload() {
                        return Ok(());
                    }
                    self.payload_pickup_cooldown = 60.0;
                }
                TransferState::None => unreachable!(),
            }
            if self.command_queue.is_empty() {
                return Ok(());
            }
        }
        self.transfer_state = TransferState::None;
        let previous = self.target_pos.take();
        if !self.command_queue.is_empty() {
            let next = self.command_queue.remove(0);
            match &next {
                CommandPosition::Target(target) => self.command_target(target.clone(), self.stop_at_target),
                CommandPosition::Position(position) => {
                    self.command_position_forwarded(*position, unit, context)
                }
            }
            if self.stances.get(UnitStance::PATROL)
                || self.command == Some(UnitCommand::LOOP_PAYLOAD)
            {
                if let Some(previous) = previous {
                    self.command_queue.push(CommandPosition::Position(previous));
                }
            }
            if let Some(group) = self.group {
                let destination = match next {
                    CommandPosition::Position(position) => position,
                    CommandPosition::Target(target) => {
                        target.position(&context.ai(), Some(unit))
                    }
                };
                context.update_group_raycast(unit, group, self.group_index, destination);
            }
        } else {
            self.group = None;
        }
        Ok(())
    }
}
impl UnitController for CommandAI {
    fn unit(&self) -> Option<EntityId> {
        self.base.unit_id
    }
    fn set_unit(&mut self, unit: EntityId) {
        self.base.set_unit(unit);
    }
    fn is_logic_controllable(&self) -> bool {
        !self.has_command()
    }
    fn removed(&mut self, _unit: EntityId) {
        self.clear_commands();
    }
}

pub struct CommandTargeting<'a> {
    pub attack_target: Option<&'a CommandTarget>,
    pub target_pos: Option<Vec2>,
    pub stances: &'a StanceBits,
}
impl CommandTargeting<'_> {
    pub fn near_attack_target(
        &self,
        x: f32,
        y: f32,
        range: f32,
        context: &AiContext<'_>,
        unit: &Unit,
    ) -> bool {
        self.attack_target
            .is_some_and(|target| {
                let target = target.view(context, Some(unit));
                Mathf::within(
                    x,
                    y,
                    target.position.x,
                    target.position.y,
                    range + 3.0 + target.hit_size / 2.0,
                )
            })
    }
}
impl AITargeting for CommandTargeting<'_> {
    fn find_main_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        if !definition.auto_find_target
            && !self.stances.get(UnitStance::PATROL)
            && self.target_pos.is_some()
            && !self.near_attack_target(unit.x, unit.y, definition.max_range, context, unit)
        {
            return None;
        }
        self.find_target(unit, definition, context, x, y, range, air, ground)
    }
    fn find_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        if !self.near_attack_target(x, y, range, context, unit) {
            return context.find_target(
                unit.team,
                x,
                y,
                range,
                air,
                ground,
                definition.target_under_blocks,
            );
        }
        let target = self.attack_target?;
        target.check_target(air, ground, context, Some(unit)).then(|| target.target_ref())
    }
    fn retarget_interval(&self, _target: Option<&WeaponTargetRef>) -> f32 {
        if self.attack_target.is_some() {
            10.0
        } else {
            20.0
        }
    }
    fn should_fire(&self) -> bool {
        !self.stances.get(UnitStance::HOLD_FIRE)
    }
}

fn closest_edge(world: &World, building: &Building, unit: &Unit) -> Option<Vec2> {
    edges::get_edges(world.resolve_block(&building.block).size)
        .iter()
        .filter_map(|offset| world.tile(building.tile_x() + offset.x, building.tile_y() + offset.y))
        .filter(|tile| !world.solid(tile.x as i32, tile.y as i32))
        .min_by(|a, b| {
            Mathf::dst2(unit.x, unit.y, a.worldx(), a.worldy()).total_cmp(&Mathf::dst2(
                unit.x,
                unit.y,
                b.worldx(),
                b.worldy(),
            ))
        })
        .map(|tile| Vec2::new(tile.worldx(), tile.worldy()))
}
