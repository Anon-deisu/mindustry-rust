// Source: core/src/mindustry/input/InputHandler.java
// Source: core/src/mindustry/entities/Units.java:340-355
use super::{
    DesktopInputEvent, command_selection_queries::is_commandable_building, placement::Placement,
    placement_chain, placement_hooks,
};
use crate::{
    ContentId, EntityId, TilePosition,
    arc::{
        events::EventListener,
        math::{
            Vec2,
            geom::{QuadTree, Rect},
        },
        util::Interval,
    },
    core::{
        World,
        runtime_context::UnitFrameContext,
        simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    },
    ctype::{ContentRef, ContentValue, RuntimeUnlockContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitRef, UnitWorld,
        comp::Player,
        entity_pool::EntityHandle,
        units::{BuildPlan, BuildPlanRef, UnitControllerKind},
    },
    game::{Teams, event_type::UnitDestroyEvent},
    net::payload_calls::call_transfer_inventory,
    ui::fragments::block_config_fragment::{BlockConfigFragment, BuildingConfigContext},
    world::{
        TILE_SIZE,
        build::{Build, BuildContext, BuildEnvironment},
        meta::VisibilityContext,
    },
};
use std::cell::RefCell;

/// A live input action can enter the simulation (e.g. tileConfig) before
/// the rest of the same desktop poll or mobile gesture runs.
pub(super) struct InputWorld<'a, 'frame, 'services> {
    pub player: &'a EntityHandle,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}

/// Indices retain the plan objects inserted this frame, not their positions
/// in the builder's queue. A moved plan still supplies its live hitbox.
pub(super) struct PlanTree {
    pub tree: QuadTree<usize>,
    pub plans: Vec<BuildPlanRef>,
}

impl PlanTree {
    fn new(bounds: Rect) -> Self {
        Self {
            tree: QuadTree::new(bounds),
            plans: Vec::new(),
        }
    }

    fn clear(&mut self) {
        self.tree.clear();
        self.plans.clear();
    }

    fn resize(&mut self, world: &World) {
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        if self.tree.bounds != bounds {
            *self = Self::new(bounds);
        }
    }

    fn insert(&mut self, reference: BuildPlanRef, world: &World) {
        let index = self.plans.len();
        self.plans.push(reference);
        self.tree
            .insert(index, &mut |i| self.plans[i].borrow().hitbox(world));
    }
}

#[derive(Clone, Copy)]
struct QueryTree<'a> {
    world: &'a World,
    index: &'a QuadTree<usize>,
    plans: &'a [&'a BuildPlan],
}

impl<'a> QueryTree<'a> {
    fn find(
        self,
        bounds: Rect,
        check: &mut impl FnMut(&'a BuildPlan) -> bool,
    ) -> Option<&'a BuildPlan> {
        self.index
            .find(
                bounds,
                &mut |i| self.plans[i].hitbox(self.world),
                &mut |i| check(self.plans[i]),
            )
            .map(|i| self.plans[i])
    }
}

/// InputHandler.QueryEachable searches tree nodes in the requested square,
/// but checks each intervening Seq in full. A false predicate continues the
/// scan, as required by Autotiler and DirectionBridge.
#[derive(Clone, Copy)]
pub struct QueryEachable<'a> {
    first: Option<QueryTree<'a>>,
    sequence: &'a [&'a BuildPlan],
    selected: Option<QueryTree<'a>>,
}

impl<'a> QueryEachable<'a> {
    pub fn sequence(plans: &'a [&'a BuildPlan]) -> Self {
        Self {
            first: None,
            sequence: plans,
            selected: None,
        }
    }

    pub(crate) fn indexed(
        world: &'a World,
        index: &'a QuadTree<usize>,
        plans: &'a [&'a BuildPlan],
    ) -> Self {
        Self {
            first: Some(QueryTree { world, index, plans }),
            sequence: &[],
            selected: None,
        }
    }

    pub fn find(
        self,
        x: i32,
        y: i32,
        size: i32,
        mut check: impl FnMut(&'a BuildPlan) -> bool,
    ) -> Option<&'a BuildPlan> {
        let side = size as f32 * TILE_SIZE;
        let bounds = Rect::new(
            x as f32 * TILE_SIZE - side / 2.0,
            y as f32 * TILE_SIZE - side / 2.0,
            side,
            side,
        );
        if let Some(plan) = self.first.and_then(|tree| tree.find(bounds, &mut check)) {
            return Some(plan);
        }
        for &plan in self.sequence {
            if check(plan) {
                return Some(plan);
            }
        }
        self.selected.and_then(|tree| tree.find(bounds, &mut check))
    }
}

pub struct InputHandler {
    pub(super) mobile_platform: bool,
    // ResetEvent is dispatched through the active handler, including when
    // SaveClient has borrowed it without the rest of DesktopInput.
    pub(super) should_shoot: bool,
    pub(super) deleting: bool,
    pub controlled_type: Option<ContentId>,
    control_interval: Interval,
    pub control_groups: Vec<Option<Vec<i32>>>,
    pub logic_cutscene: bool,
    input_locks: Vec<Box<dyn Fn() -> bool>>,
    pub logic_hide_hud: bool,
    pub logic_cutscene_zoom: f32,
    pub recent_respawn_timer: f32,
    pub last_unit: Option<crate::entities::unit_ref::UnitRef>,
    pub spectating: Option<crate::entities::unit_ref::UnitRef>,
    pub logic_cam_pan: Vec2,
    pub logic_cam_speed: f32,
    pub last_plans: Vec<BuildPlanRef>,
    pub(super) player_plan_tree: RefCell<PlanTree>,
    select_plan_tree: PlanTree,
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
}
impl Default for InputHandler {
    fn default() -> Self {
        Self {
            mobile_platform: false,
            should_shoot: false,
            deleting: false,
            controlled_type: None,
            control_interval: Interval::default(),
            control_groups: vec![None; 10],
            logic_cutscene: false,
            input_locks: Vec::new(),
            logic_hide_hud: false,
            logic_cutscene_zoom: -1.0,
            recent_respawn_timer: 0.0,
            last_unit: None,
            spectating: None,
            logic_cam_pan: Vec2::ZERO,
            logic_cam_speed: 0.1,
            last_plans: Vec::new(),
            player_plan_tree: RefCell::new(PlanTree::new(Rect::default())),
            select_plan_tree: PlanTree::new(Rect::default()),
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
        }
    }
}
impl InputHandler {
    pub const MAX_LENGTH: i32 = 100;
    pub const ITEM_TRANSFER_RANGE: f32 = 220.0;
    pub const PLAYER_SELECT_RANGE: f32 = 11.0;
    pub const MOBILE_PLAYER_SELECT_RANGE: f32 = 17.0;

    pub fn register_unit_destroyed(events: &SimulationEventBus) {
        events.on(&EventListener::<SimulationEvents, UnitDestroyEvent>::new(
            |_, context, event| {
                if let Some(player) = Self::local_kill_shooter(context, &event.unit) {
                    context.players.resolve_handle_mut(&player).shooting = false;
                }
                Ok(())
            },
        ));
    }

    pub(super) fn local_kill_shooter(
        context: &SimulationEventContext<'_>,
        reference: &UnitRef,
    ) -> Option<EntityHandle> {
        let unit = context.unit(reference);
        let UnitControllerKind::Player(owner) = &unit.controller else {
            return None;
        };
        if !context.players.resolve_handle(owner).local {
            return None;
        }
        let combat = &context.combat.as_ref().unwrap().combat;
        context
            .units
            .unit_type(unit.type_id)
            .weapons
            .iter()
            .any(|weapon| combat.bullet_types[weapon.bullet as usize].kill_shooter)
            .then(|| owner.clone())
    }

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
        self.command_buildings.clear();
        self.command_units.borrow_mut().clear();
        self.item_deposit_cooldown = 0.0;
        self.clear_control_groups();
        self.last_unit = None;
        self.last_plans.clear();
        self.player_plan_tree.get_mut().clear();
        self.select_plan_tree.clear();
        player.shooting = false;
        player.ping_time = 0.0;
        self.should_shoot = false;
        self.deleting = false;
    }

    /// InputHandler.update runs before either device polls its controls. A
    /// synchronous unit switch here changes this frame's camera and selection.
    pub(super) fn update(
        &mut self,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        camera: &mut Vec2,
        chat_shown: bool,
        renderer_is_cutscene: bool,
        delta: f32,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle_mut(player_handle);
        if let Some(reference) = &self.spectating {
            let unit = units.resolve_ref(world, reference, None);
            if !unit.is_valid() || unit.team != player.team {
                self.spectating = None;
            }
        }
        if self.logic_cutscene && !renderer_is_cutscene {
            camera.lerp_delta(self.logic_cam_pan, self.logic_cam_speed, delta);
        } else {
            self.logic_cutscene_zoom = -1.0;
        }
        self.item_deposit_cooldown -= delta / 60.0;
        self.validate_command_buildings(player.team, world, units, &frame.state.rules);
        if !self.command_mode {
            self.command_rect = false;
        }
        self.sync_plans(player, world, units);
        self.index_player_plans(player, world, units);
        player.typing = chat_shown;
        if player.dead(world, units) {
            self.dropping_item = false;
        }
        if player.is_builder(world, units) {
            player.unit_mut(world, units).unwrap().update_building = self.is_building;
        }
        if self.locked(renderer_is_cutscene) {
            *self.block_mut() = None;
        }
        player.selected_block = self.block();
        player.selected_rotation = self.rotation;
        self.was_shooting = player.shooting;
        self.update_controlled_unit(player_handle, world, units, combat, frame, delta)
    }

    fn update_controlled_unit(
        &mut self,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle(player_handle);
        if !player.dead(world, units) {
            self.recent_respawn_timer -= delta / 70.0;
            if self.recent_respawn_timer <= 0.0 && !player.just_switched_from_current_unit() {
                self.controlled_type = Some(player.unit(world, units).unwrap().type_id);
            }
        } else if let Some(unit_type) = self.controlled_type
            && units.unit_type(unit_type).player_controllable
            && let Some(unit) = Self::closest_control_unit(player, unit_type, world, units, |unit| {
                super::remote_control::player_controllable(world, units, unit)
            })
            && (!frame.services.net.client() || self.control_interval.get_first(70.0, world.time))
        {
            self.recent_respawn_timer = 1.0;
            super::remote_control::call_unit_control(
                frame,
                world,
                units,
                combat,
                Some(player_handle.id()),
                Some(&unit),
            )?;
        }
        Ok(())
    }

    /// Units.closest without a range scans Groups.unit and keeps the first tie.
    fn closest_control_unit(
        player: &Player,
        unit_type: ContentId,
        world: &World,
        units: &UnitWorld,
        eligible: impl Fn(&UnitRef) -> bool,
    ) -> Option<UnitRef> {
        let mut closest = None;
        let mut closest_distance = 0.0;
        for index in 0..units.unit_group.size() {
            let reference = units.unit_group.index(index);
            let unit = units.resolve_ref(world, &reference, None);
            if unit.team != player.team || unit.type_id != unit_type || unit.is_player()
                || unit.dead || !eligible(&reference)
            {
                continue;
            }
            let distance = (unit.x - player.x).powi(2) + (unit.y - player.y).powi(2);
            if closest.is_none() || distance < closest_distance {
                closest = Some(reference);
                closest_distance = distance;
            }
        }
        closest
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

    pub(super) fn index_player_plans(&mut self, player: &Player, world: &World, units: &UnitWorld) {
        let index = self.player_plan_tree.get_mut();
        index.resize(world);
        index.clear();
        if let Some(unit) = player.unit(world, units).filter(|unit| unit.is_valid()) {
            for plan in unit.plans.iter().filter(|plan| !plan.is_null()) {
                index.insert(plan.clone(), world);
            }
        }
    }

    /// Control.update calls this after the device has finished polling. Unlike
    /// player plans, selected plans use Arc's stable fill partitioning.
    pub(super) fn update_select_quadtree(&mut self, world: &World) {
        let index = &mut self.select_plan_tree;
        index.resize(world);
        index.plans.clone_from(&self.select_plans);
        let indices: Vec<_> = (0..index.plans.len()).collect();
        index
            .tree
            .fill(&indices, &mut |i| index.plans[i].borrow().hitbox(world));
    }

    /// createPlanLists: allPlans uses both trees; allRenderPlansConfig
    /// uses only the player tree; allSelectLines is two sequences in order.
    pub fn with_all_plans(
        &self,
        world: &World,
        draw: impl FnOnce(QueryEachable<'_>, QueryEachable<'_>, &[&BuildPlan]),
    ) {
        let player = self.player_plan_tree.borrow();
        let guards: Vec<_> = player
            .plans
            .iter()
            .chain(&self.select_plan_tree.plans)
            .chain(&self.select_plans)
            .chain(&self.line_plans)
            .map(BuildPlanRef::borrow)
            .collect();
        let plans: Vec<_> = guards.iter().map(|plan| &**plan).collect();
        let (queued, rest) = plans.split_at(player.plans.len());
        let (indexed, select_lines) = rest.split_at(self.select_plan_tree.plans.len());
        let (selected, lines) = select_lines.split_at(self.select_plans.len());
        let queue = QueryEachable::indexed(world, &player.tree, queued);
        let all = QueryEachable {
            sequence: lines,
            selected: Some(QueryTree {
                world,
                index: &self.select_plan_tree.tree,
                plans: indexed,
            }),
            ..queue
        };
        let configs = QueryEachable {
            sequence: selected,
            ..queue
        };
        draw(all, configs, select_lines);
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
        let mut closest =
            Self::closest_control_unit(current, controlled_type, world, units, |_| true);
        if closest.is_none() && controlled_type == crate::content::UnitTypes::BLOCK {
            if let Some(id) = world.build_world(current.x, current.y).map(|building| building.id) {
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
                        player.clone(),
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
    pub(super) fn tile_tapped(
        &mut self,
        building: Option<EntityId>,
        input: InputWorld<'_, '_, '_>,
        config: &mut BlockConfigFragment,
        unlocked_event: impl FnMut(ContentValue),
        pointer: [f32; 2],
        events: &mut Vec<DesktopInputEvent>,
    ) -> std::io::Result<bool> {
        config.plan_config.hide();
        let Some(id) = building else {
            events.push(DesktopInputEvent::HideInventory);
            config.hide_config();
            self.command_buildings.clear();
            return Ok(false);
        };
        let InputWorld {
            player: player_handle,
            world,
            units,
            combat,
            frame,
            visibility,
            advanced_launch_pad_unlocked,
            sun_id,
        } = input;
        let context = BuildingConfigContext {
            units,
            game: frame.state,
            visibility,
            advanced_launch_pad_unlocked,
            planet: frame.state.get_planet(),
            sun: sun_id,
        };
        let player = frame.players.resolve_handle(player_handle);
        let building = &world.buildings[&id];
        let reference = building.object_ref();
        let block = world.resolve_block(&building.block);
        let interactable = Teams::can_interact(player.team, building.team);
        let mut consumed = false;
        if self.command_mode && is_commandable_building(world, building, &context.game.rules) {
            consumed = true;
        } else if block.configurable && interactable {
            consumed = true;
            if !config.is_shown() || config.on_configure_build_tapped(world, id, &context) {
                let unlocks = RuntimeUnlockContext {
                    state: frame.state,
                    network_client: units.network_client,
                    settings: frame.services.settings,
                    unlocked_event,
                };
                if config.show_config(world, id, &unlocks, &context) {
                    config.play_ui_sound(id, block.configure_sound.clone());
                }
            }
        } else if !config.has_config_mouse(pointer) {
            if config.is_shown() && config.on_configure_build_tapped(world, id, &context) {
                consumed = true;
                config.hide_config();
            }
            consumed |= config.is_shown();
        }
        if !consumed && interactable && !self.resume_construction(
            &reference,
            player,
            world,
            units,
            &BuildEnvironment {
                state: frame.state,
                fog: frame.fog,
                visibility,
                advanced_launch_pad_unlocked,
                sun_id,
            },
        ) {
            crate::world::blocks::defense::runtime::DefenseRuntime::tapped_door(
                world, units, combat, frame, &reference,
            )?;
        }
        let building = world.resolve_building_ref(units, &reference, None);
        let block = world.resolve_block(&building.block);
        let player = frame.players.resolve_handle(player_handle);
        let interactable = Teams::can_interact(player.team, building.team);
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
            events.push(DesktopInputEvent::ShowInventory(reference));
            consumed = true;
            showed_inventory = true;
        }
        if !showed_inventory {
            events.push(DesktopInputEvent::HideInventory);
        }
        Ok(consumed)
    }

    fn player_select_range(&self) -> f32 {
        if self.mobile_platform {
            Self::MOBILE_PLAYER_SELECT_RANGE
        } else {
            Self::PLAYER_SELECT_RANGE
        }
    }

    pub fn can_tap_player(
        &self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        self.can_tap_player_in_range(x, y, player, world, units, self.player_select_range())
    }
    pub(crate) fn can_tap_player_in_range(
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
            && !self.is_placing()
    }
    pub fn try_tap_player(
        &mut self,
        x: f32,
        y: f32,
        player: &Player,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        self.try_tap_player_in_range(x, y, player, world, units, self.player_select_range())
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
            self.player_select_range(),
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
                let reference = build.object_ref();
                call_transfer_inventory(frame, world, units, combat, player_handle, &reference)?;
                self.item_deposit_cooldown = frame.state.rules.item_deposit_cooldown;
            }
        } else {
            let angle = crate::arc::math::Angles::angle(x - player.x, y - player.y);
            self.drop_item(world, units, combat, frame, player_handle, angle)?;
        }
        Ok(())
    }
    pub(super) fn can_shoot(
        &self,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        state: &crate::game::GameState,
    ) -> bool {
        !self.is_placing()
            && !self.dropping_item
            && player.unit(world, units).is_some_and(|unit| {
                let definition = units.unit_type(unit.type_id);
                !unit.actively_building(definition, world, &state.rules, state.is_editor())
                    && !(unit.is_mech && unit.is_flying())
                    && !unit.mining(definition, world, &state.rules, state.is_editor())
            })
            && !self.command_mode
    }
    pub fn block(&self) -> Option<ContentRef> {
        self.command_units.block.borrow().clone()
    }
    pub fn block_mut(&self) -> std::cell::RefMut<'_, Option<ContentRef>> {
        self.command_units.block.borrow_mut()
    }
    pub fn is_placing(&self) -> bool {
        self.command_units.block.borrow().is_some()
    }
    pub fn select_block(&mut self, block: Option<ContentRef>) {
        *self.block_mut() = block;
        self.line_plans.clear();
    }
    pub fn tile_position(&self, world: &World, x: f32, y: f32, breaking: bool) -> (i32, i32) {
        let offset = if breaking {
            0.0
        } else {
            self.block()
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
        if !player.is_builder(context.world, context.units)
            || player.unit(context.world, context.units).unwrap().plans.is_empty()
        {
            return true;
        }
        let block = context.world.resolve_block(id);
        let index = self.player_plan_tree.borrow();
        let mut conflicts = |i: usize| {
            let reference = &index.plans[i];
            if ignore.is_some_and(|other| reference.ptr_eq(other)) {
                return false;
            }
            let plan = reference.borrow();
            !plan.breaking
                && !(Build::can_replace(
                    context.world,
                    block,
                    context.world.resolve_block(plan.block.as_ref().unwrap()),
                ) && plan.x == x
                    && plan.y == y)
        };
        index
            .tree
            .find(
                Build::bounds(block, x, y),
                &mut |i| index.plans[i].borrow().hitbox(context.world),
                &mut conflicts,
            )
            .is_none()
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
        if let Some(unit) = player.unit(world, units).filter(|unit| unit.is_valid()) {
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
    /// Both devices fire LineConfirmEvent before resetting their placement mode
    /// and before dispatching any further input in the same release.
    pub(super) fn fire_line_confirmed(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        frame.fire_combat_event(
            world,
            units,
            combat,
            &mut crate::game::event_type::LineConfirmEvent,
            None,
            None,
            None,
        )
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
                let copy = BuildPlanRef::new(plan.copy());
                let unit_type = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
                units.with_unit_ref_mut(world, reference, |unit, world| {
                    unit.add_build(copy.clone(), !reverse, &unit_type, world);
                });
                self.player_plan_tree.borrow_mut().insert(copy, world);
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
        state: &crate::game::GameState,
    ) -> bool {
        if !player.is_builder(world, units)
            || !Build::valid_break_with_state(world, state, player.team, x, y)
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
    /// InputHandler.removeSelection: deconstruction, cancellation of pending
    /// orders and the replicated team plan removal share one clamped area.
    pub(super) fn remove_selection(
        &mut self,
        start: (i32, i32),
        end: (i32, i32),
        flush: bool,
        max_length: i32,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let player = frame.players.resolve_handle(player_handle);
        let area = Placement::normalize_area(
            start.0,
            start.1,
            end.0,
            end.1,
            self.rotation,
            false,
            max_length,
        );
        for dx in 0..=area.x2 - area.x {
            for dy in 0..=area.y2 - area.y {
                let x = start.0 + dx * (end.0 - start.0).signum();
                let y = start.1 + dy * (end.1 - start.1).signum();
                if !flush {
                    // BuilderComp.addBuild replaces the previous plan for
                    // every visited tile, including repeated multiblock hits.
                    self.break_block(x, y, player, world, units, frame.state);
                } else if let Some(tile) = world.tile_building(x, y) {
                    let (x, y) = (tile.x as i32, tile.y as i32);
                    if Build::valid_break_with_state(world, frame.state, player.team, x, y)
                        && !self.select_plans.iter().any(|entry| {
                            entry.borrow().tile(world).is_some_and(|other| std::ptr::eq(tile, other))
                        })
                    {
                        self.select_plans.push(BuildPlan::breaking(x, y, world).into());
                    }
                }
            }
        }
        let bounds = crate::arc::math::Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        if !player.dead(world, units) {
            let keep = |reference: &BuildPlanRef, world: &World| {
                let plan = reference.borrow();
                plan.breaking || !plan.bounds(world).overlaps(bounds)
            };
            units.with_unit_ref_mut(world, player.unit.as_ref().unwrap(), |unit, world| {
                unit.plans.retain(|plan| keep(plan, world));
            });
            if flush {
                self.select_plans.retain(|plan| keep(plan, world));
            }
        }

        let mut positions = Vec::new();
        let team = frame.state.teams.get_mut(player.team);
        team.plans.borrow_mut().retain(|entry| {
            let mut plan = entry.borrow_mut();
            let block = world.resolve_block(&plan.block);
            let (x, y) = (plan.x as i32, plan.y as i32);
            if Build::bounds(block, x, y).overlaps(bounds) {
                positions.push(crate::arc::math::geom::Point2::pack(x, y));
                plan.removed = true;
                false
            } else {
                true
            }
        });
        if !positions.is_empty() && frame.services.net.active() {
            crate::net::input_calls::call_input(
                frame,
                world,
                units,
                combat,
                Some(player_handle.id()),
                crate::net::input_calls::InputCall::DeletePlans { positions },
            )?;
        }
        Ok(())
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
        let selected = self.block();
        let Some(id) = selected.as_ref() else {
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
            if let Some((bridge, has_junction, avoid)) = placement_hooks::bridge_spec(&context, id) {
                Placement::calculate_bridges(
                    &mut self.line_plans,
                    &context,
                    team,
                    &bridge,
                    has_junction,
                    |block| avoid.test(world, block),
                );
            }
            placement_hooks::handle_direct_placement_line(world, id, &self.line_plans);
        }
    }
}
