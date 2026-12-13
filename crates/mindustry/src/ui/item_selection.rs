// Source: core/src/mindustry/world/blocks/ItemSelection.java
//! The item/content picker shared by configurable blocks. Holder and callbacks remain canonical world state.
use super::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    ContentId,
    ctype::{ContentValue, UnlockContext, UnlockableContent},
    graphics::draw::{DrawList, FontKind, align},
};

pub struct SelectableContent<'a> {
    pub content: &'a UnlockableContent,
    pub hidden: bool,
}

// Arc keeps button actors until a search edit rebuilds the table. Their
// checked state still comes from the live building or plan each frame.
struct SelectionButtons {
    entries: Vec<ContentValue>,
    packed_columns: usize,
    item_grid: bool,
    query: String,
    pressed: Option<usize>,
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
    buttons: Option<SelectionButtons>,
    search_focused: bool,
    search_cursor: usize,
    search_anchor: Option<usize>,
    search_positions: Vec<(usize, f32)>,
    search_offset: f32,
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
            buttons: None,
            search_focused: false,
            search_cursor: 0,
            search_anchor: None,
            search_positions: Vec::new(),
            search_offset: 0.0,
        }
    }
    pub fn rebuild(
        &mut self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) {
        let entries = self.reset_search(items, unlocks, planet, sun);
        if items.first().is_some_and(|item| {
            matches!(item.content.content_value(), ContentValue::Item(_))
        }) {
            self.set_buttons(entries, true);
        } else {
            self.buttons = None;
        }
    }
    fn reset_search(
        &mut self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Vec<ContentValue> {
        self.search.clear();
        self.search_cursor = 0;
        self.search_anchor = None;
        self.search_offset = 0.0;
        let entries = Self::button_entries(&self.search, items, unlocks, planet, sun);
        self.search_shown = (entries.len() / self.columns) as f32 > self.rows as f32 * 1.5;
        entries
    }
    pub(super) fn rebuild_payload(
        &mut self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) {
        let entries = self.reset_search(items, unlocks, planet, sun);
        self.set_buttons(entries, false);
    }
    fn set_buttons(&mut self, entries: Vec<ContentValue>, item_grid: bool) {
        self.buttons = Some(SelectionButtons {
            packed_columns: entries.len().min(self.columns),
            item_grid,
            query: String::new(),
            entries,
            pressed: None,
        });
    }
    fn item_grid(&self) -> bool {
        self.buttons.as_ref().is_some_and(|buttons| buttons.item_grid)
    }
    pub(super) fn packed_width(&self, scale: f32) -> f32 {
        let columns = self.buttons.as_ref().map_or(self.columns, |buttons| buttons.packed_columns);
        columns as f32 * 40.0 * scale
    }
    pub fn filtered(
        &self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Vec<ContentValue> {
        if let Some(buttons) = &self.buttons {
            return buttons.entries.clone();
        }
        Self::button_entries(&self.search, items, unlocks, planet, sun)
    }
    fn button_entries(
        query: &str,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Vec<ContentValue> {
        let search = query.to_lowercase();
        items
            .iter()
            .filter(|item| {
                (search.is_empty() || item.content.localized_name.to_lowercase().contains(&search))
                    && item.content.unlocked_now(unlocks)
                    && item.content.is_on_planet(Some(planet), sun)
                    && !item.hidden
            })
            .map(|item| item.content.content_value())
            .collect()
    }
    pub fn set_bounds(&mut self, x: f32, top: f32, scale: f32, count: usize) {
        self.scale = scale;
        let height = (count.div_ceil(self.columns).min(self.rows) as f32 * 40.0
            + if self.search_shown { 44.0 } else { 0.0 })
            * scale;
        self.bounds = Bounds::new(x, top - height, self.packed_width(scale), height);
        if self.buttons.as_ref().is_some_and(|buttons| !buttons.item_grid)
            && count.div_ceil(self.columns) <= self.rows
        {
            self.scroll = 0.0;
        }
    }
    pub fn bounds(&self) -> Bounds {
        self.bounds
    }
    pub fn has_keyboard_focus(&self) -> bool {
        self.search_focused
    }
    pub(super) fn sync_pointer(&mut self, point: [f32; 2]) {
        self.pointer = point;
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
    pub(super) fn pane(&self) -> Bounds {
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
    pub(super) fn cell(&self, index: usize) -> Bounds {
        let pane = self.pane();
        let size = 40.0 * self.scale;
        let (left, offset) = match &self.buttons {
            Some(buttons) if buttons.item_grid => {
                let count = buttons.entries.len();
                let width = count.min(self.columns) as f32 * size;
                let rows = count.div_ceil(self.columns);
                // ScrollPane.draw ignores amountY while the widget fits. The
                // saved amount belongs to the block, even across search edits.
                let offset = if rows > self.rows {
                    let max_y = rows as f32 * size - pane.height;
                    max_y - (max_y - self.scroll).trunc()
                } else {
                    0.0
                };
                (pane.x + (pane.width - width) / 2.0, offset)
            }
            _ => (pane.x, self.scroll),
        };
        Bounds::new(
            left + (index % self.columns) as f32 * size,
            pane.y + pane.height + offset - (index / self.columns + 1) as f32 * size,
            size,
            size,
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
    /// The original item button retains its accepted pointer until touchUp.
    pub fn has_touch_focus(&self) -> bool {
        self.pressed.is_some()
    }
    /// Scene cancellation releases that button without changing its value.
    pub fn cancel_touch_focus(&mut self) {
        self.pressed = None;
        if let Some(buttons) = &mut self.buttons {
            buttons.pressed = None;
        }
    }
    fn hit_index(&self, ids: &[ContentValue]) -> Option<usize> {
        if !self.pane().contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        (0..ids.len()).find(|index| self.cell(*index).contains(self.pointer[0], self.pointer[1]))
    }
    fn hit(&self, ids: &[ContentValue]) -> Option<ContentValue> {
        self.hit_index(ids).map(|index| ids[index].clone())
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
        if self.search_focused && !self.item_grid()
            && matches!(&event, UiInput::Text(_) | UiInput::KeyBackspace | UiInput::KeyDelete)
        {
            self.scroll = 0.0;
        }
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                let index = self.hit_index(&ids);
                self.pressed = index.map(|index| ids[index].clone());
                if let Some(buttons) = &mut self.buttons {
                    buttons.pressed = index;
                }
                let [x, y] = self.pointer;
                self.search_focused = self.search_shown && if self.item_grid() {
                    self.search_field().contains(x, y)
                } else {
                    self.bounds.contains(x, y) && !self.pane().contains(x, y)
                };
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
                let index = self.hit_index(&ids);
                if let Some(buttons) = &mut self.buttons {
                    if buttons.pressed.take() != index {
                        return None;
                    }
                }
                if let (Some(id), Some(index)) = (pressed, index) {
                    if id == ids[index] {
                        return Some(if self.checked(holder, &id, index) { None } else { Some(id) });
                    }
                }
            }
            UiInput::Scroll { amount } if self.has_scroll_focus(self.pointer) => {
                // ScrollPane.getMouseWheelY uses the viewport without the search row.
                if self.item_grid() && ids.len().div_ceil(self.columns) <= self.rows {
                    return None;
                }
                let height = self.pane().height;
                let content = ids.len().div_ceil(self.columns) as f32 * 40.0 * self.scale;
                self.scroll = (self.scroll + amount * (height * 0.9 / 4.0))
                    .clamp(0.0, (content - height).max(0.0));
            }
            UiInput::Text(text) if self.search_focused => {
                self.erase_search_selection();
                for character in text.chars().filter(|character| !character.is_control()) {
                    self.search.insert(self.search_cursor, character);
                    self.search_cursor += character.len_utf8();
                }
                self.search_positions.clear();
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
        if let Some(buttons) = &mut self.buttons {
            if buttons.query != self.search {
                buttons.query.clone_from(&self.search);
                buttons.entries = Self::button_entries(&self.search, items, unlocks, planet, sun);
                buttons.pressed = None;
                self.pressed = None;
            }
        }
        None
    }
    fn checked(&self, holder: Option<&ContentValue>, id: &ContentValue, index: usize) -> bool {
        // ButtonGroup permits one check. In actor order the last matching
        // button unchecks its predecessor without submitting a clear.
        holder == Some(id) && self.buttons.as_ref().is_none_or(|buttons| {
            buttons.entries.iter().rposition(|entry| entry == id) == Some(index)
        })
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
            let state = if self.pressed.as_ref() == Some(&id)
                && self.buttons.as_ref().is_none_or(|buttons| buttons.pressed == Some(index))
            {
                "down"
            } else if self.checked(holder, &id, index) {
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
