// Source: core/src/mindustry/world/blocks/ItemSelection.java
//! The item/content picker shared by configurable blocks. Holder and callbacks remain canonical world state.
use super::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    ContentId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    ctype::{ContentValue, UnlockContext, UnlockableContent},
    graphics::draw::{DrawList, FontKind, align},
};

pub struct SelectableContent<'a> {
    pub content: &'a UnlockableContent,
    pub hidden: bool,
}

pub struct ItemSelection {
    pub rows: usize,
    pub columns: usize,
    pub close_select: bool,
    pub scroll: f32,
    pub search: String,
    pub search_shown: bool,
    scale: f32,
    bounds: Bounds,
    pointer: [f32; 2],
    pressed: Option<ContentValue>,
    search_focused: bool,
    search_cursor: usize,
    search_anchor: Option<usize>,
    search_positions: Vec<(usize, f32)>,
    search_offset: f32,
    tooltips: Vec<Tooltip>,
}
impl ItemSelection {
    pub fn new(rows: usize, columns: usize, close_select: bool) -> Self {
        Self {
            rows,
            columns,
            close_select,
            scroll: 0.0,
            search: String::new(),
            search_shown: false,
            scale: 1.0,
            bounds: Bounds::default(),
            pointer: [0.0, 0.0],
            pressed: None,
            search_focused: false,
            search_cursor: 0,
            search_anchor: None,
            search_positions: Vec::new(),
            search_offset: 0.0,
            tooltips: Vec::new(),
        }
    }
    pub fn rebuild(
        &mut self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) {
        self.search.clear();
        self.search_cursor = 0;
        self.search_anchor = None;
        self.search_offset = 0.0;
        self.rebuild_buttons(items, unlocks, planet, sun);
        self.search_shown = (self.tooltips.len() / self.columns) as f32 > self.rows as f32 * 1.5;
    }
    fn rebuild_buttons(
        &mut self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) {
        let buttons = self
            .visible_items(items, unlocks, planet, sun)
            .map(|content| Tooltip::new(content.localized_name.clone()))
            .collect();
        self.tooltips = buttons;
    }
    fn visible_items<'a>(
        &self,
        items: &'a [SelectableContent<'a>],
        unlocks: &'a impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> impl Iterator<Item = &'a UnlockableContent> {
        let search = self.search.to_lowercase();
        items
            .iter()
            .filter(move |item| {
                (search.is_empty() || item.content.localized_name.to_lowercase().contains(&search))
                    && item.content.unlocked_now(unlocks)
                    && item.content.is_on_planet(Some(planet), sun)
                    && !item.hidden
            })
            .map(|item| item.content)
    }
    pub fn filtered(
        &self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Vec<ContentValue> {
        self.visible_items(items, unlocks, planet, sun)
            .map(UnlockableContent::content_value)
            .collect()
    }
    pub fn set_bounds(&mut self, x: f32, top: f32, scale: f32, count: usize) {
        self.scale = scale;
        let height = (count.div_ceil(self.columns).min(self.rows) as f32 * 40.0
            + if self.search_shown { 44.0 } else { 0.0 })
            * scale;
        self.bounds = Bounds::new(x, top - height, self.columns as f32 * 40.0 * scale, height);
    }
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }
    pub fn has_keyboard_focus(&self) -> bool {
        self.search_focused
    }
    pub fn cancel_pointer(&mut self) {
        self.pressed = None;
        self.search_focused = false;
        self.search_anchor = None;
    }
    fn search_field(&self) -> Bounds {
        Bounds::new(
            self.bounds.x + 32.0 * self.scale,
            self.bounds.y + self.bounds.height - 40.0 * self.scale,
            self.bounds.width - 32.0 * self.scale,
            36.0 * self.scale,
        )
    }
    pub fn layout_text(&mut self, metrics: &impl TextMetrics) {
        self.search_positions = self
            .search
            .char_indices()
            .map(|(end, _)| {
                (
                    end,
                    metrics.width(&self.search[..end], FontKind::Default, self.scale),
                )
            })
            .collect();
        self.search_positions.push((
            self.search.len(),
            metrics.width(&self.search, FontKind::Default, self.scale),
        ));
        let cursor = metrics.width(
            &self.search[..self.search_cursor],
            FontKind::Default,
            self.scale,
        );
        let visible = self.search_field().width - 4.0 * self.scale;
        if cursor < self.search_offset {
            self.search_offset = cursor;
        }
        if cursor > self.search_offset + visible {
            self.search_offset = cursor - visible;
        }
    }
    fn erase_search_selection(&mut self) -> bool {
        let Some(anchor) = self.search_anchor.take() else {
            return false;
        };
        let start = anchor.min(self.search_cursor);
        let end = anchor.max(self.search_cursor);
        self.search.replace_range(start..end, "");
        self.search_cursor = start;
        start != end
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.bounds.x,
            self.bounds.y,
            self.bounds.width,
            self.bounds.height
                - if self.search_shown {
                    44.0 * self.scale
                } else {
                    0.0
                },
        )
    }
    fn cell(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + (index % self.columns) as f32 * 40.0 * self.scale,
            pane.y + pane.height + self.scroll
                - (index / self.columns + 1) as f32 * 40.0 * self.scale,
            40.0 * self.scale,
            40.0 * self.scale,
        )
    }
    /// ItemSelection installs a pane exit listener that releases scroll focus.
    /// The optional search row is outside that pane.
    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.pane().contains(point[0], point[1])
    }
    /// ScrollPane's gesture listener accepts any button. The search field's
    /// ClickListener, unlike its decorative search icon, accepts left only.
    pub fn consumes_pointer_down(&self, point: [f32; 2], left_button: bool) -> bool {
        self.pane().contains(point[0], point[1])
            || left_button && self.search_shown && self.search_field().contains(point[0], point[1])
    }
    fn hit(&self, ids: &[ContentValue]) -> Option<ContentValue> {
        if !self.pane().contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        ids.iter()
            .enumerate()
            .find(|(index, _)| self.cell(*index).contains(self.pointer[0], self.pointer[1]))
            .map(|(_, id)| id.clone())
    }
    /// Returns Some(None) for deselection and None when no change was submitted.
    pub fn input(
        &mut self,
        event: UiInput,
        holder: Option<&ContentValue>,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Option<Option<ContentValue>> {
        let ids = self.filtered(items, unlocks, planet, sun);
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.pressed = self.hit(&ids);
                self.search_focused = self.search_shown
                    && self.bounds.contains(self.pointer[0], self.pointer[1])
                    && !self.pane().contains(self.pointer[0], self.pointer[1]);
                self.search_anchor = None;
                if self.search_focused {
                    let x = self.pointer[0] - self.search_field().x + self.search_offset;
                    self.search_cursor = self
                        .search_positions
                        .iter()
                        .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
                        .map_or(0, |position| position.0);
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(&ids) {
                    if let Some(id) = pressed {
                        return Some(if holder == Some(&id) { None } else { Some(id) });
                    }
                }
            }
            UiInput::Scroll { amount }
                if self.pane().contains(self.pointer[0], self.pointer[1]) =>
            {
                self.scroll = (self.scroll + amount * 40.0 * self.scale).clamp(
                    0.0,
                    (ids.len().div_ceil(self.columns) as f32 * 40.0 * self.scale
                        - self.pane().height)
                        .max(0.0),
                );
            }
            UiInput::Text(text) if self.search_focused => {
                self.erase_search_selection();
                for character in text.chars().filter(|character| !character.is_control()) {
                    self.search.insert(self.search_cursor, character);
                    self.search_cursor += character.len_utf8();
                }
                self.search_positions.clear();
                self.scroll = 0.0;
                self.rebuild_buttons(items, unlocks, planet, sun);
            }
            UiInput::KeyBackspace if self.search_focused => {
                if !self.erase_search_selection() && self.search_cursor > 0 {
                    let previous = self.search[..self.search_cursor]
                        .char_indices()
                        .last()
                        .unwrap()
                        .0;
                    self.search.replace_range(previous..self.search_cursor, "");
                    self.search_cursor = previous;
                }
                self.search_positions.clear();
                self.scroll = 0.0;
                self.rebuild_buttons(items, unlocks, planet, sun);
            }
            UiInput::KeyDelete if self.search_focused => {
                if !self.erase_search_selection() && self.search_cursor < self.search.len() {
                    let next = self.search_cursor
                        + self.search[self.search_cursor..]
                            .chars()
                            .next()
                            .unwrap()
                            .len_utf8();
                    self.search.replace_range(self.search_cursor..next, "");
                }
                self.search_positions.clear();
                self.scroll = 0.0;
                self.rebuild_buttons(items, unlocks, planet, sun);
            }
            UiInput::KeyLeft if self.search_focused => {
                self.search_anchor = None;
                self.search_cursor = self.search[..self.search_cursor]
                    .char_indices()
                    .last()
                    .map_or(0, |(index, _)| index);
            }
            UiInput::KeyRight if self.search_focused => {
                self.search_anchor = None;
                self.search_cursor += self.search[self.search_cursor..]
                    .chars()
                    .next()
                    .map_or(0, char::len_utf8);
            }
            UiInput::KeyHome if self.search_focused => {
                self.search_anchor = None;
                self.search_cursor = 0;
            }
            UiInput::KeyEnd if self.search_focused => {
                self.search_anchor = None;
                self.search_cursor = self.search.len();
            }
            UiInput::SelectAll if self.search_focused => {
                self.search_anchor = Some(0);
                self.search_cursor = self.search.len();
            }
            _ => {}
        }
        None
    }
    /// Each listener lives for the life of its ImageButton. Clip its hit area
    /// to the scrolled pane before applying the parent table's opening scale.
    pub(super) fn tooltip_targets(&self, scale_x: f32) -> Vec<TooltipTarget> {
        let pane = self.pane();
        let center = pane.x + pane.width / 2.0;
        self.tooltips
            .iter()
            .enumerate()
            .filter_map(|(index, tooltip)| {
                let cell = self.cell(index);
                let bottom = cell.y.max(pane.y);
                let top = (cell.y + cell.height).min(pane.y + pane.height);
                (top > bottom).then(|| TooltipTarget {
                    tooltip: tooltip.clone(),
                    bounds: Bounds::new(
                        center + (cell.x - center) * scale_x,
                        bottom,
                        cell.width * scale_x,
                        top - bottom,
                    ),
                })
            })
            .collect()
    }
    pub fn tooltip(
        &self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Option<String> {
        let id = self.hit(&self.filtered(items, unlocks, planet, sun))?;
        Some(
            items
                .iter()
                .find(|item| item.content.content_value() == id)
                .unwrap()
                .content
                .localized_name
                .clone(),
        )
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        holder: Option<&ContentValue>,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        styles.drawables["black6"].draw(list, self.bounds, self.scale, 1.0);
        if self.search_shown {
            let field = self.search_field();
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code("zoom").unwrap(),
                [
                    self.bounds.x + 18.0 * self.scale,
                    field.y + field.height / 2.0,
                ],
            );
            styles
                .get("defaultField")
                .drawable("background")
                .unwrap()
                .draw(list, field, self.scale, 1.0);
            list.push_clip(field.rect());
            if let Some(anchor) = self.search_anchor {
                let start = anchor.min(self.search_cursor);
                let end = anchor.max(self.search_cursor);
                let start_x = self
                    .search_positions
                    .iter()
                    .find(|position| position.0 == start)
                    .map_or(0.0, |position| position.1);
                let end_x = self
                    .search_positions
                    .iter()
                    .find(|position| position.0 == end)
                    .map_or(start_x, |position| position.1);
                styles
                    .get("defaultField")
                    .drawable("selection")
                    .unwrap()
                    .draw(
                        list,
                        Bounds::new(
                            field.x + start_x - self.search_offset,
                            field.y + 4.0 * self.scale,
                            end_x - start_x,
                            field.height - 8.0 * self.scale,
                        ),
                        self.scale,
                        1.0,
                    );
            }
            list.color = if self.search.is_empty() {
                rgba(0x7f7f7fff)
            } else {
                WHITE
            };
            list.text(
                if self.search.is_empty() {
                    bundle.resolve("@players.search")
                } else {
                    &self.search
                },
                [field.x - self.search_offset, field.y + field.height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if self.search_focused {
                let x = self
                    .search_positions
                    .iter()
                    .find(|position| position.0 == self.search_cursor)
                    .map_or(0.0, |position| position.1);
                styles.get("defaultField").drawable("cursor").unwrap().draw(
                    list,
                    Bounds::new(
                        field.x + x - self.search_offset,
                        field.y + 4.0 * self.scale,
                        self.scale,
                        field.height - 8.0 * self.scale,
                    ),
                    self.scale,
                    1.0,
                );
            }
            list.pop_clip();
        }
        list.push_clip(self.pane().rect());
        for (index, id) in self
            .filtered(items, unlocks, planet, sun)
            .into_iter()
            .enumerate()
        {
            let item = items
                .iter()
                .find(|item| item.content.content_value() == id)
                .unwrap()
                .content;
            let cell = self.cell(index);
            let state = if self.pressed.as_ref() == Some(&id) {
                "down"
            } else if holder == Some(&id) {
                "checked"
            } else if cell.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("clearNoneTogglei")
                .drawable(state)
                .unwrap()
                .draw(list, cell, self.scale, 1.0);
            list.color = WHITE;
            let icon = item
                .ui_icon
                .as_ref()
                .expect("Configurable content icons are loaded");
            let size = item.selection_size.clamp(0.0, 40.0) * self.scale;
            let fit = (size / icon.width).min(size / icon.height);
            list.sprite(
                &icon.name,
                cell.x + cell.width / 2.0,
                cell.y + cell.height / 2.0,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
        }
        list.pop_clip();
        list.reset();
    }
}
