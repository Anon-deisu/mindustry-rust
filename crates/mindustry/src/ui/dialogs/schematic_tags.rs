// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (tag dialogs)
use super::{
    network_widgets::DialogTooltips,
    schematics_dialog::{
        SchematicCatalog, SchematicCommand, SchematicUi, fitted_pane, intersection,
    },
};
use crate::{
    arc::{
        graphics::Color,
        scene::ui::{scroll_pane::ScrollPane, tooltip::TooltipTarget},
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        bundle::FormatArgument::Integer,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
        menus::{MenuCommand, Menus},
    },
};

/// Commands are applied to the one library by the platform. A successful disk
/// write, not a button press, is what dismisses an editing dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum SchematicTagCommand {
    Create {
        tag: String,
        schematic: Option<usize>,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete(String),
    Move {
        index: usize,
        offset: i32,
    },
}

#[derive(Clone, Debug)]
pub struct SchematicIconTag {
    pub tag: String,
    pub region: TextureRegion,
    pub title: String,
    pub group: crate::ctype::ContentType,
}

pub(super) const ACCESSIBLE_ICONS: &[&str] = &[
    "effect",
    "power",
    "logic",
    "units",
    "liquid",
    "production",
    "defense",
    "turret",
    "distribution",
    "crafting",
    "settings",
    "cancel",
    "zoom",
    "ok",
    "star",
    "home",
    "pencil",
    "up",
    "down",
    "left",
    "right",
    "hammer",
    "warning",
    "tree",
    "admin",
    "map",
    "modePvp",
    "terrain",
    "modeSurvival",
    "commandRally",
    "commandAttack",
];

#[derive(Clone, Copy)]
enum Page {
    All,
    Add(usize),
    Icons(Option<usize>),
}

#[derive(Clone, PartialEq)]
enum Hit {
    Back,
    New(Option<usize>),
    Icons(Option<usize>),
    Add(String, usize),
    Filter(String),
    Move(usize, i32),
    Rename(String),
    Delete(String),
    CreateIcon(String, Option<usize>),
    Separator,
}

struct Control {
    bounds: Bounds,
    hit: Hit,
    label: String,
    icon: Option<&'static str>,
    region: Option<TextureRegion>,
    enabled: bool,
    tooltip: String,
}

pub(super) enum TagAction {
    Command(SchematicTagCommand),
    SetLabel { index: usize, tag: String },
    Filter(String),
}

#[derive(Default)]
pub struct SchematicTags {
    page: Option<Page>,
    parent: Option<(Page, ScrollPane)>,
    scroll: ScrollPane,
    controls: Vec<Control>,
    tooltips: DialogTooltips,
    pressed: Option<Hit>,
}

impl SchematicTags {
    pub fn shown(&self) -> bool {
        self.page.is_some()
    }
    pub fn choosing_icon(&self) -> bool {
        matches!(self.page, Some(Page::Icons(_)))
    }
    pub(super) fn act(&mut self, delta: f32) {
        if self.shown() {
            self.scroll.act(delta);
        }
    }
    pub(super) fn scroll_horizontal(&mut self, amount: f32) {
        self.scroll.wheel(amount, 0.0);
    }
    pub fn show_all(&mut self) {
        self.open(Page::All);
    }
    pub fn show_add(&mut self, index: usize) {
        self.open(Page::Add(index));
    }
    fn open(&mut self, page: Page) {
        self.parent = None;
        self.page = Some(page);
        self.scroll = ScrollPane::default();
        self.controls.clear();
        self.pressed = None;
    }
    pub fn hide(&mut self) {
        self.page = None;
        self.parent = None;
        self.controls.clear();
        self.pressed = None;
    }
    fn icons(&mut self, index: Option<usize>) {
        self.parent = Some((self.page.take().unwrap(), std::mem::take(&mut self.scroll)));
        self.page = Some(Page::Icons(index));
        self.controls.clear();
    }
    fn back(&mut self) {
        self.controls.clear();
        if let Some((page, scroll)) = self.parent.take() {
            self.page = Some(page);
            self.scroll = scroll;
        } else {
            self.page = None;
        }
        self.pressed = None;
    }
    pub fn command_succeeded(&mut self, command: &SchematicTagCommand) {
        if let SchematicTagCommand::Create { schematic, .. } = command {
            if schematic.is_some() {
                self.hide();
            } else if matches!(self.page, Some(Page::Icons(_))) {
                self.back();
            }
        }
    }
    fn layout(
        &mut self,
        page: Page,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        assets: &impl MenuAssetSource,
    ) -> Vec<Bounds> {
        let s = ui.scale;
        let mut cards = Vec::new();
        let mut controls = Vec::new();
        let mut add = |bounds, hit, label: String, icon, region, tooltip: String| {
            controls.push(Control {
                bounds,
                enabled: !matches!(hit, Hit::Separator),
                hit,
                label,
                icon,
                region,
                tooltip,
            });
        };
        let mut width = 0.0_f32;
        let mut height = 0.0_f32;
        // The table is built downwards from its local top left. Its preferred size
        // determines the ScrollPane cell before the scroll offsets are applied.
        match page {
            Page::All => {
                let line = metrics.line_height(FontKind::Default, s);
                let card_h = (84.0 * s).max(2.0 * line) + 10.0 * s;
                let mut x = 0.0;
                let mut sum = 0.0;
                for (index, tag) in catalog.tags.iter().enumerate() {
                    let count = catalog
                        .schematics
                        .iter()
                        .filter(|entry| entry.borrow().labels().contains(tag))
                        .count();
                    let count = bundle.format_values("schematic.tagged", &[Integer(count as i64)]);
                    let count_width = metrics.width(&count, FontKind::Default, s);
                    let pref = metrics.width(tag, FontKind::Default, s).max(count_width) + 94.0 * s;
                    let step = pref + 9.0 * s;
                    if x > 0.0 && step * 2.0 + sum >= ui.width * 0.9 {
                        x = 0.0;
                        sum = 0.0;
                        height += card_h + 8.0 * s;
                    }
                    let card = Bounds::new(
                        x + 4.0 * s,
                        -height - card_h - 4.0 * s,
                        pref.max(210.0 * s),
                        card_h,
                    );
                    cards.push(card);
                    let mid = card.y + card.height / 2.0;
                    for (offset, icon, tooltip) in [
                        (-1, "upOpen", "@editor.moveup"),
                        (1, "downOpen", "@editor.movedown"),
                    ] {
                        let y = if offset < 0 { mid } else { mid - 40.0 * s };
                        add(
                            Bounds::new(card.x + 5.0 * s, y, 40.0 * s, 40.0 * s),
                            Hit::Move(index, offset),
                            String::new(),
                            Some(icon),
                            None,
                            bundle.resolve(tooltip).into(),
                        );
                    }
                    add(
                        Bounds::new(card.x + 45.0 * s, mid - line, count_width, line),
                        Hit::Filter(tag.clone()),
                        count,
                        None,
                        None,
                        String::new(),
                    );
                    let right = card.x + card.width - 47.0 * s;
                    add(
                        Bounds::new(right, mid, 40.0 * s, 40.0 * s),
                        Hit::Rename(tag.clone()),
                        String::new(),
                        Some("pencil"),
                        None,
                        bundle.resolve("@schematic.renametag").into(),
                    );
                    add(
                        Bounds::new(right, mid - 40.0 * s, 40.0 * s, 40.0 * s),
                        Hit::Delete(tag.clone()),
                        String::new(),
                        Some("trash"),
                        None,
                        bundle.resolve("@save.delete").into(),
                    );
                    x += card.width + 8.0 * s;
                    sum += step;
                    width = width.max(x);
                }
                if x > 0.0 {
                    height += card_h + 8.0 * s;
                }
            }
            Page::Add(index) => {
                let schematic = catalog.schematics[index].borrow();
                let max_width = if ui.height > ui.width {
                    ui.width
                } else {
                    ui.width * 0.8
                };
                let mut x = 0.0;
                let mut sum = 0.0;
                for tag in catalog
                    .tags
                    .iter()
                    .filter(|tag| !schematic.labels().contains(tag))
                {
                    let w = ui.tag_width(tag, metrics, false);
                    let step = w + 6.0 * s;
                    if x > 0.0 && step + sum >= max_width {
                        x = 0.0;
                        sum = 0.0;
                        height += 46.0 * s;
                    }
                    add(
                        Bounds::new(x + 2.0 * s, -height - 44.0 * s, w, 42.0 * s),
                        Hit::Add(tag.clone(), index),
                        tag.clone(),
                        None,
                        None,
                        String::new(),
                    );
                    sum += step;
                    x += w + 4.0 * s;
                    width = width.max(x);
                }
                if x > 0.0 {
                    height += 46.0 * s;
                }
            }
            Page::Icons(schematic) => {
                let cols = ((ui.width / (52.0 * s)) as usize).clamp(1, 20);
                let size = 48.0 * s;
                let cell = |index: usize, separators: f32| {
                    Bounds::new(
                        (index % cols) as f32 * size,
                        -((index / cols + 1) as f32 * size + separators),
                        size,
                        size,
                    )
                };
                let mut index = 0;
                for &name in ACCESSIBLE_ICONS {
                    let tag = icon_code(name).unwrap().to_string();
                    if catalog.tags.contains(&tag) {
                        continue;
                    }
                    add(
                        cell(index, 0.0),
                        Hit::CreateIcon(tag, schematic),
                        String::new(),
                        Some(name),
                        None,
                        String::new(),
                    );
                    index += 1;
                }
                let mut separators = 0.0;
                let mut group = None;
                for icon in catalog
                    .icons
                    .iter()
                    .filter(|icon| !catalog.tags.contains(&icon.tag))
                {
                    if group != Some(icon.group) {
                        index = index.div_ceil(cols) * cols;
                        group = Some(icon.group);
                        separators += 3.0 * s;
                        add(
                            Bounds::new(
                                0.0,
                                -((index / cols) as f32) * size - separators,
                                cols as f32 * size,
                                3.0 * s,
                            ),
                            Hit::Separator,
                            String::new(),
                            None,
                            None,
                            String::new(),
                        );
                    }
                    add(
                        cell(index, separators),
                        Hit::CreateIcon(icon.tag.clone(), schematic),
                        String::new(),
                        None,
                        Some(icon.region.clone()),
                        icon.title.clone(),
                    );
                    index += 1;
                }
                width = index.min(cols) as f32 * size;
                height = index.div_ceil(cols) as f32 * size + separators;
            }
        }
        if !matches!(page, Page::Icons(_)) {
            let schematic = match page {
                Page::Add(index) => Some(index),
                _ => None,
            };
            let icon = assets.glyph_min_size(icon_code("add").unwrap(), FontKind::Icon);
            let gap = if schematic.is_some() {
                4.0 * s
            } else {
                5.0 * s
            };
            let mut x = 0.0;
            for (key, hit) in [
                ("@schematic.texttag", Hit::New(schematic)),
                ("@schematic.icontag", Hit::Icons(schematic)),
            ] {
                let label = bundle.resolve(key);
                let w = ui.tag_width(label, metrics, false) + icon + gap;
                add(
                    Bounds::new(x + 2.0 * s, -height - 44.0 * s, w, 42.0 * s),
                    hit,
                    label.into(),
                    Some("add"),
                    None,
                    String::new(),
                );
                x += w + 4.0 * s;
            }
            width = width.max(x);
            height += 46.0 * s;
        }
        let [left, right, top, bottom] = match page {
            Page::All => [12.0 * s; 4],
            Page::Add(_) => [0.0; 4],
            Page::Icons(_) => [12.0 * s, 19.0 * s, 0.0, 0.0],
        };
        let widget = fitted_pane(
            &mut self.scroll,
            ui.body(matches!(page, Page::Icons(_))),
            [width + left + right, height + top + bottom],
            matches!(page, Page::Add(_)),
        );
        let place = |bounds: &mut Bounds| {
            bounds.x += widget.x + left;
            bounds.y += widget.y + widget.height - top;
        };
        for card in &mut cards {
            place(card);
        }
        for control in &mut controls {
            place(&mut control.bounds);
        }
        controls.push(Control {
            bounds: ui.footer(0, 1),
            hit: Hit::Back,
            label: bundle.resolve("@back").into(),
            icon: Some("left"),
            region: None,
            enabled: true,
            tooltip: String::new(),
        });
        self.controls = controls;
        cards
    }
    fn hit(&self, ui: &SchematicUi) -> Option<Hit> {
        let [x, y] = ui.pointer;
        self.controls
            .iter()
            .find(|control| {
                control.enabled
                    && control.bounds.contains(x, y)
                    && (matches!(control.hit, Hit::Back) || self.scroll.area.contains(x, y))
            })
            .map(|control| control.hit.clone())
    }
    pub(super) fn input(
        &mut self,
        event: UiInput,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        menus: &mut Menus,
    ) -> Option<TagAction> {
        match event {
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => self.scroll.wheel(0.0, amount),
            UiInput::PointerMoved { .. } => {
                if self.scroll.drag(ui.pointer) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                self.pressed = if self.scroll.press(ui.pointer, true) {
                    None
                } else {
                    self.hit(ui)
                };
            }
            UiInput::PointerUp => {
                if self.scroll.release(ui.pointer) {
                    self.pressed = None;
                }
                let pressed = self.pressed.take();
                if pressed == self.hit(ui) {
                    match pressed {
                        Some(Hit::Back) => self.back(),
                        Some(Hit::New(schematic)) => menus.schematic_tag(schematic),
                        Some(Hit::Icons(schematic)) => self.icons(schematic),
                        Some(Hit::Rename(tag)) => menus.rename_schematic_tag(tag),
                        Some(Hit::Delete(tag)) => menus.confirm(
                            "@confirm",
                            "@schematic.tagdelconfirm",
                            MenuCommand::Schematic(SchematicCommand::Tags(
                                SchematicTagCommand::Delete(tag),
                            )),
                        ),
                        Some(Hit::Move(index, offset)) => {
                            if offset < 0 && index == 0
                                || offset > 0 && index + 1 == catalog.tags.len()
                            {
                                return None;
                            }
                            return Some(TagAction::Command(SchematicTagCommand::Move {
                                index,
                                offset,
                            }));
                        }
                        Some(Hit::Add(tag, index)) => {
                            return Some(TagAction::SetLabel { index, tag });
                        }
                        Some(Hit::Filter(tag)) => {
                            self.hide();
                            return Some(TagAction::Filter(tag));
                        }
                        Some(Hit::CreateIcon(tag, schematic)) => {
                            return Some(TagAction::Command(SchematicTagCommand::Create {
                                tag,
                                schematic,
                            }));
                        }
                        Some(Hit::Separator) => unreachable!(),
                        None => {}
                    }
                }
            }
            _ => {}
        }
        None
    }
    pub(super) fn draw(
        &mut self,
        list: &mut DrawList,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        targets: &mut Vec<TooltipTarget>,
    ) {
        let Some(page) = self.page else {
            return;
        };
        let title = match page {
            Page::All => "@schematic.edittags",
            Page::Add(_) => "@schematic.addtag",
            Page::Icons(_) => "",
        };
        ui.frame(list, bundle.resolve(title), styles, metrics, false);
        self.scroll
            .set_style(styles.get("defaultPane"), assets, ui.scale);
        let cards = self.layout(page, catalog, ui, metrics, bundle, assets);
        let pane = self.scroll.area;
        let controls = &self.controls;
        list.push_clip(pane.rect());
        list.color = Pal::GRAY;
        for card in cards {
            list.rect(card.x, card.y, card.width, card.height);
        }
        for control in controls
            .iter()
            .filter(|control| !matches!(control.hit, Hit::Back))
        {
            if control.enabled {
                list.cursor_hit(control.bounds.rect(), crate::ui::fonts::Cursor::Hand);
            }
            if matches!(control.hit, Hit::Separator) {
                list.color = Pal::ACCENT;
                let b = control.bounds;
                list.rect(b.x, b.y, b.width, b.height);
            } else if matches!(control.hit, Hit::Move(..) | Hit::Rename(_) | Hit::Delete(_)) {
                let state = if self.pressed.as_ref() == Some(&control.hit) {
                    "imageDownColor"
                } else if control.bounds.contains(ui.pointer[0], ui.pointer[1]) {
                    "imageOverColor"
                } else {
                    "imageUpColor"
                };
                list.color = styles.get("emptyi").color(state).unwrap();
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(control.icon.unwrap()).unwrap(),
                    [
                        control.bounds.x + control.bounds.width / 2.0,
                        control.bounds.y + control.bounds.height / 2.0,
                    ],
                );
            } else if let Hit::Filter(tag) = &control.hit {
                let center = control.bounds.y + control.bounds.height / 2.0;
                list.color = WHITE;
                list.text(
                    tag,
                    [control.bounds.x, center + control.bounds.height],
                    ui.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                list.color = if control.bounds.contains(ui.pointer[0], ui.pointer[1]) {
                    Pal::ACCENT
                } else {
                    Color::LIGHT_GRAY
                };
                list.text(
                    &control.label,
                    [control.bounds.x, center],
                    ui.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            } else if matches!(control.hit, Hit::CreateIcon(..)) {
                let b = control.bounds;
                let state = if self.pressed.as_ref() == Some(&control.hit) {
                    "down"
                } else if b.contains(ui.pointer[0], ui.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("flati")
                    .drawable(state)
                    .unwrap()
                    .draw(list, b, ui.scale, 1.0);
                if let Some(icon) = control.icon {
                    list.color = WHITE;
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code(icon).unwrap(),
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                    );
                }
            } else {
                ui.button(
                    list,
                    control.bounds,
                    &control.label,
                    control.icon,
                    control.enabled,
                    false,
                    self.pressed.as_ref() == Some(&control.hit),
                    false,
                    styles,
                    assets,
                );
            }
            if let Some(region) = &control.region {
                list.color = WHITE;
                let size = 32.0 * ui.scale;
                let [x, y, width, height] = crate::graphics::draw::glyph_drawable_rect(
                    [
                        control.bounds.x + (control.bounds.width - size) / 2.0,
                        control.bounds.y + (control.bounds.height - size) / 2.0,
                        size,
                        size,
                    ],
                    [region.width, region.height],
                    true,
                );
                list.sprite(
                    &region.name,
                    x + width / 2.0,
                    y + height / 2.0,
                    width,
                    height,
                    0.0,
                );
            }
        }
        list.pop_clip();
        self.scroll
            .draw_bars(list, styles.get("defaultPane"), ui.scale, WHITE);
        for control in controls
            .iter()
            .filter(|control| matches!(control.hit, Hit::Back))
        {
            ui.button(
                list,
                control.bounds,
                &control.label,
                control.icon,
                control.enabled,
                false,
                self.pressed.as_ref() == Some(&control.hit),
                false,
                styles,
                assets,
            );
        }
        targets.clear();
        for (id, control) in controls
            .iter()
            .enumerate()
            .filter(|(_, item)| !item.tooltip.is_empty())
        {
            let bounds = intersection(control.bounds, pane);
            if bounds.width > 0.0 && bounds.height > 0.0 {
                targets.push(self.tooltips.target(id, bounds, &control.tooltip));
            }
        }
    }
}
