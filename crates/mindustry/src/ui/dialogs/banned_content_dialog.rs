// Source: core/src/mindustry/editor/BannedContentDialog.java
use super::settings_menu_dialog::SettingsScroll;
use crate::{
    ContentId,
    arc::scene::ui::{
        text_field::{TextField, TextFieldCommand, TextFieldStyle},
        tooltip::{Tooltip, TooltipTarget},
    },
    ctype::{ContentRef, UnlockableContent},
    graphics::draw::{DrawList, FontKind, align},
    type_::{Category, UnitType},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{Cursor, icon_code},
        icon_draw,
        menu_builder::MenuAssetSource,
    },
    world::BlockStore,
};
use std::{
    collections::{HashMap, HashSet},
    io,
};

#[derive(Clone, Copy)]
pub enum BannedCatalog<'a> {
    Blocks(&'a BlockStore, &'a HashSet<ContentRef>),
    Units(
        &'a std::collections::BTreeMap<ContentId, std::sync::Arc<UnitType>>,
        &'a HashSet<ContentId>,
    ),
}
pub enum BannedCatalogMut<'a> {
    Blocks(&'a BlockStore, &'a mut HashSet<ContentRef>),
    Units(
        &'a std::collections::BTreeMap<ContentId, std::sync::Arc<UnitType>>,
        &'a mut HashSet<ContentId>,
    ),
}
impl BannedCatalogMut<'_> {
    fn view(&self) -> BannedCatalog<'_> {
        match self {
            Self::Blocks(blocks, set) => BannedCatalog::Blocks(blocks, set),
            Self::Units(units, set) => BannedCatalog::Units(units, set),
        }
    }
    fn set_selected(&mut self, content: BannedContent, selected: bool) {
        match (self, content) {
            (Self::Blocks(_, set), BannedContent::Block(reference)) => {
                if selected {
                    set.insert(reference);
                } else {
                    set.remove(&reference);
                }
            }
            (Self::Units(_, set), BannedContent::Unit(id)) => {
                if selected {
                    set.insert(id);
                } else {
                    set.remove(&id);
                }
            }
            _ => unreachable!("Ban selection belongs to its displayed catalogue"),
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
enum BannedContent {
    Block(ContentRef),
    Unit(ContentId),
}
struct BannedEntry<'a> {
    content: &'a UnlockableContent,
    reference: BannedContent,
    category: Option<Category>,
    selected: bool,
}
impl<'a> BannedCatalog<'a> {
    fn entries(self) -> Vec<BannedEntry<'a>> {
        match self {
            Self::Blocks(blocks, set) => blocks
                .iter()
                .filter(|b| b.can_be_built())
                .map(|b| {
                    let reference = b.reference();
                    BannedEntry {
                        content: &b.content,
                        selected: set.contains(&reference),
                        reference: BannedContent::Block(reference),
                        category: Some(b.category),
                    }
                })
                .collect(),
            Self::Units(units, set) => units
                .values()
                .filter(|u| !u.is_hidden())
                .map(|u| BannedEntry {
                    content: &u.unlockable,
                    reference: BannedContent::Unit(u.id),
                    category: None,
                    selected: set.contains(&u.id),
                })
                .collect(),
        }
    }
    fn blocks(self) -> bool {
        matches!(self, Self::Blocks(..))
    }
}
#[derive(Clone, PartialEq, Eq)]
enum Hit {
    Back,
    Search,
    Clear,
    Category(Category),
    All(bool),
    Content(BannedContent, bool),
}

pub struct BannedContentDialog {
    pub shown: bool,
    pub content_search: String,
    search_field: Option<TextField>,
    pub selected_category: Option<Category>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: [SettingsScroll; 2],
    pointer: [f32; 2],
    pressed: Option<Hit>,
    tooltips: HashMap<ContentId, Tooltip>,
    targets: Vec<TooltipTarget>,
}
impl Default for BannedContentDialog {
    fn default() -> Self {
        Self {
            shown: false,
            content_search: String::new(),
            search_field: None,
            selected_category: None,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: Default::default(),
            pointer: [0.0; 2],
            pressed: None,
            tooltips: HashMap::new(),
            targets: Vec::new(),
        }
    }
}
impl BannedContentDialog {
    pub(super) fn act_scroll(&mut self, delta: f32) {
        for scroll in &mut self.scroll {
            scroll.act(delta);
        }
    }

    const HEADING_HEIGHT: f32 = 40.0;
    const BULK_ROW_HEIGHT: f32 = 40.0 + 10.0;

    pub fn show(&mut self) {
        self.shown = true;
        self.rebuild();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.rebuild();
    }
    fn rebuild(&mut self) {
        self.search_field = None;
        self.pressed = None;
        self.scroll = Default::default();
        self.reset_buttons();
    }
    fn reset_buttons(&mut self) {
        for (_, tooltip) in self.tooltips.drain() {
            tooltip.set_attached(false);
        }
        self.targets.clear();
    }
    fn field(&mut self, metrics: &impl TextMetrics) -> &mut TextField {
        let bounds = self.search();
        self.search_field.get_or_insert_with(|| {
            let mut field = TextField::new(&self.content_search, metrics);
            field.scale = self.scale;
            field.set_bounds(bounds, metrics);
            field
        })
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.search_field
            .as_ref()
            .filter(|field| field.focused())
            .map(TextField::instance_id)
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        if let Some(field) = &mut self.search_field {
            field.cancel_native_repeat(id);
        }
    }
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.targets
    }
    fn update_search(&mut self, value: String) {
        // The TextField keeps the typed spaces; only its change listener trims the filter.
        self.content_search = value
            .trim_matches(|c| c <= ' ')
            .split(' ')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        self.reset_buttons();
    }
    fn portrait(&self) -> bool {
        self.height > self.width
    }
    fn columns(&self) -> usize {
        if self.portrait() {
            ((self.width / self.scale - 100.0) / 50.0).max(4.0) as usize
        } else {
            ((self.width / self.scale - 300.0) / 100.0).max(4.0) as usize
        }
    }
    fn pane(&self, selected: bool, blocks: bool) -> Bounds {
        let width = (self.columns() as f32 * 50.0 + SettingsScroll::WIDTH) * self.scale;
        let controls = if blocks {
            self.category(Category::Turret)
        } else {
            self.search()
        };
        let top = controls.y - Self::HEADING_HEIGHT * self.scale;
        let back = self.back();
        let bottom = back.y + back.height + (8.0 + Self::BULK_ROW_HEIGHT) * self.scale;
        if self.portrait() {
            // Two uniform tables separated by cell2.padTop(10), both above the dialog footer.
            let gap = (Self::BULK_ROW_HEIGHT + 10.0 + Self::HEADING_HEIGHT) * self.scale;
            let height = (top - bottom - gap) / 2.0;
            Bounds::new(
                (self.width - width) / 2.0,
                if selected {
                    bottom + height + gap
                } else {
                    bottom
                },
                width,
                height,
            )
        } else {
            Bounds::new(
                self.width / 2.0
                    + if selected {
                        -width - 5.0 * self.scale
                    } else {
                        5.0 * self.scale
                    },
                bottom,
                width,
                top - bottom,
            )
        }
    }
    fn search(&self) -> Bounds {
        self.search_field.as_ref().map_or_else(
            || {
                Bounds::new(
                    self.width / 2.0 - 75.0,
                    self.height - 111.0 * self.scale,
                    150.0,
                    40.0 * self.scale,
                )
            },
            |field| field.bounds,
        )
    }
    fn clear(&self) -> Bounds {
        let s = self.search();
        Bounds::new(
            s.x + s.width + 10.0 * self.scale,
            s.y + (s.height - 35.0 * self.scale) / 2.0,
            35.0 * self.scale,
            35.0 * self.scale,
        )
    }
    fn category(&self, category: Category) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 245.0 * self.scale + category as usize as f32 * 49.0 * self.scale,
            self.height - 168.0 * self.scale,
            45.0 * self.scale,
            45.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 105.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn all(&self, selected: bool, blocks: bool) -> Bounds {
        let p = self.pane(selected, blocks);
        Bounds::new(
            p.x,
            p.y - Self::BULK_ROW_HEIGHT * self.scale,
            p.width,
            40.0 * self.scale,
        )
    }
    fn content_height(&self, count: usize) -> f32 {
        count.div_ceil(self.columns()) as f32 * 50.0 * self.scale
    }
    fn cell(&self, index: usize, selected: bool, blocks: bool, content: f32) -> Bounds {
        let pane = self.pane(selected, blocks);
        let width = SettingsScroll::content_width(pane, content, self.scale);
        let size = 50.0 * self.scale;
        let left = pane.x + (width - self.columns() as f32 * size) / 2.0;
        let top = pane.y + pane.height + self.scroll[usize::from(!selected)].offset(pane, content)
            - (pane.height - content).max(0.0) / 2.0;
        Bounds::new(
            left + (index % self.columns()) as f32 * size,
            top - (index / self.columns() + 1) as f32 * size,
            size,
            size,
        )
    }
    fn filtered<'a>(&self, catalog: BannedCatalog<'a>) -> Vec<BannedEntry<'a>> {
        let mut entries: Vec<_> = catalog
            .entries()
            .into_iter()
            .filter(|entry| {
                entry
                    .content
                    .localized_name
                    .to_lowercase()
                    .contains(&self.content_search)
                    && (!catalog.blocks()
                        || self.selected_category.is_none()
                        || self.selected_category == entry.category)
            })
            .collect();
        entries.sort_by_key(|entry| entry.content.id);
        entries
    }
    fn hit(&self, catalog: BannedCatalog<'_>) -> Option<Hit> {
        let contains = |b: Bounds| b.contains(self.pointer[0], self.pointer[1]);
        if contains(self.back()) {
            return Some(Hit::Back);
        }
        if contains(self.search()) {
            return Some(Hit::Search);
        }
        if contains(self.clear()) {
            return Some(Hit::Clear);
        }
        if catalog.blocks() {
            for category in Category::ALL {
                if contains(self.category(category)) {
                    return Some(Hit::Category(category));
                }
            }
        }
        let filtered = self.filtered(catalog);
        for selected in [true, false] {
            if contains(self.all(selected, catalog.blocks()))
                && filtered.iter().any(|entry| entry.selected != selected)
            {
                return Some(Hit::All(selected));
            }
            if !contains(self.pane(selected, catalog.blocks())) {
                continue;
            }
            let entries = filtered.iter().filter(|entry| entry.selected == selected);
            let height = self.content_height(entries.clone().count());
            for (index, content) in entries.enumerate() {
                if contains(self.cell(index, selected, catalog.blocks(), height)) {
                    return Some(Hit::Content(content.reference.clone(), selected));
                }
            }
        }
        None
    }
    fn scroll_input(
        &mut self,
        event: &UiInput,
        previous: [f32; 2],
        view: BannedCatalog<'_>,
    ) -> bool {
        let entries = self.filtered(view);
        let mut captured = false;
        for selected in [true, false] {
            let pane = self.pane(selected, view.blocks());
            let count = entries
                .iter()
                .filter(|entry| entry.selected == selected)
                .count();
            let height = self.content_height(count);
            let scroll = &mut self.scroll[usize::from(!selected)];
            match *event {
                UiInput::PointerMoved { .. } => {
                    captured |= scroll.drag(previous, self.pointer, pane, height, self.scale);
                }
                UiInput::PointerDown => {
                    captured |= scroll.press(self.pointer, pane, height, self.scale);
                }
                UiInput::PointerUp => scroll.release(),
                UiInput::Scroll { amount } if pane.contains(self.pointer[0], self.pointer[1]) => {
                    scroll.wheel(amount, pane, height);
                }
                _ => {}
            }
        }
        captured
    }
    /// Only selection actions change the caller's actual ban set.
    pub fn input(
        &mut self,
        event: UiInput,
        mut catalog: BannedCatalogMut<'_>,
        metrics: &impl TextMetrics,
        actions: &mut Vec<UiAction>,
    ) -> io::Result<bool> {
        let previous = self.pointer;
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
        }
        let [x, y] = self.pointer;
        let field = self.field(metrics);
        if matches!(event, UiInput::PointerDown) && !field.bounds.contains(x, y) {
            field.set_focused(false);
        }
        let response = field.input(&event, metrics);
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(10 | 13) | TextFieldCommand::TraverseFocus { .. } => {
                    field.set_focused(false);
                    actions.push(UiAction::TextFieldCommand(
                        TextFieldCommand::OnscreenKeyboard(false),
                    ));
                }
                TextFieldCommand::Typed(_) => {}
                command => actions.push(UiAction::TextFieldCommand(command)),
            }
        }
        if response.changed {
            let value = field.text().map_err(io::Error::other)?;
            self.update_search(value);
        }
        if matches!(
            event,
            UiInput::PointerMoved { .. }
                | UiInput::PointerDown
                | UiInput::PointerUp
                | UiInput::Scroll { .. }
        ) && self.scroll_input(&event, previous, catalog.view())
        {
            self.pressed = None;
            return Ok(false);
        }
        match event {
            UiInput::KeyEscape => {
                self.shown = false;
                self.reset_buttons();
            }
            UiInput::PointerDown => self.pressed = self.hit(catalog.view()),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(catalog.view()) {
                    match pressed {
                        Some(Hit::Back) => {
                            self.shown = false;
                            self.reset_buttons();
                        }
                        Some(Hit::Clear) => {
                            self.field(metrics).clear_text(metrics);
                            self.update_search(String::new());
                        }
                        Some(Hit::Category(category)) => {
                            self.selected_category = if self.selected_category == Some(category) {
                                None
                            } else {
                                Some(category)
                            };
                            self.reset_buttons();
                        }
                        Some(Hit::Content(content, selected)) => {
                            catalog.set_selected(content, !selected);
                            self.reset_buttons();
                            return Ok(true);
                        }
                        Some(Hit::All(selected)) => {
                            let contents = self
                                .filtered(catalog.view())
                                .into_iter()
                                .map(|entry| entry.reference)
                                .collect::<Vec<_>>();
                            for content in contents {
                                catalog.set_selected(content, selected);
                            }
                            self.reset_buttons();
                            return Ok(true);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(false)
    }
    fn button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bounds: Bounds,
        hit: Hit,
        text: &str,
        icon: &str,
        enabled: bool,
    ) {
        if enabled {
            list.cursor_hit(bounds.rect(), Cursor::Hand);
        }
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let state = if !enabled {
            "disabled"
        } else if over && self.pressed.as_ref() == Some(&hit) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        let style = styles.get("defaultt");
        style
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = style
            .color(if enabled {
                "fontColor"
            } else {
                "disabledFontColor"
            })
            .unwrap();
        let y = bounds.y + bounds.height / 2.0;
        icon_draw::centered(
            list,
            icon_code(icon).unwrap(),
            [bounds.x + 28.0 * self.scale, y],
        );
        list.text(
            text,
            [bounds.x + bounds.width / 2.0 + 16.0 * self.scale, y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        catalog: BannedCatalog<'_>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve(if catalog.blocks() {
                "@bannedblocks"
            } else {
                "@bannedunits"
            }),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        let s = self.scale;
        let label = bundle.resolve("@search");
        let label_width = metrics.width(label, FontKind::Default, s);
        let center_x = (self.width + label_width - 35.0 * s) / 2.0;
        let center_y = self.height - 91.0 * s;
        let field = self.field(metrics);
        field.mobile = mobile;
        field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        field.prepare(metrics);
        let search = Bounds::new(
            center_x - field.pref_width() / 2.0,
            center_y - field.pref_height() / 2.0,
            field.pref_width(),
            field.pref_height(),
        );
        field.set_bounds(search, metrics);
        field.draw(list, metrics, 1.0);
        list.color = WHITE;
        list.text(
            label,
            [search.x - 10.0 * s, center_y],
            s,
            0.0,
            align::RIGHT,
            FontKind::Default,
        );
        let clear = self.clear();
        list.cursor_hit(clear.rect(), Cursor::Hand);
        list.color = styles
            .get("emptyi")
            .color(if self.pressed == Some(Hit::Clear) {
                "imageDownColor"
            } else if clear.contains(self.pointer[0], self.pointer[1]) {
                "imageOverColor"
            } else {
                "imageUpColor"
            })
            .unwrap();
        icon_draw::centered(
            list,
            icon_code("cancel").unwrap(),
            [clear.x + 17.5 * s, center_y],
        );
        if catalog.blocks() {
            for category in Category::ALL {
                let b = self.category(category);
                list.cursor_hit(b.rect(), Cursor::Hand);
                styles
                    .get("squareTogglei")
                    .drawable(if self.pressed == Some(Hit::Category(category)) {
                        "down"
                    } else if self.selected_category == Some(category) {
                        "checked"
                    } else if b.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, b, s, 1.0);
                list.color = WHITE;
                icon_draw::centered(
                    list,
                    icon_code(category.name()).unwrap(),
                    [b.x + 22.5 * s, b.y + 22.5 * s],
                );
            }
        }
        let filtered = self.filtered(catalog);
        self.targets.clear();
        for selected in [true, false] {
            let pane = self.pane(selected, catalog.blocks());
            list.color = if selected {
                rgba(0xf25555ff)
            } else {
                crate::graphics::Pal::ACCENT
            };
            let label = match (catalog.blocks(), selected) {
                (true, true) => "@bannedblocks",
                (true, false) => "@unbannedblocks",
                (false, true) => "@bannedunits",
                (false, false) => "@unbannedunits",
            };
            list.text(
                bundle.resolve(label),
                [
                    pane.x + pane.width / 2.0,
                    pane.y + pane.height + 24.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                pane.x,
                pane.y + pane.height + 5.0 * self.scale,
                pane.width,
                3.0 * self.scale,
            );
            list.push_clip(pane.rect());
            let entries: Vec<_> = filtered
                .iter()
                .filter(|entry| entry.selected == selected)
                .collect();
            let height = self.content_height(entries.len());
            let side = usize::from(!selected);
            if entries.is_empty() {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@empty"),
                    [
                        pane.x + pane.width / 2.0,
                        pane.y + (pane.height + 5.0 * self.scale) / 2.0,
                    ],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            for (index, content) in entries.iter().enumerate() {
                let b = self.cell(index, selected, catalog.blocks(), height);
                let bottom = b.y.max(pane.y);
                let top = (b.y + b.height).min(pane.y + pane.height);
                if top <= bottom {
                    continue;
                }
                let bounds = Bounds::new(b.x, bottom, b.width, top - bottom);
                list.cursor_hit(bounds.rect(), Cursor::Hand);
                let tooltip = self
                    .tooltips
                    .entry(content.content.id)
                    .or_insert_with(|| Tooltip::new(content.content.localized_name.clone()));
                self.targets.push(TooltipTarget {
                    tooltip: tooltip.clone(),
                    bounds,
                });
                let over = bounds.contains(self.pointer[0], self.pointer[1]);
                let down = matches!(&self.pressed, Some(Hit::Content(reference, _)) if reference == &content.reference);
                styles
                    .get("clearNonei")
                    .drawable(if over && down {
                        "down"
                    } else if over {
                        "over"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                list.color = WHITE;
                let icon = content
                    .content
                    .ui_icon
                    .as_ref()
                    .expect("Banned content icons are loaded");
                let ratio = icon.width as f32 / icon.height as f32;
                let (w, h) = if ratio > 1.0 {
                    (32.0, 32.0 / ratio)
                } else {
                    (32.0 * ratio, 32.0)
                };
                list.sprite(
                    &icon.name,
                    b.x + 25.0 * self.scale,
                    b.y + 25.0 * self.scale,
                    w * self.scale,
                    h * self.scale,
                    0.0,
                );
            }
            list.pop_clip();
            self.scroll[side].draw(list, styles, pane, height, self.scale);
            self.button(
                list,
                styles,
                self.all(selected, catalog.blocks()),
                Hit::All(selected),
                bundle.resolve("@addall"),
                "add",
                filtered.iter().any(|entry| entry.selected != selected),
            );
        }
        self.button(
            list,
            styles,
            self.back(),
            Hit::Back,
            bundle.resolve("@back"),
            "left",
            true,
        );
        list.reset();
    }
}

impl crate::ui::Ui {
    pub fn active_banned_content(&self) -> Option<&BannedContentDialog> {
        [
            &self.editor.info_rules,
            &self.game_rules,
            &self.custom.play.custom_rules,
        ]
        .into_iter()
        .filter(|rules| rules.shown)
        .flat_map(|rules| [&rules.banned_blocks, &rules.banned_units])
        .find(|dialog| dialog.shown)
    }

    pub fn cancel_banned_repeat(&mut self, id: u64) {
        for rules in [
            &mut self.editor.info_rules,
            &mut self.game_rules,
            &mut self.custom.play.custom_rules,
        ] {
            rules.banned_blocks.cancel_native_repeat(id);
            rules.banned_units.cancel_native_repeat(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, sync::Arc};

    use crate::ui::element::TextFieldLayout;

    struct Font;
    impl TextMetrics for Font {
        fn width(&self, text: &str, _: FontKind, scale: f32) -> f32 {
            text.encode_utf16().count() as f32 * scale
        }
        fn line_height(&self, _: FontKind, scale: f32) -> f32 {
            scale
        }
        fn wrapped_height(&self, _: &str, _: FontKind, scale: f32, _: f32) -> f32 {
            scale
        }
        fn has_glyph(&self, character: u16, _: FontKind) -> bool {
            character >= 32
        }
        fn text_field_layout(&self, text: &[u16], _: FontKind, scale: f32) -> TextFieldLayout {
            TextFieldLayout {
                positions: (0..=text.len()).map(|i| i as f32 * scale).collect(),
                font_offset: 0.0,
                cursor_x: 0.0,
                cap_height: scale,
                descent: 0.0,
                line_height: scale,
            }
        }
    }

    #[test]
    fn multiword_search_limits_bulk_bans_to_the_visible_units() {
        let units = BTreeMap::from([
            (0, Arc::new(UnitType::new(0, "Heavy Tank"))),
            (1, Arc::new(UnitType::new(1, "HeavyTank"))),
            (2, Arc::new(UnitType::new(2, "Light Tank"))),
        ]);
        let mut banned = HashSet::new();
        let mut dialog = BannedContentDialog::default();
        dialog.resize(1280.0, 800.0, 1.0);
        dialog.show();
        let click = |b: Bounds| {
            [
                UiInput::PointerMoved {
                    x: b.x + b.width / 2.0,
                    y: b.y + b.height / 2.0,
                },
                UiInput::PointerDown,
                UiInput::PointerUp,
            ]
        };
        for event in click(dialog.search()) {
            dialog
                .input(
                    event,
                    BannedCatalogMut::Units(&units, &mut banned),
                    &Font,
                    &mut Vec::new(),
                )
                .unwrap();
        }
        for c in " Heavy  Tank ".chars() {
            dialog
                .input(
                    UiInput::Text(c.to_string()),
                    BannedCatalogMut::Units(&units, &mut banned),
                    &Font,
                    &mut Vec::new(),
                )
                .unwrap();
        }
        assert_eq!(dialog.field(&Font).text().unwrap(), " Heavy  Tank ");
        assert_eq!(dialog.content_search, "heavy tank");
        dialog
            .input(
                UiInput::KeyBackspace,
                BannedCatalogMut::Units(&units, &mut banned),
                &Font,
                &mut Vec::new(),
            )
            .unwrap();
        assert_eq!(dialog.content_search, "heavy tank");
        for event in click(dialog.all(true, false)) {
            dialog
                .input(
                    event,
                    BannedCatalogMut::Units(&units, &mut banned),
                    &Font,
                    &mut Vec::new(),
                )
                .unwrap();
        }
        assert_eq!(banned, HashSet::from([0]));
        banned.insert(2);
        dialog.resize(720.0, 1280.0, 1.0);
        assert_eq!(dialog.field(&Font).text().unwrap(), "heavy tank");
        for event in click(dialog.all(false, false)) {
            dialog
                .input(
                    event,
                    BannedCatalogMut::Units(&units, &mut banned),
                    &Font,
                    &mut Vec::new(),
                )
                .unwrap();
        }
        assert!(dialog.shown);
        assert_eq!(banned, HashSet::from([2]));
        for event in click(dialog.clear()) {
            dialog
                .input(
                    event,
                    BannedCatalogMut::Units(&units, &mut banned),
                    &Font,
                    &mut Vec::new(),
                )
                .unwrap();
        }
        assert!(dialog.field(&Font).text().unwrap().is_empty());
        assert!(dialog.content_search.is_empty());
    }
}
