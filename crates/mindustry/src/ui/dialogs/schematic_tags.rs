// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java (tag dialogs)
use super::{
    network_widgets::DialogTooltips,
    schematics_dialog::{SchematicCatalog, SchematicCommand, SchematicUi, intersection},
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::{graphics::Color, scene::ui::tooltip::TooltipTarget},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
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
    parent: Option<(Page, SettingsScroll)>,
    scroll: SettingsScroll,
    content_height: f32,
    previous: [f32; 2],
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
    pub fn show_all(&mut self) {
        self.open(Page::All);
    }
    pub fn show_add(&mut self, index: usize) {
        self.open(Page::Add(index));
    }
    fn open(&mut self, page: Page) {
        self.parent = None;
        self.page = Some(page);
        self.scroll = SettingsScroll::default();
        self.content_height = 0.0;
        self.pressed = None;
    }
    pub fn hide(&mut self) {
        self.page = None;
        self.parent = None;
        self.pressed = None;
    }
    fn icons(&mut self, index: Option<usize>) {
        self.parent = Some((self.page.take().unwrap(), std::mem::take(&mut self.scroll)));
        self.page = Some(Page::Icons(index));
        self.content_height = 0.0;
    }
    fn back(&mut self) {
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
    fn pane(ui: &SchematicUi) -> Bounds {
        Bounds::new(
            20.0 * ui.scale,
            86.0 * ui.scale,
            ui.width - 40.0 * ui.scale,
            ui.height - 152.0 * ui.scale,
        )
    }
    fn cards(
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        scroll: f32,
    ) -> Vec<Bounds> {
        let pane = Self::pane(ui);
        let mut result = Vec::new();
        let mut x = pane.x;
        let mut row = 0;
        for tag in catalog.tags {
            let count = catalog
                .schematics
                .iter()
                .filter(|schematic| schematic.borrow().labels.contains(tag))
                .count();
            let count = bundle.format("schematic.tagged", &[&count.to_string()]);
            let width = (metrics
                .width(tag, FontKind::Default, ui.scale)
                .max(metrics.width(&count, FontKind::Default, ui.scale))
                + 100.0 * ui.scale)
                .max(210.0 * ui.scale)
                .min(pane.width);
            if x > pane.x && (x - pane.x) + width * 2.0 >= ui.width * 0.9 {
                x = pane.x;
                row += 1;
            }
            result.push(Bounds::new(
                x,
                pane.y + pane.height + scroll - (row + 1) as f32 * 98.0 * ui.scale,
                width,
                90.0 * ui.scale,
            ));
            x += width + 8.0 * ui.scale;
        }
        result
    }
    fn controls(
        &self,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> (Vec<Control>, f32) {
        let Some(page) = &self.page else {
            return (Vec::new(), 0.0);
        };
        let s = ui.scale;
        let pane = Self::pane(ui);
        let mut controls = Vec::new();
        let scroll = self.scroll.offset(pane, self.content_height);
        let mut add = |bounds, hit, label: String, icon, enabled, tooltip: String| {
            controls.push(Control {
                bounds,
                hit,
                label,
                icon,
                region: None,
                enabled,
                tooltip,
            });
        };
        add(
            ui.footer(0, 1),
            Hit::Back,
            bundle.resolve("@back").into(),
            Some("left"),
            true,
            String::new(),
        );
        let mut height = 0.0;
        match page {
            Page::All => {
                let cards = Self::cards(catalog, ui, metrics, bundle, scroll);
                for (index, (tag, card)) in catalog.tags.iter().zip(&cards).enumerate() {
                    let x = card.x;
                    let y = card.y;
                    let card_width = card.width;
                    let count = catalog
                        .schematics
                        .iter()
                        .filter(|schematic| schematic.borrow().labels.contains(tag))
                        .count();
                    for (row, offset, icon, enabled) in [
                        (1, -1, "upOpen", index > 0),
                        (0, 1, "downOpen", index + 1 < catalog.tags.len()),
                    ] {
                        add(
                            Bounds::new(
                                x + 4.0 * s,
                                y + (4.0 + row as f32 * 40.0) * s,
                                40.0 * s,
                                40.0 * s,
                            ),
                            Hit::Move(index, offset),
                            String::new(),
                            Some(icon),
                            enabled,
                            bundle
                                .resolve(if offset < 0 {
                                    "@editor.moveup"
                                } else {
                                    "@editor.movedown"
                                })
                                .into(),
                        );
                    }
                    let count = bundle.format("schematic.tagged", &[&count.to_string()]);
                    let line = metrics.line_height(FontKind::Default, s);
                    add(
                        Bounds::new(
                            x + 46.0 * s,
                            y + 29.0 * s - line / 2.0,
                            metrics.width(&count, FontKind::Default, s),
                            line,
                        ),
                        Hit::Filter(tag.clone()),
                        count,
                        None,
                        true,
                        String::new(),
                    );
                    add(
                        Bounds::new(x + card_width - 46.0 * s, y + 44.0 * s, 40.0 * s, 40.0 * s),
                        Hit::Rename(tag.clone()),
                        String::new(),
                        Some("pencil"),
                        true,
                        bundle.resolve("@schematic.renametag").into(),
                    );
                    add(
                        Bounds::new(x + card_width - 46.0 * s, y + 4.0 * s, 40.0 * s, 40.0 * s),
                        Hit::Delete(tag.clone()),
                        String::new(),
                        Some("trash"),
                        true,
                        bundle.resolve("@save.delete").into(),
                    );
                }
                if let Some(card) = cards.last() {
                    height = pane.y + pane.height + scroll - card.y;
                }
            }
            Page::Add(index) => {
                let schematic = catalog.schematics[*index].borrow();
                let mut x = pane.x;
                let mut row = 0;
                let max_width = if ui.height > ui.width {
                    ui.width
                } else {
                    ui.width * 0.8
                };
                for tag in catalog
                    .tags
                    .iter()
                    .filter(|tag| !schematic.labels.contains(tag))
                {
                    let width =
                        (metrics.width(tag, FontKind::Default, s) + 32.0 * s).min(pane.width);
                    if x > pane.x && x - pane.x + width + 6.0 * s >= max_width {
                        x = pane.x;
                        row += 1;
                    }
                    add(
                        Bounds::new(
                            x,
                            pane.y + pane.height + scroll - (row + 1) as f32 * 46.0 * s,
                            width,
                            42.0 * s,
                        ),
                        Hit::Add(tag.clone(), *index),
                        tag.clone(),
                        None,
                        true,
                        String::new(),
                    );
                    x += width + 4.0 * s;
                }
                if x > pane.x {
                    height = (row + 1) as f32 * 46.0 * s;
                }
            }
            Page::Icons(schematic) => {
                let cols = ((ui.width / (52.0 * s)) as usize).clamp(1, 20);
                let table_width = cols as f32 * 48.0 * s;
                let left = (ui.width - table_width - 7.0 * s) / 2.0;
                let top = pane.y + pane.height + scroll;
                let mut index = 0;
                for name in ACCESSIBLE_ICONS {
                    let tag = icon_code(name).unwrap().to_string();
                    if catalog.tags.contains(&tag) {
                        continue;
                    }
                    add(
                        Bounds::new(
                            left + (index % cols) as f32 * 48.0 * s,
                            top - (index / cols + 1) as f32 * 48.0 * s,
                            48.0 * s,
                            48.0 * s,
                        ),
                        Hit::CreateIcon(tag, *schematic),
                        String::new(),
                        Some(*name),
                        true,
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
                                left,
                                top - (index / cols) as f32 * 48.0 * s - separators,
                                table_width,
                                3.0 * s,
                            ),
                            Hit::Separator,
                            String::new(),
                            None,
                            false,
                            String::new(),
                        );
                    }
                    let bounds = Bounds::new(
                        left + (index % cols) as f32 * 48.0 * s,
                        top - (index / cols + 1) as f32 * 48.0 * s - separators,
                        48.0 * s,
                        48.0 * s,
                    );
                    add(
                        bounds,
                        Hit::CreateIcon(icon.tag.clone(), *schematic),
                        String::new(),
                        None,
                        true,
                        icon.title.clone(),
                    );
                    index += 1;
                }
                height = index.div_ceil(cols) as f32 * 48.0 * s + separators;
            }
        }
        if let Page::All | Page::Add(_) = page {
            let schematic = match page {
                Page::Add(index) => Some(*index),
                _ => None,
            };
            let y = pane.y + pane.height + scroll - height - 50.0 * s;
            let width = (pane.width / 2.0 - 4.0 * s).min(250.0 * s);
            add(
                Bounds::new(pane.x, y, width, 42.0 * s),
                Hit::New(schematic),
                bundle.resolve("@schematic.texttag").into(),
                Some("add"),
                true,
                String::new(),
            );
            add(
                Bounds::new(pane.x + width + 4.0 * s, y, width, 42.0 * s),
                Hit::Icons(schematic),
                bundle.resolve("@schematic.icontag").into(),
                Some("add"),
                true,
                String::new(),
            );
            height += 50.0 * s;
        }
        // Region lookup does not duplicate content ownership or synthesize unlocked icons.
        for control in &mut controls {
            if let Hit::CreateIcon(tag, _) = &control.hit {
                if control.icon.is_none() {
                    control.region = Some(
                        catalog
                            .icons
                            .iter()
                            .find(|icon| &icon.tag == tag)
                            .unwrap()
                            .region
                            .clone(),
                    );
                }
            }
        }
        (controls, height)
    }
    fn hit(
        &self,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
    ) -> Option<Hit> {
        let pane = Self::pane(ui);
        self.controls(catalog, ui, metrics, bundle)
            .0
            .into_iter()
            .find(|control| {
                control.enabled
                    && control.bounds.contains(ui.pointer[0], ui.pointer[1])
                    && (matches!(control.hit, Hit::Back)
                        || pane.contains(ui.pointer[0], ui.pointer[1]))
            })
            .map(|control| control.hit)
    }
    pub(super) fn input(
        &mut self,
        event: UiInput,
        catalog: &SchematicCatalog<'_>,
        ui: &SchematicUi,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        menus: &mut Menus,
    ) -> Option<TagAction> {
        let pane = Self::pane(ui);
        let content = self.content_height;
        match event {
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => self.scroll.wheel(amount, pane, content),
            UiInput::PointerMoved { .. } => {
                if self
                    .scroll
                    .drag(self.previous, ui.pointer, pane, content, ui.scale)
                {
                    self.pressed = None;
                }
                self.previous = ui.pointer;
            }
            UiInput::PointerDown => {
                self.previous = ui.pointer;
                self.pressed = if self.scroll.press(ui.pointer, pane, content, ui.scale) {
                    None
                } else {
                    self.hit(catalog, ui, metrics, bundle)
                };
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.pressed.take();
                if pressed == self.hit(catalog, ui, metrics, bundle) {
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
        targets: &mut Vec<TooltipTarget>,
    ) {
        let Some(page) = &self.page else {
            return;
        };
        let title = match page {
            Page::All => "@schematic.edittags",
            Page::Add(_) => "@schematic.addtag",
            Page::Icons(_) => "",
        };
        ui.frame(list, bundle.resolve(title), styles);
        let pane = Self::pane(ui);
        let (mut controls, content) = self.controls(catalog, ui, metrics, bundle);
        let old_scroll = self.scroll.offset(pane, self.content_height);
        self.content_height = content;
        let scroll = self.scroll.offset(pane, content);
        if scroll != old_scroll {
            controls = self.controls(catalog, ui, metrics, bundle).0;
        }
        list.push_clip(pane.rect());
        if matches!(page, Page::All) {
            list.color = Pal::GRAY;
            for card in Self::cards(catalog, ui, metrics, bundle, scroll) {
                list.rect(card.x, card.y, card.width, card.height);
            }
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
                    [control.bounds.x, center + 30.0 * ui.scale],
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
                    styles,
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
        self.scroll.draw(list, styles, pane, content, ui.scale);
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
                styles,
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
