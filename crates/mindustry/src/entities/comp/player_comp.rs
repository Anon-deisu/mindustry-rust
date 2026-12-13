// Source: core/src/mindustry/entities/comp/PlayerComp.java
use crate::{
    ContentId, EntityId, TeamId,
    ai::types::{ControllerState, command_ai::CommandError},
    arc::graphics::Color,
    core::World,
    entities::{
        UnitWorld,
        comp::unit_comp::Unit,
        unit_ref::UnitRef,
        units::{BuildPlan, unit_controller::UnitControllerKind},
    },
    game::{GameState, Rules, Team, team::SHARDED},
    world::Building,
};

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    UnitChanged {
        player: EntityId,
        unit: Option<UnitRef>,
    },
}

/// The player owns a reference to a canonical live unit, never a second unit.
pub struct Player {
    pub id: EntityId,
    pub reference: crate::entities::entity_pool::EntityHandle,
    pub x: f32,
    pub y: f32,
    pub unit: Option<UnitRef>,
    pub team: TeamId,
    pub typing: bool,
    pub shooting: bool,
    pub boosting: bool,
    pub selected_block: Option<crate::ctype::ContentRef>,
    pub selected_rotation: i32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub last_command: Option<ContentId>,
    pub admin: bool,
    pub name: Option<String>,
    pub color: Color,
    pub locale: String,
    pub death_timer: f32,
    pub last_text: String,
    pub text_fade_time: f32,
    pub ping_x: f32,
    pub ping_y: f32,
    pub ping_time: f32,
    pub ping_text: Option<String>,
    pub(crate) item_deposit_rate: crate::net::administration::Ratekeeper,
    pub local: bool,
    pub added: bool,
    pub last_preview_plan_group: i32,
    pub last_preview_plan_group_server: i32,
    pub last_preview_plan_timestamp: i64,
    pub receiving_new_plan_group: bool,
    pub preview_plans_current: Vec<BuildPlan>,
    pub preview_plans_assembling: Vec<BuildPlan>,
    pub preview_plans_dirty: bool,
    pub events: Vec<PlayerEvent>,
    pub(crate) last_updated: i64,
    pub(crate) update_spacing: i64,
    pub(crate) x_last: f32,
    pub(crate) x_target: f32,
    pub(crate) y_last: f32,
    pub(crate) y_target: f32,
    last_read_unit: Option<UnitRef>,
    wrong_read_units: i32,
    just_switch_from: Option<UnitRef>,
    just_switch_to: Option<UnitRef>,
}
impl Player {
    pub const DEATH_DELAY: f32 = 60.0;
    pub const PING_DURATION: f32 = 20.0 * 60.0;
    pub(crate) fn visit_retained_units(&self, visit: &mut dyn FnMut(&UnitRef)) {
        for unit in [&self.unit, &self.last_read_unit, &self.just_switch_from, &self.just_switch_to]
            .into_iter().flatten()
        {
            visit(unit);
        }
        for event in &self.events {
            let PlayerEvent::UnitChanged { unit, .. } = event;
            if let Some(unit) = unit { visit(unit); }
        }
    }
    pub fn new(id: EntityId) -> Self {
        Self {
            id,
            reference: crate::entities::entity_pool::EntityHandle::new(id),
            x: 0.0,
            y: 0.0,
            unit: None,
            team: SHARDED,
            typing: false,
            shooting: false,
            boosting: false,
            selected_block: None,
            selected_rotation: 0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            last_command: None,
            admin: false,
            name: Some("frog".into()),
            color: Color::new(0.0, 0.0, 0.0, 0.0),
            locale: "en".into(),
            death_timer: 0.0,
            last_text: String::new(),
            text_fade_time: 0.0,
            ping_x: 0.0,
            ping_y: 0.0,
            ping_time: 0.0,
            ping_text: None,
            item_deposit_rate: Default::default(),
            local: false,
            added: false,
            last_preview_plan_group: -1,
            last_preview_plan_group_server: -1,
            last_preview_plan_timestamp: 0,
            receiving_new_plan_group: false,
            preview_plans_current: Vec::new(),
            preview_plans_assembling: Vec::new(),
            preview_plans_dirty: false,
            events: Vec::new(),
            last_updated: 0,
            update_spacing: 0,
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
            last_read_unit: None,
            wrong_read_units: 0,
            just_switch_from: None,
            just_switch_to: None,
        }
    }
    pub fn unit_id(&self) -> Option<EntityId> {
        self.unit.as_ref().map(UnitRef::id)
    }
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.reference.set_id(id);
    }
    pub fn mark_unit_switch(&mut self, target: Option<UnitRef>) {
        self.just_switch_from = self.unit.clone();
        self.just_switch_to = target;
    }
    pub fn just_switched_from_current_unit(&self) -> bool {
        self.just_switch_from == self.unit
    }
    pub fn unit<'a>(&self, world: &'a World, units: &'a UnitWorld) -> Option<&'a Unit> {
        self.unit
            .as_ref()
            .map(|reference| units.resolve_ref(world, reference, None))
    }
    pub fn unit_mut<'a>(
        &self,
        world: &'a mut World,
        units: &'a mut UnitWorld,
    ) -> Option<&'a mut Unit> {
        self.unit
            .as_ref()
            .map(|reference| units.resolve_ref_mut(world, reference, None))
    }
    pub(crate) fn unit_valid(unit: &Unit, world: &World, units: &UnitWorld) -> bool {
        // BlockUnitComp.isValid follows the building even between proxy updates.
        if units.network_client && unit.entity_kind == crate::type_::UnitEntityKind::Block {
            return units.unit_block_building(&unit.reference).is_some_and(|tile| {
                world.building_is_valid(world.resolve_building_ref(units, &tile, None))
            });
        }
        unit.is_valid()
    }
    pub fn dead(&self, world: &World, units: &UnitWorld) -> bool {
        self.unit(world, units).is_none_or(|unit| !Self::unit_valid(unit, world, units))
    }
    pub fn is_builder(&self, world: &World, units: &UnitWorld) -> bool {
        self.unit(world, units).is_some_and(|unit| {
            units.resolve_unit_type(unit.type_ref()).build_speed > 0.0 && unit.build_speed_multiplier > 0.0
        })
    }
    pub fn core<'a>(
        &self,
        state: &GameState,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        Team::get(self.team.into()).core(&state.teams, world, units)
    }
    pub fn closest_core<'a>(
        &self,
        state: &GameState,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a Building> {
        state
            .teams
            .closest_core(self.x, self.y, self.team, world, units)
    }
    pub fn best_core(
        &self,
        state: &GameState,
        world: &World,
        units: &UnitWorld,
    ) -> Option<crate::world::BuildingRef> {
        use crate::world::blocks::distribution::runtime::LogisticsBlock;
        let cores = state.teams.cores(self.team);
        cores
            .iter()
            .filter_map(|reference| {
                let building = world.resolve_building_ref(units, reference, None);
                let definition = world
                    .logistics
                    .definitions
                    .get(&building.block.object_id())?;
                let config = definition.borrow();
                let LogisticsBlock::Core(core) = &*config else {
                    return None;
                };
                if cores.len() != 1
                    && !units
                        .resolve_unit_type(&core.unit_type)
                        .supports_env(state.rules.borrow().env)
                {
                    return None;
                }
                Some((
                    reference.clone(),
                    world.resolve_block(&building.block).size,
                    (building.x - self.x).powi(2) + (building.y - self.y).powi(2),
                ))
            })
            .min_by(|a, b| b.1.cmp(&a.1).then_with(|| a.2.total_cmp(&b.2)))
            .map(|entry| entry.0)
    }
    pub fn update(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        handle: &crate::entities::entity_pool::EntityHandle,
        delta: f32,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle(handle);
        if player.unit.is_some() && player.dead(world, units) {
            frame.set_player_unit(world, units, combat, handle, None)?;
        }
        let player = frame.players.resolve_handle_mut(handle);
        if !player.dead(world, units) {
            let reference = player.unit.as_ref().unwrap();
            let unit = units.resolve_ref(world, reference, None);
            let definition = units.resolve_unit_type(unit.type_ref());
            let should_boost = definition.can_boost
                && (unit.on_solid(&definition, world)
                    || player.boosting
                    || unit.is_flying() && !unit.can_land(&definition, world, units));
            units.with_unit_type_mut(world, reference, None, |unit, definition| {
            player.x = unit.x;
            player.y = unit.y;
            unit.team = player.team;
            player.death_timer = 0.0;
            if definition.can_boost {
                unit.elevation = crate::arc::math::Mathf::approach_delta(
                    unit.elevation,
                    if should_boost { 1.0 } else { 0.0 },
                    if should_boost {
                        definition.rise_speed
                    } else {
                        definition.descent_speed
                    },
                    delta,
                );
            }
            });
        } else if let Some(core) = player.best_core(frame.state, world, units) {
            player.death_timer += delta;
            if player.death_timer >= Self::DEATH_DELAY {
                crate::world::blocks::storage::CoreBlock::request_spawn(
                    world, units, combat, frame, &core, handle,
                )?;
                frame.players.resolve_handle_mut(handle).death_timer = 0.0;
            }
        }
        let player = frame.players.resolve_handle_mut(handle);
        player.text_fade_time -= delta / (60.0 * 5.0);
        if units.network_client && !player.local {
            crate::io::player_serialization::interpolate_player(
                player,
                crate::arc::util::Time::millis(),
            );
        }
        Ok(())
    }
    pub fn set_team(&mut self, team: TeamId, world: &mut World, units: &mut UnitWorld) {
        self.team = team;
        if let Some(unit) = self.unit_mut(world, units) {
            unit.team = team;
        }
    }
    pub fn removed(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), CommandError> {
        if self.unit.is_some() {
            self.set_unit(None, world, units, rules)?;
        }
        self.last_read_unit = None;
        self.just_switch_from = None;
        self.just_switch_to = None;
        Ok(())
    }
    pub fn after_sync(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        handle: &crate::entities::entity_pool::EntityHandle,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle_mut(handle);
        if player.local
            && player.unit == player.just_switch_from
            && player.just_switch_from.is_some()
            && player.just_switch_to.is_some()
        {
            player.unit = player.just_switch_to.clone();
            player.wrong_read_units = player.wrong_read_units.wrapping_add(1);
            if player.wrong_read_units >= 2 {
                player.just_switch_from = None;
                player.wrong_read_units = 0;
            }
        } else {
            player.just_switch_from = None;
            player.just_switch_to = None;
            player.wrong_read_units = 0;
        }

        // Replay PlayerComp.unit from the previous read. Its synchronous
        // UnitChangeEvent may itself change the current unit.
        let next = std::mem::replace(&mut player.unit, player.last_read_unit.clone());
        frame.set_player_unit(world, units, combat, handle, next)?;
        let player = frame.players.resolve_handle_mut(handle);
        player.last_read_unit = player.unit.clone();
        if let Some(reference) = &player.unit {
            drop(units.take_controller_ref(world, reference));
            units.with_unit_type_mut(world, reference, None, |unit, definition| {
                unit.aim(player.mouse_x, player.mouse_y, definition, true);
                unit.control_weapons(player.shooting, player.shooting, definition);
                unit.controller = UnitControllerKind::Player(player.reference.clone());
                unit.local = player.local;
            });
        }
        Ok(())
    }
    pub fn set_unit(
        &mut self,
        next: Option<UnitRef>,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<bool, CommandError> {
        self.set_unit_with_detached(next, world, units, rules, None)
    }
    pub(crate) fn set_unit_with_detached(
        &mut self,
        next: Option<UnitRef>,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
        mut detached: Option<&mut Unit>,
    ) -> Result<bool, CommandError> {
        if self.local
            && next == self.just_switch_from
            && self.just_switch_from.is_some()
            && self.just_switch_to.is_some()
        {
            return Ok(false);
        }
        if self.unit == next {
            return Ok(false);
        }
        if let Some(reference) = &next {
            if let Some(ControllerState::Command(controller)) =
                units.controller_ref_with_detached(world, reference, detached.as_deref())
            {
                self.last_command = controller.command;
            }
        }
        if let Some(reference) = &self.unit {
            units.reset_controller_ref(world, reference, rules)?;
            // EntityComp.isLocal follows the controller, including between snapshots.
            if units.network_client {
                units.resolve_ref_mut(world, reference, None).local = false;
            }
            if let Some(command) = self.last_command {
                let mut controller = units.take_controller_ref(world, reference).unwrap();
                if let ControllerState::Command(controller) = controller.as_mut() {
                    units.with_unit_type_mut(world, reference, None, |unit, definition| {
                        controller.command(command, unit, definition);
                    });
                }
                units.put_controller_ref(world, reference, controller);
            }
        }
        self.unit = next;
        if let Some(reference) = &self.unit {
            drop(units.take_controller_ref_with_detached(world, reference, detached.as_deref_mut()));
            let unit = units.resolve_ref_mut(world, reference, detached.as_deref_mut());
            unit.team = self.team;
            unit.controller = UnitControllerKind::Player(self.reference.clone());
            unit.local = self.local;
            if self.local {
                self.selected_block = None;
            }
        }
        Ok(true)
    }
    pub fn reset(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), CommandError> {
        self.team = rules.default_team;
        self.admin = false;
        self.typing = false;
        self.text_fade_time = 0.0;
        self.x = 0.0;
        self.y = 0.0;
        self.last_preview_plan_timestamp = 0;
        self.last_preview_plan_group = -1;
        self.last_preview_plan_group_server = -1;
        self.preview_plans_current.clear();
        self.preview_plans_assembling.clear();
        self.receiving_new_plan_group = false;
        self.preview_plans_dirty = false;
        if !self.dead(world, units) {
            units.reset_controller_ref(world, self.unit.as_ref().unwrap(), rules)?;
            self.unit = None;
        }
        Ok(())
    }
    pub fn handle_preview_plans(
        &mut self,
        group_id: i32,
        plans: Option<&[BuildPlan]>,
        now_millis: i64,
    ) {
        if group_id > self.last_preview_plan_group {
            self.preview_plans_assembling.clear();
            self.last_preview_plan_group = group_id;
            self.receiving_new_plan_group = true;
            self.last_preview_plan_timestamp = now_millis;
        } else if group_id < self.last_preview_plan_group || !self.receiving_new_plan_group {
            return;
        }
        if let Some(plans) = plans {
            let added = plans.len().min(1000 - self.preview_plans_assembling.len());
            self.preview_plans_assembling
                .extend_from_slice(&plans[..added]);
        }
    }
    pub fn preview_plans(&mut self, now_millis: i64) -> &[BuildPlan] {
        if now_millis - self.last_preview_plan_timestamp >= 100 && self.receiving_new_plan_group {
            self.receiving_new_plan_group = false;
            self.preview_plans_dirty = true;
            self.preview_plans_current.clear();
            self.preview_plans_current
                .append(&mut self.preview_plans_assembling);
        }
        &self.preview_plans_current
    }
    pub fn plain_name(&self) -> String {
        crate::arc::util::strings::strip_colors(self.name.as_deref().unwrap())
    }
    pub fn colored_name(&self) -> String {
        // Java string concatenation prints a null reference as "null".
        format!(
            "[#{}]{}",
            self.color.to_string().to_uppercase(),
            self.name.as_deref().unwrap_or("null")
        )
    }
}
