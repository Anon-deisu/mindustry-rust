// Source: core/src/mindustry/ui/fragments/BlockInventoryFragment.java
//! The live building inventory; withdrawal uses the canonical InputHandler/Player/UnitWorld chain.
//! Arc table scale and pointer coordinates share the same transform; snapshot transport is external.
use crate::ui::{
    Bundle, UiInput,
    element::{Bounds, WHITE},
};
use crate::{
    EntityId, TilePosition,
    arc::math::Interp,
    type_::ItemRef,
    core::{World, runtime_context::UnitFrameContext},
    entities::{UnitWorld, comp::Player, entity_pool::EntityHandle},
    game::GameState,
    graphics::draw::{DrawList, FontKind, RegionSource, align},
    input::InputHandler,
    world::TILE_SIZE,
};
use std::collections::HashSet;

// Element.actions appends a sequence. Each sequence advances once per act,
// in insertion order, and rebuild clears all of them on a target change.
enum InventoryAction {
    Open(f32),
    Close { start: Option<f32>, elapsed: f32 },
    Clear,
    Hide,
}

pub struct BlockInventoryFragment {
    pub build: Option<EntityId>,
    target_ref: Option<crate::world::BuildingRef>,
    pub visible: bool,
    pub touchable: bool,
    pub scale_x: f32,
    /// Call.requestBlockSnapshot positions to be sent by the actual networking owner when connected.
    pub snapshot_requests: Vec<TilePosition>,
    items: Vec<ItemRef>,
    container: HashSet<ItemRef>,
    shrink_hold_times: Vec<f32>,
    hold_time: f32,
    empty_time: f32,
    holding: bool,
    held: bool,
    last_item: Option<ItemRef>,
    pressed: Option<ItemRef>,
    bounds: Bounds,
    scale: f32,
    actions: Vec<InventoryAction>,
}
impl Default for BlockInventoryFragment {
    fn default() -> Self {
        Self {
            build: None,
            target_ref: None,
            visible: false,
            touchable: false,
            scale_x: 1.0,
            snapshot_requests: Vec::new(),
            items: Vec::new(),
            container: HashSet::new(),
            shrink_hold_times: Vec::new(),
            hold_time: 0.0,
            empty_time: 0.0,
            holding: false,
            held: false,
            last_item: None,
            pressed: None,
            bounds: Bounds::default(),
            scale: 1.0,
            actions: Vec::new(),
        }
    }
}
impl BlockInventoryFragment {
    pub fn target(&self) -> Option<&crate::world::BuildingRef> { self.target_ref.as_ref() }
    pub const HOLD_WITHDRAW: f32 = 20.0;
    pub const HOLD_SHRINK: f32 = 120.0;
    pub const ITEM_TRANSFER_RANGE: f32 = 220.0;
    pub fn show_for(&mut self, world: &World, units: &UnitWorld, id: EntityId, accessible: bool) -> bool {
        let reference = world.buildings[&id].object_ref();
        if self.target_ref.as_ref() == Some(&reference) {
            self.hide();
            return false;
        }
        self.build = Some(id);
        self.target_ref = Some(reference);
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        self.snapshot_requests.push(build.tile);
        if !accessible || build.items.as_ref().is_none_or(|items| items.total() == 0) {
            return false;
        }
        self.rebuild(world, units, true);
        true
    }
    pub fn hide(&mut self) {
        if self.visible {
            self.actions.push(InventoryAction::Close { start: None, elapsed: 0.0 });
        }
        self.touchable = false;
        self.build = None;
        self.target_ref = None;
    }
    pub fn force_hide(&mut self) {
        self.hide();
        self.visible = false;
        self.actions.clear();
        self.clear_cells();
        self.holding = false;
        self.last_item = None;
    }
    // Table.clearChildren removes the item stacks and cancels their touch focus.
    fn clear_cells(&mut self) {
        self.items.clear();
        self.container.clear();
        // Only listeners that accepted the down receive Arc's cancelled up.
        // A non-left hold has no focus and survives a table rebuild.
        self.cancel_touch_focus();
    }
    pub fn has_touch_focus(&self) -> bool {
        self.pressed.is_some()
    }
    pub fn cancel_touch_focus(&mut self) {
        if self.pressed.take().is_some() {
            self.holding = false;
            self.last_item = None;
        }
    }
    fn rebuild(&mut self, world: &World, units: &UnitWorld, actions: bool) {
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        let block = world.resolve_block(&build.block);
        self.shrink_hold_times = vec![0.0; world.items.len()];
        self.hold_time = 0.0;
        self.empty_time = 0.0;
        self.clear_cells();
        if block.has_items {
            let inventory = build.items.as_ref().unwrap();
            for item in &world.items {
                if inventory.has(&item.reference()) {
                    self.items.push(item.reference());
                    self.container.insert(item.reference());
                }
            }
        }
        self.visible = true;
        self.touchable = true;
        self.actions.clear();
        if actions {
            self.scale_x = 0.0;
            self.actions.push(InventoryAction::Open(0.0));
        } else {
            self.scale_x = 1.0;
        }
    }
    fn can_pick(
        &self,
        item: &ItemRef,
        world: &World,
        units: &UnitWorld,
        player: &Player,
        state: &GameState,
    ) -> bool {
        let Some(reference) = &self.target_ref else {
            return false;
        };
        let build = world.resolve_building_ref(units, reference, None);
        if player.dead(world, units) || state.is_paused() {
            return false;
        }
        let unit = player.unit(world, units).unwrap();
        let definition = units.resolve_unit_type(unit.type_ref());
        unit.accepts_item(item, definition)
            && crate::arc::math::Mathf::within(
                player.x, player.y, build.x, build.y, Self::ITEM_TRANSFER_RANGE,
            )
    }
    fn valid_click(
        &self,
        item: &ItemRef,
        world: &World,
        units: &UnitWorld,
        player: &Player,
        state: &GameState,
    ) -> bool {
        self.can_pick(item, world, units, player, state)
            && self
                .target_ref.as_ref()
                .map(|reference| world.resolve_building_ref(units, reference, None))
                .is_some_and(|build| {
                    world.building_is_valid(build)
                        && build.items.as_ref().is_some_and(|items| items.has(item))
                })
    }
    fn take_item(
        &mut self,
        requested: i32,
        can_withdraw: bool,
        handler: &mut InputHandler,
        world: &mut World,
        units: &mut UnitWorld,
        player_handle: &EntityHandle,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if !can_withdraw {
            return;
        }
        let item = self.last_item.as_ref().unwrap().clone();
        let player = frame.players.resolve_handle(player_handle);
        let unit = player.unit(world, units).unwrap();
        let amount = requested.min(unit.max_accepted(&item, units.resolve_unit_type(unit.type_ref())));
        if amount > 0 {
            handler.pending_withdrawal = Some(crate::game::event_type::WithdrawEvent::new(
                self.target_ref.as_ref().unwrap().clone(), player_handle.clone(), item, amount,
            ));
            self.holding = false;
            self.hold_time = 0.0;
            self.held = true;
        }
    }
    /// Pack and position the table with this frame's final camera, after refresh_items.
    pub fn layout(
        &mut self,
        world: &World,
        units: &UnitWorld,
        scale: f32,
        atlas: &impl RegionSource,
        world_to_screen: impl Fn(f32, f32) -> [f32; 2],
    ) {
        if !self.touchable {
            return;
        }
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        let block = world.resolve_block(&build.block);
        let position = world_to_screen(
            build.x + block.size as f32 * TILE_SIZE / 2.0,
            build.y + block.size as f32 * TILE_SIZE / 2.0,
        );
        self.scale = scale;
        // Even after the last cell expires, pack() applies the nine-patch minimum
        // before hide() starts shrinking the table at its final anchor.
        let background = atlas.region("inventory");
        let width = (self.items.len().min(3) as f32 * 48.0 + 8.0).max(background.width) * scale;
        let height = (self.items.len().div_ceil(3) as f32 * 48.0 + 8.0).max(background.height) * scale;
        self.bounds = Bounds::new(
            position[0],
            position[1] - if block.diagonal_config_inventory { 0.0 } else { height },
            width,
            height,
        );
        if self.items.is_empty() {
            self.hide();
        }
    }
    // ScaleToAction.begin reads the scale after earlier actions in the same frame.
    fn act(&mut self, delta: f32) -> bool {
        let mut clear = false;
        self.actions.retain_mut(|action| {
            match action {
                InventoryAction::Open(elapsed) => {
                    *elapsed += delta;
                    self.scale_x = Interp::POW3_OUT.apply((*elapsed / 0.07).min(1.0));
                    return *elapsed < 0.07;
                }
                InventoryAction::Close { start, elapsed } => {
                    let from = *start.get_or_insert(self.scale_x);
                    *elapsed += delta;
                    self.scale_x = Interp::POW3_OUT.apply_range(from, 0.0, (*elapsed / 0.06).min(1.0));
                    if *elapsed >= 0.06 {
                        *action = InventoryAction::Clear;
                    }
                }
                InventoryAction::Clear => {
                    clear = true;
                    *action = InventoryAction::Hide;
                }
                InventoryAction::Hide => {
                    self.visible = false;
                    return false;
                }
            }
            true
        });
        if clear {
            self.clear_cells();
        }
        // The clear action also removes the table's update callback.
        self.visible && !clear
    }
    /// Arc advances scale actions in seconds, while BlockInventoryFragment's
    /// hold and shrink timers use the game's Time.delta.
    pub fn update_interaction(
        &mut self,
        delta_seconds: f32,
        delta_ticks: f32,
        frame: &mut UnitFrameContext<'_, '_>,
        player_handle: &EntityHandle,
        handler: &mut InputHandler,
        world: &mut World,
        units: &mut UnitWorld,
        accessible: bool,
        can_withdraw: bool,
    ) {
        if !self.visible || !self.act(delta_seconds) {
            return;
        }
        let invalid = self
            .target_ref.as_ref()
            .map(|reference| world.resolve_building_ref(units, reference, None))
            .is_none_or(|build| {
                !world.building_is_valid(build)
            });
        if frame.state.is_menu() || invalid || !accessible || self.empty_time >= Self::HOLD_SHRINK {
            self.hide();
            return;
        }
        if world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None).items.as_ref().unwrap().total() == 0 {
            self.empty_time += delta_ticks;
        } else {
            self.empty_time = 0.0;
        }
        if self.holding && self.last_item.is_some() {
            self.hold_time += delta_ticks;
            if self.hold_time >= Self::HOLD_WITHDRAW {
                self.hold_time = 0.0;
                self.take_item(1, can_withdraw, handler, world, units, player_handle, frame);
            }
        }
    }
    /// Check membership after the host has dispatched the held withdrawal.
    pub fn refresh_items(&mut self, world: &World, units: &UnitWorld, delta_ticks: f32) {
        if !self.touchable {
            return;
        }
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        if world.resolve_block(&build.block).has_items {
            if self.shrink_hold_times.len() != world.items.len() {
                self.shrink_hold_times = vec![0.0; world.items.len()];
            }
            let mut dirty = false;
            let inventory = build.items.as_ref().unwrap();
            for item in &world.items {
                let has = inventory.has(&item.reference());
                let had = self.container.contains(&item.reference());
                let time = &mut self.shrink_hold_times[item.id() as usize];
                if has {
                    *time = 0.0;
                    dirty |= !had;
                } else if had {
                    *time += delta_ticks;
                    dirty |= *time >= Self::HOLD_SHRINK;
                }
            }
            if dirty {
                self.rebuild(world, units, false);
            }
        }
    }
    fn cell(&self, index: usize) -> Bounds {
        // Arc Table.layout rounds the child in table coordinates, before
        // translating the table by the projected building position.
        let size = (40.0 * self.scale).round();
        let left = ((8.0 + (index % 3) as f32 * 48.0) * self.scale).round();
        let top = ((8.0 + (index / 3) as f32 * 48.0) * self.scale).round();
        Bounds::new(self.bounds.x + left, self.bounds.y + self.bounds.height - top - size, size, size)
    }
    fn hit_at(&self, point: [f32; 2]) -> Option<ItemRef> {
        let point = self.actor_point(point);
        self.items
            .iter()
            .enumerate()
            .find(|(index, _)| self.cell(*index).contains(point[0], point[1]))
            .map(|(_, item)| item.clone())
    }
    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        let point = self.actor_point(point);
        self.visible && self.touchable && self.bounds.contains(point[0], point[1])
    }
    /// Only item image ClickListeners accept a left down; inventory padding
    /// remains a touchable scene hit without creating pointer focus.
    pub fn consumes_pointer_down(&self, point: [f32; 2]) -> bool {
        self.visible && self.touchable && self.hit_at(point).is_some()
    }
    pub fn releases_over_item(&self, point: [f32; 2]) -> bool {
        self.touchable && self.has_touch_focus() && self.pressed == self.hit_at(point)
    }
    // Element.parentToLocalCoordinates; absolute-layout cells retain the table's translation.
    fn actor_point(&self, point: [f32; 2]) -> [f32; 2] {
        [
            (point[0] - self.bounds.x) / self.scale_x + self.bounds.x,
            point[1],
        ]
    }
    pub fn input(
        &mut self,
        event: UiInput,
        pointer: [f32; 2],
        frame: &mut UnitFrameContext<'_, '_>,
        player_handle: &EntityHandle,
        handler: &mut InputHandler,
        world: &mut World,
        units: &mut UnitWorld,
        can_withdraw: bool,
    ) -> bool {
        if !self.visible || !self.touchable {
            return false;
        }
        match event {
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                if let Some(item) = self.hit_at(pointer) {
                    // BlockInventoryFragment starts the hold before super.touchDown
                    // filters buttons. Only the left button gets Scene touch focus.
                    self.held = false;
                    if self.valid_click(&item, world, units, frame.players.resolve_handle(player_handle), frame.state) {
                        self.last_item = Some(item.clone());
                        self.holding = true;
                    }
                    if event == UiInput::PointerDown {
                        self.pressed = Some(item);
                    }
                }
            }
            UiInput::PointerUp if self.has_touch_focus() => {
                if self.releases_over_item(pointer) && !self.held {
                    let item = self.pressed.as_ref().unwrap();
                    if self.valid_click(item, world, units, frame.players.resolve_handle(player_handle), frame.state) {
                        let requested = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None)
                            .items.as_ref().unwrap().get(item);
                        self.last_item = Some(item.clone());
                        self.take_item(requested, can_withdraw, handler, world, units, player_handle, frame);
                    }
                }
                self.cancel_touch_focus();
            }
            _ => {}
        }
        self.has_mouse(pointer)
    }
    pub fn draw(&self, list: &mut DrawList, world: &World, units: &UnitWorld, bundle: &Bundle) {
        if !self.visible {
            return;
        }
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.push_transform(crate::arc::math::Mat::from_values([
            self.scale_x,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            self.bounds.x * (1.0 - self.scale_x),
            0.0,
            1.0,
        ]));
        list.color = WHITE;
        list.nine_patch("inventory", self.bounds.rect(), self.scale);
        for (index, id) in self.items.iter().enumerate() {
            let item = world.items.resolve(id);
            let icon = item
                .ui_icon
                .as_ref()
                .expect("Inventory item icon is loaded");
            let bounds = self.cell(index);
            list.color = WHITE;
            list.sprite(
                &icon.name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                bounds.width,
                bounds.height,
                0.0,
            );
            // Original itemImage label remains while hiding, but null/invalid build has no text.
            let text = match self
                .target_ref.as_ref()
                .map(|reference| world.resolve_building_ref(units, reference, None))
                .filter(|build| {
                    world.building_is_valid(build)
                }) {
                Some(build) => Self::round(build.items.as_ref().unwrap().get(id) as f32, bundle),
                None => String::new(),
            };
            list.text(
                text,
                [bounds.x, bounds.y],
                self.scale,
                0.0,
                align::LEFT | align::BOTTOM,
                FontKind::Default,
            );
        }
        list.pop_transform();
        list.reset();
    }
    pub fn round(value: f32, bundle: &Bundle) -> String {
        let value = value as i32 as f32;
        if value >= 1_000_000.0 {
            format!(
                "{}[gray]{}",
                (value / 1_000_000.0) as i32,
                bundle.get("unit.millions").unwrap()
            )
        } else if value >= 1000.0 {
            format!(
                "{}{}",
                (value / 1000.0) as i32,
                bundle.get("unit.thousands").unwrap()
            )
        } else {
            (value as i32).to_string()
        }
    }
}
