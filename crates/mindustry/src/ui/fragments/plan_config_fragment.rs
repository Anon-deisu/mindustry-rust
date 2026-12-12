// Source: core/src/mindustry/ui/fragments/PlanConfigFragment.java:25-79
//! Configuration for an unplaced plan. The actor retains the queue's original
//! BuildPlanRef; choosing content changes that same plan, not a building proxy.
use std::{collections::VecDeque, rc::Rc};

use crate::{
    arc::{
        math::Mat,
        scene::ui::tooltip::{Tooltip, TooltipTarget},
    },
    core::World,
    ctype::{ContentKey, ContentValue, UnlockContext},
    entities::{UnitWorld, units::BuildPlanRef},
    graphics::draw::DrawList,
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics},
        item_selection::{ItemSelection, SelectableContent},
    },
    world::{
        TILE_SIZE,
        plan_configuration::{PlanConfigurationContext, get_plan_configs},
    },
};

enum TableAction {
    Scale {
        target: f32,
        duration: f32,
        elapsed: f32,
        start: Option<f32>,
    },
    Visible(bool),
}

impl TableAction {
    fn scale(target: f32, duration: f32) -> Self {
        Self::Scale {
            target,
            duration,
            elapsed: 0.0,
            start: None,
        }
    }

    fn act(&mut self, delta: f32, scale: &mut f32, visible: &mut bool) -> bool {
        match self {
            Self::Scale {
                target,
                duration,
                elapsed,
                start,
            } => {
                let initial = *start.get_or_insert(*scale);
                *elapsed += delta;
                let complete = *elapsed >= *duration;
                let percent = if complete {
                    1.0
                } else {
                    1.0 - (1.0 - *elapsed / *duration).powi(3)
                };
                *scale = initial + (*target - initial) * percent;
                complete
            }
            Self::Visible(value) => {
                *visible = *value;
                true
            }
        }
    }
}

pub struct PlanConfigFragment {
    pub selected: Option<BuildPlanRef>,
    pub visible: bool,
    pub scale_x: f32,
    // The table update closure keeps its plan even after hide clears selected.
    actor_plan: Option<BuildPlanRef>,
    actor_block: Option<crate::ctype::ContentRef>,
    options: Vec<ContentValue>,
    selector: Option<ItemSelection>,
    bounds: Bounds,
    pointer: [f32; 2],
    scale: f32,
    // Element.actions appends sequences; each sequence advances one action per act.
    actions: Vec<VecDeque<TableAction>>,
    tooltip_items: Vec<(ContentValue, Tooltip)>,
    tooltip_search: String,
}

impl Default for PlanConfigFragment {
    fn default() -> Self {
        Self {
            selected: None,
            visible: false,
            scale_x: 1.0,
            actor_plan: None,
            actor_block: None,
            options: Vec::new(),
            selector: None,
            bounds: Bounds::default(),
            pointer: [0.0, 0.0],
            scale: 1.0,
            actions: Vec::new(),
            tooltip_items: Vec::new(),
            tooltip_search: String::new(),
        }
    }
}

impl PlanConfigFragment {
    pub fn show_config(
        &mut self,
        plan: &BuildPlanRef,
        world: &World,
        units: &UnitWorld,
        unlocks: &impl UnlockContext,
        context: &PlanConfigurationContext<'_>,
    ) {
        if self
            .selected
            .as_ref()
            .map_or(plan.is_null(), |selected| selected.ptr_eq(plan))
            || plan.borrow().block.is_none()
        {
            self.hide();
            return;
        }
        let body = plan.borrow();
        let block = world.resolve_block(body.block.as_ref().unwrap());
        if !block.configurable {
            return;
        }
        self.selected = Some(plan.clone());
        self.selector = None;
        self.actions.clear();
        self.clear_tooltips();
        self.options = get_plan_configs(block, world, units, context);
        if self.options.is_empty() {
            return;
        }
        let mut selector = ItemSelection::new(
            block.selection_rows as usize,
            block.selection_columns as usize,
            true,
        );
        let contents = self.contents(world, units, context);
        if matches!(block.subclass.as_deref(), Some("Constructor" | "PayloadSource")) {
            selector.rebuild_payload(&contents, unlocks, context.planet.unwrap(), context.sun);
        } else {
            selector.rebuild(&contents, unlocks, context.planet.unwrap(), context.sun);
        }
        let ids = selector.filtered(&contents, unlocks, context.planet.unwrap(), context.sun);
        self.sync_tooltips(&selector.search, &ids, &contents);
        self.selector = Some(selector);
        self.actor_plan = Some(plan.clone());
        self.actor_block = Some(block.reference());
        self.visible = true;
        self.actions.push(VecDeque::from([
            TableAction::scale(0.0, 0.0),
            TableAction::Visible(true),
            TableAction::scale(1.0, 0.07),
        ]));
    }

    /// ResetEvent's immediate hide: no closing animation and no selected plan.
    pub fn force_hide(&mut self) {
        self.cancel_touch_focus();
        self.visible = false;
        self.selected = None;
    }

    pub fn hide(&mut self) {
        self.cancel_touch_focus();
        self.selected = None;
        self.actions.push(VecDeque::from([
            TableAction::scale(0.0, 0.06),
            TableAction::Visible(false),
        ]));
    }

    pub fn is_shown(&self) -> bool {
        self.visible && self.selected.is_some()
    }

    pub fn has_keyboard_focus(&self) -> bool {
        self.is_shown()
            && self
                .selector
                .as_ref()
                .is_some_and(ItemSelection::has_keyboard_focus)
    }

    pub fn layout_text(&mut self, metrics: &impl TextMetrics) {
        if let Some(selector) = &mut self.selector {
            selector.layout_text(metrics);
        }
    }

    fn contents<'a>(
        &self,
        world: &'a World,
        units: &'a UnitWorld,
        context: &PlanConfigurationContext<'_>,
    ) -> Vec<SelectableContent<'a>> {
        self.options
            .iter()
            .map(|option| match option {
                ContentValue::Block(reference) => {
                    let block = world.resolve_block(reference);
                    SelectableContent {
                        content: &block.content,
                        hidden: block.is_hidden(
                            context.rules,
                            context.visibility,
                            context.advanced_launch_pad_unlocked,
                        ),
                    }
                }
                ContentValue::Unit(reference) => {
                    let unit = units.resolve_unit_type(reference);
                    SelectableContent {
                        content: &unit.unlockable,
                        hidden: unit.is_hidden(),
                    }
                }
                ContentValue::Item(reference) => {
                    let item = world.items.resolve(reference);
                    SelectableContent {
                        content: &item.unlockable,
                        hidden: item.hidden,
                    }
                }
                ContentValue::Liquid(reference) => {
                    let liquid = world.liquids.resolve(reference);
                    SelectableContent {
                        content: &liquid.unlockable,
                        hidden: liquid.hidden,
                    }
                }
                _ => unreachable!("getPlanConfigs returns items, liquids, blocks or unit types"),
            })
            .collect()
    }

    fn holder(&self) -> Option<ContentValue> {
        let selected = self.selected.as_ref()?.borrow();
        match selected.config.as_deref()? {
            Object::Item(reference) => Some(ContentValue::Item(reference.clone())),
            Object::Liquid(reference) => Some(ContentValue::Liquid(reference.clone())),
            Object::Status(reference) => Some(ContentValue::Status(reference.clone())),
            Object::Block(reference) => Some(ContentValue::Block(reference.clone())),
            Object::UnitType(reference) => Some(ContentValue::Unit(reference.clone())),
            Object::Weather(reference) => Some(ContentValue::Weather(reference.clone())),
            Object::TeamEntry(reference) => Some(ContentValue::TeamEntry(reference.clone())),
            Object::Content(content_type, id) => Some(ContentValue::Other(ContentKey {
                content_type: *content_type,
                id: *id,
            })),
            _ => None,
        }
    }

    pub fn update(
        &mut self,
        delta_seconds: f32,
        world: &World,
        units: &UnitWorld,
        unlocks: &impl UnlockContext,
        context: &PlanConfigurationContext<'_>,
        select_plans: &[BuildPlanRef],
        unit_plans: Option<&VecDeque<BuildPlanRef>>,
        player_dead: bool,
        scale: f32,
        margins: [f32; 2],
        world_to_screen: impl Fn(f32, f32) -> [f32; 2],
    ) {
        if !self.visible {
            return;
        }
        let scale_x = &mut self.scale_x;
        let visible = &mut self.visible;
        self.actions.retain_mut(|sequence| {
            if sequence
                .front_mut()
                .unwrap()
                .act(delta_seconds, scale_x, visible)
            {
                sequence.pop_front();
            }
            !sequence.is_empty()
        });
        let Some(plan) = &self.actor_plan else {
            return;
        };
        let body = plan.borrow();
        if body.is_done(world)
            || !(select_plans.iter().any(|queued| queued.ptr_eq(plan))
                || player_dead
                || unit_plans.unwrap().iter().any(|queued| queued.ptr_eq(plan)))
        {
            drop(body);
            self.hide();
            return;
        }
        let block = world.resolve_block(self.actor_block.as_ref().unwrap());
        let point = world_to_screen(
            body.draw_x(world),
            body.draw_y(world) - block.size as f32 * TILE_SIZE / 2.0 - 1.0,
        );
        drop(body);
        let contents = self.contents(world, units, context);
        self.scale = scale;
        if let Some(selector) = &mut self.selector {
            let ids = selector.filtered(&contents, unlocks, context.planet.unwrap(), context.sun);
            let width = selector.packed_width(scale);
            selector.set_bounds(
                point[0] - margins[0] - width / 2.0,
                point[1] - margins[1],
                scale,
                ids.len(),
            );
            self.bounds = selector.bounds();
            let search = selector.search.clone();
            self.sync_tooltips(&search, &ids, &contents);
        }
    }

    fn actor_point(&self, point: [f32; 2]) -> [f32; 2] {
        let origin = self.bounds.x + self.bounds.width / 2.0;
        [(point[0] - origin) / self.scale_x + origin, point[1]]
    }

    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.visible && self.scale_x != 0.0 && {
            let point = self.actor_point(point);
            self.bounds.contains(point[0], point[1])
        }
    }

    pub fn has_config_mouse(&self, point: [f32; 2]) -> bool {
        self.has_mouse(point)
    }

    pub fn sync_pointer(&mut self, point: [f32; 2]) {
        self.pointer = point;
    }

    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.visible
            && self.scale_x != 0.0
            && self
                .selector
                .as_ref()
                .is_some_and(|selector| selector.has_scroll_focus(self.actor_point(point)))
    }

    pub fn consumes_pointer_down(&self, left_button: bool, point: [f32; 2]) -> bool {
        self.is_shown()
            && self.scale_x != 0.0
            && self.selector.as_ref().is_some_and(|selector| {
                selector.consumes_pointer_down(self.actor_point(point), left_button)
            })
    }

    pub fn has_touch_focus(&self) -> bool {
        self.selector.as_ref().is_some_and(ItemSelection::has_touch_focus)
    }

    pub fn cancel_touch_focus(&mut self) {
        if let Some(selector) = &mut self.selector {
            selector.cancel_touch_focus();
        }
    }

    pub fn input(
        &mut self,
        event: UiInput,
        world: &World,
        units: &UnitWorld,
        unlocks: &impl UnlockContext,
        context: &PlanConfigurationContext<'_>,
    ) -> bool {
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
        }
        if !self.is_shown() || self.scale_x == 0.0 || self.selector.is_none() {
            return false;
        }
        let keyboard = matches!(
            event,
            UiInput::Text(_)
                | UiInput::KeyBackspace
                | UiInput::KeyDelete
                | UiInput::KeyLeft
                | UiInput::KeyRight
                | UiInput::KeyHome
                | UiInput::KeyEnd
                | UiInput::KeyUp
                | UiInput::KeyDown
                | UiInput::KeyTab
                | UiInput::SelectAll
                | UiInput::KeyEnter
                | UiInput::KeyShiftEnter
        );
        let captured = if keyboard {
            self.has_keyboard_focus()
        } else {
            matches!(
                event,
                UiInput::PointerMoved { .. }
                    | UiInput::PointerDown
                    | UiInput::PointerUp
                    | UiInput::PointerRightDown
                    | UiInput::PointerRightUp
                    | UiInput::PointerMiddleDown
                    | UiInput::PointerMiddleUp
                    | UiInput::Scroll { .. }
            ) && self.has_mouse(self.pointer)
        };
        let holder = self.holder();
        let contents = self.contents(world, units, context);
        let point = self.actor_point(self.pointer);
        let selector = self.selector.as_mut().unwrap();
        selector.input(
            UiInput::PointerMoved {
                x: point[0],
                y: point[1],
            },
            holder.as_ref(),
            &contents,
            unlocks,
            context.planet.unwrap(),
            context.sun,
        );
        let forwarded = if matches!(event, UiInput::PointerMoved { .. }) {
            UiInput::PointerMoved {
                x: point[0],
                y: point[1],
            }
        } else {
            event
        };
        if let Some(content) = selector.input(
            forwarded,
            holder.as_ref(),
            &contents,
            unlocks,
            context.planet.unwrap(),
            context.sun,
        ) {
            self.selected.as_ref().unwrap().borrow_mut().config = content.map(|content| {
                Rc::new(match content {
                    ContentValue::Item(reference) => Object::Item(reference),
                    ContentValue::Liquid(reference) => Object::Liquid(reference),
                    ContentValue::Status(reference) => Object::Status(reference),
                    ContentValue::Block(reference) => Object::Block(reference),
                    ContentValue::Unit(reference) => Object::UnitType(reference),
                    ContentValue::Weather(reference) => Object::Weather(reference),
                    ContentValue::TeamEntry(reference) => Object::TeamEntry(reference),
                    ContentValue::Other(key) => Object::Content(key.content_type, key.id),
                })
            });
            self.hide();
            return true;
        }
        let ids = selector.filtered(&contents, unlocks, context.planet.unwrap(), context.sun);
        let search = selector.search.clone();
        self.sync_tooltips(&search, &ids, &contents);
        captured
    }

    fn clear_tooltips(&mut self) {
        for (_, tooltip) in self.tooltip_items.drain(..) {
            tooltip.set_attached(false);
        }
        self.tooltip_search.clear();
    }

    fn sync_tooltips(
        &mut self,
        search: &str,
        ids: &[ContentValue],
        contents: &[SelectableContent<'_>],
    ) {
        if self.tooltip_search == search
            && self.tooltip_items.iter().map(|(id, _)| id).eq(ids.iter())
        {
            return;
        }
        self.clear_tooltips();
        self.tooltip_search = search.to_owned();
        self.tooltip_items = ids
            .iter()
            .map(|id| {
                let content = contents
                    .iter()
                    .find(|entry| entry.content.content_value() == *id)
                    .unwrap();
                (
                    id.clone(),
                    Tooltip::new(content.content.localized_name.clone()),
                )
            })
            .collect();
    }

    /// ItemSelection's actual button listener identities, clipped by its pane
    /// and transformed with the same table scale used for drawing and input.
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        if !self.visible || self.scale_x == 0.0 {
            return Vec::new();
        }
        let Some(selector) = &self.selector else {
            return Vec::new();
        };
        let bounds = selector.bounds();
        let pane = Bounds::new(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height
                - if selector.search_shown {
                    44.0 * self.scale
                } else {
                    0.0
                },
        );
        let cell = 40.0 * self.scale;
        let origin = self.bounds.x + self.bounds.width / 2.0;
        self.tooltip_items
            .iter()
            .enumerate()
            .filter_map(|(index, (_, tooltip))| {
                let x = pane.x + (index % selector.columns) as f32 * cell;
                let y = pane.y + pane.height + selector.scroll
                    - (index / selector.columns + 1) as f32 * cell;
                let left = x.max(pane.x);
                let bottom = y.max(pane.y);
                let right = (x + cell).min(pane.x + pane.width);
                let top = (y + cell).min(pane.y + pane.height);
                (right > left && top > bottom).then(|| TooltipTarget {
                    tooltip: tooltip.clone(),
                    bounds: Bounds::new(
                        origin + (left - origin) * self.scale_x,
                        bottom,
                        (right - left) * self.scale_x,
                        top - bottom,
                    ),
                })
            })
            .collect()
    }

    pub fn tooltip(
        &self,
        world: &World,
        units: &UnitWorld,
        unlocks: &impl UnlockContext,
        context: &PlanConfigurationContext<'_>,
    ) -> Option<String> {
        if !self.is_shown() {
            return None;
        }
        self.selector.as_ref()?.tooltip(
            &self.contents(world, units, context),
            unlocks,
            context.planet.unwrap(),
            context.sun,
        )
    }

    pub fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        units: &UnitWorld,
        unlocks: &impl UnlockContext,
        context: &PlanConfigurationContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        if !self.visible {
            return;
        }
        let Some(selector) = &self.selector else {
            return;
        };
        list.z = crate::graphics::Layer::MAX + 1.0;
        let origin = self.bounds.x + self.bounds.width / 2.0;
        list.push_transform(Mat::from_values([
            self.scale_x,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            origin * (1.0 - self.scale_x),
            0.0,
            1.0,
        ]));
        selector.draw(
            list,
            self.holder().as_ref(),
            &self.contents(world, units, context),
            unlocks,
            context.planet.unwrap(),
            context.sun,
            bundle,
            styles,
        );
        list.pop_transform();
    }
}

impl Drop for PlanConfigFragment {
    fn drop(&mut self) {
        self.clear_tooltips();
    }
}
