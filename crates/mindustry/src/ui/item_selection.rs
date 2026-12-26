// Source: core/src/mindustry/world/blocks/ItemSelection.java
//! The item/content picker shared by configurable blocks. Holder and callbacks remain canonical world state.
use super::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    ContentId,
    ctype::{UnlockContext, UnlockableContent},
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
    pressed: Option<ContentId>,
    search_focused: bool,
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
        let count = self.filtered(items, unlocks, planet, sun).len();
        self.search_shown = (count / self.columns) as f32 > self.rows as f32 * 1.5;
    }
    pub fn filtered(
        &self,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Vec<ContentId> {
        let search = self.search.to_lowercase();
        items
            .iter()
            .filter(|item| {
                (search.is_empty() || item.content.localized_name.to_lowercase().contains(&search))
                    && item.content.unlocked_now(unlocks)
                    && item.content.is_on_planet(Some(planet), sun)
                    && !item.hidden
            })
            .map(|item| item.content.id)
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
    fn hit(&self, ids: &[ContentId]) -> Option<ContentId> {
        if !self.pane().contains(self.pointer[0], self.pointer[1]) {
            return None;
        }
        ids.iter()
            .enumerate()
            .find(|(index, _)| self.cell(*index).contains(self.pointer[0], self.pointer[1]))
            .map(|(_, id)| *id)
    }
    /// Returns Some(None) for deselection and None when no change was submitted.
    pub fn input(
        &mut self,
        event: UiInput,
        holder: Option<ContentId>,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
    ) -> Option<Option<ContentId>> {
        let ids = self.filtered(items, unlocks, planet, sun);
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => {
                self.pressed = self.hit(&ids);
                self.search_focused = self.search_shown
                    && self.bounds.contains(self.pointer[0], self.pointer[1])
                    && !self.pane().contains(self.pointer[0], self.pointer[1]);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(&ids) {
                    if let Some(id) = pressed {
                        return Some(if holder == Some(id) { None } else { Some(id) });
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
                self.search
                    .extend(text.chars().filter(|character| !character.is_control()));
                self.scroll = 0.0;
            }
            UiInput::KeyBackspace if self.search_focused => {
                self.search.pop();
                self.scroll = 0.0;
            }
            _ => {}
        }
        None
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
                .find(|item| item.content.id == id)
                .unwrap()
                .content
                .localized_name
                .clone(),
        )
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        holder: Option<ContentId>,
        items: &[SelectableContent<'_>],
        unlocks: &impl UnlockContext,
        planet: ContentId,
        sun: ContentId,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        styles.drawables["black6"].draw(list, self.bounds, self.scale, 1.0);
        if self.search_shown {
            let field = Bounds::new(
                self.bounds.x + 32.0 * self.scale,
                self.bounds.y + self.bounds.height - 40.0 * self.scale,
                self.bounds.width - 32.0 * self.scale,
                36.0 * self.scale,
            );
            list.color = WHITE;
            list.text(
                icon_code("zoom").unwrap().to_string(),
                [
                    self.bounds.x + 18.0 * self.scale,
                    field.y + field.height / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Icon,
            );
            styles
                .get("defaultField")
                .drawable("background")
                .unwrap()
                .draw(list, field, self.scale, 1.0);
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
                [field.x, field.y + field.height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.push_clip(self.pane().rect());
        for (index, id) in self
            .filtered(items, unlocks, planet, sun)
            .into_iter()
            .enumerate()
        {
            let item = items
                .iter()
                .find(|item| item.content.id == id)
                .unwrap()
                .content;
            let cell = self.cell(index);
            let state = if self.pressed == Some(id) {
                "down"
            } else if holder == Some(id) {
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
