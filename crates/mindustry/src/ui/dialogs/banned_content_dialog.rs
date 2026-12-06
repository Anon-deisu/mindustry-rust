// Source: core/src/mindustry/editor/BannedContentDialog.java
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    ContentId,
    ctype::{ContentRef, UnlockableContent},
    graphics::draw::{DrawList, FontKind, align},
    type_::{Category, UnitType},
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
    scroll: [f32; 2],
    pointer: [f32; 2],
    pressed: Option<Hit>,
    searching: bool,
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
            scroll: [0.0; 2],
            pointer: [0.0; 2],
            pressed: None,
            searching: false,
        }
    }
}
impl BannedContentDialog {
    pub fn show(&mut self) {
        self.shown = true;
        self.scroll = [0.0; 2];
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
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
        let width = self.columns() as f32 * 50.0 * self.scale;
        let top = self.height - if blocks { 185.0 } else { 128.0 } * self.scale;
        if self.portrait() {
            let height = (top - 170.0 * self.scale) / 2.0;
            Bounds::new(
                (self.width - width) / 2.0,
                if selected {
                    135.0 * self.scale + height
                } else {
                    80.0 * self.scale
                },
                width,
                height - 55.0 * self.scale,
            )
        } else {
            Bounds::new(
                self.width / 2.0
                    + if selected {
                        -width - 5.0 * self.scale
                    } else {
                        5.0 * self.scale
                    },
                124.0 * self.scale,
                width,
                top - 124.0 * self.scale,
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
    fn cell(&self, index: usize, selected: bool, blocks: bool) -> Bounds {
        let p = self.pane(selected, blocks);
        Bounds::new(
            p.x + (index % self.columns()) as f32 * 50.0 * self.scale,
            p.y + p.height + self.scroll[usize::from(!selected)]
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
            for (index, content) in filtered
                .iter()
                .filter(|entry| entry.selected == selected)
                .enumerate()
            {
                if contains(self.cell(index, selected, catalog.blocks())) {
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
    ) -> bool {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.shown = false,
            UiInput::PointerDown => {
                self.pressed = self.hit(catalog.view());
                self.searching = self.pressed == Some(Hit::Search);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(catalog.view()) {
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Clear) => {
                            self.content_search.clear();
                            self.scroll = [0.0; 2];
                        }
                        Some(Hit::Category(category)) => {
                            self.selected_category = if self.selected_category == Some(category) {
                                None
                            } else {
                                Some(category)
                            };
                            self.scroll = [0.0; 2];
                        }
                        Some(Hit::Content(content, selected)) => {
                            catalog.set_selected(content, !selected);
                            return true;
                        }
                        Some(Hit::All(selected)) => {
                            let contents = self.filtered(catalog.view())
                                .into_iter()
                                .map(|entry| entry.reference)
                                .collect::<Vec<_>>();
                            for content in contents {
                                catalog.set_selected(content, selected);
                            }
                            return true;
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Text(text) if self.searching => {
                self.content_search.push_str(&text);
                self.content_search = self
                    .content_search
                    .trim()
                    .split(' ')
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
                self.scroll = [0.0; 2];
            }
            UiInput::KeyBackspace if self.searching => {
                self.content_search.pop();
                self.scroll = [0.0; 2];
            }
            UiInput::Scroll { amount } => {
                let view = catalog.view();
                let filtered = self.filtered(view);
                for selected in [true, false] {
                    let p = self.pane(selected, view.blocks());
                    if p.contains(self.pointer[0], self.pointer[1]) {
                        let count = filtered
                            .iter()
                            .filter(|entry| entry.selected == selected)
                            .count();
                        let height = count.div_ceil(self.columns()) as f32 * 50.0 * self.scale;
                        let scroll = &mut self.scroll[usize::from(!selected)];
                        *scroll = (*scroll + amount * 40.0 * self.scale)
                            .clamp(0.0, (height - p.height).max(0.0));
                    }
                }
            }
            _ => {}
        }
        false
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        catalog: BannedCatalog<'_>,
        bundle: &Bundle,
        styles: &Styles,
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
        styles
            .get("defaultField")
            .drawable("background")
            .unwrap()
            .draw(list, search, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@search"),
            [search.x - 10.0 * self.scale, search.y + 20.0 * self.scale],
            self.scale,
            0.0,
            align::RIGHT,
            FontKind::Default,
        );
        list.text(
            &self.content_search,
            [search.x + 4.0 * self.scale, search.y + 20.0 * self.scale],
            self.scale,
            0.0,
            align::LEFT,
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
                styles
                    .get("squareTogglei")
                    .drawable(if self.selected_category == Some(category) {
                        "checked"
                    } else {
                        "up"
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
                    .drawable(if over { "over" } else { "up" })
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
            let b = self.all(selected, catalog.blocks());
            let enabled = filtered.iter().any(|entry| entry.selected != selected);
            styles
                .get("defaultt")
                .drawable(if enabled { "up" } else { "disabled" })
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            list.text(
                bundle.resolve("@addall"),
                [b.x + b.width / 2.0, b.y + 20.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        let back = self.back();
        styles
            .get("defaultt")
            .drawable("up")
            .unwrap()
            .draw(list, back, self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@back"),
            [self.width / 2.0, back.y + 32.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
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
