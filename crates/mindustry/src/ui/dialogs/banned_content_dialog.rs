// Source: core/src/mindustry/editor/BannedContentDialog.java
use crate::arc::scene::ui::{
    scroll_pane::{DrawableMetrics, ScrollPane},
    text_field::{TextField, TextFieldCommand, TextFieldStyle},
};
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
    menu_builder::MenuAssetSource,
};
use crate::{
    ctype::{ContentRef, UnlockableContent},
    graphics::draw::{DrawList, FontKind, align},
    type_::Category,
    world::BlockStore,
};
use crate::game::rules_collections::RuleSet;

#[derive(Clone, Copy)]
pub enum BannedCatalog<'a> {
    Blocks(&'a BlockStore, &'a RuleSet<ContentRef>),
    Units(
        &'a crate::entities::unit_type_store::UnitTypeStore,
        &'a RuleSet<ContentRef>,
    ),
}
pub enum BannedCatalogMut<'a> {
    Blocks(&'a BlockStore, &'a RuleSet<ContentRef>),
    Units(
        &'a crate::entities::unit_type_store::UnitTypeStore,
        &'a RuleSet<ContentRef>,
    ),
}
impl<'a> BannedCatalogMut<'a> {
    fn view(&self) -> BannedCatalog<'a> {
        match self {
            Self::Blocks(blocks, set) => BannedCatalog::Blocks(*blocks, *set),
            Self::Units(units, set) => BannedCatalog::Units(*units, *set),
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
    Unit(ContentRef),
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
                    reference: BannedContent::Unit(u.unlockable.content.reference()),
                    category: None,
                    selected: set.contains(&u.unlockable.content.reference()),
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
    pub selected_category: Option<Category>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: [ScrollPane; 2],
    bar_width: f32,
    drag: Option<(usize, [f32; 2])>,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    search_editor: Option<TextField>,
}
impl Default for BannedContentDialog {
    fn default() -> Self {
        Self {
            shown: false,
            content_search: String::new(),
            selected_category: None,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: std::array::from_fn(|_| ScrollPane {
                disable: [true, false],
                overscroll: [false; 2],
                ..ScrollPane::default()
            }),
            bar_width: 0.0,
            drag: None,
            pointer: [0.0; 2],
            pressed: None,
            search_editor: None,
        }
    }
}
impl BannedContentDialog {
    pub fn show(&mut self, pointer: [f32; 2]) {
        self.shown = true;
        self.pointer = pointer;
        self.rebuild();
    }
    // Java build() replaces the field and both panes, not the filter or category.
    fn rebuild(&mut self) {
        self.pressed = None;
        self.drag = None;
        self.search_editor = None;
        for scroll in &mut self.scroll {
            scroll.cancel();
            scroll.panning = false;
            scroll.set_scroll_force(1, 0.0);
        }
    }
    pub(super) fn set_scroll_style(&mut self, assets: &impl MenuAssetSource) {
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * self.scale,
                min_height: region.height * self.scale,
                ..Default::default()
            }
        };
        let track = metric("scroll");
        let knob = metric("scroll-knob-vertical-black");
        self.bar_width = track.min_width.max(knob.min_width);
        for scroll in &mut self.scroll {
            scroll.style.v_scroll = Some(track);
            scroll.style.v_knob = Some(knob);
        }
    }
    pub(super) fn focused_text_field_id(&self) -> Option<u64> {
        self.search_editor
            .as_ref()
            .filter(|editor| self.shown && editor.focused())
            .map(TextField::instance_id)
    }
    pub(super) fn cancel_native_repeat(&mut self, field_id: u64) {
        if let Some(editor) = &mut self.search_editor {
            editor.cancel_native_repeat(field_id);
        }
    }
    fn prepare_search(&mut self, style: &TextFieldStyle, metrics: &impl TextMetrics) {
        let bounds = self.search();
        let editor = self.search_editor.get_or_insert_with(|| {
            TextField::new(&self.content_search, metrics)
        });
        editor.scale = self.scale;
        editor.style = style.clone();
        editor.set_bounds(bounds, metrics);
        editor.prepare(metrics);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        if self.shown && (self.width, self.height, self.scale) != (width, height, scale) {
            self.rebuild();
        }
        self.width = width;
        self.height = height;
        self.scale = scale;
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
        let width = self.columns() as f32 * 50.0 * self.scale + self.bar_width;
        let top = self.height - if blocks { 212.0 } else { 155.0 } * self.scale;
        let bottom = 124.0 * self.scale;
        if self.portrait() {
            // Leave room between the panes for the upper button and lower heading.
            let height = (top - bottom - 98.0 * self.scale) / 2.0;
            Bounds::new(
                (self.width - width) / 2.0,
                if selected { top - height } else { bottom },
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
        Bounds::new(
            self.width / 2.0 - 180.0 * self.scale,
            self.height - 111.0 * self.scale,
            320.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn clear(&self) -> Bounds {
        let s = self.search();
        Bounds::new(
            s.x + s.width + 10.0 * self.scale,
            s.y,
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
        Bounds::new(p.x, p.y - 44.0 * self.scale, p.width, 40.0 * self.scale)
    }
    fn layout_panes(&mut self, filtered: &[BannedEntry<'_>], blocks: bool) {
        let selected = filtered.iter().filter(|entry| entry.selected).count();
        let cols = self.columns();
        let pane = self.pane(true, blocks);
        let counts = [selected, filtered.len() - selected];
        for (scroll, count) in self.scroll.iter_mut().zip(counts) {
            let height = count.div_ceil(cols) as f32 * 50.0 * self.scale;
            scroll.layout(
                pane.width,
                pane.height,
                [cols as f32 * 50.0 * self.scale, height],
            );
            scroll.set_scroll(1, scroll.amount[1]);
            scroll.update_visual_scroll();
            scroll.prepare_draw();
        }
    }
    fn cell(&self, index: usize, selected: bool, blocks: bool) -> Bounds {
        let p = self.pane(selected, blocks);
        let scroll = &self.scroll[usize::from(!selected)];
        Bounds::new(
            p.x + (self.bar_width - scroll.scroll_bar_width()) / 2.0
                + (index % self.columns()) as f32 * 50.0 * self.scale,
            p.y + scroll.widget_position()[1] + scroll.widget_size[1]
                - (index / self.columns() + 1) as f32 * 50.0 * self.scale,
            50.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn filtered<'a>(&self, catalog: BannedCatalog<'a>) -> Vec<BannedEntry<'a>> {
        let mut entries: Vec<_> = catalog
            .entries()
            .into_iter()
            .filter(|entry| {
                entry.content.localized_name
                    .to_lowercase()
                    .contains(&self.content_search)
                    && (!catalog.blocks()
                        || self.selected_category.is_none()
                        || self.selected_category == entry.category)
            })
            .collect();
        entries.sort_by_key(|entry| entry.content.id());
        entries
    }
    fn hit(&self, filtered: &[BannedEntry<'_>], blocks: bool) -> Option<Hit> {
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
        if blocks {
            for category in Category::ALL {
                if contains(self.category(category)) {
                    return Some(Hit::Category(category));
                }
            }
        }
        for selected in [true, false] {
            if contains(self.all(selected, blocks))
                && filtered.iter().any(|entry| entry.selected != selected)
            {
                return Some(Hit::All(selected));
            }
            if !contains(self.pane(selected, blocks)) {
                continue;
            }
            for (index, content) in filtered
                .iter()
                .filter(|entry| entry.selected == selected)
                .enumerate()
            {
                if contains(self.cell(index, selected, blocks)) {
                    return Some(Hit::Content(content.reference.clone(), selected));
                }
            }
        }
        None
    }
    /// Returns true only when the caller's actual ban set was changed.
    pub fn input(
        &mut self,
        event: UiInput,
        mut catalog: BannedCatalogMut<'_>,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
        commands: &mut Vec<TextFieldCommand>,
    ) -> bool {
        self.prepare_search(style, metrics);
        let editor = self.search_editor.as_mut().unwrap();
        if matches!(&event, UiInput::PointerDown) {
            let [x, y] = self.pointer;
            editor.input(&UiInput::PointerMoved { x, y }, metrics);
        }
        let response = editor.input(&event, metrics);
        if response.changed {
            // Keep the field's original text, including spaces between keystrokes.
            self.content_search = editor
                .text()
                .unwrap()
                .trim_matches(|c| c <= ' ')
                .split(' ')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { .. } => {
                    commands.push(TextFieldCommand::OnscreenKeyboard(false));
                }
                command => commands.push(command),
            }
        }
        let view = catalog.view();
        let blocks = view.blocks();
        let [px, py] = self.pointer;
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                for (index, selected) in [true, false].into_iter().enumerate() {
                    let pane = self.pane(selected, blocks);
                    if self.scroll[index].pointer_dragged(x - pane.x, y - pane.y, 0) {
                        return false;
                    }
                }
                if let Some((index, start)) = self.drag {
                    let scroll = &mut self.scroll[index];
                    let half = scroll.half_tap_square_size;
                    if scroll.panning
                        || (x - start[0]).abs() >= half
                        || (y - start[1]).abs() >= half
                    {
                        scroll.panning = true;
                        if scroll.pan(x - px, y - py) {
                            self.pressed = None;
                        }
                    }
                }
            }
            UiInput::KeyEscape | UiInput::KeyBindingEvent(crate::input::Key::Back) => {
                self.shown = false;
            }
            UiInput::PointerDown => {
                let filtered = self.filtered(view);
                self.layout_panes(&filtered, blocks);
                self.pressed = self.hit(&filtered, blocks);
                if self.pressed != Some(Hit::Search) {
                    self.search_editor.as_mut().unwrap().set_focused(false);
                }
                for (index, selected) in [true, false].into_iter().enumerate() {
                    let pane = self.pane(selected, blocks);
                    let scroll = &mut self.scroll[index];
                    if pane.contains(px, py) && scroll.scroll[1] {
                        if scroll.pointer_down(px - pane.x, py - pane.y, 0, true) {
                            self.pressed = None;
                        } else {
                            scroll.gesture_touch_down();
                            self.drag = Some((index, self.pointer));
                        }
                    }
                }
            }
            UiInput::PointerUp => {
                self.drag = None;
                for scroll in &mut self.scroll {
                    scroll.pointer_up(0);
                    scroll.panning = false;
                }
                let filtered = self.filtered(view);
                self.layout_panes(&filtered, blocks);
                let pressed = self.pressed.take();
                if pressed == self.hit(&filtered, blocks) {
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Clear) => {
                            self.content_search.clear();
                            self.search_editor.as_mut().unwrap().set_text("", metrics);
                        }
                        Some(Hit::Category(category)) => {
                            self.selected_category = if self.selected_category == Some(category) {
                                None
                            } else {
                                Some(category)
                            };
                        }
                        Some(Hit::Content(content, selected)) => {
                            catalog.set_selected(content, !selected);
                            return true;
                        }
                        Some(Hit::All(selected)) => {
                            for entry in filtered.into_iter().filter(|entry| entry.selected != selected)
                            {
                                catalog.set_selected(entry.reference, selected);
                            }
                            return true;
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                let filtered = self.filtered(view);
                self.layout_panes(&filtered, blocks);
                for (index, selected) in [true, false].into_iter().enumerate() {
                    if self.pane(selected, blocks).contains(px, py) {
                        self.scroll[index].wheel(0.0, amount);
                    }
                }
            }
            _ => {}
        }
        false
    }
    fn button_state(&self, hit: &Hit, over: bool) -> &'static str {
        if !over {
            "up"
        } else if self.pressed.as_ref() == Some(hit) {
            "down"
        } else {
            "over"
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        catalog: BannedCatalog<'_>,
        bundle: &Bundle,
        styles: &Styles,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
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
        let search = self.search();
        self.prepare_search(style, metrics);
        self.search_editor.as_mut().unwrap().draw(list, metrics, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@search"),
            [search.x - 10.0 * self.scale, search.y + 20.0 * self.scale],
            self.scale,
            0.0,
            align::RIGHT,
            FontKind::Default,
        );
        let clear = self.clear();
        crate::ui::icon_draw::centered(
            list,
            icon_code("cancel").unwrap(),
            [clear.x + 17.5 * self.scale, clear.y + 17.5 * self.scale],
        );
        if catalog.blocks() {
            for category in Category::ALL {
                let b = self.category(category);
                let over = b.contains(self.pointer[0], self.pointer[1]);
                styles
                    .get("squareTogglei")
                    .drawable(if self.selected_category == Some(category) {
                        "checked"
                    } else {
                        self.button_state(&Hit::Category(category), over)
                    })
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(category.name()).unwrap(),
                    [b.x + 22.5 * self.scale, b.y + 22.5 * self.scale],
                );
            }
        }
        let filtered = self.filtered(catalog);
        self.layout_panes(&filtered, catalog.blocks());
        let draw_button = |list: &mut DrawList,
                           b: Bounds,
                           hit: Hit,
                           icon: &str,
                           label: &str,
                           enabled: bool| {
            let over = b.contains(self.pointer[0], self.pointer[1]);
            let state = if enabled { self.button_state(&hit, over) } else { "disabled" };
            styles
                .get("defaultt")
                .drawable(state)
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = if enabled { WHITE } else { crate::arc::graphics::Color::GRAY };
            let text = bundle.resolve(label);
            let width = metrics.width(text, FontKind::Default, self.scale);
            let x = b.x + b.width / 2.0;
            let y = b.y + b.height / 2.0;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [x - width / 2.0 - 2.0 * self.scale, y],
            );
            list.text(
                text,
                [x + 18.0 * self.scale, y],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        };
        let mut tooltip = None;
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
            if entries.is_empty() {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@empty"),
                    [
                        pane.x + pane.width / 2.0,
                        pane.y + pane.height - 20.0 * self.scale,
                    ],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            for (index, content) in entries.iter().enumerate() {
                let b = self.cell(index, selected, catalog.blocks());
                let over = pane.contains(self.pointer[0], self.pointer[1])
                    && b.contains(self.pointer[0], self.pointer[1]);
                styles
                    .get("clearNonei")
                    .drawable(self.button_state(
                        &Hit::Content(content.reference.clone(), selected),
                        over,
                    ))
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
                if over {
                    tooltip = Some(&content.content.localized_name);
                }
            }
            list.pop_clip();
            let scroll = &self.scroll[usize::from(!selected)];
            if scroll.scroll[1] {
                let style = styles.get("defaultPane");
                for (key, rect) in [
                    ("vScroll", scroll.v_scroll_bounds),
                    ("vScrollKnob", scroll.v_knob_bounds),
                ] {
                    let bounds =
                        Bounds::new(pane.x + rect.x, pane.y + rect.y, rect.width, rect.height);
                    style
                        .drawable(key)
                        .unwrap()
                        .draw(list, bounds, self.scale, scroll.draw_alpha());
                }
            }
            let b = self.all(selected, catalog.blocks());
            let enabled = filtered.iter().any(|entry| entry.selected != selected);
            draw_button(list, b, Hit::All(selected), "add", "@addall", enabled);
        }
        draw_button(list, self.back(), Hit::Back, "left", "@back", true);
        if let Some(tooltip) = tooltip {
            list.color = WHITE;
            list.text(
                tooltip,
                [self.pointer[0], self.pointer[1] + 25.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
