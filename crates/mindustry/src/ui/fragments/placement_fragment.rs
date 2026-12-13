// Source: core/src/mindustry/ui/fragments/PlacementFragment.java
//! The original category/grid selector. The selected block is borrowed from InputHandler.block.
//! Unit and tile detail panels remain separate from the original building flow panel.
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
    format::format_amount,
    menu_builder::{PaneGesture, pane_bounds},
};
use crate::{
    ContentId,
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        tooltip::{Tooltip, TooltipTarget},
    },
    core::Logic,
    ctype::{ContentRef, ContentValue, UnlockContext},
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, BindingValue, InputState, Key, KeyBindings},
    io::type_io::Object,
    type_::Category,
    world::{Block, blocks::environment::CharacterOverlay, meta::VisibilityContext, modules::ItemModule},
};
use std::rc::Rc;

pub struct PlacementPick {
    pub block: ContentRef,
    pub config: Option<Rc<Object>>,
    pub rotation: Option<i32>,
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
            &self.logic.state.rules.borrow(),
            Some(self.visibility),
            self.advanced_launch_pad_unlocked,
        )
    }
    fn placeable(&self, block: &Block) -> bool {
        block.is_placeable(
            &self.logic.state.rules.borrow(),
            Some(self.visibility),
            self.advanced_launch_pad_unlocked,
        )
    }
    fn environment_buildable(&self, block: &Block) -> bool {
        block.environment_buildable(Some(self.logic.state.get_planet()), self.sun_id)
    }
    pub fn unlocked(&self, block: &Block) -> bool {
        placement_unlocked(
            block, &self.logic.state, self.sun_id, block.unlocked_now_host(self.unlock),
        )
    }
}

/// The original category fields shared by the visible placement fragment and
/// synchronous rule instructions. This handle never owns a second UI state.
#[derive(Clone)]
pub struct PlacementCategories(std::rc::Rc<PlacementCategoryState>);

struct PlacementCategoryState {
    current: std::cell::Cell<Category>,
    empty: [std::cell::Cell<bool>; 10],
    rebuild_header: std::cell::Cell<bool>,
}
impl Default for PlacementCategories {
    fn default() -> Self {
        Self(std::rc::Rc::new(PlacementCategoryState {
            current: std::cell::Cell::new(Category::Distribution),
            empty: std::array::from_fn(|_| std::cell::Cell::new(false)),
            rebuild_header: std::cell::Cell::new(false),
        }))
    }
}
impl PlacementCategories {
    fn current(&self) -> Category {
        self.0.current.get()
    }
    fn set_current(&self, category: Category) {
        self.0.current.set(category);
    }
    fn is_empty(&self, category: Category) -> bool {
        self.0.empty[category as usize].get()
    }
    fn ordered(&self) -> Vec<Category> {
        let mut result = Category::ALL.to_vec();
        result.sort_by_key(|category| self.is_empty(*category));
        result
    }
    fn rebuild(&self, mut blocks: impl FnMut(Category) -> Vec<ContentRef>) {
        for category in Category::ALL {
            self.0.empty[category as usize].set(blocks(category).is_empty());
        }
        if self.is_empty(self.current()) {
            if let Some(category) = self.ordered().into_iter().find(|category| !self.is_empty(*category)) {
                self.set_current(category);
            }
        }
    }
    /// Executes the same placement rebuild at the SetRuleI call site.
    pub fn rebuild_frame(
        &self,
        world: &crate::core::World,
        frame: &crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        self.0.rebuild_header.set(true);
        let state = &*frame.state;
        let client = frame.services.net.client();
        let visibility = crate::core::logic::frame_build_visibility(world, frame);
        let advanced = crate::core::logic::advanced_launch_pad_unlocked_for(world, state, client);
        self.rebuild(|category| unlocked_category_blocks(
            world, state, category, &visibility, advanced, crate::content::Planets::SUN,
            |block| block.unlocked_now_host_rules(state.is_campaign(), client, &state.rules.borrow().researched),
        ));
    }
}

fn placement_unlocked(
    block: &Block,
    state: &crate::game::GameState,
    sun_id: ContentId,
    unlocked: bool,
) -> bool {
    unlocked && block.placeable_player
        && block.environment_buildable(Some(state.get_planet()), sun_id)
        && block.supports_env(state.rules.borrow().env)
}

fn unlocked_category_blocks(
    world: &crate::core::World,
    state: &crate::game::GameState,
    category: Category,
    visibility: &VisibilityContext,
    advanced_launch_pad_unlocked: bool,
    sun_id: ContentId,
    unlocked: impl Fn(&Block) -> bool,
) -> Vec<ContentRef> {
    let mut result: Vec<_> = world.blocks.iter().filter(|block| {
        block.category == category
            && block.is_visible(&state.rules.borrow(), Some(visibility), advanced_launch_pad_unlocked)
            && placement_unlocked(block, state, sun_id, unlocked(block))
    }).map(|block| block.reference()).collect();
    result.sort_by_key(|reference| !world.resolve_block(reference).is_placeable(
        &state.rules.borrow(), Some(visibility), advanced_launch_pad_unlocked,
    ));
    result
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

#[derive(PartialEq)]
enum Hit {
    Block(ContentRef),
    Category(Category),
    Info,
    Toolbar(usize),
    Consumption(super::building_consumption::RequirementLink),
}

// PlacementFragment captures keyComboFinal when topTable changes display state.
struct BlockHeader {
    block: ContentRef,
    team: crate::TeamId,
    keys: String,
    show_info: bool,
    title: String,
    height: f32,
    row_height: f32,
    warning: Option<BlockWarning>,
}

struct BlockWarning {
    text: String,
    icon_size: f32,
    row_height: f32,
}

struct BlockInfoLayout {
    bounds: Bounds,
    button: Option<Bounds>,
    header_y: f32,
    first_row_y: f32,
    row_height: f32,
}

pub struct PlacementFragment {
    mobile: bool,
    command_panel: super::command_panel::CommandPanel,
    command_view: Option<super::command_panel::CommandPanelView>,
    categories: PlacementCategories,
    pub menu_hover_block: Option<ContentRef>,
    block_header: Option<BlockHeader>,
    pub flow: super::placement_flow::PlacementFlow,
    hovered_building: Option<crate::world::BuildingRef>,
    hovered_unit: Option<crate::entities::unit_ref::UnitRef>,
    hovered_tile_block: Option<ContentRef>,
    unit_hover: super::unit_hover_view::UnitHoverView,
    hovered_bounds: Option<Bounds>,
    building_bars: super::building_bars::BuildingBars,
    building_consumption: super::building_consumption::BuildingConsumption,
    selected_blocks: [Option<ContentRef>; 10],
    scroll_positions: [f32; 10],
    block_pane: ScrollPane,
    pane_category: Option<Category>,
    pane_gesture: Option<(Key, PaneGesture)>,
    grid_exposed: bool,
    toolbar_tooltips: Vec<Tooltip>,
    block_select_end: bool,
    block_select_seq: i32,
    block_select_seq_millis: i64,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    category_press_until: [Option<std::time::Instant>; Category::ALL.len()],
    toolbar_press_until: [Option<std::time::Instant>; 4],
    info_press_until: Option<std::time::Instant>,
}
impl Default for PlacementFragment {
    fn default() -> Self {
        Self {
            mobile: false,
            command_panel: super::command_panel::CommandPanel::default(),
            command_view: None,
            categories: PlacementCategories::default(),
            menu_hover_block: None,
            block_header: None,
            flow: super::placement_flow::PlacementFlow::default(),
            hovered_building: None,
            hovered_unit: None,
            hovered_tile_block: None,
            unit_hover: super::unit_hover_view::UnitHoverView::default(),
            hovered_bounds: None,
            building_bars: super::building_bars::BuildingBars::default(),
            building_consumption: super::building_consumption::BuildingConsumption::default(),
            selected_blocks: std::array::from_fn(|_| None),
            scroll_positions: [0.0; 10],
            block_pane: ScrollPane::default(),
            pane_category: None,
            pane_gesture: None,
            grid_exposed: false,
            toolbar_tooltips: Vec::new(),
            block_select_end: false,
            block_select_seq: 0,
            block_select_seq_millis: 0,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: None,
            category_press_until: [None; Category::ALL.len()],
            toolbar_press_until: [None; 4],
            info_press_until: None,
        }
    }
}
impl PlacementFragment {
    /// PlacementFragment.inputTable belongs to the active input controller.
    pub fn set_mobile(&mut self, mobile: bool) {
        self.mobile = mobile;
    }
    pub fn mobile_controls_visible(&self) -> bool {
        self.mobile && self.command_view.is_none()
    }
    /// Bottom-left of the four 48-unit buildPlacementUI buttons.
    pub fn mobile_controls_origin(&self) -> [f32; 2] {
        let bounds = self.toolbar_bounds(0);
        [bounds.x, bounds.y]
    }
    fn toolbar_bounds(&self, index: usize) -> Bounds {
        Bounds::new(
            self.frame().x + 4.0 * self.scale + index as f32 * 48.0 * self.scale,
            if self.mobile { 0.0 } else { 4.0 * self.scale },
            48.0 * self.scale,
            48.0 * self.scale,
        )
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.command_panel.resize(width, height, scale);
    }
    /// The command pane replaces the block/category stack while command mode is active.
    pub fn set_command_view(
        &mut self,
        view: Option<super::command_panel::CommandPanelView>,
        metrics: &dyn crate::ui::element::TextMetrics,
    ) {
        if self.command_view.is_some() != view.is_some() {
            self.pressed = None;
            self.menu_hover_block = None;
            self.cancel_pane_gesture();
            for tooltip in &self.toolbar_tooltips {
                tooltip.set_attached(view.is_none());
            }
        }
        self.command_panel.set_text_metrics(metrics);
        if let Some(view) = &view {
            self.command_panel.sync_view(view);
            self.command_panel.input(UiInput::PointerMoved { x: self.pointer[0], y: self.pointer[1] }, view);
        } else if self.command_view.is_some() {
            self.command_panel.clear();
        }
        self.command_view = view;
    }
    pub fn command_panel_input(&mut self, event: UiInput) -> Vec<super::command_panel::CommandPanelAction> {
        let Some(view) = &self.command_view else { return Vec::new(); };
        self.command_panel.input(event, view)
    }
    pub fn command_panel_shortcuts(
        &self, input: &InputState, bindings: &KeyBindings, keyboard_captured: bool,
    ) -> Vec<super::command_panel::CommandPanelAction> {
        if keyboard_captured { return Vec::new(); }
        let Some(view) = &self.command_view else { return Vec::new(); };
        crate::input::command_panel_runtime::command_panel_shortcuts(view, input, bindings)
    }
    pub fn world_loaded(&mut self, selected: &mut Option<ContentRef>) {
        self.block_header = None;
        self.command_view = None;
        self.command_panel.clear();
        self.pressed = None;
        self.cancel_pane_gesture();
        if let Some(category) = self.pane_category.take() {
            self.scroll_positions[category as usize] = self.block_pane.amount[1];
        }
        self.block_pane = ScrollPane::default();
        self.grid_exposed = false;
        for tooltip in self.toolbar_tooltips.drain(..) {
            tooltip.set_attached(false);
        }
        self.categories.set_current(Category::Distribution);
        self.category_press_until.fill(None);
        self.toolbar_press_until.fill(None);
        self.info_press_until = None;
        *selected = None;
        self.menu_hover_block = None;
        self.hovered_building = None;
        self.hovered_unit = None;
        self.hovered_tile_block = None;
        self.unit_hover.clear();
        self.hovered_bounds = None;
        self.building_bars.clear();
        self.building_consumption.clear();
    }
    pub fn reset(&mut self) {
        self.block_header = None;
        self.selected_blocks = std::array::from_fn(|_| None);
    }
    pub fn register_block_header(&self, events: &crate::core::simulation_events::SimulationEventBus) {
        use crate::{arc::events::EventListener, core::simulation_events::SimulationEvents, game::event_type::UnlockEvent};
        let categories = self.categories.clone();
        events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(move |_, _, event| {
            if matches!(event.content(), ContentValue::Block(_)) {
                categories.0.rebuild_header.set(true);
            }
            Ok(())
        }));
    }

    fn block_keys<U: UnlockContext>(
        &self, id: &ContentRef, context: &PlacementContext<'_, U>, bindings: &KeyBindings, bundle: &Bundle,
    ) -> String {
        let category = self.current_category();
        // The shortcut uses getByCategory, including locked blocks in content order.
        let blocks = self.by_category(category, context);
        let Some(i) = blocks.iter().position(|block| block == id) else { return String::new() };
        let tens = (i + 1) / 10;
        if tens > BLOCK_SELECT.len() { return String::new(); }
        let key = |index: usize| {
            let BindingValue::Key(key) = bindings.get(BLOCK_SELECT[index]) else { unreachable!() };
            key.display_name()
        };
        let mut keys = bundle.format("placement.blockselectkeys", &[key(category as usize)]);
        if i >= 10 {
            keys.push_str(key(tens - 1));
            keys.push(',');
        }
        keys.push_str(key(i % 10));
        keys.push(']');
        keys
    }

    pub fn prepare_block_header<U: UnlockContext>(
        &mut self, selected: Option<&ContentRef>, team: crate::TeamId, context: &PlacementContext<'_, U>,
        bindings: &KeyBindings, bundle: &Bundle, metrics: &dyn crate::ui::announcements::AnnouncementLayout,
    ) {
        if self.command_view.is_none() {
            if self.pane_category != Some(self.current_category()) {
                self.layout_block_pane(context);
            }
            let keys = ["@schematics", "@database", "@research", "@planetmap"];
            let count = if context.logic.state.is_campaign() { 4 } else { 2 };
            if self.toolbar_tooltips.len() != count {
                self.toolbar_tooltips = keys[..count].iter()
                    .map(|key| Tooltip::new(bundle.resolve(key))).collect();
            }
            self.block_pane.act(context.logic.time.delta / 60.0);
            self.block_pane.prepare_draw();
            if self.grid_exposed {
                self.menu_hover_block = self.grid_block_at(self.pointer, context);
            }
        }
        let Some(id) = self.menu_hover_block.as_ref().or(selected) else {
            // hasInfoBox hides the whole table when there is nothing to show.
            // Only a visible hover display replaces the previous block header.
            if self.hovered_building.is_some() || self.hovered_unit.is_some() || self.hovered_tile_block.is_some() {
                self.block_header = None;
            }
            return;
        };
        let block = context.logic.world.resolve_block(id);
        let unlocked = context.unlocked(block);
        // Rebinding alone leaves the existing header in place, even under a dialog.
        // The per-frame category scan in rebuild() does not rebuild topTable.
        if self.categories.0.rebuild_header.replace(false)
            || self.block_header.as_ref().is_none_or(|header| header.block != *id || header.team != team)
        {
            if self.pressed == Some(Hit::Info) { self.pressed = None; }
            self.info_press_until = None;
            self.block_header = Some(BlockHeader {
                block: id.clone(), team, keys: self.block_keys(id, context, bindings, bundle),
                show_info: unlocked, title: String::new(), height: 0.0, row_height: 0.0, warning: None,
            });
        }
        let warning = self.unplaceable_reason(block, context).map(|reason| {
            let text = reason.localized(bundle);
            let icon_size = metrics.glyph_min_size(icon_code("cancel").unwrap(), FontKind::Icon);
            let label = metrics.wrapped_height(&text, FontKind::Default, self.scale, 190.0 * self.scale);
            BlockWarning { text, icon_size, row_height: icon_size.max(label) }
        });
        let header = self.block_header.as_mut().unwrap();
        header.warning = warning;
        header.title = if unlocked {
            format!("{}{}", block.localized_name, header.keys)
        } else {
            bundle.resolve("@block.unknown").to_owned()
        };
        let label = metrics.wrapped_height(&header.title, FontKind::Default, self.scale, 190.0 * self.scale);
        header.height = label.max(if header.show_info { 35.0 } else { 32.0 } * self.scale);
        header.row_height = metrics.line_height(FontKind::Default, self.scale).max(16.0 * self.scale);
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
        unlocked_category_blocks(
            &context.logic.world, &context.logic.state, category, context.visibility,
            context.advanced_launch_pad_unlocked, context.sun_id,
            |block| block.unlocked_now_host(context.unlock),
        )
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
        self.selected_blocks[self.categories.current() as usize] = selected.cloned();
    }
    pub fn categories_handle(&self) -> PlacementCategories {
        self.categories.clone()
    }
    pub fn current_category(&self) -> Category {
        self.categories.current()
    }
    pub fn rebuild<U: UnlockContext>(&mut self, context: &PlacementContext<'_, U>) {
        let categories = self.categories.clone();
        categories.rebuild(|category| self.unlocked_by_category(category, context));
        self.layout_block_pane(context);
    }
    fn categories(&self) -> Vec<Category> {
        self.categories.ordered()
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
        if !self.mobile {
            // An overlay can take the release before it reaches the placement scene.
            if !input.pressed(Key::MouseLeft) {
                self.pressed = None;
                self.block_pane.pointer_up(0);
            }
            if self.pane_gesture.as_ref().is_some_and(|(button, _)| !input.pressed(*button)) {
                self.cancel_pane_gesture();
            }
        }
        if keyboard_captured || self.command_view.is_some() {
            return false;
        }
        let changed = self.select_by_key(input, bindings, time_millis, selected, context);
        if changed {
            self.rebuild_category(context);
        }
        changed
    }
    fn select_by_key<U: UnlockContext>(
        &mut self, input: &InputState, bindings: &KeyBindings, time_millis: i64,
        selected: &mut Option<ContentRef>, context: &PlacementContext<'_, U>,
    ) -> bool {
        for (index, binding) in BLOCK_SELECT.into_iter().enumerate() {
            if !input.tap(bindings, binding) {
                continue;
            }
            if index > 9 {
                let blocks = self.unlocked_by_category(self.categories.current(), context);
                let current = self.selected_block(self.categories.current(), context);
                if let Some(mut position) = blocks.iter().position(|reference| Some(reference) == current.as_ref()) {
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
                    self.categories.set_current(category);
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
                let blocks = self.by_category(self.categories.current(), context);
                if block_index >= blocks.len() as i32
                    || !context.unlocked(
                        context.logic.world.resolve_block(&blocks[block_index as usize]),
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
                    self.categories.set_current(if next {
                        self.categories.current().next()
                    } else {
                        self.categories.current().prev()
                    });
                    count += 1;
                    if !self.categories.is_empty(self.categories.current()) || count >= 10 {
                        break;
                    }
                }
                *selected = self.selected_block(self.categories.current(), context);
                return true;
            }
        }
        false
    }
    /// PlacementFragment.gridUpdate checks hovered units before resolving a block.
    /// Construction sites show their target, including during deconstruction.
    pub fn block_info_target<U: UnlockContext>(
        &mut self, context: &PlacementContext<'_, U>, player_id: crate::EntityId,
        cursor: [f32; 2], scene_has_mouse: bool, selected: Option<&ContentRef>,
    ) -> Option<ContentValue> {
        if self.command_view.is_some() { return None; }
        let logic = context.logic;
        self.update_building_hover(logic, player_id, cursor, scene_has_mouse, selected);
        if let Some(reference) = &self.hovered_unit {
            let unit = logic.units.resolve_ref(&logic.world, reference, None);
            if logic.units.resolve_unit_type(unit.type_ref()).unlocked_now(context.unlock) {
                return Some(ContentValue::Unit(unit.type_ref().clone()));
            }
        }
        let world = &logic.world;
        let block = self.menu_hover_block.as_ref().or(selected).or_else(|| {
            let building = world.build_world(cursor[0], cursor[1])?;
            Some(match world.construction.states.get(&building.id) {
                Some(site) => &site.current,
                None => &building.block,
            })
        })?;
        world.resolve_block(block).unlocked_now(context.unlock)
            .then(|| ContentValue::Block(block.clone()))
    }

    /// PlacementFragment.updatePick runs before the keyboard shortcut checks.
    /// A pending plan takes precedence over the building below it.
    pub fn update_pick<U: UnlockContext>(
        &mut self,
        context: &PlacementContext<'_, U>,
        player_id: crate::EntityId,
        cursor: [f32; 2],
    ) -> std::io::Result<Option<PlacementPick>> {
        let logic = context.logic;
        let world = &logic.world;
        let Some(tile) = world.tile_world(cursor[0], cursor[1]) else {
            return Ok(None);
        };
        if !context.player_is_builder {
            return Ok(None);
        }
        let player = logic.players.player(player_id);
        let rules = logic.state.rules.borrow();
        let building = tile.build.as_ref()
            .map(|reference| world.resolve_building_ref(&logic.units, reference, None))
            .filter(|build| !world.defense.in_fog_to(build, player.team).unwrap_or_else(|| {
                logic.fog.building_in_fog(build, player.team, world, &rules, logic.state.is_campaign())
            }));
        let mut block = building.map(|build| match world.construction.states.get(&build.id) {
            Some(site) => site.current.clone(),
            None => build.block.clone(),
        });
        let mut config = None;
        if let Some(build) = building.filter(|build| world.resolve_block(&build.block).copy_config) {
            if let Some(site) = world.construction.states.get(&build.id) {
                config = site.last_config.clone();
            } else {
                let value = crate::world::building_configuration::configuration_for_reference(
                    world, &logic.units, &build.reference,
                )?;
                config = (!matches!(&value, Object::Null)).then(|| Rc::new(value));
            }
        }
        for reference in &player.unit(world, &logic.units).unwrap().plans {
            let plan = reference.borrow();
            if !plan.breaking && plan.bounds(world).contains(cursor[0], cursor[1]) {
                block = plan.block.clone();
                config = plan.config.clone();
                break;
            }
        }
        if block.is_none() && rules.editor {
            block = [&tile.block, &tile.overlay, &tile.floor].into_iter()
                .find(|reference| !world.resolve_block(reference).is_air())
                .cloned();
        }
        let Some(block) = block else { return Ok(None); };
        if building.is_none() && config.is_none() {
            config = world.environment.get_config(tile, &block)
                .map(|value| Rc::new(Object::Integer(value)));
        }
        let definition = world.resolve_block(&block);
        if !(rules.editor || context.visible(definition) && context.unlocked(definition)) {
            return Ok(None);
        }
        self.picked(&block, context);
        // CharacterOverlay and RuneOverlay both restore CharOverlayData.rotation.
        let rotation = world.environment.is_glyph_overlay(&block)
            .then(|| CharacterOverlay::rotation(tile.overlay_data) as i32);
        Ok(Some(PlacementPick { block, config, rotation }))
    }

    pub fn picked<U: UnlockContext>(
        &mut self,
        block: &ContentRef,
        context: &PlacementContext<'_, U>,
    ) {
        let block = context.logic.world.resolve_block(block);
        if context.visible(block) {
            self.categories.set_current(block.category);
        }
        self.rebuild_category(context);
    }
    fn rebuild_category<U: UnlockContext>(&mut self, context: &PlacementContext<'_, U>) {
        if self.mobile { return; }
        // rebuildCategory clears the old buttons and restores the pane's logical scroll.
        if matches!(self.pressed, Some(Hit::Block(_))) { self.pressed = None; }
        self.layout_block_pane(context);
        self.block_pane.update_visual_scroll();
        self.block_pane.prepare_draw();
    }
    fn cancel_pane_gesture(&mut self) {
        self.pane_gesture = None;
        self.block_pane.cancel();
        self.block_pane.panning = false;
        self.block_pane.fling_timer = 0.0;
    }
    fn layout_block_pane<U: UnlockContext>(&mut self, context: &PlacementContext<'_, U>) {
        if self.mobile { return; }
        let category = self.current_category();
        if self.pane_category != Some(category) {
            if let Some(previous) = self.pane_category {
                self.scroll_positions[previous as usize] = self.block_pane.amount[1];
            }
            self.cancel_pane_gesture();
            if matches!(self.pressed, Some(Hit::Block(_))) { self.pressed = None; }
            self.pane_category = Some(category);
            self.block_pane.set_scroll_force(1, self.scroll_positions[category as usize]);
        }
        // Styles.smallPane uses the 12x40 scroll-knob-vertical-thin region.
        // ScrollPane.getPrefWidth adds its width only for a scrollable table.
        let rows = self.unlocked_by_category(category, context).len().div_ceil(4);
        let size = 194.0 * self.scale;
        let content = (rows as f32 * 46.0 + 10.0) * self.scale;
        let knob = DrawableMetrics {
            min_width: 12.0 * self.scale,
            min_height: 40.0 * self.scale,
            ..DrawableMetrics::default()
        };
        self.block_pane.style.v_knob = Some(knob);
        let width = if rows > 4 { size + knob.min_width } else { size };
        self.block_pane.layout(width, size, [size, content]);
        self.block_pane.prepare_draw();
    }
    fn frame(&self) -> Bounds {
        if let Some(view) = &self.command_view {
            return self.command_panel.frame(view);
        }
        let width = 302.0 * self.scale + self.block_pane.scroll_bar_width();
        Bounds::new(self.width - width, 0.0, width, 250.0 * self.scale)
    }
    fn grid(&self) -> Bounds {
        let frame = self.frame();
        Bounds::new(
            frame.x + 4.0 * self.scale,
            if self.mobile { 52.0 * self.scale } else { 56.0 * self.scale },
            194.0 * self.scale + self.block_pane.scroll_bar_width(),
            194.0 * self.scale,
        )
    }
    /// The block ScrollPane requests scroll focus on enter; its update clears
    /// that focus as soon as the hovered actor is outside this pane.
    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.command_view.is_none() && self.grid().contains(point[0], point[1])
    }
    fn category_bounds(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width - (2 - index % 2) as f32 * 50.0 * self.scale,
            (4 - index / 2) as f32 * 50.0 * self.scale,
            50.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn block_bounds(&self, index: usize) -> Bounds {
        let grid = self.grid();
        let top = if self.mobile {
            grid.y + grid.height + self.scroll_positions[self.categories.current() as usize]
        } else {
            grid.y + self.block_pane.widget_position()[1] + self.block_pane.widget_size[1]
        };
        Bounds::new(
            grid.x + 5.0 * self.scale + (index % 4) as f32 * 46.0 * self.scale,
            top - 5.0 * self.scale - (index / 4 + 1) as f32 * 46.0 * self.scale,
            46.0 * self.scale,
            46.0 * self.scale,
        )
    }
    fn info_layout<U: UnlockContext>(
        &self,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Option<BlockInfoLayout> {
        let id = self.menu_hover_block.as_ref().or(selected)?;
        let block = context.logic.world.resolve_block(id);
        let scale = self.scale;
        let rows = block.requirements.len() as f32;
        let frame = self.frame();
        let (height, header_offset, row_offset, row_height, button_offset) = if self.mobile {
            let extra = if self.unplaceable_reason(block, context).is_some() { 46.0 } else { 0.0 };
            ((50.0 + rows * 22.0 + extra) * scale, 21.0 * scale, 52.0 * scale, 22.0 * scale, Some(40.0 * scale))
        } else {
            let header = self.block_header.as_ref().filter(|header| header.block == *id)?;
            // topTable.margin(5), req.margin(3). The 40px button has -5 top
            // padding and remains vertically centered in a growing header row.
            let center = 5.0 * scale + header.height / 2.0;
            let extra = header.warning.as_ref().map_or(0.0, |warning| 2.0 * scale + warning.row_height);
            (16.0 * scale + header.height + rows * header.row_height + extra, center,
                8.0 * scale + header.height + header.row_height / 2.0, header.row_height,
                header.show_info.then_some(center + 17.5 * scale))
        };
        let bounds = Bounds::new(frame.x, frame.height + 4.0 * scale, frame.width, height);
        let top = bounds.y + bounds.height;
        Some(BlockInfoLayout {
            bounds,
            button: button_offset.map(|offset| Bounds::new(
                bounds.x + bounds.width - 40.0 * scale, top - offset, 40.0 * scale, 40.0 * scale,
            )),
            header_y: top - header_offset,
            first_row_y: top - row_offset,
            row_height,
        })
    }
    // Tile.displayable and Tile.display select the surface that supplies the drop.
    fn tile_display_block(world: &crate::core::World, tile: &crate::world::Tile) -> Option<ContentRef> {
        let block = world.resolve_block(&tile.block);
        if block.is_air() {
            if world.resolve_block(&tile.overlay).item_drop.is_some() {
                return Some(tile.overlay.clone());
            }
            return (world.resolve_block(&tile.floor).item_drop.is_some()
                || world.floor(&tile.floor).unwrap().liquid_drop.is_some())
                .then(|| tile.floor.clone());
        }
        crate::world::blocks::production::beam_drill::wall_drop(world, tile)?;
        Some(if block.item_drop.is_some() { tile.block.clone() } else { tile.overlay.clone() })
    }

    /// PlacementFragment.hovered: current-world unit overlap takes precedence
    /// over the building under the pointer. The flow observer retains its next
    /// building just as the original hovered() assignment does.
    pub fn update_building_hover(
        &mut self, logic: &Logic, player_id: crate::EntityId, cursor: [f32; 2],
        scene_has_mouse: bool, selected: Option<&ContentRef>,
    ) {
        self.hovered_building = None;
        self.hovered_unit = None;
        self.hovered_tile_block = None;
        let blocked = scene_has_mouse || self.frame().contains(self.pointer[0],self.pointer[1]) || self.hovered_bounds.is_some_and(|b| b.contains(self.pointer[0], self.pointer[1]));
        if !blocked {
            let player = logic.players.player(player_id);
            // Units.closestOverlap retains the nearest original unit; equal
            // distances keep the first quadtree result, as in the source.
            let mut closest_distance = 0.0;
            for reference in logic.units.units_in_rect(
                &logic.world, Some(player.team), crate::arc::math::Rect::new(cursor[0]-5.0,cursor[1]-5.0,10.0,10.0),
            ) {
                let unit = logic.units.resolve_ref(&logic.world, &reference, None);
                let local = matches!(&unit.controller,
                    crate::entities::units::unit_controller::UnitControllerKind::Player(controller)
                        if controller.ptr_eq(&player.reference));
                if !unit.is_valid() || local || !logic.units.resolve_unit_type(unit.type_ref()).hoverable {
                    continue;
                }
                let distance = (unit.x - cursor[0]).powi(2) + (unit.y - cursor[1]).powi(2);
                if self.hovered_unit.is_none() || distance < closest_distance {
                    self.hovered_unit = Some(reference);
                    closest_distance = distance;
                }
            }
            if self.hovered_unit.is_none() {
                if let Some(tile) = logic.world.tile_world(cursor[0], cursor[1]) {
                    let rules = &logic.state.rules.borrow();
                    let in_tile_area = !rules.limit_map_area || crate::arc::math::Rect::new(
                        rules.limit_x as f32, rules.limit_y as f32, rules.limit_width as f32, rules.limit_height as f32,
                    ).contains(tile.x as f32,tile.y as f32);
                    if in_tile_area {
                        if let Some(reference) = &tile.build {
                            let build = logic.world.resolve_building_ref(&logic.units, reference, None);
                            let in_area = !rules.limit_map_area || crate::arc::math::Rect::new(
                                rules.limit_x as f32*8.0,rules.limit_y as f32*8.0,rules.limit_width as f32*8.0,rules.limit_height as f32*8.0,
                            ).contains(build.x,build.y);
                            let block = logic.world.resolve_block(&build.block);
                            let definition = logic.world.processors.definitions.get(&build.block.object_id()).map(|handle| handle.borrow());
                            let displayable = match definition.as_deref() {
                                Some(crate::world::blocks::logic::runtime::LogicDefinition::Processor(_)) => crate::world::blocks::logic::LogicBlock::accessible(block,rules,logic.state.playtesting_map.is_some()),
                                Some(crate::world::blocks::logic::runtime::LogicDefinition::Memory(_)) => crate::world::blocks::logic::MemoryBlock::accessible(block,rules),
                                _ => true,
                            };
                            if displayable && in_area && !logic.fog.building_in_fog(build,player.team,&logic.world,rules,logic.state.is_campaign()) {
                                self.hovered_building = Some(reference.clone());
                                self.flow.observe(reference.clone());
                            }
                        }
                        if !self.mobile && self.hovered_building.is_none() {
                            self.hovered_tile_block = Self::tile_display_block(&logic.world, tile);
                        }
                    }
                }
            }
        }
        if self.menu_hover_block.as_ref().or(selected).is_some()
            || (self.hovered_building.is_none() && self.hovered_unit.is_none() && self.hovered_tile_block.is_none())
        {
            self.hovered_bounds = None;
        }
    }

    pub fn draw_building_hover(
        &mut self, list: &mut DrawList, selected: Option<&ContentRef>, logic: &Logic,
        player_team: crate::TeamId, network_active: bool, bundle: &Bundle, styles: &Styles, metrics: &dyn crate::ui::element::TextMetrics,
        bar_top_width: f32,
        settings: &crate::arc::settings::Settings,
        icons: &crate::ui::fonts::ContentIcons,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
    ) {
        if self.menu_hover_block.as_ref().or(selected).is_some() {
            self.hovered_bounds = None;
            self.building_bars.clear();
            self.building_consumption.clear();
            self.unit_hover.clear();
            return;
        }
        if let Some(reference) = self.hovered_unit.as_ref() {
            self.building_bars.clear();
            self.building_consumption.clear();
            self.unit_hover.prepare(logic, reference, player_team, network_active, settings, icons, bundle);
            let height = self.unit_hover.height(logic, reference, network_active, settings, icons, self.scale, bundle, metrics);
            let frame = self.frame();
            let bounds = Bounds::new(frame.x, frame.height + 4.0 * self.scale, frame.width, height);
            self.hovered_bounds = Some(bounds);
            self.unit_hover.draw(list, logic, reference, network_active, settings, icons, bounds,
                self.scale, bundle, metrics, logic.time.delta, bar_top_width);
            return;
        }
        self.unit_hover.clear();
        if let Some(id) = &self.hovered_tile_block {
            self.building_bars.clear();
            self.building_consumption.clear();
            let world = &logic.world;
            let block = world.resolve_block(id);
            let floor = world.floor(id);
            let (name, icon): (&str, _) = if block.kind == crate::world::BlockKind::OreBlock {
                let item = world.items.resolve(block.item_drop.as_ref().unwrap());
                (&item.localized_name, block.ui_icon.as_ref().unwrap())
            } else if let Some(liquid) = floor.as_ref().and_then(|floor| floor.liquid_drop.as_ref()) {
                let liquid = world.liquids.resolve(liquid);
                (&liquid.localized_name, liquid.ui_icon.as_ref().unwrap())
            } else {
                (&block.localized_name, block.ui_icon.as_ref().unwrap())
            };
            let scale = self.scale;
            let height = (32.0 * scale).max(metrics.wrapped_height(name, FontKind::Default, scale, 190.0 * scale));
            let frame = self.frame();
            let bounds = Bounds::new(frame.x, frame.height + 4.0 * scale,
                frame.width, height + 10.0 * scale);
            self.hovered_bounds = Some(bounds);
            list.color = WHITE;
            list.nine_patch("button-edge-2", bounds.rect(), scale);
            let center = bounds.y + bounds.height / 2.0;
            let fit = 32.0 * scale / icon.width.max(icon.height);
            list.sprite(&icon.name, bounds.x + 21.0 * scale, center, icon.width * fit, icon.height * fit, 0.0);
            list.text_wrapped(name, [bounds.x + 42.0 * scale, center], 190.0 * scale, scale,
                align::LEFT, FontKind::Default);
            return;
        }
        let Some(reference) = self.hovered_building.as_ref() else { self.hovered_bounds = None; self.building_consumption.hide(); return; };
        self.building_bars.prepare(logic, reference, player_team, bundle, icons, !self.mobile);
        self.building_consumption.prepare(logic,reference,player_team,planets,presets);
        let height = super::building_flow_view::height(&logic.world,&logic.units,reference,player_team,network_active,&self.building_bars,&self.building_consumption,self.scale,bundle,metrics);
        let frame = self.frame();
        let bounds = Bounds::new(frame.x,frame.height+4.0*self.scale,frame.width,height);
        self.hovered_bounds = Some(bounds);
        super::building_flow_view::draw(list,&logic.world,&logic.units,&logic.state,icons,reference,player_team,network_active,&mut self.building_bars,&mut self.building_consumption,bounds,self.scale,bundle,styles,metrics,logic.time.delta,bar_top_width,&logic.state.env_attrs);
    }

    pub fn has_mouse<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        self.command_view.as_ref().map_or_else(
                || self.frame().contains(point[0], point[1]),
                |view| self.command_panel.has_mouse(point, view),
            )
            || self.hovered_bounds.is_some_and(|bounds| bounds.contains(point[0], point[1]))
            || self
                .info_layout(selected, context)
                .is_some_and(|layout| layout.bounds.contains(point[0], point[1]))
    }

    pub fn consumption_tooltip_targets(&self) -> Vec<TooltipTarget> {
        let mut targets = if self.hovered_bounds.is_some() {
            self.building_consumption.tooltip_targets()
        } else {
            Vec::new()
        };
        if let Some(view) = &self.command_view {
            targets.extend(self.command_panel.tooltip_targets(view));
        } else if !self.mobile {
            targets.extend(self.toolbar_tooltips.iter().enumerate().map(|(index, tooltip)| TooltipTarget {
                tooltip: tooltip.clone(),
                bounds: self.toolbar_bounds(index),
            }));
        }
        targets
    }

    pub fn consumption_hand_cursor_at<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> bool {
        self.command_view.as_ref().is_some_and(|view| self.command_panel.hand_cursor_at(point, view))
            || matches!(self.hit_at(point, selected, context), Some(Hit::Consumption(link))
                if !Self::consumption_hidden(&link.content, context))
    }

    /// Scene.act re-enters the button under a stationary mouse after a modal
    /// closes or the grid changes scale, even without a new mouseMoved event.
    pub fn sync_grid_pointer<U: UnlockContext>(
        &mut self, point: [f32; 2], context: &PlacementContext<'_, U>, exposed: bool,
    ) {
        self.pointer = point;
        self.grid_exposed = exposed;
        self.menu_hover_block = if exposed { self.grid_block_at(point, context) } else { None };
    }

    fn grid_block_at<U: UnlockContext>(
        &self, point: [f32; 2], context: &PlacementContext<'_, U>,
    ) -> Option<ContentRef> {
        if !self.has_scroll_focus(point) { return None; }
        self.unlocked_by_category(self.categories.current(), context)
            .into_iter().enumerate().find_map(|(index, id)| {
                self.block_bounds(index).contains(point[0], point[1]).then_some(id)
            })
    }

    fn hit<U: UnlockContext>(
        &self,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Option<Hit> {
        self.hit_at(self.pointer, selected, context)
    }
    fn consumption_hidden<U: UnlockContext>(
        content: &ContentValue, context: &PlacementContext<'_, U>,
    ) -> bool {
        let logic = context.logic;
        match content {
            ContentValue::Block(reference) => logic.world.resolve_block(reference)
                .is_hidden(&logic.state.rules.borrow(), Some(context.visibility), context.advanced_launch_pad_unlocked),
            ContentValue::Weather(reference) => crate::type_::Weather::resolve(
                &logic.weather.definitions, reference,
            ).is_hidden(),
            ContentValue::TeamEntry(reference) => logic.world.team_entries.resolve(reference).is_hidden(),
            ContentValue::Item(reference) => logic.world.items.resolve(reference).is_hidden(),
            ContentValue::Liquid(reference) => logic.world.liquids.resolve(reference).is_hidden(),
            ContentValue::Status(reference) => logic.units.status_effects.resolve(reference).is_hidden(),
            ContentValue::Unit(reference) => logic.units.resolve_unit_type(reference).is_hidden(),
            ContentValue::Other(key) => match key.content_type {
                crate::ctype::ContentType::Unit => logic.units.unit_type(key.id).is_hidden(),
                _ => unreachable!("requirement images are item, liquid or payload content"),
            },
        }
    }
    fn hit_at<U: UnlockContext>(
        &self,
        point: [f32; 2],
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
    ) -> Option<Hit> {
        if self.hovered_bounds.is_some_and(|bounds| bounds.contains(point[0], point[1])) {
            if let Some(link) = self.building_consumption.link_at(point) {
                return Some(Hit::Consumption(link.clone()));
            }
        }
        if self.info_layout(selected, context).and_then(|layout| layout.button)
            .is_some_and(|button| button.contains(point[0], point[1]))
        {
            return Some(Hit::Info);
        }
        if self.command_view.is_some() {
            return None;
        }
        for (index, category) in self.categories().into_iter().enumerate() {
            if !self.categories.is_empty(category)
                && self
                    .category_bounds(index)
                    .contains(point[0], point[1])
            {
                return Some(Hit::Category(category));
            }
        }
        if let Some(id) = self.grid_block_at(point, context) {
            return Some(Hit::Block(id));
        }
        for index in 0..if self.mobile {
            0
        } else if context.logic.state.is_campaign() {
            4
        } else {
            2
        } {
            if self.toolbar_bounds(index).contains(point[0], point[1])
            {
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
        if let Some(view) = &self.command_view {
            return self.command_panel.has_mouse(point, view)
                || left_button && self.hit_at(point, selected, context).is_some();
        }
        self.grid().contains(point[0], point[1])
            || left_button && self.hit_at(point, selected, context).is_some()
    }
    fn block_pane_input(&mut self, event: &UiInput, point: [f32; 2]) -> bool {
        let grid = self.grid();
        match event {
            UiInput::Scroll { amount } if self.has_scroll_focus(point) => {
                self.block_pane.wheel(0.0, *amount);
                return true;
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                if self.has_scroll_focus(point) =>
            {
                let button = match event {
                    UiInput::PointerRightDown => Key::MouseRight,
                    UiInput::PointerMiddleDown => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                if self.block_pane.pointer_down(point[0] - grid.x, point[1] - grid.y, 0, button == Key::MouseLeft) {
                    self.pressed = None;
                    return true;
                }
                self.block_pane.gesture_touch_down();
                self.pane_gesture = Some((button, PaneGesture::new(0, point, 0, std::time::Instant::now())));
            }
            UiInput::PointerMoved { x, y } => {
                if !self.block_pane.pointer_dragged(*x - grid.x, *y - grid.y, 0)
                    && let Some((_, gesture)) = &mut self.pane_gesture
                    && let Some([dx, dy]) = gesture.dragged(
                        [*x, *y], 0, std::time::Instant::now(), self.block_pane.half_tap_square_size,
                    )
                {
                    self.block_pane.panning = true;
                    if self.block_pane.pan(dx, dy) {
                        self.pressed = None;
                    }
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                let button = match event {
                    UiInput::PointerRightUp => Key::MouseRight,
                    UiInput::PointerMiddleUp => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                if button == Key::MouseLeft && self.block_pane.pointer_up(0) { return true; }
                if self.pane_gesture.as_ref().is_some_and(|(key, _)| *key == button) {
                    let (_, mut gesture) = self.pane_gesture.take().unwrap();
                    if gesture.up(point, 0, std::time::Instant::now(), &mut self.block_pane) {
                        self.pressed = None;
                    }
                }
            }
            _ => {}
        }
        false
    }
    pub fn input<U: UnlockContext>(
        &mut self,
        event: UiInput,
        input: &InputState,
        selected: &mut Option<ContentRef>,
        context: &PlacementContext<'_, U>,
        content_emoji: impl Fn(&str) -> Option<char>,
        hud_shown: bool,
        clicked: &mut bool,
    ) -> Vec<UiAction> {
        if !hud_shown {
            match &event {
                UiInput::PointerMoved { x, y } => {
                    self.pointer = [*x, *y];
                    self.menu_hover_block = None;
                    self.grid_exposed = false;
                    return Vec::new();
                }
                UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                | UiInput::Scroll { .. } => return Vec::new(),
                UiInput::PointerUp => self.pressed = None,
                _ => {}
            }
        }
        if !self.mobile && hud_shown && matches!(event, UiInput::PointerDown | UiInput::PointerUp) {
            self.sync_grid_pointer(input.pointer, context, true);
        }
        if !self.mobile && self.block_pane_input(&event, input.pointer) {
            return Vec::new();
        }
        // Existing touch focus still receives its release after the parent is hidden.
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                self.menu_hover_block = match self.hit(selected.as_ref(), context) {
                    Some(Hit::Block(id)) => Some(id),
                    _ => None,
                };
            }
            UiInput::Scroll { amount } if self.mobile && self.has_scroll_focus(input.pointer) => {
                self.pointer = input.pointer;
                let height = self.grid().height;
                let category = self.categories.current();
                let blocks = self.unlocked_by_category(category, context);
                let content = (blocks.len().div_ceil(4) as f32 * 46.0 + 10.0) * self.scale;
                let scroll = &mut self.scroll_positions[category as usize];
                *scroll = (*scroll + amount * (height * 0.9 / 4.0))
                    .clamp(0.0, (content - height).max(0.0));
                // Scene.act updates hover when a different row moves under a stationary pointer.
                self.menu_hover_block = blocks.into_iter().enumerate().find_map(|(index, id)| {
                    self.block_bounds(index).contains(self.pointer[0], self.pointer[1]).then_some(id)
                });
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(selected.as_ref(), context);
                if !self.mobile {
                    // Arc ClickListener starts the visual press on touchDown.
                    let until = Some(std::time::Instant::now() + std::time::Duration::from_millis(100));
                    match &self.pressed {
                        Some(Hit::Category(category)) => self.category_press_until[*category as usize] = until,
                        Some(Hit::Toolbar(index)) => self.toolbar_press_until[*index] = until,
                        Some(Hit::Info) => self.info_press_until = until,
                        _ => {}
                    }
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(selected.as_ref(), context) {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(Hit::Block(id)) => {
                            if (input.pressed(Key::ShiftLeft) || input.pressed(Key::ControlLeft))
                                && content_emoji(&context.logic.world.resolve_block(&id).name).is_some()
                            {
                                return vec![UiAction::CopyToClipboard(
                                    content_emoji(&context.logic.world.resolve_block(&id).name).unwrap().to_string(),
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
                            self.categories.set_current(category);
                            if selected.is_some() {
                                *selected = self.selected_block(category, context);
                            }
                            self.rebuild_category(context);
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
                        Some(Hit::Consumption(link)) => {
                            if !Self::consumption_hidden(&link.content, context) {
                                return vec![UiAction::ShowContentInfo(link.content)];
                            }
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
        if !block.supports_env(state.rules.borrow().env) {
            return Some(PlacementReason::Environment);
        }
        if block.is_banned(&state.rules.borrow()) {
            return Some(PlacementReason::Banned);
        }
        let count = state
            .teams
            .get(context.logic.player_team)
            .map_or(0, |team| team.get_count(&block.reference()));
        if block.is_over_placement_limit(
            context.logic.player_team,
            &state.rules.borrow(),
            state.is_campaign(),
            count,
        ) {
            return Some(PlacementReason::Limit(state.rules.borrow().block_limits.borrow()[&block.reference()]));
        }
        None
    }
    pub fn draw<U: UnlockContext>(
        &self,
        list: &mut DrawList,
        selected: Option<&ContentRef>,
        context: &PlacementContext<'_, U>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &dyn crate::ui::element::TextMetrics,
    ) {
        let frame = self.frame();
        let grid = self.grid();
        let now = std::time::Instant::now();
        list.z = crate::graphics::Layer::MAX + 1.0;
        list.reset();
        let state = &context.logic.state;
        if let Some(view) = &self.command_view {
            self.command_panel.draw(list, view, bundle, styles);
        } else {
        list.nine_patch(
            "pane-2",
            [frame.x, 0.0, frame.width - 100.0 * self.scale, frame.height],
            self.scale,
        );
        list.color = rgba(0x454545ff);
        list.rect(
            frame.x,
            frame.height,
            frame.width,
            4.0 * self.scale,
        );
        list.rect(
            grid.x,
            grid.y - 4.0 * self.scale,
            grid.width,
            4.0 * self.scale,
        );
        let clip = if self.mobile { grid } else { pane_bounds(grid, self.block_pane.widget_area) };
        list.push_clip(clip.rect());
        for (index, id) in self
            .unlocked_by_category(self.categories.current(), context)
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
            let affordable = state.rules.borrow().is_infinite_resources(context.logic.player_team)
                || context.core.is_some_and(|core| {
                    core.has_stacks(&block.requirements, state.rules.borrow().build_cost_multiplier)
                        || state.rules.borrow().infinite_resources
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
        if !self.mobile && self.block_pane.scroll[1] {
            let style = styles.get("smallPane");
            for (key, bounds) in [
                ("vScroll", self.block_pane.v_scroll_bounds),
                ("vScrollKnob", self.block_pane.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, pane_bounds(grid, bounds), self.scale, self.block_pane.draw_alpha(),
                );
            }
        }
        for (index, category) in self.categories().into_iter().enumerate() {
            let bounds = self.category_bounds(index);
            if self.categories.is_empty(category) {
                styles.drawables["black6"].draw(list, bounds, self.scale, 1.0);
                continue;
            }
            let over = (self.mobile || self.grid_exposed) && bounds.contains(self.pointer[0], self.pointer[1]);
            // Keep the original click target for release. Arc's pressed visual
            // follows drag exit and re-entry after the minimum feedback interval.
            let held = self.pressed == Some(Hit::Category(category));
            let down = if self.mobile {
                held
            } else {
                (held && over) || self.category_press_until[category as usize].is_some_and(|until| now < until)
            };
            let state = if down {
                "down"
            } else if self.categories.current() == category {
                "checked"
            } else if over {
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
            .take(if self.mobile { 0 } else if state.is_campaign() { 4 } else { 2 })
            .enumerate()
        {
            let bounds = self.toolbar_bounds(index);
            let over = self.grid_exposed && bounds.contains(self.pointer[0], self.pointer[1]);
            let state = if (over && self.pressed == Some(Hit::Toolbar(index)))
                || self.toolbar_press_until[index].is_some_and(|until| now < until)
            {
                "down"
            } else if over {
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
        }
        if let (Some(id), Some(layout)) = (
            self.menu_hover_block.as_ref().or(selected),
            self.info_layout(selected, context),
        ) {
            let bounds = layout.bounds;
            let block = context.logic.world.resolve_block(&id);
            list.color = WHITE;
            list.nine_patch("button-edge-2", bounds.rect(), self.scale);
            let icon = block.ui_icon.as_ref().unwrap();
            let fit = (32.0 * self.scale / icon.width).min(32.0 * self.scale / icon.height);
            list.sprite(
                &icon.name,
                bounds.x + 21.0 * self.scale,
                layout.header_y,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            let (title, y, alignment) = if self.mobile {
                (block.localized_name.as_str(), bounds.y + bounds.height - 5.0 * self.scale, align::LEFT | align::TOP)
            } else {
                (self.block_header.as_ref().unwrap().title.as_str(), layout.header_y, align::LEFT)
            };
            list.text_wrapped(title, [bounds.x + 42.0 * self.scale, y],
                190.0 * self.scale, self.scale, alignment, FontKind::Default);
            if let Some(info) = layout.button {
                let over = (self.mobile || self.grid_exposed) && info.contains(self.pointer[0], self.pointer[1]);
                let state = if !self.mobile && ((over && self.pressed == Some(Hit::Info))
                    || self.info_press_until.is_some_and(|until| now < until)) {
                    "down"
                } else if over { "over" } else { "up" };
                styles.get("flatBordert").drawable(state).unwrap().draw(list, info, self.scale, 1.0);
                list.color = WHITE;
                list.text("?", [info.x + 20.0 * self.scale, info.y + 20.0 * self.scale],
                    self.scale, 0.0, align::CENTER, FontKind::Default);
            }
            for (index, requirement) in block.requirements.iter().enumerate() {
                let requirement = requirement.borrow();
                let item_ref = requirement.item.as_ref().unwrap();
                let item = context.logic.world.items.resolve(item_ref);
                let icon = item
                    .ui_icon
                    .as_ref()
                    .expect("Placement requirement icons are loaded");
                let x = bounds.x + 8.0 * self.scale;
                let y = layout.first_row_y - index as f32 * layout.row_height;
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
                let mut name = item.localized_name.to_string();
                let name_x = x + 18.0 * self.scale;
                let (amount_x, amount_align) = if self.mobile {
                    (bounds.x + bounds.width - 8.0 * self.scale, align::RIGHT)
                } else {
                    // PlacementFragment gives each requirement its own left-aligned row.
                    let width = metrics.width(&name, FontKind::Default, self.scale);
                    let limit = 140.0 * self.scale;
                    if width > limit {
                        let dots = metrics.width("...", FontKind::Default, self.scale);
                        while name.pop().is_some() {
                            if metrics.width(&name, FontKind::Default, self.scale) + dots <= limit {
                                break;
                            }
                        }
                        name.push_str("...");
                    }
                    (name_x + width.min(limit) + 5.0 * self.scale, align::LEFT)
                };
                list.color = rgba(0xbfbfbfff);
                list.text(
                    name,
                    [name_x, y],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let cost = (requirement.amount as f32 * state.rules.borrow().build_cost_multiplier + 0.5)
                    .floor() as i32;
                let amount = if context.core.is_none()
                    || state.rules.borrow().is_infinite_resources(context.logic.player_team)
                {
                    format!("*/{cost}")
                } else {
                    let amount = context.core.unwrap().get(item_ref);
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
                    [amount_x, y],
                    self.scale,
                    0.0,
                    amount_align,
                    FontKind::Default,
                );
            }
            if !self.mobile {
                if let Some(warning) = &self.block_header.as_ref().unwrap().warning {
                    let left = bounds.x + 5.0 * self.scale;
                    let center = bounds.y + 5.0 * self.scale + warning.row_height / 2.0;
                    list.color = crate::arc::graphics::Color::SCARLET;
                    crate::ui::icon_draw::centered(list, icon_code("cancel").unwrap(),
                        [left + warning.icon_size / 2.0, center]);
                    list.color = WHITE;
                    list.text_wrapped(warning.text.as_str(),
                        [left + warning.icon_size + 2.0 * self.scale, center],
                        190.0 * self.scale, self.scale, align::LEFT, FontKind::Default);
                }
            } else if let Some(reason) = self.unplaceable_reason(block, context) {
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
