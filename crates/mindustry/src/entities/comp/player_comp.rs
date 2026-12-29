// Source: core/src/mindustry/entities/comp/PlayerComp.java
use crate::{
    ContentId, EntityId, TeamId,
    ai::types::{ControllerState, command_ai::CommandError},
    arc::{graphics::Color, math::geom::QuadTree},
    core::World,
    entities::{
        UnitWorld,
        comp::unit_comp::Unit,
        unit_ref::UnitRef,
        units::{BuildPlan, unit_controller::UnitControllerKind},
    },
    game::{GameState, Rules, Team, team::SHARDED},
    graphics::draw::TextureRegion,
    net::administration::Ratekeeper,
    world::Building,
};

#[derive(Clone, Debug)]
pub enum PlayerEvent {
    UnitChanged {
        player: EntityId,
        unit: Option<UnitRef>,
    },
}

/// Arc's tree retains the indexed objects after previewPlansCurrent is replaced.
/// The indices address the live group until it is detached by a network commit.
pub(crate) struct PreviewPlanTree {
    pub index: QuadTree<usize>,
    pub detached: Option<Vec<BuildPlan>>,
}

/// The player owns a reference to a canonical live unit, never a second unit.
pub struct Player {
    pub id: EntityId,
    pub reference: crate::entities::entity_pool::EntityHandle,
    pub con: Option<crate::net::net_connection::NetConnectionRef>,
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
    pub timers: [f32; 6],
    pub death_timer: f32,
    pub last_text: String,
    pub text_fade_time: f32,
    pub item_deposit_rate: Ratekeeper,
    pub ping_x: f32,
    pub ping_y: f32,
    pub ping_time: f32,
    pub ping_text: Option<String>,
    pub local: bool,
    pub added: bool,
    pub last_preview_plan_group: i32,
    pub last_preview_plan_group_server: i32,
    pub last_preview_plan_timestamp: i64,
    pub receiving_new_plan_group: bool,
    pub preview_plans_current: Vec<BuildPlan>,
    pub preview_plans_assembling: Vec<BuildPlan>,
    pub(crate) preview_plan_tree: Option<PreviewPlanTree>,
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
    pub fn new(id: EntityId) -> Self {
        Self {
            id,
            reference: crate::entities::entity_pool::EntityHandle::new(id),
            con: None,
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
            timers: [0.0; 6],
            death_timer: 0.0,
            last_text: String::new(),
            text_fade_time: 0.0,
            item_deposit_rate: Ratekeeper::default(),
            ping_x: 0.0,
            ping_y: 0.0,
            ping_time: 0.0,
            ping_text: None,
            local: false,
            added: false,
            last_preview_plan_group: -1,
            last_preview_plan_group_server: -1,
            last_preview_plan_timestamp: 0,
            receiving_new_plan_group: false,
            preview_plans_current: Vec::new(),
            preview_plans_assembling: Vec::new(),
            preview_plan_tree: None,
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
    pub fn timer(&mut self, index: usize, interval: f32, time: f32) -> bool {
        super::timer_comp::timer(&mut self.timers, index, interval, time)
    }
    pub fn unit_id(&self) -> Option<EntityId> {
        self.unit.as_ref().map(UnitRef::id)
    }
    /// PlayerComp.icon: dead players use the unit type selected by their best
    /// available core, while live BlockUnits use the linked block icon.
    pub fn icon<'a>(
        &self,
        state: &GameState,
        world: &'a World,
        units: &'a UnitWorld,
    ) -> Option<&'a TextureRegion> {
        if self.dead(world, units) {
            let type_id = self
                .best_core(state, world, units)
                .and_then(|reference| {
                    let core = world.resolve_building_ref(units, &reference, None);
                    let config = world.logistics.definitions.get(&core.block.object_id())?.borrow();
                    let crate::world::blocks::distribution::runtime::LogisticsBlock::Core(core) =
                        &*config
                    else {
                        return None;
                    };
                    Some(core.unit_type)
                })
                .unwrap_or(crate::content::UnitTypes::ALPHA);
            return units.unit_type(type_id).ui_icon.as_ref();
        }

        let unit = self.unit(world, units)?;
        if let Some(reference) = units.unit_block_building(&unit.reference) {
            return world
                .resolve_block(&world.resolve_building_ref(units, &reference, None).block)
                .ui_icon
                .as_ref();
        }
        units.unit_type(unit.type_id).ui_icon.as_ref()
    }

    /// PlayerComp.displayAmmo: only a linked BlockUnit displays its ammo bar.
    pub fn display_ammo(&self, world: &World, units: &UnitWorld) -> bool {
        self.unit(world, units)
            .is_some_and(|unit| unit.entity_kind == crate::type_::UnitEntityKind::Block)
    }

    /// PlayerComp.clipSize overrides DrawComp.clipSize for the player entity.
    pub const fn clip_size(&self) -> f32 {
        f32::MAX
    }

    /// PlayerComp.isValidController follows the player's EntityComp added bit.
    pub const fn is_valid_controller(&self) -> bool {
        self.added
    }

    /// PlayerComp.isLogicControllable never permits LogicAI to take over.
    pub const fn is_logic_controllable(&self) -> bool {
        false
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
    pub fn dead(&self, world: &World, units: &UnitWorld) -> bool {
        self.unit(world, units).is_none_or(|unit| !unit.is_valid())
    }
    pub fn is_builder(&self, world: &World, units: &UnitWorld) -> bool {
        self.unit(world, units)
            .is_some_and(|unit| unit.can_build(units.unit_type(unit.type_id)))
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
                        .unit_type(core.unit_type)
                        .supports_env(state.rules.env)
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
            frame.set_player_unit(world, units, handle, None)?;
        }
        let player = frame.players.resolve_handle_mut(handle);
        if !player.dead(world, units) {
            let reference = player.unit.as_ref().unwrap();
            let unit = units.resolve_ref(world, reference, None);
            let definition = units.unit_type_ref(unit.type_id);
            let should_boost = definition.can_boost
                && (unit.on_solid(&definition, world)
                    || player.boosting
                    || unit.is_flying() && !unit.can_land(&definition, world, units));
            let unit = units.resolve_ref_mut(world, reference, None);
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
        if frame.services.net.client() && !player.local {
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
        self.finish_remove();
        Ok(())
    }

    pub(crate) fn finish_remove(&mut self) {
        self.last_read_unit = None;
        self.just_switch_from = None;
        self.just_switch_to = None;
    }

    /// EntityComp.remove compatibility entry point.
    pub fn remove(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), CommandError> {
        self.removed(world, units, rules)
    }

    /// PlayerComp.checkSpawn requests a spawn from the player's best core.
    pub fn check_spawn(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        handle: &crate::entities::entity_pool::EntityHandle,
    ) -> std::io::Result<()> {
        if let Some(core) = self.best_core(frame.state, world, units) {
            crate::world::blocks::storage::CoreBlock::request_spawn(
                world, units, combat, frame, &core, handle,
            )?;
        }
        Ok(())
    }
    pub fn after_sync(
        world: &mut World,
        units: &mut UnitWorld,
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

        let next = std::mem::replace(&mut player.unit, player.last_read_unit.clone());
        frame.set_player_unit(world, units, handle, next)?;
        // UnitChangeEvent can change the controlled unit before afterSync resumes.
        let player = frame.players.resolve_handle_mut(handle);
        player.last_read_unit = player.unit.clone();
        if let Some(reference) = &player.unit {
            drop(units.take_controller_ref(world, reference));
            units.with_unit_ref_mut_access(world, reference, |unit, _, units| {
                unit.aim(player.mouse_x, player.mouse_y, units, false);
                unit.control_weapons(player.shooting, player.shooting, units);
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
                units.controller_ref(world, reference)
            {
                self.last_command = controller.command;
            }
        }
        if let Some(reference) = &self.unit {
            units.reset_controller_ref(world, reference, rules)?;
            if let Some(command) = self.last_command {
                let mut controller = units.take_controller_ref(world, reference).unwrap();
                if let ControllerState::Command(controller) = controller.as_mut() {
                    let definition =
                        units.unit_type_ref(units.resolve_ref(world, reference, None).type_id);
                    controller.command(
                        command,
                        units.resolve_ref_mut(world, reference, None),
                        &definition,
                    );
                }
                units.put_controller_ref(world, reference, controller);
            }
        }
        self.unit = next;
        if let Some(reference) = &self.unit {
            drop(units.take_controller_ref(world, reference));
            let network_client = units.network_client;
            let unit = units.resolve_ref_mut(world, reference, None);
            unit.team = self.team;
            unit.controller = UnitControllerKind::Player(self.reference.clone());
            unit.local = self.local;
            if unit.is_remote() && !network_client {
                crate::io::entity_sync::snap_controlled_unit_interpolation(
                    unit,
                    crate::arc::util::Time::millis(),
                );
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
        self.preview_plan_tree = None;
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
    pub(crate) fn clear_preview_plans(&mut self) {
        if let Some(tree) = &mut self.preview_plan_tree {
            // Multiple commits may precede the next draw. Keep the group the
            // tree actually indexes, not an intermediate unrendered packet.
            tree.detached
                .get_or_insert_with(|| std::mem::take(&mut self.preview_plans_current));
        }
        self.preview_plans_current.clear();
    }
    pub fn preview_plans(&mut self, now_millis: i64) -> &[BuildPlan] {
        if now_millis - self.last_preview_plan_timestamp >= 100 && self.receiving_new_plan_group {
            self.receiving_new_plan_group = false;
            self.preview_plans_dirty = true;
            self.clear_preview_plans();
            self.preview_plans_current
                .append(&mut self.preview_plans_assembling);
        }
        &self.preview_plans_current
    }
    pub fn ip(&self) -> String {
        self.con.as_ref().map_or_else(|| "localhost".into(), |con| con.borrow().address.clone())
    }
    pub fn uuid(&self) -> String {
        self.con.as_ref().map_or_else(|| "[LOCAL]".into(), |con| con.borrow().uuid.clone())
    }
    pub fn usid(&self) -> String {
        self.con.as_ref().map_or_else(|| "[LOCAL]".into(), |con| con.borrow().usid.clone())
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
