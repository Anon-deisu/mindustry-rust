// Source: core/src/mindustry/ui/fragments/PlacementFragment.java
//! The original category/grid selector. The selected block is borrowed from InputHandler.block.
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    bar::Bar,
    dialogs::research_dialog::CampaignView,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::{ContentIcons, icon_code},
    format::format_amount,
};
use crate::{
    ContentId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    core::Logic,
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockContext},
    entities::{Unit, UnitRef, abilities::Ability, units::UnitControllerKind},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    input::{Binding, BindingValue, InputHandler, InputState, Key, KeyBindings},
    io::type_io::Object,
    type_::{Category, UnitEntityKind},
    world::{
        Block, BlockKind, BuildingRef, TILE_SIZE, Tile,
        blocks::{payloads::Payload, production::beam_drill::wall_drop},
        build::Build,
        meta::VisibilityContext,
        modules::ItemModule,
    },
};
use std::{cell::RefCell, collections::HashSet, rc::Rc};

/// Keep the selected plan's exact config until PlacementContext releases World.
pub struct PlacementPick {
    pub block: ContentRef,
    config: Option<Rc<Object>>,
    rotation: Option<i32>,
}
impl PlacementPick {
    pub fn apply(self, world: &mut crate::core::World, handler: &mut InputHandler) {
        world.resolve_block_mut(&self.block).last_config = self.config;
        *handler.block_mut() = Some(self.block);
        if let Some(rotation) = self.rotation {
            handler.rotation = rotation;
        }
    }
}

pub struct PlacementContext<'a, U: UnlockContext> {
    pub logic: &'a Logic,
    pub unlock: &'a U,
    pub visibility: &'a VisibilityContext,
    pub core: Option<&'a ItemModule>,
    pub player_is_builder: bool,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}
impl<U: UnlockContext> PlacementContext<'_, U> {
    fn visible(&self, block: &Block) -> bool {
        block.is_visible(
            &self.logic.state.rules,
            Some(self.visibility),
            self.advanced_launch_pad_unlocked,
        )
    }
    fn placeable(&self, block: &Block) -> bool {
        block.is_placeable(
            &self.logic.state.rules,
            Some(self.visibility),
            self.advanced_launch_pad_unlocked,
        )
    }
    fn environment_buildable(&self, block: &Block) -> bool {
        block.environment_buildable(Some(self.logic.state.get_planet()), self.sun_id)
    }
    pub fn unlocked(&self, block: &Block) -> bool {
        block.unlocked_now_host(self.unlock)
            && block.placeable_player
            && self.environment_buildable(block)
            && block.supports_env(self.logic.state.rules.env)
    }
}

const BLOCK_SELECT: [Binding; 14] = [
    Binding::BlockSelect01,
    Binding::BlockSelect02,
    Binding::BlockSelect03,
    Binding::BlockSelect04,
    Binding::BlockSelect05,
    Binding::BlockSelect06,
    Binding::BlockSelect07,
    Binding::BlockSelect08,
    Binding::BlockSelect09,
    Binding::BlockSelect10,
    Binding::BlockSelectLeft,
    Binding::BlockSelectRight,
    Binding::BlockSelectUp,
    Binding::BlockSelectDown,
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Hit {
    Block(ContentRef),
    Category(Category),
    Info,
    Toolbar(usize),
    Consumption(crate::ctype::ContentValue),
}

#[derive(PartialEq, Eq)]
enum Hover {
    Unit(UnitRef),
    Building(BuildingRef),
    Tile(ContentRef),
}

#[derive(Clone, Copy)]
enum ScrollGesture {
    Knob(f32),
    Tap([f32; 2]),
    Pan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlacementCommand {
    Unit(ContentId),
    Command(ContentId),
    Stance(ContentId),
}

struct CommandCell {
    action: PlacementCommand,
    bounds: Bounds,
    count: usize,
    visual_pressed_until: i64,
}

/// PlacementFragment.commandTable. Coordinates are relative to the table;
/// both draw and Scene hit testing use the same measured cells.
#[derive(Default)]
struct CommandPanel {
    cells: Vec<CommandCell>,
    available: HashSet<PlacementCommand>,
    prev_active_types: Vec<ContentId>,
    active: HashSet<PlacementCommand>,
    height: f32,
    divider: Option<f32>,
    pressed: Option<PlacementCommand>,
    focus: Option<(Key, PlacementCommand)>,
    shortcuts: Vec<(Binding, PlacementCommand)>,
    desktop: bool,
    tooltips: std::collections::HashMap<PlacementCommand, Tooltip>,
}
impl CommandPanel {
    fn refresh(
        &mut self,
        selected: &[UnitRef],
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        rebuild: bool,
    ) {
        use crate::ai::types::ControllerState;
        use std::collections::BTreeMap;

        let mut counts = BTreeMap::<ContentId, usize>::new();
        let mut commands = Vec::new();
        let mut stances = Vec::new();
        // Trigger.unitCommandChange rebuilds the widgets immediately, but the
        // active bits, which also drive clicks, are sampled only in u.update.
        if !rebuild {
            self.active.clear();
        }
        let mut stance_bits = None;
        let mut unit_stances = Vec::new();
        for reference in selected.iter() {
            let unit = units.resolve_ref(world, reference, None);
            *counts.entry(unit.type_id).or_default() += 1;
            if let Some(ControllerState::Command(ai)) = units.controller_ref(world, reference) {
                let command = ai.current_command();
                if !rebuild {
                    self.active.insert(PlacementCommand::Command(command));
                }
                // Both Java Bits sets are allocated for all unit stances.
                // set(Bits) replaces the whole set, including unset high IDs.
                stance_bits = Some(&ai.stances);
                unit_stances.clear();
                units.unit_type(unit.type_id).get_unit_stances(
                    unit,
                    Some(&world.unit_commands[command as usize]),
                    world,
                    &mut unit_stances,
                );
                for &stance in &unit_stances {
                    if !stances.contains(&stance) {
                        stances.push(stance);
                    }
                }
            }
        }
        // Stances follow selection order, commands follow ascending type ID.
        for &id in counts.keys() {
            for &command in &units.unit_type(id).commands {
                if !commands.contains(&command) {
                    commands.push(command);
                }
            }
        }
        if !rebuild && let Some(bits) = stance_bits {
            for id in 0..world.unit_stances.all.len() as ContentId {
                if bits.get(id) {
                    self.active.insert(PlacementCommand::Stance(id));
                }
            }
        }
        // Reordering a group via keyboard is not an explicit selection event.
        // Its widgets stay in place until one of the three sets changes.
        let available: HashSet<_> = commands
            .iter()
            .copied()
            .map(PlacementCommand::Command)
            .chain(stances.iter().copied().map(PlacementCommand::Stance))
            .collect();
        if !rebuild {
            if !selected.is_empty()
                && self.available == available
                && counts.keys().eq(&self.prev_active_types)
            {
                for cell in &mut self.cells {
                    if let PlacementCommand::Unit(id) = cell.action {
                        cell.count = *counts.entry(id).or_default();
                    }
                }
                return;
            }
            self.prev_active_types = counts.keys().copied().collect();
        }
        self.cells.clear();
        self.divider = None;
        self.focus = None;
        self.pressed = None;
        self.tooltips.clear();
        if selected.is_empty() {
            self.height = 74.0;
            return;
        }
        self.available = available;
        self.shortcuts.clear();
        // Keybinds apply even if the only available command or stance is
        // hidden by the original size > 1 button-row condition.
        for &id in &stances {
            if let Some(binding) = world.unit_stances.all[id as usize].keybind {
                self.shortcuts.push((binding, PlacementCommand::Stance(id)));
            }
        }
        for &id in &commands {
            if let Some(binding) = world.unit_commands[id as usize].keybind {
                self.shortcuts.push((binding, PlacementCommand::Command(id)));
            }
        }
        let mut bottom = 4.0;
        if stances.len() > 1 {
            bottom = self.add_buttons(&stances, PlacementCommand::Stance, bottom);
            if commands.len() > 1 {
                self.divider = Some(bottom + 7.0);
                bottom += 17.0;
            }
        }
        if commands.len() > 1 {
            bottom = self.add_buttons(&commands, PlacementCommand::Command, bottom);
        }
        let rows = counts.len().div_ceil(7);
        for (index, (id, count)) in counts.into_iter().enumerate() {
            self.cells.push(CommandCell {
                action: PlacementCommand::Unit(id),
                bounds: Bounds::new(
                    8.0 + (index % 7) as f32 * 40.0,
                    bottom + 4.0 + (rows - 1 - index / 7) as f32 * 40.0,
                    32.0,
                    32.0,
                ),
                count,
                visual_pressed_until: 0,
            });
        }
        self.height = bottom + rows as f32 * 40.0 + 34.0;
    }
    fn add_buttons(
        &mut self,
        ids: &[ContentId],
        action: fn(ContentId) -> PlacementCommand,
        bottom: f32,
    ) -> f32 {
        let rows = ids.len().div_ceil(6);
        for (index, &id) in ids.iter().enumerate() {
            self.cells.push(CommandCell {
                action: action(id),
                bounds: Bounds::new(
                    1.0 + (index % 6) as f32 * 50.0,
                    bottom + (rows - 1 - index / 6) as f32 * 50.0,
                    50.0,
                    50.0,
                ),
                count: 0,
                visual_pressed_until: 0,
            });
        }
        bottom + rows as f32 * 50.0 + 4.0
    }
    fn draw(
        &self,
        list: &mut DrawList,
        frame: Bounds,
        scale: f32,
        logic: &Logic,
        bundle: &Bundle,
        styles: &Styles,
        pointer: [f32; 2],
    ) {
        let cx = frame.x + frame.width * 0.5;
        let top = frame.y + frame.height;
        list.nine_patch("pane-2", frame.rect(), scale);
        list.text(
            bundle.resolve("@commandmode.name"),
            [cx, top - 14.0 * scale],
            scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.color = Pal::ACCENT;
        list.rect(
            frame.x + 20.0 * scale,
            top - 30.0 * scale,
            frame.width - 40.0 * scale,
            3.0 * scale,
        );
        if let Some(y) = self.divider {
            list.color = Pal::GRAY;
            list.rect(
                frame.x + 7.0 * scale,
                frame.y + y * scale,
                frame.width - 14.0 * scale,
                3.0 * scale,
            );
        }
        if self.cells.is_empty() {
            list.color = crate::arc::graphics::Color::LIGHT_GRAY;
            list.text(
                bundle.resolve("@commandmode.nounits"),
                [cx, frame.y + 21.0 * scale],
                scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for cell in &self.cells {
            let bounds = cell.screen_bounds(frame, scale);
            let hovered = self.desktop && bounds.contains(pointer[0], pointer[1]);
            let pressed = self.pressed == Some(cell.action)
                || hovered && self.focus.is_some_and(|(_, action)| action == cell.action);
            let icon = match cell.action {
                PlacementCommand::Unit(id) => {
                    let icon = logic.units.unit_type(id).ui_icon.as_ref().unwrap();
                    let fit = (bounds.width / icon.width).min(bounds.height / icon.height);
                    list.color = if hovered || pressed {
                        crate::arc::graphics::Color::LIGHT_GRAY
                    } else {
                        WHITE
                    };
                    list.sprite(
                        &icon.name,
                        bounds.x + bounds.width * 0.5,
                        bounds.y + bounds.height * 0.5,
                        icon.width * fit,
                        icon.height * fit,
                        0.0,
                    );
                    list.color = WHITE;
                    list.text(
                        cell.count.to_string(),
                        [bounds.x, bounds.y],
                        scale,
                        0.0,
                        align::LEFT | align::BOTTOM,
                        FontKind::Outline,
                    );
                    continue;
                }
                PlacementCommand::Command(id) => logic.world.unit_commands[id as usize].get_icon(),
                PlacementCommand::Stance(id) => {
                    logic.world.unit_stances.all[id as usize].get_icon(&logic.world.items)
                }
            };
            let state = if pressed || cell.visual_pressed_until > crate::arc::util::Time::millis() {
                "down"
            } else if self.active.contains(&cell.action) {
                "checked"
            } else if hovered {
                "over"
            } else {
                "up"
            };
            styles
                .get("clearNoneTogglei")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, scale, 1.0);
            icon.draw(
                list,
                Bounds::new(
                    bounds.x + 9.0 * scale,
                    bounds.y + 9.0 * scale,
                    32.0 * scale,
                    32.0 * scale,
                ),
                scale,
                1.0,
            );
        }
    }
}
impl CommandCell {
    fn screen_bounds(&self, frame: Bounds, scale: f32) -> Bounds {
        Bounds::new(
            frame.x + self.bounds.x * scale,
            frame.y + self.bounds.y * scale,
            self.bounds.width * scale,
            self.bounds.height * scale,
        )
    }
}

pub struct PlacementFragment {
    pub current_category: Category,
    pub menu_hover_block: Option<ContentRef>,
    pub flow: super::placement_flow::PlacementFlow,
    hover: Option<Hover>,
    hovered_bounds: Option<Bounds>,
    info_header: Option<(ContentRef, f32)>,
    unit_bars: Vec<Bar>,
    building_bars: super::building_bars::BuildingBars,
    building_consumption: super::building_consumption::BuildingConsumption,
    selected_blocks: [Option<ContentRef>; 10],
    scroll_positions: [f32; 10],
    scroll_gesture: Option<ScrollGesture>,
    grid_rows: [usize; 10],
    category_empty: [bool; 10],
    block_select_end: bool,
    block_select_seq: i32,
    block_select_seq_millis: i64,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    mobile_input: bool,
    shown: bool,
    margin_right: f32,
    margin_bottom: f32,
    command_panel: Rc<RefCell<CommandPanel>>,
    show_commands: bool,
}
impl Default for PlacementFragment {
    fn default() -> Self {
        Self {
            current_category: Category::Distribution,
            menu_hover_block: None,
            flow: super::placement_flow::PlacementFlow::default(),
            hover: None,
            hovered_bounds: None,
            info_header: None,
            unit_bars: Vec::new(),
            building_bars: super::building_bars::BuildingBars::default(),
            building_consumption: super::building_consumption::BuildingConsumption::default(),
            selected_blocks: std::array::from_fn(|_| None),
            scroll_positions: [0.0; 10],
            scroll_gesture: None,
            grid_rows: [0; 10],
            category_empty: [false; 10],
            block_select_end: false,
            block_select_seq: 0,
            block_select_seq_millis: 0,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: None,
            mobile_input: false,
            shown: true,
            margin_right: 0.0,
            margin_bottom: 0.0,
            command_panel: Default::default(),
            show_commands: false,
        }
    }
}
impl PlacementFragment {
    pub fn register_command_events(
        &self,
        events: &crate::core::simulation_events::SimulationEventBus,
        selected: crate::input::CommandSelection,
    ) {
        let panel = self.command_panel.clone();
        events.run(crate::game::event_type::Trigger::UnitCommandChange, move |_, context| {
            panel.borrow_mut().refresh(
                &selected.borrow(),
                context.world,
                context.units.world,
                true,
            );
            Ok(())
        });
    }
    pub(crate) fn set_margins(&mut self, platform: super::menu_fragment::MenuPlatform) {
        self.margin_right = platform.margin_right;
        self.margin_bottom = platform.margin_bottom;
    }
    pub fn set_mobile_input(
        &mut self,
        mobile_input: bool,
        shown: bool,
        platform: super::menu_fragment::MenuPlatform,
        handler: &InputHandler,
        logic: &Logic,
        pressed: Option<PlacementCommand>,
    ) {
        self.mobile_input = mobile_input;
        self.shown = shown;
        self.set_margins(platform);
        self.show_commands = shown && handler.command_mode;
        if self.show_commands {
            let mut panel = self.command_panel.borrow_mut();
            panel.desktop = !platform.mobile;
            panel.pressed = pressed;
            panel.refresh(&handler.command_units.borrow(), &logic.world, &logic.units, false);
        } else {
            self.command_panel.borrow_mut().focus = None;
        }
        if !shown || self.show_commands {
            self.menu_hover_block = None;
            self.pressed = None;
            self.scroll_gesture = None;
        }
    }
    pub fn command_at(&self, [x, y]: [f32; 2]) -> Option<PlacementCommand> {
        if !self.show_commands {
            return None;
        }
        let frame = self.frame();
        self.command_panel.borrow()
            .cells
            .iter()
            .find(|cell| cell.screen_bounds(frame, self.scale).contains(x, y))
            .map(|cell| cell.action)
    }
    pub fn command_panel_contains(&self, point: [f32; 2]) -> bool {
        self.show_commands && self.frame().contains(point[0], point[1])
    }
    pub fn command_button_at(&self, button: Key, point: [f32; 2]) -> Option<PlacementCommand> {
        self.command_at(point).filter(|action| {
            button == Key::MouseLeft
                || button == Key::MouseRight && matches!(action, PlacementCommand::Unit(_))
        })
    }
    pub fn command_click(
        &mut self,
        event: &UiInput,
        point: [f32; 2],
    ) -> Option<(PlacementCommand, bool)> {
        if !self.show_commands {
            return None;
        }
        let (button, down) = match event {
            UiInput::PointerDown => (Key::MouseLeft, true),
            UiInput::PointerUp => (Key::MouseLeft, false),
            UiInput::PointerRightDown => (Key::MouseRight, true),
            UiInput::PointerRightUp => (Key::MouseRight, false),
            _ => return None,
        };
        let target = self.command_button_at(button, point);
        let mut panel = self.command_panel.borrow_mut();
        if down {
            panel.focus = target.map(|action| (button, action));
            if let Some(action @ (PlacementCommand::Command(_) | PlacementCommand::Stance(_))) = target {
                let cell = panel.cells.iter_mut().find(|cell| cell.action == action).unwrap();
                cell.visual_pressed_until = crate::arc::util::Time::millis() + 100;
            }
            return None;
        }
        let (pressed, action) = panel.focus?;
        if pressed != button {
            return None;
        }
        panel.focus = None;
        (target == Some(action)).then_some((action, button == Key::MouseRight))
    }
    pub fn command_shortcuts(
        &self,
        input: &InputState,
        bindings: &KeyBindings,
    ) -> Vec<PlacementCommand> {
        if !self.show_commands {
            return Vec::new();
        }
        self.command_panel.borrow().shortcuts
            .iter()
            .filter_map(|&(key, command)| input.tap(bindings, key).then_some(command))
            .collect()
    }
    pub fn mobile_toolbar_shown(&self) -> bool {
        self.shown && self.mobile_input && !self.show_commands
    }
    /// Arc's mobile Tooltip retains its listener while held. Preserve that
    /// identity across the selection's count and checked-state updates.
    pub fn command_tooltip_targets(&mut self, logic: &Logic, bundle: &Bundle) -> Vec<TooltipTarget> {
        if !self.show_commands {
            return Vec::new();
        }
        let frame = self.frame();
        let panel = &mut *self.command_panel.borrow_mut();
        let mut targets = Vec::new();
        for cell in &panel.cells {
            if !panel.desktop && matches!(cell.action, PlacementCommand::Unit(_)) {
                continue;
            }
            let tooltip = panel.tooltips.entry(cell.action).or_insert_with(|| {
                let text = match cell.action {
                    PlacementCommand::Command(id) => logic.world.unit_commands[id as usize].localized(bundle).to_owned(),
                    PlacementCommand::Stance(id) => logic.world.unit_stances.all[id as usize].localized(bundle, &logic.world.items),
                    PlacementCommand::Unit(id) => logic.units.unit_type(id).localized_name.clone(),
                };
                let tooltip = Tooltip::new(text);
                tooltip.set_allow_mobile(!matches!(cell.action, PlacementCommand::Unit(_)));
                tooltip
            });
            targets.push(TooltipTarget {
                tooltip: tooltip.clone(),
                bounds: cell.screen_bounds(frame, self.scale),
            });
        }
        targets
    }
    pub fn stance_checked(&self, id: ContentId) -> bool {
        self.command_panel.borrow().active.contains(&PlacementCommand::Stance(id))
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub fn world_loaded(&mut self, selected: &mut Option<ContentRef>) {
        self.current_category = Category::Distribution;
        *selected = None;
        self.menu_hover_block = None;
        self.scroll_gesture = None;
        self.pressed = None;
        self.hover = None;
        self.hovered_bounds = None;
        self.unit_bars.clear();
        self.building_bars.clear();
        self.building_consumption.clear();
        *self.command_panel.borrow_mut() = CommandPanel::default();
        self.show_commands = false;
    }
    pub fn reset(&mut self) {
        self.selected_blocks = std::array::from_fn(|_| None);
    }
    pub fn cancel_pointer(&mut self) {
        self.pressed = None;
        self.scroll_gesture = None;
        let mut panel = self.command_panel.borrow_mut();
        panel.pressed = None;
        panel.focus = None;
    }
    pub fn by_category<U: UnlockContext>(
        &self,
        category: Category,
        context: &PlacementContext<'_, U>,
    ) -> Vec<ContentRef> {
        context
            .logic
            .world
            .blocks
            .iter()
            .filter(|block| {
                block.category == category
                    && context.visible(block)
                    && context.environment_buildable(block)
            })
            .map(|block| block.reference())
            .collect()
    }
    pub fn unlocked_by_category<U: UnlockContext>(
        &self,
        category: Category,
        context: &PlacementContext<'_, U>,
    ) -> Vec<ContentRef> {
        let mut result: Vec<_> = context
            .logic
            .world
            .blocks
            .iter()
            .filter(|block| {
                block.category == category && context.visible(block) && context.unlocked(block)
            })
            .map(|block| block.reference())
            .collect();
        result.sort_by_key(|reference| {
            !context.placeable(context.logic.world.resolve_block(reference))
        });
        result
    }
    fn selected_block<U: UnlockContext>(
        &mut self,
        category: Category,
        context: &PlacementContext<'_, U>,
    ) -> Option<ContentRef> {
        // Arc ObjectMap.get(key, supplier) invokes the supplier for a stored null value too.
        if self.selected_blocks[category as usize].is_none() {
            self.selected_blocks[category as usize] = self
                .by_category(category, context)
                .into_iter()
                .find(|reference| context.unlocked(context.logic.world.resolve_block(reference)));
        }
        self.selected_blocks[category as usize].clone()
    }
    fn remember(&mut self, selected: Option<&ContentRef>) {
        self.selected_blocks[self.current_category as usize] = selected.cloned();
    }
    fn set_category<U: UnlockContext>(
        &mut self,
        category: Category,
        context: &PlacementContext<'_, U>,
    ) {
        self.current_category = category;
        self.scroll_gesture = None;
        self.clamp_scroll();
        self.update_menu_hover(context);
    }
    pub fn rebuild<U: UnlockContext>(&mut self, context: &PlacementContext<'_, U>) {
        for category in Category::ALL {
            let count = self.unlocked_by_category(category, context).len();
            self.grid_rows[category as usize] = count.div_ceil(4);
            self.category_empty[category as usize] = count == 0;
        }
        if self.category_empty[self.current_category as usize] {
            if let Some(category) = self
                .categories()
                .into_iter()
                .find(|category| !self.category_empty[*category as usize])
            {
                self.current_category = category;
            }
        }
        self.clamp_scroll();
        self.update_menu_hover(context);
    }
    fn categories(&self) -> Vec<Category> {
        let mut result = Category::ALL.to_vec();
        result.sort_by_key(|category| self.category_empty[*category as usize]);
        result
    }
    pub fn grid_update<U: UnlockContext>(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        time_millis: i64,
        keyboard_captured: bool,
        selected: &mut Option<ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        if keyboard_captured || !self.shown || self.show_commands {
            return false;
        }
        for (index, binding) in BLOCK_SELECT.into_iter().enumerate() {
            if !input.tap(bindings, binding) {
                continue;
            }
            if index > 9 {
                let blocks = self.unlocked_by_category(self.current_category, context);
                let current = self.selected_block(self.current_category, context);
                if let Some(mut position) = blocks
                    .iter()
                    .position(|reference| Some(reference) == current.as_ref())
                {
                    match index {
                        10 => position = (position + blocks.len() - 1) % blocks.len(),
                        11 => position = (position + 1) % blocks.len(),
                        12 => {
                            position = if position > 3 {
                                position - 4
                            } else {
                                blocks.len() - blocks.len() % 4 + position
                            };
                            if position >= blocks.len() {
                                position -= 4;
                            }
                        }
                        13 => {
                            position = if (position as i32) < (blocks.len() as i32 - 4) {
                                position + 4
                            } else {
                                position % 4
                            }
                        }
                        _ => unreachable!(),
                    }
                    *selected = Some(blocks[position].clone());
                    self.remember(selected.as_ref());
                }
            } else if self.block_select_end
                || time_millis.wrapping_sub(self.block_select_seq_millis) > 400
            {
                let category = Category::ALL[index];
                if !self.unlocked_by_category(category, context).is_empty() {
                    self.set_category(category, context);
                    if selected.is_some() {
                        *selected = self.selected_block(category, context);
                    }
                    self.block_select_end = false;
                    self.block_select_seq = 0;
                    self.block_select_seq_millis = time_millis;
                }
            } else {
                let mut block_index = index as i32;
                if self.block_select_seq == 0 {
                    self.block_select_seq = block_index + 1;
                } else {
                    block_index +=
                        (self.block_select_seq - if block_index != 9 { 0 } else { 1 }) * 10;
                    self.block_select_end = true;
                }
                let blocks = self.by_category(self.current_category, context);
                if block_index >= blocks.len() as i32
                    || !context.unlocked(
                        context
                            .logic
                            .world
                            .resolve_block(&blocks[block_index as usize]),
                    )
                {
                    return true;
                }
                *selected = Some(blocks[block_index as usize].clone());
                self.remember(selected.as_ref());
                self.block_select_seq_millis = time_millis;
            }
            return true;
        }
        for (binding, next) in [
            (Binding::CategoryPrev, false),
            (Binding::CategoryNext, true),
        ] {
            if input.tap(bindings, binding) {
                let mut count = 0;
                loop {
                    self.current_category = if next {
                        self.current_category.next()
                    } else {
                        self.current_category.prev()
                    };
                    count += 1;
                    if !self.category_empty[self.current_category as usize] || count >= 10 {
                        break;
                    }
                }
                self.set_category(self.current_category, context);
                *selected = self.selected_block(self.current_category, context);
                return true;
            }
        }
        false
    }

    pub fn update_pick<U: UnlockContext>(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        cursor_world: [f32; 2],
        player_id: crate::EntityId,
        scene_has_dialog: bool,
        context: &PlacementContext<'_, U>,
    ) -> std::io::Result<Option<PlacementPick>> {
        use crate::world::building_configuration::configuration_for_reference;
        if scene_has_dialog || !self.shown || !context.player_is_builder || !input.tap(bindings, Binding::Pick) {
            return Ok(None);
        }
        let logic = context.logic;
        let world = &logic.world;
        let Some(tile) = world.tile_world(cursor_world[0], cursor_world[1]) else {
            return Ok(None);
        };
        let player = logic.players.player(player_id);
        let build = tile.build.as_ref()
            .map(|reference| world.resolve_building_ref(&logic.units, reference, None))
            .filter(|build| !logic.fog.building_in_fog(
                build, player.team, world, &logic.state.rules, logic.state.is_campaign(),
            ));
        let mut picked = build.map(|build| {
            world.construction.states.get(&build.id)
                .map_or_else(|| build.block.clone(), |state| state.current.clone())
        });
        let mut config = match build {
            Some(build) if world.resolve_block(&build.block).copy_config => {
                match configuration_for_reference(world, &logic.units, &build.reference)? {
                    Object::Null => None,
                    value => Some(Rc::new(value)),
                }
            }
            _ => None,
        };
        // The first queued plan under the cursor takes precedence even when
        // replacing a visible building, and may explicitly clear its config.
        if let Some(unit) = &player.unit {
            for plan in &logic.units.resolve_ref(world, unit, None).plans {
                if plan.is_null() {
                    continue;
                }
                let plan = plan.borrow();
                if plan.breaking {
                    continue;
                }
                let reference = plan.block.as_ref().unwrap();
                if Build::bounds(world.resolve_block(reference), plan.x, plan.y)
                    .contains(cursor_world[0], cursor_world[1])
                {
                    picked = Some(reference.clone());
                    config = plan.config.clone();
                    break;
                }
            }
        }
        if picked.is_none() && logic.state.is_editor() {
            picked = [&tile.block, &tile.overlay, &tile.floor]
                .into_iter()
                .find(|reference| !world.resolve_block(reference).is_air())
                .cloned();
        }
        let Some(reference) = picked else {
            return Ok(None);
        };
        if build.is_none() && config.is_none() {
            config = world.environment.get_config(tile, &reference)
                .map(|value| Rc::new(Object::Integer(value)));
        }
        let block = world.resolve_block(&reference);
        if !logic.state.is_editor() && !(context.visible(block) && context.unlocked(block)) {
            return Ok(None);
        }
        if context.visible(block) {
            self.set_category(block.category, context);
        }
        Ok(Some(PlacementPick {
            rotation: world.environment.picked_rotation(tile, &reference),
            block: reference,
            config,
        }))
    }

    pub fn block_info<U: UnlockContext>(
        &self,
        input: &InputState,
        bindings: &KeyBindings,
        cursor_world: [f32; 2],
        player_id: crate::EntityId,
        scene_has_mouse: bool,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Vec<UiAction> {
        if !self.shown || !input.tap(bindings, Binding::BlockInfo) {
            return Vec::new();
        }
        let logic = context.logic;
        if let Some(Hover::Unit(reference)) =
            self.hovered(logic, player_id, cursor_world, scene_has_mouse)
        {
            let unit = logic.units.resolve_ref(&logic.world, &reference, None);
            let definition = logic.units.unit_type(unit.type_id);
            if definition.unlockable.unlocked_now(context.unlock) {
                return vec![UiAction::ShowContentInfo(ContentValue::Other(ContentKey {
                    content_type: ContentType::Unit,
                    id: unit.type_id,
                }))];
            }
        }
        let block = self
            .menu_hover_block
            .as_ref()
            .or(selected)
            .cloned()
            .or_else(|| {
                logic.world.build_world(cursor_world[0], cursor_world[1])
                    .map(|build| {
                        logic.world.construction.states.get(&build.id)
                            .map_or_else(|| build.block.clone(), |state| state.current.clone())
                    })
            });
        if let Some(reference) = block {
            if logic.world.resolve_block(&reference).unlocked_now(context.unlock) {
                return vec![UiAction::ShowBlockInfo(reference)];
            }
        }
        Vec::new()
    }
    pub fn picked<U: UnlockContext>(
        &mut self,
        block: &ContentRef,
        context: &PlacementContext<'_, U>,
    ) {
        let block = context.logic.world.resolve_block(block);
        if context.visible(block) {
            self.set_category(block.category, context);
        }
    }
    pub fn frame(&self) -> Bounds {
        // ScrollPane.getPrefWidth includes the smallPane knob only when
        // scrolling. The category table remains anchored at the right edge.
        let width = (if self.scroll_max() > 0.0 {
            314.0
        } else {
            302.0
        }) * self.scale;
        let height = if self.show_commands {
            self.command_panel.borrow().height
        } else {
            250.0
        };
        Bounds::new(
            self.width - self.margin_right - width,
            self.margin_bottom,
            width,
            height * self.scale,
        )
    }
    fn info_y(&self) -> f32 {
        let frame = self.frame();
        frame.y + frame.height + 4.0 * self.scale
    }
    pub fn toolbar_bounds(&self, index: usize) -> Bounds {
        let frame = self.frame();
        Bounds::new(
            frame.x + (4.0 + index as f32 * 48.0) * self.scale,
            frame.y,
            48.0 * self.scale,
            48.0 * self.scale,
        )
    }
    fn desktop_toolbar_count(&self, campaign: bool) -> usize {
        if self.mobile_input || self.show_commands {
            0
        } else if campaign {
            4
        } else {
            2
        }
    }
    fn grid(&self) -> Bounds {
        let frame = self.frame();
        Bounds::new(
            frame.x + 4.0 * self.scale,
            frame.y + 52.0 * self.scale,
            frame.width - 108.0 * self.scale,
            194.0 * self.scale,
        )
    }
    fn scroll_max(&self) -> f32 {
        self.grid_rows[self.current_category as usize].saturating_sub(4) as f32 * 46.0 * self.scale
    }
    fn clamp_scroll(&mut self) {
        let max = self.scroll_max();
        let value = &mut self.scroll_positions[self.current_category as usize];
        *value = (*value).clamp(0.0, max);
    }
    fn scroll_bar(&self) -> Option<(Bounds, Bounds)> {
        let max = self.scroll_max();
        if max == 0.0 {
            return None;
        }
        let grid = self.grid();
        // Tex.scrollKnobVerticalThin is 12x40 before Scl.
        let width = 12.0 * self.scale;
        let track = Bounds::new(grid.x + grid.width - width, grid.y, width, grid.height);
        let height = (grid.height * grid.height / (grid.height + max))
            .floor()
            .max(40.0 * self.scale);
        let percent = self.scroll_positions[self.current_category as usize] / max;
        let offset = ((track.height - height) * (1.0 - percent)).floor();
        Some((track, Bounds::new(track.x, track.y + offset, width, height)))
    }
    fn press_grid(&mut self) -> bool {
        let Some((track, knob)) = self.scroll_bar() else {
            return false;
        };
        let [x, y] = self.pointer;
        if track.contains(x, y) {
            if knob.contains(x, y) {
                self.scroll_gesture = Some(ScrollGesture::Knob(y - knob.y));
            } else {
                let direction = if y < knob.y { 1.0 } else { -1.0 };
                self.scroll_positions[self.current_category as usize] += direction * track.height;
                self.clamp_scroll();
            }
            return true;
        }
        if self.grid().contains(x, y) {
            self.scroll_gesture = Some(ScrollGesture::Tap(self.pointer));
        }
        false
    }
    fn drag_grid(&mut self, previous: [f32; 2]) {
        let [x, y] = self.pointer;
        let category = self.current_category as usize;
        match self.scroll_gesture {
            Some(ScrollGesture::Knob(grab)) => {
                if let Some((track, knob)) = self.scroll_bar() {
                    let percent = 1.0 - (y - grab - track.y) / (track.height - knob.height);
                    self.scroll_positions[category] = percent.clamp(0.0, 1.0) * self.scroll_max();
                }
            }
            Some(ScrollGesture::Tap(start))
                if (x - start[0]).abs() < 20.0 && (y - start[1]).abs() < 20.0 => {}
            Some(ScrollGesture::Tap(_) | ScrollGesture::Pan) => {
                self.pressed = None;
                self.scroll_gesture = Some(ScrollGesture::Pan);
                self.scroll_positions[category] += y - previous[1];
                self.clamp_scroll();
            }
            None => {}
        }
    }
    fn block_at<U: UnlockContext>(
        &self,
        [x, y]: [f32; 2],
        context: &PlacementContext<'_, U>,
    ) -> Option<ContentRef> {
        if !self.has_scroll_focus([x, y]) {
            return None;
        }
        self.unlocked_by_category(self.current_category, context)
            .into_iter()
            .enumerate()
            .find(|(index, _)| self.block_bounds(*index).contains(x, y))
            .map(|(_, block)| block)
    }
    fn update_menu_hover<U: UnlockContext>(&mut self, context: &PlacementContext<'_, U>) {
        self.menu_hover_block = self.block_at(self.pointer, context);
    }
    /// The block ScrollPane requests scroll focus on enter; its update clears
    /// that focus as soon as the hovered actor is outside this pane.
    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.shown && !self.show_commands && self.grid().contains(point[0], point[1])
    }
    fn category_bounds(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width - self.margin_right - (2 - index % 2) as f32 * 50.0 * self.scale,
            self.margin_bottom + (4 - index / 2) as f32 * 50.0 * self.scale,
            50.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn block_bounds(&self, index: usize) -> Bounds {
        let grid = self.grid();
        Bounds::new(
            grid.x + 5.0 * self.scale + (index % 4) as f32 * 46.0 * self.scale,
            grid.y + grid.height - 5.0 * self.scale - (index / 4 + 1) as f32 * 46.0 * self.scale
                + self.scroll_positions[self.current_category as usize],
            46.0 * self.scale,
            46.0 * self.scale,
        )
    }
    fn block_label<U: UnlockContext>(
        &self,
        id: &ContentRef,
        context: &PlacementContext<'_, U>,
        bindings: Option<&KeyBindings>,
        bundle: &Bundle,
    ) -> String {
        let mut name = context.logic.world.resolve_block(id).localized_name.clone();
        if let Some(bindings) = bindings
            && let Some(index) = self
                .by_category(self.current_category, context)
                .iter()
                .position(|block| block == id)
            && (index + 1) / 10 <= BLOCK_SELECT.len()
        {
            let key = |i: usize| match bindings.get(BLOCK_SELECT[i]) {
                BindingValue::Key(key) => key.display_name(),
                BindingValue::Axis(_, _) => unreachable!("block selection uses single keys"),
            };
            name.push_str(&bundle.format(
                "placement.blockselectkeys",
                &[key(self.current_category as usize)],
            ));
            if index >= 10 {
                name.push_str(key((index + 1) / 10 - 1));
                name.push(',');
            }
            name.push_str(key(index % 10));
            name.push(']');
        }
        name
    }
    fn info_bounds<U: UnlockContext>(
        &self,
        id: &ContentRef,
        context: &PlacementContext<'_, U>,
    ) -> (Bounds, Bounds) {
        let block = context.logic.world.resolve_block(id);
        let header = self
            .info_header
            .as_ref()
            .filter(|(block, _)| block == id)
            .map_or(35.0 * self.scale, |(_, height)| *height);
        let extra = if self.unplaceable_reason(block, context).is_some() {
            46.0
        } else {
            0.0
        };
        let bounds = Bounds::new(
            self.frame().x,
            self.info_y(),
            self.frame().width,
            header + (16.0 + block.requirements.len() as f32 * 22.0 + extra) * self.scale,
        );
        let info = Bounds::new(
            bounds.x + bounds.width - 40.0 * self.scale,
            bounds.y + bounds.height - header - 5.0 * self.scale,
            40.0 * self.scale,
            header + 5.0 * self.scale,
        );
        (bounds, info)
    }
    // Units.closestOverlap: test hitbox overlap with the cursor square, then
    // compare center distances without imposing a second circular range test.
    fn hovered_unit(
        logic: &Logic,
        player_id: crate::EntityId,
        cursor: [f32; 2],
    ) -> Option<UnitRef> {
        let player = logic.players.player(player_id);
        let mut closest = None;
        let mut closest_distance = 0.0;
        for reference in logic.units.units_in_rect(
            &logic.world,
            Some(player.team),
            crate::arc::math::Rect::new(cursor[0] - 5.0, cursor[1] - 5.0, 10.0, 10.0),
        ) {
            let unit = logic.units.resolve_ref(&logic.world, &reference, None);
            if !unit.is_valid()
                || matches!(&unit.controller, UnitControllerKind::Player(owner) if owner.ptr_eq(&player.reference))
                || !logic.units.unit_type(unit.type_id).hoverable
            {
                continue;
            }
            let distance = (unit.x - cursor[0]).powi(2) + (unit.y - cursor[1]).powi(2);
            if closest.is_none() || distance < closest_distance {
                closest = Some(reference);
                closest_distance = distance;
            }
        }
        closest
    }

    // Tile.displayable / Tile.display. A wall deposit takes precedence over the
    // underlying floor. Ordinary floors and deposits only show through air.
    fn tile_display(logic: &Logic, tile: &Tile) -> Option<Hover> {
        let world = &logic.world;
        let block = world.resolve_block(&tile.block);
        let overlay = world.resolve_block(&tile.overlay);
        let floor = world.resolve_block(&tile.floor);
        let wall = wall_drop(world, tile).is_some();
        let floor_drop = (!overlay.is_air() && overlay.item_drop.is_some())
            || floor.item_drop.is_some()
            || world.floor(&tile.floor).unwrap().liquid_drop.is_some();
        if !wall && !(block.is_air() && floor_drop) {
            return None;
        }
        let display = if block.item_drop.is_some() {
            &tile.block
        } else if overlay.item_drop.is_some() || wall {
            &tile.overlay
        } else {
            &tile.floor
        };
        Some(Hover::Tile(display.clone()))
    }

    fn hovered(
        &self,
        logic: &Logic,
        player_id: crate::EntityId,
        cursor: [f32; 2],
        scene_has_mouse: bool,
    ) -> Option<Hover> {
        if !self.shown
            || scene_has_mouse
            || self.frame().contains(self.pointer[0], self.pointer[1])
            || self
                .hovered_bounds
                .is_some_and(|b| b.contains(self.pointer[0], self.pointer[1]))
        {
            return None;
        }
        if let Some(unit) = Self::hovered_unit(logic, player_id, cursor) {
            return Some(Hover::Unit(unit));
        }
        let tile = logic.world.tile_world(cursor[0], cursor[1])?;
        let rules = &logic.state.rules;
        let in_map = |x, y, scale| {
            !rules.limit_map_area
                || crate::arc::math::Rect::new(
                    rules.limit_x as f32 * scale,
                    rules.limit_y as f32 * scale,
                    rules.limit_width as f32 * scale,
                    rules.limit_height as f32 * scale,
                )
                .contains(x, y)
        };
        if !in_map(tile.x as f32, tile.y as f32, 1.0) {
            return None;
        }
        if let Some(reference) = &tile.build {
            use crate::world::blocks::logic::{LogicBlock, MemoryBlock, runtime::LogicDefinition};
            let build = logic
                .world
                .resolve_building_ref(&logic.units, reference, None);
            let block = logic.world.resolve_block(&build.block);
            let definition = logic
                .world
                .processors
                .definitions
                .get(&build.block.object_id())
                .map(|handle| handle.borrow());
            let displayable = match definition.as_deref() {
                Some(LogicDefinition::Processor(_)) => LogicBlock::accessible(block, rules),
                Some(LogicDefinition::Memory(_)) => MemoryBlock::accessible(block, rules),
                _ => true,
            };
            if displayable
                && in_map(build.x, build.y, TILE_SIZE)
                && !logic.fog.building_in_fog(
                    build,
                    logic.players.player(player_id).team,
                    &logic.world,
                    rules,
                    logic.state.is_campaign(),
                )
            {
                self.flow.observe(reference.clone());
                return Some(Hover::Building(reference.clone()));
            }
        }
        Self::tile_display(logic, tile)
    }

    pub fn hovered_unit_ref(&self) -> Option<&UnitRef> {
        match &self.hover {
            Some(Hover::Unit(reference)) => Some(reference),
            _ => None,
        }
    }

    pub fn update_building_hover(
        &mut self,
        logic: &Logic,
        player_id: crate::EntityId,
        cursor: [f32; 2],
        scene_has_mouse: bool,
        selected: Option<&ContentRef>,
    ) {
        let hover = self.hovered(logic, player_id, cursor, scene_has_mouse);
        if self.hover != hover || self.menu_hover_block.as_ref().or(selected).is_some() {
            self.hovered_bounds = None;
            self.unit_bars.clear();
            self.building_bars.clear();
            self.building_consumption.clear();
        }
        self.hover = hover;
    }

    pub fn draw_building_hover(
        &mut self,
        list: &mut DrawList,
        selected: Option<&ContentRef>,
        view: &CampaignView<'_>,
        player_team: crate::TeamId,
        network_active: bool,
        styles: &Styles,
        metrics: &dyn TextMetrics,
        bar_top_width: f32,
        icons: &ContentIcons,
    ) {
        if !self.shown || self.menu_hover_block.as_ref().or(selected).is_some() {
            self.hovered_bounds = None;
            self.building_bars.clear();
            self.building_consumption.clear();
            return;
        }
        let logic = view.logic;
        let bundle = view.bundle;
        let reference = match self.hover.as_ref() {
            Some(Hover::Building(reference)) => reference,
            Some(Hover::Tile(reference)) => {
                let block = logic.world.resolve_block(reference);
                let liquid = logic
                    .world
                    .floor(reference)
                    .and_then(|floor| floor.liquid_drop);
                let (name, icon) = if let Some(id) = liquid {
                    let liquid = &logic.world.liquids[id as usize];
                    (&liquid.localized_name, liquid.ui_icon.as_ref().unwrap())
                } else {
                    let name = if block.kind == BlockKind::OreBlock {
                        &logic.world.items[block.item_drop.unwrap() as usize].localized_name
                    } else {
                        &block.localized_name
                    };
                    (name, block.ui_icon.as_ref().unwrap())
                };
                self.draw_hover_header(list, name, icon, metrics, 0.0);
                return;
            }
            Some(Hover::Unit(reference)) => {
                let unit = logic.units.resolve_ref(&logic.world, reference, None);
                self.draw_unit_hover(
                    list,
                    unit,
                    logic,
                    network_active,
                    bundle,
                    metrics,
                    bar_top_width,
                );
                return;
            }
            None => {
                self.hovered_bounds = None;
                self.building_consumption.hide();
                return;
            }
        };
        self.building_bars
            .prepare(logic, reference, player_team, bundle, icons);
        self.building_consumption.prepare(
            logic,
            reference,
            player_team,
            view.planets,
            view.presets,
        );
        let building = logic
            .world
            .resolve_building_ref(&logic.units, reference, None);
        let (name, header_icon) = super::building_flow_view::display_header(
            &logic.world,
            &logic.units,
            building,
            player_team,
            bundle,
        );
        let pad_label = super::building_flow_view::pad_label(building, view, icons);
        let height = super::building_flow_view::height(
            &logic.world,
            &logic.units,
            building,
            &name,
            pad_label.as_deref(),
            network_active,
            &self.building_bars,
            &self.building_consumption,
            self.scale,
            bundle,
            metrics,
            self.frame().width - 10.0 * self.scale,
        );
        let bounds = Bounds::new(self.frame().x, self.info_y(), self.frame().width, height);
        self.hovered_bounds = Some(bounds);
        super::building_flow_view::draw(
            list,
            logic,
            building,
            (&name, header_icon),
            pad_label,
            network_active,
            &mut self.building_bars,
            &mut self.building_consumption,
            bounds,
            self.scale,
            bundle,
            styles,
            metrics,
            bar_top_width,
            icons,
        );
    }

    fn draw_hover_header(
        &mut self,
        list: &mut DrawList,
        name: &str,
        icon: &TextureRegion,
        metrics: &dyn TextMetrics,
        body_height: f32,
    ) -> Bounds {
        let scale = self.scale;
        let text_height = metrics.wrapped_height(name, FontKind::Default, scale, 190.0 * scale);
        let header_height = (32.0 * scale).max(text_height);
        let bounds = Bounds::new(
            self.frame().x,
            self.info_y(),
            self.frame().width,
            10.0 * scale + header_height + body_height,
        );
        self.hovered_bounds = Some(bounds);
        list.color = WHITE;
        list.nine_patch("button-edge-2", bounds.rect(), scale);
        let center = bounds.y + bounds.height - 5.0 * scale - header_height * 0.5;
        let fit = (32.0 * scale / icon.width).min(32.0 * scale / icon.height);
        list.sprite(
            &icon.name,
            bounds.x + 21.0 * scale,
            center,
            icon.width * fit,
            icon.height * fit,
            0.0,
        );
        list.text_wrapped(
            name,
            [bounds.x + 42.0 * scale, center + text_height * 0.5],
            190.0 * scale,
            scale,
            align::LEFT | align::TOP,
            FontKind::Default,
        );
        Bounds::new(
            bounds.x + 5.0 * scale,
            bounds.y + 5.0 * scale,
            bounds.width - 10.0 * scale,
            body_height,
        )
    }

    // UnitType.display: values are sampled from the live unit every frame;
    // retain each Bar while hovering the same unit for interpolation and blink.
    fn draw_unit_hover(
        &mut self,
        list: &mut DrawList,
        unit: &Unit,
        logic: &Logic,
        network_active: bool,
        bundle: &Bundle,
        metrics: &dyn TextMetrics,
        bar_top_width: f32,
    ) {
        let scale = self.scale;
        let definition = logic.units.unit_type(unit.type_id);
        let name = match &unit.controller {
            UnitControllerKind::Player(owner) => format!(
                "{}\n[lightgray]{}",
                logic.players.resolve_handle(owner).colored_name(),
                definition.localized_name,
            ),
            _ => definition.localized_name.clone(),
        };
        let mut bars = vec![("stat.health", Pal::HEALTH, unit.health_fraction())];
        for ability in &unit.abilities {
            let fraction = match ability {
                Ability::ForceField(field) => unit.shield_comp.shield / field.max,
                Ability::ShieldArc(arc) => {
                    arc.base.data / (arc.max * logic.state.rules.unit_health(unit.team))
                }
                _ => continue,
            };
            bars.push(("stat.shieldhealth", Pal::ACCENT, fraction));
        }
        let carrier = definition.payload_capacity > 0.0
            && matches!(
                unit.entity_kind,
                UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
            );
        if carrier {
            bars.push((
                "stat.payloadcapacity",
                Pal::ITEMS,
                unit.payload_used(&logic.world.blocks) / definition.payload_capacity,
            ));
        }
        let mut rows = Vec::new();
        if let UnitControllerKind::Logic(controller) = &unit.controller {
            rows.push((
                bundle.get("units.processorcontrol").unwrap().to_owned(),
                292.0,
            ));
            rows.push((
                format!(
                    "[lightgray]{} {}",
                    icon_code("settings").unwrap(),
                    unit.flag as i64
                ),
                292.0,
            ));
            if network_active {
                if let Some(last) = controller.as_ref().and_then(|reference| {
                    logic
                        .world
                        .resolve_building_ref(&logic.units, reference, None)
                        .last_accessed
                        .as_deref()
                }) {
                    rows.push((bundle.format("lastaccessed", &[last]), 260.0));
                }
            }
        } else if network_active {
            if let Some(last) = &unit.last_commanded {
                rows.push((bundle.format("lastcommanded", &[last]), 260.0));
            }
        }
        let row_height = |text: &str, width: f32| {
            metrics.wrapped_height(text, FontKind::Default, scale, width * scale)
        };
        let payload_icons = carrier && !unit.payloads.is_empty();
        let height = bars.len() as f32 * 28.0 * scale
            + if payload_icons { 16.0 * scale } else { 0.0 }
            + rows
                .iter()
                .map(|(text, width)| row_height(text, *width))
                .sum::<f32>();
        let body = self.draw_hover_header(
            list,
            &name,
            definition.ui_icon.as_ref().unwrap(),
            metrics,
            height,
        );
        let mut y = body.y + body.height;
        if self.unit_bars.len() != bars.len() {
            self.unit_bars = bars
                .iter()
                .map(|(key, color, fraction)| Bar::new(bundle.get(key).unwrap(), *color, *fraction))
                .collect();
            self.unit_bars[0].blink_color(WHITE);
        }
        for (bar, (_, _, fraction)) in self.unit_bars.iter_mut().zip(bars) {
            y -= 28.0 * scale;
            bar.draw(
                list,
                Bounds::new(
                    body.x + 4.0 * scale,
                    y + 4.0 * scale,
                    body.width - 8.0 * scale,
                    20.0 * scale,
                ),
                fraction,
                logic.time.delta,
                1.0,
                scale,
                bar_top_width,
            );
        }
        if payload_icons {
            let stride = (270.0 / unit.payloads.len() as f32).min(16.0);
            for (index, payload) in unit.payloads.iter().enumerate() {
                let icon = match payload {
                    Payload::Unit(p) => logic.units.unit_type(p.unit.type_id).full_icon.as_ref(),
                    Payload::Build(p) => {
                        logic.world.resolve_block(&p.build.block).full_icon.as_ref()
                    }
                }
                .unwrap();
                let fit = (16.0 * scale / icon.width).min(16.0 * scale / icon.height);
                list.sprite(
                    &icon.name,
                    body.x + (8.0 + index as f32 * stride) * scale,
                    y - 8.0 * scale,
                    icon.width * fit,
                    icon.height * fit,
                    0.0,
                );
            }
            y -= 16.0 * scale;
        }
        for (text, width) in rows {
            let height = row_height(&text, width);
            list.text_wrapped(
                text,
                [body.x, y],
                width * scale,
                scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            y -= height;
        }
    }

    pub fn has_mouse<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        if !self.shown {
            return false;
        }
        self.frame().contains(point[0], point[1])
            || self
                .hovered_bounds
                .is_some_and(|bounds| bounds.contains(point[0], point[1]))
            || self
                .menu_hover_block
                .as_ref()
                .or(selected)
                .is_some_and(|id| self.info_bounds(id, context).0.contains(point[0], point[1]))
    }

    pub fn consumption_tooltip_targets(
        &self,
    ) -> Vec<crate::arc::scene::ui::tooltip::TooltipTarget> {
        if self.hovered_bounds.is_some() {
            self.building_consumption.tooltip_targets()
        } else {
            Vec::new()
        }
    }

    pub fn consumption_hand_cursor_at<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        matches!(
            self.hit_at(point, selected, context),
            Some(Hit::Consumption(_))
        )
    }

    fn hit<U: UnlockContext>(
        &self,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Option<Hit> {
        self.hit_at(self.pointer, selected, context)
    }
    fn hit_at<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Option<Hit> {
        if !self.shown {
            return None;
        }
        if self
            .hovered_bounds
            .is_some_and(|bounds| bounds.contains(point[0], point[1]))
        {
            if let Some(content) = self.building_consumption.content_at(point) {
                let hidden = match &content {
                    crate::ctype::ContentValue::Block(reference) => {
                        context.logic.world.resolve_block(reference).is_hidden(
                            &context.logic.state.rules,
                            Some(context.visibility),
                            context.advanced_launch_pad_unlocked,
                        )
                    }
                    crate::ctype::ContentValue::Other(key) => match key.content_type {
                        crate::ctype::ContentType::Item => {
                            context.logic.world.items[key.id as usize].is_hidden()
                        }
                        crate::ctype::ContentType::Liquid => {
                            context.logic.world.liquids[key.id as usize].is_hidden()
                        }
                        crate::ctype::ContentType::Unit => {
                            context.logic.units.unit_type(key.id).is_hidden()
                        }
                        _ => unreachable!("requirement images are item, liquid or payload content"),
                    },
                };
                if !hidden {
                    return Some(Hit::Consumption(content));
                }
            }
        }
        if self.show_commands {
            return None;
        }
        for (index, category) in self.categories().into_iter().enumerate() {
            if !self.category_empty[category as usize]
                && self.category_bounds(index).contains(point[0], point[1])
            {
                return Some(Hit::Category(category));
            }
        }
        if let Some(id) = self.block_at(point, context) {
            return Some(Hit::Block(id));
        }
        if let Some(block) = self.menu_hover_block.as_ref().or(selected)
            && self.info_bounds(block, context).1.contains(point[0], point[1])
        {
            return context
                .unlocked(context.logic.world.resolve_block(block))
                .then_some(Hit::Info);
        }
        for index in 0..self.desktop_toolbar_count(context.logic.state.is_campaign()) {
            if self.toolbar_bounds(index).contains(point[0], point[1]) {
                return Some(Hit::Toolbar(index));
            }
        }
        None
    }
    /// The grid ScrollPane's gesture listener accepts all pointer buttons;
    /// ordinary buttons accept left only. Background hits are not touch focus.
    pub fn consumes_pointer_down<U: UnlockContext>(
        &self,
        left_button: bool,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        self.has_scroll_focus(point)
            || left_button && self.hit_at(point, selected, context).is_some()
    }
    pub fn input<U: UnlockContext>(
        &mut self,
        event: UiInput,
        input: &InputState,
        selected: &mut Option<ContentRef>,
        context: &PlacementContext<'_, U>,
        content_emoji: impl Fn(&str) -> Option<char>,
    ) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => {
                let previous = self.pointer;
                self.pointer = [x, y];
                self.drag_grid(previous);
                self.update_menu_hover(context);
            }
            UiInput::Scroll { amount } if self.has_scroll_focus(self.pointer) => {
                // Winit is positive up; SdlInput negates that value before
                // applying ScrollPane.getMouseWheelY to the content offset.
                let step = self.grid().height * 0.9 / 4.0;
                self.scroll_positions[self.current_category as usize] -= amount * step;
                self.clamp_scroll();
                self.update_menu_hover(context);
            }
            UiInput::PointerDown => {
                self.pressed = if self.shown && !self.show_commands && self.press_grid() {
                    None
                } else {
                    self.hit(selected.as_ref(), context)
                };
            }
            UiInput::PointerUp => {
                self.scroll_gesture = None;
                let pressed = self.pressed.take();
                if pressed == self.hit(selected.as_ref(), context) {
                    match pressed {
                        Some(Hit::Block(id)) => {
                            if (input.pressed(Key::ShiftLeft) || input.pressed(Key::ControlLeft))
                                && content_emoji(&context.logic.world.resolve_block(&id).name)
                                    .is_some()
                            {
                                return vec![UiAction::CopyToClipboard(
                                    content_emoji(&context.logic.world.resolve_block(&id).name)
                                        .unwrap()
                                        .to_string(),
                                )];
                            }
                            *selected = if selected.as_ref() == Some(&id) {
                                None
                            } else {
                                Some(id)
                            };
                            self.remember(selected.as_ref());
                        }
                        Some(Hit::Category(category)) => {
                            self.set_category(category, context);
                            if selected.is_some() {
                                *selected = self.selected_block(category, context);
                            }
                        }
                        Some(Hit::Info) => {
                            if let Some(id) = self.menu_hover_block.as_ref().or(selected.as_ref()) {
                                return vec![UiAction::ShowBlockInfo(id.clone())];
                            }
                        }
                        Some(Hit::Toolbar(index)) => {
                            return vec![match index {
                                0 => UiAction::Schematics,
                                1 => UiAction::Database,
                                2 => UiAction::PauseCommand(
                                    crate::ui::dialogs::paused_dialog::PauseCommand::Research,
                                ),
                                3 => UiAction::PauseCommand(
                                    crate::ui::dialogs::paused_dialog::PauseCommand::PlanetMap,
                                ),
                                _ => unreachable!(),
                            }];
                        }
                        Some(Hit::Consumption(content)) => {
                            return vec![UiAction::ShowContentInfo(content)];
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn unplaceable_reason<U: UnlockContext>(
        &self,
        block: &Block,
        context: &PlacementContext<'_, U>,
    ) -> Option<PlacementReason> {
        if !context.player_is_builder {
            return Some(PlacementReason::NotBuilder);
        }
        let state = &context.logic.state;
        if state.is_editor() {
            return None;
        }
        if !block.supports_env(state.rules.env) {
            return Some(PlacementReason::Environment);
        }
        if block.is_banned(&state.rules) {
            return Some(PlacementReason::Banned);
        }
        let count = state
            .teams
            .get(context.logic.player_team)
            .map_or(0, |team| team.get_count(&block.reference()));
        if block.is_over_placement_limit(
            context.logic.player_team,
            &state.rules,
            state.is_campaign(),
            count,
        ) {
            return Some(PlacementReason::Limit(
                state.rules.block_limits[&block.reference()],
            ));
        }
        None
    }
    pub fn draw<U: UnlockContext>(
        &mut self,
        list: &mut DrawList,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
        bundle: &Bundle,
        styles: &Styles,
        bindings: Option<&KeyBindings>,
        metrics: &dyn TextMetrics,
    ) {
        self.info_header = None;
        if !self.shown {
            return;
        }
        let frame = self.frame();
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        if frame.y > 0.0 {
            list.nine_patch(
                "pane-left",
                [frame.x, 0.0, frame.width, frame.y],
                self.scale,
            );
        }
        list.color = Pal::GRAY;
        list.rect(
            frame.x,
            frame.y + frame.height,
            frame.width,
            4.0 * self.scale,
        );
        list.color = WHITE;
        if self.show_commands {
            self.command_panel.borrow().draw(
                list, frame, self.scale, context.logic, bundle, styles, self.pointer,
            );
            list.reset();
            return;
        }
        let grid = self.grid();
        list.nine_patch(
            "pane-2",
            [
                frame.x,
                frame.y,
                frame.width - 100.0 * self.scale,
                frame.height,
            ],
            self.scale,
        );
        list.color = rgba(0x454545ff);
        list.rect(
            frame.x + 4.0 * self.scale,
            frame.y + 48.0 * self.scale,
            grid.width,
            4.0 * self.scale,
        );
        list.push_clip(grid.rect());
        let state = &context.logic.state;
        for (index, id) in self
            .unlocked_by_category(self.current_category, context)
            .into_iter()
            .enumerate()
        {
            let block = context.logic.world.resolve_block(&id);
            let bounds = self.block_bounds(index);
            styles
                .get("selecti")
                .drawable(if selected == Some(&id) {
                    "checked"
                } else {
                    "up"
                })
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            let affordable = state.rules.is_infinite_resources(context.logic.player_team)
                || context.core.is_some_and(|core| {
                    core.has_stacks(&block.requirements, state.rules.build_cost_multiplier)
                        || state.rules.infinite_resources
                });
            list.color = if !context.placeable(block) {
                crate::arc::graphics::Color::DARK_GRAY
            } else if affordable && context.player_is_builder {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            let icon = block
                .ui_icon
                .as_ref()
                .expect("Placement content icons are loaded");
            let fit = (32.0 * self.scale / icon.width).min(32.0 * self.scale / icon.height);
            list.sprite(
                &icon.name,
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
        }
        list.pop_clip();
        if let Some((track, knob)) = self.scroll_bar() {
            let style = styles.get("smallPane");
            style
                .drawable("vScroll")
                .unwrap()
                .draw(list, track, self.scale, 1.0);
            style
                .drawable("vScrollKnob")
                .unwrap()
                .draw(list, knob, self.scale, 1.0);
        }
        for (index, category) in self.categories().into_iter().enumerate() {
            let bounds = self.category_bounds(index);
            if self.category_empty[category as usize] {
                styles.drawables["black6"].draw(list, bounds, self.scale, 1.0);
                continue;
            }
            let state = if self.current_category == category {
                "checked"
            } else if self.pressed == Some(Hit::Category(category)) {
                "down"
            } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("clearTogglei")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(category.name()).unwrap(),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
            );
        }
        for (index, icon) in ["paste", "book", "tree", "map"]
            .into_iter()
            .take(self.desktop_toolbar_count(state.is_campaign()))
            .enumerate()
        {
            let bounds = self.toolbar_bounds(index);
            let state = if self.pressed == Some(Hit::Toolbar(index)) {
                "down"
            } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("clearNonei")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 24.0 * self.scale, bounds.y + 24.0 * self.scale],
            );
        }
        if let Some(id) = self.menu_hover_block.as_ref().or(selected) {
            let block = context.logic.world.resolve_block(id);
            let unlocked = context.unlocked(block);
            let label = if unlocked {
                self.block_label(id, context, bindings, bundle)
            } else {
                bundle.get("block.unknown").unwrap().to_owned()
            };
            let text_height =
                metrics.wrapped_height(&label, FontKind::Default, self.scale, 190.0 * self.scale);
            let min_height = if unlocked { 35.0 } else { 32.0 };
            let header = text_height.max(min_height * self.scale);
            self.info_header = Some((id.clone(), header));
            let (bounds, info) = self.info_bounds(id, context);
            let center = info.y + header * 0.5;
            list.color = WHITE;
            list.nine_patch("button-edge-2", bounds.rect(), self.scale);
            let icon = block.ui_icon.as_ref().unwrap();
            let fit = (32.0 * self.scale / icon.width).min(32.0 * self.scale / icon.height);
            list.sprite(
                &icon.name,
                bounds.x + 21.0 * self.scale,
                center,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            list.text_wrapped(
                label,
                [bounds.x + 42.0 * self.scale, center + text_height * 0.5],
                190.0 * self.scale,
                self.scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            if unlocked {
                styles
                    .get("flatBordert")
                    .drawable(if self.pressed == Some(Hit::Info) {
                        "down"
                    } else if info.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, info, self.scale, 1.0);
                list.color = WHITE;
                list.text(
                    "?",
                    [info.x + info.width * 0.5, info.y + info.height * 0.5],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            for (index, requirement) in block.requirements.iter().enumerate() {
                let item = &context.logic.world.items[requirement.item as usize];
                let icon = item
                    .ui_icon
                    .as_ref()
                    .expect("Placement requirement icons are loaded");
                let x = bounds.x + 8.0 * self.scale;
                let y = info.y - (14.0 + index as f32 * 22.0) * self.scale;
                list.color = WHITE;
                let fit = (16.0 * self.scale / icon.width).min(16.0 * self.scale / icon.height);
                list.sprite(
                    &icon.name,
                    x + 8.0 * self.scale,
                    y,
                    icon.width * fit,
                    icon.height * fit,
                    0.0,
                );
                list.color = rgba(0xbfbfbfff);
                list.text(
                    &item.localized_name,
                    [x + 18.0 * self.scale, y],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let cost = (requirement.amount as f32 * state.rules.build_cost_multiplier + 0.5)
                    .floor() as i32;
                let amount = if context.core.is_none()
                    || state.rules.is_infinite_resources(context.logic.player_team)
                {
                    format!("*/{cost}")
                } else {
                    let amount = context.core.unwrap().get(requirement.item);
                    let tint = if (amount as f32) < cost as f32 / 2.0 {
                        "[scarlet]"
                    } else if amount < cost {
                        "[accent]"
                    } else {
                        "[white]"
                    };
                    format!(
                        "{tint}{}[white]/{cost}",
                        format_amount(amount as i64, bundle)
                    )
                };
                list.color = WHITE;
                list.text(
                    amount,
                    [bounds.x + bounds.width - 8.0 * self.scale, y],
                    self.scale,
                    0.0,
                    align::RIGHT,
                    FontKind::Default,
                );
            }
            if let Some(reason) = self.unplaceable_reason(block, context) {
                list.color = crate::arc::graphics::Color::SCARLET;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code("cancel").unwrap(),
                    [bounds.x + 15.0 * self.scale, bounds.y + 22.0 * self.scale],
                );
                list.color = WHITE;
                list.text_wrapped(
                    reason.localized(bundle),
                    [bounds.x + 32.0 * self.scale, bounds.y + 35.0 * self.scale],
                    190.0 * self.scale,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
            }
        }
        list.reset();
    }
}

pub enum PlacementReason {
    NotBuilder,
    Environment,
    Banned,
    Limit(i32),
}
impl PlacementReason {
    pub fn localized(&self, bundle: &Bundle) -> String {
        match self {
            Self::NotBuilder => bundle.resolve("@unit.nobuild").to_owned(),
            Self::Environment => bundle.resolve("@unsupported.environment").to_owned(),
            Self::Banned => bundle.resolve("@banned").to_owned(),
            Self::Limit(limit) => bundle.format("block.limit", &[&limit.to_string()]),
        }
    }
}

#[cfg(test)]
mod mobile_tests {
    use super::*;
    use crate::{
        ai::{UnitCommand, UnitStance, types::{ControllerState, command_ai::CommandAI}},
        arc::math::Rand,
        content::ContentRegistry,
        core::World,
        entities::units::ai_controller::AIController,
        game::team::SHARDED,
        type_::UnitType,
        ui::fragments::menu_fragment::MenuPlatform,
        world::{BlockClass, BlockStore},
    };

    fn fixture() -> (Logic, InputHandler, MenuPlatform, PlacementFragment) {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 1);
        let platform = MenuPlatform {
            mobile: true,
            margin_bottom: 23.0,
            margin_right: 15.0,
            ..Default::default()
        };
        let mut panel = PlacementFragment::default();
        panel.resize(1350.0, 1050.0, 1.5);
        (logic, InputHandler::default(), platform, panel)
    }

    #[test]
    fn command_panel_replaces_both_the_drawn_toolbar_and_grid_touch_focus() {
        let (logic, mut handler, platform, mut panel) = fixture();
        panel.set_mobile_input(true, true, platform, &handler, &logic, None);
        assert!(panel.mobile_toolbar_shown());
        assert_eq!(panel.desktop_toolbar_count(true), 0);
        let toolbar = panel.toolbar_bounds(0);
        assert_eq!(toolbar, Bounds::new(888.0, 23.0, 72.0, 72.0));
        assert!(!panel.has_scroll_focus([900.0, 55.0]));
        assert!(panel.has_scroll_focus([900.0, 123.0]));
        panel.grid_rows[panel.current_category as usize] = 5;
        assert_eq!(panel.toolbar_bounds(0).x, 870.0);
        handler.command_mode = true;
        panel.set_mobile_input(true, true, platform, &handler, &logic, None);
        assert!(!panel.mobile_toolbar_shown());
        assert!(!panel.has_scroll_focus([900.0, 123.0]));
        assert!(panel.command_panel_contains([900.0, 55.0]));
        assert_eq!(panel.command_at([900.0, 55.0]), None);
        panel.set_mobile_input(true, false, platform, &handler, &logic, None);
        assert!(!panel.command_panel_contains([900.0, 55.0]));
        handler.command_mode = false;
        panel.set_mobile_input(false, true, platform, &handler, &logic, None);
        assert!(!panel.mobile_toolbar_shown());
        assert_eq!(panel.desktop_toolbar_count(true), 4);
    }

    #[test]
    fn command_and_stance_cells_track_the_live_selection_and_keep_mobile_tooltip_focus() {
        let (mut logic, mut handler, platform, mut panel) = fixture();
        let mut registry = ContentRegistry::new();
        logic.world.unit_commands = UnitCommand::load_all(&mut registry).unwrap();
        logic.world.unit_stances = UnitStance::load_all(&mut registry, &mut logic.world.unit_commands, &[]).unwrap();
        let mut def = UnitType::new(0, "builder");
        def.commands = vec![UnitCommand::MOVE, UnitCommand::REPAIR];
        def.stances = vec![UnitStance::STOP, UnitStance::HOLD_FIRE];
        for id in [1, 2] {
            let mut unit = Unit::new(id, &def, SHARDED);
            unit.controller = UnitControllerKind::Command;
            unit.added = true;
            let mut base = AIController::new(id, 0.0, &mut Rand::new(1));
            base.bound_object = Some(unit.object_id);
            let mut ai = CommandAI::new(base, &def);
            if id == 1 {
                ai.stances.set(UnitStance::HOLD_FIRE);
            }
            handler.command_units.borrow_mut().push(unit.unit_ref());
            logic.units.ai.controllers.insert(id, ControllerState::Command(ai));
            logic.units.units.insert(id, unit);
        }
        logic.units.unit_types.insert(def.id, std::sync::Arc::new(def));
        handler.command_mode = true;
        let bundle = Bundle::parse("command.move=move\ncommand.repair=repair\nstance.stop=stop\nstance.holdfire=hold").unwrap();
        panel.set_mobile_input(true, true, platform, &handler, &logic, None);
        let first = panel.command_tooltip_targets(&logic, &bundle);
        assert_eq!(first.len(), 4);
        assert_eq!(first[1].tooltip.text(), "hold");
        let hit = [first[1].bounds.x + 1.0, first[1].bounds.y + 1.0];
        assert_eq!(panel.command_at(hit), Some(PlacementCommand::Stance(UnitStance::HOLD_FIRE)));
        assert!(!panel.stance_checked(UnitStance::HOLD_FIRE));
        assert_eq!(panel.command_panel.borrow().cells.last().unwrap().count, 2);
        handler.command_units.borrow_mut().remove(1);
        panel.set_mobile_input(true, true, platform, &handler, &logic, None);
        let next = panel.command_tooltip_targets(&logic, &bundle);
        assert!(first[1].tooltip.same_listener(&next[1].tooltip));
        assert!(panel.stance_checked(UnitStance::HOLD_FIRE));
        assert_eq!(panel.command_panel.borrow().cells.last().unwrap().count, 1);
    }
}
