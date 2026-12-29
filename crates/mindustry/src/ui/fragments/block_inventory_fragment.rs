// Source: core/src/mindustry/ui/fragments/BlockInventoryFragment.java
//! The live building inventory; withdrawal uses the same request as network input.
//! Arc table scale and pointer coordinates share the same transform.
use crate::ui::{
    Bundle, UiInput,
    element::{Bounds, WHITE},
};
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld, comp::Player, entity_pool::EntityHandle},
    game::{GameState, event_type::WithdrawEvent},
    graphics::draw::{DrawList, FontKind, align},
    input::InputHandler,
    net::{Net, payload_calls::call_request_item, rpc::RpcPacket, rpc_schema::RpcId},
    world::{BuildingRef, TILE_SIZE},
};
use std::collections::BTreeSet;

pub struct BlockInventoryFragment {
    target_ref: Option<BuildingRef>,
    pub visible: bool,
    pub touchable: bool,
    pub scale_x: f32,
    items: Vec<ContentId>,
    container: BTreeSet<ContentId>,
    shrink_hold_times: Vec<f32>,
    hold_time: f32,
    empty_time: f32,
    holding: bool,
    held: bool,
    last_item: Option<ContentId>,
    pressed: Option<ContentId>,
    pointer: [f32; 2],
    bounds: Bounds,
    scale: f32,
    hiding: bool,
    elapsed: f32,
    animation_start: f32,
}
impl Default for BlockInventoryFragment {
    fn default() -> Self {
        Self {
            target_ref: None,
            visible: false,
            touchable: false,
            scale_x: 1.0,
            items: Vec::new(),
            container: BTreeSet::new(),
            shrink_hold_times: Vec::new(),
            hold_time: 0.0,
            empty_time: 0.0,
            holding: false,
            held: false,
            last_item: None,
            pressed: None,
            pointer: [0.0, 0.0],
            bounds: Bounds::default(),
            scale: 1.0,
            hiding: false,
            elapsed: 0.0,
            animation_start: 1.0,
        }
    }
}
impl BlockInventoryFragment {
    pub fn target(&self) -> Option<&BuildingRef> {
        self.target_ref.as_ref()
    }
    pub const HOLD_WITHDRAW: f32 = 20.0;
    pub const HOLD_SHRINK: f32 = 120.0;
    pub fn show_for(
        &mut self,
        world: &World,
        units: &UnitWorld,
        net: &mut Net,
        reference: BuildingRef,
    ) -> std::io::Result<()> {
        if self.target_ref.as_ref() == Some(&reference) {
            self.hide();
            return Ok(());
        }
        self.target_ref = Some(reference);
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        if net.transmits(RpcId::RequestBlockSnapshot) {
            net.send_rpc(&RpcPacket::new(RpcId::RequestBlockSnapshot, |output| {
                output.write_i32(build.pos())
            })?)?;
        }
        let block = world.resolve_block(&build.block);
        let accessible = world
            .logistics
            .is_accessible(block)
            .unwrap_or_else(|| block.is_accessible());
        if !accessible || build.items.as_ref().is_none_or(|items| items.total() == 0) {
            return Ok(());
        }
        self.rebuild(world, units, true);
        Ok(())
    }
    pub fn hide(&mut self) {
        self.animation_start = self.scale_x;
        self.hiding = true;
        self.elapsed = 0.0;
        self.touchable = false;
        self.target_ref = None;
        self.cancel_press();
    }
    fn cancel_press(&mut self) {
        self.pressed = None;
        self.holding = false;
        self.held = false;
        self.last_item = None;
        self.hold_time = 0.0;
    }
    pub fn cancel_pointer(&mut self) {
        self.cancel_press();
    }
    pub fn force_hide(&mut self) {
        self.hide();
        self.visible = false;
        self.items.clear();
        self.container.clear();
    }
    fn rebuild(&mut self, world: &World, units: &UnitWorld, actions: bool) {
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        let block = world.resolve_block(&build.block);
        self.shrink_hold_times = vec![0.0; world.items.len()];
        // clearChildren detaches the previous item listeners and cancels
        // their touch focus. A held press cannot target the replacement grid.
        self.cancel_press();
        self.empty_time = 0.0;
        self.items.clear();
        self.container.clear();
        if block.has_items {
            let inventory = build.items.as_ref().unwrap();
            for item in &world.items {
                if inventory.has(item.id) {
                    self.items.push(item.id);
                    self.container.insert(item.id);
                }
            }
        }
        self.visible = true;
        self.touchable = true;
        self.hiding = false;
        self.elapsed = 0.0;
        self.scale_x = if actions { 0.0 } else { 1.0 };
        self.animation_start = self.scale_x;
    }
    fn can_pick(
        &self,
        item: ContentId,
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
        let definition = units.unit_type(unit.type_id);
        unit.accepts_item(item, definition)
            && (player.x - build.x).powi(2) + (player.y - build.y).powi(2)
                <= InputHandler::ITEM_TRANSFER_RANGE.powi(2)
    }
    fn valid_click(
        &self,
        item: ContentId,
        world: &World,
        units: &UnitWorld,
        player: &Player,
        state: &GameState,
    ) -> bool {
        self.can_pick(item, world, units, player, state)
            && self
                .target_ref
                .as_ref()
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
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        player_handle: &EntityHandle,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if !can_withdraw {
            return Ok(());
        }
        let item = self.last_item.unwrap();
        let player = frame.players.resolve_handle(player_handle);
        let unit = player.unit(world, units).unwrap();
        let amount = requested.min(unit.max_accepted(item, units.unit_type(unit.type_id)));
        if amount > 0 {
            let build = self.target_ref.as_ref().unwrap();
            call_request_item(frame, world, units, combat, player_handle, build, item, amount)?;
            self.holding = false;
            self.hold_time = 0.0;
            self.held = true;
            if frame.services.net.client() {
                frame.fire_event(
                    world,
                    units,
                    &mut WithdrawEvent {
                        tile: build.clone(),
                        player: player_handle.clone(),
                        item,
                        amount,
                    },
                    None,
                    None,
                )?;
            }
        }
        Ok(())
    }
    fn update_position(
        &mut self,
        world: &World,
        units: &UnitWorld,
        scale: f32,
        margins: [f32; 2],
        world_to_screen: &impl Fn(f32, f32) -> [f32; 2],
    ) {
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        let block = world.resolve_block(&build.block);
        let position = world_to_screen(
            build.x + block.size as f32 * TILE_SIZE / 2.0,
            build.y + block.size as f32 * TILE_SIZE / 2.0,
        );
        self.scale = scale;
        let (width, height) = if self.items.is_empty() {
            (0.0, 0.0)
        } else {
            (
                (self.items.len().min(3) as f32 * 48.0 + 8.0) * scale,
                (self.items.len().div_ceil(3) as f32 * 48.0 + 8.0) * scale,
            )
        };
        self.bounds = Bounds::new(
            position[0] - margins[0],
            position[1]
                - margins[1]
                - if block.diagonal_config_inventory {
                    0.0
                } else {
                    height
                },
            width,
            height,
        );
    }
    pub fn update(
        &mut self,
        delta_ticks: f32,
        frame: &mut UnitFrameContext<'_, '_>,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        accessible: bool,
        can_withdraw: bool,
        scale: f32,
        margins: [f32; 2],
        world_to_screen: impl Fn(f32, f32) -> [f32; 2],
    ) -> std::io::Result<()> {
        if !self.visible {
            return Ok(());
        }
        self.elapsed += delta_ticks / 60.0;
        let duration = if self.hiding { 0.06 } else { 0.07 };
        let progress = (self.elapsed / duration).clamp(0.0, 1.0);
        let interpolation = 1.0 - (1.0 - progress).powi(3);
        let target = if self.hiding { 0.0 } else { 1.0 };
        self.scale_x = self.animation_start + (target - self.animation_start) * interpolation;
        if self.hiding {
            if progress >= 1.0 {
                self.visible = false;
                self.items.clear();
                self.container.clear();
            }
            return Ok(());
        }
        let invalid = self
            .target_ref
            .as_ref()
            .map(|reference| world.resolve_building_ref(units, reference, None))
            .is_none_or(|build| !world.building_is_valid(build));
        if frame.state.is_menu() || invalid || !accessible || self.empty_time >= Self::HOLD_SHRINK {
            self.hide();
            return Ok(());
        }
        if world
            .resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None)
            .items
            .as_ref()
            .unwrap()
            .total()
            == 0
        {
            self.empty_time += delta_ticks;
        } else {
            self.empty_time = 0.0;
        }
        if self.holding && self.last_item.is_some() {
            self.hold_time += delta_ticks;
            if self.hold_time >= Self::HOLD_WITHDRAW {
                self.hold_time = 0.0;
                self.take_item(1, can_withdraw, world, units, combat, player_handle, frame)?;
            }
        }
        self.update_position(world, units, scale, margins, &world_to_screen);
        let build = world.resolve_building_ref(units, self.target_ref.as_ref().unwrap(), None);
        if world.resolve_block(&build.block).has_items {
            if self.shrink_hold_times.len() != world.items.len() {
                self.shrink_hold_times = vec![0.0; world.items.len()];
            }
            let mut dirty = false;
            let inventory = build.items.as_ref().unwrap();
            for item in &world.items {
                let has = inventory.has(item.id);
                let had = self.container.contains(&item.id);
                let time = &mut self.shrink_hold_times[item.id as usize];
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
                self.update_position(world, units, scale, margins, &world_to_screen);
            }
        }
        if self.items.is_empty() {
            self.hide();
        }
        Ok(())
    }
    fn cell(&self, index: usize) -> Bounds {
        Bounds::new(
            self.bounds.x + 8.0 * self.scale + (index % 3) as f32 * 48.0 * self.scale,
            self.bounds.y + self.bounds.height
                - 8.0 * self.scale
                - (index / 3) as f32 * 48.0 * self.scale
                - 40.0 * self.scale,
            40.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<ContentId> {
        self.hit_at(self.pointer)
    }
    fn hit_at(&self, point: [f32; 2]) -> Option<ContentId> {
        let point = self.actor_point(point);
        self.items
            .iter()
            .enumerate()
            .find(|(index, _)| self.cell(*index).contains(point[0], point[1]))
            .map(|(_, id)| *id)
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
        frame: &mut UnitFrameContext<'_, '_>,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        can_withdraw: bool,
    ) -> std::io::Result<bool> {
        if !self.visible || !self.touchable {
            return Ok(false);
        }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.held = false;
                self.pressed = self.hit();
                if let Some(item) = self.pressed {
                    if self.valid_click(
                        item,
                        world,
                        units,
                        frame.players.resolve_handle(player_handle),
                        frame.state,
                    ) {
                        self.last_item = Some(item);
                        self.holding = true;
                    }
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    if let Some(item) = pressed {
                        if self.valid_click(
                            item,
                            world,
                            units,
                            frame.players.resolve_handle(player_handle),
                            frame.state,
                        ) && !self.held
                        {
                            self.last_item = Some(item);
                            let requested = world
                                .resolve_building_ref(
                                    units,
                                    self.target_ref.as_ref().unwrap(),
                                    None,
                                )
                                .items
                                .as_ref()
                                .unwrap()
                                .get(item);
                            self.take_item(
                                requested,
                                can_withdraw,
                                world,
                                units,
                                combat,
                                player_handle,
                                frame,
                            )?;
                        }
                    }
                }
                self.holding = false;
                self.last_item = None;
            }
            // Inventory cells only own pointer listeners. They do not
            // capture typing in a focused field behind the pointer.
            UiInput::PointerRightDown
            | UiInput::PointerRightUp
            | UiInput::PointerMiddleDown
            | UiInput::Scroll { .. } => {}
            _ => return Ok(false),
        }
        Ok(self.has_mouse(self.pointer))
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        units: &UnitWorld,
        player: &Player,
        state: &GameState,
        bundle: &Bundle,
    ) {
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
            let item = &world.items[*id as usize];
            let icon = item
                .ui_icon
                .as_ref()
                .expect("Inventory item icon is loaded");
            let bounds = self.cell(index);
            if self.touchable && self.can_pick(*id, world, units, player, state) {
                list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
            }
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
                .target_ref
                .as_ref()
                .map(|reference| world.resolve_building_ref(units, reference, None))
                .filter(|build| world.building_is_valid(build))
            {
                Some(build) => Self::round(build.items.as_ref().unwrap().get(*id) as f32, bundle),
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
