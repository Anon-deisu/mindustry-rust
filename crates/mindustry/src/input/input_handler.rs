// Source: core/src/mindustry/input/InputHandler.java
use super::{
    DesktopInputEvent, command_selection_queries::is_commandable_building, placement::Placement,
    placement_chain, placement_hooks,
};
use crate::{
    ContentId, EntityId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, UnlockContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitWorld,
        comp::Player,
        entity_pool::EntityHandle,
        units::{BuildPlan, BuildPlanRef},
    },
    game::Teams,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    ui::fragments::block_config_fragment::{BlockConfigFragment, BuildingConfigContext},
    world::{
        TILE_SIZE,
        build::{Build, BuildContext, BuildEnvironment},
    },
};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub enum InputEvent {
    Withdraw {
        building: EntityId,
        player: EntityId,
        item: ContentId,
        requested: i32,
    },
    Deposit {
        building: EntityId,
        player: EntityId,
        item: ContentId,
        amount: i32,
    },
}

pub struct InputHandler {
    pub block: Option<ContentRef>,
    pub controlled_type: Option<ContentId>,
    pub control_groups: Vec<Option<Vec<i32>>>,
    pub logic_cutscene: bool,
    input_locks: Vec<Box<dyn Fn() -> bool>>,
    pub logic_hide_hud: bool,
    pub logic_cutscene_zoom: f32,
    pub recent_respawn_timer: f32,
    pub last_unit: Option<crate::entities::unit_ref::UnitRef>,
    pub spectating: Option<crate::entities::unit_ref::UnitRef>,
    pub logic_cam_pan: crate::arc::math::Vec2,
    pub logic_cam_speed: f32,
    pub last_plans: Vec<BuildPlanRef>,
    pub rotation: i32,
    pub override_line_rotation: bool,
    // InputHandler.PlaceLine.rotation survives calls when relativeTo returns -1.
    line_rotation: i32,
    pub command_mode: bool,
    pub command_units: super::CommandSelection,
    pub command_buildings: Vec<crate::world::BuildingRef>,
    pub command_rect: bool,
    pub command_rect_x: f32,
    pub command_rect_y: f32,
    pub tapped_one: bool,
    pub is_building: bool,
    pub build_was_auto_paused: bool,
    pub was_shooting: bool,
    pub dropping_item: bool,
    pub item_deposit_cooldown: f32,
    pub line_plans: Vec<BuildPlanRef>,
    pub select_plans: Vec<BuildPlanRef>,
    pub events: Vec<InputEvent>,
}
impl Default for InputHandler {
    fn default() -> Self {
        Self {
            block: None,
            controlled_type: None,
            control_groups: vec![None; 10],
            logic_cutscene: false,
            input_locks: Vec::new(),
            logic_hide_hud: false,
            logic_cutscene_zoom: -1.0,
            recent_respawn_timer: 0.0,
            last_unit: None,
            spectating: None,
            logic_cam_pan: crate::arc::math::Vec2::ZERO,
            logic_cam_speed: 0.1,
            last_plans: Vec::new(),
            rotation: 1,
            override_line_rotation: false,
            line_rotation: 0,
            command_mode: false,
            command_units: Default::default(),
            command_buildings: Vec::new(),
            command_rect: false,
            command_rect_x: 0.0,
            command_rect_y: 0.0,
            tapped_one: false,
            is_building: true,
            build_was_auto_paused: false,
            was_shooting: false,
            dropping_item: false,
            item_deposit_cooldown: 0.0,
            line_plans: Vec::new(),
            select_plans: Vec::new(),
            events: Vec::new(),
        }
    }
}
impl InputHandler {
    pub const MAX_LENGTH: i32 = 100;
    pub const ITEM_TRANSFER_RANGE: f32 = 220.0;
    pub const PLAYER_SELECT_RANGE: f32 = 11.0;
    pub const MOBILE_PLAYER_SELECT_RANGE: f32 = 17.0;

    /// Original InputHandler.inputLocks, including its two built-in live predicates.
    pub fn add_lock(&mut self, lock: impl Fn() -> bool + 'static) {
        self.input_locks.push(Box::new(lock));
    }
    pub fn locked(&self, renderer_is_cutscene: bool) -> bool {
        renderer_is_cutscene || self.logic_cutscene || self.input_locks.iter().any(|lock| lock())
    }

    pub fn clear_control_groups(&mut self) {
        self.control_groups.fill(None);
    }

    pub fn reset(&mut self, player: &mut Player) {
        self.logic_cutscene = false;
        self.logic_hide_hud = false;
        self.logic_cutscene_zoom = -1.0;
        self.command_buildings.clear();
        self.command_units.borrow_mut().clear();
        self.item_deposit_cooldown = 0.0;
        self.clear_control_groups();
        self.last_unit = None;
        self.last_plans.clear();
        player.shooting = false;
        player.ping_time = 0.0;
    }

    pub fn update_controlled_type(
        &mut self,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        delta: f32,
    ) {
        if !player.dead(world, units) {
            self.recent_respawn_timer -= delta / 70.0;
            if self.recent_respawn_timer <= 0.0 && !player.just_switched_from_current_unit() {
                self.controlled_type = Some(player.unit(world, units).unwrap().type_id);
            }
        }
    }

    /// Keep the preview queue in lockstep with the active builder, as
    /// InputHandler.update does before DesktopInput polls mouse input.
    pub fn sync_plans(&mut self, player: &Player, world: &mut World, units: &mut UnitWorld) {
        if !player.is_builder(world, units) {
            self.last_unit = player.unit.clone();
            return;
        }
        let Some(reference) = player.unit.clone() else {
            self.last_unit = None;
            return;
        };
        let current = units.resolve_ref(world, &reference, None);
        if self.last_unit.as_ref() != Some(&reference) && current.plans.len() <= 1 {
            let previous = self.last_plans.clone();
            if !previous.is_empty() {
                units.with_unit_ref_mut(world, &reference, |unit, _| {
                    unit.plans.extend(previous);
                });
            }
        }
        let current = units.resolve_ref(world, &reference, None);
        let changed = self.last_plans.len() != current.plans.len()
            || self
                .last_plans
                .first()
                .zip(current.plans.front())
                .is_some_and(|(old, new)| !old.ptr_eq(new));
        if changed {
            self.last_plans = current.plans.iter().cloned().collect();
        }
        self.last_unit = Some(reference);
    }

    pub fn update_state(&mut self, state: &crate::game::GameState) {
        if state.is_menu() {
            self.controlled_type = None;
            self.logic_cutscene = false;
            self.command_mode = false;
            self.command_rect = false;
        }
    }

    /// InputHandler.selectedUnit preserves the team tree's query order for ties.
    pub fn selected_unit(
        &self,
        x: f32,
        y: f32,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &crate::game::Rules,
    ) -> std::io::Result<Option<crate::entities::unit_ref::UnitRef>> {
        let mut closest = None;
        let mut closest_distance = 0.0;
        for reference in units.units_in_rect(
            world,
            Some(player.team),
            crate::arc::math::Rect::new(x - 40.0, y - 40.0, 80.0, 80.0),
        ) {
            let unit = units.resolve_ref(world, &reference, None);
            if !unit.within(x, y, 40.0 + unit.hit_size / 2.0)
                || !unit.is_valid()
                || !unit.is_ai()
                || !super::remote_control::player_controllable(world, units, &reference)
            {
                continue;
            }
            let distance = (unit.x - x).powi(2) + (unit.y - y).powi(2);
            if closest.is_none() || distance < closest_distance {
                closest = Some(reference);
                closest_distance = distance;
            }
        }
        if let Some(reference) = closest {
            let unit = units.resolve_ref(world, &reference, None);
            if unit.hitbox.hitbox(unit.x, unit.y).grow(6.0).contains(x, y) {
                return Ok(Some(reference));
            }
        }
        if let Some(building) = world
            .build_world(x, y)
            .filter(|build| build.team == player.team)
            .map(|build| build.id)
        {
            let unit = crate::core::runtime_context::RuntimePlayerUnitResolver
                .controllable_block_unit(world, units, building, rules)?;
            if let Some(unit) = unit {
                if player.unit.as_ref() != Some(&unit)
                    && units.resolve_ref(world, &unit, None).is_ai()
                {
                    return Ok(Some(unit));
                }
            }
        }
        Ok(None)
    }

    pub fn selected_control_build(
        &self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        state: &crate::game::GameState,
    ) -> std::io::Result<Option<crate::world::BuildingRef>> {
        let Some(building) = world.build_world(x, y) else {
            return Ok(None);
        };
        if !player.dead(world, units)
            && super::remote_control::can_control_select(
                world,
                units,
                state,
                &building.reference,
                player.unit.as_ref().unwrap(),
            )?
            && building.team == player.team
        {
            Ok(Some(building.reference.clone()))
        } else {
            Ok(None)
        }
    }

    /// SaveLoadEvent checks the loaded controlled type against canonical groups.
    pub fn check_unit(
        controlled_type: Option<ContentId>,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        player: &crate::entities::entity_pool::EntityHandle,
    ) -> std::io::Result<()> {
        let Some(controlled_type) = controlled_type else {
            return Ok(());
        };
        if !units.unit_type(controlled_type).player_controllable {
            return Ok(());
        }
        let current = frame.players.resolve_handle(player);
        let (team, x, y) = (current.team, current.x, current.y);
        let mut closest = None;
        let mut closest_distance = 0.0;
        let group = units.unit_group.clone();
        let mut index = 0;
        while index < group.size() {
            let reference = group.index(index);
            index += 1;
            let unit = units.resolve_ref(world, &reference, None);
            if unit.is_player() || unit.type_id != controlled_type || unit.dead || unit.team != team
            {
                continue;
            }
            let distance = (unit.x - x).powi(2) + (unit.y - y).powi(2);
            if closest.is_none() || distance < closest_distance {
                closest = Some(reference);
                closest_distance = distance;
            }
        }
        if closest.is_none() && controlled_type == crate::content::UnitTypes::BLOCK {
            if let Some(id) = world.build_world(x, y).map(|building| building.id) {
                closest = crate::core::runtime_context::RuntimePlayerUnitResolver
                    .controllable_block_unit(world, units, id, &frame.state.rules)?;
            }
        }
        if let Some(reference) = closest {
            if frame.services.net.client() {
                crate::input::remote_control::call_unit_control(
                    frame,
                    world,
                    units,
                    combat,
                    Some(player.id()),
                    Some(&reference),
                )?;
            } else {
                drop(units.take_controller_ref(world, &reference));
                units.resolve_ref_mut(world, &reference, None).controller =
                    crate::entities::units::unit_controller::UnitControllerKind::Player(
                        player.id(),
                    );
                frame.set_player_unit(world, units, player, Some(reference))?;
            }
        }
        Ok(())
    }

    pub fn can_mine(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        mouse_captured: bool,
        double_tap_mine: bool,
    ) -> bool {
        if mouse_captured || player.dead(world, units) {
            return false;
        }
        let unit = player.unit(world, units).unwrap();
        let definition = units.unit_type(unit.type_id);
        let tile = tile.and_then(|position| world.tile_at(position));
        if !unit.valid_mine(tile, true, definition, world) {
            return false;
        }
        let tile = tile.unwrap();
        let item = unit.get_mine_result(Some(tile), definition, world).unwrap();
        let overlay = world.resolve_block(&tile.overlay);
        unit.accepts_item(item, definition)
            && !(!double_tap_mine
                && world.resolve_block(&tile.floor).player_unmineable
                && overlay.item_drop.is_none())
            && !(!double_tap_mine && overlay.player_unmineable && overlay.item_drop.is_some())
    }

    pub fn try_begin_mine(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        mouse_captured: bool,
        double_tap_mine: bool,
    ) -> bool {
        if self.can_mine(tile, player, world, units, mouse_captured, double_tap_mine) {
            player.unit_mut(world, units).unwrap().mine_tile = tile;
            return true;
        }
        false
    }

    pub fn try_stop_mine(
        &self,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        state: &crate::game::GameState,
    ) -> bool {
        if !player.dead(world, units) {
            let unit = player.unit(world, units).unwrap();
            if unit.mining(
                units.unit_type(unit.type_id),
                world,
                &state.rules,
                state.is_editor(),
            ) {
                player.unit_mut(world, units).unwrap().mine_tile = None;
                return true;
            }
        }
        false
    }

    pub fn try_stop_mine_at(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
    ) -> bool {
        if !player.dead(world, units) {
            let unit = player.unit_mut(world, units).unwrap();
            if unit.mine_tile == tile {
                unit.mine_tile = None;
                return true;
            }
        }
        false
    }

    /// Authoritative requestItem/takeItems path. Network RPC validation is
    /// performed by the server before invoking the same inventory mutation.
    pub fn request_item(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        player_handle: &EntityHandle,
        building: EntityId,
        item: ContentId,
        amount: i32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<i32> {
        let Some(build) = world.buildings.get(&building) else {
            return Ok(0);
        };
        let reference = build.object_ref();
        self.request_item_ref(world, units, player_handle, &reference, item, amount, frame)
    }

    pub fn request_item_ref(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        player_handle: &EntityHandle,
        building: &crate::world::BuildingRef,
        item: ContentId,
        amount: i32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<i32> {
        let build = world.resolve_building_ref(units, building, None);
        if amount <= 0 {
            return Ok(0);
        }
        if frame.services.net.client() {
            frame
                .services
                .net
                .send_rpc(&RpcPacket::new(RpcId::RequestItem, |out| {
                    out.write_i32(build.tile)?;
                    out.write_i16(item)?;
                    out.write_i32(amount)
                })?)?;
            return Ok(0);
        }
        let player = frame.players.resolve_handle(player_handle);
        if !crate::game::Teams::can_interact(player.team, build.team)
            || (player.x - build.x).powi(2) + (player.y - build.y).powi(2)
                > Self::ITEM_TRANSFER_RANGE.powi(2)
            || player.dead(world, units)
        {
            return Ok(0);
        }
        let reference = building.clone();
        let target_unit = player.unit(world, units).unwrap().unit_ref();
        let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
        let accepted = player
            .unit(world, units)
            .unwrap()
            .max_accepted(item, &definition)
            .min(amount);
        let removed = crate::world::blocks::distribution::stack_refs::remove_stack_ref(
            world,
            &mut UnitCombatAccess::new(units),
            frame,
            &reference,
            item,
            accepted,
            None,
            None,
        );
        if removed > 0 {
            units
                .resolve_ref_mut(world, &target_unit, None)
                .add_item(item, removed, &definition);
            use crate::entities::{
                comp::miner_comp::MiningTask, simulation_timers::SimulationTask,
            };
            for index in 0..(removed / 3).clamp(1, 8) {
                world.timers.run(
                    index as f32 * 3.0,
                    SimulationTask::Mining(MiningTask::TakeEffect {
                        building: reference.clone(),
                        unit: target_unit.clone(),
                        item,
                    }),
                );
            }
        }
        self.events.push(InputEvent::Withdraw {
            building: building.current_id(),
            player: frame.players.resolve_handle(player_handle).id,
            item,
            requested: amount,
        });
        Ok(removed)
    }

    /// transferInventory/transferItemTo share the canonical building subclass
    /// acceptStack/handleStack dispatch, including turret ammunition.
    pub fn transfer_inventory(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        player_handle: &EntityHandle,
        building: EntityId,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<i32> {
        let player = frame.players.resolve_handle(player_handle);
        let Some(build) = world.buildings.get(&building) else {
            return Ok(0);
        };
        if (player.x - build.x).powi(2) + (player.y - build.y).powi(2)
            > Self::ITEM_TRANSFER_RANGE.powi(2)
            || build.items.is_none()
            || player.dead(world, units)
            || !world.allow_deposit(build, &frame.state.rules)
        {
            return Ok(0);
        }
        if frame.services.net.client() {
            frame
                .services
                .net
                .send_rpc(&RpcPacket::new(RpcId::TransferInventory, |out| {
                    out.write_i32(build.tile)
                })?)?;
            return Ok(0);
        }
        let reference = build.object_ref();
        let unit = player.unit(world, units).unwrap();
        let (item, amount, x, y, team) = (
            unit.stack.item,
            unit.stack.amount,
            unit.x,
            unit.y,
            unit.team,
        );
        let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
            world,
            &UnitCombatAccess::new(units),
            frame,
            &reference,
            item,
            amount,
            Some(team),
            None,
            None,
        );
        let unit = player.unit_mut(world, units).unwrap();
        unit.stack.amount = (unit.stack.amount - accepted).max(0);
        use crate::entities::{comp::miner_comp::MiningTask, simulation_timers::SimulationTask};
        for index in 0..(accepted / 3).clamp(1, 8) {
            world.timers.run(
                index as f32 * 3.0,
                SimulationTask::Mining(MiningTask::DepositEffect {
                    building: reference.clone(),
                    item,
                    amount: accepted,
                    x,
                    y,
                }),
            );
        }
        if accepted > 0 {
            crate::world::blocks::distribution::stack_refs::handle_stack_ref(
                world,
                combat,
                &mut UnitCombatAccess::new(units),
                frame,
                &reference,
                item,
                accepted,
                Some(team),
                None,
                None,
            )?;
        }
        self.events.push(InputEvent::Deposit {
            building,
            player: frame.players.resolve_handle(player_handle).id,
            item,
            amount: accepted,
        });
        Ok(accepted)
    }
    pub fn drop_item(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        player_handle: &EntityHandle,
        angle: f32,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle(player_handle).id;
        crate::net::input_calls::call_input(
            frame,
            world,
            units,
            combat,
            Some(player),
            crate::net::input_calls::InputCall::DropItem { angle },
        )
    }
    /// InputHandler.tileTapped: selected building arbitration precedes opening
    /// another actor, inventory selection, mining, and shooting.
    pub(crate) fn tile_tapped(
        &mut self,
        building: Option<EntityId>,
        player: &Player,
        world: &World,
        config: &mut BlockConfigFragment,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        pointer: [f32; 2],
        events: &mut Vec<DesktopInputEvent>,
    ) -> bool {
        config.plan_config.hide();
        let Some(id) = building else {
            events.push(DesktopInputEvent::HideInventory);
            config.hide_config();
            self.command_buildings.clear();
            return false;
        };
        let building = &world.buildings[&id];
        let block = world.resolve_block(&building.block);
        let interactable = Teams::can_interact(player.team, building.team);
        let mut consumed = false;
        if self.command_mode && is_commandable_building(world, building, &context.game.rules) {
            consumed = true;
        } else if block.configurable && interactable {
            consumed = true;
            if !config.is_shown() || config.on_configure_build_tapped(world, id, context) {
                if config.show_config(world, id, unlocks, context) {
                    config.play_ui_sound(id, block.configure_sound.clone());
                }
            }
        } else if !config.has_config_mouse(pointer) {
            if config.is_shown() && config.on_configure_build_tapped(world, id, context) {
                consumed = true;
                config.hide_config();
            }
            consumed |= config.is_shown();
        }
        if !consumed && interactable {
            events.push(DesktopInputEvent::TappedBuilding(
                building.reference.clone(),
            ));
        }
        let mut showed_inventory = false;
        if interactable && block.consumes_tap {
            consumed = true;
        } else if interactable
            && block.synthetic()
            && (!consumed || block.allow_config_inventory)
            && block.has_items
            && building
                .items
                .as_ref()
                .is_some_and(|items| items.total() > 0)
        {
            events.push(DesktopInputEvent::ShowInventory(id));
            consumed = true;
            showed_inventory = true;
        }
        if !showed_inventory {
            events.push(DesktopInputEvent::HideInventory);
        }
        consumed
    }

    pub fn can_tap_player(
        &self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        self.can_tap_player_in_range(x, y, player, world, units, Self::PLAYER_SELECT_RANGE)
    }
    pub(super) fn can_tap_player_in_range(
        &self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        range: f32,
    ) -> bool {
        (player.x - x).powi(2) + (player.y - y).powi(2) < range.powi(2)
            && !player.dead(world, units)
            && player.unit(world, units).unwrap().stack.amount > 0
            && self.block.is_none()
    }
    pub fn try_tap_player(
        &mut self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        self.try_tap_player_in_range(x, y, player, world, units, Self::PLAYER_SELECT_RANGE)
    }
    pub(super) fn try_tap_player_in_range(
        &mut self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        range: f32,
    ) -> bool {
        if !self.can_tap_player_in_range(x, y, player, world, units, range) {
            return false;
        }
        self.dropping_item = true;
        true
    }
    pub fn can_deposit_item(
        &self,
        building: &crate::world::Building,
        world: &World,
        rules: &crate::game::Rules,
    ) -> bool {
        let cooldown = world.resolve_block(&building.block).deposit_cooldown;
        if cooldown >= 0.0 {
            self.item_deposit_cooldown - rules.item_deposit_cooldown <= -cooldown
        } else {
            self.item_deposit_cooldown <= 0.0
        }
    }
    pub fn try_drop_items(
        &mut self,
        building: Option<EntityId>,
        x: f32,
        y: f32,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        paused: bool,
    ) -> std::io::Result<()> {
        self.try_drop_items_in_range(
            building,
            x,
            y,
            player_handle,
            world,
            units,
            combat,
            frame,
            paused,
            Self::PLAYER_SELECT_RANGE,
        )
    }
    pub(super) fn try_drop_items_in_range(
        &mut self,
        building: Option<EntityId>,
        x: f32,
        y: f32,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        paused: bool,
        range: f32,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle(player_handle);
        if player.dead(world, units) {
            return Ok(());
        }
        if !self.dropping_item
            || player.unit(world, units).unwrap().stack.amount <= 0
            || self.can_tap_player_in_range(x, y, player, world, units, range)
            || paused
        {
            self.dropping_item = false;
            return Ok(());
        }
        self.dropping_item = false;
        let unit = &player.unit(world, units).unwrap();
        let stack = unit.stack;
        let valid = building
            .and_then(|id| world.buildings.get(&id))
            .is_some_and(|build| {
                crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                    world,
                    &UnitCombatAccess::new(units),
                    frame,
                    &build.object_ref(),
                    stack.item,
                    stack.amount,
                    Some(player.team),
                    None,
                    None,
                ) > 0
                    && crate::game::Teams::can_interact(player.team, build.team)
                    && world.resolve_block(&build.block).has_items
            });
        if valid {
            let id = building.unwrap();
            let build = &world.buildings[&id];
            if world.allow_deposit(build, &frame.state.rules)
                && self.can_deposit_item(build, world, &frame.state.rules)
            {
                self.transfer_inventory(world, units, player_handle, id, combat, frame)?;
                self.item_deposit_cooldown = frame.state.rules.item_deposit_cooldown;
            }
        } else {
            let angle = crate::arc::math::Angles::angle(x - player.x, y - player.y);
            self.drop_item(world, units, combat, frame, player_handle, angle)?;
        }
        Ok(())
    }
    pub fn is_placing(&self) -> bool {
        self.block.is_some()
    }
    pub fn select_block(&mut self, block: Option<ContentRef>) {
        self.block = block;
        self.line_plans.clear();
    }
    pub fn tile_position(&self, world: &World, x: f32, y: f32, breaking: bool) -> (i32, i32) {
        let offset = if breaking {
            0.0
        } else {
            self.block
                .as_ref()
                .map_or(0.0, |block| world.resolve_block(block).offset)
        };
        (World::to_tile(x - offset), World::to_tile(y - offset))
    }
    pub fn valid_place(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        x: i32,
        y: i32,
        id: &ContentRef,
        rotation: i32,
        ignore_units: bool,
    ) -> bool {
        self.valid_place_except(context, player, x, y, id, rotation, ignore_units, None)
    }
    pub(super) fn valid_place_except(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        x: i32,
        y: i32,
        id: &ContentRef,
        rotation: i32,
        ignore_units: bool,
        ignore: Option<&BuildPlanRef>,
    ) -> bool {
        let valid = if ignore_units {
            Build::valid_place_ignore_units(context, id, player.team, x, y, rotation, true, true)
        } else {
            Build::valid_place(context, id, player.team, x, y, rotation, true, true)
        };
        if !valid {
            return false;
        }
        let block = context.world.resolve_block(id);
        let bounds = Build::bounds(block, x, y);
        if let Some(unit) = player.unit(context.world, context.units) {
            if player.is_builder(context.world, context.units) {
                for plan in &unit.plans {
                    if plan.is_null() || ignore.is_some_and(|other| plan.ptr_eq(other)) {
                        continue;
                    }
                    let plan = plan.borrow();
                    if plan.breaking {
                        continue;
                    }
                    let replace = Build::can_replace(
                        context.world,
                        block,
                        context.world.resolve_block(plan.block.as_ref().unwrap()),
                    ) && plan.x == x
                        && plan.y == y;
                    if !replace && plan.bounds(context.world).overlaps(bounds) {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub fn plan_at<'a>(
        &'a self,
        player: &Player,
        units: &'a UnitWorld,
        world: &'a World,
        x: i32,
        y: i32,
        size: i32,
    ) -> Option<&'a BuildPlanRef> {
        self.plan_at_except(player, units, world, x, y, size, None)
    }
    pub(super) fn plan_at_except<'a>(
        &'a self,
        player: &Player,
        units: &'a UnitWorld,
        world: &'a World,
        x: i32,
        y: i32,
        size: i32,
        skip: Option<&BuildPlanRef>,
    ) -> Option<&'a BuildPlanRef> {
        let offset = ((size + 1) % 2) as f32 * TILE_SIZE / 2.0;
        let width = size as f32 * TILE_SIZE;
        let bounds = crate::arc::math::geom::Rect::new(
            x as f32 * TILE_SIZE + offset - width / 2.0,
            y as f32 * TILE_SIZE + offset - width / 2.0,
            width,
            width,
        );
        let overlaps = |plan: &&BuildPlanRef| {
            if skip.is_some_and(|other| plan.ptr_eq(other)) {
                return false;
            }
            let plan = plan.borrow();
            let Some(tile) = plan.tile(world) else {
                return false;
            };
            let block = world.resolve_block(if plan.breaking {
                &tile.block
            } else {
                plan.block.as_ref().unwrap()
            });
            Build::bounds(block, plan.x, plan.y).overlaps(bounds)
        };
        if let Some(unit) = player.unit(world, units) {
            if let Some(plan) = unit
                .plans
                .iter()
                .find(|plan| !plan.is_null() && overlaps(plan))
            {
                return Some(plan);
            }
        }
        self.select_plans.iter().find(overlaps)
    }
    pub fn flush_plans(
        &self,
        plans: &[BuildPlanRef],
        reverse: bool,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> usize {
        if !player.is_builder(world, units) {
            return 0;
        }
        let reference = player.unit.as_ref().unwrap();
        let mut inserted = 0;
        let order: Vec<_> = if reverse {
            (0..plans.len()).rev().collect()
        } else {
            (0..plans.len()).collect()
        };
        for index in order {
            let plan = plans[index].borrow();
            let Some(id) = &plan.block else { continue };
            if self.valid_place(
                &environment.context(world, units),
                player,
                plan.x,
                plan.y,
                id,
                plan.rotation,
                true,
            ) {
                let unit_type = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
                units.with_unit_ref_mut(world, reference, |unit, world| {
                    unit.add_build(plan.copy(), !reverse, &unit_type, world);
                });
                inserted += 1;
            }
        }
        inserted
    }
    pub fn break_block(
        &self,
        x: i32,
        y: i32,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> bool {
        if !player.is_builder(world, units)
            || !Build::valid_break(&environment.context(world, units), player.team, x, y)
        {
            return false;
        }
        let tile = world.tile_building(x, y).unwrap();
        let plan = BuildPlan::breaking(tile.x as i32, tile.y as i32, world);
        let reference = player.unit.as_ref().unwrap();
        let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
        units.with_unit_ref_mut(world, reference, |unit, world| {
            unit.add_build(plan, true, &definition, world);
        });
        true
    }
    pub fn remove_selection(
        &mut self,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> usize {
        self.remove_selection_with_max(
            x,
            y,
            x2,
            y2,
            player,
            world,
            units,
            environment,
            Self::MAX_LENGTH,
        )
    }
    pub fn remove_selection_with_max(
        &mut self,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        max_length: i32,
    ) -> usize {
        let area = Placement::normalize_area(x, y, x2, y2, self.rotation, false, max_length);
        let mut found = HashSet::new();
        let mut count = 0;
        for dx in 0..=(area.x2 - area.x).abs() {
            for dy in 0..=(area.y2 - area.y).abs() {
                if let Some(tile) =
                    world.tile_building(x + dx * (x2 - x).signum(), y + dy * (y2 - y).signum())
                {
                    if found.insert(tile.pos())
                        && self.break_block(
                            tile.x as i32,
                            tile.y as i32,
                            player,
                            world,
                            units,
                            environment,
                        )
                    {
                        count += 1;
                    }
                }
            }
        }
        // Cancelling an unstarted placement in a remove selection is separate
        // from deconstructing an existing building.
        let bounds = crate::arc::math::geom::Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        if let Some(reference) = &player.unit {
            units.with_unit_ref_mut(world, reference, |unit, world| {
                unit.plans.retain(|plan| {
                    let plan = plan.borrow();
                    plan.breaking || !plan.bounds(world).overlaps(bounds)
                });
            });
        }
        count
    }

    /// Remove the team's pending rebuild plans covered by a desktop
    /// deconstruction drag.  InputHandler.java removes these alongside the
    /// player's local queue; keeping the operation separate lets callers drop
    /// the immutable BuildEnvironment borrow before mutating GameState.
    pub fn remove_team_plans(
        &self,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        team: crate::TeamId,
        state: &mut crate::game::GameState,
        world: &World,
    ) -> usize {
        self.remove_team_plan_positions(x, y, x2, y2, team, state, world)
            .len()
    }

    /// Remove covered team rebuild plans and return their original wire positions.
    /// Mobile break selection sends these positions through InputCall::DeletePlans.
    pub fn remove_team_plan_positions(
        &self,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        team: crate::TeamId,
        state: &mut crate::game::GameState,
        world: &World,
    ) -> Vec<i32> {
        let area = Placement::normalize_area(x, y, x2, y2, self.rotation, false, Self::MAX_LENGTH);
        let bounds = crate::arc::math::geom::Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        let mut plans = state.teams.get_mut(team).plans.borrow_mut();
        let mut removed = Vec::new();
        plans.retain(|plan| {
            let (overlaps, position) = {
                let value = plan.borrow();
                (
                    Build::bounds(
                        world.resolve_block(&value.block),
                        value.x as i32,
                        value.y as i32,
                    )
                    .overlaps(bounds),
                    crate::arc::math::geom::Point2::pack(value.x as i32, value.y as i32),
                )
            };
            if overlaps {
                removed.push(position);
                plan.borrow_mut().removed = true;
            }
            !overlaps
        });
        removed
    }
    pub fn update_line(
        &mut self,
        world: &World,
        units: &UnitWorld,
        environment: &BuildEnvironment<'_>,
        team: crate::TeamId,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        diagonal: bool,
        mobile: bool,
        swap_diagonal: bool,
        conveyor_pathfinding: bool,
        block_replace: bool,
    ) {
        self.line_plans.clear();
        let Some(id) = self.block.as_ref() else {
            return;
        };
        let block = world.resolve_block(id);
        let diagonal = (diagonal != (mobile && swap_diagonal)) != block.swap_diagonal_placement;
        let start = world.tile(x, y).and_then(|tile| tile.build.as_ref());
        let end = world.tile(x2, y2).and_then(|tile| tile.build.as_ref());
        let mut points = if diagonal && block.allow_diagonal {
            if start.is_some_and(|reference| placement_chain::is_chained(world, units, reference))
                && end.is_some_and(|reference| placement_chain::is_chained(world, units, reference))
                && Build::can_replace(
                    world,
                    block,
                    world.resolve_block(
                        &world.resolve_building_ref(units, end.unwrap(), None).block,
                    ),
                )
                && Build::can_replace(
                    world,
                    block,
                    world.resolve_block(
                        &world
                            .resolve_building_ref(units, start.unwrap(), None)
                            .block,
                    ),
                )
            {
                Placement::upgrade_line(world, units, Some(id), conveyor_pathfinding, x, y, x2, y2)
            } else {
                Placement::pathfind_line(
                    world,
                    Some(id),
                    block.conveyor_placement,
                    conveyor_pathfinding,
                    x,
                    y,
                    x2,
                    y2,
                )
            }
        } else if block.allow_rectangle_placement {
            Placement::normalize_rectangle(x, y, x2, y2, block.size)
        } else {
            Placement::normalize_line(x, y, x2, y2)
        };
        let mut end_rotation = -1;
        if points.len() > 1
            && end.is_some_and(|reference| placement_chain::is_chained(world, units, reference))
        {
            let previous = points[points.len() - 2];
            if !world
                .tile(previous.x, previous.y)
                .and_then(|tile| tile.build.as_ref())
                .is_some_and(|reference| placement_chain::is_chained(world, units, reference))
            {
                end_rotation = world
                    .resolve_building_ref(units, end.unwrap(), None)
                    .rotation;
            }
        }
        if let Some(definition) = world.logistics.definitions.get(&id.object_id()) {
            let definition = definition.borrow();
            if let crate::world::blocks::distribution::runtime::LogisticsBlock::BeamNode(config) =
                &*definition
            {
                let context = environment.context(world, units);
                crate::world::blocks::power::beam_placement::change_placement_path(
                    &mut points,
                    config.range,
                    block.size,
                    diagonal,
                    |point| {
                        Build::valid_place(
                            &context,
                            id,
                            team,
                            point.x,
                            point.y,
                            self.rotation,
                            true,
                            true,
                        )
                    },
                );
            }
            if let Some(config) = definition.power_node() {
                let context = environment.context(world, units);
                config.change_placement_path(world, block, &mut points, |point| {
                    Build::valid_place(
                        &context,
                        id,
                        team,
                        point.x,
                        point.y,
                        self.rotation,
                        true,
                        true,
                    )
                });
            }
        }
        let bridge_range =
            world
                .logistics
                .definitions
                .get(&id.object_id())
                .and_then(|definition| {
                    use crate::world::blocks::distribution::runtime::LogisticsBlock;
                    match &*definition.borrow() {
                        LogisticsBlock::ItemBridge(config) => Some(config.range),
                        LogisticsBlock::BufferedItemBridge(config) => Some(config.bridge.range),
                        LogisticsBlock::LiquidBridge(config) => Some(config.bridge.range),
                        definition => definition.direction_bridge().map(|bridge| bridge.range),
                    }
                });
        if let Some(range) = bridge_range {
            let context = environment.context(world, units);
            Placement::calculate_nodes(
                &mut points,
                |point| {
                    Build::valid_place(
                        &context,
                        id,
                        team,
                        point.x,
                        point.y,
                        self.rotation,
                        true,
                        true,
                    )
                },
                |point, other| (point.x - other.x).abs().max((point.y - other.y).abs()) <= range,
            );
        }
        if let Some(definition) = world.processors.definitions.get(&id.object_id()) {
            let definition = definition.borrow();
            if let crate::world::blocks::logic::runtime::LogicDefinition::Light(light) =
                &*definition
            {
                let context = environment.context(world, units);
                light.change_placement_path(&mut points, |point| {
                    Build::valid_place(
                        &context,
                        id,
                        team,
                        point.x,
                        point.y,
                        self.rotation,
                        true,
                        true,
                    )
                });
            }
        }
        let mut base_rotation = self.rotation;
        if !self.override_line_rotation || diagonal {
            base_rotation = if x == x2 && y == y2 {
                self.rotation
            } else {
                ((crate::arc::math::Angles::angle((x2 - x) as f32, (y2 - y) as f32) + 45.0) / 90.0)
                    as i32
                    % 4
            };
        }
        let mut previous_bounds = crate::arc::math::geom::Rect::new(-1.0, -1.0, 0.0, 0.0);
        for (index, point) in points.iter().enumerate() {
            let bounds = Build::bounds(block, point.x, point.y);
            if bounds.overlaps(previous_bounds) {
                continue;
            }
            if (!self.override_line_rotation || diagonal)
                && !(block.ignore_line_rotation && !mobile)
            {
                let direction = if index + 1 < points.len() {
                    let next = points[index + 1];
                    crate::world::Tile::relative(point.x, point.y, next.x, next.y) as i32
                } else if end_rotation != -1 {
                    end_rotation
                } else if block.conveyor_placement && index > 0 {
                    let previous = points[index - 1];
                    crate::world::Tile::relative(previous.x, previous.y, point.x, point.y) as i32
                } else {
                    base_rotation
                };
                if direction != -1 {
                    self.line_rotation = direction;
                }
            } else {
                self.line_rotation = self.rotation;
            }
            self.rotation = self.line_rotation;
            let mut plan = BuildPlan::configured(
                point.x,
                point.y,
                self.line_rotation,
                block,
                block.next_config(),
            );
            plan.anim_scale = 1.0;
            self.line_plans.push(plan.into());
            previous_bounds = bounds;
        }
        if block_replace {
            let context = environment.context(world, units);
            for plan in &self.line_plans {
                let replacement =
                    placement_hooks::get_replacement(&context, plan, &self.line_plans);
                if world.resolve_block(&replacement).unlocked_now_rules(
                    environment.state.is_campaign(),
                    units.network_client,
                    &environment.state.rules.researched,
                ) {
                    plan.borrow_mut().block = Some(replacement);
                }
            }
            if let Some(bridge) = placement_hooks::bridge_spec(&context, id) {
                Placement::calculate_bridges(&mut self.line_plans, &context, team, &bridge);
            }
            placement_hooks::handle_direct_placement_line(world, id, &self.line_plans);
        }
    }
}
